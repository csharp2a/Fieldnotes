import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { applyAppearancePalette, getPaletteTokens } from "../src/appearance-palette.mjs";

const palettes = ["fieldnotes", "forest", "signal", "violet"];
const themes = ["light", "dark"];

function luminance(hex) {
  const channels = hex.slice(1).match(/../g).map((channel) => parseInt(channel, 16) / 255);
  const linear = channels.map((channel) => channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4);
  return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2];
}

function contrastRatio(first, second) {
  const values = [luminance(first), luminance(second)].sort((a, b) => b - a);
  return (values[0] + 0.05) / (values[1] + 0.05);
}

test("every palette changes the actual surfaces and accents in both themes", () => {
  for (const theme of themes) {
    const tokens = palettes.map((palette) => getPaletteTokens(palette, theme));
    assert.equal(new Set(tokens.map(({ bg }) => bg)).size, palettes.length, `${theme} backgrounds should differ`);
    assert.equal(new Set(tokens.map(({ panel }) => panel)).size, palettes.length, `${theme} panels should differ`);
    assert.equal(new Set(tokens.map(({ teal }) => teal)).size, palettes.length, `${theme} accents should differ`);
  }
});

test("palette text and settings controls retain readable contrast", () => {
  for (const palette of palettes) {
    for (const theme of themes) {
      const colors = getPaletteTokens(palette, theme);
      assert.ok(contrastRatio(colors.text, colors.bg) >= 4.5, `${palette}/${theme} main text contrast`);
      assert.ok(contrastRatio(colors.muted, colors.bg) >= 4.5, `${palette}/${theme} muted text contrast`);
      assert.ok(contrastRatio(colors.controlText, colors.controlBg) >= 4.5, `${palette}/${theme} control text contrast`);
    }
  }
});

test("applying a palette updates the root CSS variables used by the interface", () => {
  const values = new Map();
  const root = { style: { setProperty: (name, value) => values.set(name, value) } };
  applyAppearancePalette(root, "forest", "light");
  const colors = getPaletteTokens("forest", "light");
  for (const [name, value] of Object.entries(colors)) {
    const property = name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
    assert.equal(values.get(`--${property}`), value);
  }
});

test("settings selects and their option menus use explicit palette-aware colors", () => {
  const css = readFileSync(new URL("../src/App.css", import.meta.url), "utf8");
  assert.match(css, /\.settings-control select\s*\{[^}]*background:\s*var\(--control-bg\)/s);
  assert.match(css, /\.settings-control select\s*\{[^}]*color:\s*var\(--control-text\)/s);
  assert.match(css, /\.settings-control select option\s*\{[^}]*background:\s*var\(--control-bg\)[^}]*color:\s*var\(--control-text\)/s);
  assert.match(css, /:root\[data-theme="light"\] \.settings-control select\{[^}]*background:var\(--control-bg\)[^}]*color:var\(--control-text\)[^}]*color-scheme:light/);
});
