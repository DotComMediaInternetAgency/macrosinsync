# Library Sync

## Storage model

Local libraries live in the application data directory as JSON. Users can choose a folder or use a detected OneDrive, MEGA, Dropbox, or Google Drive folder. Macros in Sync does not sign in to providers; their desktop clients own remote transfer and account authentication.

## Current behavior

The app detects common folder paths and offers a folder picker. It checks folder presence, not whether the provider process is running or signed in. Selecting a destination creates a `Macros in Sync` subfolder and persists that selection. It reads library files at startup and on the **Sync now** action, then mirrors local library writes into the folder. Provider path detection is best effort and a manually selected folder is supported. The app does not watch provider folders continuously. If a library with the same ID differs between app data and the sync folder, it retains both by creating an “(sync copy)” library; users must review and resolve that copy. Macro deletion is mirrored, but deleting an entire library is not supported yet.

## Required behavior before calling this sync

- Detect provider process state where supported and revalidate selected paths on startup.
- Watch or poll for incoming file changes and reconcile edits in both directions.
- Write atomically and retain recoverable copies before conflict resolution.
- Track per-library revisions or hashes and provide a guided conflict review.
- Treat deletion as a deliberate change; never infer deletion from a transient missing/offline folder.
- Surface provider offline, permission, and malformed-file errors without discarding local data.
- Test path discovery against provider variants and user-selected custom roots on both platforms.
