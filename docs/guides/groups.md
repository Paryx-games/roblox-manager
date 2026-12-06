---
description: Find Roblox groups and manage selected-account memberships.
icon: users
---

# Groups

The **Groups** tab lets you inspect public Roblox groups and, when an account is selected, review or change that account's membership.

## Find a group

1. Open **Groups**.
2. Search by group name and choose a result, or use the group-ID lookup.
3. Open the result to load its icon, title, description, owner, verification state, member count and available public details.

An open group has three tabs. **About** holds the description and your selected accounts' membership. **Announcements** and **Forums** need an account with a working login, because Roblox only shows them to signed-in users. On those two tabs, the **Account** picker beside the tabs (on its own row when the window is narrow) chooses which one RM reads with; it starts on your first selected account, or your first working account if none is selected. **Refresh**, at the top right of the group, reloads whatever the open tab is showing. With a forum post open, it reloads the post and its replies without closing it; a post that has moved past the first page of its category keeps the text you already have. What you can see depends on that account's permissions in the group.

## Read announcements

Announcements show the author and their role, the date, the formatted text, any attached image and the reaction counts. A highlighted reaction is one the viewing account has added. Use **Load older announcements** for earlier ones.

## Read the forums

1. Open **Forums** and choose a category. Pinned posts come first.
2. Select a post to read it with its replies. **Back to posts** returns to the list.
3. Use **Load more posts**, **Load more replies** or **Show more replies** to continue.

Announcements and forums are read-only: RM does not post, reply or react. Links in posts are shown as text, with the address in a tooltip, and are not opened by RM.

If a page cannot be loaded, RM says why (for example missing permission, an expired login, a verification challenge or a rate limit) and offers **Try again**. When Roblox refuses a request without saying why, the login may be at fault as well as the account's access, so check the account on the Accounts page too. If only an image or reaction artwork cannot be loaded, the post still shows, with a placeholder or the reaction name instead, and **Refresh** tries the image again. These features use the same undocumented Roblox endpoints as the Roblox website, so a change on Roblox's side can affect them.

## Review selected accounts

Select accounts in the sidebar before opening the group membership area. RM shows each selected account's role and current membership state.

Refresh the loaded group if membership changed elsewhere. Unavailable data is shown as an error or unavailable state; it should not be interpreted as a confirmed absence of membership.

## Join or leave

Use the membership action for the loaded group. RM sends the request through each account's authenticated session and reports results separately. Accounts already in the requested state are skipped.

{% hint style="warning" %}
Roblox may require an interactive security challenge for membership changes. Complete the challenge on the linked Roblox group page, then retry the action.
{% endhint %}

Group data and membership actions depend on Roblox endpoints and account permissions. A Roblox API change can affect this tab without an RM update.

This workspace does not imply support for every group endpoint listed in the contributor API reference. Group payouts, rank administration and other administrative actions are not documented capabilities of this page.
