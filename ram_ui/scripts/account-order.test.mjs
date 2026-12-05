import assert from "node:assert/strict";
import test from "node:test";
import { groupAccounts, sortAccounts } from "../frontend/lib/accountOrder.ts";

const accounts = [
  { username: "d", group: "", isPinned: false, sortOrder: 0 },
  { username: "c", group: "Alts", isPinned: false, sortOrder: 2 },
  { username: "b", group: "Alts", isPinned: true, sortOrder: 3 },
  { username: "a", group: "Main", isPinned: false, sortOrder: 1 },
  { username: "e", group: "Unsaved", isPinned: false, sortOrder: 4 },
];
const flatten = sections => sections.map(([name, members]) => [name, members.map(account => account.username)]);

test("custom order puts pins first inside saved groups, with ungrouped last", () => {
  const sorted = sortAccounts(accounts, { mode: "custom", descending: false });
  assert.deepEqual(flatten(groupAccounts(sorted, ["Main", "Alts"])), [["Main", ["a"]], ["Alts", ["b", "c"]], ["Unsaved", ["e"]], ["Ungrouped", ["d"]]]);
});

test("other sort modes follow the chosen direction and tolerate missing details", () => {
  assert.deepEqual(sortAccounts(accounts, { mode: "username", descending: true }).map(account => account.username), ["e", "d", "c", "b", "a"]);
  assert.equal(sortAccounts([{}, { createdAt: "2020-01-01" }], { mode: "accountAge", descending: false }).length, 2);
});
