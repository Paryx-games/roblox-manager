# Changelog

## Unreleased

### Added

- **Choose a game** beside Place ID fills the launch controls from a recent game or a saved preset.

### Changed

- With no accounts saved, Accounts now says so and offers **Add account**, instead of asking you to select one.
- Add account leads with **Log in with browser**, warns that a cookie works like a password, and keeps bulk import under **Import several accounts** with pasted cookies hidden.
- Launching from Private Servers or Presets now confirms how many accounts are starting, as Accounts already did, and clears the last launch error first.
- Job ID, Data and the private server field in the launch controls are now under **More launch options**, which stays open while one of them is filled in.
- An account's menu is shorter: **Arrange windows** and **Close all Roblox** act on every client, so they are now only on Instances. **Copy login cookie** sits apart from everyday actions, and signing out and disabling have their own icons.
- A disabled account's launch box now has an **Enable account** button and hides the controls behind it, so the notice no longer overlaps them.
- Private servers say **Link active**, **Link inactive**, **Yours** or **Not yours** beside their icons, and an inactive link no longer has a highlighted Launch button.
- Plainer wording in launch options, Presets, Groups, Settings and the Limits tab. For example, limit actions are now **Warn**, **Slow down** and **Close**, and technical names are kept in the explanations.
- An account's Alias and Player path show when an edit is not saved yet and when it has saved. Enter saves them too.
- The edit dialogs for presets and private servers have a Cancel button and the same header and buttons as RM's other dialogs.
- A client RM can't close now says why on its row, instead of only in a tooltip on the disabled button.
- How a group lets people in and whether it has social links are shown in neutral colours, because green and amber mean live status elsewhere in RM.
- Groups mentions Roblox verification only when an account actually needs it, and names the account.
- Groups and Friends have clearly different icons in the navigation, and adding an account group uses a folder icon.
- An account's alias comes first everywhere, including its profile heading and every account menu, with its username beside it.
- The tag colour on account rows is fainter until a row is selected, so the selected account stands out.
- Removed the **Special Categories** label above Ungrouped accounts.
- Export accounts has a download icon instead of the copy icon.
- Settings has one **Account security** page in place of **Account storage** and **Account encryption**, which were far apart.

### Fixed

- A password-protected account store shows the master password field first, with Enter to unlock and the reason beside it when a password is refused. Starting over is now behind **Can't unlock?**.
- An account with an expired login now offers **Update account login** as the main action, because logging in through **Open browser as account** never updated the login saved in RM.
- **Leave selected** in Groups now asks first, naming the group and the accounts that will leave it.
- Failures on Accounts, Groups and Private Servers now show the actual reason instead of a general message, and a server that could not be added says why beside the form.
- A preset or private server that could not be edited or removed now says why inside the open dialog, not on the page behind it.
- If a screen crashes, RM now explains it and offers **Reload RM**, and the window can still be moved and closed. Before, the window went blank.
- The account list takes one Tab stop. Up, Down, Home and End move between accounts, and Enter on a row's pin or tags no longer selects the account as well.
- Launching or saving a preset without a Place ID now explains it at the field and moves the cursor there, for one account or several.
- Presets no longer offer **Custom** and **Recently added** sorting, which both only sorted by name. Sort by name or Place ID instead.
- The names of disabled accounts are readable in the account list again. Only the avatar is dimmed.
- Counts of one read correctly, such as "1 account joined" and "1 group found".
- Opening a group from search results keeps your search text, instead of replacing it with the group's ID.
- The Name field on Private Servers no longer moves when the link below it is invalid.

## v2.12.0

### Added

- **Start minimised to the tray** under **Start RM with Windows** keeps the window hidden at sign-in, so RM can take the Roblox singleton straight away. Opening RM again shows the hidden window.
- **Clean now** in Privacy cleanup runs the saved cleanup scope straight away.

### Fixed

- A failed privacy cleanup now says which Roblox folder was blocked, why, and whether Roblox Studio is running, and writes the same reason to the log.
- A Roblox window that has stopped responding no longer blocks auto-arrange, which could also leave RM frozen when closing.
- Uninstalling RM now removes its **Start RM with Windows** entry, which was previously left behind.

## v2.11.1

### Changed

- Updated the updater and MAC address rotation helpers to run plain PowerShell commands with single-quote escaping instead of hidden `-EncodedCommand` scripts, reducing common antivirus false positives.
- Removed the old SecureAge warning from release VirusTotal notes and added guidance explaining that `!ml`, `VHO:`/`.gen`, and `Siggen` detections are common false positives on unsigned open-source Windows binaries and installers.

## v2.11.0

### Changed

- Instances now has the same header as the other pages, and header buttons sit the same distance from the edge everywhere.
- The account lists in Inventories and Asset Manager now look like the one on Accounts, including tag colours.
- Refresh is now in the page header on Private Servers, Presets and Inventories.
- Private Servers and Presets have one Sort menu in place of two dropdowns.
- The group lookup and Grid/List switches now look like the other tabs, with a clear selected state.
- The add forms for private servers and presets now match: sentence-case labels, the same button, and a chevron on Advanced.
- Empty states share one size and style across pages.
- Right-clicking an account now opens its actions menu.
- Remove account is now the last entry in the account menu.
- The export dialog is titled Export accounts, matches the other dialogs and starts with AES-256-GCM encryption selected.
- Saved private servers are removed rather than deleted, the two Join dialogs share their wording, and tick boxes share one colour.
- Dialogs, section headings and search boxes now use consistent sizes.
- The Friends filter and sort button is now labelled View.

### Fixed

- A Roblox window that has stopped responding no longer holds up instance tracking while RM renames or arranges client windows.
- RM now writes a warning to its log when its window, background work or internal locks stop responding, to help diagnose freezes.
- Long item IDs no longer spill out of the Inventories list view or make it scroll sideways.
- The navigation rail's keyboard focus ring is no longer cut off.
- Tooltips no longer stay on screen after you close a menu or dialog.
- The Clear Cache shortcut now asks before clearing.
- Removed the Inventories buttons for export, value and outfits, which did nothing yet.

## v2.10.2

### Added

- Added a confirmed Developer settings action to force-close Roblox player/tray processes and reset the singleton. With multi-instance on, RM keeps holding the singleton afterwards so a client started from a browser cannot take it.

### Changed

- Updated Rust dependencies:
  - `roxmltree` 0.21.2 → 0.21.3
  - `serde` 1.0.229 → 1.0.230 (decrypter)
  - `serde_json` 1.0.154 → 1.0.157 (RM and decrypter)
  - `tauri` 2.13.0 → 2.13.1
  - `tauri-build` 2.8.0 → 2.8.1
  - `tokio` 1.54.1 → 1.54.2 (RM and decrypter)
- Updated frontend dependencies:
  - `@tauri-apps/cli` 2.13.0 → 2.13.1
  - `@typescript-eslint/parser` 8.74.0 → 8.75.0
  - `eslint` 10.16.0 → 10.17.0
  - `vite` 8.4.1 → 8.4.2
- Updated GitHub Actions:
  - `softprops/action-gh-release` 3.0.5 → 3.0.6

### Fixed

- Fixed multi-instance losing the Roblox singleton to a client started outside RM, such as from a browser link. While multi-instance is on, RM now takes the singleton back as soon as no Roblox client is running, instead of only trying once at startup.

## v2.10.1

### Changed

- Updated Rust dependencies:
  - `windows-core` 0.62.2 → 0.101.0
  - `windows-sys` 0.61.2 → 0.101.0 (RM and decrypter)
  - `sysinfo` 0.40.4 → 0.40.5
  - `sha2` 0.11.1 → 0.11.3
- Updated frontend dependencies:
  - `vite` 8.4.0 → 8.4.1
  - `@vitejs/plugin-react` 6.3.0 → 6.3.1
- Updated GitHub Actions:
  - `actions/setup-node` 7.1.0 → 7.2.0
  - `softprops/action-gh-release` 3.0.4 → 3.0.5

## v2.10.0

### Added

- **Primary account**: choose one in an account's menu and account pickers start with it when nothing else is selected.
- **Disable account**: a disabled account stays in your list, but RM will not launch Roblox, open its home screen or open a browser as it.
- **Private servers** show who is playing under each saved server. Click a named player for their username, ID and profile; players Roblox does not identify stay unknown.
- **Auto-relaunch** in **Settings > Launching** can start an account again after Roblox crashes or is closed outside RM, with a delay and an attempt limit. Off by default.
- **Sign out other sessions** and **Sign out everywhere** in an account's menu. The second also signs RM out, and says so before it acts.
- **Mutual friends** in the Friends **Sort** menu, with **Compare with** to choose which of your other accounts to compare with. It starts with the account under your primary and is disabled until you have a second account.
- **Expand** in a friend's details opens that profile in a larger window.
- **Groups** has **About**, **Announcements** and **Forums** tabs. Forums show categories, pinned and recent posts, and replies, read through a selected account.

### Changed

