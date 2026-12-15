//! ScreenPilot domain types and validation.
//!
//! This crate does no I/O and knows nothing about Tauri, so its logic is
//! unit-tested in milliseconds. Other crates depend on it, never the reverse.

pub mod allowlist;
pub mod project;
pub mod run;
pub mod scenario;

pub use allowlist::{Allowlist, redact_url};
pub use project::{NewProject, Project, ProjectId, ValidationError};
pub use run::{Observation, Rule, RunEvent, RunId, RunStatus, find_escape, observe};
pub use scenario::{Scenario, ScenarioError, Step, Target};
