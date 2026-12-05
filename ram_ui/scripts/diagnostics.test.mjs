import assert from "node:assert/strict";
import test from "node:test";
import { infoGroups, infoLine, infoReport } from "../frontend/lib/diagnostics.ts";

const snapshot = {
  appVersion: "9.9.9", systemArchitecture: "x86_64", hasPassword: false, hasDiscordWebhook: true, robloxRunning: false, startupRegistered: null,
  monitors: [{ total_w: 1920, total_h: 1080, is_primary: true }],
  config: { logLevel: "info", robloxPlayerPath: "C:\\Users\\synthetic\\player.exe", customGameArgs: "--synthetic-secret", multiInstanceEnabled: true, privacyMode: false, autoArrangeWindows: false, startupWithWindows: false },
  diagnostics: { windowsVersion: null, webviewVersion: "1.2.3", robloxVersion: "version-0a1b", launchHandler: "Roblox", accountCount: 3, debugBuild: false },
};

test("the copied report has versions and never configured paths or arguments", () => {
  const report = infoReport(infoGroups(snapshot, { width: 1200, height: 760, scale: 1.5 }));
  assert.match(report, /- Installed version: version-0a1b/);
  assert.match(report, /- Custom player path: Set/);
  assert.match(report, /- Window: 1200 x 760 at 150% scale/);
  assert.match(report, /- Windows: Unavailable/);
  assert.doesNotMatch(report, /synthetic|Users/);
});

test("the last crash lists only its time, type, version and source location", () => {
  const view = { width: 1200, height: 760, scale: 1 };
  assert.match(infoReport(infoGroups(snapshot, view)), /Last crash\*\*\n- Recorded: None/);
  const crashed = { ...snapshot, diagnostics: { ...snapshot.diagnostics, uptimeSeconds: 3900, lastCrash: { at: 0, kind: "app", version: "9.9.8", location: "main.rs:3" } } };
  const report = infoReport(infoGroups(crashed, view));
  assert.match(report, /- Running for: 1 h 5 min/);
  assert.match(report, /- When: 1970-01-01 00:00 UTC\n- Type: App error\n- RM version: 9.9.8\n- Source location: main.rs:3/);
});

test("a single copied value carries its name in bold", () => {
  assert.equal(infoLine("Version", "9.9.9"), "**Version:** 9.9.9");
});
