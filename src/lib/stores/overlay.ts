import { writable } from "svelte/store";

export type OverlayMode = "commands" | "quick-open" | "search" | null;

export const overlayMode = writable<OverlayMode>(null);
