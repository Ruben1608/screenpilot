import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { startFixture, type Fixture } from "../src/server.ts";

let buggy: Fixture;
let clean: Fixture;
beforeAll(async () => {
  buggy = await startFixture({ port: 0, otherPort: 0, bugs: true });
  clean = await startFixture({ port: 0, otherPort: 0, bugs: false });
});
afterAll(() => Promise.all([buggy.close(), clean.close()]));

const post = (fixture: Fixture, path: string, fields: Record<string, string>) =>
  fetch(fixture.url + path, { method: "POST", body: new URLSearchParams(fields), redirect: "manual" });

describe("the quiz", () => {
  const correct = { q1: "Paris", q2: "56", q3: "H2O" };

  it("offers every answer as a labelled radio button", async () => {
    const html = await (await fetch(`${clean.url}/quiz`)).text();
    for (const [name, value] of [["q1", "Paris"], ["q1", "Rome"], ["q1", "Madrid"], ["q2", "56"], ["q2", "54"], ["q2", "63"], ["q3", "H2O"], ["q3", "CO2"], ["q3", "O2"]]) {
      expect(html).toContain(`<label><input type="radio" name="${name}" value="${value}"> ${value}</label>`);
    }
  });

  it("scores a fully correct quiz 2 out of 3 when bugs are on", async () => {
    expect(await (await post(buggy, "/quiz", correct)).text()).toContain('<p role="status">2 / 3</p>');
  });

  it("scores it 3 out of 3 when bugs are off", async () => {
    expect(await (await post(clean, "/quiz", correct)).text()).toContain('<p role="status">3 / 3</p>');
  });

  it("scores an empty quiz 0 out of 3", async () => {
    expect(await (await post(clean, "/quiz", {})).text()).toContain('<p role="status">0 / 3</p>');
  });

  it("refuses a body over 10 kB and keeps serving", async () => {
    expect((await post(clean, "/quiz", { q1: "x".repeat(20_000) })).status).toBe(413);
    expect((await fetch(`${clean.url}/quiz`)).status).toBe(200);
  });
});

describe("the login page", () => {
  it("shows an error for a wrong password only when bugs are off", async () => {
    const wrong = { username: "student", password: "nope" };
    expect(await (await post(clean, "/login", wrong)).text()).toContain(
      '<p role="alert">Wrong username or password.</p>',
    );
    const silent = await post(buggy, "/login", wrong);
    expect(silent.status).toBe(200);
    expect(await silent.text()).not.toContain('role="alert"');
  });

  it("sends a correct login back to the course list", async () => {
    const res = await post(clean, "/login", { username: "student", password: "student-demo" });
    expect([res.status, res.headers.get("location")]).toEqual([303, "/"]);
  });
});
