/**
 * Whether a request may leave the browser. Mirrors `Allowlist::allows` in
 * crates/sp-core, which checks every reported URL again.
 */
export function isAllowed(url: string, allowedOrigins: readonly string[]): boolean {
  const parsed = URL.parse(url);
  if (!parsed) return false;
  // These never leave the browser.
  if (["data:", "blob:", "about:"].includes(parsed.protocol)) return true;
  // A WebSocket belongs to the same origin as the page that opens it.
  const protocol = parsed.protocol.replace(/^ws/, "http");
  return allowedOrigins.includes(`${protocol}//${parsed.host}`);
}
