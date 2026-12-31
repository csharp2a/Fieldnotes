export function isSearchNoResults(state: {
  noteCount: number;
  searching: boolean;
  hasError: boolean;
  resultCount: number;
}): boolean;
export function isSearchApiError(error: unknown): boolean;
