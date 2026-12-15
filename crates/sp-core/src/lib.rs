//! ScreenPilot domain types and validation.
//!
//! This crate does no I/O and knows nothing about Tauri, so its logic is
//! unit-tested in milliseconds. Other crates depend on it, never the reverse.

pub mod project;

pub use project::{NewProject, Project, ProjectId, ValidationError};
