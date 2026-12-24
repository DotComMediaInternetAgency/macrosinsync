# Community Libraries

## Available today

Community-style exchange works via portable `.json` library export and an **Inspect Before Importing** workflow:

1. `inspect_import_file` reads and validates a selected `.json` file (up to `1 MB`) in memory without modifying local storage or registering hotkeys.
2. **Libraries** displays the file's author, version, schema version, complete macro list and step sequences, shortcut collisions against existing macros, and any unsupported action types.
3. Malformed files or unsupported actions are rejected cleanly while preserving the source file.
4. `confirm_import_library` saves the reviewed file as `source: "imported"` and optionally unbinds colliding shortcuts so existing bindings stay intact. Imported macros never run automatically.

## Team statistics

The **Community** page shows encrypted statistics for people you invite, through a shared folder and no server. See [Sync](SYNC.md#team-statistics).

## Online catalog requirements (future work)

Online discovery needs a separately designed service. Before connecting one, define account identity, publishing and update permissions, library versions, search, moderation, abuse reporting, takedowns, attribution, and offline availability behavior. Do not promise publisher verification until a cryptographic signing and identity model exists.
