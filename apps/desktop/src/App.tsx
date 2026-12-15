import { useState } from "react";
import { CirclePlay, FolderKanban, Settings, type LucideIcon } from "lucide-react";
import { ProjectsPage } from "./features/projects/ProjectsPage";
import { RunsPage } from "./features/runs/RunsPage";
import { SettingsPage } from "./features/settings/SettingsPage";

type Page = "projects" | "runs" | "settings";

const NAV: { id: Page; label: string; icon: LucideIcon }[] = [
  { id: "projects", label: "Projects", icon: FolderKanban },
  { id: "runs", label: "Runs", icon: CirclePlay },
  { id: "settings", label: "Settings", icon: Settings },
];

export default function App() {
  const [page, setPage] = useState<Page>("projects");

  return (
    <div className="flex h-screen">
      <aside className="flex w-56 shrink-0 flex-col border-r border-zinc-800 bg-zinc-950">
        <div className="flex items-center gap-2 px-4 py-4">
          <span className="text-sm font-semibold tracking-tight text-zinc-100">ScreenPilot</span>
          <span className="rounded bg-zinc-800 px-1.5 py-0.5 text-[10px] font-medium text-zinc-400">
            v0.1
          </span>
        </div>
        <nav className="flex flex-col gap-0.5 px-2" aria-label="Main">
          {NAV.map(({ id, label, icon: Icon }) => {
            const active = page === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => setPage(id)}
                aria-current={active ? "page" : undefined}
                className={`flex items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm transition-colors ${
                  active
                    ? "bg-zinc-800 text-zinc-100"
                    : "text-zinc-400 hover:bg-zinc-900 hover:text-zinc-200"
                }`}
              >
                <Icon className="size-4" aria-hidden />
                {label}
              </button>
            );
          })}
        </nav>
      </aside>

      <main className="flex-1 overflow-y-auto">
        {page === "projects" && <ProjectsPage />}
        {page === "runs" && <RunsPage />}
        {page === "settings" && <SettingsPage />}
      </main>
    </div>
  );
}
