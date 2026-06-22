import type { ThemeId, ThemePreference } from "$lib/types/settings";

export const themes: ReadonlyArray<{ id: ThemeId; label: string; dark: boolean }> = [
  { id: "nord", label: "Nord", dark: true },
  { id: "true-black", label: "True Black", dark: true },
  { id: "white", label: "White", dark: false },
  { id: "sepia", label: "Sepia", dark: false },
];

export function applyTheme(
  preference: ThemePreference,
  systemLightTheme: ThemeId,
  systemDarkTheme: ThemeId,
): () => void {
  const media = window.matchMedia("(prefers-color-scheme: dark)");
  const update = () => {
    const resolved =
      preference === "system"
        ? media.matches
          ? systemDarkTheme
          : systemLightTheme
        : preference;
    const dark = themes.find((theme) => theme.id === resolved)?.dark ?? true;
    document.documentElement.dataset.theme = resolved;
    document.documentElement.style.colorScheme = dark ? "dark" : "light";
    window.dispatchEvent(new CustomEvent("easy-mark-theme-change", { detail: resolved }));
  };
  update();
  if (preference === "system") media.addEventListener("change", update);
  return () => media.removeEventListener("change", update);
}
