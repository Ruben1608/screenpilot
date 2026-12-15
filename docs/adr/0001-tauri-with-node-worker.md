# ADR 0001: Tauri 2 app with a separate Node.js browser worker

- Status: accepted
- Date: 2026-12-15

## Context

ScreenPilot drives a real browser against an EdTech or LMS app that the user owns or is authorized to test. It records evidence and must stay trustworthy: deterministic checks decide what is a finding, and AI features may only suggest.

Both developers work on Windows, know TypeScript, and are new to Rust.

Playwright is the most complete browser automation library available to us. It offers tracing, network routing, a fake clock, accessibility snapshots and axe integration. Its first-class API is for Node.js.

## Decision

- The desktop app is built on **Tauri 2**:
  - A **Rust core** owns storage, policy, orchestration and evidence.
  - A **React UI** runs in the system webview (WebView2 on Windows).
- Browser automation runs in a **separate Node.js process** (`worker/`) that uses Playwright.
  - The core starts one worker per run and talks to it over stdio (ADR 0002).
  - The core can stop the worker at any moment.
- The app under test opens in a Chromium window that Playwright launches. It never loads in the Tauri webview, so the UI and the target never share a process, cookies or storage.
- **Rust decides, the worker obeys, and everything the browser reports is untrusted input.**

## Alternatives considered

- **Electron.** A single runtime (Node) for both the UI and automation is simpler to start with. Rejected because:
  - Electron ships its own Chromium, so installers are far larger.
  - The boundary between the UI and automation would be a coding convention, not a process boundary.
- **Rust-only automation over the Chrome DevTools Protocol.** Rejected: we would have to rebuild tracing, routing, the fake clock and the axe integration ourselves.
- **Playwright inside the Tauri process.** This would mean embedding Node in the app, and a crash in automation would take the whole app down.

## Consequences

- There are two runtimes. Developers already need Node for the UI build, plus Rust for the core.
- Installers must ship the worker, which means a bundled Node runtime as a Tauri sidecar. Packaging is settled in Milestone 4. Until then, development runs the worker from source.
- Crashes stay isolated: a stuck browser cannot freeze the UI. The core stops the worker and records the run as failed.
- The protocol between the core and the worker becomes a contract that must be versioned and tested (ADR 0002).
