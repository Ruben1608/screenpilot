// Runs one scenario in Chromium and reports what happened. It never decides
// whether something is a bug: that is the core's job.
import { chromium, errors, type Browser, type BrowserContext, type Locator, type Page } from "playwright";
import { isAllowed } from "./allowlist.js";
import {
  Notifications,
  type Notify,
  type RunEvent,
  type RunFinishedParams,
  type RunStartParams,
  type Step,
  type Target,
} from "./protocol.js";

const STEP_TIMEOUT_MS = 10_000;
/** How long expected text may take to appear. */
const EXPECT_TIMEOUT_MS = 5_000;
const MAX_TEXT = 2_000;
const INSTALL_COMMAND = "pnpm --filter @screenpilot/worker exec playwright install chromium";

export interface ActiveRun {
  runId: string;
  /** Closes the browser. The run then ends as cancelled. */
  cancel(): void;
  /** Settles after `run.finished` was sent and the browser is closed. */
  done: Promise<void>;
}

/** A step did not go as the scenario says. */
class StepFailure extends Error {}

/** The run cannot continue, through no fault of the tested page. */
class BrokenRun extends Error {}

export function startRun(params: RunStartParams, notify: Notify): ActiveRun {
  const { runId } = params;
  const cancelled = new AbortController();
  let seq = 0;
  const emit = (event: RunEvent) =>
    notify(Notifications.runEvent, { runId, seq: seq++, atMs: Date.now(), event });

  const finish = async (): Promise<void> => {
    // Let the answer to `run.start` go out before the first event.
    await new Promise((resolve) => setImmediate(resolve));
    const ending = await execute(params, emit, cancelled.signal);
    notify(Notifications.runFinished, { runId, ...ending });
  };
  return { runId, cancel: () => cancelled.abort(), done: finish() };
}

async function execute(
  params: RunStartParams,
  emit: (event: RunEvent) => void,
  cancelled: AbortSignal,
): Promise<Omit<RunFinishedParams, "runId">> {
  let browser: Browser | undefined;
  const close = () => void browser?.close().catch(() => {});
  cancelled.addEventListener("abort", close);
  try {
    browser = await launch(params);
    await guardRedirects(browser, params.allowedOrigins, emit);
    const context = await browser.newContext({ serviceWorkers: "block" });
    await watch(context, params.allowedOrigins, emit);
    const page = await context.newPage();
    await runSteps(page, params, emit, cancelled);
    return cancelled.aborted ? { outcome: "cancelled" } : { outcome: "completed" };
  } catch (err) {
    if (cancelled.aborted) return { outcome: "cancelled" };
    if (browser && !browser.isConnected()) {
      return { outcome: "broken", message: "The browser was closed before the run finished." };
    }
    console.error("[worker] run broke:", err);
    return { outcome: "broken", message: firstLine(err) };
  } finally {
    cancelled.removeEventListener("abort", close);
    await browser?.close().catch(() => {});
  }
}

async function launch({ allowedOrigins, headless }: RunStartParams): Promise<Browser> {
  const hosts = allowedOrigins.map((origin) => `EXCLUDE ${new URL(origin).hostname}`);
  try {
    return await chromium.launch({
      headless,
      // A second wall: no other computer's name or address resolves at all.
      args: [`--host-resolver-rules=${["MAP * ~NOTFOUND", ...hosts].join(" , ")}`],
    });
  } catch (err) {
    if (String(err).includes("Executable doesn't exist")) {
      throw new BrokenRun(`The test browser is not installed. Run this once: ${INSTALL_COMMAND}`);
    }
    throw err;
  }
}

/** Blocks other origins and reports every request. */
async function watch(
  context: BrowserContext,
  allowedOrigins: string[],
  emit: (event: RunEvent) => void,
): Promise<void> {
  const isWeb = (url: string) => /^https?:/.test(url);
  context.on("request", (request) => {
    if (isWeb(request.url())) emit({ type: "request", url: cut(request.url()) });
  });
  context.on("response", (response) => {
    if (isWeb(response.url())) emit({ type: "response", url: cut(response.url()), status: response.status() });
  });
  await context.route("**/*", async (route) => {
    const url = route.request().url();
    if (isAllowed(url, allowedOrigins)) return route.continue();
    emit({ type: "requestBlocked", url: cut(url) });
    return route.abort("blockedbyclient");
  });
  await context.routeWebSocket(
    (url) => !isAllowed(url.href, allowedOrigins),
    async (socket) => {
      emit({ type: "requestBlocked", url: cut(socket.url()) });
      await socket.close();
    },
  );
}

/**
 * Blocks redirects to other origins. Playwright calls a route handler only for
 * the first URL of a redirect, so this asks Chromium itself, for the whole
 * browser: pages, frames, new windows and web workers.
 */
async function guardRedirects(
  browser: Browser,
  allowedOrigins: string[],
  emit: (event: RunEvent) => void,
): Promise<void> {
  const session = await browser.newBrowserCDPSession();
  session.on("Fetch.requestPaused", ({ requestId, request }) => {
    const allowed = isAllowed(request.url, allowedOrigins);
    if (!allowed) emit({ type: "requestBlocked", url: cut(request.url) });
    const answer = allowed
      ? session.send("Fetch.continueRequest", { requestId })
      : session.send("Fetch.failRequest", { requestId, errorReason: "BlockedByClient" });
    answer.catch(() => {
      // The page went away while the request was waiting.
    });
  });
  await session.send("Fetch.enable", { patterns: [{ urlPattern: "*", requestStage: "Request" }] });
}

