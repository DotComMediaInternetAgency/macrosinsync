# Engineering and Product Standards

## Cross-platform behavior

- Keep one shared UI and one shared macro model for macOS and Windows.
- Put OS-specific input, hotkey, window, display, and permission behavior behind platform adapters.
- Document a real platform difference instead of silently disabling a feature.
- Never report success for an operation that did not complete.

## Data and sync

- Keep macro files readable and backward compatible; add schema versions and migrations before stabilizing the format.
- Preserve local data on parse, write, provider, and conflict errors.
- Use atomic writes and explicit conflict resolution for future two-way sync.
- Treat provider paths as user data and never store provider credentials in this app.

## Safety and UI

- Imported macros never run automatically.
- Keep action sequences inspectable before import and execution.
- Do not enable arbitrary shell actions by default.
- Use keyboard-accessible controls, visible focus, clear permission states, and design tokens.
- Keep status based on actual backend state; no fake connected providers, permissions, or shortcuts.

## Documentation

Any macro format, UI, platform, sync, permission, or community behavior change must update README and the relevant docs. Clearly mark implemented, partial, and planned features.

## Brand consistency

- Treat [BRAND_GUIDELINES.md](BRAND_GUIDELINES.md) as the source of truth for the selected identity, variants, and platform asset use.
- Use Keycap Monogram consistently across the app UI, application icon, and native tray surfaces. Select symbol variants by background contrast and use the monochrome template for macOS menu-bar items.
- Keep alternate concepts clearly labeled. Do not present an artwork file as a packaged or runtime-selected asset unless source/configuration actually references it.
- Update the brand index, README, design system, and affected platform docs when changing brand assets or their runtime selection.
