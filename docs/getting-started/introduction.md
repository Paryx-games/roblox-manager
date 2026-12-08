---
description: >-
  The ideas behind Roblox Manager: accounts, the encrypted store, workspaces and
  clients.
icon: circle-info
---

# How Roblox Manager works

## Accounts and the store

Each account you add is a saved Roblox login plus your own organisation: alias, group, tags and pin. They live in an encrypted **account store** on your PC. By default it unlocks with your Windows user; you can use a master password instead. See [Privacy and security](../settings-and-security/privacy-and-security.md).

## Workspaces

The rail on the left switches between workspaces. Some can be hidden in [Settings](../settings-and-security/settings.md#visible-pages).

| Workspace                                                     | Use it to                                                         |
| ------------------------------------------------------------- | ----------------------------------------------------------------- |
| [Accounts](../accounts/manage-accounts.md)                    | Add, organize and launch accounts.                                |
| [Instances](../playing/instances/)                            | See and control running Roblox clients.                           |
| [Groups](../social-and-creator-tools/groups.md)               | Look up groups, manage membership, read announcements and forums. |
| [Friends](../social-and-creator-tools/friends.md)             | Browse an account's friends and join them.                        |
| [Private Servers](../playing/launch-games/private-servers.md) | Save server links and see who is playing.                         |
| [Presets](../playing/launch-games/launch-presets.md)          | Save destinations for repeat launches.                            |
| [Inventories](../social-and-creator-tools/inventories.md)     | Compare owned items across accounts.                              |
| [Asset Manager](../social-and-creator-tools/asset-manager.md) | Upload developer assets and track them.                           |
| [Settings](../settings-and-security/settings.md)              | Change how RM launches, stores and notifies.                      |

The **Advanced Options** button above Settings opens [Session history](../playing/session-history.md) and [Join a user](../playing/launch-games/join-user.md), and offers updates when one is available.

## Clients

A **client** is a running Roblox window. RM marks the clients it launches so it can match each one to its account exactly. Clients started elsewhere may show as inferred or unmatched, which limits what RM will do to them. [Multi-instance](../playing/multi-instance.md) lets several run at once.

## Background behaviour

Closing the window can leave RM running in the tray, where background checks, notifications and auto-relaunch continue. Use the tray's exit action to quit. Quitting RM does not close Roblox.

## Platform support

RM supports **Windows 10 and 11, 64-bit**, and needs the **Microsoft WebView2 Runtime**. macOS and Linux are not supported. Not every installer and runtime combination has been tested by hand; check the release notes for testing limitations.
