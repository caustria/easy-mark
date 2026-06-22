export type CommandCategory = "File" | "Edit" | "View" | "Help";

export type AppCommand = {
  id: string;
  title: string;
  category: CommandCategory;
  shortcut?: string;
  defaultShortcut?: string;
  enabled?: () => boolean;
  run: () => void | Promise<void>;
};

const commands = new Map<string, AppCommand>();
const commandStore = writable<AppCommand[]>([]);
let shortcutOverrides: Record<string, string> = {};

function publish() {
  commandStore.set(
    [...commands.values()].map((command) => ({
      ...command,
      shortcut:
        command.id in shortcutOverrides
          ? shortcutOverrides[command.id] || undefined
          : command.defaultShortcut ?? command.shortcut,
    })),
  );
}

export const commandRegistry = {
  subscribe: commandStore.subscribe,
  register(entries: AppCommand[]) {
    for (const entry of entries) {
      commands.set(entry.id, {
        ...entry,
        defaultShortcut: entry.defaultShortcut ?? entry.shortcut,
      });
    }
    publish();
    return () => {
      for (const entry of entries) commands.delete(entry.id);
      publish();
    };
  },
  all() {
    let current: AppCommand[] = [];
    commandStore.subscribe((value) => (current = value))();
    return current;
  },
  execute(id: string) {
    const command = commands.get(id);
    if (command && (command.enabled?.() ?? true)) return command.run();
  },
  setShortcutOverrides(overrides: Record<string, string>) {
    shortcutOverrides = { ...overrides };
    publish();
  },
};

export function modifierLabel(): string {
  return navigator.platform.toLowerCase().includes("mac") ? "⌘" : "Ctrl";
}

/**
 * Match a keyboard event against a `shortcut` label such as `Ctrl+Shift+E` or
 * `⌘+,`. `Ctrl`/`⌘` both map to the platform primary modifier (ctrl or meta),
 * so a single binding string works across platforms.
 */
export function shortcutMatches(shortcut: string | undefined, event: KeyboardEvent): boolean {
  if (!shortcut) return false;
  const parts = shortcut.split("+").map((part) => part.trim());
  const key = parts.at(-1)?.toLowerCase() ?? "";
  if (!key) return false;
  const needsPrimary = parts.some((part) => part === "Ctrl" || part === "⌘");
  const needsShift = parts.includes("Shift");
  const needsAlt = parts.includes("Alt");
  if (needsPrimary !== (event.ctrlKey || event.metaKey)) return false;
  if (needsShift !== event.shiftKey) return false;
  if (needsAlt !== event.altKey) return false;
  if (key === "=") return event.code === "Equal";
  if (key === "-") return event.code === "Minus";
  return event.key.toLowerCase() === key;
}

export function shortcutFromEvent(event: KeyboardEvent): string | null {
  if (["Control", "Meta", "Shift", "Alt"].includes(event.key)) return null;
  const parts: string[] = [];
  if (event.ctrlKey || event.metaKey) parts.push(modifierLabel());
  if (event.altKey) parts.push("Alt");
  if (event.shiftKey) parts.push("Shift");
  let key = event.key;
  if (event.code === "Equal") key = "=";
  else if (event.code === "Minus") key = "-";
  else if (event.code === "Comma") key = ",";
  else if (event.code === "Period") key = ".";
  else if (event.code === "Space") key = "Space";
  else if (key.length === 1) key = key.toUpperCase();
  if (!parts.length && key.length === 1) return null;
  return [...parts, key].join("+");
}

import { writable } from "svelte/store";