- Mutual friends now compares your own accounts' friend lists, which RM can always read, instead of reading a friend's list, which Roblox usually refused. The old Mutual tab in friend details is gone.
- Friend lists are read page by page everywhere, so accounts with more than 200 friends are shown in full in Friends and Private servers.
- **Session history** now matches the rest of RM, with account avatars, copyable Place and server IDs, dates on older activity, and export and clear in a footer. Anonymized names also hide avatars there.
- A disabled account now shows a blocked symbol in place of its status dot, and the primary account has a ring around its avatar in its tag colour (orange without a single tag), instead of **Disabled** and **Primary** labels.
- While **Mutual friends** is on, a strip above the list shows both accounts and the count, with a button to turn it off.
- Explanations in Settings that appeared as plain white text are now styled as secondary text.
- **Client launch controls** now apply the graphics quality you choose. Level 10 previously rendered at about half of Roblox's maximum while the Roblox menu still read 10.
- A disabled account's launch box is greyed out and blocked, with a note saying how to enable it, instead of leaving a launch button that does nothing.
- Action menus (the **...** buttons) and right-click menus now grow out of the button or spot that opened them and fold back into it when they close.
- The **Join** button on Friends is wider and taller.
- Header buttons on Accounts, Instances, Friends, Presets and Private servers now sit in one consistent, bordered group at the top right, with destructive actions kept apart. The Friends page header now matches the other pages.
- Selecting several accounts is clearer and fully works. Each account shows its status. Launch and home screen now act on the accounts that can, skipping disabled, expired or restricted ones, and browsers skip only disabled ones, saying so instead of refusing the whole batch. A new menu can pin, unpin, disable, enable or remove the selection.
- An open group has a compact header with one **Refresh**, and an **Account** picker beside the tabs, matching the other workspaces.
- Group announcements now show their formatted text, image, author and role, Roblox's reaction artwork, and older announcements on request. Loading problems explain the cause and offer a retry.
- An account that Roblox has moderated now shows only that notice, in red, instead of mixing it with the expired login one. The moderation and expired login notices now fill the account details below the profile card, instead of sitting above blurred controls.
- **Discord notifications** are redesigned: the account's name and Roblox picture, its username and ID with a profile link, the game's name, and details such as the restriction type, failure reason, run time and which accounts a batch launched. Name anonymization keeps names and pictures out. A moderated account no longer also sends a login expired message.
- **Inventories** and **Asset Manager** list accounts the same way Accounts does, with round avatars, status marks and group colours. Inventory filters are quieter, item checkboxes appear on hover or selection, and the sort menus fill the filter panel.
- Fixed a few layout faults: the stretched **All accounts** and **Retry** buttons, a stray status dot and sideways scrollbar with several accounts selected, and a clipped primary ring in account pickers.

## v2.9.0

### Changed

- Updated the app framework to Tauri 2.13, with WRY 0.58.2, TAO 0.38, the file dialog plugin 2.9, and newer random-number and build tooling packages, including a patched `minimatch` used only while building.
- Loading account, group, tag and private server information no longer runs on the window's own thread, so a slow save cannot freeze the window while these wait.
- Restarting RM from Settings now saves session history and runs the usual exit cleanup first.
- Tag colour washes fade smoothly without visible stripes.
- Copying a single value on **About > Info** includes its name in bold.
- Copying now confirms with just the tick in most places; main copy buttons such as **Copy info** still say "Copied!". On **About > Info**, each value's copy icon sits on its left, so values line up with the edge.
- **About > Info** shows running time, interface failures and the last recorded crash, with **Copy last crash** for bug reports. No error messages, paths or account details are kept.
- A tag colour no longer shows on the left edge of the profile card and account rows.
- Account menus and the Inventories and Asset Manager account lists follow the Accounts page order, with ungrouped accounts last. Menus show group names, which **Show group names** turns off.
- The Join user dialog is taller, and account and logging crate menus float above dialogs and panels instead of being clipped.
- Settings > Development can raise test info, success, warning and error notifications with your own title and description, which can span several lines. The page is split into Logging and Test notifications like other settings pages.
- Account menus show each account's tags, with the colour wash on accounts that have a single tag. Tags are read-only there.
- Notifications are shorter, drop their generic headings, replace repeats, and copy their text when clicked.
- A rejected Roblox visibility choice now says that the account may not be allowed to use it.
- Friends filters and sorting moved into one Sort menu, the Join button is smaller and table columns narrow to fit the window.
- The data cleanup buttons in Settings are spaced apart and have icons.
- Logging settings moved to a new Settings > Development page, which warns that it is meant for developers.
- Account rows with a single tag take its colour wash, the Sort and Tags buttons are quieter, every page sidebar shares the app background, and small copied values confirm with a tick alone.
- Asset Manager is reorganised into **Queue**, **Uploaded** and **On Roblox** tabs with one toolbar each, a row menu in place of rows of buttons, and a selection bar for uploading, copying IDs and granting access.
- Each saved Discord webhook shows its Discord name and the server and channel IDs it posts to in a tooltip, with copy and open actions in its menu.
- Click any value on Settings > Info to copy just that value.
- The tiling target display list shows each monitor's number with the name the display reports.
- Instances has a tidier layout: client controls sit in a sidebar with **Launch** and **Limits** tabs and a fixed Save bar, and explanations moved behind info buttons.
- An account with a single tag washes its profile card in that colour, and empty tag controls are grey to match the status pill.
- Settings > System status is now Info, with Windows, WebView2 and Roblox version details and a Copy info button for bug reports that leaves out paths, account names and secrets.
- Page changes slide down or up with your direction through the menu, Settings options and account groups drop open smoothly, and the Settings sidebar matches the app background.
- Connections can search several comma-separated users at once, and each result links to the profile, copies its username or ID, and keeps Unfollow and Block in a menu.
- Sort and Tags fill the account list header, account rows show a plain tag icon beside the pin, disabled menu icons are dimmed, and raised surfaces lose their blue tint.
- Copy buttons and menu entries now confirm with an animated tick and "Copied!" instead of a notification, refresh icons spin while they work, and buttons ease between states.
- Discord notifications now list webhooks and events in rows, pick destinations from a menu, and ask before removing a webhook.
- Settings now has a grouped sidebar with one page per section, and system, PC and app status have their own page instead of a side panel. Save through the unsaved-changes bar or Ctrl+S.
- Tag menus now match the rest of the app, with tick boxes and icons, and the tag manager has a simpler layout.
- The inventory preview on Accounts matches the Inventories tiles and fades into a button for the rest.
- The tag control now sits beside the account status, and Online and In-game visibility sit side by side with a colored dot for each audience.
- Sorting is now a single **Sort** button with submenus, on the same row as the tag filter.
- The **All accounts** button is gone from the Accounts sidebar. Press Ctrl+A to select every listed account.
- The title bar menu is now **Advanced Options**, a button above Settings in the navigation rail. A new setting can hide it.
- Account tags now appear as labelled chips with a tinted background, and the tag filter matches the buttons beside it.
- Click an account's name to open its profile, or its username or ID to copy it.
- Roblox visibility settings are now chosen from drop-down menus instead of rows of coloured buttons.
- Account section drag handles no longer push the section content down.
- Join user starts with your current account selection instead of queuing every account.
- Background status checks slow down while Roblox is not answering them.
- Action menus now share one design. Destructive actions are red, highlight red when pointed at, and are no longer separated from the other actions.
- Confirmation dialogs for destructive actions now have a red confirm button, and dialogs dim the app instead of hiding it.

### Fixed

- Mutual friends compares whole friend lists instead of only the first 200 entries.
- Mutual friends no longer fail to load when a list contains a hidden account, and RM says when Roblox hides or withholds a friend's list instead of showing no mutuals.
- Dropdown menus are no longer cut off by the panel they open in, and icons on disabled buttons are greyed out.
- CPU **Throttle** now holds clients at the percentage you set: new launches start capped, running clients are capped when they go over, and a refused cap or close is retried instead of given up after one attempt.
- **Only RM launches** works again: RM applies your overrides to the settings Roblox reads and restores your own values as soon as the launched client is in game.
- Locked accounts and moderation actions are now detected when Roblox refuses the login check or leaves fields of its moderation reply empty.
- Confirmations that delete nothing no longer show a trash icon.
- Mutual friends no longer appear without names or avatars.
- A temporary follow is now kept until the account has joined, instead of being removed as soon as Roblox was started.
- A failed moderation check no longer clears an account's known restriction.
- Joining a server from Instances continues with the other accounts when one fails.
- Starting over with a new account store now replaces its backup too, and preserves the old backup for stores with custom file names.
- Opening an account store written by a newer version no longer overwrites it with an older backup.
- An alias, pin, group or ordering change that cannot be saved is now discarded, instead of being written by a later save.
- Removing an account now also deletes its "browse as" sign-in data, and keeps the account if the removal cannot be saved.
- A damaged settings file is now kept aside and restored from its backup, instead of being silently replaced with defaults.
- Changing the Windows Credential Manager setting now moves saved logins with it, instead of leaving accounts without a usable login. Accounts already affected work again.

### Security

- The main window now has a content security policy that blocks scripts and frames from outside the app.
- Job IDs, private server codes and launch data can no longer add extra fields to a Roblox launch link.
- "Browse as account" no longer passes the login cookie through a temporary file, and leftover files from earlier versions are deleted at startup.
- Private server codes are now removed from logs, and the "browse as account" window no longer records the addresses you visit.
- Windows usernames containing spaces are now removed from logged file paths in full.

## v2.8.2

### Security

- Updated the frontend tooling's transitive `minimatch` dependency to 11.0.8 and made release cache handling restore-only.

## v2.8.1

### Fixed

- The updater now shows only the maintained changelog instead of the full GitHub release description.

## v2.8.0

### Added

- Added encrypted account exports and RM Export Viewer for opening them locally. New encrypted exports require at least 12 characters. The viewer reads older exports and supports keyboard access to browsing, saving to another drive, and reversible escaping in new TXT exports.

### Changed

- Updated `@tauri-apps/api` from 2.12.4 to 2.12.5.
- Updated `@tauri-apps/cli` from 2.12.4 to 2.12.6.
- Updated `@typescript-eslint/eslint-plugin` from 8.72.1 to 8.73.0.
- Updated `actions/dependency-review-action` from 5.0.0 to 5.0.1.
- Updated `regex` from 1.13.1 to 1.13.2.
- Updated `tao` from 0.37.2 to 0.37.3.
- Updated `tauri` from 2.12.5 to 2.12.7.
- Updated `tauri-build` from 2.7.4 to 2.7.6.
- Updated `wry` from 0.57.2 to 0.57.3.

## v2.7.1

### Added

- **Update checker on launch:** On launch of the app, the update checker runs and if a new version is available there is options to update, remind later or skip.

## v2.7.0

### Added

- **Private-server launches:** Join directly from Accounts with a Roblox share link/query or private-server link code, without first saving a bookmark.

### Changed

