# RM Export Viewer changelog

## v0.1.0

### Added

- Open and decrypt RM account exports in a native Windows app.
- Browse Downloads in-app with Ctrl+O or drag an export into the window.
- Keep cookies hidden until individually revealed.
- Save decrypted output only after an explicit save action, with a drive selector and safe file replacement.

### Changed

- Use the same versioned icon in the app window and Windows executable.
- Run decryption off the UI thread and bound the amount of file data read.
- Convert exports to JSON or CSV when saving. Show when legacy TXT escapes or CSV spreadsheet prefixes are ambiguous.
