# Design System

## Notices

Every inline message uses `Notice` (`src/components/Notice.tsx`) with a tone: success (green), info, warning or error. It has an icon box, a fixed minimum height and its buttons on the same line. Do not build one-off banners.

## Updates

A version that can be installed or restarted into is offered in a pop-up, once no other pop-up is open. Checking, downloading, up to date and failures are notices.

## Pop-ups

A click outside never closes a pop-up; its buttons and `Escape` do, and `Escape` reaches only the top one. A pop-up holding input closes through `useDiscardGuard` (`src/components/Modal.tsx`), which asks before unsaved changes are lost. A background sync must not reset an open form.

## Product tone

MacrosInSync is designed as a calm, capable automation desk inspired by the tactile keycap artwork in `brand/`: warm matte charcoal surfaces (`#171614`, `#1B1A18`, `#1D1C19`, `#201F1C`), restrained amber primary actions (`#F0AD50`), mint-green live status and step-connector accents (`#71C99A`), tactile `<kbd>` keycap badges, clear labels, and compact controls. Always show what a macro will do before asking the user to run it.

## Main desktop layout

- **Sidebar:** Keycap Monogram brand mark (`brand/logo-mark-dark.png`), navigation (`Dashboard`, `My Macros`, `Libraries` with conflict count badge, `Settings`), and at the bottom a sync card: `In Sync`, `Syncing…`, `Folder offline`, `Needs attention` or `Not syncing`, with the folder name and last sync time (full path on hover).
- **Header:** Page name, live backend status pill (permission warnings, offline sync folder, sync conflicts, load issues or sync readiness—never faked), and **Guide** button to reopen the onboarding tour. Copy is plain language: no file-format, API or internal terms where an everyday word works.
- **Onboarding tutorial (`OnboardingModal`):** Automatically shown on first launch (using all three tactile keycap concepts from `brand/concepts/`), guiding users through creating macros, recording shortcuts, granting macOS/Windows OS permissions, configuring cloud folders, and inspecting shared JSON files.
- **Dashboard** (start page): range switch in the header actions, **Mine** and **Team** tabs when in a team, at most four stat tiles in a row, stat tiles, runs per day with a readout and table view, and bar lists for most used macros, and, once there is more than one computer, runs by computer and macros made per computer. One series per chart in the theme accent.
- **Settings pages:** General, Appearance, Sync, Permissions and Updates.
- **Community:** before joining, an empty card with `Create team` and `Join team`. In a team, the range switch and `Invite` are header actions, over `Overview`, `Members` (a list leading to each person's figures) and `Manage` tabs. Encryption of your own statistics is a card under Settings → Sync.
- **My Macros:** Searchable, tag-filterable macro list with a one-line preview of the typed text (otherwise the description), tags, an on/off switch (this computer only), and tactile `<kbd>` shortcut badges in one column, marked `This computer` where the shortcut differs from the shared one. Clicking a row opens the editor pop-up, which also shows the computer the macro was made and edited on; `Run`, `Edit`, `Duplicate`, `Export` and `Delete` icons appear on hover or keyboard focus, and `Delete` asks for confirmation in a pop-up. `Run` and `Test` open a pop-up (`Run` also runs that macro there) with a text field, a button per macro and a log of detected shortcuts; while shortcuts are paused a banner offers `Resume shortcuts`.
- **Libraries:** Library overview cards (`local`, `imported`, and `(sync copy)` conflict cards), rename (name and file name), delete and import, each in a pop-up (`Modal.tsx`); create, rename, delete and import never expand inline, and a side-by-side **Sync Conflict Review** panel (`Keep local`, `Promote sync copy`, `Keep both`).
- **Create / Edit Macro modal:** Name, library selector, description, tags, interactive **Global Shortcut Recorder** (`Escape` to cancel, `Backspace` to clear, live duplicate-shortcut collision warning, and for a synced macro a `This computer` / `Everyone` choice with `Use shared shortcut`), step-by-step **Action Builder** (`Type text`, `Press key`, `Wait`, `Window control`), reorder/remove controls, and a pre-save review summary.
- **Library import:** `Import library` on Libraries opens an inspection card showing author, version, schema, macro steps, shortcut collisions, unsupported actions and `Imported macros never run automatically`. There is no Community page until an online catalog exists.
- **Settings:** Cloud folder detection (`OneDrive`, `Dropbox`, `MEGA`, `Google Drive`), custom folder picker, disconnect/sync-now controls, live OS permission status (`macOS Accessibility` & `Input Monitoring`, or `Windows SendInput & Window Control`), recovery actions, and safety invariants; **Startup & Background** (launch at login, pause shortcuts, notifications) and **Updates** (version, check, install automatically, Check now). An update banner offers **Update** or **Restart now**.

- **Tactile feedback & motion:** Subtle panel/modal entrance transitions, keycap press feedback, and amber/mint execution pulses while a macro runs, all disabled when `prefers-reduced-motion: reduce` is active.

## Themes and controls

`keycap` (default, the palette above), `glass` (Liquid Glass), `midnight`, `graphite` and `daylight` (light). The choice is saved in `preferences.json`; ids are listed in `src/themes.ts` and `THEMES` in `lib.rs`. Each theme overrides the color tokens under `:root[data-theme]` in `src/index.css`, so style with tokens, never literal colors. Liquid Glass frosts panels over an in-app gradient; it does not show the desktop through the window.

Buttons, fields, dropdowns and icon buttons share `--control-h` (34px), `--control-radius` and `--control-font`. Do not override their size inline. Filter and add-action chips are the one compact size, 28px. Checkboxes are drawn as switches.

## Key states

The UI surfaces empty library onboarding, browser preview mode, macOS Accessibility permission denied recovery, malformed JSON import/load warnings (preserving original files), sync-conflict resolution, and step-indexed macro execution errors.

## Accessibility

Use semantic buttons, `<label>`/`aria-label` attributes, `role="dialog"` / `role="alert"`, visible `2px` amber `:focus-visible` rings, readable contrast, `prefers-reduced-motion` support, and keyboard-operable dialogs. Shortcut recording allows `Escape` to cancel and blocks saving duplicate shortcuts.

## Brand and asset direction

Three keyboard-first PNG concepts are in [`../brand/concepts/`](../brand/concepts/README.md): Keycap Monogram, Shortcut Grid, and Macro Sequence. Keycap Monogram is selected in the UI, onboarding tour, system tray, and Tauri bundle metadata. It includes dark and light app icon artwork, dark/light symbols for contrasting surfaces, and a monochrome macOS menu-bar template. The shared Tauri bundle config currently selects the dark app icon exports. Follow [Brand and Asset Guidelines](BRAND_GUIDELINES.md) for variant selection and maintenance.

## Tray panel

A left click on the icon opens `tray-panel` (`src/components/TrayPanel.tsx`, `src-tauri/src/panel.rs`): shortcut readiness, 7-day sends with 30-day, all-time and top figures, an all or this computer switch, search, the macro list and app actions. It hides when it loses focus or on Escape. The right click keeps the native menu.

Running from the panel first hands the keyboard back to the app that was in use and types only if that succeeds. On Windows, where the click focuses the taskbar, that app is the topmost ordinary window.

## Page headings

Headings have no eyebrow text above them. Actions for a page sit in its header: `Test`, `New library` and `New macro` on My Macros; `Import library` and `New library` on Libraries; `Sync now`, `Recheck OS status` and `Check now` on their Settings pages. `New macro` is not shown elsewhere. Navigation, Settings tabs, segmented switches and filter chips carry an icon, and each dashboard figure has an icon box.

## Buttons

Every button with a text label also has a Lucide icon before it. Icon-only buttons carry an `aria-label` and a tooltip.

## Pop-up backdrop

The backdrop (`.overlay`) is a light tint with a blur, never a solid fill, so the page stays visible behind a pop-up in every theme. Only the pop-up itself is nearly solid.
