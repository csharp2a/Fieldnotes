import test from "node:test";
import assert from "node:assert/strict";
import { clampEditorSplit, readEditorSplit } from "../src/editor-preferences.mjs";

test("editor split percentage is clamped to keep both panes usable", () => {
  assert.equal(clampEditorSplit(50), 50);
  assert.equal(clampEditorSplit(5), 25);
  assert.equal(clampEditorSplit(95), 75);
});

test("stored editor split falls back and rejects invalid values", () => {
  const values = new Map();
  const storage = { getItem: (key) => values.get(key) ?? null };
  assert.equal(readEditorSplit(storage), 50);
  values.set("fieldnotes-editor-split", "63");
  assert.equal(readEditorSplit(storage), 63);
  values.set("fieldnotes-editor-split", "not-a-number");
  assert.equal(readEditorSplit(storage), 50);
  values.set("fieldnotes-editor-split", "");
  assert.equal(readEditorSplit(storage), 50);
  values.set("fieldnotes-editor-split", "90");
  assert.equal(readEditorSplit(storage), 75);
});
