import { describe, expect, it } from "vitest";

import { compareVersions, newsSince } from "./versions";

const news = ["0.1.3", "0.1.10", "0.1.4"].map((version) => ({ version }));
const shown = (seen: string | null, version: string) => newsSince(news, seen, version).map((n) => n.version);

describe("newsSince", () => {
  it("compares numbers, not letters", () => {
    expect(compareVersions("0.1.10", "0.1.9")).toBeGreaterThan(0);
    expect(compareVersions("0.1.3", "0.1.3")).toBe(0);
    expect(compareVersions("0.1.9", "0.2.0")).toBeLessThan(0);
  });
  it("shows every version that was skipped, once", () => {
    expect(shown("0.1.2", "0.1.10")).toEqual(["0.1.10", "0.1.4", "0.1.3"]);
    expect(shown("0.1.3", "0.1.4")).toEqual(["0.1.4"]);
    expect(shown("0.1.4", "0.1.4")).toEqual([]);
  });
  it("shows only the last ones to who comes from before the news", () => {
    expect(shown(null, "0.1.4")).toEqual(["0.1.4"]);
    expect(shown(null, "0.1.2")).toEqual([]);
  });
});
