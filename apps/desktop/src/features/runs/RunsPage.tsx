import { useState, type FormEvent } from "react";
import { PageHeader } from "../../components/PageHeader";
import { errorMessage, formatTimestamp } from "../../lib/format";
import {
  useAppInfo,
  useCancelRun,
  useProjects,
  useRuns,
  useScenarios,
  useStartRun,
} from "../../lib/ipc/queries";
import { RunDetail } from "./RunDetail";
import { RunStatusBadge } from "./RunStatusBadge";

const selectClass =
  "h-9 rounded-md border border-zinc-700 bg-zinc-950 px-2.5 text-sm text-zinc-100 focus:border-zinc-400 focus:outline-none";

export function RunsPage() {
  const appInfo = useAppInfo();
  const projects = useProjects();
  const scenarios = useScenarios();
  const runs = useRuns();
  const startRun = useStartRun();
  const cancelRun = useCancelRun();
  const [chosenProject, setChosenProject] = useState<string>();
  const [chosenScenario, setChosenScenario] = useState<string>();
  const [chosenRun, setChosenRun] = useState<string>();

  // Until the user chooses, use the first entry.
  const projectId = chosenProject ?? projects.data?.[0]?.id;
  const scenarioId = chosenScenario ?? scenarios.data?.[0]?.id;
  const shownRun = chosenRun ?? runs.data?.[0]?.id;
  const active = runs.data?.find((run) => run.status === "running");
  const error = startRun.error ?? cancelRun.error ?? projects.error ?? scenarios.error ?? runs.error;

  function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!projectId || !scenarioId) return;
    cancelRun.reset();
    startRun.mutate({ projectId, scenarioId }, { onSuccess: (run) => setChosenRun(run.id) });
  }

  return (
    <div className="mx-auto max-w-4xl px-8 py-8">
      <PageHeader
        title="Runs"
        description="Runs a scenario in a real browser and shows what happened, step by step."
      />

      <form onSubmit={onSubmit} className="mt-6 rounded-lg border border-zinc-800 bg-zinc-900/40 p-4">
        <h2 className="text-sm font-medium text-zinc-200">New run</h2>
        <div className="mt-3 grid gap-3 sm:grid-cols-[1fr_1fr_auto] sm:items-end">
          <label className="grid gap-1 text-xs text-zinc-400">
            Project
            <select
              value={projectId ?? ""}
              onChange={(event) => setChosenProject(event.target.value)}
              className={selectClass}
            >
              {projects.data?.map((project) => (
                <option key={project.id} value={project.id}>
                  {project.name} ({project.baseUrl})
                </option>
              ))}
            </select>
          </label>
          <label className="grid gap-1 text-xs text-zinc-400">
            Scenario
            <select
              value={scenarioId ?? ""}
              onChange={(event) => setChosenScenario(event.target.value)}
              className={selectClass}
            >
              {scenarios.data?.map((scenario) => (
                <option key={scenario.id} value={scenario.id}>
                  {scenario.name}
                </option>
              ))}
            </select>
          </label>
          {active ? (
            <button
              type="button"
              onClick={() => cancelRun.mutate(active.id)}
              disabled={cancelRun.isPending}
              className="h-9 rounded-md border border-red-800 px-3 text-sm font-medium text-red-300 transition-colors hover:bg-red-950 disabled:opacity-50"
            >
              Stop
            </button>
          ) : (
            <button
              type="submit"
              disabled={!projectId || !scenarioId || startRun.isPending || !appInfo.data?.runsAvailable}
              className="h-9 rounded-md bg-zinc-100 px-3 text-sm font-medium text-zinc-900 transition-colors hover:bg-white disabled:opacity-50"
            >
              Run
            </button>
          )}
        </div>
        <p className="mt-3 text-xs text-zinc-500">
          These scenarios are written for the practice LMS. Start it with{" "}
          <code className="font-mono text-zinc-400">pnpm fixture</code>.
        </p>
        {projects.data?.length === 0 && (
          <p className="mt-2 text-sm text-zinc-400">Create a project first, on the Projects page.</p>
        )}
        {appInfo.data?.runsAvailable === false && (
          <p className="mt-2 text-sm text-amber-300">
            Tests cannot run from an installed build yet. Start the app with pnpm dev.
          </p>
        )}
        {error && (
          <p role="alert" className="mt-3 text-sm text-red-400">
            {errorMessage(error)}
          </p>
        )}
      </form>

      {shownRun && <RunDetail key={shownRun} runId={shownRun} />}

      <section className="mt-8" aria-labelledby="all-runs">
        <h2 id="all-runs" className="text-sm font-medium text-zinc-200">
          All runs
        </h2>
        {runs.isPending && <p className="mt-3 text-sm text-zinc-500">Loading…</p>}
        {runs.data?.length === 0 && <p className="mt-3 text-sm text-zinc-500">No runs yet.</p>}
        {runs.data && runs.data.length > 0 && (
          <table className="mt-3 w-full text-left text-sm">
            <thead className="text-xs text-zinc-500">
              <tr>
                <th className="py-2 font-medium">Scenario</th>
                <th className="py-2 font-medium">Project</th>
                <th className="py-2 font-medium">Started</th>
                <th className="py-2 font-medium">Result</th>
              </tr>
            </thead>
            <tbody>
              {runs.data.map((run) => (
                <tr
                  key={run.id}
                  className={`border-t border-zinc-800 ${run.id === shownRun ? "bg-zinc-900" : ""}`}
                >
                  <td className="py-2">
                    <button
                      type="button"
                      onClick={() => setChosenRun(run.id)}
                      aria-current={run.id === shownRun ? "true" : undefined}
                      className="text-left text-zinc-100 underline-offset-2 hover:underline"
                    >
                      {run.scenarioName}
                    </button>
                  </td>
                  <td className="py-2 text-zinc-400">{run.projectName}</td>
                  <td className="py-2 text-zinc-400">{formatTimestamp(run.startedAtMs)}</td>
                  <td className="py-2">
                    <RunStatusBadge status={run.status} />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>
    </div>
  );
}
