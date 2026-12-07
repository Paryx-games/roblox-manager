import assert from "node:assert/strict";
import test from "node:test";
import { groupMarker } from "../frontend/lib/groupMarker.ts";

test("a group marker takes the group's colour and mutes ungrouped or unknown groups", () => {
    const groups = [{ name: "Mains", color: [62, 99, 246] }, { name: "Alts", color: null }];
    assert.equal(groupMarker(groups, "Mains")["--group-color"], "rgb(62, 99, 246)");
    assert.equal(groupMarker(groups, "Alts")["--group-color"], "var(--text-muted)");
    assert.equal(groupMarker(groups, "")["--group-color"], "var(--text-muted)");
});
