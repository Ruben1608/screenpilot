use std::path::PathBuf;
use std::sync::Arc;

use sp_store::Store;
use tauri::{AppHandle, Manager};

/// Shared by every command. Tauri keeps one instance for the app's lifetime.
pub struct AppState {
    /// `Arc` lets a command hand the store to a background thread.
    pub store: Arc<Store>,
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
        let store = Store::open(&database_path)?;
        Ok(Self {
            store: Arc::new(store),
            data_dir,
            database_path,
        })
    }
}
