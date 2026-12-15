# ScreenPilot

An evidence-first QA workbench for learning platforms.

ScreenPilot is a desktop app that tests EdTech and LMS web apps you own or are authorized to test. It drives a real browser through declarative scenarios, records evidence, and reports only what that evidence supports. AI features come later and will only ever suggest; deterministic checks decide.

> **Status: Stage 4 (first runs), in progress.**
>
> - The app runs two scenarios against the practice LMS in a real browser and shows the result.
> - It cannot yet check an arbitrary URL, and it only reaches apps on your own computer.

## What works today

- A desktop window with **Projects**, **Runs** and **Settings** pages.
- Creating a project that points at an app on your own computer (`http://localhost:…` or a loopback address).
- Projects that persist in SQLite across restarts.
- Typed calls from React to Rust. The TypeScript side is generated from the Rust code.
- Running a scenario in Chromium from the **Runs** page, with its steps, what failed and what was blocked.
- Stopping a run. Runs stay in the database.
- An allowlist: a run reaches the project's own address and nothing else.

## Prerequisites (Windows 10 or 11)

1. **Microsoft C++ Build Tools.** In the Visual Studio Installer, select the "Desktop development with C++" workload.
2. **WebView2.** It is already installed on current Windows 10 and 11.
3. **Rust** via [rustup](https://rustup.rs). `rust-toolchain.toml` pins the exact Rust version, and rustup installs it the first time you build.
4. **Node.js 26.** Install [fnm](https://github.com/Schniz/fnm), then run `fnm install` and `fnm use` in this folder. Both read `.nvmrc`.
5. **pnpm 12.29.0:** `npm install -g pnpm@12.29.0`
6. **Long paths for Git** (Rust's build folders get deep): `git config --global core.longpaths true`

## Quick start

```powershell
git clone https://github.com/Ruben1608/screenpilot.git
cd screenpilot
pnpm install
pnpm --filter @screenpilot/worker exec playwright install chromium
pnpm dev
```

To see a run, start the practice LMS in a second terminal with `pnpm fixture`. Then create a project for `http://localhost:5173` and press **Run** on the Runs page.

The first `pnpm dev` compiles the Rust side and can take several minutes. Later starts take seconds.

## Commands

| Command | What it does |
| --- | --- |
| `pnpm dev` | Run the desktop app with hot reload |
| `pnpm build` | Build the Windows installer |
| `pnpm typecheck` | Type-check all TypeScript |
| `pnpm test` | Run the TypeScript tests (desktop, worker and fixture) |
| `cargo test --workspace` | Run the Rust tests and regenerate `bindings.ts` |
| `cargo fmt --all` | Format the Rust code |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lint the Rust code the way CI does |
| `pnpm fixture` | Serve the practice LMS, with its planted bugs, on `http://localhost:5173` |
| `pnpm fixture --no-bugs` | Serve the same LMS without the bugs |
| `pnpm --filter @screenpilot/worker dev` | Run the worker on its own and type JSON lines into it |

## Layout

```text
screenpilot/
├─ apps/desktop/          Tauri app
│  ├─ src/                React UI (TypeScript)
│  │  └─ lib/ipc/         generated bindings + React Query hooks
│  └─ src-tauri/          Rust shell: commands and app state
├─ crates/
│  ├─ sp-core/            domain types and validation (no I/O)
│  ├─ sp-store/           SQLite storage and migrations
│  ├─ sp-protocol/        messages between the core and the worker
│  └─ sp-runner/          starts and supervises the worker for one run
├─ worker/                Node.js browser worker (Playwright)
├─ fixtures/lms/          practice LMS with known bugs (planted-bugs.json) and the scenarios
└─ docs/
   ├─ adr/                architecture decisions and why
   └─ protocol/           the worker protocol and shared example messages
```

## How the pieces talk

```mermaid
flowchart LR
  UI["React UI<br/>(WebView2)"] -- "typed commands" --> Core["Rust core<br/>(Tauri)"]
  Core -- SQL --> DB[("SQLite")]
  Core -- "JSON-RPC over stdio" --> Worker["Node.js worker"]
  Worker -- Playwright --> Browser["Chromium"]
  Browser -- HTTP --> Target["App under test<br/>(localhost)"]
```

The Rust core decides; the worker obeys; anything the browser reports is treated as untrusted input. See [ADR 0001](docs/adr/0001-tauri-with-node-worker.md), [ADR 0002](docs/adr/0002-stdio-json-rpc-protocol.md) and [ADR 0003](docs/adr/0003-sqlite-and-hashed-files.md).

## Learning path for Rust newcomers

Read these in order. Each file is short and commented.

1. [`crates/sp-core/src/project.rs`](crates/sp-core/src/project.rs): structs, enums, `Result`, validation and unit tests.
2. [`crates/sp-store/src/lib.rs`](crates/sp-store/src/lib.rs) and its migration: error types with `thiserror`, SQLite, and a `Mutex`.
3. [`apps/desktop/src-tauri/src/commands.rs`](apps/desktop/src-tauri/src/commands.rs) and `error.rs`: Tauri commands, `async`, and turning errors into something the UI can show.
4. [`apps/desktop/src/lib/ipc/`](apps/desktop/src/lib/ipc/): how the generated TypeScript calls those commands.
5. [`crates/sp-protocol/src/lib.rs`](crates/sp-protocol/src/lib.rs) next to [`worker/src/rpc.ts`](worker/src/rpc.ts): the same protocol in Rust and in TypeScript.

Pair them with [The Rust Programming Language](https://doc.rust-lang.org/book/), chapters 3 to 6, then 9 (error handling) and 11 (tests).

## Working together

- **No direct pushes to `main`.** Every change goes on a branch, then into a pull request that the other person reviews.
- **CI must pass before merging.**
- **Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/):** `feat:`, `fix:`, `docs:`, `test:`, `refactor:`, `chore:`, `ci:`.
- **Keep the bindings in step.** When you change a Rust command or a type it uses:
  1. Run `cargo test --workspace`.
  2. Commit the regenerated `apps/desktop/src/lib/ipc/bindings.ts`. CI fails if it is stale.
- **Migrations are append-only.** Never edit a migration that has been merged: add a new one.
- **Never commit secrets.** `.env` files are ignored. Test-account passwords will live in the Windows Credential Manager when runs can log in.

## Where your data lives

On Windows the database is `%APPDATA%\dev.screenpilot.desktop\screenpilot.sqlite3`. The Settings page shows the exact path. Close the app and delete that folder to start fresh.

## Safety

ScreenPilot only tests systems you own or are authorized to test.

- **Today:** a project's base URL must be `localhost` or a loopback address, and a run cannot leave it. See [the protocol notes](docs/protocol/README.md#how-the-allowlist-is-enforced).
- **Before any remote target is allowed:**
  - an explicit authorization step,
  - the allowlist extended to that domain,
  - an audit of every URL the browser visited.

## Roadmap

| Stage | What it adds |
| --- | --- |
| 3 | Foundation (done) |
| 4 | Worker with Playwright, a local test LMS, the first real runs (this) |
| 5 | Evidence storage and reports |
| 6 | AI and context engine, after the deterministic pipeline works |
| 7 | Testing and refinement |
