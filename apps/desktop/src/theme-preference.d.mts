export type ThemePreference = "system" | "light" | "dark";
export const THEME_STORAGE_KEY: string;
export function readThemePreference(storage: Pick<Storage, "getItem">): ThemePreference;
export function resolveTheme(preference: string, systemPrefersDark: boolean): "light" | "dark";
