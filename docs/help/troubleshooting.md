---
description: >-
  Fix launch failures, login problems and interface issues, and collect details
  for a bug report.
icon: screwdriver-wrench
---

# Troubleshooting

## Launching

### A second Roblox client will not open or closes at once

If a second client does not open or closes right away:

1. Verify that **Enable multi-instance** is on in **Settings** and that you chose **Save**.
2. Make sure you launch each instance through Roblox Manager rather than opening Roblox directly from a browser or desktop shortcut.
3. Ensure both Roblox Manager and Roblox are running under the same Windows privilege level (do not run one as Administrator and the other as a standard user).
4. Restart Roblox Manager and close any lingering `RobloxPlayerBeta.exe` processes in Windows Task Manager.

### Launch reason codes

Failed and blocked launches record a reason code in the log.

| Reason code                                                                   | Meaning                                                                                           | Try                                                                                                 |
| ----------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------- |
| `invalid_account_or_target`                                                   | No usable account or destination was given.                                                       | Choose a valid account and a Place ID.                                                              |
| `invalid_launch_input`                                                        | A launch field contains something RM will not pass on.                                            | Re-enter the Place ID, Job ID and launch data.                                                      |
| `invalid_batch_size`                                                          | Too few or too many accounts for one request.                                                     | Change the selection.                                                                               |
| `account_missing`                                                             | The account is no longer in the store.                                                            | Add it again.                                                                                       |
| `account_restricted_or_expired`                                               | The saved login expired or the account is restricted.                                             | Open the account and use its recovery actions.                                                      |
| `account_credential_unavailable`                                              | The saved login could not be read.                                                                | Unlock the store, or replace the login.                                                             |
| `multi_instance_disabled`                                                     | Multi-instance was turned off while the launch waited.                                            | Enable it and retry.                                                                                |
| `multi_instance_setup_failed`                                                 | RM could not take Roblox's singleton objects, usually because another program owns them.          | Close other Roblox clients and multi-instance tools. If it continues, check the log and restart RM. |
| `startup_settings_changed`                                                    | Startup launch was turned off or changed.                                                         | Review Settings under Launching.                                                                    |
| `player_executable_missing`                                                   | `RobloxPlayerBeta.exe` was not found.                                                             | Reinstall Roblox, or set the player path in Settings.                                               |
| `custom_arguments_invalid`                                                    | A custom argument is reserved or badly quoted.                                                    | Fix the custom arguments.                                                                           |
| `fast_flags_failed`                                                           | FastFlags could not be written.                                                                   | Check the flags and the existing `ClientAppSettings.json`.                                          |
| `privacy_cleanup_failed`                                                      | Cleanup before launch did not finish.                                                             | Close Roblox, then retry.                                                                           |
| `mac_rotation_blocked`                                                        | Roblox was running, so the MAC address was not rotated.                                           | Close Roblox and retry.                                                                             |
| `mac_rotation_failed`                                                         | Rotation failed or elevation was cancelled.                                                       | Retry, or disable rotation.                                                                         |
| `launch_cancelled`                                                            | The account changed or RM was closing.                                                            | Launch again.                                                                                       |
| `private_server_access_failed`                                                | The private-server invitation did not resolve for this account.                                   | Check the link and the account's permission.                                                        |
| `roblox_auth_rejected`                                                        | Roblox rejected the launch request.                                                               | Check the account, and complete any challenge in its browser.                                       |
| `roblox_rate_limited`                                                         | Roblox is limiting requests.                                                                      | Wait, and consider a longer launch delay.                                                           |
| `roblox_connection_failed`                                                    | Roblox could not be reached.                                                                      | Check your connection and retry.                                                                    |
| `roblox_request_failed`                                                       | A Roblox request failed before launch.                                                            | Retry later.                                                                                        |
| `process_launch_failed`                                                       | Windows could not start the client.                                                               | Check the Roblox installation.                                                                      |
| `launch_queue_failed`, `launch_preflight_failed`, `launch_preparation_failed` | The launch stopped at that stage for another reason. A disabled account is refused before launch. | Read the message RM showed and the log line.                                                        |

## Accounts and login

### Browser login does not open

The Tauri interface and login window require **Microsoft Edge WebView2 Runtime**. The installer can set it up when missing, with an internet connection; the direct executable cannot bootstrap it. Retry with the current build and review scrubbed logs if login fails. A closed or failed login flow is not evidence that a credential was saved: confirm the account appears in the list.

### An account shows as expired or locked

Use **Check account** in its menu. A network error, rate limit or challenge alone does not mean the login is invalid. If Roblox asks for verification, open the account's browser, complete it and check again. To repair an expired login without losing organisation, see [Replace credentials](../accounts/manage-accounts.md#replace-credentials-without-losing-organisation).

### An account cannot be launched or opened in a browser

Check whether it is disabled. Choose **Enable account** in its menu. See [Disable an account](../accounts/manage-accounts.md#disable-an-account).

## Interface

### The window is black or blank

Close RM including its tray process, then try the current build. For a local development executable, keep Vite running with `pnpm --dir ram_ui tauri dev`, or build a standalone executable with `pnpm --dir ram_ui build:debug`. A dev build expecting a server is not an independent application bundle.

The current app has isolated interface profiles and WebView2 recovery handling. If the problem persists, try reinstalling with **Reset interface browser data**, which keeps encrypted accounts/settings/presets. Check WebView2 Runtime and collect scrubbed startup logs. Do not delete `accounts.dat`, use start-over or delete Credential Manager keys to fix a rendering problem.

### An Instances action is disabled

Individual **Close** requires an exact process match. Inferred and unmatched clients cannot be killed individually. Join server needs an identified account, valid selected launch accounts and usable destination details. See [Running instances](../playing/instances/).

### Inventories or Asset Manager is missing

In **Settings > App and data > Visible pages**, enable **Show Inventories** and/or **Show Asset Manager**, then save. Each workspace has its own switch; Settings stays accessible. See [Settings](../settings-and-security/settings.md#visible-pages).

## Logs and bug reports

Daily logs are in `%APPDATA%\RM`, named `rm.<YYYY-MM-DD>.log`. **Settings > Info > Copy info** copies version and system details without account names, credentials or file paths.

Include the version/build type, Windows version, steps to reproduce, whether it is the main interface or login window, and a small relevant extract of scrubbed diagnostics. Check the extract yourself before sharing. Never attach account stores, credentials, webhook URLs, private-server access codes or entire browser profiles.

<a href="https://github.com/Paryx-games/roblox-manager/issues" class="button primary" data-icon="bug">Open an issue</a>

{% hint style="warning" %}
Report security vulnerabilities [privately](https://github.com/Paryx-games/roblox-manager/security/advisories/new), never in a public issue.
{% endhint %}
