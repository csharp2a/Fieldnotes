import type { PalettePreference } from "./theme-preference.mjs";

export interface PaletteTokens {
  bg: string;
  panel: string;
  line: string;
  muted: string;
  text: string;
  teal: string;
  amber: string;
  accentContrast: string;
  accentSoft: string;
  accentText: string;
  rail: string;
  surface: string;
  surfaceHover: string;
  controlBg: string;
  controlText: string;
  controlBorder: string;
  cardBg: string;
  cardBorder: string;
  heroBg: string;
}

export function getPaletteTokens(palette: PalettePreference, theme: "light" | "dark"): PaletteTokens;
export function applyAppearancePalette(root: Pick<HTMLElement, "style">, palette: PalettePreference, theme: "light" | "dark"): void;
