// Mirrors crates/sp-protocol/src/lib.rs. Keep the two in step until these types
// are generated from the Rust JSON Schema (planned for Milestone 2). Both sides
// test against the same examples in docs/protocol/examples.

export const PROTOCOL_VERSION = 1;

export const Methods = {
  hello: "worker.hello",
  shutdown: "worker.shutdown",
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
