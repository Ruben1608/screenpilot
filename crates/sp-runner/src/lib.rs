//! Starts the browser worker for one run, supervises it, and judges the result.
//!
//! The worker is a separate Node.js process (docs/adr/0001) that speaks one JSON
//! message per line (docs/adr/0002). This crate never trusts it blindly: every
//! message is checked, everything has a time limit, and when something is wrong
//! the process is stopped and the run becomes an error, never a pass.

use std::ffi::OsString;
use std::future::pending;
use std::io;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use sp_core::{
    Allowlist, Observation, RunEvent, RunId, RunStatus, Scenario, ScenarioError, find_escape,
    observe, redact_url,
};
use sp_protocol::{
    HelloParams, HelloResult, PROTOCOL_VERSION, Request, RunCancelParams, RunOutcome,
    RunStartParams, WorkerMessage, methods, parse_worker_line, to_line,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::oneshot;
use tokio::time::{Instant, sleep_until, timeout};
use url::Url;

/// How to start the worker.
#[derive(Debug, Clone)]
pub struct WorkerCommand {
    pub program: OsString,
    pub args: Vec<OsString>,
    pub dir: PathBuf,
}

/// What to run.
#[derive(Debug, Clone)]
pub struct RunPlan {
    pub run_id: RunId,
    pub base_url: Url,
    pub scenario: Scenario,
    /// `false` shows the browser window.
    pub headless: bool,
    pub step_delay_ms: u32,
}

/// No part of a run may wait forever.
#[derive(Debug, Clone)]
pub struct Limits {
    pub handshake: Duration,
    pub run: Duration,
    /// How long the worker may take to close the browser before it is killed.
    pub stop: Duration,
    pub events: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            handshake: Duration::from_secs(10),
            run: Duration::from_secs(120),
            stop: Duration::from_secs(5),
            events: 1_000,
        }
    }
}

/// An event that is safe to store: its URLs carry no secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedEvent {
    pub seq: u32,
    pub at_ms: i64,
    pub event: RunEvent,
}

/// How the run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunReport {
    pub status: RunStatus,
    /// Why, when the status is `Error`. Written for the UI.
    pub error: Option<String>,
    pub observations: Vec<Observation>,
}

/// Why ScreenPilot could not finish or trust a run. Written for the UI.
#[derive(Debug, thiserror::Error)]
enum RunnerError {
    #[error(transparent)]
    Scenario(#[from] ScenarioError),
    #[error("Node.js was not found. Install Node.js 26, then restart ScreenPilot.")]
    NodeMissing,
    #[error("The browser worker could not be started: {0}")]
    Start(io::Error),
    #[error("The browser worker did not answer in time. Run `pnpm install`, then try again.")]
    NoHandshake,
    #[error(
        "The app and its browser worker have different versions ({0}). \
         Run `pnpm install` and restart ScreenPilot."
    )]
    Handshake(String),
    #[error("The browser worker refused the run: {0}")]
    Refused(String),
    #[error("The browser worker sent something unexpected: {0}")]
    Protocol(String),
    #[error("The browser worker stopped by itself. {0}")]
    Exited(String),
    #[error("The run took longer than {0} seconds, so it was stopped.")]
    TooLong(u64),
    #[error("The page caused more than {0} events, so the run was stopped.")]
    TooManyEvents(u32),
    #[error("The browser reached an address outside the project: {0}. The result is not reliable.")]
    Escaped(String),
    #[error("{0}")]
    Broken(String),
    #[error("The run could not be saved: {0}")]
    Storage(String),
}

enum Ending {
    Completed,
    Cancelled,
}

/// Runs one scenario from start to finish. Always returns a report, and never
/// leaves a worker behind.
///
/// `cancel` stops the run when a value is sent. `on_event` stores each event; an
/// error from it ends the run.
pub async fn run_scenario(
    worker: &WorkerCommand,
    plan: &RunPlan,
    limits: &Limits,
    cancel: oneshot::Receiver<()>,
    on_event: impl FnMut(RecordedEvent) -> Result<(), String>,
) -> RunReport {
    let mut events = Vec::new();
    let ending = supervise(worker, plan, limits, cancel, on_event, &mut events).await;
    let events: Vec<RunEvent> = events.into_iter().map(RunEvent::redacted).collect();
    let observations = observe(&events);
    let (status, error) = match ending {
        Err(err) => (RunStatus::Error, Some(err.to_string())),
        Ok(Ending::Cancelled) => (RunStatus::Cancelled, None),
        Ok(Ending::Completed) if observations.iter().any(|o| o.rule.fails_run()) => {
            (RunStatus::Failed, None)
        }
        Ok(Ending::Completed) => (RunStatus::Passed, None),
    };
    RunReport {
        status,
        error,
        observations,
    }
}

