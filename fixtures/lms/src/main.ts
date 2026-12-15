// Command line: `pnpm fixture` serves the LMS with its planted bugs, and
// `pnpm fixture --no-bugs` serves the same pages without them.
import { PortInUseError, startFixture, type Fixture } from "./server.ts";

const args = process.argv.slice(2);
if (args.some((arg) => arg !== "--no-bugs")) {
  // A mistyped flag must not quietly start the wrong version.
  console.error("Usage: pnpm fixture [--no-bugs]");
  process.exit(2);
}
const bugs = !args.includes("--no-bugs");

let fixture: Fixture;
try {
  fixture = await startFixture({ port: 5173, otherPort: 5174, bugs });
} catch (err) {
  if (!(err instanceof PortInUseError)) throw err;
  console.error(err.message);
  process.exit(1);
}

console.log(`Fixture LMS: ${fixture.url} (planted bugs ${bugs ? "on" : "off"})`);
console.log("Press Ctrl+C to stop.");
process.once("SIGINT", () => void fixture.close());
