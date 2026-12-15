/**
 * Formats a timestamp (milliseconds since the Unix epoch) as a short local date
 * and time. Rust sends floats as `number | null`, so a missing value shows "—".
 */
export function formatTimestamp(
  ms: number | null,
  options: { locale?: string; timeZone?: string } = {},
): string {
  if (ms === null || !Number.isFinite(ms)) return "—";
  return new Intl.DateTimeFormat(options.locale, {
    dateStyle: "medium",
    timeStyle: "short",
    timeZone: options.timeZone,
  }).format(new Date(ms));
}

/** Turns anything that was thrown into a sentence the UI can show. */
export function errorMessage(error: unknown): string {
  if (error instanceof Error && error.message) return error.message;
  if (typeof error === "string" && error) return error;
  return "Something went wrong.";
}
