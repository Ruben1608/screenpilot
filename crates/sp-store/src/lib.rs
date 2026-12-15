//! SQLite storage for ScreenPilot.
//!
//! Only this crate talks to the database (docs/adr/0003). Its calls block, so
//! the desktop shell runs them on a background thread.

mod runs;

use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};
use rusqlite_migration::{M, Migrations};
use sp_core::{NewProject, Project, ProjectId};
use url::Url;

pub use runs::RunRecord;

/// Schema changes, applied in order. Never edit a migration that has shipped:
/// add a new one instead.
fn migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(include_str!("../migrations/0001_projects.sql")),
        M::up(include_str!("../migrations/0002_runs.sql")),
    ])
}

/// Errors from the store.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("database migration failed: {0}")]
    Migration(#[from] rusqlite_migration::Error),
    #[error("could not convert a run to JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("the database lock was poisoned by a crash in another thread")]
    Poisoned,
}

/// The local database.
///
/// One connection behind a mutex is plenty for a single desktop user, and it
/// keeps the code easy to follow.
pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    /// Opens or creates the database file and brings its schema up to date.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        Self::init(Connection::open(path)?)
    }

    /// Opens a throwaway in-memory database, for tests.
    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self, StoreError> {
        // Write-ahead logging lets readers (later, the MCP server) work while
        // the app writes. This pragma answers with the mode it switched to.
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))?;
        // SQLite leaves foreign keys off unless each connection asks for them.
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrations().to_latest(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn conn(&self) -> Result<MutexGuard<'_, Connection>, StoreError> {
        self.conn.lock().map_err(|_| StoreError::Poisoned)
    }

    /// Saves a validated project and returns it with its new id.
    pub fn insert_project(&self, new: &NewProject) -> Result<Project, StoreError> {
        let project = Project {
            id: ProjectId::new(),
            name: new.name().to_owned(),
            base_url: new.base_url().clone(),
            created_at_ms: now_ms(),
        };
        self.conn()?.execute(
            "INSERT INTO projects (id, name, base_url, created_at_ms) VALUES (?1, ?2, ?3, ?4)",
            params![
                project.id.to_string(),
                project.name,
                project.base_url.as_str(),
                project.created_at_ms
            ],
        )?;
        Ok(project)
    }

    /// Every project, newest first.
    pub fn list_projects(&self) -> Result<Vec<Project>, StoreError> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, name, base_url, created_at_ms FROM projects \
             ORDER BY created_at_ms DESC, id DESC",
        )?;
        let projects = stmt
            .query_map([], |row| {
                let id: String = row.get(0)?;
                let base_url: String = row.get(2)?;
                Ok(Project {
                    id: id.parse().map_err(|e| conversion_error(0, e))?,
                    name: row.get(1)?,
                    base_url: Url::parse(&base_url).map_err(|e| conversion_error(2, e))?,
                    created_at_ms: row.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(projects)
    }
}

/// Wraps a parse failure in rusqlite's error type, so a corrupt row surfaces as
/// a normal error instead of a panic.
fn conversion_error(
    column: usize,
    err: impl std::error::Error + Send + Sync + 'static,
) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(column, rusqlite::types::Type::Text, Box::new(err))
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local_app(name: &str) -> NewProject {
        NewProject::parse(name, "http://localhost:5173").unwrap()
    }

    #[test]
    fn migrations_are_valid() {
        migrations().validate().unwrap();
    }

    #[test]
    fn projects_come_back_newest_first() {
        let store = Store::open_in_memory().unwrap();
        let first = store.insert_project(&local_app("First")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2));
        let second = store.insert_project(&local_app("Second")).unwrap();
        assert_eq!(store.list_projects().unwrap(), vec![second, first]);
    }

    #[test]
    fn projects_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("screenpilot.sqlite3");
        let saved = Store::open(&path)
            .unwrap()
            .insert_project(&local_app("Fixture LMS"))
            .unwrap();
        let reopened = Store::open(&path).unwrap();
        assert_eq!(reopened.list_projects().unwrap(), vec![saved]);
    }
}
