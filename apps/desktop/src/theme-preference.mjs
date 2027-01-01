export const THEME_STORAGE_KEY = "fieldnotes-theme";

const THEMES = new Set(["system", "light", "dark"]);

export function readThemePreference(storage) {
  const value = storage.getItem(THEME_STORAGE_KEY);
  return THEMES.has(value) ? value : "system";
}

export function resolveTheme(preference, systemPrefersDark) {
  if (preference === "system") return systemPrefersDark ? "dark" : "light";
  return preference === "light" || preference === "dark" ? preference : "dark";
}
