import { afterEach, describe, expect, it, vi } from "vitest";

import { loadLanguage, pickLanguage, t, translated } from ".";

describe("pickLanguage", () => {
  it("follows the computer, whatever the region", () => {
    expect(pickLanguage(["fr-CA", "en-US"])).toBe("fr");
    expect(pickLanguage(["pt-BR"])).toBe("pt");
  });
  it("tries the next languages, then English", () => {
    expect(pickLanguage(["ja-JP", "de-AT"])).toBe("de");
    expect(pickLanguage(["ja-JP"])).toBe("en");
    expect(pickLanguage([])).toBe("en");
  });
});

describe("t", () => {
  it("fills the names in", () => {
    expect(t("Today, {time}", { time: "14:03" })).toBe("Today, 14:03");
  });
});

describe("translated", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });
  it("finds the known part of an engine's error", async () => {
    vi.stubGlobal("localStorage", { getItem: () => "fr" });
    vi.stubGlobal("document", { documentElement: { lang: "" } });
    await loadLanguage();
    expect(translated("the desktop refused")).toBe("le bureau a refusé");
    expect(translated("not supported: the webcam: the webcam was unplugged")).toBe("la webcam a été débranchée");
    expect(translated("the update failed: timed out: 3 s")).toBe("la mise à jour a échoué (timed out: 3 s)");
    expect(translated("CreateThing failed: E_FAIL")).toBe("CreateThing failed: E_FAIL");
  });
});
