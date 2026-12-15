import { PassThrough } from "node:stream";
import { describe, expect, it } from "vitest";
import { createHandlers } from "../src/handlers.js";
import { ErrorCodes, PROTOCOL_VERSION } from "../src/protocol.js";
import { handleLine, serve } from "../src/rpc.js";
import { example } from "./examples.js";

const handlers = () => createHandlers({ stopRequested: false }, () => {});
const request = (id: number, method: string, params?: unknown) =>
  JSON.stringify({ jsonrpc: "2.0", id, method, params });

describe("worker.hello", () => {
  it("answers the shared example request in the shared example's shape", async () => {
    const response = await handleLine(example("hello.request.json"), handlers());
    const expected = JSON.parse(example("hello.response.json"));
    expect(response.id).toBe(expected.id);
    if (!("result" in response)) throw new Error(`expected a result, got ${JSON.stringify(response)}`);
    expect(Object.keys(response.result as object).sort()).toEqual(Object.keys(expected.result).sort());
    expect((response.result as { protocol: number }).protocol).toBe(PROTOCOL_VERSION);
  });

  it("rejects a core that speaks another protocol version", async () => {
    const response = await handleLine(request(2, "worker.hello", { protocol: 99 }), handlers());
    expect(response).toMatchObject({ id: 2, error: { code: ErrorCodes.invalidParams } });
  });
});

describe("bad input", () => {
  it("answers invalid JSON with a parse error and a null id", async () => {
    const response = await handleLine("{not json", handlers());
    expect(response).toMatchObject({ id: null, error: { code: ErrorCodes.parseError } });
  });

  it("answers an object that is not a request with an invalid-request error", async () => {
    const response = await handleLine(JSON.stringify({ hello: "there" }), handlers());
    expect(response).toMatchObject({ id: null, error: { code: ErrorCodes.invalidRequest } });
  });

  it("answers an unknown method with method-not-found", async () => {
    const response = await handleLine(request(5, "worker.nope"), handlers());
    expect(response).toMatchObject({ id: 5, error: { code: ErrorCodes.methodNotFound } });
  });
});

/** Everything written to `stream` until it ends. Reading through events works the
 * same on every Node version; `stream.read()` returns one chunk at a time on Node 26. */
function collect(stream: PassThrough): Promise<string> {
  return new Promise((resolve, reject) => {
    let text = "";
    stream.setEncoding("utf8");
    stream.on("data", (chunk: string) => (text += chunk));
    stream.on("end", () => resolve(text));
    stream.on("error", reject);
  });
}

describe("serve", () => {
  it("writes one JSON line per request and stops after shutdown", async () => {
    const input = new PassThrough();
    const output = new PassThrough();
    const written = collect(output);
    const state = { stopRequested: false };
    const done = serve(input, output, createHandlers(state, () => {}), { shouldStop: () => state.stopRequested });

    input.write(`${example("hello.request.json")}\n`);
    input.write("\n"); // blank lines are ignored
    input.write(`${request(2, "worker.shutdown")}\n`);
    await done;
    output.end();

    const lines = (await written).trim().split("\n");
    expect(lines).toHaveLength(2);
    expect(lines.map((line) => JSON.parse(line).id)).toEqual([1, 2]);
    expect(state.stopRequested).toBe(true);
  });
});
