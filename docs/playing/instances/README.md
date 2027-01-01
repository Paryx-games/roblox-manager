---
description: Inspect running Roblox clients, focus windows, and join a matched server.
icon: window-maximize
---

# Running instances

The title bar shows a loading indicator while launch requests are queued, starting or retrying. After a client appears, RM uses a presence check started after launch to confirm the requested game, or online/in-game presence for a Home launch. This is a best-effort indication, not confirmation from Roblox's loading screen. Unconfirmed clients stop showing as loading after 90 seconds; launches that never produce a client use the existing launch timeout and warning.

Open **Instances** to see running Roblox clients, including clients that Roblox Manager did not launch. The toolbar shows the running count and offers **Refresh**, **Arrange windows** and **Close all Roblox**.

## Understand the rows

Each row shows the account, process ID (PID), Place ID, Job ID, match type, launch time and available actions. Unknown values mean RM has not established that information.

| Match     | Meaning                                                                            | Individual Close                                          |
| --------- | ---------------------------------------------------------------------------------- | --------------------------------------------------------- |
| Exact     | A launch token in the client's process command line identifies the managed launch. | Available, with confirmation and a further process check. |
| Inferred  | Estimated from launch order rather than a verified token.                          | Disabled.                                                 |
| Unmatched | The client's account could not be identified.                                      | Disabled.                                                 |

The **Job ID** column shows the public server ID from a recent presence response. Saved accounts with usable credentials are checked using their own login, so another account's limited view does not hide their server details. These checks run sequentially in the existing background refresh. It requires an exact account match, one tracked client for that account, the same Place ID, and a presence check started after launch. Presence older than 30 seconds is treated as stale. Unknown, stale or ambiguous server IDs stay **Unknown**.

An inferred match is a guess. An unmatched row is not evidence that the account's credentials are invalid.

## Focus or arrange clients

Use **Focus** to bring a client's window forward. Use **Arrange windows** to apply the layout configured in Settings. A process that has not created a usable window may not be focusable yet.

## Join a client's server

1. Choose the valid accounts to launch in **Join server as**.
2. Find the client's row and choose **Join server**.
3. Wait for RM to resolve the destination and launch the selected accounts.

Server join requires an identified account and usable destination information. It is unavailable for unmatched clients. The running account is excluded from the accounts being launched. Private-server permissions and server availability still apply.

When the target is a saved account with usable credentials, **Join server** checks its live presence using that account's login before launching the selected accounts. External players are checked using the joining account's login. Missing or hidden presence does not prove that the player has stopped playing, and RM cannot join until Roblox returns a valid place and Job ID.

## Close clients

**Close** closes one exactly matched client after confirmation. For a client RM only estimated or could not identify, the button is off and the row says so: close that client in Roblox. **Close all Roblox** closes every Roblox client, including clients launched outside RM. The global action follows the **Ask before closing all Roblox clients** preference.

## Monitor CPU and RAM

The **Limits** tab in the sidebar sets per-client CPU and resident-memory thresholds. Use the slider or enter a number. The CPU percentage is normalized to the computer's total logical-processor capacity; RAM is the client's working set in MB. An unset threshold is off. Existing CPU and memory values saved in Settings are reused as thresholds, and with **Throttle** the CPU value also caps new launches.

Only exactly attributed clients launched through RM are monitored. Inferred and unmatched clients are left alone. Each client is reported once per resource while RM is running:

* **Warn** sends a Windows notification and a Discord event if the event and destination are enabled in Settings.
* **Slow down** holds CPU use at the selected percentage with a Windows hard cap. It is available for CPU only, because Windows cannot smoothly throttle RAM. Clients you launch while it is saved start with the cap. A client that was already running is capped once it goes clearly over the threshold, with the same notifications as Warn. If Windows refuses, RM says so. A cap stays until that client closes, so relaunch to change it. If Windows refuses the cap on a new launch, RM stops that client and reports the failed launch.
* **Close** quietly closes only the verified RM client. If Windows cannot verify or close the client, RM reports the failure once, keeps trying while it stays over, and otherwise leaves it running.

The monitor checks every few seconds. Notifications may be delayed by that polling interval. Windows notifications require the installed app; the Tauri notification plugin does not provide branded Windows notifications in development.

## Configure future clients

The **Launch** tab in the sidebar saves shared FPS, graphics quality, fullscreen and audio defaults for future launches. It does not change the selected running client's settings. See [Client controls](client-controls.md) for the enable/save steps and what happens when overrides are disabled.

Closing clients can interrupt game sessions. Use Focus if you only want to switch windows. See [Multi-instance](../multi-instance.md) for launching several clients and [Settings](../../settings-and-security/settings.md) for launch and layout preferences.
