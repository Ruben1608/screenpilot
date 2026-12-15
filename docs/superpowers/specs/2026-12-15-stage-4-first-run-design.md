# Stage 4 design: the first real run

- Status: approved by both co-founders on 2026-12-15 (the "Follow-up: URL check" section is a later request and still a proposal)
- Date: 2026-12-15
- Builds on: PR #1 (`stage-3/foundation`), ADRs 0001 to 0003

"Decided" marks a choice the team made. "Our call" marks a choice made while writing this, which the team can still change.

## Intent

Click **Run** and ScreenPilot opens Chromium, tests a local LMS with planted bugs, and shows the result on the Runs page. This is the first proof that the Rust core, the worker and a real browser work together, and that fixed rules, not AI, decide what is reported.

## Goals

1. A local fixture LMS whose bugs are known in advance.
2. A run that goes from the Runs page through Rust and the worker to Chromium and back.
3. The domain allowlist enforced at three points.
4. Every planted bug on the pages that need no login is reported, and a bug-free copy of the LMS reports nothing.

## Non-goals

- **Login during a run (decided).** The fixture has a login page, but Stage 4 runs do not use it. Login, Windows Credential Manager and secret redaction get their own design and pull request. `README.md` says passwords arrive "from Stage 4", so that line is updated.
- Screenshots, traces, hashed evidence files and reports (Stage 5).
- AI of any kind (Stage 6).
- Writing scenarios in the app. Stage 4 ships a fixed list.
- Remote targets. Base URLs stay on this computer.
- Running tests from an installed build. The worker runs from source until packaging is settled in Milestone 4 (ADR 0001). A release build says so instead of showing a button that does nothing.

## Anti-goals

- A run that shows "passed" when something went wrong in ScreenPilot itself.
- Calling something a "finding". Findings need stored evidence, which arrives in Stage 5. Stage 4 shows **observations**.
- A browser or Node process left running after a run ends.

## Approaches

| Approach | Trade-off |
| --- | --- |
| **1. Thin end-to-end slice, then widen (decided)** | Integration problems show up early. Pull request 2 touches every part, so it is the hardest to review. |
| 2. Layer by layer (fixture, worker, Rust, UI) | Each pull request is narrower, but nothing runs until the last one, and protocol mistakes surface late. |

## Pull requests

| PR | Content | Done when |
| --- | --- | --- |
| 1 | Fixture LMS | Each planted bug can be seen by hand, and tests pin each one |
| 2 | One scenario end to end: protocol v2, Playwright, `sp-runner`, storage, allowlist, Runs page. Rules: `assertion_failed`, `policy_block` | **Run** opens Chromium and the stored result appears in Runs; **Stop** works |
| 3 | Remaining rules: `page_error`, `console_error`, `http_5xx`, `http_4xx`, `a11y_violation` | The acceptance test below passes |

Until PR #1 is merged, these branches build on `stage-3/foundation`.

## Fixture LMS (PR 1)

- `fixtures/lms`, a workspace package with no runtime dependencies: one Node HTTP server and plain HTML. Started with `pnpm fixture`.
- Listens on `localhost:5173` only, never on the network. It fails with a clear message if the port is taken.
- Deterministic: no randomness, no clock, no stored state.
- `planted-bugs.json` lists every bug: id, page, expected rule and a description. Tests read this file.
- `pnpm fixture --no-bugs` serves the same pages without the bugs.

| Page | Planted bug | Expected rule |
| --- | --- | --- |
| `/` course list | none (control page) | none |
| `/quiz` | A fully correct quiz scores 2 out of 3 | `assertion_failed` |
| `/lessons/1` | Image without alt text, input without a label | `a11y_violation` |
| `/lessons/2` | Uncaught error while loading | `page_error` |
| `/lessons/3` | Logs a `console.error` | `console_error` |
| `/lessons/4` | Loads a handout image that returns 404 | `http_4xx` |
| `/lessons/5` | Loads a script from another origin | `policy_block` |
| `/grades` | `/api/grades` returns 500 | `http_5xx` |
| `/login` | A wrong password shows no error message | not covered in Stage 4 |

