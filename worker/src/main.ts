// Entry point. stdout carries protocol messages and nothing else: one stray
// console.log there would corrupt the stream, so every log goes to stderr.
import { createHandlers, type WorkerState } from "./handlers.js";
import { PROTOCOL_VERSION } from "./protocol.js";
import { serve } from "./rpc.js";
import { WORKER_VERSION } from "./version.js";

console.log = console.error;
console.info = console.error;
console.debug = console.error;

console.log(`[worker] ScreenPilot worker ${WORKER_VERSION} ready (protocol ${PROTOCOL_VERSION})`);

const state: WorkerState = { stopRequested: false };

await serve(process.stdin, process.stdout, createHandlers(state), {
  shouldStop: () => state.stopRequested,
});

// Release stdin so the process can exit once stdout has drained.
process.stdin.destroy();
