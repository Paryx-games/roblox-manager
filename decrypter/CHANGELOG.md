# RM Export Viewer changelog

## v0.1.0

### Added

- Open and decrypt RM account exports in a native Windows app.
- Browse Downloads in-app or drag an export into the window.
- Keep cookies hidden until individually revealed.
- Save decrypted output only after an explicit save action.

### Changed

- Use the same versioned icon in the app window and Windows executable.
- Run decryption off the UI thread and bound the amount of file data read.
- Convert exports to the main app's JSON or CSV format when saving.
