---
description: >-
  Open an encrypted RM account export locally and reveal cookies only when
  needed.
icon: file-export
---

# Open an account export

RM Export Viewer is a small Windows app for opening password-protected `.rmexport` files. It decrypts the file on your device and displays the selected account fields in the app. It does not send the export or password to a server.

Download **RM Export Viewer** from the [latest RM release](https://github.com/Paryx-games/roblox-manager/releases/latest). Each RM release includes the portable viewer executable alongside the RM downloads. The viewer has its own version, shown in the window title.

## Decrypt an export

1. Open RM Export Viewer and choose **Browse Downloads**, press **Ctrl+O**, or drag an `.rmexport` file into the window.
2. In the in-app browser, open a folder and choose the export. Downloads is the starting folder. Use the Up and Down arrow keys to select an entry, then press Enter or Space to open it.
3. Enter the password used when the export was created and choose **Decrypt export**.
4. Choose **Reveal cookie** beside an account only when you need to see that cookie. Choose **Hide cookie** to conceal it again.
5. To save a regular file, choose JSON or CSV, choose **Save decrypted file**, enter a file name, then browse to a folder and save it. Use **Choose a drive** to save to a folder on another drive.

CSV exports can contain apostrophes added for spreadsheet safety. The viewer keeps those prefixes when saving as JSON because it cannot tell them apart from original apostrophes. Older TXT exports cannot distinguish literal `\n` or `\r` from line breaks. The viewer leaves those sequences as written. For exact values, export JSON or use a new TXT export.

Cookies remain hidden by default. The viewer does not copy them to the clipboard. Saving creates a readable JSON or CSV file that anyone with access to it can open, so protect or delete it when you have finished.

If decryption fails, check that you selected the correct file and entered the export password exactly. RM cannot recover that password. The viewer only opens encrypted RM exports; it does not open or change RM's live `accounts.dat` store.

For the container and encryption details, see [Account export format](../../developers/account-exports.md).
