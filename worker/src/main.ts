// Entry point. stdout carries protocol messages and nothing else: one stray
// console.log there would corrupt the stream, so every log goes to stderr.
import { createHandlers, type WorkerState } from "./handlers.js";
import { PROTOCOL_VERSION, type Notify } from "./protocol.js";
import { serve } from "./rpc.js";
import { WORKER_VERSION } from "./version.js";

console.log = console.error;
console.info = console.error;
console.debug = console.error;

console.log(`[worker] ScreenPilot worker ${WORKER_VERSION} ready (protocol ${PROTOCOL_VERSION})`);

// If the core is gone, there is nobody to write to. The worker then still has
// to close the browser below, so a broken pipe must not crash it.
process.stdout.on("error", () => {});

const notify: Notify = (method, params) => {
  process.stdout.write(`${JSON.stringify({ jsonrpc: "2.0", method, params })}\n`);
};
const state: WorkerState = { stopRequested: false };

await serve(process.stdin, process.stdout, createHandlers(state, notify), {
  shouldStop: () => state.stopRequested,
});

// stdin also ends when the core closes or crashes. Never leave a browser behind.
state.run?.cancel();
await state.run?.done;

// Release stdin so the process can exit once stdout has drained.
process.stdin.destroy();
