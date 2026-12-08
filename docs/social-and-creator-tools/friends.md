---
description: >-
  Browse a managed account's friends, inspect visible sessions, and manage
  incoming requests.
icon: user-group
---

# Friends

The account picker, friend total and refresh time share a compact header; category counts are in the **Sort** menu. Drag the divider beside the friend details sidebar to resize it, or focus the divider and use Left/Right and Home/End. Its width is limited to keep the list usable, and the details stack below the list when space is narrow.

**Open profile in browser**, including from the Groups tab, opens an isolated popup signed in as the selected managed account.

Open **Friends** in the navigation rail and choose a managed account. RM remembers the selection on this installation. The header offers **Refresh**, the complete loaded friend count, distinct presence counts and the last successful presence refresh time.

## Expand a profile

The expand button at the top right of the details panel opens the selected friend's details in a larger window, with the same Details and Groups tabs, Join, profile and remove or block actions. Close it with its **X** or `Esc`.

## Mutual friends

**Mutual friends** at the bottom of the **Sort** menu, below a divider, narrows the list to friends that the selected account shares with another of your managed accounts. **Compare with**, just below it, chooses that other account. It starts with the account just below your primary account in the account list order, skips accounts whose login has expired, and never offers the selected account itself. Picking an account there turns the filter on, and the **Sort** button reads **Mutual** while it is active.

RM compares the two accounts' own friend lists, which it can always read, instead of reading a friend's list, which Roblox often refuses to share. The filter combines with the status filters and search, and the counts in the **Sort** menu follow it. The entry is disabled until you have a second managed account with a working login. If the other account's list cannot be loaded, the page says so with a **Retry**.

## Browse and select

Search by display name or username without making network requests. The **Sort** button beside search holds both menus. Under **Show**, filter by **All**, **Playing**, **In Studio**, **Online**, **Offline** or **Requests**; the button then names the active filter. Online means online without playing or using Studio. Missing or unfamiliar presence values show **Unavailable** and are counted separately, never as offline.

Presence uses Roblox's color scheme: green for Playing, orange for In Studio, blue for Online and gray for Offline. Game/place rows show the game's icon when Roblox provides one, even when the game-name lookup is unavailable. Studio and online activity use the Roblox Studio and Roblox application logos. Missing or failed game thumbnails fall back to the Roblox logo.

Under **Sort by**, order by online status first, display name or username in either direction. The compact list shows avatars, visible activity, game/place information and any public Job ID Roblox provides. Job IDs use a truncated monospace field; hover for the full value or use the copy button. A missing server ID is not filled from another friend or an invitation code.

Click a name or row to open its details. Check friends individually or use the header checkbox to select all visible friends. Selection survives filtering; account changes clear it and refreshed lists remove selections for former friends. The selection toolbar copies usernames or user IDs. It never launches clients or changes friendships in bulk.

Right-click a column heading, or focus it and press the context-menu key, to choose visible columns. The Friend column stays visible. Drag a column edge to resize it, or focus the resize handle and use Left/Right; Home and End select the minimum and maximum widths. Saved widths narrow automatically when the window cannot hold them. RM saves column choices locally in this installation.

## Profile details

The right panel loads extended information only for the selected friend. **Details** shows profile text and known IDs, and **Groups** shows visible group memberships and roles. Privacy restrictions or failed lookups show an error with Retry instead of invented zero counts.

Friend lists are read page by page, so friends past the first 200 are included. If Roblox's paged list is empty or unreadable, RM shows the plain list instead, which stops at 200 friends, so a longer list or a comparison with it can be incomplete. Friendship notifications skip that check rather than report the missing friends as removed. Friend entries are deduplicated by user ID, and repeated group memberships are shown once per group ID. The group count summarizes the entries visible to the selected account; group roles describe the selected friend and do not verify the selected RM account's access. Group rows show their Roblox thumbnail, with a group-symbol fallback if the image is unavailable. Use **Go to** on the right to switch to **Groups** and load that group by ID. If the Groups workspace is hidden, enable it in Settings first.

When a launch is active, its current phase appears below the selected friend's presence. Failed launches show a short recovery hint; detailed per-account reason codes and timestamps are in the [application logs](../playing/launch-games/#launch-status-and-recovery). The compact status clears after a few seconds rather than keeping a recent-attempt list.

