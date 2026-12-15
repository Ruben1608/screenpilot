# Worker protocol

This is how the Rust core (`crates/sp-protocol`) and the browser worker (`worker/`) talk. ADR 0002 explains why it works this way.

## Framing

- JSON-RPC 2.0, one compact JSON object per line, ending in `\n`.
- **core → worker:** the worker's stdin.
- **worker → core:** the worker's stdout, which carries protocol lines and nothing else.
- **Logs:** stderr only. In development they appear in the terminal that runs `pnpm dev`.
- Blank lines are ignored.

## Lifecycle

1. The core starts the worker: `node --import tsx src/main.ts` in the `worker` folder. An installed build cannot run tests until the worker is packaged with it.
2. The core sends `worker.hello` with its protocol version.
3. The worker answers with its own version.
4. If the versions differ, the core stops: no browser starts.
5. The core sends requests. The worker answers each one exactly once, matched by `id`.
6. The core sends `run.start`. The worker accepts it, then reports with `run.event` notifications and ends with one `run.finished`. One worker runs one scenario.
7. The core sends `worker.shutdown`. The worker closes the browser, answers, stops reading and exits with code 0. It does the same when its stdin closes, so it leaves no browser behind if the app crashes.
8. If the worker does not exit in time, the core kills the process.

## Methods

| Method | Params | Result |
| --- | --- | --- |
| `worker.hello` | `{ "protocol": 2 }` | `{ "protocol": 2, "workerVersion": "0.1.0", "nodeVersion": "v26.x.y" }` |
| `run.start` | `runId`, `baseUrl`, `allowedOrigins`, `scenario`, `headless`, `stepDelayMs` | `{ "accepted": true }`, before the browser starts |
| `run.cancel` | `{ "runId" }` | `{ "ok": true }`, then `run.finished` with `cancelled` |
| `worker.shutdown` | none | `{ "ok": true }`, then the worker exits |

## Notifications

The worker sends these without an `id`, and the core does not answer them.

| Method | Params |
| --- | --- |
| `run.event` | `runId`, `seq` (from 0, without gaps), `atMs`, `event` |
| `run.finished` | `runId`, `outcome`, and `message` when the outcome is `broken` |

Event types: `stepStarted`, `stepPassed`, `stepFailed`, `request`, `requestBlocked`, `response`. Steps count from 0.

Outcomes: `completed` (the scenario ran to its end or to its first failed step), `cancelled`, `broken` (it could not continue). The worker never says whether a run passed: the core decides that from the events.

The files in [`examples/`](examples/) hold exact messages. Both test suites read them, so a change to a message must update these files too.

## Errors

A failed request gets `{ "jsonrpc": "2.0", "id": <id or null>, "error": { "code", "message", "data"? } }`.

| Code | Meaning |
| --- | --- |
| -32700 | The line is not valid JSON (`id` is `null`) |
| -32600 | Valid JSON, but not a JSON-RPC 2.0 request with a numeric `id` |
| -32601 | Unknown method |
| -32602 | Bad params, including a protocol version mismatch |
| -32603 | The handler failed unexpectedly |
| -32000 to -32099 | Reserved for ScreenPilot's own errors |

## Rules

- **Nothing but protocol lines on stdout.** `worker/src/main.ts` sends `console.log`, `console.info` and `console.debug` to stderr. `worker/test/process.test.ts` checks this against the real process.
- **Files travel by path, never by content.** (Stage 5; no files travel yet.)
  - The core creates a run folder and passes its path.
  - The worker writes screenshots, traces and snapshots into it, and replies with relative paths.
  - The core hashes and stores the files.
- **The core is the authority.**
  - The worker never decides whether something is a finding.
  - The worker never opens a URL that the core has not allowed.
- **Versioning.** Any change to a message's shape bumps `PROTOCOL_VERSION` in both `sp-protocol` and `worker/src/protocol.ts`, in the same pull request as the updated examples.

## How the allowlist is enforced

A run may reach one origin, the project's base URL.

1. **Before the run,** the core refuses a scenario that opens any other address.
2. **During the run,** the worker blocks every other origin. Playwright's `route` sees only the first URL of a redirect, so the worker also pauses requests with Chromium's own `Fetch` domain for the whole browser. `worker/test/run.test.ts` checks requests, redirects, frames, new windows, web workers and WebSockets against a real second server.
3. **On arrival and at the end,** the core checks every URL the worker reported. A request that left and was not blocked makes the run an `error`.

URLs lose their query values, fragment and login before they are stored.

## What the Playwright probes showed

Probes with Playwright 1.66 shape this design and the work that follows:

- **Traces store the values typed by `fill()`**, passwords included. So login steps run with tracing paused, and scenarios can never contain secrets.
- **Accessibility snapshots print field values**, passwords included. So snapshots are redacted before they are stored.
- **A request blocked by the allowlist also logs a console error** ("Failed to load resource: net::ERR_BLOCKED_BY_CLIENT.Inspector" in Chrome 158). The worker reports these as `policy_block`, not `console_error`.
- **An error thrown inside a fake-clock timer rejects `clock.runFor`** instead of firing `pageerror`. The worker catches the rejection and reports it as `page_error`.
