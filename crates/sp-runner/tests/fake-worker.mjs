// Stands in for the real worker, so supervision is tested without a browser.
// The first argument picks how it behaves.
import { createInterface } from "node:readline";

const mode = process.argv[2];
const send = (message) => process.stdout.write(`${JSON.stringify({ jsonrpc: "2.0", ...message })}\n`);
const OUTSIDE = "http://localhost:5174/widget.js";

if (mode === "silent") setInterval(() => {}, 1000);
else if (mode === "exits") process.exit(3);
else
  createInterface({ input: process.stdin })
    .on("line", (line) => {
      const { id, method, params } = JSON.parse(line);
      if (method === "worker.hello") {
        const protocol = mode === "old" ? 1 : params.protocol;
        return send({ id, result: { protocol, workerVersion: "0", nodeVersion: "v0" } });
      }
      if (method === "worker.shutdown") {
        send({ id, result: { ok: true } });
        if (mode !== "never-exits") process.exit(0);
        return;
      }
      const { runId } = params;
      let seq = 0;
      const event = (value) => send({ method: "run.event", params: { runId, seq: seq++, atMs: 1, event: value } });
      const finish = (outcome, message) => send({ method: "run.finished", params: { runId, outcome, message } });
      if (method === "run.cancel") {
        if (mode !== "ignores-cancel") finish("cancelled");
        return;
      }
      if (mode === "refuses") return send({ id, error: { code: -32602, message: "no thanks" } });
      send({ id, result: { accepted: true } });
      event({ type: "stepStarted", index: 0 });
      switch (mode) {
        case "passes":
        case "never-exits":
          event({ type: "request", url: "http://localhost:5173/?token=secret" });
          event({ type: "stepPassed", index: 0 });
          return finish("completed");
        case "fails":
          event({ type: "stepFailed", index: 0, message: "Expected 3, found 2" });
          return finish("completed");
        case "blocks":
          event({ type: "request", url: OUTSIDE });
          event({ type: "requestBlocked", url: OUTSIDE });
          return finish("completed");
        case "leaks":
          event({ type: "request", url: OUTSIDE });
          return finish("completed");
        case "leaks-and-answers":
          return event({ type: "response", url: OUTSIDE, status: 200 });
        case "broken":
          return finish("broken", "Nothing answers");
        case "garbage":
          return process.stdout.write("oops, a log line\n");
        case "skips":
          seq = 7;
          return event({ type: "stepPassed", index: 0 });
        case "crashes":
          return process.exit(1);
        case "floods":
          for (let i = 0; i < 50; i++) event({ type: "stepPassed", index: 0 });
          return;
        // "hangs" and "ignores-cancel" do nothing more.
      }
    })
    .on("close", () => {
      if (mode !== "never-exits") process.exit(0);
    });
if (mode === "never-exits") setInterval(() => {}, 1000);
