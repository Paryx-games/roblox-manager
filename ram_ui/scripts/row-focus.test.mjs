import assert from "node:assert/strict";
import test from "node:test";
import { nextRowIndex, rowTabStop } from "../frontend/lib/rowFocus.ts";

test("Tab stops at the focused row, then the selected row, then the first", () => {
  assert.equal(rowTabStop([1, 2, 3], 3, 2), 3);
  assert.equal(rowTabStop([1, 2, 3], null, 2), 2);
  assert.equal(rowTabStop([1, 2, 3], 9, 8), 1, "rows hidden by a filter or closed group are not stops");
  assert.equal(rowTabStop([], 1, 1), null);
});

test("arrows move one row and stop at the ends", () => {
  assert.equal(nextRowIndex("ArrowDown", 0, 3), 1);
  assert.equal(nextRowIndex("ArrowDown", 2, 3), 2);
  assert.equal(nextRowIndex("ArrowUp", 0, 3), 0);
  assert.equal(nextRowIndex("Home", 2, 3), 0);
  assert.equal(nextRowIndex("End", 0, 3), 2);
  assert.equal(nextRowIndex("Enter", 1, 3), null);
  assert.equal(nextRowIndex("ArrowDown", -1, 3), null);
});
