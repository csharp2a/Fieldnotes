export const EDITOR_SPLIT_STORAGE_KEY = "fieldnotes-editor-split";

export function clampEditorSplit(value) {
  if (!Number.isFinite(value)) return 50;
  return Math.min(75, Math.max(25, value));
}

export function readEditorSplit(storage) {
  const stored = storage.getItem(EDITOR_SPLIT_STORAGE_KEY);
  if (stored === null || stored.trim() === "") return 50;
  const value = Number(stored);
  return Number.isFinite(value) ? clampEditorSplit(value) : 50;
}
