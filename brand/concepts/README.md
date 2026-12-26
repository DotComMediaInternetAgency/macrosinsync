# Keyboard Macro Icon Concepts

This set uses PNG artwork only. The three app-icon images were generated as distinct, restrained keyboard-first concepts. Each folder also contains the same PNG as `logo.png` and `symbol.png`, plus ICO/ICNS app exports and tray PNG sizes from 16 to 64 px.

## Keycap Monogram

One tactile keycap carries an abstract macro-loop legend, with a small amber binding indicator. The single silhouette is intended to remain recognizable at small sizes.

![Keycap Monogram concept](keycap-monogram/app-icon.png)

## Shortcut Grid

Four aligned keycaps form a keyboard chord. The amber key marks the macro action, while the small connector between keys suggests a composed shortcut.

![Shortcut Grid concept](shortcut-grid/app-icon.png)

## Macro Sequence

Three keycaps step upward in order, from a modifier through an action to a run key. This direction emphasizes a macro as a sequence of keyboard actions.

![Macro Sequence concept](macro-sequence/app-icon.png)

Keycap Monogram is selected in the current UI and Tauri bundle metadata. It includes `app-icon-dark.png` and `app-icon-light.png`, plus transparent symbol variants: `symbol-on-light.png` is the dark keycap for light surfaces, and `symbol-on-dark.png` is the light keycap for dark surfaces. The dedicated monochrome `menubar-template.png` is provided at 16, 20, 22, 24, 32, 40, 44, 48, and 64 px for macOS menu-bar use. Color symbol PNGs at those sizes and ICOs are provided for Windows trays. The native app uses the monochrome macOS template and, on Windows, `tray-windows-32.png`, a closely cropped export of the light-on-dark symbol. The Tauri bundle config currently selects the dark app icon exports; the light app icon is available artwork for light presentations and future platform-specific packaging. See [`docs/BRAND_GUIDELINES.md`](../../docs/BRAND_GUIDELINES.md) for the asset contract.
