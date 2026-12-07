---
description: Add, organize, and use your Roblox accounts.
icon: users
---

# Manage accounts

Keep all your Roblox accounts in one organized list.

Each account shows its username, display name, avatar, status, and validation state.

Visibility settings require a working saved login. If an account is marked expired after refresh, log in to it again before loading or changing visibility; RM skips visibility requests for known expired logins. An HTTP 401 from visibility settings means Roblox rejected that request's login, while permission/challenge failures, rate limits and service outages have separate retry guidance. A visibility failure alone does not change the account's credential status. Refresh checks each login and updates its validation state; completion does not mean every checked login was accepted.

### Add an account

{% stepper %}
{% step %}
### Select **Add account**

Open Roblox Manager and select **Add account**.
{% endstep %}

{% step %}
### Choose an addition method

Use **Log in with browser** and complete the Roblox login, or explicitly paste a `.ROBLOSECURITY` cookie and validate it. **Bulk import** accepts pasted cookies, one per line or comma-separated, or a text file. The chooser and selected filename appear inside the dashed file box. Wait for the per-account results before closing the menu.
{% endstep %}

{% step %}
### Choose the account

The account appears in your list and is ready to launch.
{% endstep %}
{% endstepper %}

### Open Roblox home

RM starts Home using the installed player's native app-mode arguments and a short-lived account authentication ticket. Home launch timestamps remain available for exact instance attribution; custom arguments cannot override authentication or launch mode.

Select one or more valid accounts, then choose **Open to home screen** beside **Open browser** in the launch controls. This opens the installed Roblox app signed in as each selected account, without joining a game or requiring a Place ID. **Open browser** continues to open the Roblox website.

You can also double-click one launchable account row to open Roblox Home for that account only. The row's account controls do not trigger this shortcut.

Home launches use the same player path, launch pacing, multi-instance setting and privacy safeguards as game launches. Enable Multi-instance to keep several clients open. Home clients are tracked in Instances without a launch Place ID or Job ID.

In-app notifications report successful Home launch requests and failures, including how many accounts were requested before a bulk operation stopped. A success notification confirms the request, not that Roblox has finished loading.

### Organize your list

Use these tools to find accounts quickly:

* **Aliases** add recognizable names.
* **Groups** organize larger collections.
* **Pins** keep frequent accounts at the top.

Search and sorting help navigate larger lists. **Sort** opens **Sort by** and **Order** submenus; the order applies to every mode except **Custom**, which you arrange by dragging. Custom ordering is separate from automatic sort modes. Account details include available profile, presence, inventory and connection information; missing API data may need a refresh.

### Understand account status

Presence can show whether an account is offline, online, in-game, or in Studio.

Roblox Manager also tracks validation, cookie expiry, and moderation when available.

**Refresh accounts** checks every managed account, including unselected accounts. **Revalidate account** checks the current account. A network failure, rate limit, forbidden request or security challenge does not by itself establish that the saved credential is invalid; RM retains the previous validation state for inconclusive failures.

The invalid-credentials, locked-account or moderation notice fills the account details in place of everything else, so there are no launch actions. It offers recovery controls, and the **...** menu in its corner keeps the account actions such as **Remove account**. An account is shown as **locked** when Roblox answers the login check with a verification challenge; open its browser, complete the check, then use **Check account**. Switching accounts resets detail scrolling and uses a short transition, disabled when reduced motion is requested.

### Replace credentials without losing organisation

Leave the existing account in the list. Use **Replace account credential**, or **Add account** and sign in to that same Roblox account again. A duplicate warning identifies the existing account; replacement preserves its alias, group, pin and position while saving the updated credential to the encrypted store.

Removing the account first is different: re-adding it creates a new entry and does not restore the removed organisation metadata.

### Log in and copy a cookie

Open the selected account's three-dot menu and choose **Log in as account** to open an isolated Roblox browser window using its saved login. **Copy login cookie** is a separate, explicit action that writes the credential directly to the Windows clipboard; RM does not return the cookie to the interface. Treat the clipboard value as a password, avoid pasting it into messages or logs, and clear the clipboard when finished.

### Primary account

Open an account's menu and choose **Set as primary account**. Presets, Private Servers and the join dialog then start with it whenever you have not chosen anything else, and you can still untick it or pick others. The selection shared between pages (including **Join server as** on Instances) starts with it when RM first loads your accounts; if you clear that selection later, the Instances picker stays empty. A disabled primary account is never used as a default. A star marks it in the account list. Choose **Remove as primary account** to clear it.

## Disable an account

Choose **Disable account** in its menu to keep it in RM without using it to play. A disabled account cannot be launched, opened to the Roblox home screen or used to open a browser. This also applies to presets, private servers, joining users or friends, startup launch and automatic relaunch. Everything else, such as checking the account, groups, friends, inventories and copying details, still works. Clients that are already running stay open. On the account's page the launch box is greyed out and marked as disabled. Choose **Enable account** in its menu (the **...** button at the top right) to undo it.

Versions of RM from before this option ignore it, and saving accounts with one of them removes it.

## Sign out sessions

Open the account's menu on **Accounts**.

- **Sign out other sessions** signs out browsers, phones and other devices. RM stays signed in when Roblox issues a new login or the saved login still works. If the saved login no longer works, the account is marked as needing a new login. If RM cannot tell (for example Roblox is unavailable, or its answer did not arrive in time), it says so and keeps the login. Roblox may still have signed out the sessions, so refresh the account to check it before you try again.
- **Sign out everywhere** also signs RM out. The account stays in your list, marked as needing a new login; add it again to keep using it. If Roblox refuses or does not answer RM's own logout, RM keeps its newest login but does not call it working, and asks you to refresh the account to check it.

