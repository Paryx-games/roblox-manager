import assert from "node:assert/strict";
import test from "node:test";
import { parseSearchTerms, searchEach } from "../frontend/lib/connectionSearch.ts";

test("comma separated names are trimmed, de-duplicated and lose a leading at sign", () => {
  assert.deepEqual(parseSearchTerms(" Synthetic1, @synthetic2 ,,SYNTHETIC1, 123 "), ["Synthetic1", "synthetic2", "123"]);
  assert.deepEqual(parseSearchTerms(" , "), []);
});

test("lookups run one at a time and keep partial results", async () => {
  let running = 0;
  const result = await searchEach(["a", "none", "broken", "b"], async (term) => {
    assert.equal(running++, 0);
    await Promise.resolve();
    running--;
    if (term === "broken") throw new Error("synthetic");
    return term === "none" ? [] : [{ userId: 1 }];
  }, () => true);
  assert.deepEqual(result, { users: [{ userId: 1 }], missing: ["none"], failed: ["broken"] });
});

test("a superseded search stops requesting", async () => {
  const asked = [];
  await searchEach(["a", "b"], async (term) => { asked.push(term); return []; }, () => asked.length === 0);
  assert.deepEqual(asked, ["a"]);
});
