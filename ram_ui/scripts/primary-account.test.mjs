import assert from "node:assert/strict";
import test from "node:test";
import { disabledIds, enabledIds, launchSelection, primaryAccountId, withPrimary } from "../frontend/lib/primaryAccount.ts";

const accounts = [
  { userId: 1, isPrimary: false, isDisabled: false },
  { userId: 2, isPrimary: true, isDisabled: false },
  { userId: 3, isPrimary: false, isDisabled: true },
];

test("an untouched picker starts with the primary account", () => {
  assert.deepEqual([...withPrimary(accounts, new Set())], [2]);
});

test("an existing choice is never changed", () => {
  const chosen = new Set([1]);
  assert.equal(withPrimary(accounts, chosen), chosen);
});

test("a disabled or missing primary selects nothing", () => {
  const disabled = [{ userId: 3, isPrimary: true, isDisabled: true }];
  assert.equal(primaryAccountId(disabled), undefined);
  assert.equal(withPrimary(disabled, new Set()).size, 0);
  assert.equal(withPrimary([], new Set()).size, 0);
});

test("a launch picker never starts with a disabled account ticked", () => {
  assert.deepEqual([...launchSelection(accounts, new Set([3]))], [2]);
  assert.deepEqual([...launchSelection(accounts, new Set([1, 3]))], [1]);
});

test("disabled accounts are dropped from a launch", () => {
  assert.deepEqual([...disabledIds(accounts)], [3]);
  assert.deepEqual(enabledIds(accounts, new Set([1, 3, 9])), [1, 9]);
});
