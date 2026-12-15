import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { createServer } from "node:net";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { startFixture } from "../src/server.ts";

interface PlantedBug {
  id: string;
  page: string;
  expectedRule: string | null;
  description: string;
}

describe("planted-bugs.json", () => {
  it("lists each planted bug once, on a page that exists", async () => {
    const bugs: PlantedBug[] = JSON.parse(readFileSync(new URL("../planted-bugs.json", import.meta.url), "utf8"));
    expect(bugs.map(({ id, page, expectedRule }) => [id, page, expectedRule])).toEqual([
      ["quiz-wrong-score", "/quiz", "assertion_failed"],
      ["lesson-missing-labels", "/lessons/1", "a11y_violation"],
      ["lesson-uncaught-error", "/lessons/2", "page_error"],
      ["lesson-console-error", "/lessons/3", "console_error"],
      ["lesson-missing-handout", "/lessons/4", "http_4xx"],
      ["lesson-external-script", "/lessons/5", "policy_block"],
      ["grades-server-error", "/grades", "http_5xx"],
      ["login-silent-failure", "/login", null],
    ]);
    expect(bugs.every(({ description }) => description.length > 0)).toBe(true);

    const fixture = await startFixture({ port: 0, otherPort: 0, bugs: true });
    try {
      for (const { page } of bugs) expect((await fetch(fixture.url + page)).status, page).toBe(200);
    } finally {
      await fixture.close();
    }
  });
});

function run(...args: string[]): Promise<{ code: number | null; stderr: string }> {
  return new Promise((resolve, reject) => {
    const cwd = fileURLToPath(new URL("..", import.meta.url));
    const child = spawn(process.execPath, ["src/main.ts", ...args], { cwd, stdio: ["ignore", "ignore", "pipe"] });
    let stderr = "";
    child.stderr.setEncoding("utf8");
    child.stderr.on("data", (chunk: string) => (stderr += chunk));
    child.on("error", reject);
    child.on("close", (code) => resolve({ code, stderr }));
  });
}

describe("the command line", () => {
  it("rejects an unknown flag", async () => {
    const { code, stderr } = await run("--nobugs");
    expect(code).toBe(2);
    expect(stderr).toContain("Usage: pnpm fixture [--no-bugs]");
  });

  it("says which port is busy", async () => {
    const holder = createServer();
    // If something already holds 5173, the port is just as busy.
    await new Promise<void>((resolve) => {
      holder.once("error", () => resolve());
      holder.listen(5173, "127.0.0.1", () => resolve());
    });
    try {
      const { code, stderr } = await run();
      expect(code).toBe(1);
      expect(stderr).toContain("Port 5173 is already in use");
    } finally {
      if (holder.listening) await new Promise((resolve) => holder.close(resolve));
    }
  });
});
