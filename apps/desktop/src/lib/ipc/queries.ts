// React hooks over the generated command bindings. Components use these and
// never call `invoke` directly, so every call is typed end to end.
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { commands, type ApiError, type NewProjectInput } from "./bindings";

/** Thrown when a command fails; keeps the typed error that Rust sent. */
export class CommandError extends Error {
  readonly apiError: ApiError;

  constructor(apiError: ApiError) {
    super(apiError.message);
    this.name = "CommandError";
    this.apiError = apiError;
  }
}

type CommandResult<T> = { status: "ok"; data: T } | { status: "error"; error: ApiError };

/** Unwraps tauri-specta's result object, so TanStack Query sees a normal promise. */
async function unwrap<T>(pending: Promise<CommandResult<T>>): Promise<T> {
  const result = await pending;
  if (result.status === "error") throw new CommandError(result.error);
  return result.data;
}

export const queryKeys = {
  projects: ["projects"] as const,
  appInfo: ["app-info"] as const,
  scenarios: ["scenarios"] as const,
  runs: ["runs"] as const,
  run: (id: string) => ["runs", id] as const,
};

export function useProjects() {
  return useQuery({
    queryKey: queryKeys.projects,
    queryFn: () => unwrap(commands.listProjects()),
  });
}

export function useCreateProject() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: NewProjectInput) => unwrap(commands.createProject(input)),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: queryKeys.projects }),
  });
}

export function useAppInfo() {
  return useQuery({
    queryKey: queryKeys.appInfo,
    queryFn: () => commands.appInfo(),
  });
}

/** How often to ask for news while a run is going. */
const POLL_MS = 1_000;

export function useScenarios() {
  return useQuery({
    queryKey: queryKeys.scenarios,
    queryFn: () => unwrap(commands.listScenarios()),
  });
}

export function useRuns() {
  return useQuery({
    queryKey: queryKeys.runs,
    queryFn: () => unwrap(commands.listRuns()),
    refetchInterval: ({ state }) =>
      state.data?.some((run) => run.status === "running") ? POLL_MS : false,
  });
}

export function useRun(id: string) {
  return useQuery({
    queryKey: queryKeys.run(id),
    queryFn: () => unwrap(commands.getRun(id)),
    refetchInterval: ({ state }) => (state.data?.run.status === "running" ? POLL_MS : false),
  });
}

export function useStartRun() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ projectId, scenarioId }: { projectId: string; scenarioId: string }) =>
      unwrap(commands.startRun(projectId, scenarioId)),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: queryKeys.runs }),
  });
}

export function useCancelRun() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (runId: string) => unwrap(commands.cancelRun(runId)),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: queryKeys.runs }),
  });
}