async function runSteps(
  page: Page,
  { scenario, baseUrl, allowedOrigins, stepDelayMs }: RunStartParams,
  emit: (event: RunEvent) => void,
  cancelled: AbortSignal,
): Promise<void> {
  page.setDefaultTimeout(STEP_TIMEOUT_MS);
  for (const [index, step] of scenario.steps.entries()) {
    if (cancelled.aborted) return;
    emit({ type: "stepStarted", index });
    try {
      await runStep(page, step, baseUrl, allowedOrigins);
    } catch (err) {
      if (!(err instanceof StepFailure)) throw err;
      emit({ type: "stepFailed", index, message: cut(err.message) });
      // Later steps depend on this one, so they would only add noise.
      await pause(stepDelayMs, cancelled);
      return;
    }
    emit({ type: "stepPassed", index });
    await pause(stepDelayMs, cancelled);
  }
}

async function runStep(page: Page, step: Step, baseUrl: string, allowedOrigins: string[]): Promise<void> {
  switch (step.action) {
    case "goto":
      return open(page, new URL(step.path, baseUrl).href, allowedOrigins);
    case "click":
      return act(step.target, page, (element) => element.click());
    case "fill":
      return act(step.target, page, (element) => element.fill(step.value));
    case "expectText":
      return expectText(page, step.target, step.text);
    default:
      throw new BrokenRun(`This worker does not know the step "${(step as { action: string }).action}".`);
  }
}

async function open(page: Page, url: string, allowedOrigins: string[]): Promise<void> {
  if (!isAllowed(url, allowedOrigins)) throw new BrokenRun("The scenario leaves the project's address.");
  try {
    await page.goto(url);
  } catch (err) {
    if (page.isClosed()) throw err;
    const text = String(err);
    if (/ERR_CONNECTION_REFUSED|ERR_CONNECTION_RESET|ERR_EMPTY_RESPONSE|ERR_ADDRESS_UNREACHABLE/.test(text)) {
      throw new BrokenRun(`Nothing answers at ${new URL(url).origin}. Start the app you want to test, then run again.`);
    }
    if (text.includes("ERR_BLOCKED_BY_CLIENT")) {
      throw new StepFailure("The page sent the browser to an address outside the project, which was blocked.");
    }
    if (err instanceof errors.TimeoutError) {
      throw new StepFailure(`The page did not finish loading within ${STEP_TIMEOUT_MS / 1000} seconds.`);
    }
    throw new StepFailure(firstLine(err));
  }
}

function find(page: Page, { role, name }: Target): Locator {
  // An unknown role finds nothing, which fails the step with a clear message.
  return page.getByRole(role as Parameters<Page["getByRole"]>[0], name === undefined ? {} : { name, exact: true });
}

const describe = ({ role, name }: Target) => (name === undefined ? role : `${role} "${name}"`);

async function act(target: Target, page: Page, action: (element: Locator) => Promise<void>): Promise<void> {
  const element = find(page, target);
  try {
    await action(element);
  } catch (err) {
    if (page.isClosed()) throw err;
    const count = await element.count();
    if (count === 0) throw new StepFailure(`Could not find ${describe(target)} on the page.`);
    if (count > 1) throw new StepFailure(`Found ${count} elements that match ${describe(target)}, expected one.`);
    throw new StepFailure(`Could not use ${describe(target)}: ${firstLine(err)}`);
  }
}

async function expectText(page: Page, target: Target, expected: string): Promise<void> {
  const element = find(page, target);
  const deadline = Date.now() + EXPECT_TIMEOUT_MS;
  let found: string[];
  do {
    found = (await element.allInnerTexts()).map((text) => text.trim());
    if (found.length === 1 && found[0] === expected) return;
    await new Promise((resolve) => setTimeout(resolve, 100));
  } while (Date.now() < deadline);

  if (found.length === 0) throw new StepFailure(`Could not find ${describe(target)} on the page.`);
  if (found.length > 1) {
    throw new StepFailure(`Found ${found.length} elements that match ${describe(target)}, expected one.`);
  }
  throw new StepFailure(`Expected "${expected}" but found "${cut(found[0] ?? "", 200)}".`);
}

function pause(ms: number, cancelled: AbortSignal): Promise<void> {
  if (ms <= 0 || cancelled.aborted) return Promise.resolve();
  return new Promise((resolve) => {
    const done = () => {
      clearTimeout(timer);
      cancelled.removeEventListener("abort", done);
      resolve();
    };
    const timer = setTimeout(done, ms);
    cancelled.addEventListener("abort", done);
  });
}

/** Text from a page can be any length, so it is cut before it is reported. */
function cut(text: string, max = MAX_TEXT): string {
  return text.length > max ? `${text.slice(0, max)}...` : text;
}

function firstLine(err: unknown): string {
  const text = err instanceof Error ? err.message : String(err);
  return cut(text.split("\n")[0] ?? text);
}
