export function classifyExternalNoteChange(baseContent, draftContent, diskContent) {
  if (diskContent === baseContent) return "unchanged";
  return draftContent === baseContent ? "reload" : "preserve-local";
}
