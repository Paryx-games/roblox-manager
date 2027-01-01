---
description: Launch a game or the Roblox home screen for one account or several.
icon: gamepad
---

# Launch games

Pick one or more accounts on **Accounts**, then use the launch controls.

## Launch a game

{% stepper %}
{% step %}
### Select an account

Choose the Roblox account for this session.
{% endstep %}

{% step %}
### Choose a game

Select the Roblox game you want to launch.

Enter its numeric **Place ID**, or use **Choose a game** to fill it from a recent game or a preset. Recent games come from Session history. Optionally provide a **Job ID** to target a particular server. **Job ID**, **Data** and **Private server link or code** are under **More launch options**, which stays open while any of them is filled in. A Job ID is a server identifier, not another Place ID.

To join a private server without saving a bookmark, paste a Roblox share link or query such as `?code=...&type=Server`, or a direct `?privateServerLinkCode=...` value, into **Private server link or code**. You can also paste the private-server link code by itself. A direct link code uses the Place ID above; a share invitation resolves its own destination. RM resolves access for each selected account before launching. For reusable bookmarks, use **Private Servers** instead.
{% endstep %}

{% step %}
### Start the session

Launch the game and wait for the Roblox client to open.

An account with confirmed invalid credentials or active moderation cannot launch. Check the account or update its login if appropriate. A successful launch request still depends on the installed Roblox client starting and the destination accepting the account.
{% endstep %}
{% endstepper %}

## Open Roblox home

RM starts Home using the installed player's native app-mode arguments and a short-lived account authentication ticket. Home launch timestamps remain available for exact instance attribution; custom arguments cannot override authentication or launch mode.

Select one or more valid accounts, then choose **Open to home screen** beside **Open browser** in the launch controls. This opens the installed Roblox app signed in as each selected account, without joining a game or requiring a Place ID. **Open browser** continues to open the Roblox website.

You can also double-click one launchable account row to open Roblox Home for that account only. The row's account controls do not trigger this shortcut.

Home launches use the same player path, launch pacing, multi-instance setting and privacy safeguards as game launches. Enable Multi-instance to keep several clients open. Home clients are tracked in Instances without a launch Place ID or Job ID.

In-app notifications report successful Home launch requests and failures, including how many accounts were requested before a bulk operation stopped. A success notification confirms the request, not that Roblox has finished loading.

## Launch several accounts

Use multi-instance mode when you need multiple Roblox clients at once.

Select multiple accounts in Accounts with `Ctrl`-click or `Shift`-click, then check the destination fields and choose **Launch (N accounts)**. Accounts that are disabled, expired or restricted are skipped and reported. Successive launches use the configured pacing. Each remaining account is attempted even if another launch fails; the result reports how many started and how many failed or were blocked. Check the RM log for each account's reason code before retrying. Preset launches, private-server launches and server joins use the same launch safeguards.

See [Multi-instance](../multi-instance.md) before keeping more than one client open.

## Find another player

**Connections** on the Accounts page takes a username or user ID, or up to ten separated by commas (for example `builderman, 156`). RM looks them up one at a time and lists any it could not find. Each result opens the profile from its name, copies the username or ID when clicked, and offers **Join game**, **Friend** and **Follow**, with **Unfollow** and **Block** in its menu.

To follow a specific player into their server, see [Join a user](join-user.md).

## Launch status and recovery

The title bar shows the pending launch count, and **Instances** lists active launch attempts in queued, starting, or retrying phases. A started state means RM submitted the launch to Windows; it does not confirm that Roblox finished loading or joined the destination. Failed and blocked launches include a recovery hint in the Friends detail panel for a join started from that friend profile. The application log records timestamped phase changes, the account ID, request ID, and a stable reason code for each terminal failure; it does not record cookies or access codes. Find daily logs under `%APPDATA%\RM\rm.<YYYY-MM-DD>.log`. See the [FAQ](../../help/faq.md) for application data and log locations.

If a launch fails, [Troubleshooting](../../help/troubleshooting.md#launch-reason-codes) explains each reason code.

## Browser links and background behaviour

When an account browser blocks an external Roblox play link, RM offers to prefill its Place ID in Accounts. It does not automatically launch the game; select an account and launch explicitly.

Closing the manager window can leave it running in the tray. Use the tray exit action to stop it. Closing the manager does not mean every Roblox client is closed; inspect them in [Instances](../instances/).

{% hint style="warning" %}
Multi-instance support depends on Roblox client behavior. Use it at your own risk.
{% endhint %}