- Updated `@typescript-eslint/parser` from 8.72.1 to 8.73.0.
- Updated `@vitejs/plugin-react` from 6.1.2 to 6.3.0.
- Updated ESLint from 10.14.0 to 10.15.0.
- Updated `sysinfo` from 0.39.6 to 0.40.4.
- Updated `windows-sys` from 0.59.0 to 0.61.2.
- Updated `wry` from 0.57.1 to 0.57.2.

### Fixed

- Keep the window responsive while clearing application caches.
- Avoid unnecessary workspace renders and account/history updates during unchanged background refreshes.

## v2.6.1

### Changed

- Updated `@tailwindcss/vite` from 4.3.3 to 4.3.5.
- Updated Tailwind CSS from 4.3.3 to 4.3.5.
- Updated Vite from 8.3.5 to 8.3.8.
- Updated `@typescript-eslint/eslint-plugin` from 8.71.1 to 8.72.1.
- Updated ESLint from 10.13.0 to 10.14.0.
- Updated `uuid` from 1.29.0 to 1.29.2.
- Updated `winreg` from 0.55.0 to 0.56.0.
- Updated `softprops/action-gh-release` from 3.0.3 to 3.0.4.
- Updated `zizmor-action` from 0.8.0 to 0.8.1.
- Updated `pnpm/action-setup` from 6.1.0 to 6.1.1.

### Fixed

- **Multi-instance reliability:** Claim newly created singleton mutexes at creation time to prevent another process winning the acquisition race, and report mutex setup failures with a specific launch reason code.

## v2.6.0

### Added

- **Account shortcuts:** Double-click a launchable account row to open Roblox Home for that account; the account menu can open a logged-in browser or explicitly copy its login cookie to the Windows clipboard.
- **Verified self-updates:** Install updates from the app after the installer checksum is verified against the GitHub release manifest; portable copies retain the manual download path.
- **Per-client resource monitoring:** Set editable CPU and RAM thresholds for exactly attributed Roblox clients, then warn, throttle CPU use, or quietly close the client. Existing saved limits become thresholds; unset limits stay disabled.

### Fixed

- **Friend join availability:** Allow a join attempt when the cached Job ID is missing, recheck current presence before launching, and report per-account visibility or credential failures instead of silently skipping them.
- **Open browser as:** Install the saved login cookie only once per browser session so Roblox's login page remains usable if the cookie is rejected.
- **Custom FastFlags:** Write boolean and numeric values as JSON scalars instead of strings, while preserving explicit string values.
- **Account and update actions:** Prevent duplicate cookie copies, require an explicit save or discard decision before installing an update with a dirty Settings draft, and show that confirmation without an overlapping release dialog.

## v2.5.0

### Added

- **Launch diagnostics:** Show queued, starting, retrying, started, failed and blocked states; add per-account reason codes with recovery hints, timestamped log entries and partial-batch counts.
- **Preset launch options:** Let presets optionally override privacy mode, multi-instance and automatic window arrangement while inheriting global Settings by default.
- **Friends table controls:** Resize columns and choose which columns are visible from the table header; deduplicate repeated group memberships.
- **Windows status:** Show Roblox process state, actual startup registration, connected displays, and saved privacy and window-arrangement settings.

### Changed

- Continue bulk launches after individual failures and report the launched, failed and blocked totals.

### Fixed

- **Friends mutuals:** Use the established paginated Friends list endpoint and avoid a separate browser-context request before loading friend lists.
- **Friends joins and table layout:** Keep saved column widths fixed while resizing; leave an explained blank Join slot when Roblox doesn't expose a valid server destination.
- **Friends icons and group navigation:** Show the original Roblox and Studio PNG colors and use the square-arrow Go to action for group links.
- **Friends loading:** Restore the established Friends list route after the experimental route prevented the page from loading account data.
- **Join friends:** Reuse the account multi-select to queue sequential joins for multiple eligible accounts, with per-account results and failed-account retry selection.
- **Launch diagnostics:** Scope friend launch status to the friend being joined, keep rate-limit and connection failures distinct, and honor each launch profile's window-arrangement choice.
- **Settings and presets:** Refresh Windows startup registration status and prevent preset override changes while a save is in progress.

## v2.4.2

### Changed

- Updated React DOM from 19.3.0 to 19.3.1.
- Updated `@typescript-eslint/parser` from 8.71.1 to 8.72.0.
- Updated Vite from 8.3.4 to 8.3.5.
- Updated `roxmltree` from 0.21.1 to 0.21.2.
- Updated `tauri-build` from 2.7.2 to 2.7.4.
- Updated Tauri from 2.12.3 to 2.12.5.
- Updated Wry from 0.57.0 to 0.57.1.
- Updated Tokio from 1.53.3 to 1.54.1.
- Updated `zizmor-action` from 0.7.1 to 0.8.0.
- Updated `Swatinem/rust-cache` from 2.9.2 to 2.9.3.

### Security

- Overrode transitive `minimatch` dependency to 11.0.1 to address GHSA-g3hv-75wg-m249, resolving a denial-of-service vulnerability affecting ESLint and typescript-eslint.

## v2.4.1

### Changed

- Updated Rust dependencies:
  - `rustls` 0.23.45 → 0.23.46
  - `fast-uri` 3.1.7 → 3.1.9
  - `rand` 0.10.2 → 0.10.3
  - `serde_json` 1.0.151 → 1.0.154
  - `uuid` 1.26.1 → 1.28.0
  - `sha2` 0.11.0 → 0.11.1
- Updated Tauri dependencies:
  - `tauri-plugin-dialog` 2.7.0 → 2.8.3
  - `@tauri-apps/api` 2.12.1 → 2.12.4
  - `@tauri-apps/cli` 2.12.2 → 2.12.4
- Updated frontend dependencies:
  - `react` 19.3.0 → 19.3.1
- Updated development dependencies:
  - `eslint` 10.11.0 → 10.13.0
  - `@typescript-eslint/eslint-plugin` 8.71.0 → 8.71.1
- Updated `zizmor-action` from 0.6.4 to 0.7.1.

## v2.4.0

### Added

- **Friend group shortcuts:** Friends profile groups now show group thumbnails and an Open in Groups action that loads the selected group directly. Friend action menus include icons, larger text and wider spacing.
- **RM-only launch settings:** Added a default-on **Only RM launches** option under Instances client controls. RM launches use a separate Roblox settings file so website and standalone Roblox app launches retain their normal settings. Turn it off to keep applying overrides to Roblox's shared settings file.
- **Account export options:** Added an Export to popup with JSON, CSV and TXT formats, account and field selection, AES-256-GCM/AES-128-GCM encryption, and password visibility controls. Cookie exports require recommended authenticated encryption and a valid password, enforced in Rust; unencrypted exports remain metadata-only.

### Fixed

- **Friend profile actions:** Increased the bottom action buttons' text size and added reusable browser, remove-friend and lock icons. Destructive icons now match the red labels, confirmation actions use a red button, and confirmation names are bold.
- **Friend activity icons and colors:** Game icons now load directly by Place ID, independently of game-name access. Added the Roblox and Studio application logos, a logo fallback for failed thumbnails, and Roblox's green playing, orange Studio, blue online and gray offline presence colors.
- **Read-only Roblox settings:** Launch overrides now temporarily clear the read-only attribute on Roblox's settings XML, update it atomically, and restore the attribute on success or failure. Genuine file locks still stop the launch with specific guidance.
- **Friends loading regression:** Restored the established friends-list route after the paginated `/friends/find` switch prevented account data from loading.
- **Friends workspace:** Compacted account/filter controls, added a draggable keyboard-accessible details divider, and opened profile actions in the selected account's isolated popup browser. Mutual-friend checks use temporary browser context and provide explicit access/verification recovery.
- **Home startup:** Native Home launches now pass the player's app, authentication and launch-time arguments directly instead of relying on a game-launch URI. Authentication arguments remain redacted and cannot be overridden by custom arguments.

## v2.3.0

### Added

- **Screen-capture privacy:** Added **Hide RM from screen captures** in Privacy settings. The saved choice requests Windows capture exclusion for the main window and is restored at startup and after interface recovery.
- **Launch loading and Home notifications:** The title bar now shows loading while game and Home launches start. In-app notifications report Home launch requests and failures, including partial bulk launches.
- **Roblox home launch:** Added an **Open to home screen** button beside **Open browser** with a home icon. Open the installed Roblox app as one or more selected accounts without a Place ID, using the shared launch safeguards and queue.
- **Friendship notifications:** Added Discord routes for incoming/sent requests, added/removed friends, declined requests and blocked users. Optional background checks work without opening Friends, establish silent baselines and avoid repeating successful RM actions.
- **Friends workspace:** Added account-specific friend browsing, distinct presence filters, local search/sorting, full Job ID copying, cached profile/mutual-friend/group details, safe single-account joins, confirmed remove/block actions and incoming request management. Account switching ignores stale responses and retains the selected account locally.
- **Server IDs:** Added a Job ID column to Instances and included confirmed public Job IDs in applicable Discord notifications. Unknown, stale and ambiguous server IDs are omitted from notifications.
- **Discord routing:** Save multiple named webhooks, pause delivery globally or per destination, and route each event to any combination of channels. Added optional session-expiry, launch-failure and client-exit notifications, with two-column controls and info cards.
- **Private-server checks:** Added live link checks, owner profile details, ownership badges, background refresh controls, and status sorting. Profile availability, ownership and invitation availability remain separate.
- **Account layouts:** Rearrange account sections using six-dot drag handles or Alt + Up/Down. Layouts save automatically across all accounts.
- **Account tags:** Stack colored tags independently of groups, edit them from horizontal signposts on account rows and beside profile names, filter through the sidebar tag action, and save preset tag targets that resolve matching accounts at launch time.

### Changed

