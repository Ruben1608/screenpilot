export function PageHeader({ title, description }: { title: string; description: string }) {
  return (
    <header>
      <h1 className="text-lg font-semibold tracking-tight text-zinc-100">{title}</h1>
      <p className="mt-1 text-sm text-zinc-400">{description}</p>
    </header>
  );
}
