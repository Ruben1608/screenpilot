import { ErrorCodes, Methods, PROTOCOL_VERSION, type HelloResult } from "./protocol.js";
import { RpcError, type Handler } from "./rpc.js";
import { WORKER_VERSION } from "./version.js";

export interface WorkerState {
  stopRequested: boolean;
}

/** The methods this worker answers. Stage 4 adds `run.start`. */
export function createHandlers(state: WorkerState): Record<string, Handler> {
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

    [Methods.shutdown]: () => {
      state.stopRequested = true;
      return { ok: true };
    },
  };
}
