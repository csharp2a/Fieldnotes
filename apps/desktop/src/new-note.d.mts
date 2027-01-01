export type ActiveNoteForRefresh = { path: string; isNew?: boolean } | null;
export function buildNewNotePath(title: string, folder?: string): string;
export function shouldRefreshActiveNote(active: ActiveNoteForRefresh, notePaths: string[]): boolean;
