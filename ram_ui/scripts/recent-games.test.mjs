import assert from "node:assert/strict";
import test from "node:test";
import { recentGames } from "../frontend/lib/recentGames.ts";

const event = (id, placeId, location = "", kind = "joined") => ({ id, placeId, location, kind, userId: 1, jobId: null, observedAt: "2026-01-01T00:00:00Z" });

test("recent games are newest first, listed once and limited", () => {
  const games = recentGames([event(1, 10, "First"), event(2, 20, "Second"), event(3, 10, "First")], 5);
  assert.deepEqual(games, [{ placeId: 10, name: "First" }, { placeId: 20, name: "Second" }]);
  assert.equal(recentGames([event(1, 1), event(2, 2), event(3, 3)], 2).length, 2);
});

test("events without a game to play are left out", () => {
  assert.deepEqual(recentGames([event(1, null, "Website", "online"), event(2, 30, "Editor", "studio")]), []);
});

test("a game keeps an older name when the newest event has none", () => {
  assert.deepEqual(recentGames([event(1, 10, "Named"), event(2, 10)]), [{ placeId: 10, name: "Named" }]);
  assert.deepEqual(recentGames([event(1, 10)]), [{ placeId: 10, name: "Place 10" }]);
});
