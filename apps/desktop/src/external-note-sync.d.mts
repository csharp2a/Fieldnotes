export type ExternalNoteChange = "unchanged" | "reload" | "preserve-local";

export function classifyExternalNoteChange(
  baseContent: string,
  draftContent: string,
  diskContent: string,
): ExternalNoteChange;
