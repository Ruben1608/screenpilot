# Fixture LMS Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A small local LMS with known, planted bugs that ScreenPilot can be tested against.

**Architecture:** One Node HTTP handler serves plain HTML. A `bugs` flag switches every planted bug on or off. Forms are scored on the server, so most behavior is testable with `fetch`, without a browser. A second port plays the "other origin".

**Tech Stack:** Node 26 (runs TypeScript directly), TypeScript, vitest. No runtime dependencies.

**Spec:** `docs/superpowers/specs/2026-12-15-stage-4-first-run-design.md`, section "Fixture LMS (PR 1)"

## Global Constraints

- Branch `stage-4/fixture-lms`. Never push to `main`. Conventional Commits.
- Dev dependencies use the versions already in `worker/package.json`: `@types/node` 26.6.12, `typescript` ~6.0.3, `vitest` 5.1.2.
- Only erasable TypeScript syntax (no enums, no parameter properties), because Node strips types and does not compile.
- Ports: 5173 for the LMS, 5174 for the other origin. Loopback only, never the network.
- Deterministic: no randomness, no clock, no stored state. Tests and pages never contact the internet.
- Every page has `<html lang="en">`, a `<title>`, one `<h1>`, and `<link rel="icon" href="data:,">`, so a page has no problem except its planted one.

## Review Focus

1. A mistyped flag (`--nobugs`): must fail with usage text, not quietly serve the buggy site. Task 4.
2. `http://127.0.0.1:5173` instead of `localhost`: must work too. Task 1.
3. Port 5174 taken while 5173 is free: must fail and release 5173. Task 1.
4. A quiz submitted empty: must show `0 / 3`, not crash. Task 2.
5. A very large form body: must get 413, and the server keeps running. Task 2.

## Files

| File | Responsibility |
| --- | --- |
| `fixtures/lms/package.json`, `tsconfig.json` | Package `@screenpilot/fixture-lms`; scripts `start`, `typecheck`, `test` |
| `fixtures/lms/src/server.ts` | Ports, routing, start and stop |
| `fixtures/lms/src/pages.ts` | HTML for every page |
| `fixtures/lms/src/quiz.ts` | Questions and scoring |
| `fixtures/lms/src/main.ts` | Command line |
| `fixtures/lms/planted-bugs.json` | The list of planted bugs |
| `fixtures/lms/test/*.test.ts` | Tests, one file per task |

---

### Task 1: Server and course list

**Files:**
- Create: `fixtures/lms/package.json`, `fixtures/lms/tsconfig.json`, `fixtures/lms/src/server.ts`, `fixtures/lms/src/pages.ts`
- Modify: `pnpm-workspace.yaml` (add `fixtures/lms`), `pnpm-lock.yaml` (through `pnpm install`)
- Test: `fixtures/lms/test/server.test.ts`

**Interfaces:**
- Produces, in `server.ts`:

```ts
export interface FixtureOptions { port: number; otherPort: number; bugs: boolean }
export interface Fixture { url: string; otherUrl: string; close(): Promise<void> }
export function startFixture(options: FixtureOptions): Promise<Fixture>
```

- Produces, in `pages.ts`:

```ts
export interface PageContext { bugs: boolean; otherUrl: string }
export function layout(title: string, body: string): string
export function courseList(): string
```

- [ ] **Step 1: Create the package.** Copy `worker/tsconfig.json`, then add `"allowImportingTsExtensions": true` and `"erasableSyntaxOnly": true`. `start` is `node src/main.ts`. Run `pnpm install`.

- [ ] **Step 2: Write the failing tests** (port 0 means "any free port")