- **Quieter logging:** Added a searchable crate checkbox menu. Selected crates use the saved log level and dependencies default to warnings; new debug configurations enable RM diagnostics without HTTP frame noise.
- **Cached workspaces:** Visited pages retain loaded state, and private-server ownership/link badges refresh from a shared five-minute background cache with matching colors and shorter labels.
- **Compact controls:** Reduced account drag-handle spacing, overlapped tag signs, and preserved primary-button text and icon contrast while launching.
- **Presets and Private Servers:** Saved entries now lead both workspaces, with compact add forms opened from the header and preset tag guidance moved into an info card. Private-server ownership uses green, yellow, and red badges.
- **Inventory previews:** Accounts now loads a compact two-row inventory grid with a link to the full Inventories workspace. Both pages show cache use and share inventories for 15 minutes, with Refresh fetching current ownership.
- **Account tag layout:** Moved the tag filter beside All accounts, tightened sort spacing, and arranged up to three tag signs horizontally with a +N overflow count.
- **Inventory caching:** Extended the inventory cache duration from one minute to 15 minutes, retaining the explicit refresh bypass.

### Fixed

- **Home account selection:** Opening Home now follows the displayed account in single-account mode, including after startup or selection changes in another workspace, and respects that account's launch restrictions.
- **Multi-instance launch guidance:** Launch failures now preserve the singleton setup error and its close-and-retry guidance instead of showing only a generic failure.
- **Saved-account server lookup:** Presence refresh and instance server joins now check saved targets using their own credentials, instead of relying on another account's view. Missing or hidden presence no longer produces a definitive claim that the target is not playing.
- **Multi-instance ownership:** Roblox singleton mutexes now stay owned by a dedicated thread instead of a temporary worker, preventing ownership from being abandoned while RM remains open. Setup rejects mutexes already owned by another thread and remains retryable after partial failure.
- **Private-server form validation:** Invalid links now show feedback beside the URL field and an accessible invalid state explaining why Add Server is disabled.
- **Discord preference recovery:** Invalid notification preferences can be reset from Settings with confirmation. Recovery backs up the original, preserves existing backups and webhook credentials, and pauses delivery before restoring defaults.
- **Private-server updates:** Status listeners register before loading cached badges, newer events survive delayed snapshots, and bookmarks can be added while background checks are running.
- **Account workspace updates:** Credential replacement now reloads mounted inventory views. Unrelated account updates preserve Asset Manager's selected experience instead of silently removing its access grant.
- **Join retries:** Abandoned pending launches stop blocking new-instance joins after their starting window expires, while remaining available for late exact attribution.
- **Friend activity:** Offline and unavailable friends no longer display stale activity returned by Roblox.
- **User blocking:** Reused Roblox-issued browser context for block actions so the current API accepts them. Browser context remains temporary and is scrubbed from logs.
- **Private-server indicators:** The left shield now shows ownership across saved accounts, and the right icon independently shows invitation availability. Incomplete account checks stay yellow rather than claiming no saved account owns the server.
- **Private-server profile checks:** Every working account now checks its accessible-server metadata, reusing the resolved invitation. Owner lookup errors retain the resolved link status and show specific failure, rate-limit, incomplete, or not-listed states. Failed bookmarks no longer stop the remaining checks.
- **Private-server resolution:** Share links support universe-only responses and use the same validated invitation parser as status checks. Share imports skip expired accounts, and launches resolve a fresh UUID access code instead of relying on an empty or stale saved code.
- **Settings info alignment:** The Visible pages info card now aligns with the info cards at the far right of other settings rows.
- **Shared private-server ownership:** Shared links can now show a red badge after complete owned-server checks find no match among all saved accounts, even when the owner's profile is unavailable. Failed or incomplete checks stay unknown and report retry guidance.
- **Secure random failures:** Key, salt and nonce generation now returns a safe error if Windows cannot provide secure randomness, instead of terminating the operation with a panic.
- **Installer compatibility:** Updated Windows setup for Tauri 2.12, using Restart Manager to check the installed executable before upgrade or uninstall.

## v2.2.0

### Added

- **Multi-account selection:** Added an **All accounts** action, with consistent select/clear controls across Accounts and Inventories.
- **Session history:** Added session history across every workspace, featuring a **resizable right panel**, colour-coded events, account filtering, memory-only or JSON file storage, and **CSV/JSON exports**.
- **Queued game joins:** Added the ability to join games by **exact username or user ID** across multiple accounts, using a server visible to any selected account or temporary follow/unfollow with cleanup recovery and cancellation support.

### Changed

- **Consistent formatting:** App copy and notifications now use hyphens or layout spacing instead of middle-dot separators.
- **Session history and navigation:** Session history now slides open and closed, exports trigger notifications, and account filters use the shared multi-account picker. App actions have moved to the **title bar menu**, while Join user now uses a wider, more compact dialog with account selection.
- **Startup and privacy controls:** Startup launch now runs once after unlock using a saved account and Place ID. Startup account checks respect their toggle, and clipboard privacy clears the clipboard after a successful launch. **Automatic MAC rotation** runs before the first launch in each RM session, coordinates with manual rotation, requests elevation, and attempts to restore adapter availability if rotation fails.
- **Roblox launch configuration:** Custom Roblox arguments now reach the player with proper **Windows argument quoting** and reserved-parameter validation. **FastFlags** apply to the selected installation before launching, removed flags restore their original values, and unrelated ClientSettings keys remain untouched.
- **Caching and performance:** Public Roblox metadata and thumbnails now use **bounded shared memory caches**. Inventories cache for one minute with an explicit refresh bypass, while overlapping presence refreshes reuse recent results. **Clear application caches** now removes these cached responses.
- **Interface clarity:** Simplified app messages, buttons, and hints, with clearer browser and launch notifications, account login guidance, client controls, and recovery instructions.

### Fixed

- **Visibility authentication errors:** Accounts with a known rejected login no longer send visibility requests. Visibility failures now distinguish login rejection, permissions, rate limits and service outages, with explicit recovery guidance rather than repeated generic warnings.
- **Multi-instance settings:** Enabling multi-instance now handles an existing legacy Roblox singleton event without treating it as a mutex. Failed setup releases partial acquisitions and can be retried without restarting RM.
- **Launch safeguard warning:** The tray-process warning now appears below automatic background-process cleanup instead of the kill-all confirmation checkbox.

- **Inventory selection:** Changing account selection during an inventory refresh now keeps the refresh pending until the current selection finishes loading, ensuring newly selected inventories bypass their cache.
- **Display-name editing:** Editing a display name now clears errors from previous submissions and resets the input's invalid state without removing successful account notices.
- **Group metadata requests:** Group icons, announcements, and account creation dates now coordinate requests **per ID**, allowing unrelated requests to complete independently. Missing values and oversized images remain uncached.
- **Thumbnail request concurrency:** Requests for unrelated avatar, game-icon, and asset-thumbnail IDs no longer wait for other cache batches. Overlapping batches share results without duplicate per-ID fetches.
- **Inventory caching:** Requests now coordinate per account and credential revision, supporting **up to four concurrent network fetches**. Accepted asset uploads invalidate cached inventories, and unlocking the store clears account caches.
- **Form privacy:** Disabled saved-text suggestions and automatic form-data saving throughout RM, including embedded Roblox login and browser windows.
- **Display-name validation:** Names are now verified only when submitting an edited value. Rejected names highlight the field and provide **specific error explanations** for moderation, invalid characters, mixed character sets, length restrictions, cooldowns, rate limits, authentication issues, and service failures. Successful changes display a radial **"Display name verified"** notice.
- **Update notifications:** The title-bar update action now displays the available version with improved padding and opens a **confirmation dialog** before directing users to the latest GitHub release in their default browser.
- **Visibility request handling:** Visibility loading now waits for account selection to settle, reducing redundant Roblox requests during multi-selection.
- **Display-name synchronisation:** Changes accepted by Roblox but not saved locally now display a **persistent warning with refresh guidance**, rather than a temporary success notice.
- **Discord notifications:** Failures now distinguish unreadable webhook credentials from notification-preference errors and failed background tasks.
- **Visibility selection:** The selected Roblox visibility audience remains visibly marked while saving or when Roblox no longer permits that choice.

## v2.1.0

### Added

- **Roblox Settings.** Change display names, online visibility and who can see and join an account in-game from Accounts, for one or multiple selected accounts. Display names require 3–20 characters and Roblox validation; visibility choices respect each account's available options and saves are verified on Roblox.
- **Client launch controls.** Save shared FPS limit, graphics quality, fullscreen and audio mute overrides from Instances. Apply on launch affects future RM launches; running clients are unchanged. Disabling overrides leaves Roblox's last saved settings intact.
- Browse for the Roblox player installation in Settings or set a custom player path for an individual account, with executable validation.
- Choose which workspaces appear in navigation. Inventories and Asset Manager default off; Settings remains accessible to restore hidden pages.

### Changed

- **Discord notifications.** Components V2 messages report new or changed active moderation and completed or stopped batch launches from Accounts, Presets and Private Servers. Integrations provides saved event toggles, secure webhook replacement and stored-webhook testing. Notifications suppress mentions and respect account-name anonymisation.
- Online and in-game visibility use compact audience buttons: gray when idle, tinted on hover and fully coloured when selected. Successful visibility and display-name saves show the same radial countdown notice as Open browser; failures remain visible.
- **Multiple accounts.** The main panel shows a selection summary, batch launch and browser controls, shared connection actions and inventory comparison. Individual fields remain in the single-account view; avatar stacks show a +N badge beyond three accounts.
- **Instances.** Select running clients beside the launch-controls panel, with existing focus, join, arrange and kill actions. Panels stack on narrower layouts and share workspace scrolling; join controls are stacked and kill buttons use red action styling.
- Connections appears below the main launch controls, with a labelled search field and clear account identities.
- Clickable launch-data examples append arguments without replacing existing values and mark arguments already present.
- Operation feedback across workspaces names the action and affected accounts or items, with clearer recovery steps. Longer toasts allow more reading time and pause on hover or keyboard focus.
- Saved logging levels apply across RM and ram_core. Explicit RUST_LOG overrides are supported; development console severity labels are coloured after credential redaction and log files remain plain text. Detailed visibility diagnostics require Debug or Trace.
- RM's custom context menus replace browser menus outside editable text fields.

