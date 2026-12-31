export function isSearchNoResults({ noteCount, searching, hasError, resultCount }) {
  return noteCount > 0 && !searching && !hasError && resultCount === 0;
}

export function isSearchApiError(error) {
  return String(error).includes("search failed:");
}