```ts
it("serves the course list with links to every page", async () => {
  const html = await (await fetch(`${fixture.url}/`)).text();
  expect(html).toContain("<h1>Courses</h1>");
  for (const path of ["/quiz", "/lessons/1", "/lessons/2", "/lessons/3", "/lessons/4", "/lessons/5", "/grades", "/login"])
    expect(html).toContain(`href="${path}"`);
});
it("answers on 127.0.0.1 as well as localhost", async () => {
  const port = new URL(fixture.url).port;
  expect((await fetch(`http://127.0.0.1:${port}/`)).status).toBe(200);
  expect((await fetch(`http://localhost:${port}/`)).status).toBe(200);
});
it("answers 404 for unknown pages and 405 for other methods", async () => {
  expect((await fetch(`${fixture.url}/nope`)).status).toBe(404);
  expect((await fetch(`${fixture.url}/`, { method: "DELETE" })).status).toBe(405);
});
it("names the busy port and releases the first one when the second is taken", async () => {
  const busy = Number(new URL(fixture.otherUrl).port);
  const free = await freePort(); // helper: listen on 127.0.0.1:0, read the port, close
  await expect(startFixture({ port: free, otherPort: busy, bugs: true })).rejects.toThrow(`Port ${busy} is already in use`);
  const again = await startFixture({ port: free, otherPort: 0, bugs: true });
  await again.close();
});
```

- [ ] **Step 3: Run** `pnpm --filter @screenpilot/fixture-lms test`. Expected: FAIL, `startFixture` is missing.

- [ ] **Step 4: Implement.** For each port, listen on `127.0.0.1` first, then on `::1` with the same port number; skip `::1` only on `EADDRNOTAVAIL` or `EAFNOSUPPORT`. `url` and `otherUrl` use the host `localhost`. `close()` also ends open keep-alive connections.

- [ ] **Step 5: Run** the tests again, then `pnpm typecheck`. Expected: PASS.

- [ ] **Step 6: Commit** `feat(fixture): add the local LMS server and course list`

### Task 2: Quiz and login forms

**Files:**
- Create: `fixtures/lms/src/quiz.ts`
- Modify: `fixtures/lms/src/pages.ts`, `fixtures/lms/src/server.ts`
- Test: `fixtures/lms/test/forms.test.ts`

**Interfaces:**
- Consumes: `startFixture`, `layout`, `PageContext`
- Produces: `export function score(answers: URLSearchParams, bugs: boolean): number` in `quiz.ts`; `quizPage(result: number | null): string` and `loginPage(error: string | null): string` in `pages.ts`

Fixed content:

| Field name | Question | Correct radio label and value | Other options |
| --- | --- | --- | --- |
| `q1` | What is the capital of France? | `Paris` | `Rome`, `Madrid` |
| `q2` | What is 7 × 8? | `56` | `54`, `63` |
| `q3` | What is the chemical formula of water? | `H2O` | `CO2`, `O2` |

Planted bug: with `bugs` on, `q3` is compared with `CO2`. The demo account is `student` / `student-demo`, printed on the login page because it protects nothing.

- [ ] **Step 1: Write the failing tests** (`post(path, fields)` sends a form with `redirect: "manual"`; `buggy` and `clean` are two running fixtures)

```ts
const correct = { q1: "Paris", q2: "56", q3: "H2O" };
it("scores a fully correct quiz 2 out of 3 when bugs are on", async () => {
  expect(await (await post(buggy, "/quiz", correct)).text()).toContain('<p role="status">2 / 3</p>');
});
it("scores it 3 out of 3 when bugs are off", async () => {
  expect(await (await post(clean, "/quiz", correct)).text()).toContain('<p role="status">3 / 3</p>');
});
it("scores an empty quiz 0 out of 3", async () => {
  expect(await (await post(clean, "/quiz", {})).text()).toContain('<p role="status">0 / 3</p>');
});
it("shows an error for a wrong password only when bugs are off", async () => {
  const wrong = { username: "student", password: "nope" };
  expect(await (await post(clean, "/login", wrong)).text()).toContain('<p role="alert">Wrong username or password.</p>');
  expect(await (await post(buggy, "/login", wrong)).text()).not.toContain('role="alert"');
});
it("sends a correct login back to the course list", async () => {
  const res = await post(clean, "/login", { username: "student", password: "student-demo" });
  expect([res.status, res.headers.get("location")]).toEqual([303, "/"]);
});
it("refuses a body over 10 kB and keeps serving", async () => {
  expect((await post(clean, "/quiz", { q1: "x".repeat(20_000) })).status).toBe(413);
  expect((await fetch(`${clean.url}/quiz`)).status).toBe(200);
});
```

- [ ] **Step 2: Run** the tests. Expected: FAIL with 404 or 405 answers.
- [ ] **Step 3: Implement.** Every radio sits in its own `<label>`, each question in a `<fieldset>` with a `<legend>`, and the button reads `Submit`. Submitted text is never echoed into a page.
- [ ] **Step 4: Run** the tests and `pnpm typecheck`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(fixture): add the quiz and login pages`

### Task 3: Lessons and grades

**Files:**
- Modify: `fixtures/lms/src/pages.ts`, `fixtures/lms/src/server.ts`
- Test: `fixtures/lms/test/lessons.test.ts`

**Interfaces:**
- Produces: `lessonPage(number: 1 | 2 | 3 | 4 | 5, context: PageContext): string` and `gradesPage(): string` in `pages.ts`

