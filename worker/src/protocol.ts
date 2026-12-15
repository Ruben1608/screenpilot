// Mirrors crates/sp-protocol/src/lib.rs. Keep the two in step until these types
// are generated from the Rust JSON Schema (planned for Milestone 2). Both sides
// test against the same examples in docs/protocol/examples.

export const PROTOCOL_VERSION = 2;

export const Methods = {
  hello: "worker.hello",
  shutdown: "worker.shutdown",
  runStart: "run.start",
  runCancel: "run.cancel",
} as const;

/** Messages the worker sends without being asked. They have no id. */
export const Notifications = {
  runEvent: "run.event",
  runFinished: "run.finished",
} as const;

export const ErrorCodes = {
  parseError: -32700,
  invalidRequest: -32600,
  methodNotFound: -32601,
  invalidParams: -32602,
  internalError: -32603,
} as const;

export interface JsonRpcRequest {
  jsonrpc: "2.0";
  id: number;
  method: string;
  params?: unknown;
}

export interface JsonRpcErrorObject {
  code: number;
  message: string;
  data?: unknown;
}

export type JsonRpcResponse =
  | { jsonrpc: "2.0"; id: number | null; result: unknown }
  | { jsonrpc: "2.0"; id: number | null; error: JsonRpcErrorObject };

export interface HelloParams {
  protocol: number;
}

export interface HelloResult {
  protocol: number;
  workerVersion: string;
  nodeVersion: string;
}

export interface Target {
  role: string;
  name?: string;
}

export type Step =
  | { action: "goto"; path: string }
  | { action: "click"; target: Target }
  | { action: "fill"; target: Target; value: string }
  | { action: "expectText"; target: Target; text: string };

export interface Scenario {
  schemaVersion: number;
  id: string;
  name: string;
  steps: Step[];
}

export interface RunStartParams {
  runId: string;
  baseUrl: string;
  allowedOrigins: string[];
  scenario: Scenario;
  headless: boolean;
  stepDelayMs: number;
}

/** One fact from the browser. The core decides what it means. */
export type RunEvent =
  | { type: "stepStarted"; index: number }
  | { type: "stepPassed"; index: number }
  | { type: "stepFailed"; index: number; message: string }
  | { type: "request"; url: string }
  | { type: "requestBlocked"; url: string }
  | { type: "response"; url: string; status: number };

export interface RunEventParams {
  runId: string;
  seq: number;
  atMs: number;
  event: RunEvent;
}

export interface RunFinishedParams {
  runId: string;
  outcome: "completed" | "cancelled" | "broken";
  message?: string;
}

/** Sends a notification to the core. */
export type Notify = (method: string, params: RunEventParams | RunFinishedParams) => void;
