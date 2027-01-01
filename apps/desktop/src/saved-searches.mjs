export function savedSearchesStorageKey(libraryRoot) {
  return `fieldnotes:saved-searches:${libraryRoot}`;
}

export function makeSavedSearch(query, folder = "", tag = "") {
  const normalized = {
    query: query.trim(),
    folder: folder.trim(),
    tag: tag.trim(),
  };
  return { id: JSON.stringify([normalized.query, normalized.folder, normalized.tag]), ...normalized };
}

export function upsertSavedSearch(searches, search) {
  return [search, ...searches.filter((entry) => entry.id !== search.id)];
}

export function removeSavedSearch(searches, id) {
  return searches.filter((search) => search.id !== id);
}

export function loadSavedSearches(storage, libraryRoot) {
  if (!libraryRoot) return [];
  try {
    const saved = JSON.parse(storage.getItem(savedSearchesStorageKey(libraryRoot)) ?? "[]");
    if (!Array.isArray(saved)) return [];
    return saved
      .filter((item) => item && typeof item.query === "string" && item.query.trim())
      .map((item) => makeSavedSearch(
        item.query,
        typeof item.folder === "string" ? item.folder : "",
        typeof item.tag === "string" ? item.tag : "",
      ));
  } catch {
    return [];
  }
}
