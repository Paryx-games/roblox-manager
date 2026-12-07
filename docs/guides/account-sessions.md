---
description: "Open Roblox in a browser as an account, copy its login cookie, and sign out other sessions."
icon: key
---

# Browsers, cookies and sign-out

Unless it says otherwise, everything here is in the three-dot menu of the selected account on **Accounts**.

## Log in as an account, or copy its cookie

Open the selected account's three-dot menu and choose **Log in as account** to open an isolated Roblox browser window using its saved login. **Copy login cookie** is a separate, explicit action that writes the credential directly to the Windows clipboard; RM does not return the cookie to the interface. Treat the clipboard value as a password, avoid pasting it into messages or logs, and clear the clipboard when finished.

{% hint style="danger" %}
Anyone with a `.ROBLOSECURITY` cookie can use that account. Never share it.
{% endhint %}

## Sign out sessions

- **Sign out other sessions** signs out browsers, phones and other devices. RM stays signed in when Roblox issues a new login or the saved login still works. If the saved login no longer works, the account is marked as needing a new login. If RM cannot tell (for example Roblox is unavailable, or its answer did not arrive in time), it says so and keeps the login. Roblox may still have signed out the sessions, so refresh the account to check it before you try again.
- **Sign out everywhere** also signs RM out. The account stays in your list, marked as needing a new login; add it again to keep using it. If Roblox refuses or does not answer RM's own logout, RM keeps its newest login but does not call it working, and asks you to refresh the account to check it.

Both ask you to confirm, and running Roblox clients on the account may be disconnected. Closing RM while a sign-out is running waits for it to finish saving, for up to a minute, so the account is not left with a login Roblox has already replaced. If Roblox asks for verification, use **Log in as account** and sign out from Roblox's security settings. **Log in as account** is not available while an account is disabled, so enable it from its menu first, and disable it again afterwards if you want.

## Check whether a login still works

Choose **Check account** in the menu to validate one saved login, or **Refresh accounts** in the Accounts page toolbar to check all of them. See [Understand account status](manage-accounts.md#understand-account-status).
