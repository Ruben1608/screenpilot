# ADR 0002: Newline-delimited JSON-RPC 2.0 over stdio

- Status: accepted
- Date: 2026-12-15

## Context

The Rust core and the Node.js worker (ADR 0001) need a channel that is:

- simple to implement on both sides,
- easy to test with the same fixtures in Rust and TypeScript,
- private to the two processes.

## Decision

- **Messages.** JSON-RPC 2.0, one compact JSON object per line (`\n`).
  - The core writes to the worker's stdin.
  - The worker writes to its stdout.
- **stdout carries protocol messages only.** Logs go to stderr, which the core collects into the run log.
- **Large or binary data never travels on the channel.** This covers screenshots, traces and DOM snapshots.
  - The worker writes them as files into a run folder that the core creates.
  - Messages carry only relative paths.
  - The core hashes and stores the files (ADR 0003).
- **Handshake first.** The first exchange is `worker.hello`, which carries the protocol version. A mismatch ends the run before any browser starts.
- **Shared types and fixtures.**
  - The types live in `crates/sp-protocol` (Rust) and `worker/src/protocol.ts` (TypeScript).
  - Both sides test against the same example files in `docs/protocol/examples/`.

## Alternatives considered

- **A local HTTP or WebSocket server.** Rejected:
  - It needs a free port.
  - It can trigger the Windows firewall prompt.
  - Any other local process could connect to it.
- **gRPC.** Its code generation and tooling are heavy for a two-person team and add little on one local pipe.
- **MCP.** MCP is planned for v0.2, to show ScreenPilot's evidence to AI tools. It is the wrong layer for the deterministic engine.

## Consequences

- **One stray `console.log` would corrupt the stream.**
  - The worker sends all console output to stderr.
  - A test starts the real worker process and checks that stdout holds nothing but protocol lines.
- **The TypeScript types are written by hand for now.** Milestone 2 generates them from the Rust JSON Schema (`schemars`), so the two sides cannot drift apart.
- **Request ids are integers chosen by the core.** Stage 4 adds messages without an id (notifications) from the worker, to report run progress.
- **Breaking changes are explicit.** Any change to a message's shape bumps `PROTOCOL_VERSION` on both sides in the same pull request, together with the examples.
