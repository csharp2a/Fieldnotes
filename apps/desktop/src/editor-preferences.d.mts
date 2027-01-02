export const EDITOR_SPLIT_STORAGE_KEY: string;
export function clampEditorSplit(value: number): number;
export function readEditorSplit(storage: Pick<Storage, "getItem">): number;
