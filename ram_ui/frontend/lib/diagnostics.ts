import type { SettingsSnapshot } from "./ipc";

export type InfoRow = [label: string, value: string, tip?: string];
export type InfoGroup = { title: string; rows: InfoRow[] };
export type ViewSize = { width: number; height: number; scale: number };

const toggle = (on: boolean) => (on ? "Enabled" : "Disabled");

function duration(seconds: number) {
  const minutes = Math.floor(seconds / 60);
  return minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}

function utc(seconds: number) {
  const date = new Date(seconds * 1000);
  return Number.isNaN(date.getTime()) ? "Unknown" : `${date.toISOString().slice(0, 16).replace("T", " ")} UTC`;
}

export const lastCrashTitle = "Last crash";

function crashRows(crash: SettingsSnapshot["diagnostics"]["lastCrash"]): InfoRow[] {
  if (!crash) return [["Recorded", "None"]];
  return [
    ["When", utc(crash.at)],
    ["Type", crash.kind === "interface" ? "Interface browser failure" : "App error"],
    ["RM version", crash.version],
    ...(crash.location ? [["Source location", crash.location] as InfoRow] : []),
  ];
}

/** Everything on the Info page. It is copied into public issue reports, so no paths or account details. */
export function infoGroups(snapshot: SettingsSnapshot, view: ViewSize): InfoGroup[] {
  const { config, diagnostics, monitors, startupRegistered } = snapshot;
  const outOfSync = startupRegistered !== null && startupRegistered !== config.startupWithWindows;
  const startup = startupRegistered === null ? "Unavailable" : outOfSync ? "Out of sync" : toggle(startupRegistered);
  const displays = monitors.map((monitor) => `${monitor.total_w} x ${monitor.total_h}${monitor.is_primary ? " (primary)" : ""}`);
  return [
    { title: "Roblox Manager", rows: [
      ["Version", snapshot.appVersion],
      ["Build", diagnostics.debugBuild ? "Debug" : "Release"],
      ["Architecture", snapshot.systemArchitecture],
      ["WebView2", diagnostics.webviewVersion ?? "Unavailable"],
      ["Log level", config.logLevel],
      ["Running for", duration(diagnostics.uptimeSeconds ?? 0)],
      ["Interface failures", `${diagnostics.interfaceFailures ?? 0} since start`],
    ] },
    { title: lastCrashTitle, rows: crashRows(diagnostics.lastCrash) },
    { title: "This PC", rows: [
      ["Windows", diagnostics.windowsVersion ?? "Unavailable"],
      ["Displays", displays.join(", ") || "Unavailable"],
      ["Window", `${view.width} x ${view.height} at ${Math.round(view.scale * 100)}% scale`],
    ] },
    { title: "Roblox", rows: [
      ["Status", snapshot.robloxRunning ? "Running" : "Not running"],
      ["Installed version", diagnostics.robloxVersion ?? "Not found"],
      ["Launch handler", diagnostics.launchHandler ?? "Not registered"],
      ["Custom player path", config.robloxPlayerPath ? "Set" : "Not set"],
      ["Multi-instance", toggle(config.multiInstanceEnabled)],
    ] },
    { title: "Setup", rows: [
      ["Saved accounts", String(diagnostics.accountCount)],
      ["Account lock", snapshot.hasPassword ? "Password" : "Device"],
      ["Windows startup", startup, outOfSync ? "Change Start RM with Windows, save, then set it to the desired state and save again." : undefined],
      ["Privacy mode", toggle(config.privacyMode)],
      ["Window tiling", config.autoArrangeWindows ? "Automatic" : "Manual"],
      ["Discord webhook", snapshot.hasDiscordWebhook ? "Connected" : "Not configured"],
    ] },
  ];
}

/** One value copied on its own, named so it still makes sense when pasted. */
export function infoLine(label: string, value: string) {
  return `**${label}:** ${value}`;
}

export function infoReport(groups: InfoGroup[]): string {
  return groups.map((group) => [`**${group.title}**`, ...group.rows.map(([label, value]) => `- ${label}: ${value}`)].join("\n")).join("\n\n");
}
