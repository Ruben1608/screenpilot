use std::path::PathBuf;
use std::sync::Arc;

use sp_runner::WorkerCommand;
use sp_store::Store;
use tauri::{AppHandle, Manager};

use crate::runs::Runs;

/// Shared by every command. Tauri keeps one instance for the app's lifetime.
pub struct AppState {
    /// `Arc` lets a command hand the store to a background thread.
    pub store: Arc<Store>,
    pub runs: Runs,
    pub data_dir: PathBuf,
    pub database_path: PathBuf,
}

impl AppState {
    /// Opens the database in the platform's app-data folder, for example
    /// `%APPDATA%\dev.screenpilot.desktop` on Windows.
    pub fn open(app: &AppHandle) -> Result<Self, Box<dyn std::error::Error>> {
        let data_dir = app.path().app_data_dir()?;
        std::fs::create_dir_all(&data_dir)?;
        let database_path = data_dir.join("screenpilot.sqlite3");
        let store = Arc::new(Store::open(&database_path)?);
        // Nothing can be running yet, so these were cut off when the app closed.
        store.interrupt_unfinished_runs()?;
        Ok(Self {
            runs: Runs::new(store.clone(), worker_command(), false),
            store,
            data_dir,
            database_path,
        })
    }
}

/// Starts the worker from its source folder. Node.js runs directly, not through
/// pnpm, so stopping the process stops the worker itself.
fn worker_command() -> WorkerCommand {
    WorkerCommand {
        program: "node".into(),
        args: ["--import", "tsx", "src/main.ts"].map(Into::into).into(),
        dir: concat!(env!("CARGO_MANIFEST_DIR"), "/../../../worker").into(),
    }
}