async fn supervise(
    worker: &WorkerCommand,
    plan: &RunPlan,
    limits: &Limits,
    cancel: oneshot::Receiver<()>,
    on_event: impl FnMut(RecordedEvent) -> Result<(), String>,
    events: &mut Vec<RunEvent>,
) -> Result<Ending, RunnerError> {
    plan.scenario.check_addresses(&plan.base_url)?;
    let mut session = Session::start(worker)?;
    let result = session.drive(plan, limits, cancel, on_event, events).await;
    session.stop(limits.stop, result.is_ok()).await;
    result
}

/// One running worker process.
struct Session {
    child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    next_id: u64,
}

impl Session {
    fn start(worker: &WorkerCommand) -> Result<Self, RunnerError> {
        let mut command = Command::new(&worker.program);
        command
            .args(&worker.args)
            .current_dir(&worker.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // The worker's log goes to the terminal that runs `pnpm dev`.
            .stderr(Stdio::inherit())
            // If this future is dropped, the process goes with it.
            .kill_on_drop(true);
        #[cfg(windows)]
        {
            // Without this, Windows opens an empty console window.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn().map_err(|err| match err.kind() {
            io::ErrorKind::NotFound if worker.dir.is_dir() => RunnerError::NodeMissing,
            _ => RunnerError::Start(err),
        })?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(RunnerError::Start(io::Error::other("no pipes")));
        };
        Ok(Self {
            child,
            stdin,
            lines: BufReader::new(stdout).lines(),
            next_id: 1,
        })
    }

    async fn drive(
        &mut self,
        plan: &RunPlan,
        limits: &Limits,
        cancel: oneshot::Receiver<()>,
        mut on_event: impl FnMut(RecordedEvent) -> Result<(), String>,
        events: &mut Vec<RunEvent>,
    ) -> Result<Ending, RunnerError> {
        let cancel = async {
            // A dropped sender means nobody can cancel any more, not "cancel".
            if cancel.await.is_err() {
                pending::<()>().await;
            }
        };
        tokio::pin!(cancel);

        tokio::select! {
            hello = timeout(limits.handshake, self.hello()) => {
                hello.map_err(|_| RunnerError::NoHandshake)??;
            }
            () = &mut cancel => return Ok(Ending::Cancelled),
        }

        let allowlist = Allowlist::for_base_url(&plan.base_url);
        let run_id = plan.run_id.to_string();
        let start_id = self
            .send(
                methods::RUN_START,
                RunStartParams {
                    run_id: run_id.clone(),
                    base_url: plan.base_url.to_string(),
                    allowed_origins: vec![allowlist.origin()],
                    scenario: plan.scenario.clone(),
                    headless: plan.headless,
                    step_delay_ms: plan.step_delay_ms,
                },
            )
            .await?;

        let mut deadline = Instant::now() + limits.run;
        let mut cancelled = false;
        loop {
            let message = tokio::select! {
                message = self.next_message() => message,
                () = &mut cancel, if !cancelled => {
                    cancelled = true;
                    deadline = Instant::now() + limits.stop;
                    let params = RunCancelParams { run_id: run_id.clone() };
                    // If the worker is already gone, there is nothing to stop.
                    if self.send(methods::RUN_CANCEL, params).await.is_err() {
                        return Ok(Ending::Cancelled);
                    }
                    continue;
                }
                () = sleep_until(deadline) => {
                    return if cancelled {
                        Ok(Ending::Cancelled)
                    } else {
                        Err(RunnerError::TooLong(limits.run.as_secs()))
                    };
                }
            };
            let message = match message {
                Err(RunnerError::Exited(_)) if cancelled => return Ok(Ending::Cancelled),
                other => other?,
            };
            match message {
                WorkerMessage::Response(response) => {
                    let id = response.id;
                    if let Err(err) = response.into_result()
                        && id == Some(start_id)
                    {
                        return Err(RunnerError::Refused(err.message));
                    }
                }
                WorkerMessage::Event(params) => {
                    let seq = u32::try_from(events.len()).unwrap_or(u32::MAX);
                    if params.run_id != run_id || params.seq != seq {
                        return Err(RunnerError::Protocol("events are out of order".into()));
                    }
                    if seq >= limits.events {
                        return Err(RunnerError::TooManyEvents(limits.events));
                    }
                    let escaped = match &params.event {
                        // An answer proves that the request got out.
                        RunEvent::Response { url, .. } if !allowlist.allows(url) => {
                            Some(redact_url(url))
                        }
                        _ => None,
                    };
                    on_event(RecordedEvent {
                        seq,
                        at_ms: params.at_ms,
                        event: params.event.clone().redacted(),
                    })
                    .map_err(RunnerError::Storage)?;
                    events.push(params.event);
                    if let Some(url) = escaped {
                        return Err(RunnerError::Escaped(url));
                    }
                }
                WorkerMessage::Finished(params) => {
                    if params.run_id != run_id {
                        return Err(RunnerError::Protocol("another run finished".into()));
                    }
                    if cancelled {
                        return Ok(Ending::Cancelled);
                    }
                    return match params.outcome {
                        RunOutcome::Completed => match find_escape(events, &allowlist) {
                            Some(url) => Err(RunnerError::Escaped(redact_url(url))),
                            None => Ok(Ending::Completed),
                        },
                        RunOutcome::Cancelled => Err(RunnerError::Protocol(
                            "the run stopped without being asked to".into(),
                        )),
                        RunOutcome::Broken => Err(RunnerError::Broken(
                            params
                                .message
                                .unwrap_or_else(|| "The run could not continue.".into()),
                        )),
                    };
                }
            }
        }
    }

    /// The handshake: both sides must speak the same protocol version.
    async fn hello(&mut self) -> Result<(), RunnerError> {
        let params = HelloParams {
            protocol: PROTOCOL_VERSION,
        };
        self.send(methods::HELLO, params).await?;
        let WorkerMessage::Response(response) = self.next_message().await? else {
            return Err(RunnerError::Protocol("expected the handshake".into()));
        };
        let result = response
            .into_result()
            .map_err(|err| RunnerError::Handshake(err.message))?;
        let hello: HelloResult =
            serde_json::from_value(result).map_err(|err| RunnerError::Protocol(err.to_string()))?;
        if hello.protocol != PROTOCOL_VERSION {
            return Err(RunnerError::Handshake(format!(
                "protocol {} and {PROTOCOL_VERSION}",
                hello.protocol
            )));
        }
        Ok(())
    }

    async fn send<P: Serialize>(&mut self, method: &str, params: P) -> Result<u64, RunnerError> {
        let id = self.next_id;
        self.next_id += 1;
        let line = to_line(&Request::new(id, method, params))
            .map_err(|err| RunnerError::Protocol(err.to_string()))?;
        let written = async {
            self.stdin.write_all(line.as_bytes()).await?;
            self.stdin.flush().await
        };
        match written.await {
            Ok(()) => Ok(id),
            Err(_) => Err(self.exited().await),
        }
    }

    async fn next_message(&mut self) -> Result<WorkerMessage, RunnerError> {
        match self.lines.next_line().await {
            Ok(Some(line)) => {
                parse_worker_line(&line).map_err(|err| RunnerError::Protocol(err.to_string()))
            }
            Ok(None) => Err(self.exited().await),
            Err(err) => Err(RunnerError::Protocol(err.to_string())),
        }
    }

    /// Describes a worker that closed its output.
    async fn exited(&mut self) -> RunnerError {
        let status = match timeout(Duration::from_secs(1), self.child.wait()).await {
            Ok(Ok(status)) => format!("It ended with {status}."),
            _ => String::from("It closed its output."),
        };
        RunnerError::Exited(status)
    }

    /// Ends the process: politely if it still behaves, by force otherwise.
    async fn stop(mut self, grace: Duration, polite: bool) {
        if polite {
            let _ = self.send(methods::SHUTDOWN, serde_json::json!({})).await;
        }
        // Closing stdin also tells the worker to close the browser and exit.
        drop(self.stdin);
        if timeout(grace, self.child.wait()).await.is_err() {
            let _ = self.child.kill().await;
        }
    }
}
