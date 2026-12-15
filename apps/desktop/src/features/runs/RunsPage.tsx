import { PageHeader } from "../../components/PageHeader";

export function RunsPage() {
  return (
    <div className="mx-auto max-w-4xl px-8 py-8">
      <PageHeader title="Runs" description="Every test run, with its steps and evidence." />
      <div className="mt-6 rounded-lg border border-dashed border-zinc-800 px-6 py-10 text-center">
        <p className="text-sm font-medium text-zinc-300">No runs yet</p>
        <p className="mt-1 text-sm text-zinc-500">
          Runs arrive in Stage 4, when the browser worker learns to drive Chromium.
        </p>
      </div>
    </div>
  );
}
