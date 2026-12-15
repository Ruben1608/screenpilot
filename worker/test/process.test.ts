import { spawn } from "node:child_process";
import type { Readable } from "node:stream";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { example } from "./examples.js";

function collect(stream: Readable): Promise<string> {
  return new Promise((resolve, reject) => {
    let text = "";
    stream.setEncoding("utf8");
    stream.on("data", (chunk: string) => (text += chunk));
    stream.on("end", () => resolve(text));
    stream.on("error", reject);
  });
}

describe("the worker process", () => {
  it("prints only protocol lines on stdout, sends logs to stderr, and exits after shutdown", async () => {
    const packageDir = fileURLToPath(new URL("..", import.meta.url));
    const child = spawn(process.execPath, ["--import", "tsx", "src/main.ts"], { cwd: packageDir });
    const stdout = collect(child.stdout);
    const stderr = collect(child.stderr);
    const exitCode = new Promise<number | null>((resolve) => child.on("close", resolve));

    child.stdin.write(`${example("hello.request.json")}\n`);
    child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", id: 2, method: "worker.shutdown" })}\n`);

    expect(await exitCode).toBe(0);
    const lines = (await stdout).trim().split("\n");
    expect(lines).toHaveLength(2);
    expect(lines.map((line) => JSON.parse(line).id)).toEqual([1, 2]);
    expect(await stderr).toContain("[worker] ScreenPilot worker");
  });
});
