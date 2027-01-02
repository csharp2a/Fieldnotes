export const THEME_STORAGE_KEY = "fieldnotes-theme";
export const PALETTE_STORAGE_KEY = "fieldnotes-palette";

const THEMES = new Set(["system", "light", "dark"]);
const PALETTES = new Set(["fieldnotes", "forest", "signal", "violet"]);

export function readThemePreference(storage) {
  const value = storage.getItem(THEME_STORAGE_KEY);
  return THEMES.has(value) ? value : "system";
}

export function readPalettePreference(storage) {
  const value = storage.getItem(PALETTE_STORAGE_KEY);
  return PALETTES.has(value) ? value : "fieldnotes";
}

export function resolveTheme(preference, systemPrefersDark) {
  if (preference === "system") return systemPrefersDark ? "dark" : "light";
  return preference === "light" || preference === "dark" ? preference : "dark";
}
