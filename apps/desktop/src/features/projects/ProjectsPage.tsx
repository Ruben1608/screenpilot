import { useState, type FormEvent } from "react";
import { PageHeader } from "../../components/PageHeader";
import { errorMessage, formatTimestamp } from "../../lib/format";
import { useCreateProject, useProjects } from "../../lib/ipc/queries";

const inputClass =
  "h-9 rounded-md border border-zinc-700 bg-zinc-950 px-2.5 text-sm text-zinc-100 placeholder:text-zinc-600 focus:border-zinc-400 focus:outline-none";

export function ProjectsPage() {
  const projects = useProjects();
  const createProject = useCreateProject();
  const [name, setName] = useState("");
  const [baseUrl, setBaseUrl] = useState("http://localhost:5173");

  function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    createProject.mutate({ name, baseUrl }, { onSuccess: () => setName("") });
  }

  return (
    <div className="mx-auto max-w-4xl px-8 py-8">
      <PageHeader
        title="Projects"
        description="Each project is one app ScreenPilot may test. For now, only apps running on this computer."
      />

      <form onSubmit={onSubmit} className="mt-6 rounded-lg border border-zinc-800 bg-zinc-900/40 p-4">
        <h2 className="text-sm font-medium text-zinc-200">New project</h2>
        <div className="mt-3 grid gap-3 sm:grid-cols-[1fr_1.3fr_auto] sm:items-end">
          <label className="grid gap-1 text-xs text-zinc-400">
            Name
            <input
              value={name}
              onChange={(event) => setName(event.target.value)}
              placeholder="Fixture LMS"
              maxLength={80}
              required
              className={inputClass}
            />
          </label>
          <label className="grid gap-1 text-xs text-zinc-400">
            Base URL
            <input
              value={baseUrl}
              onChange={(event) => setBaseUrl(event.target.value)}
              placeholder="http://localhost:5173"
              required
              className={inputClass}
            />
          </label>
          <button
            type="submit"
            disabled={createProject.isPending}
            className="h-9 rounded-md bg-zinc-100 px-3 text-sm font-medium text-zinc-900 transition-colors hover:bg-white disabled:opacity-50"
          >
            {createProject.isPending ? "Creating…" : "Create project"}
          </button>
        </div>
        {createProject.isError && (
          <p role="alert" className="mt-3 text-sm text-red-400">
            {errorMessage(createProject.error)}
          </p>
        )}
      </form>

      <section className="mt-8" aria-labelledby="all-projects">
        <h2 id="all-projects" className="text-sm font-medium text-zinc-200">
          All projects
        </h2>
        {projects.isPending && <p className="mt-3 text-sm text-zinc-500">Loading…</p>}
        {projects.isError && (
          <p role="alert" className="mt-3 text-sm text-red-400">
            {errorMessage(projects.error)}
          </p>
        )}
        {projects.data?.length === 0 && (
          <p className="mt-3 text-sm text-zinc-500">
            No projects yet. Create one for the app you want to test.
          </p>
        )}
        {projects.data && projects.data.length > 0 && (
          <table className="mt-3 w-full text-left text-sm">
            <thead className="text-xs text-zinc-500">
              <tr>
                <th className="py-2 font-medium">Name</th>
                <th className="py-2 font-medium">Base URL</th>
                <th className="py-2 font-medium">Created</th>
              </tr>
            </thead>
            <tbody>
              {projects.data.map((project) => (
                <tr key={project.id} className="border-t border-zinc-800">
                  <td className="py-2 text-zinc-100">{project.name}</td>
                  <td className="py-2 font-mono text-xs text-zinc-400">{project.baseUrl}</td>
                  <td className="py-2 text-zinc-400">{formatTimestamp(project.createdAtMs)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>
    </div>
  );
}
