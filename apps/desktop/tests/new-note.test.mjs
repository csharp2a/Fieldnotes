import test from "node:test";
import assert from "node:assert/strict";

const noteModule = await import("../src/new-note.mjs").catch(() => ({}));
const { buildNewNotePath, shouldRefreshActiveNote } = noteModule;

test("builds a Markdown note path from a title and library-relative folder", () => {
  assert.equal(buildNewNotePath("  Review notes  ", "Research/Radio"), "Research/Radio/Review notes.md");
  assert.equal(buildNewNotePath("Already.md", ""), "Already.md");
});

test("rejects empty names, path separators in names, and folders outside the library", () => {
  assert.throws(() => buildNewNotePath("  ", ""), /name/i);
  assert.throws(() => buildNewNotePath("../escape", ""), /name/i);
  assert.throws(() => buildNewNotePath("note", "../outside"), /relative|library/i);
  assert.throws(() => buildNewNotePath("note", "/outside"), /relative|library/i);
  assert.throws(() => buildNewNotePath("note", "C:\\outside"), /relative|library/i);
});

test("does not refresh a new unsaved note, but refreshes an existing active note", () => {
  assert.equal(shouldRefreshActiveNote({ path: "Untitled.md", isNew: true }, []), false);
  assert.equal(shouldRefreshActiveNote({ path: "Research/Note.md" }, ["Research/Note.md"]), true);
  assert.equal(shouldRefreshActiveNote({ path: "Removed.md" }, []), false);
  assert.equal(shouldRefreshActiveNote(null, []), false);
});