### Fixed

- Online and in-game visibility saves no longer fail with HTTP 400 because of missing Roblox browser context. Visibility loading handles Roblox's structured choices and disabled options, uses the focused account when no bulk selection exists, and avoids invalid requests or highlights for empty selections.
- Client launch overrides preserve unrelated Roblox settings and use atomic writes with a backup. Missing, invalid or unsupported settings stop the overridden launch with a visible error.
- Group membership results remain visible during refresh, including partial failures; switching groups clears old feedback.
- Connections prevents duplicate or conflicting requests while individual or batch actions are pending.
- Instances empty states match the shared workspace style. Instance rows and inventory tiles or list rows keep uniform hover, pressed and selected backgrounds.
- Editable text retains the standard Copy/Paste context menu. Live-update errors distinguish refreshing data from restarting subscriptions.

### Notes

- Client launch controls use the standard Windows Roblox GlobalBasicSettings_13.xml file. Start Roblox once before enabling overrides; these are shared launch defaults rather than live per-instance settings.
- Discord notifications require RM to be running. Batch completion reports finished launch requests; Roblox clients may still be starting or connecting.

## v2.0.0

### Added

- Debug-only screenshot demo builds with local sample accounts and workspaces. Demo mode uses no saved account data and blocks live operations and changes.

### Changed

The stable v2 release replaces the egui interface with Tauri and React while retaining the encrypted account store and existing core workflows.

- **Navigation and shared interface.** Adds dedicated workspaces, consistent controls and notifications, account anonymisation, and reduced-motion support.
- **Accounts.** Rebuilds account browsing, grouping, search, multi-selection, profile details, credential management, import/export, and game launching.
- **Instances.** Shows running Roblox clients with account attribution and controls to focus, arrange, join a server, or close clients.
- **Groups.** Adds group search, membership management, announcements, and forums.
- **Private Servers.** Manages saved server links and launches selected accounts into them.
- **Presets.** Manages saved launch destinations and launches them with multiple accounts.
- **Inventories.** Compares items across accounts with filters, shared/unique views, and asset ID export.
- **Asset Manager.** Manages creations, staged uploads, moderation results, and experience access grants.
- **Settings.** Groups launch, privacy, storage, integration, and interface controls with clear save and discard handling.
- **Windows distribution.** Provides a per-user Roblox Manager installer and portable executable. The installer offers shortcut and browser-data choices, optional uninstall cleanup, WebView2 setup, and downgrade protection.
- Website arrows, menu controls, and preview icons use locally bundled Lucide SVGs with consistent sizing and strokes.

### Fixed

- **Account credentials.** Re-adding an existing account preserves its organisation. Refresh no longer treats inconclusive Roblox challenges or request failures as proof of invalid credentials, and browser login completes or fails without leaving the app waiting indefinitely.
- **Startup and recovery.** Restores first-run guidance, upgrade notes, older-data migration, and encrypted-store recovery with protected backup copies.
- **Browser reliability.** Recovers the main interface from WebView2 browser or renderer failures instead of leaving a black window.
- **Launch and background behaviour.** Coordinates launch pacing across workspaces and restores configured multi-instance setup, window arrangement, background cleanup, and privacy cleanup.
- Beta or release-candidate installs can detect the matching stable release, and empty group announcements no longer appear as phantom posts.
- Account re-addition can repair a missing stored credential, and failed favourite migration no longer blocks startup information.
- Private-server enrichment preserves concurrent edits, and asset queue actions stay within the selected account.
- Saved server launches ignore duplicate clicks, and dialog focus, account selection, inventory selection, and preset or server deletion behave consistently with keyboard and screen-reader controls.
- Failed group edits restore the previous group settings and leave account organisation unchanged.
- Clear Cache now reports when there is no cached data instead of claiming to have cleared it.
- Settings now offers Save, Discard, or Stay before leaving with unsaved preferences; failed saves preserve the draft.
- Page navigation responds immediately without waiting for an exit animation, including with reduced motion enabled.
- Popup menus support consistent arrow, Home/End, and Escape controls with focus restoration. Escape closes a nested menu before its parent dialog, and pending dialogs prevent Escape/backdrop dismissal.
- Confirmations use explicit Cancel labels, notifications pause while hovered or keyboard-focused, and unfinished launch settings explain that their saved values are not applied yet.
- Version bump tooling exits without an extra keypress by default, preventing Windows batch tests from hanging in CI. Use `bump-version.bat --pause` to keep the result visible until a key is pressed.

### Known limitations

- Auto-launching a game on startup, custom game arguments, FastFlags, and automatic MAC rotation have saved configuration controls but are not applied to those automatic behaviours yet. **Start RM with Windows** and **Rotate MAC address now** work independently of those unfinished features.
- Inventories and Asset Manager are available when developer options are enabled in Settings.

## v2.0.0-rc.1

### Changed

The v2 beta replaces the egui interface with Tauri and React while retaining the encrypted account store and existing core workflows.

- **Navigation and shared interface.** Adds dedicated workspaces, consistent controls and notifications, account anonymisation, and reduced-motion support.
- **Accounts.** Rebuilds account browsing, grouping, search, multi-selection, profile details, credential management, import/export, and game launching.
- **Instances.** Shows running Roblox clients with account attribution and controls to focus, arrange, join a server, or close clients.
- **Groups.** Adds group search, membership management, announcements, and forums.
- **Private Servers.** Manages saved server links and launches selected accounts into them.
- **Presets.** Manages saved launch destinations and launches them with multiple accounts.
- **Inventories.** Compares items across accounts with filters, shared/unique views, and asset ID export.
- **Asset Manager.** Manages creations, staged uploads, moderation results, and experience access grants.
- **Settings.** Groups launch, privacy, storage, integration, and interface controls with clear save and discard handling.
- **Windows distribution.** Provides a per-user Roblox Manager installer and portable executable. The installer offers shortcut and browser-data choices, optional uninstall cleanup, WebView2 setup, and downgrade protection.

### Fixed

- **Account credentials.** Re-adding an existing account preserves its organisation. Refresh no longer treats inconclusive Roblox challenges or request failures as proof of invalid credentials, and browser login completes or fails without leaving the app waiting indefinitely.
- **Startup and recovery.** Restores first-run guidance, upgrade notes, older-data migration, and encrypted-store recovery with protected backup copies.
- **Browser reliability.** Recovers the main interface from WebView2 browser or renderer failures instead of leaving a black window.
- **Launch and background behaviour.** Coordinates launch pacing across workspaces and restores configured multi-instance setup, window arrangement, background cleanup, and privacy cleanup.
- Beta or release-candidate installs can detect the matching stable release, and empty group announcements no longer appear as phantom posts.
- Account re-addition can repair a missing stored credential, and failed favourite migration no longer blocks startup information.
- Private-server enrichment preserves concurrent edits, and asset queue actions stay within the selected account.
- Saved server launches ignore duplicate clicks, and dialog focus, account selection, inventory selection, and preset or server deletion behave consistently with keyboard and screen-reader controls.
- Failed group edits restore the previous group settings and leave account organisation unchanged.
- Clear Cache now reports when there is no cached data instead of claiming to have cleared it.

## v1.16.0

### Changed

- **Tightened spacing on dividers.** Dividers in the topbar are now tighter spaced.

## v1.16.0-rc.2

### Added

- **Discord webhook logging.** Discord webhooks can be used to log actions in-app

### Changed

- **Discord webhook security.** Webhook URLs are no longer written to `config.json`; they are stored in Windows Credential Manager and excluded from logs and user-facing errors.

## v1.16.0-rc.1

### Added

- **Developer log-level selector.** The Settings screen now includes a log-level control for advanced debugging; debug builds allow the full Error-to-Trace range, while release builds keep it to Error, Warn, and Info with a confirmation warning before changing it.
- **Top-bar responsiveness.** The main navigation now keeps the primary left-side tabs and settings in a cleaner layout, with compact icon-first behavior when the window gets narrow.

### Changed

- **Desktop sizing.** The minimum app window size is now a comfortable 1280x720 so the top bar remains readable instead of compressing too aggressively.
- **Settings organization.** Developer-only controls are grouped more cleanly under the main Settings page so the log-level warning and related options are easier to find.
- **Log-level safety flow.** Changing the log level now opens a clear approval popup and automatically restarts RM so the new logging level takes effect immediately.

## v1.16.0-beta.2

### Added

- ~~**Developer log levels.** Developer options now includes a log-level dropdown with a safety warning; debug builds expose trace/debug only while release builds allow the full error-to-trace range.~~ Broke - see later release
- **More logs.** Added way more logging than there used to be.

### Changed

- **Settings sections.** Reorganized settings with clear category headers, descriptive taglines, and proper visual hierarchy. Separated window layout settings into their own dedicated section instead of mixing them into Launching.
- **Settings panel redesign.** Reworked the settings screen into a proper sidebar + scrollable content layout and fixed the section-jump behavior so each settings category stays in view and easy to navigate.

### Fixed

- **Multi-instance singleton fix.** Restored the regression where Roblox multi-instance relied on the legacy singleton name; RM now reserves both the legacy `ROBLOX_singletonEvent` and current `ROBLOX_singletonMutex` objects so multi-instance continues working across Roblox client versions.
- **Bulk launch privacy fallback.** Later accounts in a bulk launch no longer fail just because an earlier Roblox client is still active; the app skips that launch's privacy cleanup instead of aborting the entire batch.
- **Reverted settings menu back to the original.** The new settings menu was fully broken, so it has been reverted to the original version.
- **Settings UI crash.** Fixed an egui panic caused by calling `ui.indent(...)` inside a horizontal layout in the Settings panel.
- **Settings section rendering.** Fixed the selected sidebar section so the main settings pane now shows only the chosen section instead of rendering the entire vertical stack at once.

## v1.16.0-beta.1

### Changed

