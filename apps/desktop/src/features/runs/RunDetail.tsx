import { errorMessage } from "../../lib/format";
import type { RunStatusView, StepStatusView } from "../../lib/ipc/bindings";
import { useRun } from "../../lib/ipc/queries";
import { RunStatusBadge } from "./RunStatusBadge";

const STEP: Record<StepStatusView, { label: string; className: string }> = {
  notRun: { label: "Not run", className: "text-zinc-500" },
  started: { label: "Not finished", className: "text-zinc-400" },
  passed: { label: "Passed", className: "text-emerald-400" },
  failed: { label: "Failed", className: "text-red-400" },
};

const RULE_LABEL: Record<string, string> = {
  assertion_failed: "Step failed",
  policy_block: "Blocked request",
};

const ENDED_EARLY: Partial<Record<RunStatusView, string>> = {
  cancelled: "You stopped this run before it finished.",
  interrupted: "ScreenPilot was closed before this run finished.",
};

/** Everything here may come from the tested page, so it is only shown as text. */
export function RunDetail({ runId }: { runId: string }) {
  const detail = useRun(runId);
  if (detail.isPending) return <p className="mt-6 text-sm text-zinc-500">Loading…</p>;
  if (detail.isError) {
    return (
      <p role="alert" className="mt-6 text-sm text-red-400">
        {errorMessage(detail.error)}
      </p>
    );
  }
  const { run, steps, observations } = detail.data;
  const running = run.status === "running";

  return (
    <section className="mt-6 rounded-lg border border-zinc-800 p-4" aria-labelledby="run-title">
      <div className="flex items-center gap-3">
        <h2 id="run-title" className="text-sm font-medium text-zinc-200">
          {run.scenarioName}
        </h2>
        <span role="status">
          <RunStatusBadge status={run.status} />
        </span>
        <span className="ml-auto font-mono text-xs text-zinc-500">{run.baseUrl}</span>
      </div>
      {run.error && <p className="mt-3 text-sm break-words text-amber-300">{run.error}</p>}
      {ENDED_EARLY[run.status] && <p className="mt-3 text-sm text-zinc-400">{ENDED_EARLY[run.status]}</p>}

      <h3 className="mt-4 text-xs font-medium text-zinc-500">Steps</h3>
      <ol className="mt-1 text-sm">
        {steps.map((step, index) => {
          const look =
            running && step.status === "started"
              ? { label: "Running", className: "text-sky-400" }
              : STEP[step.status];
          return (
            <li key={index} className="flex gap-3 border-t border-zinc-900 py-1.5">
              <span className="w-5 text-right text-zinc-600">{index + 1}</span>
              <span className="min-w-0 flex-1 break-words text-zinc-200">{step.description}</span>
              <span className={look.className}>{look.label}</span>
            </li>
          );
        })}
      </ol>

      <h3 className="mt-4 text-xs font-medium text-zinc-500">Observations</h3>
      {observations.length === 0 ? (
        <p className="mt-1 text-sm text-zinc-500">
          {running ? "Shown when the run ends." : "Nothing to report."}
        </p>
      ) : (
        <ul className="mt-1 text-sm">
          {observations.map((observation, index) => (
            <li key={index} className="border-t border-zinc-900 py-1.5">
              <span className={observation.failsRun ? "text-red-400" : "text-zinc-400"}>
                {RULE_LABEL[observation.rule] ?? observation.rule}
              </span>
              {observation.stepNumber !== null && (
                <span className="text-zinc-500"> in step {observation.stepNumber}</span>
              )}
              {!observation.failsRun && <span className="text-zinc-500"> (does not fail the run)</span>}
              <p className="break-words text-zinc-200">{observation.message}</p>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
