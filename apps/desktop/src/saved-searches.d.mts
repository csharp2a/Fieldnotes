export type SavedSearch = { id: string; query: string; folder: string; tag: string };
export function savedSearchesStorageKey(libraryRoot: string): string;
export function makeSavedSearch(query: string, folder?: string, tag?: string): SavedSearch;
export function upsertSavedSearch(searches: SavedSearch[], search: SavedSearch): SavedSearch[];
export function removeSavedSearch(searches: SavedSearch[], id: string): SavedSearch[];
export function loadSavedSearches(storage: Pick<Storage, "getItem">, libraryRoot: string | null): SavedSearch[];
