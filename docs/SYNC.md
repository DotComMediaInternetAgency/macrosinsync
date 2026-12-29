# Library Sync

## Storage model

Local libraries live in the application data `libraries/` directory as readable JSON (`schema_version: 1`). Users can choose a custom folder or pick a detected OneDrive, MEGA, Dropbox, or Google Drive folder. MacrosInSync never requests or stores provider credentials; desktop sync clients own remote transfer and authentication.

## Current behavior

- **Folder selection & config**: Selecting a provider or custom folder creates a `MacrosInSync` subfolder and records it in `sync-folder.json`. Disconnecting keeps local libraries. A folder that is offline is left alone.
- **When it runs**: at startup, after every local change, on **Sync now**, and when the watcher (`4s` poll) sees the folder change.
- **Three-way merge**: `sync-base.json`, local to each computer, holds the copy of each library both sides last agreed on. A change or deletion on one side is applied to the other, after a backup. Changes on both sides become a conflict. An edit wins over a deletion.
- **Safeguards**: files that cannot be parsed (for example half downloaded) are never treated as deletions. A folder with no libraries at all is filled again rather than emptying this computer, so deleting your only library may not propagate. Sync copies stay local.
- **First connection**: with no history, libraries that differ under the same ID are a conflict, and a new computer's unmodified starter library is added to the folder if it is not there.
- **Guided conflict review**: When a local and remote library share the same `id` with different content (ignoring `updated_at_ms`), both are retained by creating `<id>-incoming` (`"{name} (sync copy)"`). The **Libraries** view compares macros side-by-side and lets the user resolve via **Keep local**, **Promote sync copy**, or **Keep both**, writing timestamped backups of both files to `backups/` before applying any change.

## Future sync enhancements

- Add per-library revision vectors / content hashes to distinguish concurrent edits from fast-forward updates across offline devices.

## Per-computer shortcuts and switches

The library holds the shared shortcut. A computer's own shortcut or on/off choice is kept in `macro-overrides.json` in app data, keyed by macro id, and is never written to the sync folder, so changing it cannot cause a conflict or affect anyone else. Renaming a library or moving a macro keeps it. It is not backed up by sync: a new computer starts with the shared settings. If a shared shortcut arrives that matches one chosen here, the one chosen here runs and the app reports the other as not active. Imported and **Keep both** copies get new ids where theirs are taken.

## Usage statistics

Each computer keeps its counts in `stats.json` in app data and publishes them to `stats/<device id>.json` in the sync folder. A computer writes only its own file, so there are no conflicts; the Dashboard, tray panel and achievements add this computer's counts to those of its device group (see below). A plain file never counts, because a teammate's computer can write to the same folder. A file holds the computer's name, macro ids and names, per hour the runs, failures and characters typed, for 400 days, and all-time totals per macro. It never holds macro text. Disconnecting the folder leaves the files there.

The local `stats.json` is the master copy: it is never encrypted or removed, so a lost key cannot lose history. It is copied once to `stats.before-encryption.json`, and an unreadable one is set aside rather than overwritten.

### My devices and encryption

Your device group is the computers holding one code (Settings → Sync → My devices). **Create device group** makes it, **Add this computer** enters it on another, **New code** starts over to remove computers, and **Leave group** turns it off here. Only statistics that the code opens count as yours. A computer in the group writes `stats/<device id>.enc` and removes its own `.json` only after the new file reads back. It never touches another computer's files; each switches over when the key is entered there. Keys are stored as described in [Security](SECURITY.md#encrypted-statistics). With the key missing, nothing is written rather than falling back to plain text. Turning it on without a folder applies when one is connected. Libraries are not encrypted.

## Team statistics

A team is a `team` folder, created inside the sync folder and shareable on its own, plus a random key given out as a `mis-team-` invite code. Each computer writes only `team/<random id>.mis`: a chosen name, the day that computer joined and, per day on that member's calendar, runs, failures and characters typed. Macro names are included only if the member opts in; macro text never. Computers using one name are counted as one person. **Leave** removes this computer's file and key. A member's name starts as the computer's name.

The creator's computer also writes `team/team.info` (encrypted: the team's name and whether it is closed) and can manage the team. **Remove** deletes that member's files and makes a new key; **New invite code** only changes the key. Members who stay enter the new code, and until then are missing from the figures. A computer that cannot open `team.info` writes nothing. **Delete team** marks it closed and removes every member's file from the folder; each person keeps their own history. These are the only times one computer removes another's file. Being the creator is recorded on that computer, not proven cryptographically.

Every member holds the same key, so anyone with the key and the folder can read all of it, and could forge another member's file. Removing someone changes the key, but what they already saw stays seen, and they should also lose access to the folder in the cloud app. The cloud provider still sees file sizes and times.

## Achievements

The list is in `src-tauri/src/achievements/catalog.rs`: families of rising steps, and one-offs for hours, months, dates and famous numbers of runs (361 personal, 101 team). An id is never renamed or reused, so that what was earned stays earned. Macros built and shortcuts set are counted from your libraries.

Progress is worked out from the statistics above: personal achievements from your device group, team achievements from the team folder. Nothing is written to the sync or team folder for them. Each computer keeps what it has seen earned, and when, in `achievements.json` in app data, so an achievement stays when history expires, a member leaves or a key is missing. Other computers and teammates are picked up about every five minutes.

- Personal: runs, time saved (200 characters a minute, as on the Dashboard), weekdays in a row with a run (weekends neither count nor break it; the current time-zone offset is used for all history) and different macros used. A computer announces only what its own run earned.
- Playful badges come from the hourly history (about 400 days) in local time, using the current offset for all of it: times of day, weekdays, dates, bursts, breaks and computers. Secret ones are unnamed until earned. The style title describes the last 30 days (at least 20 runs) and is not stored.
- Adding rules raises the catalog number in `achievements.json`, so what is already met is announced once as a number.
- Team: pooled runs and time saved, and every member (at least two) running a macro within seven UTC days. A member's file records the day they joined, and counting starts there. Members who joined before this was recorded count in full.
- Limits: team history covers about 400 days, so team totals are not lifetime figures. As with all team figures, any key holder could forge them.
- By member: each person's own achievements are worked out on your computer from the daily counts they already share (computers with one name together), so nothing extra is written. Times of day and macro-based ones are left out, days are UTC, and it can differ from what their computer shows. A secret is named only once you have earned it.
- What was already earned the first time, or on joining a team, is announced once as a number.

## Renaming and deleting libraries

Renaming a library's file changes its `id`. Sync sees the old file removed and a new one added, so other computers follow. A rename is refused while that library has a conflict or the new file name is taken. Deleting a library saves a copy under `backups/` first, and deleting the only one leaves an empty library so the folder is never emptied.
