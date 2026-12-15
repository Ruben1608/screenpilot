import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { startFixture, type Fixture } from "../src/server.ts";

const PAGES = ["/", "/quiz", "/lessons/1", "/lessons/2", "/lessons/3", "/lessons/4", "/lessons/5", "/grades", "/login"];

let buggy: Fixture;
let clean: Fixture;
beforeAll(async () => {
  buggy = await startFixture({ port: 0, otherPort: 0, bugs: true });
  clean = await startFixture({ port: 0, otherPort: 0, bugs: false });
});
afterAll(() => Promise.all([buggy.close(), clean.close()]));

async function page(fixture: Fixture, path: string): Promise<string> {
  const res = await fetch(fixture.url + path);
  expect(res.status, path).toBe(200);
  return res.text();
}

describe("planted bugs", () => {
  it("lesson 1 has an image without alt text and an input without a label", async () => {
    const bad = await page(buggy, "/lessons/1");
    expect(bad).toContain('<img src="/assets/diagram.svg">');
    expect(bad).toContain("<input");
    expect(bad).not.toContain("<label");
    const good = await page(clean, "/lessons/1");
    expect(good).toContain('<img src="/assets/diagram.svg" alt="');
    expect(good).toMatch(/<label>[^<]+<input[^>]*><\/label>/);
  });

  it("lesson 2 throws while loading", async () => {
    expect(await page(buggy, "/lessons/2")).toContain('throw new Error("Lesson 2 failed to start")');
    expect(await page(clean, "/lessons/2")).not.toContain("<script");
  });

  it("lesson 3 logs a console error", async () => {
    expect(await page(buggy, "/lessons/3")).toContain('console.error("Lesson 3: progress was not saved")');
    expect(await page(clean, "/lessons/3")).not.toContain("<script");
  });

  it("lesson 4 loads a handout that does not exist", async () => {
    expect(await page(buggy, "/lessons/4")).toContain('<img src="/assets/missing-handout.svg" alt="Handout">');
    expect((await fetch(`${buggy.url}/assets/missing-handout.svg`)).status).toBe(404);
    expect(await page(clean, "/lessons/4")).toContain('<img src="/assets/handout.svg" alt="Handout">');
  });

  it("lesson 5 loads a script from the other origin", async () => {
    expect(await page(buggy, "/lessons/5")).toContain(`<script src="${buggy.otherUrl}/widget.js"></script>`);
    expect(await page(clean, "/lessons/5")).toContain('<script src="/assets/widget.js"></script>');
  });

  it("the grades API fails with a 500", async () => {
    const bad = await fetch(`${buggy.url}/api/grades`);
    expect([bad.status, await bad.json()]).toEqual([500, { error: "grades unavailable" }]);
    const good = await fetch(`${clean.url}/api/grades`);
    expect([good.status, await good.json()]).toEqual([200, [{ course: "Geography", grade: "A" }]]);
    expect(await page(buggy, "/grades")).toContain('fetch("/api/grades")');
  });
});

it("serves a harmless script from the other origin", async () => {
  const res = await fetch(`${buggy.otherUrl}/widget.js`);
  expect([res.status, res.headers.get("content-type")]).toEqual([200, "text/javascript; charset=utf-8"]);
});

it("loads nothing that fails when bugs are off", async () => {
  for (const path of PAGES) {
    for (const [, src] of (await page(clean, path)).matchAll(/src="([^"]+)"/g)) {
      expect((await fetch(new URL(src, clean.url))).status, src).toBe(200);
    }
  }
});

it("gives every page one heading, a language, a title and an icon", async () => {
  for (const path of PAGES) {
    const html = await page(buggy, path);
    expect(html.match(/<h1>/g), path).toHaveLength(1);
    expect(html).toContain('<html lang="en">');
    expect(html).toMatch(/<title>[^<]+<\/title>/);
    expect(html).toContain('<link rel="icon" href="data:,">');
  }
});
