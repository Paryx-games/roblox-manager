---
description: "Send your accounts into the server another player is in."
icon: user-plus
---

# Join a user

## Start a join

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

## While it runs

Requests run in sequence using RM's existing CSRF handling and rate-limit
backoff. Terminal rate limiting stops further accounts; RM does not launch
concurrent requests to work around it. Launches also use your configured launch
delay. **Cancel remaining** stops future steps/accounts after the current
request and follow cleanup; an already submitted launch is not recalled.
**Launch requested** means Roblox was started, not that entry succeeded.

## Temporary follows that need attention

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