- **Grouped workspace navigation.** Reorganized the top bar around Accounts, Groups, Servers, Presets, Tools, and Settings to reduce clutter.
- **Tools menu.** Moved Utility, Assets, and Inventory into a grouped Tools menu while preserving their existing visibility rules and deep-link behavior.
- **Top-bar actions and status.** Moved What’s new, Export CSV, and Refresh into a separate right-side action area alongside Roblox, selection, account, and update status.
- **Navigation and layout polish.** Added a standard pin treatment, icon-supported Tools menu, compact account actions, a clearer empty-account state, and a Settings section sidebar with additional usability and advanced diagnostics preferences.

## v1.15.2

### Fixed

- **Pinned account icon sizing.** Made the tilted pin icon slightly larger and thicker for better visibility.

## v1.15.1

### Fixed

- **Missing action icons.** Restored SVG icons for the Launch, browser, save-preset, kill, copy, refresh, and inventory controls.
- **Icon troubleshooting.** Added startup logging for successful SVG loads and one-time warnings for missing or invalid assets.
- **Sidebar and group icons.** Restored the visible pin and copy icons, including account-row pins and bulk account ID copying.
- **Pinned account icon styling.** Made the pin slightly larger and thicker while preserving its padding and tilt.

## v1.15.0

### Added

- **Kill-all confirmation.** Settings can require confirmation before terminating every running Roblox instance.
- **Last-used account sorting.** Accounts can be ordered by their most recent launch.
- **Richer copied account info.** Copying account details includes a distinct display name when available and avoids redundant lines.
- **Duplicate bulk-import protection.** Repeated cookies in a paste or imported file are queued only once.
- **Accessible changelog viewer.** The current release notes can now be opened from the top bar at any time.
- **Account CSV export.** Export usernames and account metadata without exporting cookies.
- **Friend and block actions.** Send a friend request or block a target user from the selected account.
- **Connection picker.** Friend and block actions now have a dedicated section with autocomplete for managed usernames, display names, and user IDs.
- **Roblox user search.** Connection autocomplete now searches Roblox’s public Users API instead of the local account list.

### Fixed

- **Build and lint compatibility.** Covered connection-user searches in bridge classification and resolved current Clippy warnings.
- **Single window arranging.** Multi window only tiles when 2+ roblox applications are present.
- **Windows emoji rendering.** Replaced unsupported emoji UI icons with font-safe text and symbols so controls no longer show missing glyph boxes.
- **SVG icon support.** Added deterministic Lucide-compatible SVG rasterization for Windows-safe UI icons.
- **SVG icon layout.** Navigation icons now inherit button tinting and padding instead of rendering as oversized black images outside their controls.
- **Complete Lucide icon refactor.** Replaced remaining Unicode UI glyphs with font-safe labels and wired the available Lucide SVG assets into shared themed controls.
- **Icon loading diagnostics.** Successful SVG loads are logged, while missing or invalid icons emit one-time warnings for easier troubleshooting.
- **Launch control icons.** Wired the main Launch, browser, save-preset, and kill controls through the shared SVG icon renderer.

### Changed

- **Lucide icons.** Swapped all icons in-app to Lucide icons.
- **Responsive top bar.** The top bar stays on one row and switches secondary controls to compact icon buttons when the window is narrow.

## v1.14.1

### Changed

- **Faster refreshes.** Backend work is bounded and duplicate refreshes are coalesced; avatar downloads run in a limited parallel batch.
- **Lower idle overhead.** Derived account data and inventory results are reused where safe, persistence is batched during revalidation, and reactive repaints use the next scheduled timer.
- **Safer background work.** Blocking process, tray, startup, and cleanup operations no longer run on the UI or async worker threads.

### Added

- **Clear application caches.** Development settings can clear avatars, thumbnails, metadata, and inventory caches without removing accounts or uploaded assets.

## v1.14.0

### Added

- **Windows startup option.** Settings can now add or remove RM from the current Windows user's startup applications.
- **Copy account info.** Account context menus can now copy the canonical username, Roblox user ID, and account age as a labeled block for quick pasting elsewhere. Accounts without a creation timestamp show an unknown age.
- **Working account inventory.** The account page now loads the selected account's Roblox creations directly, with debug logging for request timing, asset counts, and failures.
- **Bulk common inventory.** The multi-account panel can find items shared by every selected account, log the common results, and report `none found in bulk, try individually` when the intersection is empty.
- **Clearer inventory failures.** Individual inventory refreshes now report terminal request errors in the account panel and toast, with actionable guidance when Roblox rejects an account cookie. Additional debug logs identify request, account, asset type, timing, and result state without logging secrets.
- **Roblox user inventory.** Account and bulk inventory now use Roblox's authenticated user-inventory service for owned hats, accessories, clothing, gear, and emotes instead of the Creator Dashboard creations endpoint. Private servers remain a separate place/game resource.

### Fixed

- **Bulk launch privacy fallback.** Later accounts in a bulk launch no longer fail just because an earlier Roblox client is still active; the app skips that launch's privacy cleanup instead of aborting the entire batch.
- **Account inventory loading.** Updated the user-inventory request to Roblox's current v2 endpoint after the retired v1 route began returning 404 errors.

### Changed

- **Dedicated inventory tab.** Account pages now show only a short Roblox inventory preview with a clear Open inventory button; the full inventory browser is available beside Assets with a list-and-grid layout.
- **Inventory tab polish.** Restored the Assets tab's original layout and moved the Roblox item list and preview grid into a dedicated, account-selectable Inventory tab with the same sidebar and toolbar structure.
- **Multi-account inventory management.** Inventory now supports selecting several accounts, refreshing them together, filtering their combined items, selecting assets, copying IDs, and opening selected catalog pages on Roblox.
- **Inventory account picker.** The Inventory tab now mirrors the Accounts sidebar's group and sort order without exposing group controls. Clicking selects one account; hold Ctrl while clicking to add or remove accounts from the multi-account selection.
- **Cleaner settings guidance.** Removed info cards from straightforward monitor, layout, identity, utility, and data-folder controls while retaining guidance for risky or complex settings.
- **Improved settings flow.** Reorganized settings headings and subgroups into clearer account, launching, window layout, privacy, app/data, installation, and encryption categories.

## v1.13.0

### Added

- **Built-in MAC address rotation.** Privacy settings can rotate the active Windows network adapter's MAC address, preserving the PC's permanent adapter OUI by default or using a selectable well-known vendor OUI. Rotation is explicit, requires the NetAdapter PowerShell module, and may require administrator permissions.
- **Privacy cleanup scopes.** Privacy settings now offer independent checkboxes for cookies, LocalStorage, full Roblox user-state cleanup, and cleanup on both launch and exit. Cookies remain enabled by default.
- **Privacy cleanup hierarchy.** A single parent checkbox now enables or disables cleanup, with the individual cleanup scopes grouped beneath it.
- **Transactional privacy cleanup.** Selected Roblox state is moved into a temporary backup before launch, restored automatically when launching fails, and removed after a successful launch.
- **Per-launch bulk cleanup.** Bulk launches prepare privacy cleanup for each account immediately before its launch instead of cleaning only once for the entire batch.
- **Active-client protection.** Privacy cleanup refuses to touch Roblox files while a Roblox client is running, preventing the client from rewriting state during cleanup.

## v1.12.4

### Added

- **Blocked browser launch fallback.** When Roblox cannot launch from the embedded browser, RM blocks the external player launch, brings its window to the foreground, flashes the taskbar, and offers to prepopulate the Place ID field.
- **Orphaned data cleanup.** Developer Options now includes a button to remove browse-as profiles for accounts that are no longer in RM.

### Changed

- **Clearer launch data fields.** Launch data now rejects `placeId`, `jobId`, and `gameInstanceId`, with guidance to use the dedicated Place ID and Job ID fields instead.
- **Centralized workspace version.** The root `Cargo.toml` now owns the application version, which both crates inherit and the update checker reports.

## v1.12.3

### Added

- **Launch data field.** Single and bulk Roblox launches accept optional data such as `?vip=true`, with examples shown below the field and support in saved presets.

### Changed

- **Readable info cards.** `infocards.json` now uses one multi-line object per card, making descriptions and card types easier to edit.
- **Cleaner settings spacing.** Reduced excess padding around the info icons while keeping their tooltips visually distinct.
- **Utility layout.** Utility is now an empty landing tab, while the optional Assets tab appears independently when enabled.
- **Colored warnings.** The Utility Hyperion notice now has a yellow background and border, and warning/caution info cards use matching yellow or red backgrounds and borders.
- **Reliable utility icons.** Utility and Tile Windows Now now use visible non-emoji icons so they render consistently across Windows font setups.
- **Update infocard texts.** Infocards have been updated for clarity and consistency

## v1.12.2

### Added

- **Debug startup diagnostics.** Debug builds and `cargo run` now keep a console open, log the app version and build profile, and show the RM data directory in startup logs.
- **Utility tab.** Utility can be enabled from Settings, with the Assets view independently controlled inside it.
- **Hyperion warning.** Utility shows a dismissible warning about Hyperion detection; it returns when RM is reopened.
- **RM data-folder shortcut.** Developer Options now includes a button to open the AppData folder where RM stores its files.

### Changed

- **Typed info cards.** Info-card entries now declare `info`, `warning`, or `caution` types. Their icons and hover panels use gray, yellow, or red styling respectively.
- **Info icon spacing.** Settings info icons now use a softer gray appearance with 10px padding.

## v1.12.1

### Changed

- **Info card icons softened.** Settings information icons are now slightly grayer and have a small amount of padding for a quieter visual footprint.

## v1.12.0

### Added

- **Settings explanations.** Relevant settings now show a hoverable information icon with descriptions loaded from `infocards.json`.
- **Theme-aware info icons.** Dark and light variants are embedded into the application executable.

### Changed

- **Roblox launches use the player executable directly.** RM now resolves and verifies `RobloxPlayerBeta.exe` for single and bulk launches instead of falling back to the `roblox-player:` protocol handler.
- **Missing Roblox player paths fail clearly.** RM refuses to launch when the configured or auto-detected executable is unavailable.

## v1.11.3

### Changed

