export type ThemePreference = "system" | "light" | "dark";
export type PalettePreference = "fieldnotes" | "forest" | "signal" | "violet";
export const THEME_STORAGE_KEY: string;
export const PALETTE_STORAGE_KEY: string;
export function readThemePreference(storage: Pick<Storage, "getItem">): ThemePreference;
export function readPalettePreference(storage: Pick<Storage, "getItem">): PalettePreference;
export function resolveTheme(preference: string, systemPrefersDark: boolean): "light" | "dark";
