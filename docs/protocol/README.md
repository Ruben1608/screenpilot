# Worker protocol

This is how the Rust core (`crates/sp-protocol`) and the browser worker (`worker/`) talk. ADR 0002 explains why it works this way.

## Framing

- JSON-RPC 2.0, one compact JSON object per line, ending in `\n`.
- **core → worker:** the worker's stdin.
- **worker → core:** the worker's stdout, which carries protocol lines and nothing else.
- **Logs:** stderr only. The core copies them into the run log.
- Blank lines are ignored.

## Lifecycle

1. The core starts the worker: `node worker/dist/main.js`, or `tsx src/main.ts` in development.
2. The core sends `worker.hello` with its protocol version.
3. The worker answers with its own version.
4. If the versions differ, the core stops: no browser starts.
5. The core sends requests. The worker answers each one exactly once, matched by `id`.
6. The core sends `worker.shutdown`. The worker answers, stops reading and exits with code 0.
7. If the worker does not exit in time, the core kills the process and records why.

## Methods

| Method | Params | Result |
| --- | --- | --- |
| `worker.hello` | `{ "protocol": 1 }` | `{ "protocol": 1, "workerVersion": "0.1.0", "nodeVersion": "v26.x.y" }` |
| `worker.shutdown` | none | `{ "ok": true }`, then the worker exits |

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
| -32000 to -32099 | Reserved for ScreenPilot's own errors (Stage 4) |

## Rules

- **Nothing but protocol lines on stdout.** `worker/src/main.ts` sends `console.log`, `console.info` and `console.debug` to stderr. `worker/test/process.test.ts` checks this against the real process.
- **Files travel by path, never by content.**
  - The core creates a run folder and passes its path.
  - The worker writes screenshots, traces and snapshots into it, and replies with relative paths.
  - The core hashes and stores the files.
- **The core is the authority.**
  - The worker never decides whether something is a finding.
  - The worker never opens a URL that the core has not allowed.
- **Versioning.** Any change to a message's shape bumps `PROTOCOL_VERSION` in both `sp-protocol` and `worker/src/protocol.ts`, in the same pull request as the updated examples.

## Draft for Stage 4 (not implemented)

Stage 4 adds one run per worker.

- **Starting a run.** `run.start` carries:
  - the run folder,
  - the project's base URL,
  - the domain allowlist,
  - a scenario: declarative steps, never code.
- **Progress.** The worker reports progress as notifications (messages without an `id`), such as `run.event`, and ends with `run.finished`.

The Stage 2 probes with Playwright 1.66 shape this design:

- **Traces store the values typed by `fill()`**, passwords included. So login steps run with tracing paused, and scenarios can never contain secrets.
- **Accessibility snapshots print field values**, passwords included. So snapshots are redacted before they are stored.
- **A request blocked by the allowlist also logs a console error** ("Failed to load resource: net::ERR_BLOCKED_BY_CLIENT.Inspector" in Chrome 158). The worker reports these as `policy_block`, not `console_error`.
- **An error thrown inside a fake-clock timer rejects `clock.runFor`** instead of firing `pageerror`. The worker catches the rejection and reports it as `page_error`.