- **Update checker moved to GitHub.** The app now checks the GitHub release feed for the current repo instead of the old GitLab project URL.
- **Top bar compacted for smaller UI widths.** Tab labels and status text shrink or truncate more gracefully when the window is narrow, keeping key controls usable without crowding the toolbar.

## v1.11.2

### Fixed

- **Auto-arrange timing.** Window tiling now waits for the full launch burst to settle before arranging Roblox clients, instead of firing on the first window to appear and re-laying out too early.
- **Settings persistence.** Settings changes now save to `config.json` immediately when the Settings tab is edited, so toggles and tiling values are no longer lost unless the user explicitly clicks Save after the fact.

## v1.11.1

### Changed

- **Account launch toggle disabled.** The account enable/disable launching feature was not working reliably and was causing confusion, so it has been disabled for now while the underlying issue is addressed.
- **Sidebar account categories removed.** The collapsible Enabled / Restricted / Disabled account sections were removed from the accounts list to keep the sidebar simpler and avoid the broken launch-state behavior.

## v1.11.0

### Added

- **Account launch controls.** Enable or disable launching for each account from its `...` menu. Disabled accounts remain available for management but cannot be launched by RM.
- **Launch-state account sections.** The sidebar now separates accounts into collapsible Enabled, Restricted by Roblox, and Disabled sections. Disabled rows are muted and marked clearly.
- **Import launch preference.** Add Account now offers an enabled-by-default checkbox that applies the chosen launch state to browser, manual, forced, and bulk imports.

### Changed

- Launch controls now block disabled and Roblox-restricted accounts across the main panel, quick launch, server join, bulk launch, and private-server launch paths.
- **Groups workspace.** Group discovery now uses the same find-and-results layout as the other management tabs, with search as the primary path and group-ID lookup as a secondary option.

## v1.10.0

### Added

- **Multi-monitor window tiling.** Roblox windows can now be tiled across any connected display. Pick a target — Primary Monitor, All Monitors (distributes evenly), or a specific monitor by name — from the new settings in the Launch Behavior section.
- **Custom grid layouts.** Six layout modes are available: Auto Grid (square-ish), Fixed Columns, Fixed Rows, Custom Grid (explicit Cols × Rows), Side-by-Side (one row), and Stacked (one column). Columns and rows are adjustable via drag inputs when applicable.
- **Window padding control.** A padding slider (0–50 px) adds a gap between tiled windows.
- **Tile Windows Now button.** Instantly rearrange all open Roblox windows at any time from Settings without needing to relaunch accounts.
- **Tile Windows from the group panel.** When multiple accounts are selected and Roblox is running, a Tile Windows button appears alongside Kill All Instances for quick access.
- **Account Age sorting.** Sort accounts by Roblox account age from youngest to oldest or oldest to youngest.
- **Sortable direction control.** Name and Account Age sorting now support ascending and descending directions. The direction control is disabled for Custom and Status sorting, where it does not apply.
- **Groups workspace.** Enter a Roblox group ID to view its icon, title, description, owner, verification state, member count, current announcement, and recent wall posts.
- **Group search and capability details.** Search public groups by name, select a result to load it, and view public-entry status, community tier, social-module availability, and creation date.
- **Selected-account group membership.** From the Groups tab, inspect each selected account's role and join or leave the loaded group for all selected accounts. Actions run through the account's authenticated session and report each result separately.

### Changed

- Sort mode and sort direction are persisted in settings and restored when RM starts.
- Pinned accounts remain above all other accounts regardless of the selected sort mode or direction.
- Group responses are parsed defensively because Roblox can return different payload shapes for announcements, posters, roles, and icons.

### Fixed

- **Groups tab response errors.** Group details, announcements, icons, membership checks, and join/leave actions no longer fail on common Roblox response-shape variations with a generic "error decoding response body" message.
- **Group membership 403s.** Membership requests now send the expected JSON body, skip accounts already in the requested state, and preserve Roblox's actual rejection reason instead of reporting every 403 as a rejected cookie.
- **Interactive group challenges.** When Roblox requires a security challenge that the API cannot complete automatically, the Groups page now explains the blocker and opens the community page for manual verification.
- **Authenticated group-page redirect.** The challenge recovery action now reuses the account browser window, logs in as the affected account, and redirects directly to that group's community page.
- **Wall feed availability.** Roblox's current public group API returns 404 for the legacy wall-post feed; the Groups page now uses the embedded group shout for announcements and explains when wall posts are unavailable instead of showing a misleading empty feed.

## v1.9.0

### Added

- **Pinned accounts.** Pin accounts from the sidebar so they stay at the top in every sort mode. The pin uses one icon whose color changes between muted and active states.
- **Per-account Roblox player paths.** Set a custom player executable for one account or a selection of accounts from the expanded `...` menu. Custom paths are stored in normal settings and override the global Settings path.
- **Account metadata.** The expanded account panel now shows the effective player path, Roblox account creation date, and account age in years, months, days, and hours.
- **Groups tab.** Added an empty Groups tab as the starting point for group management improvements.
- **Right-click an account to kill or focus its client.** Killing used to be all or nothing. RM re-checks the process is really that account's client before it terminates anything.
- **Join the server another account is in.** Right-click an account, pick one that is currently in a game, and it launches straight into that server.
- **Optional window naming.** Roblox windows can be named after their account so tiled clients are tellable apart. Off by default, in Settings. Unticking it puts the original titles back.

### Changed

- **Running clients are now matched to their account exactly.** RM reads a token off the client's own command line instead of guessing from the order windows appear in. Bulk launches no longer mix accounts up, and a Roblox you started yourself is no longer mistaken for one of RM's. Where the command line cannot be read, the old guess is still used and is labelled as one.
- Joining a specific server now uses the same request form the Roblox client itself sends.

### Fixed

- **Old log files are deleted on first launch.** Logs written before v1.8.1 could contain a Roblox authentication ticket. The current logs never do.

## v1.8.1

### Fixed

- **Your authentication ticket was being written to the log file.** Launching a game recorded the full launch URI at debug level, and that URI carries a live Roblox auth ticket. Logs are now scrubbed of cookies, auth tickets, CSRF tokens, and your Windows username.
- **Log files grew without limit.** `rm.log` is now a dated daily file and only the last 7 are kept.
- **Lower idle CPU.** The running instance counter walked the full process list on every frame.

### Added

- **Running Roblox clients are matched to the account that launched them.** Hover the instance counter to see which window belongs to which account. This is a best guess, so starting Roblox by hand or bulk launching quickly can attribute a window to the wrong account.

### Changed

- Color consistency fixes throughout the UI, where the same state was drawn in slightly different shades in different places.

## v1.8.0

### Added

- **No more master password.** New installs encrypt the account store with a key held in Windows Credential Manager, so RM opens straight to your accounts. The file on disk is still AES-256-GCM and is useless on its own.
- Existing password users are asked once, after unlocking, whether to switch. Declining is remembered.
- **Set a master password** is now a deliberate choice in Settings, along with **Stop asking for a password**. Both take effect immediately.

### Fixed

- **Changing your password could strand accounts.** Every cookie was re-encrypted one at a time and failures were skipped silently, leaving those accounts readable only with the old password. Re-keying now rewrites 32 bytes of header and touches no cookie at all.
- **Clearing the password did nothing on disk.** It only forgot the password in memory, left the file encrypted with it, and silently stopped saving.
- **Credential Manager mode never saved your account list.** Saving was gated on having a master password, which that mode never sets.
- **The old password still worked after changing it.** The backup copy was left encrypted under the retired password, and opening it rolled the store back.
- Master passwords now use Argon2id with a per-file salt, replacing unsalted SHA-256. The old format is read and upgraded automatically on first unlock.
- Cookies no longer run 100k hash rounds each time one is decrypted.

## v1.7.0

### Fixed

- **Preset chips did not wrap.** Past a certain number of presets, the last chip was squeezed into a one-letter-wide column at the edge of the panel instead of moving to the next row. Affected the launch panel and bulk launch.
- Preset names longer than 24 characters are shortened on the chip, with the full name on hover.

## v1.6.0

### Fixed

- **Granting universe access failed with "Invalid SubjectType is invalid".** The request nested the subject inside each asset entry. The endpoint takes one subject at the top level and a list of assets, and now gets it.
- **Partial grant failures were reported as successes.** A 200 from the grant endpoint can still refuse individual assets. Only what Roblox confirms is counted and recorded now, and refusals are named in the log.
- **"Nothing to grant" when granting access to assets picked from the inventory.** The library and the inventory share one selection but identify rows differently, and the grant only understood the library's. Inventory selections now work, signed by the account whose inventory is open.
- **Uploads no longer claim an asset passed moderation before it has.** A finished upload operation means Roblox ingested the file, not that the asset is usable. Rows now sit in a new **In review** state and only turn green once `develop.roblox.com` reports the review finished. Auto-grant waits for that too.
- **Bulk audio uploads failing in a block.** Audio now uploads one at a time with a gap between files, instead of three at once into Roblox's audio rate limit.
- **Uploads timing out on large files.** The 30 second request timeout covered the file transfer as well. Uploads get 5 minutes; everything else is unchanged.
- **Retryable failures are retried.** A rate limit or a transient 403 re-sends up to four times with a growing backoff. Only failures raised before the upload reached Roblox retry automatically, so nothing is uploaded twice.
- **Every failed row now has a Retry button.** It used to be hidden on failures the app judged permanent, which left a wrong guess with no way back.
- 429 backoff honours Roblox's `Retry-After`, and is jittered so concurrent uploads stop waking up together and colliding again.

## v1.5.0

### Added

