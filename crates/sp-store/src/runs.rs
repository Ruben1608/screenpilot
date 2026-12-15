//! Storage for runs.

use rusqlite::{OptionalExtension, Row, params};
use sp_core::{Observation, ProjectId, RunEvent, RunId, RunStatus, Scenario};
use url::Url;

use crate::{Store, StoreError, conversion_error, now_ms};

/// A stored run, without its events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRecord {
    pub id: RunId,
    pub project_name: String,
    pub base_url: Url,
    pub scenario: Scenario,
    pub status: RunStatus,
    pub error: Option<String>,
    pub started_at_ms: i64,
    pub finished_at_ms: Option<i64>,
    pub steps_started: u32,
    pub observation_count: u32,
}

const SELECT_RUN: &str = "\
    SELECT runs.id, projects.name, runs.base_url, runs.scenario_json, runs.status, runs.error, \
           runs.started_at_ms, runs.finished_at_ms, \
           (SELECT COUNT(*) FROM run_events \
             WHERE run_id = runs.id AND event_json ->> '$.type' = 'stepStarted'), \
           (SELECT COUNT(*) FROM observations WHERE run_id = runs.id) \
      FROM runs JOIN projects ON projects.id = runs.project_id";

fn read_run(row: &Row<'_>) -> rusqlite::Result<RunRecord> {
    let text = |column: usize| row.get::<_, String>(column);
    Ok(RunRecord {
        id: text(0)?.parse().map_err(|e| conversion_error(0, e))?,
        project_name: row.get(1)?,
        base_url: Url::parse(&text(2)?).map_err(|e| conversion_error(2, e))?,
        scenario: serde_json::from_str(&text(3)?).map_err(|e| conversion_error(3, e))?,
        status: text(4)?.parse().map_err(|e| conversion_error(4, e))?,
        error: row.get(5)?,
        started_at_ms: row.get(6)?,
        finished_at_ms: row.get(7)?,
        steps_started: row.get(8)?,
        observation_count: row.get(9)?,
    })
}

impl Store {
    /// Records that a run started. Returns `None` if the project does not exist.
    pub fn insert_run(
        &self,
        project_id: ProjectId,
        scenario: &Scenario,
    ) -> Result<Option<RunRecord>, StoreError> {
        let id = RunId::new();
        let inserted = self.conn()?.execute(
            "INSERT INTO runs (id, project_id, base_url, scenario_json, status, started_at_ms) \
             SELECT ?1, id, base_url, ?2, ?3, ?4 FROM projects WHERE id = ?5",
            params![
                id.to_string(),
                serde_json::to_string(scenario)?,
                RunStatus::Running.as_str(),
                now_ms(),
                project_id.to_string()
            ],
        )?;
        if inserted == 0 {
            return Ok(None);
        }
        self.get_run(id)
    }

    /// Adds one event. Pass only redacted events.
    pub fn append_run_event(
        &self,
        run_id: RunId,
        seq: u32,
        at_ms: i64,
        event: &RunEvent,
    ) -> Result<(), StoreError> {
        self.conn()?.execute(
            "INSERT INTO run_events (run_id, seq, at_ms, event_json) VALUES (?1, ?2, ?3, ?4)",
            params![
                run_id.to_string(),
                seq,
                at_ms,
                serde_json::to_string(event)?
            ],
        )?;
        Ok(())
    }

