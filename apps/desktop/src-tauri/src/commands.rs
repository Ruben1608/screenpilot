//! The commands the UI can call.
//!
//! Each one is typed end to end: tauri-specta generates
//! `src/lib/ipc/bindings.ts` from these signatures, so a renamed field breaks
//! the TypeScript build instead of failing silently at runtime.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, State};

use crate::error::ApiError;
use crate::runs::{self, RUNS_AVAILABLE, RunDetailView, RunView, ScenarioView};
use crate::state::AppState;

/// A project as the UI sees it.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    pub id: String,
    pub name: String,
    pub base_url: String,
    /// Milliseconds since the Unix epoch. Sent as an `f64` because Specta will
    /// not export an `i64`: JavaScript numbers cannot hold every `i64` exactly.
    /// TypeScript sees `number | null`, since JSON writes NaN as `null`; a real
    /// timestamp is never NaN, but the UI still handles the `null` case.
    pub created_at_ms: f64,
}

impl From<sp_core::Project> for ProjectView {
    fn from(project: sp_core::Project) -> Self {
        Self {
            id: project.id.to_string(),
            name: project.name,
            base_url: project.base_url.to_string(),
            created_at_ms: project.created_at_ms as f64,
        }
    }
}

/// What the "New project" form sends.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NewProjectInput {
    pub name: String,
    pub base_url: String,
}

/// Facts shown on the Settings page.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub data_dir: String,
    pub database_path: String,
    pub worker_protocol: u32,
    /// `false` in an installed build, until the worker is packaged with it.
    pub runs_available: bool,
}

#[tauri::command]
pub fn app_info(app: AppHandle, state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        data_dir: state.data_dir.display().to_string(),
        database_path: state.database_path.display().to_string(),
        worker_protocol: sp_protocol::PROTOCOL_VERSION,
        runs_available: RUNS_AVAILABLE,
    }
}

#[tauri::command]
pub async fn list_projects(state: State<'_, AppState>) -> Result<Vec<ProjectView>, ApiError> {
    let store = state.store.clone();
    let projects = blocking(move || store.list_projects()).await?;
    Ok(projects.into_iter().map(ProjectView::from).collect())
}

#[tauri::command]
pub async fn create_project(
    state: State<'_, AppState>,
    input: NewProjectInput,
) -> Result<ProjectView, ApiError> {
    // Validate before any I/O, so bad input never reaches the database.
    let new = sp_core::NewProject::parse(&input.name, &input.base_url)?;
    let store = state.store.clone();
    let project = blocking(move || store.insert_project(&new)).await?;
    Ok(project.into())
}

/// The scenarios that ship with the app.
#[tauri::command]
pub fn list_scenarios() -> Result<Vec<ScenarioView>, ApiError> {
    Ok(runs::scenarios()?
        .into_iter()
        .map(|scenario| ScenarioView {
            id: scenario.id,
            name: scenario.name,
        })
        .collect())
}

/// Starts a run and returns at once. The UI follows it with `list_runs`.
#[tauri::command]
pub async fn start_run(
    state: State<'_, AppState>,
    project_id: String,
    scenario_id: String,
) -> Result<RunView, ApiError> {
    if !RUNS_AVAILABLE {
        return Err(ApiError::validation(
            "Tests cannot run from an installed build yet. Start the app with `pnpm dev`.",
        ));
    }
    let project_id = project_id
        .parse()
        .map_err(|_| ApiError::validation("Choose a project first."))?;
    let runs = state.runs.clone();
    blocking(move || runs.start(project_id, &scenario_id)).await
}

#[tauri::command]
pub fn cancel_run(state: State<'_, AppState>, run_id: String) -> Result<(), ApiError> {
    state.runs.cancel(parse_run_id(&run_id)?);
    Ok(())
}

#[tauri::command]
pub async fn list_runs(state: State<'_, AppState>) -> Result<Vec<RunView>, ApiError> {
    let store = state.store.clone();
    let runs = blocking(move || store.list_runs()).await?;
    Ok(runs.into_iter().map(RunView::from).collect())
}

#[tauri::command]
pub async fn get_run(
    state: State<'_, AppState>,
    run_id: String,
) -> Result<RunDetailView, ApiError> {
    let id = parse_run_id(&run_id)?;
    let store = state.store.clone();
    blocking(move || runs::detail(&store, id)).await
}

fn parse_run_id(id: &str) -> Result<sp_core::RunId, ApiError> {
    id.parse()
        .map_err(|_| ApiError::validation("That run no longer exists."))
}

/// Runs blocking work, such as SQLite calls, on a thread meant for blocking, so
/// the async runtime that serves the UI stays responsive.
async fn blocking<T, E>(work: impl FnOnce() -> Result<T, E> + Send + 'static) -> Result<T, ApiError>
where
    T: Send + 'static,
    E: Into<ApiError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|err| ApiError::internal(format!("A background task failed: {err}")))?
        .map_err(Into::into)
}
