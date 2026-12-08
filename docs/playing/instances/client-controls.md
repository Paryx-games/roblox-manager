---
description: >-
  Save shared FPS, graphics, fullscreen and audio preferences for future Roblox
  launches.
icon: sliders
---

# Client controls

Open **Instances** and use the **Launch** tab in the sidebar. These are shared defaults for future RM launches, not settings for running clients or single accounts. The info button beside a control explains it.

## Save launch overrides

1. Turn on **Apply on launch**.
2. Leave **Only RM launches** on to have RM put your own Roblox settings back once the launched client is in game. This option appears when **Apply on launch** is on and defaults to on, including for existing RM preferences. Turn it off to keep the overrides in Roblox's settings.
3. Choose the desired values below.
4. Choose **Save**. Saving is unavailable when nothing has changed or a request is pending.
5. Launch new clients through RM to use the saved settings.

| Control          | Available values            |
| ---------------- | --------------------------- |
| FPS limit        | 30, 60, 120, 144 or 240 FPS |
| Graphics quality | 1–10                        |
| Fullscreen       | On or off                   |
| Muted audio      | On or off                   |

Saving does not update clients already running. An FPS limit is a target ceiling, not a promise that your hardware will achieve that frame rate.

## Disable overrides

Turn off **Apply on launch** and save. RM stops applying these overrides and does not change a running client's settings. Values held by **Only RM launches** are still restored once Roblox closes. Overrides written with that option off stay until you change them in Roblox.

These preferences are stored separately from account credentials in `client-launch-settings.json` beside RM's configuration. The Roblox player reads only its normal `GlobalBasicSettings_13.xml`, so RM writes the overrides into that file before each launch.

With **Only RM launches** on, RM first saves your values for the properties it changes to `roblox-settings-restore.json` beside its configuration. It watches the Roblox player log for the launched client and restores your values as soon as that client is in a game. Roblox saves its settings again when it closes, so RM puts your values back whenever that happens and removes its saved copy about 15 seconds after the last game client closes.

If a client is not confirmed in game within two minutes, or closes without joining, RM stops waiting and restores. If RM is closed or crashes while Roblox is running, it finishes restoring the next time it runs. Other settings you change in Roblox are kept.

* Until the launched client is in a game, website and Roblox app launches also pick up the overrides.
* While RM keeps its saved copy, changes to the FPS limit, graphics quality, fullscreen or volume are replaced by your saved values.
* With **Muted audio** off, RM keeps the volume you had.

With **Only RM launches** off, the overrides stay in Roblox's settings and website and standalone app launches inherit them. Switching back to **Only RM launches** does not undo values written that way. Custom arguments cannot override RM's settings-file selection with `-g` or `--globalBasicSettingsPath`.

If Roblox's XML has the Windows read-only attribute, RM temporarily clears it for the atomic update and restores it afterward, including when the write fails. The usual `.bak` backup is retained. RM does not change Windows access-control lists or bypass locks held by another program; those failures stop a launch, and a restore is retried. RM records applying, joining and restoring in its log at INFO level, without settings values, log contents or launch details.

After saving the new option, older RM versions cannot read these launch preferences because they reject unknown fields. Their **Reset launch settings** action restores compatible defaults. Account credentials are unaffected.

## Retry a failure

If the controls cannot load, use **Retry**. **Reset launch settings** restores RM's launch preferences to their defaults; it is not an account-store reset. If applying preferences fails before launch, correct the reported Roblox settings/file problem before retrying.

For window tiling, launch pacing and custom arguments/FastFlags, see [Settings](../../settings-and-security/settings.md). For process attribution and closing clients, see [Running instances](./).
