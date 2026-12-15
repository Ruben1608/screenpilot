//! Supervision, tested against a fake worker that misbehaves on request.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sp_core::{Rule, RunEvent, RunId, RunStatus, Scenario};
use sp_runner::{Limits, RecordedEvent, RunPlan, RunReport, WorkerCommand, run_scenario};
use tokio::sync::oneshot;
use url::Url;

fn worker(mode: &str) -> WorkerCommand {
    WorkerCommand {
        program: "node".into(),
        args: vec!["fake-worker.mjs".into(), mode.into()],
        dir: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"),
    }
}

fn plan(path: &str) -> RunPlan {
    let json = format!(
        r#"{{"schemaVersion":1,"id":"a","name":"A","steps":[{{"action":"goto","path":"{path}"}}]}}"#
    );
    RunPlan {
        run_id: RunId::new(),
        base_url: Url::parse("http://localhost:5173").unwrap(),
        scenario: Scenario::parse(&json).unwrap(),
        headless: true,
        step_delay_ms: 0,
    }
}

fn limits() -> Limits {
    Limits {
        stop: Duration::from_millis(500),
        events: 20,
        ..Limits::default()
    }
}

async fn run(mode: &str) -> (RunReport, Vec<RecordedEvent>) {
    run_with(mode, &limits()).await
}

async fn run_with(mode: &str, limits: &Limits) -> (RunReport, Vec<RecordedEvent>) {
    let mut events = Vec::new();
    let (_keep, cancel) = oneshot::channel();
    let report = run_scenario(&worker(mode), &plan("/"), limits, cancel, |event| {
        events.push(event);
        Ok(())
    })
    .await;
    (report, events)
}

/// Asserts that the run is an error whose message contains `text`.
async fn expect_error(mode: &str, text: &str) {
    let (report, _) = run(mode).await;
    assert_eq!(report.status, RunStatus::Error, "{mode}: {report:?}");
    let error = report.error.unwrap();
    assert!(error.contains(text), "{mode}: {error}");
}

#[tokio::test]
async fn a_healthy_run_passes_and_secrets_are_not_recorded() {
    let (report, events) = run("passes").await;
    assert_eq!(report.status, RunStatus::Passed);
    assert_eq!(report.error, None);
    assert_eq!(
        events[1].event,
        RunEvent::Request {
            url: "http://localhost:5173/?token=REDACTED".into()
        }
    );
}

#[tokio::test]
async fn a_failed_step_fails_the_run() {
    let (report, _) = run("fails").await;
    assert_eq!(report.status, RunStatus::Failed);
    assert_eq!(report.observations[0].rule, Rule::AssertionFailed);
}

#[tokio::test]
async fn a_blocked_request_is_shown_but_does_not_fail_the_run() {
    let (report, _) = run("blocks").await;
    assert_eq!(report.status, RunStatus::Passed);
    assert_eq!(report.observations[0].rule, Rule::PolicyBlock);
}

#[tokio::test]
async fn a_request_that_got_out_makes_the_run_an_error() {
    expect_error("leaks", "outside the project").await;
    expect_error("leaks-and-answers", "outside the project").await;
}

#[tokio::test]
async fn a_worker_that_misbehaves_makes_the_run_an_error() {
    expect_error("old", "different versions").await;
    expect_error("refuses", "no thanks").await;
    expect_error("broken", "Nothing answers").await;
    expect_error("garbage", "unexpected").await;
    expect_error("skips", "out of order").await;
    expect_error("exits", "stopped by itself").await;
    expect_error("crashes", "stopped by itself").await;
    expect_error("floods", "more than 20 events").await;
}

#[tokio::test]
async fn a_worker_that_hangs_is_stopped() {
    let mut short = limits();
    short.handshake = Duration::from_millis(300);
    let (report, _) = run_with("silent", &short).await;
    assert!(report.error.unwrap().contains("did not answer in time"));

    let mut short = limits();
    short.run = Duration::from_secs(1);
    let (report, _) = run_with("hangs", &short).await;
    assert!(report.error.unwrap().contains("longer than 1 seconds"));
}

#[tokio::test]
async fn a_worker_that_will_not_exit_is_killed() {
    let started = Instant::now();
    let (report, _) = run("never-exits").await;
    assert_eq!(report.status, RunStatus::Passed);
    assert!(started.elapsed() < Duration::from_secs(8));
}

#[tokio::test]
async fn cancelling_stops_the_run_even_if_the_worker_ignores_it() {
    for mode in ["hangs", "ignores-cancel"] {
        let (stop, cancel) = oneshot::channel();
        let mut stop = Some(stop);
        let report = run_scenario(&worker(mode), &plan("/"), &limits(), cancel, |_| {
            if let Some(stop) = stop.take() {
                stop.send(()).unwrap();
            }
            Ok(())
        })
        .await;
        assert_eq!(report.status, RunStatus::Cancelled, "{mode}");
        assert_eq!(report.error, None);
    }
}

#[tokio::test]
async fn nothing_starts_when_the_scenario_leaves_the_project() {
    let (_keep, cancel) = oneshot::channel();
    let missing = WorkerCommand {
        program: "this-must-not-start".into(),
        args: vec![],
        dir: PathBuf::from("."),
    };
    let report = run_scenario(&missing, &plan("//example.com/"), &limits(), cancel, |_| {
        Ok(())
    })
    .await;
    assert!(report.error.unwrap().contains("leaves the project"));
}

#[tokio::test]
async fn a_missing_node_is_explained() {
    let (_keep, cancel) = oneshot::channel();
    let missing = WorkerCommand {
        program: "node-that-does-not-exist".into(),
        args: vec![],
        dir: PathBuf::from("."),
    };
    let report = run_scenario(&missing, &plan("/"), &limits(), cancel, |_| Ok(())).await;
    assert!(report.error.unwrap().contains("Node.js was not found"));
}

#[tokio::test]
async fn a_run_that_cannot_be_saved_is_an_error() {
    let (_keep, cancel) = oneshot::channel();
    let report = run_scenario(&worker("passes"), &plan("/"), &limits(), cancel, |_| {
        Err("disk full".into())
    })
    .await;
    assert_eq!(report.status, RunStatus::Error);
    assert!(report.error.unwrap().contains("disk full"));
}