    /// Stores how a run ended, together with its observations: both or neither.
    pub fn finish_run(
        &self,
        run_id: RunId,
        status: RunStatus,
        error: Option<&str>,
        observations: &[Observation],
    ) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE runs SET status = ?2, error = ?3, finished_at_ms = ?4 WHERE id = ?1",
            params![run_id.to_string(), status.as_str(), error, now_ms()],
        )?;
        for (position, observation) in observations.iter().enumerate() {
            tx.execute(
                "INSERT INTO observations (run_id, position, rule, message, step) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    run_id.to_string(),
                    i64::try_from(position).unwrap_or(i64::MAX),
                    observation.rule.as_str(),
                    observation.message,
                    observation.step
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Marks runs that were going when the app last closed. Call at startup.
    pub fn interrupt_unfinished_runs(&self) -> Result<usize, StoreError> {
        Ok(self.conn()?.execute(
            "UPDATE runs SET status = ?1, finished_at_ms = ?2 WHERE status = ?3",
            params![
                RunStatus::Interrupted.as_str(),
                now_ms(),
                RunStatus::Running.as_str()
            ],
        )?)
    }

    /// Every run, newest first.
    pub fn list_runs(&self) -> Result<Vec<RunRecord>, StoreError> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare(&format!(
            "{SELECT_RUN} ORDER BY runs.started_at_ms DESC, runs.id DESC"
        ))?;
        let runs = stmt
            .query_map([], read_run)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(runs)
    }

    pub fn get_run(&self, id: RunId) -> Result<Option<RunRecord>, StoreError> {
        Ok(self
            .conn()?
            .query_row(
                &format!("{SELECT_RUN} WHERE runs.id = ?1"),
                [id.to_string()],
                read_run,
            )
            .optional()?)
    }

    /// What the browser reported, in order.
    pub fn run_events(&self, id: RunId) -> Result<Vec<RunEvent>, StoreError> {
        let conn = self.conn()?;
        let mut stmt =
            conn.prepare("SELECT event_json FROM run_events WHERE run_id = ?1 ORDER BY seq")?;
        let events = stmt
            .query_map([id.to_string()], |row| {
                serde_json::from_str(&row.get::<_, String>(0)?).map_err(|e| conversion_error(0, e))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(events)
    }

    pub fn run_observations(&self, id: RunId) -> Result<Vec<Observation>, StoreError> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare(
            "SELECT rule, message, step FROM observations WHERE run_id = ?1 ORDER BY position",
        )?;
        let observations = stmt
            .query_map([id.to_string()], |row| {
                Ok(Observation {
                    rule: row
                        .get::<_, String>(0)?
                        .parse()
                        .map_err(|e| conversion_error(0, e))?,
                    message: row.get(1)?,
                    step: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(observations)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sp_core::{NewProject, Rule};

    fn store_with_project() -> (Store, ProjectId) {
        let store = Store::open_in_memory().unwrap();
        let new = NewProject::parse("LMS", "http://localhost:5173").unwrap();
        let project = store.insert_project(&new).unwrap();
        (store, project.id)
    }

    fn scenario() -> Scenario {
        Scenario::parse(
            r#"{"schemaVersion":1,"id":"a","name":"A","steps":[{"action":"goto","path":"/"}]}"#,
        )
        .unwrap()
    }

    #[test]
    fn a_run_keeps_its_events_and_observations() {
        let (store, project) = store_with_project();
        let run = store.insert_run(project, &scenario()).unwrap().unwrap();
        assert_eq!(run.status, RunStatus::Running);
        assert_eq!(run.project_name, "LMS");
        assert_eq!(run.base_url.as_str(), "http://localhost:5173/");
        assert_eq!(run.scenario, scenario());

        let events = [
            RunEvent::StepStarted { index: 0 },
            RunEvent::StepFailed {
                index: 0,
                message: "no".into(),
            },
        ];
        for (seq, event) in (0..).zip(&events) {
            store.append_run_event(run.id, seq, 5, event).unwrap();
        }
        let observation = Observation {
            rule: Rule::AssertionFailed,
            message: "no".into(),
            step: Some(0),
        };
        store
            .finish_run(
                run.id,
                RunStatus::Failed,
                None,
                std::slice::from_ref(&observation),
            )
            .unwrap();

        let saved = store.get_run(run.id).unwrap().unwrap();
        assert_eq!(saved.status, RunStatus::Failed);
        assert!(saved.finished_at_ms.is_some());
        assert_eq!((saved.steps_started, saved.observation_count), (1, 1));
        assert_eq!(store.run_events(run.id).unwrap(), events);
        assert_eq!(store.run_observations(run.id).unwrap(), [observation]);
    }

    #[test]
    fn a_run_needs_an_existing_project() {
        let (store, _) = store_with_project();
        assert_eq!(
            store.insert_run(ProjectId::new(), &scenario()).unwrap(),
            None
        );
        assert!(store.list_runs().unwrap().is_empty());
    }

    #[test]
    fn only_unfinished_runs_become_interrupted() {
        let (store, project) = store_with_project();
        let done = store.insert_run(project, &scenario()).unwrap().unwrap();
        store
            .finish_run(done.id, RunStatus::Passed, None, &[])
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2));
        store.insert_run(project, &scenario()).unwrap().unwrap();
        assert_eq!(store.interrupt_unfinished_runs().unwrap(), 1);
        let statuses: Vec<RunStatus> = store
            .list_runs()
            .unwrap()
            .iter()
            .map(|run| run.status)
            .collect();
        assert_eq!(statuses, [RunStatus::Interrupted, RunStatus::Passed]);
    }
}
