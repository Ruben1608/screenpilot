import { PageHeader } from "../../components/PageHeader";
import { errorMessage } from "../../lib/format";
import { useAppInfo } from "../../lib/ipc/queries";

export function SettingsPage() {
  const info = useAppInfo();

  return (
    <div className="mx-auto max-w-4xl px-8 py-8">
      <PageHeader title="Settings" description="Where ScreenPilot keeps its data on this computer." />
      {info.isPending && <p className="mt-6 text-sm text-zinc-500">Loading…</p>}
      {info.isError && (
        <p role="alert" className="mt-6 text-sm text-red-400">
          {errorMessage(info.error)}
        </p>
      )}
      {info.data && (
        <dl className="mt-6 divide-y divide-zinc-800 rounded-lg border border-zinc-800 text-sm">
          <Row label="App version" value={info.data.version} />
          <Row label="Data folder" value={info.data.dataDir} mono />
          <Row label="Database file" value={info.data.databasePath} mono />
          <Row label="Worker protocol" value={`v${info.data.workerProtocol}`} />
        </dl>
      )}
    </div>
  );
}

function Row({ label, value, mono = false }: { label: string; value: string; mono?: boolean }) {
  return (
    <div className="grid grid-cols-[10rem_1fr] gap-4 px-4 py-3">
      <dt className="text-zinc-500">{label}</dt>
      <dd className={`break-all text-zinc-200 ${mono ? "font-mono text-xs leading-5" : ""}`}>{value}</dd>
    </div>
  );
}
