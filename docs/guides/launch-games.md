---
description: Start Roblox games and run multiple sessions.
icon: gamepad
---

# Launch games

Launch Roblox sessions from the account list. Choose the account first, then start the game you want.

{% stepper %}
{% step %}
### Select an account

Choose the Roblox account for this session.
{% endstep %}

{% step %}
### Choose a game

Select the Roblox game you want to launch.

Enter its numeric **Place ID**. Optionally provide a **Job ID** to target a particular server. The launch controls keep Place ID and Job ID together, with **Data** and **Private server link or code** on the next row. A Job ID is a server identifier, not another Place ID.

To join a private server without saving a bookmark, paste a Roblox share link or query such as `?code=...&type=Server`, or a direct `?privateServerLinkCode=...` value, into **Private server link or code**. You can also paste the private-server link code by itself. A direct link code uses the Place ID above; a share invitation resolves its own destination. RM resolves access for each selected account before launching. For reusable bookmarks, use **Private Servers** instead.
{% endstep %}

{% step %}
### Start the session

Launch the game and wait for the Roblox client to open.

An account with confirmed invalid credentials or active moderation cannot launch. Revalidate or replace its credential if appropriate. A successful launch request still depends on the installed Roblox client starting and the destination accepting the account.
{% endstep %}
{% endstepper %}

## Find users from Accounts

**Connections** on the Accounts page takes a username or user ID, or up to ten
separated by commas (for example `builderman, 156`). RM looks them up one at a
time and lists any it could not find. Each result opens the profile from its name,
copies the username or ID when clicked, and offers **Join game**, **Friend** and
**Follow**, with **Unfollow** and **Block** in its menu.

## Join another user's game

The queued flow below requires v2.2.0 builds or later.

Open **Advanced Options > Join user** in the navigation rail, or **Join game** from an account's
Connections search result. Enter an exact username or numeric user ID, choose
one or more accounts in **Launch with**, use **All accounts** to toggle every
available account, and choose:

- **Use a server the accounts can already see:** RM checks target presence
  from each account in sequence. The first visible Place ID and Job ID is reused
  for launches from all chosen accounts. This can find friends-only presence
  when one selected account has access; Roblox still enforces access for each
  launching account, so learning the IDs does not guarantee admission.
- **Follow temporarily if the server is hidden:** RM first checks whether the
  server is already visible. If needed, it checks the existing follow
  relationship, creates a temporary follow, checks presence a few times and
  requests the launch. Roblox checks join permission while the client connects,
  so the follow stays until the launching account reports being in that server,
  or for about a minute. Existing follows are kept. Following does not guarantee
  that Roblox will expose the server or permit a join.

The dialog starts with your current account selection and queues nothing until
you choose at least one account.

Requests run in sequence using RM's existing CSRF handling and rate-limit
backoff. Terminal rate limiting stops further accounts; RM does not launch
concurrent requests to work around it. Launches also use your configured launch
delay. **Cancel remaining** stops future steps/accounts after the current
request and follow cleanup; an already submitted launch is not recalled.
**Launch requested** means Roblox was started, not that entry succeeded.

Temporary follow obligations are saved before following in encrypted
`join-follow-cleanup.dat` beside `config.json`, even with memory-only session
history. If Roblox rejects cleanup or RM closes during a request, reopen
**Join user** to review **Temporary follows need attention** and use **Retry
cleanup**. Review the relationship first: a request may have succeeded before
RM closed. Retry explicitly removes that follow. A missing/expired account must
be re-added/refreshed before retrying. Resetting the account store replaces its
key and cannot decrypt the old journal; review relationships on Roblox manually,
then use **Reset unreadable cleanup journal**. This forgets the unreadable record
and does not change any Roblox relationship.

### Launch more than one session

Use multi-instance mode when you need multiple Roblox clients at once.

Select multiple accounts in Accounts with `Ctrl`-click or `Shift`-click, then use **Bulk launch** and review the destination. Successive launches use the configured pacing. Each selected account is attempted even if another launch fails; the result reports how many started and how many failed or were blocked. Check the RM log for each account's reason code before retrying. Preset launches, private-server launches and server joins use the same launch safeguards.

## Launch status and recovery

The title bar shows the pending launch count, and **Instances** lists active launch attempts in queued, starting, or retrying phases. A started state means RM submitted the launch to Windows; it does not confirm that Roblox finished loading or joined the destination. Failed and blocked launches include a recovery hint in the Friends detail panel for a join started from that friend profile. The application log records timestamped phase changes, the account ID, request ID, and a stable reason code for each terminal failure; it does not record cookies or access codes. Find daily logs under `%APPDATA%\RM\rm.<YYYY-MM-DD>.log`. See the [FAQ](../faq.md) for application data and log locations.

### Browser links and background behaviour

When an account browser blocks an external Roblox play link, RM offers to prefill its Place ID in Accounts. It does not automatically launch the game; select an account and launch explicitly.

Closing the manager window can leave it running in the tray. Use the tray exit action to stop it. Closing the manager does not mean every Roblox client is closed; inspect them in [Instances](instances.md).

{% hint style="warning" %}
Multi-instance support depends on Roblox client behavior. Use it at your own risk.
{% endhint %}

<a href="multi-instance.md" class="button secondary" data-icon="clone">Learn about multi-instance</a>
