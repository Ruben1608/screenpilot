import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { startFixture, type Fixture } from "../src/server.ts";
import { freePort } from "./helpers.ts";

let fixture: Fixture;
beforeAll(async () => {
  fixture = await startFixture({ port: 0, otherPort: 0, bugs: true });
});
afterAll(() => fixture.close());

describe("the server", () => {
  it("serves the course list with links to every page", async () => {
    const html = await (await fetch(`${fixture.url}/`)).text();
    expect(html).toContain("<h1>Courses</h1>");
    for (const path of ["/quiz", "/lessons/1", "/lessons/2", "/lessons/3", "/lessons/4", "/lessons/5", "/grades", "/login"]) {
      expect(html).toContain(`href="${path}"`);
    }
  });

  it("answers on 127.0.0.1 as well as localhost", async () => {
    const { port } = new URL(fixture.url);
    expect((await fetch(`http://127.0.0.1:${port}/`)).status).toBe(200);
    expect((await fetch(`http://localhost:${port}/`)).status).toBe(200);
  });

  it("answers 404 for unknown pages and 405 for other methods", async () => {
    expect((await fetch(`${fixture.url}/nope`)).status).toBe(404);
    expect((await fetch(`${fixture.url}/`, { method: "DELETE" })).status).toBe(405);
  });

  it("names the LMS port when a fixture is already running", async () => {
    const port = Number(new URL(fixture.url).port);
    const otherPort = Number(new URL(fixture.otherUrl).port);
    await expect(startFixture({ port, otherPort, bugs: true })).rejects.toThrow(`Port ${port} is already in use`);
  });

  it("names the busy port and releases the first one when the second is taken", async () => {
    const busy = Number(new URL(fixture.otherUrl).port);
    const free = await freePort();
    await expect(startFixture({ port: free, otherPort: busy, bugs: true })).rejects.toThrow(
      `Port ${busy} is already in use`,
    );
    const again = await startFixture({ port: free, otherPort: 0, bugs: true });
    await again.close();
  });
});
