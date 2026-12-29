# Changelog

## [Unreleased]

### Added

- The Dashboard has **Mine** and **Team** tabs when you are in a team.

### Changed

- Your Dashboard, tray panel and achievements count this computer and your **My devices** group, no longer every computer in the sync folder. **Statistics encryption** is now that group: create it on one computer under Settings → Sync and enter its code on each of your others. **New code** removes computers.
- Team figures count each day by the member's local date rather than UTC, and show at most four figures in a row.

### Fixed

- Checking for updates no longer reports an error while the latest release has no build for this computer yet.

## [0.1.2] - 2026-12-26

### Added

- The menu bar or notification area icon can animate while a macro runs. Settings → Appearance offers ten styles that rest when idle and animate during a run (picking one plays it once), including a keycap on the run, a running man and a keyboard cat. The still keycap stays the default.
- More than 450 achievements, serious and playful, each with its own picture, listed by group with what is closest and what was earned last.
- Achievements for macro runs, typing time saved, weekday streaks and the number of macros used, up to 50,000 runs, plus playful and secret badges and a title for when you have mostly worked lately, with their own sidebar page of badges showing what is unlocked and what is next, and a summary on the Dashboard. What you had already earned is filled in with one summary.
- Who has unlocked what: each team member's own achievements, as far as the shared daily counts tell.
- Team achievements, earned together from the day each member joined, on a Community tab.
- A notification when an achievement is earned, with its own switch under Settings → General. It never asks for notification permission.

### Changed

- On Windows, the notification area icon is drawn larger, with less empty space around it.
- A new version is offered in a pop-up with readable release notes, instead of a notice in the page. **Later** closes it; Settings → Updates keeps the button.

## [0.1.1] - 2026-12-24

For Macs with Apple silicon. This build is not notarised by Apple: on a first install, try to open it, then choose **Open Anyway** under System Settings → Privacy & Security.

### Added

- A shortcut can be changed for this computer only, while the macro stays in sync.
- Numpad keys can be used in shortcuts, separate from the number row.
- Statistics shared between your computers can be encrypted, under Settings → Sync. On macOS the key is kept in a file in app data that only your user account can read.
- A Community page shows a team's encrypted statistics, from a `team` folder you can share on its own, with Overview, Members and Manage tabs and each member's own figures.
- The team's creator can rename it, remove members, issue a new invite code and delete the team. Your name in a team starts as your computer's name.

Your statistics history is kept, and copied once to `stats.before-encryption.json` in app data.
Computers still on 0.1.0 cannot read encrypted statistics.

### Changed

- Messages inside pages and pop-ups share one look: a colour for success, information, warnings or errors, an icon box, and buttons on the same line.
- Clicking outside a pop-up no longer closes it, and closing one with unsaved changes asks first.
- The on/off switch now applies to this computer only.

### Fixed

- Keys whose character changes with Alt or Shift are recorded by their key.

## [0.1.0] - 2026-12-24

First public release, for Macs with Apple silicon.

**Opening it the first time:** this build is not notarised by Apple, so macOS blocks it. Move MacrosInSync to Applications, try to open it, then choose **Open Anyway** under System Settings → Privacy & Security.

### Added

- Launch at login, hidden start, one running copy, and Dock icon that follows the window.
- Notifications for failed macros, lost Accessibility permission and sync conflicts.
- A step-by-step Accessibility guide beside System Settings on macOS.
- Five themes, including Liquid Glass and a light one, chosen in Settings.
- A Dashboard with usage charts, combined across computers through the sync folder.
- Each macro records which computer made and last edited it.
- Settings split into General, Appearance, Sync, Permissions and Updates pages.
- Macros are edited in a pop-up opened by clicking a row; Run, Edit, Export and Delete appear on hover. The details column is gone.
- Libraries can be renamed; a macro is moved with the Library menu in its editor.
- A Test button beside New macro on My Macros to press or click shortcuts and see what answers, and a notice with a Resume button when shortcuts are paused.
- Each page keeps its actions in the header, small titles above headings are gone, and Settings tabs have icons.
- Icons on the dashboard figures, range tabs, computer switch, tag filters and action buttons in the editor.
- The background behind pop-ups is blurred and stays visible.
- Every text button has an icon.
- Deleting, renaming and importing open in pop-up dialogs.
- Switch a macro off without deleting it, and duplicate macros.
- Macro rows show the start of their text; the editor has Delete, Export and a larger text box.
- Simpler starter macro, shorter guide, tidier Dashboard, Settings, Libraries and menu bar panel.
- Run on a macro opens the Test pop-up, so its text no longer lands in the app's own window.
- The sidebar shows In Sync, Syncing, Folder offline or Needs attention, and Settings sits below Libraries.
- A menu bar icon that shows the command symbol.
- Plainer wording throughout.
- Import on the Libraries page, renaming of a library's file, deletion of any library with a confirmation and a backup.
- The Community page is hidden until it has a service behind it.
- A library id from an imported file is no longer trusted as a file name.
- A panel from the menu bar or notification area with macro statistics, search and run.
- Pause shortcuts, and tray items for it, launch at login and updates.
- Signed updates from GitHub releases with **Check for updates** and **Install automatically**.

### Changed

- Sync applies a change made on one computer; only changes on both become a conflict.
- macOS window actions use the Accessibility API instead of AppleScript.
- The minimum macOS version is 13.

### Fixed

- Typing no longer starts while the shortcut's keys are still held.
- macOS input no longer looks like physical input to tools such as InputInSync.
- Named keys in key actions are matched regardless of case.
