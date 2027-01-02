import test from "node:test";
import assert from "node:assert/strict";
import mermaid from "mermaid";
import { mermaidConfig } from "../src/mermaid-config.mjs";

for (const theme of ["light", "dark"]) {
  test(`Mermaid ${theme} SVG uses renderer-independent colors and preserves labels`, async () => {
    mermaid.initialize(mermaidConfig(theme));
    const { svg } = await mermaid.render(`mermaid-regression-${theme}`, "flowchart TD\n  A[Start] --> B[Process] --> C[Finish]");

    assert.equal(mermaidConfig(theme).theme, theme === "dark" ? "dark" : "default");
    assert.match(svg, /Start/);
    assert.match(svg, /Process/);
    assert.match(svg, /Finish/);
    assert.match(svg, /fill="#(?:[0-9a-f]{3,8})"/i);
    assert.doesNotMatch(svg, /var\(/);
  });
}
