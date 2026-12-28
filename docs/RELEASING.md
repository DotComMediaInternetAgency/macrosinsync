# Releasing and updates

Releasing needs the owner's explicit request. Nothing is built on GitHub; do not add workflows under `.github/`.

## One-time setup

1. **Update signing key.** Create one for this app with the Tauri signer (`tauri signer generate`), store it at `~/.tauri/macrosinsync-updater.key` or point `TAURI_SIGNING_PRIVATE_KEY` at it, and keep it in the owner's key vault. Do not reuse another app's key.
2. Put the **public** key in `plugins.updater.pubkey` in `src-tauri/tauri.conf.json`. While it is empty, the app reports that updates are not set up and the release script refuses to publish.
3. `git config macrosinsync.signingPassphraseFile "<path>"`, or set `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
4. macOS: `git config macrosinsync.signingIdentity "<certificate name>"`. Use the same certificate every release, or macOS may ask for Accessibility again.
5. Commit `package-lock.json` and `src-tauri/Cargo.lock` after the first authorized build.
6. The GitHub repository must be **public**; while it is private, update checks fail quietly.

## Release

From a clean `main`:

`node scripts/release.mjs` (options: `--bump`, `--keep`)

It confirms the version, dates the changelog, runs `npm run verify:prebuild`, commits, tags `vX.Y.Z`, pushes, builds this computer's installer from a copy in a shared folder, and publishes it with `latest.json`. Run it on macOS and then on Windows to publish both platforms in one release.

A version changes only after the owner confirms it; a bump is `+0.0.1`.

## Running copies

Every bundle build first stops a running MacrosInSync (`scripts/stop-app.mjs`), on macOS and Windows, and so do both install scripts. A macro that is typing at that moment is cut off.

## Installing a local build

- macOS: `bash scripts/install-macos.sh "<path to MacrosInSync.app>"`, which replaces `/Applications/MacrosInSync.app` and removes the previous copy once the new one verifies.
- Windows: `powershell -ExecutionPolicy Bypass -File scripts/install-windows.ps1 -Installer "<setup.exe>"`.

## How updates reach users

`src-tauri/src/update.rs` checks 20 seconds after launch and every 6 hours (**Check for updates**, default on), and from the tray or Settings. With **Install automatically** (default on) it downloads and verifies in the background. macOS installs in place when no macro is running, then offers a restart. Windows installs when the user presses **Restart now**, because its installer closes the app. Downloads without a valid signature are rejected. A release that has no build for this computer yet is not reported as an error.
