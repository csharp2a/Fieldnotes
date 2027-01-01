import test from "node:test";
import assert from "node:assert/strict";
import { isSearchNoResults, isSearchApiError } from "../src/search-state.mjs";

test("recognizes search API failures without classifying unrelated refresh errors", () => {
  assert.equal(isSearchApiError(new Error("ApiRequestError: search failed: unterminated string")), true);
  assert.equal(isSearchApiError(new Error("network timeout")), false);
});

test("does not show no-results state for an empty library", () => {
  assert.equal(isSearchNoResults({ noteCount: 0, searching: false, hasError: false, resultCount: 0 }), false);
});

test("shows no-results state after a successful search in a non-empty library", () => {
  assert.equal(isSearchNoResults({ noteCount: 1, searching: false, hasError: false, resultCount: 0 }), true);
});

test("does not confuse loading, errors, or matches with no-results", () => {
  assert.equal(isSearchNoResults({ noteCount: 1, searching: true, hasError: false, resultCount: 0 }), false);
  assert.equal(isSearchNoResults({ noteCount: 1, searching: false, hasError: true, resultCount: 0 }), false);
  assert.equal(isSearchNoResults({ noteCount: 1, searching: false, hasError: false, resultCount: 2 }), false);
});