The other origin is a second loopback port (5174), served by the same command, so tests never contact the internet.

## Scenarios

Declarative JSON in `fixtures/lms/scenarios/`, compiled into the app. Rust parses them strictly: an unknown field or action is an error.

```json
{
  "schemaVersion": 1,
  "id": "quiz-smoke",
  "name": "Quiz: smoke",
  "steps": [
    { "action": "goto", "path": "/quiz" },
    { "action": "click", "target": { "role": "radio", "name": "Paris" } },
    { "action": "click", "target": { "role": "button", "name": "Submit" } },
    { "action": "expectText", "target": { "role": "status" }, "text": "3 / 3" }
  ]
}
```

- Stage 4 actions: `goto`, `click`, `fill`, `expectText`. No action runs code.
- Targets use an accessible role and name, not CSS selectors.
- `goto` takes a path, never a full URL.
- Scenarios never contain secrets.
- A step that fails (text differs, or the target never appears) gives `assertion_failed`, and the remaining steps are skipped. A `goto` that cannot connect is an `error`, not an observation.

## Protocol v2 (PR 2)

`PROTOCOL_VERSION` becomes 2 on both sides, with new shared examples.

| Message | Direction | Meaning |
| --- | --- | --- |
| `run.start` | request | Run id, run folder, base URL, allowed origins, scenario, headless flag. The worker checks it and answers `{ "accepted": true }` **at once**. |
| `run.cancel` | request | Stop the run and close the browser. |
| `run.event` | notification | Run id, sequence number, time, and one event: step started, step finished, or a signal. |
| `run.finished` | notification | Run id and how the run ended. Always the last message of a run. |

`serve()` in `worker/src/rpc.ts` waits for each handler before it reads the next line. `run.start` must therefore return before the browser work starts, or `run.cancel` would wait for the whole run. All output goes through one writer, so lines never mix.

The worker reports **signals**: facts such as "response 500 from this URL". It never decides what they mean.

## Rust side (PR 2)

- **`sp-core`** gets the scenario types, the allowlist check and the rules. The rules are a pure function from events to observations, tested without a browser.
- **`sp-runner`** (new crate) starts and supervises the worker. It does not depend on Tauri, so tests can use a fake worker.
- **`sp-store`** gets migration `0002`: `runs`, `run_events` and `observations`. A run stores a copy of its scenario and base URL, so old runs stay readable after either changes.

Supervision (limits are our call):

- One run at a time, one worker per run.
- Limits: 10 s for the handshake, 10 s per step, 2 min per run. After **Stop**, the worker gets 5 s before it is killed.
- The core starts `node` directly, not through `pnpm`, so it kills the right process. No extra console window appears on Windows.
- Output that is not valid protocol ends the run as `error`.
- Event limit: 1,000 per run. A run that goes over it ends as `error`, because part of it was not seen. Text from the page is cut at 2,000 characters.
- At startup, runs still marked `running` become `interrupted`.

| Status | Meaning |
| --- | --- |
| `running` | In progress |
| `passed` | Every step ran and no failing rule matched |
| `failed` | At least one failing rule matched |
| `error` | ScreenPilot could not finish or trust the run; the reason is shown |
| `cancelled` | Stopped by the user |
| `interrupted` | The app closed during the run |

## Rules

| Rule | Fails the run |
| --- | --- |
| `assertion_failed`, `page_error`, `console_error`, `http_5xx` | yes |
| `a11y_violation` | yes for serious and critical; otherwise shown only |
| `http_4xx`, `policy_block` | no, shown only |

One cause gives one observation. Chromium also logs a console error for a failed or blocked request, so a console error that only repeats a known request failure is kept as an event but not reported twice.

The accessibility check (PR 3) runs once after each `goto`. Which rules fail a run is our call.

## Allowlist

The allowlist holds one origin: the project's base URL (scheme, host and port).

