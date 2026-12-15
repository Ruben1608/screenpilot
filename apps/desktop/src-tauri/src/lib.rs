//! ScreenPilot desktop shell (Tauri 2).
//!
//! This crate stays thin: commands translate between the UI and the `sp-*`
//! crates and hold no business logic of their own (docs/adr/0001).

mod commands;
mod error;
mod runs;
mod state;

use tauri::Manager;
use tauri_specta::{Builder, ErrorHandlingMode, collect_commands};

/// Where the generated TypeScript bindings live, relative to this crate.
const BINDINGS_PATH: &str = "../src/lib/ipc/bindings.ts";

/// Every command the UI may call. `run` and the bindings test share this list,
/// so the TypeScript file always matches what the app registers.
fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        // A failed command resolves to `{ status: "error", error: ApiError }`
        // instead of rejecting, so TypeScript knows the error's exact shape.
        .error_handling(ErrorHandlingMode::Result)
        .commands(collect_commands![
            commands::app_info,
            commands::list_projects,
            commands::create_project,
            commands::list_scenarios,
            commands::start_run,
            commands::cancel_run,
            commands::list_runs,
            commands::get_run,
        ])
}

fn export_bindings(builder: &Builder<tauri::Wry>) {
    builder
        .export(specta_typescript::Typescript::default(), BINDINGS_PATH)
        .expect("failed to export TypeScript bindings");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();

    // Debug builds refresh the bindings on every start, so `pnpm dev` keeps the
    // TypeScript side in step with Rust.
    #[cfg(debug_assertions)]
    export_bindings(&builder);

    tauri::Builder::default()
        .invoke_handler(builder.invoke_handler())
        .setup(|app| {
            let state = state::AppState::open(app.handle())?;
            app.manage(state);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running ScreenPilot");
}

#[cfg(test)]
mod tests {
    /// `cargo test` regenerates the bindings; CI fails if the committed file is stale.
    #[test]
    fn typescript_bindings_are_exported() {
        super::export_bindings(&super::specta_builder());
    }
}
