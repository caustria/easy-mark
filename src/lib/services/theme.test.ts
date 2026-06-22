// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from "vitest";
import { applyTheme, themes } from "./theme";

afterEach(() => {
  document.documentElement.removeAttribute("data-theme");
  document.documentElement.removeAttribute("style");
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("theme registry", () => {
  it("ships the required themes", () => {
    expect(themes.map((theme) => theme.id)).toEqual([
      "nord",
      "true-black",
      "white",
      "sepia",
    ]);
  });

  it("maps follow-system through the selected light and dark themes", () => {
    const listeners: Array<() => void> = [];
    let dark = false;
    vi.stubGlobal("matchMedia", () => ({
      get matches() {
        return dark;
      },
      addEventListener: (_event: string, listener: () => void) => listeners.push(listener),
      removeEventListener: vi.fn(),
    }));

    const stop = applyTheme("system", "sepia", "true-black");
    expect(document.documentElement.dataset.theme).toBe("sepia");
    dark = true;
    listeners[0]?.();
    expect(document.documentElement.dataset.theme).toBe("true-black");
    stop();
  });
});