| Path | Bugs on | Bugs off |
| --- | --- | --- |
| `/lessons/1` | `<img src="/assets/diagram.svg">` and an `<input>` with no label | same, with `alt` and a `<label>` |
| `/lessons/2` | inline script: `throw new Error("Lesson 2 failed to start")` | no script |
| `/lessons/3` | inline script: `console.error("Lesson 3: progress was not saved")` | no script |
| `/lessons/4` | `<img src="/assets/missing-handout.svg" alt="Handout">`, which answers 404 | `/assets/handout.svg`, which answers 200 |
| `/lessons/5` | `<script src="{otherUrl}/widget.js">` | `<script src="/assets/widget.js">` |
| `/api/grades` | 500 `{"error":"grades unavailable"}` | 200 `[{"course":"Geography","grade":"A"}]` |

- [ ] **Step 1: Write the failing tests.** One test per table row, asserting the exact snippet or status in both modes. Two more:

```ts
it("serves a harmless script from the other origin", async () => {
  const res = await fetch(`${buggy.otherUrl}/widget.js`);
  expect([res.status, res.headers.get("content-type")]).toEqual([200, "text/javascript; charset=utf-8"]);
});
it("loads nothing that fails when bugs are off", async () => {
  for (const path of PAGES) { // every path linked from the course list, plus "/"
    const html = await (await fetch(clean.url + path)).text();
    for (const [, src] of html.matchAll(/src="([^"]+)"/g))
      expect((await fetch(new URL(src, clean.url))).status).toBe(200);
  }
});
```

- [ ] **Step 2: Run** the tests. Expected: FAIL.
- [ ] **Step 3: Implement.** `/grades` fetches `/api/grades` in an inline script. On a non-200 answer it shows `<p role="status">Grades could not be loaded.</p>` and neither throws nor logs, so the 500 stays its only problem.
- [ ] **Step 4: Run** the tests and `pnpm typecheck`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(fixture): add the lesson and grades pages`

### Task 4: Bug list, command line and docs

**Files:**
- Create: `fixtures/lms/planted-bugs.json`, `fixtures/lms/src/main.ts`
- Modify: `package.json` (script `"fixture": "pnpm --filter @screenpilot/fixture-lms start"`), `README.md`
- Test: `fixtures/lms/test/main.test.ts`

**Interfaces:**
- Produces: `planted-bugs.json`, an array of `{ "id", "page", "expectedRule", "description" }`. PR 3 compares real runs against it.

| id | page | expectedRule |
| --- | --- | --- |
| `quiz-wrong-score` | `/quiz` | `assertion_failed` |
| `lesson-missing-labels` | `/lessons/1` | `a11y_violation` |
| `lesson-uncaught-error` | `/lessons/2` | `page_error` |
| `lesson-console-error` | `/lessons/3` | `console_error` |
| `lesson-missing-handout` | `/lessons/4` | `http_4xx` |
| `lesson-external-script` | `/lessons/5` | `policy_block` |
| `grades-server-error` | `/grades` | `http_5xx` |
| `login-silent-failure` | `/login` | `null` (not covered in Stage 4) |

- [ ] **Step 1: Write the failing tests.** Start `node src/main.ts` as a child process.

```ts
it("lists each planted bug once, on a page that exists", ...)        // ids unique, pages answer 200, ids equal the table above
it("rejects an unknown flag", ...)                                    // `--nobugs`: exit code 2, stderr contains "Usage: pnpm fixture [--no-bugs]"
it("says which port is busy", ...)                                    // 5173 held by the test: exit code 1, stderr contains "Port 5173 is already in use"
```

- [ ] **Step 2: Run** the tests. Expected: FAIL.
- [ ] **Step 3: Implement.** On start, print the URL and whether bugs are on. `Ctrl+C` closes both ports.
- [ ] **Step 4: Update `README.md`:** add `pnpm fixture` to Commands, `fixtures/lms/` to Layout, and change "from Stage 4" in the password line to "when runs can log in".
- [ ] **Step 5: Run everything:** `pnpm typecheck`, `pnpm test`, then `pnpm install --frozen-lockfile`. Expected: PASS, with no lockfile change.
- [ ] **Step 6: Look at it.** Run `pnpm fixture` and open every page in a browser with the developer tools open. Each page shows its planted bug and nothing else. Repeat with `pnpm fixture --no-bugs`: no errors anywhere.
- [ ] **Step 7: Commit** `feat(fixture): add the bug list, command line and docs`
