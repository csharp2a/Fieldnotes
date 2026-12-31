import test from "node:test";
import assert from "node:assert/strict";
import { nextSearchFocusIndex } from "../src/search-navigation.mjs";

test("ArrowDown from the search input focuses the first result", () => {
  assert.equal(nextSearchFocusIndex("ArrowDown", -1, 3), 0);
});

test("ArrowUp from the search input focuses the last result", () => {
  assert.equal(nextSearchFocusIndex("ArrowUp", -1, 3), 2);
});

test("arrow navigation moves among results and returns to search above the first", () => {
  assert.equal(nextSearchFocusIndex("ArrowDown", 0, 3), 1);
  assert.equal(nextSearchFocusIndex("ArrowUp", 0, 3), -1);
});

test("Home and End focus the first and last result", () => {
  assert.equal(nextSearchFocusIndex("Home", 2, 3), 0);
  assert.equal(nextSearchFocusIndex("End", 0, 3), 2);
});

test("navigation stays inside the result range and handles empty results", () => {
  assert.equal(nextSearchFocusIndex("ArrowDown", 2, 3), 2);
  assert.equal(nextSearchFocusIndex("ArrowUp", -1, 0), -1);
});