1. **Before the run (Rust).** The base URL must be loopback, and every `goto` must resolve to the allowed origin. Otherwise no worker starts.
2. **During the run (worker).** `context.route` aborts requests to other origins and `context.routeWebSocket` closes such sockets. Contexts use `serviceWorkers: "block"`.
3. **Audit (worker reports, Rust decides).** The worker reports the URL of every request. Rust checks each one on arrival and again at the end.

**Known gap in layer 2.** Playwright 1.66 documents for `page.route` that the handler "will only be called for the first url if the response is a redirect". We assume `context.route` behaves the same, and a PR 2 test confirms it. An allowed page could therefore redirect the browser to another origin. Layer 3 stops the run as soon as it sees this and marks it `error`, but the redirected request may already have been sent. PR 2 also tests whether Chromium's `--host-resolver-rules` can refuse other hosts outright, and adopts it only if the test proves it works.

## Interface (PR 2)

```text
Runs                  [lms v] [Quiz: smoke v] [Run]

* Running   Quiz: smoke   step 2/4          [Stop]
x Failed    Quiz: smoke   1 observation     9:41 PM
```

- Opening a run shows its steps, observations and blocked requests.
- Commands: `list_scenarios`, `start_run`, `cancel_run`, `list_runs`, `get_run`.
- The page refreshes every second while a run is active. SQLite stays the single source of truth, so no progress message can be lost.
- Chromium opens visibly from the app and headless in tests.
- Everything from the tested page is shown as plain text.
- **A strict Content Security Policy is part of PR 2.** The Stage 3 handoff requires it before the UI shows run data.
- Query string values are removed from URLs before they are stored.

## Error handling

Each case ends the run as `error` with a message that says what to do:

- Node or the Playwright browser is missing (shows the install command).
- The app under test is not running.
- Protocol versions differ.
- The worker crashes, hangs or prints something that is not protocol.
- A request escaped the allowlist.

## Testing

- **Fixture:** each planted bug is present, and absent with `--no-bugs`.
- **`sp-core`:** scenario parsing, allowlist and each rule.
- **`sp-runner` with a fake worker:** normal run, crash, hang, garbage output, wrong version, cancel.
- **Worker with headless Chromium:** steps, blocked request, blocked WebSocket, redirect to another origin, cancel.
- **No leftovers:** after cancel and after a forced kill, no Chromium or worker process remains.
- **Acceptance (PR 3):** all scenarios against the fixture give exactly the rules listed in `planted-bugs.json`, login excepted. With `--no-bugs`, zero observations.
- **By hand on Windows:** **Run** and **Stop** in the real app before each pull request is ready.

CI needs one new step: installing Playwright's Chromium.

## New dependencies

`playwright` 1.66.0 (PR 2) and `@axe-core/playwright` 4.14.1 (PR 3), both in `worker`. Rust adds `tokio`, which Tauri already pulls in. Playwright has no install script, so each developer runs `pnpm --filter @screenpilot/worker exec playwright install chromium` once.

## Follow-up: URL check (requested 2026-12-15, proposal)

The team asked for a checker: paste the URL of an LMS or another campus platform, and ScreenPilot reports what is wrong with it. It reuses the Stage 4 worker, rules and allowlist, so pull requests 1 to 3 do not change.

1. **PR 4: URL check for apps on this computer.** Paste a loopback URL. ScreenPilot opens that page without a scenario and applies the same rules: page errors, console errors, failed requests and accessibility.
2. **Separate design: remote sites.** Needs the safeguards that `README.md` already requires before any remote target: an explicit authorization step, a domain allowlist and an audit of every visited URL. Only sites the user owns or has permission to test.
3. **Later: platform detection** (for example Moodle or Canvas), shown as information.

The check only loads pages the way a visitor does. It does not log in, submit forms, or probe for security holes. It can report what the rules detect, not everything that is wrong with a site.

## Left to the builder

HTML and styling of the fixture, exact table columns, module layout inside `sp-runner`, message wording, and the remaining scenarios needed to reach every planted bug.
