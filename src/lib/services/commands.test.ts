// @vitest-environment jsdom

import { describe, expect, it } from "vitest";
import { shortcutFromEvent, shortcutMatches } from "./commands";

function keyEvent(key: string, code: string, shiftKey = false) {
  return new KeyboardEvent("keydown", { key, code, ctrlKey: true, shiftKey });
}

describe("shortcutMatches", () => {
  it("matches shifted symbol keys by physical code", () => {
    expect(shortcutMatches("Ctrl+Shift+=", keyEvent("+", "Equal", true))).toBe(true);
    expect(shortcutMatches("Ctrl+Shift+-", keyEvent("_", "Minus", true))).toBe(true);
  });

  it("keeps zoom and split-divider bindings distinct", () => {
    expect(shortcutMatches("Ctrl+=", keyEvent("=", "Equal"))).toBe(true);
    expect(shortcutMatches("Ctrl+=", keyEvent("+", "Equal", true))).toBe(false);
  });

  it("records editable shortcuts in the same normalized format", () => {
    expect(shortcutFromEvent(keyEvent("+", "Equal", true))).toBe("Ctrl+Shift+=");
    expect(
      shortcutFromEvent(new KeyboardEvent("keydown", { key: "F7", code: "F7" })),
    ).toBe("F7");
  });
});
