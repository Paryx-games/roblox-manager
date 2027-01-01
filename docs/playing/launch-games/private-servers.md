---
description: Save and launch Roblox private-server links from RM.
icon: lock
---

# Private servers

The **Private Servers** workspace keeps server bookmarks with the account and game information needed to return to them.

## Add a server

1. Open **Private Servers**.
2. Choose **Add server**, enter a recognisable **Name**, and paste the Roblox private-server link in **URL**.
3. Choose **Add Server** and wait for resolution.
4. Review the saved bookmark's game and available server information.

RM can resolve supported share links and store the resulting server target for later launches. A saved server may also show its game icon after the icon lookup completes.

Share links can identify the experience without a place ID. RM resolves its root place before reading the invitation, using a working account rather than an expired first account.

## Launch a bookmark

Use the account picker on a saved server row to choose one or several accounts, then choose **Launch**. Each account still needs valid credentials and permission to join the destination. Launch pacing applies to multiple accounts.

Each private launch resolves a fresh UUID access code from the invitation with that account's session. Invitation codes and access codes are separate values. This also covers existing direct-link bookmarks and bookmarks whose saved access code was cleared during editing; no bookmark migration is required. If resolution fails, RM stops the launch with an error instead of substituting the invitation code for the access code.

Search or sort saved servers by name, recency or status. The row's menu offers link copying, editing and removal. Editing a bookmark does not change the underlying Roblox server. Copying a private link is an explicit clipboard action; do not share it accidentally.

## Join without saving a bookmark

In **Accounts**, enter a Place ID and paste a Roblox share link or query (for example, `?code=...&type=Server`) into **Private server link or code**. Direct private-server links and query values such as `?privateServerLinkCode=...` are also accepted, as is the direct link code by itself. Direct codes use the entered Place ID; share invitations resolve their destination. RM resolves access separately for each selected account. For details on the launch fields, see [Launch games](./).

## Check links and ownership

RM checks saved links in the background once accounts are unlocked, even while another page is open, and again every 30 minutes. Choose **Refresh status** to check now, or **Check link and ownership** in one row's menu. Badges keep their previous values while a check runs. Results are held in memory only, and are dropped when bookmarks or accounts change, when you lock the store or clear application caches, and when RM exits.

| Badge                  | Green                                       | Red                                    | Yellow                                            |
| ---------------------- | ------------------------------------------- | -------------------------------------- | ------------------------------------------------- |
| **Shield** (ownership) | At least one saved account owns the server. | None of your saved accounts owns it.   | Being checked, or it could not be fully verified. |
| **Link** (invitation)  | Roblox resolved the invitation.             | The invitation is inactive or invalid. | Being checked, or unknown.                        |

The two are independent. A working invitation can have no visible owner profile, and neither badge guarantees that a particular account may join: Roblox checks that at launch. Checking never changes a server, its permissions or its subscription.

<details>

<summary>How ownership is checked</summary>

RM compares the invitation code with the owned-server list of each working account, never game or server names. It also reads Roblox's join page and accessible-server list to find the owner's profile, using up to three accounts.

A red shield needs either a returned owner ID that is not saved in RM, or a complete owned-server check for every saved account. Without a returned owner ID, expired or unavailable accounts, failed logins, missing fields, incomplete pages and rate limits leave the result yellow.

</details>

<details>

<summary>Pacing, timeouts and rate limits</summary>

Bookmarks are checked one at a time, with a short gap between accounts, to stay within Roblox's request limits. Each bookmark's check times out after two minutes. If Roblox rate limits a lookup, RM stops asking for five minutes. A failure on one bookmark does not stop the others.

</details>

Each badge has a short label, such as **Yours** or **Link inactive**. The shield reads **Owner unknown**, **Owner check limited** or **Owner check failed** when the owner could not be found, and **Not confirmed** when the owner is known but the check did not finish. Hover over a badge for details.

## Who is playing

Each saved server shows **No players online** or a head for everyone inside, refreshed about every two minutes while Private Servers is on screen (RM stops asking when you switch pages). Click a named player to copy their username or ID, or open their Roblox profile.

Roblox identifies few players here. RM names someone only when Roblox returns them, or when one of your accounts, or a friend of the account looking, reports being in that exact server. Everyone else stays **Unknown player**; RM never works out who a stranger is from their picture. With anonymized names on, your own accounts show only as **Your account**.

| Message                                                                       | What it means                                                                                                                                     |
| ----------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Roblox did not include this server in the list it gave the accounts tried** | RM could not see the server in Roblox's list. It does not mean the server is empty. RM asks again about every ten minutes, trying other accounts. |
| **RM could not open this server link with the accounts tried**                | The invitation did not resolve. Check that at least one saved login still works, then check the link badge or replace the bookmark.               |
| **Roblox is rate limiting server lookups**                                    | RM pauses lookups for five minutes, then retries.                                                                                                 |

## Keep links private

{% hint style="warning" %}
Treat private-server links and access codes as private invitations. Do not post them in issues, screenshots, commits, or chat logs.
{% endhint %}

Expired links, revoked access, or Roblox API changes can prevent a bookmark from resolving. Remove the old bookmark and add a fresh link when the server owner changes access.
