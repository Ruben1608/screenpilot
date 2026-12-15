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
