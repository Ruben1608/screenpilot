//! Runs, as the UI sees them, and the one run that may be active.

use std::sync::{Arc, Mutex, PoisonError};

use serde::Serialize;
use sp_core::{ProjectId, RunEvent, RunId, RunStatus, Scenario};
use sp_runner::{Limits, RunPlan, WorkerCommand, run_scenario};
use sp_store::{RunRecord, Store};
use specta::Type;
use tokio::sync::oneshot;

use crate::error::ApiError;

/// The scenarios that ship with the app.
const SCENARIOS: [&str; 2] = [
    include_str!("../../../../fixtures/lms/scenarios/quiz-smoke.json"),
    include_str!("../../../../fixtures/lms/scenarios/lesson-external-script.json"),
];

/// A pause after each step, so that a person can follow along.
const STEP_DELAY_MS: u32 = 500;

/// Whether this build can run tests. The worker runs from source until it is
/// packaged with the app (docs/adr/0001), so an installed build cannot.
pub const RUNS_AVAILABLE: bool = cfg!(debug_assertions);

pub fn scenarios() -> Result<Vec<Scenario>, ApiError> {
    SCENARIOS
        .iter()
        .map(|json| Scenario::parse(json).map_err(|err| ApiError::internal(err.to_string())))
        .collect()
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioView {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum RunStatusView {
    Running,
    Passed,
    Failed,
    Error,
    Cancelled,
    Interrupted,
}

impl From<RunStatus> for RunStatusView {
    fn from(status: RunStatus) -> Self {
        match status {
            RunStatus::Running => Self::Running,
            RunStatus::Passed => Self::Passed,
            RunStatus::Failed => Self::Failed,
            RunStatus::Error => Self::Error,
            RunStatus::Cancelled => Self::Cancelled,
            RunStatus::Interrupted => Self::Interrupted,
        }
    }
}

/// One line in the list of runs.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RunView {
    pub id: String,
    pub project_name: String,
    pub scenario_name: String,
    pub base_url: String,
    pub status: RunStatusView,
    /// Why ScreenPilot could not finish the run.
    pub error: Option<String>,
    /// Milliseconds since the Unix epoch. See `ProjectView::created_at_ms`.
    pub started_at_ms: f64,
    pub steps_started: u32,
    pub step_count: u32,
    pub observation_count: u32,
}

impl From<RunRecord> for RunView {
    fn from(run: RunRecord) -> Self {
        Self {
            id: run.id.to_string(),
            project_name: run.project_name,
            step_count: u32::try_from(run.scenario.steps.len()).unwrap_or(u32::MAX),
            scenario_name: run.scenario.name,
            base_url: run.base_url.to_string(),
            status: run.status.into(),
            error: run.error,
            started_at_ms: run.started_at_ms as f64,
            steps_started: run.steps_started,
            observation_count: run.observation_count,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum StepStatusView {
    NotRun,
    Started,
    Passed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StepView {
    pub description: String,
    pub status: StepStatusView,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ObservationView {
    pub rule: String,
    pub message: String,
    /// Counted from 1, as people do.
    pub step_number: Option<u32>,
    /// Whether this makes the run fail, or is only shown.
    pub fails_run: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RunDetailView {
    pub run: RunView,
    pub steps: Vec<StepView>,
    pub observations: Vec<ObservationView>,
}

pub fn detail(store: &Store, id: RunId) -> Result<RunDetailView, ApiError> {
    let run = store
        .get_run(id)?
        .ok_or_else(|| ApiError::validation("That run no longer exists."))?;
    let mut steps: Vec<StepView> = run
        .scenario
        .steps
        .iter()
        .map(|step| StepView {
            description: step.describe(),
            status: StepStatusView::NotRun,
        })
        .collect();
    for event in store.run_events(id)? {
        let (index, status) = match event {
            RunEvent::StepStarted { index } => (index, StepStatusView::Started),
            RunEvent::StepPassed { index } => (index, StepStatusView::Passed),
            RunEvent::StepFailed { index, .. } => (index, StepStatusView::Failed),
            _ => continue,
        };
        if let Some(step) = usize::try_from(index).ok().and_then(|i| steps.get_mut(i)) {
            step.status = status;
        }
    }
    let observations = store
        .run_observations(id)?
        .into_iter()
        .map(|observation| ObservationView {
            rule: observation.rule.as_str().to_owned(),
            message: observation.message,
            step_number: observation.step.map(|step| step + 1),
            fails_run: observation.rule.fails_run(),
        })
        .collect();
    Ok(RunDetailView {
        run: run.into(),
        steps,
        observations,
    })
}

/// The run that is going now. ScreenPilot runs one at a time.
struct Active {
    id: RunId,
    /// Taken when the user presses Stop.
    cancel: Option<oneshot::Sender<()>>,
}

/// Starts and stops runs.
#[derive(Clone)]
pub struct Runs {
    store: Arc<Store>,
    active: Arc<Mutex<Option<Active>>>,
    worker: WorkerCommand,
    /// `false` shows the browser window.
    headless: bool,
}

impl Runs {
    pub fn new(store: Arc<Store>, worker: WorkerCommand, headless: bool) -> Self {
        Self {
            store,
            active: Arc::new(Mutex::new(None)),
            worker,
            headless,
        }
    }

    /// Starts a run and returns at once. The run continues on its own thread and
    /// reports through the database.
    pub fn start(&self, project_id: ProjectId, scenario_id: &str) -> Result<RunView, ApiError> {
        let scenario = scenarios()?
            .into_iter()
            .find(|scenario| scenario.id == scenario_id)
            .ok_or_else(|| ApiError::validation("That scenario does not exist."))?;

        let mut active = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        if active.is_some() {
            return Err(ApiError::validation(
                "A run is already going. Wait for it, or stop it first.",
            ));
        }
        let run = self
            .store
            .insert_run(project_id, &scenario)?
            .ok_or_else(|| ApiError::validation("That project no longer exists."))?;
        let (cancel, cancelled) = oneshot::channel();
        let plan = RunPlan {
            run_id: run.id,
            base_url: run.base_url.clone(),
            scenario,
            headless: self.headless,
            step_delay_ms: if self.headless { 0 } else { STEP_DELAY_MS },
        };
        *active = Some(Active {
            id: run.id,
            cancel: Some(cancel),
        });
        drop(active);

        // A thread of its own, because saving events blocks.
        let runs = self.clone();
        std::thread::spawn(move || {
            // Clears `active` even if the code below panics.
            let _slot = FreeSlot(runs.active.clone());
            runs.execute(&plan, cancelled);
        });
        Ok(run.into())
    }

    fn execute(&self, plan: &RunPlan, cancelled: oneshot::Receiver<()>) {
        let save = |event: sp_runner::RecordedEvent| {
            self.store
                .append_run_event(plan.run_id, event.seq, event.at_ms, &event.event)
                .map_err(|err| err.to_string())
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        let saved = match runtime {
            Ok(runtime) => {
                let report = runtime.block_on(run_scenario(
                    &self.worker,
                    plan,
                    &Limits::default(),
                    cancelled,
                    save,
                ));
                self.store.finish_run(
                    plan.run_id,
                    report.status,
                    report.error.as_deref(),
                    &report.observations,
                )
            }
            Err(err) => {
                let message = format!("The run could not start: {err}");
                self.store
                    .finish_run(plan.run_id, RunStatus::Error, Some(&message), &[])
            }
        };
        if let Err(err) = saved {
            // The next start of the app marks this run as interrupted.
            eprintln!("could not save the end of run {}: {err}", plan.run_id);
        }
    }

    /// Asks the active run to stop. Does nothing if it has just ended.
    pub fn cancel(&self, id: RunId) {
        let mut active = self.active.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(run) = active.as_mut().filter(|run| run.id == id)
            && let Some(cancel) = run.cancel.take()
        {
            let _ = cancel.send(());
        }
    }
}

/// Makes room for the next run when dropped.
struct FreeSlot(Arc<Mutex<Option<Active>>>);

impl Drop for FreeSlot {
    fn drop(&mut self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sp_core::NewProject;
    use std::time::{Duration, Instant};

    #[test]
    fn bundled_scenarios_are_valid() {
        assert_eq!(scenarios().unwrap().len(), SCENARIOS.len());
    }

    fn runs_with_worker(mode: &str) -> (Runs, ProjectId) {
        let store = Arc::new(Store::open_in_memory().unwrap());
        let new = NewProject::parse("LMS", "http://localhost:5173").unwrap();
        let project = store.insert_project(&new).unwrap();
        let worker = WorkerCommand {
            program: "node".into(),
            args: vec!["fake-worker.mjs".into(), mode.into()],
            dir: concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../crates/sp-runner/tests"
            )
            .into(),
        };
        (Runs::new(store, worker, true), project.id)
    }

    /// Waits until no run is active, then returns the run's details.
    fn wait(runs: &Runs, id: &str) -> RunDetailView {
        let started = Instant::now();
        while runs.active.lock().unwrap().is_some() {
            assert!(
                started.elapsed() < Duration::from_secs(20),
                "run never ended"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
        detail(&runs.store, id.parse().unwrap()).unwrap()
    }

    #[test]
    fn a_run_is_saved_from_start_to_finish() {
        let (runs, project) = runs_with_worker("fails");
        let run = runs.start(project, "quiz-smoke").unwrap();
        assert_eq!(run.status, RunStatusView::Running);
        let detail = wait(&runs, &run.id);
        assert_eq!(detail.run.status, RunStatusView::Failed);
        assert_eq!(detail.steps[0].status, StepStatusView::Failed);
        assert_eq!(detail.steps[1].status, StepStatusView::NotRun);
        assert_eq!(detail.observations[0].rule, "assertion_failed");
        assert_eq!(detail.observations[0].step_number, Some(1));
    }

    #[test]
    fn only_one_run_at_a_time_and_stop_makes_room() {
        let (runs, project) = runs_with_worker("hangs");
        let run = runs.start(project, "quiz-smoke").unwrap();
        let refused = runs.start(project, "quiz-smoke").unwrap_err();
        assert!(refused.message.contains("already going"));
        runs.cancel(run.id.parse().unwrap());
        assert_eq!(wait(&runs, &run.id).run.status, RunStatusView::Cancelled);
        let next = runs.start(project, "quiz-smoke").unwrap();
        runs.cancel(next.id.parse().unwrap());
        wait(&runs, &next.id);
        assert_eq!(runs.store.list_runs().unwrap().len(), 2);
    }

    #[test]
    fn unknown_projects_and_scenarios_are_refused() {
        let (runs, project) = runs_with_worker("passes");
        assert!(runs.start(project, "nope").is_err());
        assert!(runs.start(ProjectId::new(), "quiz-smoke").is_err());
        // Neither attempt may block the next run.
        assert!(runs.active.lock().unwrap().is_none());
    }
}
