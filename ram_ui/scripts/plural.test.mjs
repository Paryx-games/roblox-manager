import assert from "node:assert/strict";
import test from "node:test";
import { launchStarted, plural } from "../frontend/lib/plural.ts";

test("a started launch says how many accounts it covers", () => {
  assert.equal(launchStarted(1), "Starting Roblox for 1 account. Check Instances for progress.");
  assert.match(launchStarted(3), /3 accounts/);
});

test("only a count of one is singular", () => {
  assert.equal(plural(0, "account"), "0 accounts");
  assert.equal(plural(1, "account"), "1 account");
  assert.equal(plural(2, "account"), "2 accounts");
  assert.equal(plural(1200, "result"), "1,200 results");
  assert.equal(plural(2, "entry", "entries"), "2 entries");
});
