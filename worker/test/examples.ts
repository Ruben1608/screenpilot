import { readFileSync } from "node:fs";

/** Reads one of the protocol examples shared with the Rust tests. */
export function example(name: string): string {
  const url = new URL(`../../docs/protocol/examples/${name}`, import.meta.url);
  return readFileSync(url, "utf8").trim();
}
