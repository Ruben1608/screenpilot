import type { RunStatusView } from "../../lib/ipc/bindings";

const LOOK: Record<RunStatusView, { label: string; className: string }> = {
  running: { label: "Running", className: "bg-sky-950 text-sky-300" },
  passed: { label: "Passed", className: "bg-emerald-950 text-emerald-300" },
  failed: { label: "Failed", className: "bg-red-950 text-red-300" },
  error: { label: "Error", className: "bg-amber-950 text-amber-300" },
  cancelled: { label: "Cancelled", className: "bg-zinc-800 text-zinc-300" },
  interrupted: { label: "Interrupted", className: "bg-zinc-800 text-zinc-300" },
};

export function RunStatusBadge({ status }: { status: RunStatusView }) {
  const { label, className } = LOOK[status];
  return <span className={`rounded px-1.5 py-0.5 text-xs font-medium ${className}`}>{label}</span>;
}
