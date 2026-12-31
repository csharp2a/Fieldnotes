import test from "node:test";
import assert from "node:assert/strict";
import {
  loadSavedSearches,
  makeSavedSearch,
  removeSavedSearch,
  savedSearchesStorageKey,
  upsertSavedSearch,
} from "../src/saved-searches.mjs";

class MemoryStorage {
  values = new Map();
  getItem(key) { return this.values.get(key) ?? null; }
  setItem(key, value) { this.values.set(key, value); }
}

test("saved searches have stable identities and trimmed query/filter values", () => {
  assert.deepEqual(makeSavedSearch("  antenna AND analyzer  ", " Projects/Radio ", " #ham "), {
    id: '["antenna AND analyzer","Projects/Radio","#ham"]',
    query: "antenna AND analyzer",
    folder: "Projects/Radio",
    tag: "#ham",
  });
});

test("saving the same query/filter combination replaces it without deleting variants", () => {
  const original = makeSavedSearch("antenna", "", "");
  const filtered = makeSavedSearch("antenna", "Radio", "");
  const updated = makeSavedSearch(" antenna ", "", "");
  assert.deepEqual(upsertSavedSearch([original, filtered], updated), [updated, filtered]);
});

test("saved searches are isolated by library and tolerate malformed stored data", () => {
  const storage = new MemoryStorage();
  const saved = makeSavedSearch('"field day"', "", "event");
  storage.setItem(savedSearchesStorageKey("/one"), JSON.stringify([saved]));
  storage.setItem(savedSearchesStorageKey("/broken"), "not json");
  assert.deepEqual(loadSavedSearches(storage, "/one"), [saved]);
  assert.deepEqual(loadSavedSearches(storage, "/two"), []);
  assert.deepEqual(loadSavedSearches(storage, "/broken"), []);
});

test("removing a saved search leaves other entries unchanged", () => {
  const first = makeSavedSearch("antenna", "", "");
  const second = makeSavedSearch("dipole", "", "");
  assert.deepEqual(removeSavedSearch([first, second], first.id), [second]);
});
