import { readFileSync } from "node:fs";
import { createServer, type RequestListener, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { afterAll, afterEach, beforeAll, describe, expect, it } from "vitest";
import { startFixture, type Fixture } from "../../fixtures/lms/src/server.ts";
import type { RunEvent, RunFinishedParams, Scenario, Step } from "../src/protocol.js";
import { startRun } from "../src/run.js";

const scenarioFile = (name: string): Scenario =>
  JSON.parse(readFileSync(new URL(`../../fixtures/lms/scenarios/${name}.json`, import.meta.url), "utf8"));
const withSteps = (...steps: Step[]): Scenario => ({ schemaVersion: 1, id: "test", name: "Test", steps });

function start(url: string, scenario: Scenario, onEvent: (event: RunEvent) => void = () => {}) {
  const events: RunEvent[] = [];
  let finished: RunFinishedParams | undefined;
  const run = startRun(
    { runId: "r1", baseUrl: url, allowedOrigins: [new URL(url).origin], scenario, headless: true, stepDelayMs: 0 },
    (_method, params) => {
      if (finished) throw new Error("a message arrived after run.finished");
      if (!("event" in params)) {
        finished = params;
        return;
      }
      expect(params.seq).toBe(events.length);
      events.push(params.event);
      onEvent(params.event);
    },
  );
  return {
    cancel: () => run.cancel(),
    result: run.done.then(() => ({ events, finished })),
  };
}

const of = <T extends RunEvent["type"]>(events: RunEvent[], type: T) =>
  events.filter((event): event is Extract<RunEvent, { type: T }> => event.type === type);

describe("the practice LMS", () => {
  let buggy: Fixture;
  let clean: Fixture;
  beforeAll(async () => {
    buggy = await startFixture({ port: 0, otherPort: 0, bugs: true });
    clean = await startFixture({ port: 0, otherPort: 0, bugs: false });
  });
  afterAll(() => Promise.all([buggy.close(), clean.close()]));

  it("reports the wrong quiz score", async () => {
    const { events, finished } = await start(buggy.url, scenarioFile("quiz-smoke")).result;
    expect(finished).toEqual({ runId: "r1", outcome: "completed" });
    expect(of(events, "stepFailed")).toEqual([
      { type: "stepFailed", index: 5, message: 'Expected "3 / 3" but found "2 / 3".' },
    ]);
  }, 30_000);

  it("passes every quiz step when the bugs are off", async () => {
    const { events, finished } = await start(clean.url, scenarioFile("quiz-smoke")).result;
    expect(finished?.outcome).toBe("completed");
    expect(of(events, "stepPassed").map(({ index }) => index)).toEqual([0, 1, 2, 3, 4, 5]);
    expect(of(events, "stepFailed")).toEqual([]);
    expect(of(events, "requestBlocked")).toEqual([]);
  }, 30_000);

  it("blocks the external script once and still finishes", async () => {
    const { events, finished } = await start(buggy.url, scenarioFile("lesson-external-script")).result;
    expect(finished?.outcome).toBe("completed");
    expect(of(events, "requestBlocked")).toEqual([
      { type: "requestBlocked", url: `${buggy.otherUrl}/widget.js` },
    ]);
    expect(of(events, "stepFailed")).toEqual([]);
  }, 30_000);

  it("stops when it is cancelled", async () => {
    const steps: Step[] = [
      { action: "goto", path: "/quiz" },
      { action: "click", target: { role: "button", name: "Not there" } },
    ];
    const started = Date.now();
    const run = start(clean.url, withSteps(...steps), (event) => {
      if (event.type === "stepStarted" && event.index === 1) run.cancel();
    });
    const { finished } = await run.result;
    expect(finished).toEqual({ runId: "r1", outcome: "cancelled" });
    expect(Date.now() - started).toBeLessThan(9_000);
  }, 30_000);

  it("says what it could not find", async () => {
    const { events } = await start(
      clean.url,
      withSteps({ action: "goto", path: "/" }, { action: "expectText", target: { role: "status" }, text: "x" }),
    ).result;
    expect(of(events, "stepFailed")[0]?.message).toBe("Could not find status on the page.");
  }, 30_000);
});

describe("the allowlist", () => {
  const servers: Server[] = [];
  const listen = (handler: RequestListener): Promise<Server> =>
    new Promise((resolve) => {
      const server = createServer(handler);
      servers.push(server);
      server.listen(0, "127.0.0.1", () => resolve(server));
    });
  const portOf = (server: Server) => (server.address() as AddressInfo).port;
  afterEach(() => {
    for (const server of servers.splice(0)) {
      server.closeAllConnections();
      server.close();
    }
  });

  /** An app whose page runs `script`, plus another server that counts visits. */
  async function appWith(script: (other: string) => string) {
    const visits: string[] = [];
    const other = await listen((req, res) => {
      visits.push(req.url ?? "");
      res.setHeader("access-control-allow-origin", "*");
      res.end("other");
    });
    other.on("upgrade", (req, socket) => {
      visits.push(req.url ?? "");
      socket.destroy();
    });
    const otherUrl = `http://localhost:${portOf(other)}`;
    const app = await listen((req, res) => {
      if (req.url?.startsWith("/to/")) {
        res.writeHead(302, { location: `${otherUrl}/${req.url.slice(4)}` });
        return res.end();
      }
      res.setHeader("content-type", "text/html");
      res.end(`<p role="status">start</p><script type="module">
        const say = (text) => (document.querySelector("[role=status]").textContent = text);
        ${script(otherUrl)}
        say("done");
      </script>`);
    });
    return { url: `http://localhost:${portOf(app)}`, otherUrl, visits };
  }
  const openAndWait = withSteps(
    { action: "goto", path: "/" },
    { action: "expectText", target: { role: "status" }, text: "done" },
  );

  it.each([
    ["a direct request", (o: string) => `await fetch("${o}/direct").catch(() => {});`, "/direct"],
    ["a redirected request", () => `await fetch("/to/hidden").catch(() => {});`, "/hidden"],
    [
      "a WebSocket",
      (o: string) =>
        `await new Promise((r) => { const s = new WebSocket("${o.replace("http", "ws")}/socket"); s.onclose = s.onerror = r; });`,
      "/socket",
    ],
    ["a frame that is redirected", () => `const f = document.createElement("iframe"); f.src = "/to/frame"; document.body.append(f); await new Promise((r) => setTimeout(r, 500));`, "/frame"],
    ["a new window", (o: string) => `window.open("${o}/window"); await new Promise((r) => setTimeout(r, 500));`, "/window"],
    ["a new window that is redirected", () => `window.open("/to/popup"); await new Promise((r) => setTimeout(r, 500));`, "/popup"],
    [
      "a web worker that is redirected",
      () =>
        `const code = 'fetch("' + location.origin + '/to/worker").catch(() => {}).then(() => postMessage(1))';
        await new Promise((r) => { new Worker(URL.createObjectURL(new Blob([code]))).onmessage = r; });`,
      "/worker",
    ],
  ])("stops %s before it reaches another server", async (_name, script, path) => {
    const app = await appWith(script);
    const { events, finished } = await start(app.url, openAndWait).result;
    expect(finished?.outcome).toBe("completed");
    expect(of(events, "stepFailed")).toEqual([]);
    expect(app.visits).toEqual([]);
    expect(of(events, "requestBlocked").map(({ url }) => new URL(url).pathname)).toEqual([path]);
  }, 30_000);

  it("fails the step when a page sends the browser away", async () => {
    const app = await appWith(() => "");
    const { events } = await start(app.url, withSteps({ action: "goto", path: "/to/away" })).result;
    expect(app.visits).toEqual([]);
    expect(of(events, "stepFailed")[0]?.message).toContain("outside the project");
    expect(of(events, "requestBlocked")).toEqual([{ type: "requestBlocked", url: `${app.otherUrl}/away` }]);
  }, 30_000);

  it("says so when the app is not running", async () => {
    const server = await listen(() => {});
    const url = `http://localhost:${portOf(server)}`;
    await new Promise((resolve) => server.close(resolve));
    const { finished } = await start(url, openAndWait).result;
    expect(finished).toEqual({
      runId: "r1",
      outcome: "broken",
      message: `Nothing answers at ${url}. Start the app you want to test, then run again.`,
    });
  }, 30_000);
});
