---
description: >-
  Add accounts, read their status, repair logins and control which ones can
  play.
icon: users
---

# Manage accounts

The **Accounts** page lists every account RM manages, with its avatar, names, presence and login state. Select an account to see its launch controls, Roblox settings, connections, inventory and details.

## Add an account

{% stepper %}
{% step %}
### Select **Add account**

Open Roblox Manager and select **Add account**.
{% endstep %}

{% step %}
### Choose an addition method

Use **Log in with browser** and complete the Roblox login, or explicitly paste a `.ROBLOSECURITY` cookie and validate it. A cookie works like a password, so only paste cookies from your own accounts. Open **Import several accounts** to import in bulk. It accepts pasted cookies, one per line or comma-separated, or a text file. The chooser and selected filename appear inside the dashed file box. Imported cookies are hidden unless you choose **Show cookies**. Wait for the per-account results before closing the menu.
{% endstep %}

{% step %}
### Choose the account

The account appears in your list and is ready to launch.
{% endstep %}
{% endstepper %}

## Understand account status

Presence can show whether an account is offline, online, in-game, or in Studio.

Roblox Manager also tracks validation, cookie expiry, and moderation when available.

**Refresh accounts** checks every managed account, including unselected accounts. **Check account** in an account's menu checks that one. A network failure, rate limit, forbidden request or security challenge does not by itself establish that the saved credential is invalid; RM retains the previous validation state for inconclusive failures.

The invalid-credentials, locked-account or moderation notice fills the account details below the profile card, so there are no launch actions. It offers recovery controls, and the profile card's **...** menu keeps the account actions such as **Remove account**. An account is shown as **locked** when Roblox answers the login check with a verification challenge; open its browser, complete the check, then use **Check account**. Switching accounts resets detail scrolling and uses a short transition, disabled when reduced motion is requested.

Refresh checks each login and updates its validation state; completion does not mean every checked login was accepted.

## Replace credentials without losing organisation

Leave the existing account in the list. Use **Update account login** on its warning notice, or **Add account** and sign in to that same Roblox account again. A duplicate warning identifies the existing account; replacement preserves its alias, group, pin and position while saving the updated credential to the encrypted store.

Removing the account first is different: re-adding it creates a new entry and does not restore the removed organisation metadata.

## Choose a primary account

Open an account's menu and choose **Set as primary account**. Presets, Private Servers and the join dialog then start with it whenever you have not chosen anything else, and you can still untick it or pick others. The selection shared between pages (including **Join server as** on Instances) starts with it when RM first loads your accounts; if you clear that selection later, the Instances picker stays empty. A disabled primary account is never used as a default. A star marks it in the account list. Choose **Remove as primary account** to clear it.

## Disable an account

Choose **Disable account** in its menu to keep it in RM without using it to play. A disabled account cannot be launched, opened to the Roblox home screen or used to open a browser. This also applies to presets, private servers, joining users or friends, startup launch and automatic relaunch. Everything else, such as checking the account, groups, friends, inventories and copying details, still works. Clients that are already running stay open. On the account's page the launch box is greyed out and marked as disabled. Choose **Enable account** in its menu (the **...** button at the top right) to undo it.

Versions of RM from before this option ignore it, and saving accounts with one of them removes it.

## Rearrange the account page

Drag the six-dot handle on **Launch**, **Roblox settings**, **Connections**, **Inventory** or **Account details** to reorder those sections. With a handle focused, **Alt + Up/Down** moves it from the keyboard. The layout saves on this installation and applies to every account and multi-account selection. Account identity and recovery warnings stay at the top.

## Remove an account

Remove an account when you no longer want Roblox Manager to manage it.

{% hint style="warning" %}
Removing an account deletes it from Roblox Manager's active stored account list, including its organisation metadata. It does not revoke that Roblox session or close a running client. Encrypted backups or recovery files may still contain earlier store contents.
{% endhint %}

## Related guides

* [Organize and tag accounts](organise-accounts.md)
* [Browsers, cookies and sign-out](account-sessions.md)
* [Export accounts](export-accounts/)
* [Roblox account settings](roblox-account-settings.md)
* [Session history](../playing/session-history.md)
