import test from "node:test";
import assert from "node:assert/strict";
import { readPalettePreference, readThemePreference, resolveTheme } from "../src/theme-preference.mjs";

test("loads only supported theme preferences and defaults to system", () => {
  const values = new Map();
  const storage = { getItem: (key) => values.get(key) ?? null };
  assert.equal(readThemePreference(storage), "system");
  values.set("fieldnotes-theme", "light");
  assert.equal(readThemePreference(storage), "light");
  values.set("fieldnotes-theme", "sepia");
  assert.equal(readThemePreference(storage), "system");
});

test("loads supported color palettes and defaults to Fieldnotes", () => {
  const values = new Map();
  const storage = { getItem: (key) => values.get(key) ?? null };
  assert.equal(readPalettePreference(storage), "fieldnotes");
  values.set("fieldnotes-palette", "signal");
  assert.equal(readPalettePreference(storage), "signal");
  values.set("fieldnotes-palette", "unknown");
  assert.equal(readPalettePreference(storage), "fieldnotes");
});

test("resolves system preference and preserves explicit light/dark choices", () => {
  assert.equal(resolveTheme("system", false), "light");
  assert.equal(resolveTheme("system", true), "dark");
  assert.equal(resolveTheme("light", true), "light");
  assert.equal(resolveTheme("dark", false), "dark");
});
