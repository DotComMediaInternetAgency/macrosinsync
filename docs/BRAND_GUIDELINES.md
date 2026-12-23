# Brand and Asset Guidelines

## Selected identity

**Keycap Monogram** is the selected identity for Macros in Sync. The mark combines a rounded keycap with a linked shortcut glyph and a small amber status dot. Use this identity across the desktop UI, application icon, menu bar, and Windows notification area so the product has one recognizable mark.

The source PNGs and exported sizes are in [`../brand/concepts/keycap-monogram/`](../brand/concepts/keycap-monogram/). The folder index documents the other concepts and the available files.

## Asset selection

| Context | Asset | Use |
| --- | --- | --- |
| App icon, dark treatment | `app-icon-dark.png` | Default dark keycap app icon; source artwork for dark app icon exports. |
| App icon, light treatment | `app-icon-light.png` | Alternate app icon artwork for light presentations and future platform-specific packaging. |
| Dark mark on a light surface | `symbol-on-light.png` | Transparent symbol where the surrounding UI or surface is light. |
| Light mark on a dark surface | `symbol-on-dark.png` | Transparent symbol where the surrounding UI or surface is dark; used by the Windows tray. |
| macOS menu bar | `menubar-template.png` or a size-specific `menubar-template-*.png` | Monochrome alpha template. macOS tints the visible shape for the current menu bar appearance. |
| Windows tray | `symbol-on-dark-*.png` or `symbol-on-dark.ico` | Color symbol with transparent padding for notification area use. |

At runtime, the macOS menu-bar item uses `menubar-template-32.png` with Tauri's templated icon API. The Windows tray uses `symbol-on-dark-32.png`. The bundle icon list in `src-tauri/tauri.conf.json` points at `src-tauri/icons/icon.icns`, `icon.ico`, and `icon.png`; these are the dark treatment. The light app icon is provided as artwork and is not currently selected by the shared Tauri bundle config.

## UI placement

- Keep the keycap symbol and wordmark proportions intact. Do not redraw, stretch, skew, rotate, or apply extra effects to the supplied PNGs.
- Use the symbol-only brand mark in compact controls and navigation. Use a full app icon where the OS or product surface expects an application identity.
- Give the symbol clear space around it. Do not crop the keycap, linked glyph, or amber dot.
- Choose the symbol variant by the surface behind it, not by the user's system theme alone. Use the dark symbol on light surfaces and the light symbol on dark surfaces.
- Keep small tray and menu-bar artwork simple. Do not add the full wordmark, captions, or decorative UI around the symbol.
- Keep logos and icons as image assets; do not recreate them with text glyphs, emoji, CSS shapes, or platform-specific approximations.

## Asset maintenance

- Keep PNG as the canonical visual format for brand artwork. ICO/ICNS files and size-specific PNGs are exports for platform integration.
- Preserve transparent backgrounds on symbol and template assets. Keep the macOS template monochrome by shape/alpha; do not use its RGB colors to communicate status.
- Keep the supplied size exports in the same concept folder and preserve descriptive filenames (`symbol-on-light`, `symbol-on-dark`, and `menubar-template`).
- When replacing selected artwork, update the brand concept index, the app UI references, Tauri tray references, README, design system, and relevant platform specifications in the same change.
- Do not silently swap the selected identity or delete the alternate concepts. Mark concepts as selected, alternate, or retired in the brand index.

## Verification for brand changes

For asset-only changes, check that every referenced file exists, that symbols retain transparency, and that the light/dark variants are described consistently. For code or configuration references, run only the applicable static checks allowed by the repository instructions. Do not build, package, install, launch, or release the app unless the user explicitly authorizes that named operation.