Both ask you to confirm, and running Roblox clients on the account may be disconnected. Closing RM while a sign-out is running waits for it to finish saving, for up to a minute, so the account is not left with a login Roblox has already replaced. If Roblox asks for verification, use **Log in as account** and sign out from Roblox's security settings. **Log in as account** is not available while an account is disabled, so enable it from its menu first, and disable it again afterwards if you want.

### Select multiple accounts

Use `Ctrl`-click to add or remove individual accounts, or `Shift`-click for a range. Press `Ctrl`+`A` to select every account in the list; accounts hidden by the search or tag filter are not included. Use **Clear selection** to start over. Multi-account pickers in other workspaces offer **All accounts** for eligible accounts.

With several accounts selected, the page lists each one with its status and tells you how many can launch. **Launch**, **Open to home screen** and **Open browsers** act on the accounts that can, and skip any that are disabled, have an expired login or are restricted, saying how many it left out. Open browsers skips only disabled accounts. The **...** menu beside **Clear selection** can pin, unpin, disable, enable or remove all selected accounts at once; removing asks you to confirm.

### Account tags

Tags appear as small chips with colored signposts on account rows. Click an account's chip to check or uncheck its tags directly. The chip beside the profile name shows the tag's name, a count for several tags, or **Add tag**. Account rows show up to three signs, followed by **+N** for any additional tags. Hover over a chip to see all names. Untagged accounts reveal the tag control on hover or keyboard focus.

Choose **Manage tags** (or **Create a tag**) from a tag menu to create or edit a name and color, using the same color controls as groups. Names are unique without regard to case, limited to 40 characters, and you can keep up to 128 tags. Renaming or recoloring preserves assignments and preset references; deleting a tag removes it from every account, and presets using it must be edited before launching. Existing tags without a saved color start with a neutral color.

Account menus, and the account lists in Inventories and Asset Manager, follow the order of the Accounts list: saved group order with ungrouped accounts last, and the sort chosen under **Sort** inside each group. Menus label each group; **Show group names** at the bottom of a menu turns the labels off.

Account menus in other workspaces and dialogs show each account's tags, and tint accounts that have exactly one. Hover over an option to see the tag names. Tags cannot be edited from these menus.

The tag button beside **Sort** filters the sidebar. Its menu can match any selected tag or **Match all selected tags**. **Select matching accounts** replaces the current selection with visible matches for batch actions. **Show all accounts** clears the filter.

With several accounts selected, the profile tag menu shows shared tags and marks partially assigned tags as **Some selected**. Checking a partial tag applies it to every selected account. Unchecking a shared tag removes it from the selection while preserving other assignments. Tag edits never change account groups.

Tags are saved with the encrypted account store and retained during credential replacement. Existing stores load with no tags. Older RM versions ignore tag fields and can discard them if they save the store, so retain a backup before downgrading.

### Change Roblox account settings

Drag the six-dot handle on Launch, Roblox settings, Connections, Inventory, or Account details to rearrange these sections. With a handle focused, **Alt + Up/Down** moves the section using the keyboard. The layout saves automatically on this installation and applies to every account and multi-account selection. Account identity and recovery warnings stay at the top.

The **Roblox Settings** section changes display names and online/in-game visibility on Roblox. It is separate from local RM preferences. For validation, per-account restrictions, batch results and recovery, see [Roblox account settings](roblox-account-settings.md).

### Session history

Open **Advanced Options > Session history** in the navigation rail to review observed activity across workspaces. See [Session history](session-history.md) for retention, export, clearing and migration details. This feature requires v2.2.0 builds or later.

### Export account information

Choose **Export accounts** to open **Export to**, then select JSON, CSV or TXT, the accounts to include, and individual fields. Account names use each saved alias or username; display names and usernames are separate fields. Account age is exported in hours. Exports use original saved values even when RM's interface names are anonymized.

Encryption is optional for metadata. **AES-256-GCM** and **AES-128-GCM** are recommended authenticated encryption options, both using Argon2id to derive a key from a separate export password. Use at least 12 characters, including a non-whitespace character, and no more than 1024 UTF-8 bytes. Then confirm it. The eye button shows or hides the password; RM does not save or recover it. **No encryption - unprotected** appears last in yellow and writes readable metadata.

Selecting **Roblox cookies (.ROBLOSECURITY)** requires a recommended method and a valid export password. RM enforces that rule in the backend as well as the popup. Cookies stay out of the interface and are encrypted before any export bytes are written. Missing credentials, changed accounts or a locked store stop the export rather than silently omitting accounts or writing an unprotected file.

Choose **Export** to select a destination in the Windows save dialog. Cancelling that dialog writes nothing. Encrypted files default to `roblox-accounts.<format>.rmexport`; they are RM containers, rather than ordinary password-protected spreadsheet or text files. Use [RM Export Viewer](account-export-viewer.md) to open one with its export password. The viewer keeps cookies hidden until you reveal them. [The format and core decoder](../developers/account-exports.md) describe the container. This is a field-selected export, not a complete account-store backup.

CSV cells that could be interpreted as formulas are prefixed with an apostrophe. New TXT exports include a format header and escape backslashes and line breaks. Treat even metadata-only exports as private when sharing them.

### Remove an account

Remove an account when you no longer want Roblox Manager to manage it.

{% hint style="warning" %}
Removing an account deletes it from Roblox Manager's active stored account list, including its organisation metadata. It does not revoke that Roblox session or close a running client. Encrypted backups or recovery files may still contain earlier store contents.
{% endhint %}

### Keep your account secure

Your `.ROBLOSECURITY` cookie acts like a password. Never share or publish it.

<a href="../security/privacy-and-security.md" class="button secondary" data-icon="shield-halved">Read privacy and security guidance</a>
