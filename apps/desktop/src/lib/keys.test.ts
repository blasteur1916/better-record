import { describe, expect, it } from "vitest";

import { formatShortcut, shortcutOf } from "./keys";

const press = (key: string, code: string, ...held: ("ctrlKey" | "shiftKey" | "altKey" | "metaKey")[]) =>
  shortcutOf({ key, code, ctrlKey: false, shiftKey: false, altKey: false, metaKey: false, ...Object.fromEntries(held.map((h) => [h, true])) });

describe("shortcuts", () => {
  it("names what is pressed", () => {
    expect(press("F9", "F9", "ctrlKey", "shiftKey")).toBe("Ctrl+Shift+F9");
    expect(press("F9", "F9")).toBe("F9");
    // The A of a French keyboard is where others have Q.
    expect(press("a", "KeyQ", "ctrlKey")).toBe("Ctrl+KeyA");
    expect(press("&", "Digit1", "altKey")).toBe("Alt+Digit1");
  });
  it("refuses what is typed, and modifiers alone", () => {
    expect(press("a", "KeyA")).toBeNull();
    expect(press("A", "KeyA", "shiftKey")).toBeNull();
    expect(press("Control", "ControlLeft", "ctrlKey")).toBeNull();
  });
  it("is written as on the keys", () => {
    expect(formatShortcut("Ctrl+Shift+KeyR")).toBe("Ctrl + Shift + R");
    expect(formatShortcut("Alt+Digit1")).toBe("Alt + 1");
    expect(formatShortcut("Ctrl+Shift+F9")).toBe("Ctrl + Shift + F9");
  });
});
