import { describe, expect, it } from "vitest";
import { errorMessage, formatTimestamp } from "./format";

describe("errorMessage", () => {
  it("uses an Error's message", () => {
    expect(errorMessage(new Error("Give the project a name."))).toBe("Give the project a name.");
  });

  it("passes strings through", () => {
    expect(errorMessage("Database is locked")).toBe("Database is locked");
  });

  it("falls back to a generic sentence for anything else", () => {
    expect(errorMessage(undefined)).toBe("Something went wrong.");
    expect(errorMessage({ code: 42 })).toBe("Something went wrong.");
  });
});

describe("formatTimestamp", () => {
  it("formats epoch milliseconds as a readable date", () => {
    const text = formatTimestamp(Date.UTC(2026, 11, 15, 10, 30), { locale: "en-US", timeZone: "UTC" });
    expect(text).toContain("Dec");
    expect(text).toContain("2026");
  });

  it("shows a dash when the value is missing", () => {
    expect(formatTimestamp(null)).toBe("—");
    expect(formatTimestamp(Number.NaN)).toBe("—");
  });
});
