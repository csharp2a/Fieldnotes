import test from "node:test";
import assert from "node:assert/strict";
import { classifyExternalNoteChange } from "../src/external-note-sync.mjs";

test("ignores unchanged disk content", () => {
  assert.equal(classifyExternalNoteChange("base", "base", "base"), "unchanged");
});

test("reloads external content when the editor has no local edits", () => {
  assert.equal(classifyExternalNoteChange("base", "base", "external"), "reload");
});

test("preserves local edits when disk content changes", () => {
  assert.equal(classifyExternalNoteChange("base", "local", "external"), "preserve-local");
});
