# Keyboard-First Logo Concepts

Each direction puts keyboard keycaps at the center, with shortcut and sync marks around them. All concepts use warm charcoal, amber, mint, and ivory. `keycap-concepts.png` is the generated exploration board; the concept folders contain transparent PNG artwork and platform exports.

## 01 · Key Pair

Two keycaps carry a macro trigger and a run/play action. A pair of curved arrows joins them to suggest a shortcut becoming a repeatable action and syncing across devices. This is the current in-app mark.

![Key Pair app icon](key-pair/app-icon.png)

## 02 · Modifier Orbit

A prominent modifier keycap sits inside an orbit of shortcut nodes. This direction speaks directly to keyboard combinations and global binds.

![Modifier Orbit app icon](modifier-orbit/app-icon.png)

## 03 · Shortcut Cluster

Three coordinated keycaps form a compact keyboard cluster, wrapped by a sync cycle. This direction feels more like a macro library and supports a broader keycap family.

![Shortcut Cluster app icon](shortcut-cluster/app-icon.png)

## Files in each concept folder

- `logo.png` is a 1320 × 276 transparent wordmark; `symbol.png` is a 512 × 512 transparent symbol.
- `app-icon.png`, `app-icon.ico`, and `app-icon.icns` are platform app icon exports.
- `tray-color.png` and `tray-template.png` are 64 × 64 tray sources, with PNG sizes from 16 to 64 px and a Windows ICO.
- `app-icon.iconset/` contains the macOS iconset PNGs.

Key Pair exports are copied to `src-tauri/icons/` and selected in Tauri bundle metadata. Tray files are ready for native menu-bar/system-tray integration; the app does not register a tray yet.