- **Asset Manager tab**, behind a new **Developer options** toggle in Settings (off by default). Upload decals, audio, models, animations and video to Roblox from any saved account.
- **Bulk import.** Pick many files at once, or drop them anywhere on the window. Each row gets its own creator and asset type, and unsupported or oversized files are flagged in place rather than dropped.
- **Moderation tracking that survives restarts.** Operation IDs are saved to disk, so closing the app mid-upload does not lose the result. Uploads left in flight by a crash go back to the queue instead of being re-sent blind.
- **Bulk permission grants.** Select assets and give an experience permission to use them, picked from a dropdown of your experiences or by pasting a place or universe ID.
- **Auto-grant.** Set "Grant access to" on an import batch and each asset is granted as it clears moderation.
- **Library and inventory browsing.** A left tree with your uploads plus your own and your groups' inventories, and a sortable, searchable table.

### Changed

- The HTTP client can now send a pre-encoded body, so uploads reuse the existing CSRF rotation and rate-limit backoff instead of bypassing it.

## v1.4.6

### Fixed

- **Spammy "403 Forbidden after CSRF retry" notification.** A rate-limited request used up the retry meant for a rotated CSRF token. The two are now counted separately.
- **CSRF tokens are cached per account** instead of in one shared slot. Roblox ties a token to the session that asked for it, so every account switch ate a guaranteed 403.
- **Clearer error text.** A 403 with no CSRF challenge is a rejected cookie, not a CSRF failure, and now says so.
- **Thumbnails and presence stuck for every account** when a single cookie went bad. Thumbnails no longer send a cookie, and a failed avatar fetch no longer aborts the presence refresh.
- **Wrong avatars and game icons.** Roblox returns thumbnail results out of order and drops IDs it cannot resolve. Results are matched by ID now, not by position.
- **Background refresh timers** use wall-clock intervals instead of a frame counter, which drifted badly while the window sat idle.
- **Repeat error notifications** are suppressed for a minute, and the toast stack is capped at five.

## v1.4.5

### Fixed

- **Account corruption and false "wrong password" lockouts.** Two saves could overlap and tear the encrypted account file, which then failed to decrypt and was wrongly blamed on the master password. Saves are now atomic (temp file plus rename) and run one at a time, and a `.bak` copy is kept.
- **Automatic recovery.** If the account file fails to load, the `.bak` copy is tried and the main file is repaired from it. The error message no longer assumes a wrong password.
- Config and preset files now use the same atomic write, so a crash mid-save can't truncate them.

## v1.4.4

### Added

- **Bulk import** under Add Account: paste many cookies (newline, comma, semicolon, or tab separated) or browse a `.txt` / `.csv` file. Moderated accounts get added silently; failures are counted in a summary screen.
- **Launch delay** setting in seconds. Throttles single and bulk launches for users on Roblox-rate-limited IPs.
- **Blurred avatars in anonymize mode**, replacing the prior hide-entirely placeholder so accounts stay visually distinguishable.

### Fixed

- **Cookie input flicker** on long pastes. The Add Account field is now multi-line.
- **Empty-box Back button** in the Add Account dialog. The bundled font didn't ship the arrow glyph; the buttons now read plain "Back".
- **Preset chips with duplicate names** registered every click against the first chip. Each chip now gets a unique widget ID.

## v1.4.3

### Fixed

- **Spammy "Cookie expired" toast** — the notification only fires now when an account's cookie _just_ went from valid to invalid, instead of every revalidation cycle (~5 minute interval) for every dead-cookie account.
- **Wrong wording for terminated accounts** — moderated/terminated accounts no longer get the "Cookie expired. Re-add with a fresh cookie." toast or banner. The moderation banner already covers it, and the "re-add" advice is incorrect when Roblox revoked the cookie as part of an enforcement action.

## v1.4.2

### Added

- **Open browser as account** — right-click an account (or use the new button on the launch panel) to open a webview signed in as that account. Useful for checking profiles, redeeming codes, or appealing moderation without juggling browser profiles.
- **Launch presets** — saved place + optional Job ID combos, persisted as individual JSON files under `%APPDATA%\RM\presets\` so you can hand-edit, share, or back them up. New "Presets" tab to create, edit, and delete them, with chip rows in both the single-launch and bulk-launch views. Existing favorites are migrated automatically on first launch.
- **Ban / moderation detection** — periodic revalidation now checks each account's moderation status via Roblox's public profile and `usermoderation.roblox.com` endpoints. Moderated accounts get an orange status dot in the sidebar, a banner in the account panel showing the specific reason and expiry, and a notification when moderation is first detected. Adding a moderated account prompts a confirmation with options to **Open browser as** (to investigate or appeal) or **Add anyway**.
- **Add anyway for rejected cookies** — if a cookie fails to validate (e.g. terminated alts), an inline "Add anyway" form lets you save the account by looking up the username via Roblox's public API. The cookie is stored as-is and marked expired until you resolve things in a browser.
- **Re-validate button** — on the moderation confirm dialog, resolve a warning in the browser then re-run validation without re-pasting your cookie.
- **Refresh all** button in the top bar — manually re-runs cookie validation, moderation checks, presence, and avatar refresh for every account.
- **Auto-add after browser login** — when the embedded login window captures your cookie, the account is added immediately instead of waiting for you to click "Add" again.

### Changed

- **UI overhaul** — Launch is now the visual hero of the account panel (large primary button row, accent color), labels float above inputs instead of right-aligned grids, and the Save-as-Preset form is collapsed into a single ⭐ button. The bottom status bar is gone; its info moved into the top bar. Remove Account moved into a `...` menu in the account header. Empty state has a friendlier illustration + heading.
- **Sidebar rows** — now show the cached avatar thumbnail with a presence dot overlaid on its bottom-right, plus the display name as a subtitle below the username.
- **Visible textboxes** — global style tweak adds a subtle border + rounding to every interactive widget so inputs no longer blend into their containers.
- **Shared Place ID / Job ID** — typing into single-account launch now populates the bulk-launch view too, and vice versa.
- **Account terminated banner** replaces the misleading "Cookie expired" message for accounts Roblox has revoked.
- **Cleaner Add Account modal** — dropped redundant headings, separators, and the `(N chars)` cookie-length annotation. The Back button is now a small chevron pinned top-left.
- **Em dashes removed** from all user-facing strings.

### Fixed

- **Tray Roblox kill** — periodic cleanup now uses a wall-clock timer instead of a frame counter, so it actually runs when the app is idle. Previously the check would only fire after the user generated 600+ UI events.
- **HTTP requests** — `Referer` and `x-bound-auth-token` headers are now sent on every request, matching real browser behavior. Fixes the moderation endpoint intermittently returning empty messages.
- **Moderation reason preservation** — periodic revalidation no longer overwrites a specific moderation reason with a generic placeholder when the moderation endpoint is temporarily unreachable.

## v1.4.1

### Fixed

- **First-launch tutorial** — step 3 now highlights the "Log in with browser" button and tells you to sign in with your Roblox account, instead of pointing at a cookie field that no longer exists on the first page of the Add Account dialog.

## v1.4.0

### Added

- **Log in with your Roblox account directly** — the Add Account dialog now has a "Log in with browser" option that opens a normal Roblox login window. Sign in as usual and RM will pick up your account automatically, with no need to copy cookies from your browser.

### Changed

- **Add Account dialog** — redesigned to ask how you'd like to add the account first (browser login or manual cookie paste), instead of showing both at once.
- **Cookie field** — when you do paste a cookie manually, the field is now a compact password-style input that hides the value, so the dialog stays small and your cookie isn't sitting on screen.
- **Master password prompt** — only appears when RM actually needs it. Once you've unlocked RM or set a master password, you won't be asked for it again when adding more accounts — and a mistyped password can no longer accidentally lock you out of the accounts you've already saved.

## v1.3.1

### Notice

- **Project moved to GitLab** — RM has moved from GitHub to GitLab. The new home is [gitlab.com/centerepic/robloxmanager](https://gitlab.com/centerepic/robloxmanager). Future releases and updates will be published there. The update checker has been switched to the new location.

## v1.3.0

### Added

- **Private server grouping** — private servers are now grouped by game with a thumbnail and game name in each group header.
- **Share link resolution** — paste an `rbxShareLink://` URL directly when adding a private server; RM resolves the access code automatically.
- **Game name and icon resolution** — game names and thumbnails are fetched in the background (no authentication required) and shown in the private servers tab.
- **Account groups** — accounts can be organised into named, colour-coded groups via drag-and-drop. Groups are collapsible and support bulk actions.
- **Custom account sorting** — accounts and groups can be reordered by dragging, or sorted alphabetically by name or by online status. Custom order is persisted across restarts.
- **Interactive first-launch tutorial** — new users see a 6-step guided walkthrough that highlights key UI elements (Add Account button, cookie field, account list, Launch button) and advances automatically as each action is completed.

### Fixed

- Private server name and icon were not resolving due to using an API endpoint that requires authentication. Switched to the unauthenticated `universeIds` endpoint.
- `universe_id` from the share link API response is now stored on the `PrivateServer` model and used for all subsequent name/icon lookups.
- UI no longer repaints continuously when idle; repaints are now triggered only when backend events arrive.

## v1.2.1

### Fixed

- **"What's New" window** — changelog now renders with proper formatting (headings, bold text, bullet points) instead of raw markdown.

## v1.2.0

### Added

- **Automatic update check** — on startup, checks GitLab for a newer release and shows a clickable "Update available" link in the top bar.
- **"What's New" changelog** — on the first launch after an update, a window displays the changelog for the new version.
- **Standard data directory** — config and account data now stored in `%APPDATA%\RM` instead of next to the exe, so the app works from any location.
- **Legacy data migration** — if existing data is found next to the exe, a native dialog offers to move it to the new location on startup.
- **Version in title bar** — the window title now shows the current version number.

## v1.1.0

### Added

- **Anonymize names** — new toggle in Settings > Privacy that replaces all usernames and display names with generic "Account 1", "Account 2", etc. throughout the UI.

### Fixed

- **Favorite places** — clicking a favorite button now correctly populates the Place ID field. Previously an invisible overlapping widget was stealing clicks.
- **Favorite deletion** — right-clicking a favorite now shows a proper context menu with a "Remove" option, replacing the non-functional previous approach.
- Favorites row now wraps when there are many entries instead of overflowing off-screen.

## v1.0.0

- Initial release.
