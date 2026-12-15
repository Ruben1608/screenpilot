import {
  ErrorCodes,
  Methods,
  PROTOCOL_VERSION,
  type HelloResult,
  type Notify,
  type RunStartParams,
} from "./protocol.js";
import { RpcError, type Handler } from "./rpc.js";
import { startRun, type ActiveRun } from "./run.js";
import { WORKER_VERSION } from "./version.js";

export interface WorkerState {
  stopRequested: boolean;
  /** One worker runs one scenario, then exits. */
  run?: ActiveRun;
}

/** The methods this worker answers. */
export function createHandlers(state: WorkerState, notify: Notify): Record<string, Handler> {
  return {
    [Methods.hello]: (params): HelloResult => {
      const protocol = (params as { protocol?: unknown } | undefined)?.protocol;
      if (typeof protocol !== "number") {
        throw new RpcError(ErrorCodes.invalidParams, "worker.hello needs params.protocol, a number.");
      }
      if (protocol !== PROTOCOL_VERSION) {
        throw new RpcError(
          ErrorCodes.invalidParams,
          `Protocol mismatch: the core speaks ${protocol}, this worker speaks ${PROTOCOL_VERSION}.`,
        );
      }
      return { protocol: PROTOCOL_VERSION, workerVersion: WORKER_VERSION, nodeVersion: process.version };
    },

    // Answers before the run begins. Waiting for the run here would keep
    // `serve` from reading `run.cancel`.
    [Methods.runStart]: (params) => {
      if (state.run) throw new RpcError(ErrorCodes.invalidParams, "This worker already has a run.");
      state.run = startRun(checkRunStart(params), notify);
      return { accepted: true };
    },

    [Methods.runCancel]: (params) => {
      const runId = (params as { runId?: unknown } | undefined)?.runId;
      if (!state.run || state.run.runId !== runId) {
        throw new RpcError(ErrorCodes.invalidParams, "This worker does not have that run.");
      }
      state.run.cancel();
      return { ok: true };
    },

    [Methods.shutdown]: async () => {
      state.run?.cancel();
      await state.run?.done;
      state.stopRequested = true;
      return { ok: true };
    },
  };
}

/** Checks the message's shape. The core has already checked its meaning. */
function checkRunStart(params: unknown): RunStartParams {
  const { runId, baseUrl, allowedOrigins, scenario, headless, stepDelayMs } = (params ?? {}) as Partial<RunStartParams>;
  const valid =
    typeof runId === "string" &&
    typeof baseUrl === "string" &&
    URL.canParse(baseUrl) &&
    Array.isArray(allowedOrigins) &&
    allowedOrigins.length > 0 &&
    allowedOrigins.every((origin) => URL.canParse(origin)) &&
    Array.isArray(scenario?.steps) &&
    typeof headless === "boolean" &&
    typeof stepDelayMs === "number";
  if (!valid) throw new RpcError(ErrorCodes.invalidParams, "run.start has missing or wrong parameters.");
  return params as RunStartParams;
}
