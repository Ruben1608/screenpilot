import { createInterface } from "node:readline";
import type { Readable, Writable } from "node:stream";
import { ErrorCodes, type JsonRpcRequest, type JsonRpcResponse } from "./protocol.js";

/** Handles one method. It may return a value or a promise of one. */
export type Handler = (params: unknown) => unknown;

/** Throw this from a handler to send a specific JSON-RPC error to the core. */
export class RpcError extends Error {
  readonly code: number;
  readonly data: unknown;

  constructor(code: number, message: string, data?: unknown) {
    super(message);
    this.name = "RpcError";
    this.code = code;
    this.data = data;
  }
}

/** Answers one line of input. Never throws: every failure becomes an error response. */
export async function handleLine(
  line: string,
  handlers: Record<string, Handler>,
): Promise<JsonRpcResponse> {
  let message: unknown;
  try {
    message = JSON.parse(line);
  } catch {
    return failure(null, ErrorCodes.parseError, "Parse error: the line is not valid JSON.");
  }

  if (!isRequest(message)) {
    return failure(
      idOf(message),
      ErrorCodes.invalidRequest,
      "Invalid request: expected a JSON-RPC 2.0 request with a numeric id.",
    );
  }

  const handler = handlers[message.method];
  if (!handler) {
    return failure(message.id, ErrorCodes.methodNotFound, `Unknown method: ${message.method}`);
  }

  try {
    const result = await handler(message.params);
    return { jsonrpc: "2.0", id: message.id, result: result ?? null };
  } catch (err) {
    if (err instanceof RpcError) return failure(message.id, err.code, err.message, err.data);
    const text = err instanceof Error ? err.message : String(err);
    return failure(message.id, ErrorCodes.internalError, text);
  }
}

export interface ServeOptions {
  /** Checked after each response; returning true stops the loop. */
  shouldStop?: () => boolean;
}

/**
 * Reads requests from `input`, one JSON object per line, and writes one response
 * line per request to `output`. Nothing but protocol messages may ever reach
 * `output`.
 */
export async function serve(
  input: Readable,
  output: Writable,
  handlers: Record<string, Handler>,
  options: ServeOptions = {},
): Promise<void> {
  const lines = createInterface({ input, crlfDelay: Infinity });
  for await (const line of lines) {
    if (line.trim() === "") continue;
    const response = await handleLine(line, handlers);
    output.write(`${JSON.stringify(response)}\n`);
    if (options.shouldStop?.()) {
      lines.close();
      break;
    }
  }
}

function isRequest(value: unknown): value is JsonRpcRequest {
  if (typeof value !== "object" || value === null) return false;
  const candidate = value as Record<string, unknown>;
  return (
    candidate.jsonrpc === "2.0" &&
    typeof candidate.id === "number" &&
    Number.isInteger(candidate.id) &&
    typeof candidate.method === "string"
  );
}

function idOf(value: unknown): number | null {
  if (typeof value === "object" && value !== null) {
    const id = (value as Record<string, unknown>).id;
    if (typeof id === "number") return id;
  }
  return null;
}

function failure(id: number | null, code: number, message: string, data?: unknown): JsonRpcResponse {
  const error = data === undefined ? { code, message } : { code, message, data };
  return { jsonrpc: "2.0", id, error };
}
