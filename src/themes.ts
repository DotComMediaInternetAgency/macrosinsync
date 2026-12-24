import { getCurrentWindow } from "@tauri-apps/api/window";

/** The colors themselves are in `index.css`, under `[data-theme]`. */
export const THEMES = [
  { id: "keycap", label: "Keycap", note: "Warm charcoal (default)", mode: "dark", swatch: ["#171614", "#282622", "#f0ad50"] },
  { id: "glass", label: "Liquid Glass", note: "Frosted panels", mode: "dark", swatch: ["#24306b", "#7a86c8", "#8fd3ff"] },
  { id: "midnight", label: "Midnight", note: "Deep blue", mode: "dark", swatch: ["#0d1220", "#1b2540", "#6ea8ff"] },
  { id: "graphite", label: "Graphite", note: "Neutral gray", mode: "dark", swatch: ["#1c1c1e", "#2c2c2e", "#0a84ff"] },
  { id: "daylight", label: "Daylight", note: "Light", mode: "light", swatch: ["#f5f4f1", "#ffffff", "#a85d00"] },
] as const;

export type ThemeId = (typeof THEMES)[number]["id"];

const STORAGE_KEY = "macrosinsync-theme";

export function applyTheme(id: ThemeId) {
  const theme = THEMES.find((t) => t.id === id) ?? THEMES[0];
  document.documentElement.dataset.theme = theme.id;
  localStorage.setItem(STORAGE_KEY, theme.id);
  // Keeps the native title bar and menus in step; a no-op in a plain browser.
  if ("__TAURI_INTERNALS__" in window) void getCurrentWindow().setTheme(theme.mode).catch(console.error);
}

/** Applied before the first snapshot arrives, so the window does not flash. */
export function applyStoredTheme() {
  applyTheme((localStorage.getItem(STORAGE_KEY) as ThemeId | null) ?? "keycap");
}
