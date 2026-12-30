---
description: "What each setting does, section by section."
icon: gear
---

# Settings

Choose a section in the sidebar to open its page; sections with several parts list them underneath. Most edits form a draft that is kept while you move between pages: choose **Save** in the unsaved-changes bar (or press Ctrl+S) to apply it, or **Cancel** to discard changes. Actions such as changing encryption or testing a webhook have their own controls and confirmation flows.

| Section | What you set there |
| --- | --- |
| [Account storage](#account-storage) | Where saved logins are kept. |
| [Launching](#launching) | Startup, multi-instance, auto-relaunch, window layout and pacing. |
| [Privacy and identity](#privacy-and-identity) | Cleanup, MAC rotation and how accounts are displayed. |
| [App and data](#app-and-data) | Visible pages, advanced options, data paths and caches. |
| [Roblox installation](#roblox-installation) | Which Roblox player RM uses. |
| [Launch arguments and FastFlags](#launch-arguments-and-fastflags) | Extra options passed to Roblox. |
| [Discord notifications](#discord-notifications) | Webhooks and the events sent to them. |
| [Account encryption](#account-encryption) | How the account store unlocks. |
| [Development](#development) | Logging, Roblox singleton handles and test notifications. |
| [Info](#info) | Version and system details for bug reports. |

## Account storage

**Use Windows Credential Manager** keeps each account login in Credential Manager instead of inside the encrypted account file. Saving a change moves existing logins to the chosen place, and needs the account store unlocked. This is separate from how the file itself unlocks.

If `config.json` cannot be read, RM keeps a copy named `config.json.invalid-<number>` beside it and restores the previous `config.json.bak`. Defaults are used only if neither can be read.

## Launching

### App startup

* **Start RM with Windows** starts the manager when your Windows user signs in.
* **Start minimised to the tray** keeps the window hidden when Windows starts RM. Click the tray icon, or open RM again, to show it; right-click the icon to quit. The icon goes away once the window is shown. With multi-instance on, RM takes the Roblox singleton as soon as it starts, before you open anything. In password mode, saved accounts stay locked until you open the window and unlock. RM opened by you, or restarted from Settings, always shows its window.
* **Check accounts on startup** checks saved credentials when RM starts.

**Auto-launch on startup** launches the configured Account ID into the configured Place ID once after the store unlocks. Password mode waits for you to unlock. Startup launch verifies that account and uses the normal launch queue, privacy cleanup, custom arguments, FastFlags and window arrangement. Invalid or missing targets stop with a notice; failures are not retried automatically. Changes apply on the next RM restart. Existing configurations without a Place ID must be completed before startup launch can run. Turning off **Check accounts on startup** skips the initial roster check; the normal five-minute checks continue, and startup launch still checks its own account.

For Windows startup, **Unavailable** means Windows could not be queried and **Out of sync** means the registration differs from the saved setting; change **Start RM with Windows**, save, then set it to the desired state and save again.

### Launch safeguards

**Enable multi-instance** allows several Roblox clients. Close existing Roblox clients and tray processes before enabling it.

RM retains both Roblox singleton names for its session, including legacy versions that use an event instead of a mutex. It does not change an existing event's state or close handles inside Roblox. If setup fails, RM releases its partial acquisitions; correct the reported problem and retry saving the draft without restarting RM. An RM session that encountered this error before upgrading needs one restart to load the fix.

Newly created mutexes are claimed immediately and stay owned by a dedicated RM thread until RM exits. If another Roblox client or multi-instance tool already owns a mutex, the launch reports `multi_instance_setup_failed`; close the other owner and retry. While multi-instance is on, RM also checks every few seconds and takes the singleton as soon as no Roblox client is running, so a client opened outside RM (from a browser link, say) only blocks launches until it is closed. After upgrading, close Roblox and restart RM before launching multiple accounts.

**Close Roblox tray and background processes automatically** clears leftover background clients. **Confirm before killing all Roblox instances** controls confirmation for the separate close-all action; it does not enable automatic cleanup.

### Auto-relaunch

Auto-relaunch starts an account's client again, with the same place, server and options. It is off by default and has two switches: after Roblox crashes, and after Roblox is closed outside RM. Windows reports a client ended from Task Manager as a crash. Choose how long RM waits and how many relaunches it tries in a row; the count starts over once a client stays open for 10 minutes. RM only relaunches clients it launched itself and identified exactly, while RM is running. It never relaunches a client you close from RM (including **Close all Roblox**), one stopped by a CPU or RAM limit, or one replaced because multi-instance is off. A disconnect or kick screen that leaves Roblox open does not count. If a relaunch cannot start, RM says why and stops.

### Window layout

Auto-arrange places Roblox windows after launch. Choose the target display, the grid layout, and window padding. RM can also name each Roblox window after its account.

### Launch pacing

**Launch delay** spaces successive launches instead of starting every selected account together. Roblox rate limits some networks, so increase it if bulk launches start failing.

### Resource limits

CPU and RAM thresholds and their actions are configured in **Instances** on the **Limits** tab. CPU supports Warn, Throttle and Kill; RAM supports Warn and Kill because Windows cannot smoothly throttle RAM use. Existing saved CPU and memory values are reused as thresholds; unset values stay disabled. These monitor exactly attributed RM clients while RM is running, not clients launched outside RM. See [Running instances](instances.md#monitor-cpu-and-ram).

## Privacy and identity

### Privacy cleanup

Choose the cleanup scope before launch and whether to clean on exit. Exit cleanup runs only when no Roblox client remains open. Clipboard clearing is optional and runs only after a successful RM launch while privacy cleanup is enabled. RM empties the clipboard without reading its contents; a busy clipboard produces a notice.

**Clean now** runs the saved cleanup scope straight away and permanently deletes the selected data. Save your changes first, and close every Roblox client. If a cleanup is blocked, the message names the folder and the Windows error. Roblox Studio shares these folders, so close it if the message says it is running.

### Network identity

**Rotate MAC address before the first launch** rotates once per RM session before authenticating the first game launch. A successful manual rotation counts for that session too. Close existing Roblox clients first; RM stops the launch if they are running. Windows may ask for administrator permission. Cancelling elevation or an unsupported adapter stops the launch; retry manually or disable rotation. RM re-enables the adapter if setting the address fails and waits up to 30 seconds for the adapter to confirm the new address. Manual rotation uses the same protections. It changes a local network setting; it is not an IP-address change or a guarantee against account association.

### Displayed identity

Anonymisation changes managed account names and avatars in the interface; it does not change Roblox identities or what other players see.

**Hide RM from screen captures** requests Windows capture exclusion for RM's main window. It is off by default. Save the draft to apply it; the choice also applies at startup and after interface recovery. Supported capture tools can omit the window on Windows 10 version 2004 or newer; older versions may show a blank window. This does not cover Roblox clients, login/browser windows, or capture tools that ignore Windows display affinity. See [Microsoft's display-affinity documentation](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity).

## App and data

### Visible pages

**Visible pages** provides a separate **Show** switch for each workspace, including **Show Friends**, **Show Inventories** and **Show Asset Manager**. Save the draft to update the navigation rail. Settings stays accessible even when other pages are hidden. **Show Clear Cache in navigation** adds the separate cache shortcut; it does not control either workspace.

### Advanced options

**Advanced options** has one switch, **Show Advanced Options in navigation**. It is on by default and adds a button above Settings with **Session history**, **Join user** and, when one is available, the update action. While it is off, the button only appears when an update is available, so turn it back on to reach Session history.

Session history storage is controlled from **Advanced Options > Session history** in the
navigation rail. It defaults to memory only. Choose **Save to file** to retain
activity across restarts, or **Until app closes** to start empty on the next
restart. Earlier saved history remains on disk until explicitly cleared.
See [Session history](session-history.md) for recording and export details.

### Data location and the tray

Data-location controls show the active paths. Use the Roblox installation section to inspect the selected installation rather than assuming the default installation is always correct.

The tray keeps the manager available in the background when its main window is closed. Use the tray's exit action to finish the process rather than assuming closing the window stops background work.

### Caching

RM keeps recent Roblox data in memory so pages open quickly and requests stay within limits.

| Data | Kept for |
| --- | --- |
| Public avatar addresses | 5 minutes |
| Game and asset thumbnails | 30 minutes |
| Group details | 1 minute |
| Inventories (up to 64, shared with Accounts) | 15 minutes, or until RM accepts an asset upload |
| Presence requests arriving together | Up to 2 seconds |
| Private-server badges | Rechecked every 30 minutes |

Group announcements and forums are not cached. Requests for the same account share work, with up to four accounts fetched at once. **Refresh selected** and the Accounts inventory preview's refresh bypass the inventory cache.

**Clear application caches** removes these memory caches and rejects cache writes from requests already in flight; account stores and browser profiles are retained. Account caches are also cleared when the store unlocks. Caches expire automatically and are discarded when RM exits.

Visited workspaces retain their loaded data, filters and selection during navigation, while shared background tasks update live data. Inactive workspaces are not repeatedly reloaded.

## Roblox installation

Use **Player path** to browse to the folder containing `RobloxPlayerBeta.exe`, then save. Leave it empty to detect Roblox automatically. Check this section rather than assuming the default installation is the one in use.

## Launch arguments and FastFlags

Custom arguments are parsed using Windows double-quote and backslash rules and passed directly to Roblox, without a command shell. Quote arguments containing spaces. RM reserves its launch URI, authentication and attribution parameters; invalid arguments stop the launch. Roblox determines which extra arguments it recognizes.

FastFlags are written before launches to `ClientSettings/ClientAppSettings.json` beside the selected `RobloxPlayerBeta.exe`, including account-specific installations. RM preserves unrelated keys and records original values in `ClientSettings/rm-original-fast-flags.json`. Removing a configured flag restores that original value at the next launch in that installation. RM owns the keys configured here; editing the same keys with another tool may be overwritten. Invalid existing JSON stops the launch instead of replacing that file. Writes are atomic and retain backups. Applied settings remain if a later authentication or launch step fails. Roblox updates may install a new directory; RM applies your flags there on the next launch.

FastFlag values are written as JSON scalars: enter `true` or `false` for booleans, an unquoted number for numeric values, or a JSON-quoted value for strings. Other JSON shapes are saved as strings.

Roblox only honors flags on its [local configuration allowlist](https://devforum.roblox.com/t/allowlist-for-local-client-configuration-via-fast-flags/3966569). Writing a flag does not guarantee the client accepts it.

## Discord notifications

Choose **Add webhook** under **Integrations > Discord notifications**, give the destination a name, and enter its URL. Up to 16 destinations can be saved. The URL is a credential stored in Windows Credential Manager, not ordinary configuration text. Saved URLs are never returned to the interface. Never include them in screenshots or bug reports.

**Enable Discord notifications** pauses or resumes all delivery without removing saved URLs. Each webhook in the list also has its own tick box to pause it, a **Send test** button, and a menu with **Replace webhook URL** and **Remove webhook** (removal asks first). Replacing a URL preserves that destination's routing and enabled state. Test actions explicitly send a test even when automatic delivery is paused.

The info button beside each saved webhook shows the name it has in Discord and the server and channel IDs it posts to. Its menu copies either ID or opens the channel in Discord. Discord does not give a webhook's server or channel names to whoever holds its URL, so RM cannot show them. RM asks Discord for these details when the list loads.

Events are listed under **Accounts and launching** and **Friends**. Enable an event, then open the menu beside it and tick every webhook that should receive it. Moderation can go to several channels while batch launches go to a different channel. An event needs its own switch, the global switch, and at least one enabled destination checked before it will be sent. These preferences save immediately, independently of the main Settings draft.

Moderation and batch-launch events keep their existing defaults. **Account session expired**, **Launch request failed** and **Roblox client exited** start disabled. Expiry only fires on a new rejection during account verification. Client exits require exact attribution and include manually closed clients; they do not prove a crash. Info cards beside each option explain when it fires. RM must be running. Delivery uses a bounded in-memory queue and does not retry lost events after restart.

Each message is a single Discord Components V2 box with a coloured edge. Messages about an account show its name and Roblox headshot, its username and ID with a profile link, and its group. Where RM can tell, they add the game's name and link, the restriction type, reason and end date, the launch failure reason, how long a closed client had run, or when an expired account was last launched. Batch messages name the accounts that launched and those that did not, beside the game's icon. With name anonymization on, messages identify your accounts by ID only, with no names, usernames, groups or pictures. RM looks up pictures and names from Roblox when it sends, and leaves out anything it cannot get. A moderated account sends the moderation event without a login expired event.

Notifications include a **Job ID** when RM can confirm one. Launch failures include the requested public server ID; batches include it when every request targets that same server and report how many launches were requested and which accounts failed or were blocked. Batch launches continue after individual failures; check the RM log for per-account reason codes. Client exits include the Job ID from the last confirmed instance snapshot when available. Moderation and expiry events include server details when exactly one confirmed client is tracked for the account. Unknown values and private-server invitation/access codes are omitted.

Friendship events start disabled and use the same global, event and destination switches:

- **Friend request received** detects new incoming requests in background checks.
- **Friend added** reports a request accepted in RM or a newly observed friendship.
- **Friend removed** reports a removal in RM or a friendship missing from a complete check. It cannot tell who removed it.
- **Friend request sent**, **Friend request declined** and **User blocked** report successful actions from RM. These actions outside RM cannot be reliably inferred.

When an enabled event has an active destination, RM checks the relevant lists for unlocked accounts sequentially, with a one-minute pause between rounds. Friends does not need to be open. Each account's first complete check is silent; restarting RM, changing credentials, clearing caches or re-enabling monitoring establishes a new baseline. Failed, partial and rate-limited checks keep the previous baseline. Notifications identify both accounts by public user ID with a Roblox profile link, add the other user's name when Roblox returns it, and respect name anonymization. A block in RM emits **User blocked** rather than a duplicate **Friend removed** for that account.

The existing webhook is retained as **Primary webhook**. Routing metadata is saved atomically alongside notification preferences, while every URL stays in its own credential entry. Older RM versions may reject the expanded preferences file and do not support extra destinations; retain the previous preferences backup before downgrading.

If notification preferences cannot load, try **Retry loading preferences**. **Reset notification preferences** offers a confirmed recovery when the saved file is invalid. RM preserves that file as a separate `discord-notifications.recovery-<id>.json` copy beside it and leaves the existing `.bak` unchanged before atomically writing defaults with delivery paused. The primary webhook is restored if saved; additional destinations must be added again. Webhook credentials are not deleted. Valid preferences cannot be reset through this recovery action.

## Account encryption

Device mode unlocks through Windows Credential Manager. Password mode requires a master password. Changing encryption affects how the encrypted store unlocks; it does not make credentials plaintext. Keep a recoverable backup before changing storage or moving PCs. See [Privacy and security](../security/privacy-and-security.md).

## Development

### Logging

Logging lives on the **Development** page, under **Application**. RM warns that it is meant for developers the first time you open it. **Logging crates** is a searchable checkbox menu of Rust crates from the current Cargo lockfile. Selected crates use **Log level**; everything else shows warnings and errors. New debug-build settings default to Debug for `ram_core` and `rm_tauri`, equivalent to `warn,ram_core=debug,rm_tauri=debug`. Release builds retain the Info ceiling and default to Info for those crates. Existing saved levels are preserved. Save logging changes to restart RM. An explicit valid `RUST_LOG` overrides the saved selection. This controls runtime tracing, not Cargo compiler output.

### Roblox singleton handles

**Force-close and reset** force-closes all `RobloxPlayerBeta.exe` processes, including active game clients and tray clients, and checks that the singleton can be acquired. RM cancels pending automatic relaunches first. With **Multi-instance** on, RM then keeps holding the singleton, so a Roblox client started elsewhere (for example from a browser link) cannot take it before RM launches. With it off, RM releases it. This ends active Roblox sessions. It does not terminate other applications or close their handles; if another application owns the mutex, that application must release it or exit.

### Test notifications

**Test notifications**, also on the Development page, raises an info, success, warning or error notification with the title and description you enter. The title is optional, the description can span several lines (up to 1,000 characters) and nothing is saved.

## Info

The **Info** page, under **About**, lists the RM version and build, WebView2 version, Windows version and build, displays, window size and scale, how long RM has been running, the last recorded crash, the installed Roblox version and launch handler, and how this setup is configured. **Copy info** copies all of it as text for a bug report, and clicking a single value copies it with its name in bold, such as `**Version:** 2.9.0`. It never includes file paths, user or account names, account IDs, cookies or webhook URLs; a custom player path is reported only as set or not set. **Refresh** reads it again. **Last crash** records only the time, the type (an app error or an interface browser failure), the RM version and, for an app error, the source file and line; the error message is not kept. **Copy last crash** copies it with the RM details. The record is the file `last-crash.json` in `%APPDATA%\RM`, replaced by the next crash. A crash that ends the process without RM noticing, such as one inside a Windows component, is not recorded.
