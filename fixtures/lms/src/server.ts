// Ports, routing, start and stop. Listens on loopback only, never the network.
import { createServer, type IncomingMessage, type RequestListener, type Server, type ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";
import { courseList, gradesPage, layout, lessonPage, loginPage, quizPage, type LessonNumber, type PageContext } from "./pages.ts";
import { score } from "./quiz.ts";

export interface FixtureOptions {
  /** Port of the LMS. 0 picks any free port. */
  port: number;
  /** Port of the second origin. 0 picks any free port. */
  otherPort: number;
  /** Whether the planted bugs are switched on. */
  bugs: boolean;
}

export interface Fixture {
  url: string;
  otherUrl: string;
  close(): Promise<void>;
}

/** Starts the LMS and the second origin. If either port fails, neither stays open. */
export async function startFixture(options: FixtureOptions): Promise<Fixture> {
  const context: PageContext = { bugs: options.bugs, otherUrl: "" };
  // The LMS port comes first, so a second start names the port people know.
  const lms = await listen(options.port, (req, res) => {
    handleLms(req, res, context).catch((err: unknown) => {
      console.error("[fixture]", err);
      res.destroy();
    });
  });
  try {
    const other = await listen(options.otherPort, (req, res) => {
      if (req.url === "/widget.js") return send(res, 200, "text/javascript", WIDGET);
      send(res, 404, "text/plain", "Not found");
    });
    context.otherUrl = `http://localhost:${other.port}`;
    return {
      url: `http://localhost:${lms.port}`,
      otherUrl: context.otherUrl,
      close: async () => {
        await Promise.all([lms.close(), other.close()]);
      },
    };
  } catch (err) {
    await lms.close();
    throw err;
  }
}

const WIDGET = "document.documentElement.dataset.widget = 'loaded';\n";

const svg = (label: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="320" height="120"><rect width="320" height="120" fill="#e8eef7"/><text x="20" y="65" font-family="sans-serif" fill="#1a1a1a">${label}</text></svg>`;

const ASSETS: Record<string, { type: string; body: string }> = {
  "/assets/diagram.svg": { type: "image/svg+xml", body: svg("Rain, rivers, sea, clouds") },
  "/assets/handout.svg": { type: "image/svg+xml", body: svg("Handout") },
  "/assets/widget.js": { type: "text/javascript", body: WIDGET },
};

/** The page at a path, or null if there is none. */
function page(pathname: string, context: PageContext): string | null {
  const lesson = /^\/lessons\/([1-5])$/.exec(pathname);
  if (lesson) return lessonPage(Number(lesson[1]) as LessonNumber, context);
  switch (pathname) {
    case "/":
      return courseList();
    case "/quiz":
      return quizPage(null);
    case "/grades":
      return gradesPage();
    case "/login":
      return loginPage(null);
    default:
      return null;
  }
}

async function handleLms(req: IncomingMessage, res: ServerResponse, context: PageContext): Promise<void> {
  const { pathname } = new URL(req.url ?? "/", "http://localhost");
  const isRead = req.method === "GET" || req.method === "HEAD";

  const asset = Object.hasOwn(ASSETS, pathname) ? ASSETS[pathname] : undefined;
  if (isRead && asset) return send(res, 200, asset.type, asset.body);
  if (isRead && pathname === "/api/grades") {
    // Planted bug: the API always fails.
    return context.bugs
      ? json(res, 500, { error: "grades unavailable" })
      : json(res, 200, [{ course: "Geography", grade: "A" }]);
  }

  const body = page(pathname, context);
  if (body === null) return html(res, 404, layout("Page not found", "<p>This page does not exist.</p>"));
  if (isRead) return html(res, 200, body);

  const isForm = pathname === "/quiz" || pathname === "/login";
  if (req.method !== "POST" || !isForm) return send(res, 405, "text/plain", "Method not allowed");

  const form = await readForm(req);
  if (form === null) return send(res, 413, "text/plain", "The form is too large");
  if (pathname === "/quiz") return html(res, 200, quizPage(score(form, context.bugs)));
  if (form.get("username") === "student" && form.get("password") === "student-demo") {
    res.writeHead(303, { location: "/" });
    res.end();
    return;
  }
  // Planted bug: the form comes back without saying why.
  html(res, 200, loginPage(context.bugs ? null : "Wrong username or password."));
}

const MAX_FORM_BYTES = 10_000;

/** Reads a submitted form, or returns null if it is too large. */
async function readForm(req: IncomingMessage): Promise<URLSearchParams | null> {
  const chunks: Buffer[] = [];
  let size = 0;
  // Read to the end even when it is too large, so the client gets the answer
  // instead of a dropped connection.
  for await (const chunk of req as AsyncIterable<Buffer>) {
    size += chunk.length;
    if (size <= MAX_FORM_BYTES) chunks.push(chunk);
  }
  return size > MAX_FORM_BYTES ? null : new URLSearchParams(Buffer.concat(chunks).toString("utf8"));
}

function json(res: ServerResponse, status: number, value: unknown): void {
  send(res, status, "application/json", JSON.stringify(value));
}

function html(res: ServerResponse, status: number, body: string): void {
  send(res, status, "text/html", body);
}

function send(res: ServerResponse, status: number, type: string, body: string): void {
  res.writeHead(status, { "content-type": `${type}; charset=utf-8`, "cache-control": "no-store" });
  res.end(body);
}

interface Listening {
  port: number;
  close(): Promise<void>;
}

/**
 * Listens on both loopback addresses, because "localhost" can mean either one.
 * A computer without IPv6 gets IPv4 only.
 */
async function listen(port: number, handler: RequestListener): Promise<Listening> {
  const ipv4 = await bind(port, "127.0.0.1", handler);
  const servers = [ipv4];
  const actualPort = (ipv4.address() as AddressInfo).port;
  try {
    servers.push(await bind(actualPort, "::1", handler));
  } catch (err) {
    if (!["EADDRNOTAVAIL", "EAFNOSUPPORT"].includes(codeOf(err) ?? "")) {
      await stop(ipv4);
      throw err;
    }
  }
  return {
    port: actualPort,
    close: async () => {
      await Promise.all(servers.map(stop));
    },
  };
}

function bind(port: number, host: string, handler: RequestListener): Promise<Server> {
  return new Promise((resolve, reject) => {
    const server = createServer(handler);
    server.once("error", (err) => {
      reject(codeOf(err) === "EADDRINUSE" ? new PortInUseError(port) : err);
    });
    server.listen(port, host, () => resolve(server));
  });
}

/** A port the fixture needs is taken. The message is written for the terminal. */
export class PortInUseError extends Error {
  constructor(port: number) {
    super(`Port ${port} is already in use. Stop the program that uses it, then try again.`);
    this.name = "PortInUseError";
  }
}

function stop(server: Server): Promise<void> {
  return new Promise((resolve) => {
    server.close(() => resolve());
    server.closeAllConnections();
  });
}

function codeOf(err: unknown): string | undefined {
  return (err as NodeJS.ErrnoException).code;
}
