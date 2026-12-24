# Security and Permissions

## Execution boundary

Actions run locally only after an explicit user Run click or an enabled registered global shortcut. Imported content is static JSON data, never an executable script, and arbitrary shell command execution is not supported. Every macro is validated against action count (`<= 64`), text size (`<= 4096` bytes), single delay (`<= 30,000` ms), total delay (`<= 120,000` ms), and supported action kinds before saving or execution.

## Permissions

- **macOS**: Global input injection and window positioning require Accessibility permission (`AXIsProcessTrusted()`); low-level keyboard listening uses `CGPreflightListenEventAccess()`. The UI reports live backend state (never faking granted status), explains why each permission is needed, and offers direct **Grant Access / Open System Settings** and **Recheck** actions.
- **Windows**: `SendInput` and `SetWindowPos` are subject to Windows UIPI elevation boundaries; failures return actionable step-indexed errors.

## Library files and community

Imports are capped at `1 MB`, inspected via `inspect_import_file` before any file write or shortcut registration, and saved as `source: "imported"`. Malformed JSON files on disk or in imports are preserved untouched and surfaced as actionable errors rather than silently overwritten.

## Updates and notifications

Updates are downloaded from this project's GitHub releases over HTTPS and installed only with a valid signature. Notifications carry the macro name and the error, never the text a macro types.

## Computer names in synced files

Synced libraries and statistics include your computers' names. Exported files do not include them.

## Encrypted statistics

Statistics that leave the computer can be sealed with XChaCha20-Poly1305 under random 256-bit keys, one for your own computers and a separate one for a team. Keys are kept in the macOS Keychain or Windows Credential Manager, never in app data or the sync folder. They are read after startup, so a Keychain prompt delays only statistics. A macOS build without an Apple Developer ID is asked for again after every update. The file name is authenticated, so a renamed copy is rejected. Members of a team are trusted equally: there are no per-member signatures. See [Sync](SYNC.md#team-statistics).

Anyone who can write to your sync folder can change your macros, and those run on your computer. Share only the `team` subfolder with a team.