The three-dot menu supports copying identifiers, viewing the profile panel, opening the Roblox profile, joining eligible games, removing a friend and blocking a user. Remove, block and decline actions require confirmation. Failed or unconfirmed mutations keep the current list visible and explain how to retry safely.

Blocking uses a temporary browser context issued by Roblox, shared with RM's existing settings integration. If Roblox cannot provide it, the action stops with an error. RM never fabricates or persists that context. Blocking also removes an existing friendship on Roblox; unblocking does not restore it.

## Join a friend

Playing friends offer **Join** when Roblox exposes a valid Place ID. A cached Job ID is optional: RM rechecks the friend's current presence when you request a join, so a missing or stale cached server ID does not disable the action. Roblox's presence response does not expose a definitive private/public server flag or the selected account's admission permission. Roblox still validates access as each launch is submitted. Choose one or more eligible managed accounts with the account picker; expired, restricted and self-target accounts are unavailable. RM requests joins sequentially through the shared launch queue. If some requests fail, the dialog reports each result and leaves only failed accounts selected for retry. The dialog follows the saved **Multi-instance** setting; that setting cannot be overridden per launch here. With Multi-instance disabled, when Roblox is already running, or when retrying an uncertain launch, RM asks for confirmation because Roblox may reuse a client or disconnect another session for each selected account. Friends never closes clients itself.

RM rechecks the selected account's access to the friend's live presence and uses the shared launch queue, pacing and authentication. **Join same server** also checks that the visible Job ID still matches; if the friend moved, refresh before retrying. **Join in new instance** requires Multi-instance to remain enabled while the launch is queued.

A hidden Job ID can still be checked using another managed account, but RM cannot join if Roblox does not expose a joinable place and server. The result identifies account access failures where possible. **Launch requested** means Roblox accepted the launch request; check Instances to confirm game entry. Studio sessions and ordinary online/offline presence do not offer joining.

## Requests

**Requests** loads incoming friend requests on demand. Use **Accept** or confirm **Decline**, then RM refreshes the requests and friend counts. **Load more requests** follows Roblox's pagination; search covers the requests loaded so far. A count with **+** means more pages remain.

Outgoing request lists and cancellation are unavailable through the documented APIs used here. Messaging, Studio joining, friend-since dates, last-online timestamps, server region and server player counts are also unavailable. These are omitted or clearly labelled, rather than fabricated.

## Refresh and errors

Friend/presence snapshots cache in memory for 30 seconds, incoming pages for 30 seconds and selected profile data for five minutes. Public avatar, game-name and thumbnail requests reuse RM's shared metadata caches. Switching accounts ignores stale results, and visited workspaces retain loaded data. Friends does not continuously poll inactive accounts; use Refresh for a current snapshot.

Previously loaded data stays visible during refresh failures with an error. Missing presence or metadata shows a warning and an unavailable state. Rate limits and authentication/permission failures have distinct messages. Check the account in Accounts for login failures, and wait before retrying rate limits or challenges. RM does not bypass Roblox restrictions.

Backend caches are bounded, keyed by the viewing account and credential revision, cleared on unlock/cache clearing, and discarded on exit. Credentials and private invitation/access codes never enter the Friends responses.

## Discord notifications

Under **Settings > Integrations**, enable and route friendship events to saved Discord webhooks. RM can notify about incoming requests, added/removed friends, and successful request, decline and block actions made in RM. Incoming requests and friendship changes use complete background checks without opening Friends. Existing relationships form a silent baseline, and successful actions are reconciled so the next check does not repeat them. Each event starts disabled. See [Discord notification settings](../settings-and-security/settings.md#discord-notifications) for timing and routing.

API contracts: [Roblox Friends API](https://create.roblox.com/docs/cloud/reference/domains/friends), [Presence API](https://create.roblox.com/docs/cloud/reference/domains/presence), [Users API](https://create.roblox.com/docs/cloud/reference/domains/users), [Games API](https://create.roblox.com/docs/cloud/reference/domains/games), and [Groups API](https://create.roblox.com/docs/cloud/reference/domains/groups). Friend mutations use the authenticated routes listed in Roblox's [cookie API update](https://devforum.roblox.com/t/roblox-data-stewardship-principles-cookie-based-api-update/4579220).
