// Ports, routing, start and stop. Listens on loopback only, never the network.
import { createServer, type IncomingMessage, type RequestListener, type Server, type ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";
import { courseList, layout } from "./pages.ts";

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
  const other = await listen(options.otherPort, (_req, res) => send(res, 404, "text/plain", "Not found"));
  try {
    const lms = await listen(options.port, handleLms);
    return {
      url: `http://localhost:${lms.port}`,
      otherUrl: `http://localhost:${other.port}`,
      close: async () => {
        await Promise.all([lms.close(), other.close()]);
      },
    };
  } catch (err) {
    await other.close();
    throw err;
  }
}

function handleLms(req: IncomingMessage, res: ServerResponse): void {
  const { pathname } = new URL(req.url ?? "/", "http://localhost");
  const page = pathname === "/" ? courseList() : null;
  if (page === null) return html(res, 404, layout("Page not found", "<p>This page does not exist.</p>"));
  if (req.method !== "GET" && req.method !== "HEAD") return send(res, 405, "text/plain", "Method not allowed");
  html(res, 200, page);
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
