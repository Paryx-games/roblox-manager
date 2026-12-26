---
description: Export selected account details to JSON, CSV or TXT, with password encryption.
icon: file-arrow-down
---

# Export accounts

## Choose what to export

Choose **Export accounts** on the Accounts page to open the export dialog, then select JSON, CSV or TXT, the accounts to include, and individual fields. Account names use each saved alias or username; display names and usernames are separate fields. Account age is exported in hours. Exports use original saved values even when RM's interface names are anonymized.

## Protect the file

Encryption is optional for metadata, and **AES-256-GCM** is selected to start with. **AES-256-GCM** and **AES-128-GCM** are recommended authenticated encryption options, both using Argon2id to derive a key from a separate export password. Use at least 12 characters, including a non-whitespace character, and no more than 1024 UTF-8 bytes. Then confirm it. The eye button shows or hides the password; RM does not save or recover it. **No encryption - unprotected** appears last in yellow and writes readable metadata.

Selecting **Roblox cookies (.ROBLOSECURITY)** requires a recommended method and a valid export password. RM enforces that rule in the backend as well as the popup. Cookies stay out of the interface and are encrypted before any export bytes are written. Missing credentials, changed accounts or a locked store stop the export rather than silently omitting accounts or writing an unprotected file.

## Save and open it

Choose **Export** to select a destination in the Windows save dialog. Cancelling that dialog writes nothing. Encrypted files default to `roblox-accounts.<format>.rmexport`; they are RM containers, rather than ordinary password-protected spreadsheet or text files. Use [RM Export Viewer](account-export-viewer.md) to open one with its export password. The viewer keeps cookies hidden until you reveal them. [The format and core decoder](../../developers/account-exports.md) describe the container. This is a field-selected export, not a complete account-store backup.

CSV cells that could be interpreted as formulas are prefixed with an apostrophe. New TXT exports include a format header and escape backslashes and line breaks. Treat even metadata-only exports as private when sharing them.
