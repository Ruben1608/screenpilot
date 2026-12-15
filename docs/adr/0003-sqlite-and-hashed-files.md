# ADR 0003: SQLite for records, hashed files for evidence, owned by Rust

- Status: accepted
- Date: 2026-12-15

## Context

ScreenPilot keeps projects, runs and findings, plus the evidence behind each finding: screenshots, traces and DOM snapshots.

Evidence must be tamper-evident: a report has to point at exactly what was captured. The app works offline on a single computer.

## Decision

- **One SQLite database** in the app-data folder. On Windows it is `%APPDATA%\dev.screenpilot.desktop\screenpilot.sqlite3`.
  - Write-ahead logging (WAL) is on.
  - Foreign keys are enforced.
  - Tables are `STRICT`.
- **`rusqlite` with SQLite bundled**, so every computer runs the same SQLite version.
- **`rusqlite_migration`** applies SQL migrations that are compiled into the app.
- **Evidence files (Stage 5)** live under the app-data folder.
  - Each file is named by the SHA-256 hash of its content.
  - SQLite refers to the file by that hash.
- **Only the Rust core opens the database.**
  - The UI asks for data through typed commands.
  - The worker never touches storage.

## Alternatives considered

- **`tauri-plugin-sql`.** Rejected: it lets the webview run SQL directly, which breaks the rule that only the core writes records.
- **`sqlx`.** It offers async and compile-time-checked queries. Rejected for now: it needs a database, or prepared offline data, at build time, which is more to learn alongside Rust.
- **Evidence stored inside SQLite.** Backups would be simpler, but the database would grow large. Content hashes give two things for free:
  - deduplication of identical files,
  - an integrity check, since re-hashing a file proves it is unchanged.

## Consequences

- **Migrations are append-only.** Never edit a migration that has been merged; add a new file instead.
- **SQLite calls block.** Commands run them on Tauri's blocking thread pool (`spawn_blocking`), so the UI stays responsive.
- **Evidence can be verified later.** A report can prove its evidence is unchanged by hashing the files again.
