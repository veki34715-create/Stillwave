# Moving from Electron Stillwave 1.4.4, and rolling back

## What can be migrated automatically

On first start the Rust build checks for the old Electron paths and copies:

- old audio/lyric cache folders to `%APPDATA%\Stillwave\cache` without
  overwriting existing files (`paths::migrate_legacy_cache`);
- a legacy window position/size and island geometry into
  `window-state.json` (`state::migrate_legacy_state`).

Both paths are unit-tested in `src-tauri/src/paths.rs` and `state.rs`.

## What is not migrated

Electron stores the library, playlists, likes, history, local-file entries and
cloud session in Chromium's profile storage (IndexedDB/localStorage) under
`%APPDATA%\Stillwave`. Tauri uses the system WebView2 profile under
`%LOCALAPPDATA%\com.stillwave.desktop`, which has a different origin and
storage. No exporter/importer for that data exists in this port, so after
switching:

1. Sign in again to your cloud account (if used); synced playlists come back
   from the account. Friends/rooms are server-side.
2. Re-add local files; choose files again through the folder picker.
3. Re-download offline copies.
4. Re-import custom lyric files and reset lyric-source preferences.

The Rust build never deletes or modifies the Electron app folder or its
profile data.

## Installing the Rust build

- Installer: run `release/Stillwave_1.4.4_x64-setup.exe`. It installs per user
  to `%LOCALAPPDATA%\Stillwave`, creates Start Menu and Desktop shortcuts and
  an entry in Apps & Features. No administrator prompt.
- Portable: unzip `release/Stillwave_1.4.4_x64-portable.zip` anywhere and run
  `Stillwave.exe`; keep `yt-dlp.exe` in the same folder.
- Verify downloads against `release/SHA256SUMS.txt`
  (`Get-FileHash -Algorithm SHA256 <file>` in PowerShell).

## Rolling back to Electron 1.4.4

1. Quit Stillwave (tray icon → Quit, or Ctrl+Q).
2. Uninstall the Rust build from Apps & Features, or run
   `%LOCALAPPDATA%\Stillwave\uninstall.exe`. The uninstaller removes program
   files, shortcuts and its registry keys; it does not touch `%APPDATA%\Stillwave`
   (settings, cache, offline copies).
3. Run your existing Electron Stillwave 1.4.4 installer or the unpacked
   `Stillwave 1.4.4-win32-x64` folder. Its `%APPDATA%\Stillwave` profile and
   library are still there because the Rust build only copied from it.
4. Optional cleanup after rollback: delete `%LOCALAPPDATA%\com.stillwave.desktop`
   (WebView2 profile) and `%LOCALAPPDATA%\Stillwave` if the uninstaller was not
   used.

Data created only in the Rust build (new WebView2 library entries, offline
copies saved there) is not moved back to Electron; synced cloud playlists are
re-fetched when you sign in to the old app.

## If a future port adds a full profile export/import

The recommended shape is a versioned JSON/NDJSON export ("stillwave-export/1")
covering accounts, library, playlists, likes, history, settings and lyric
preferences, imported on both sides with validation, dedupe by content hash
and import state tracking. That tool is not part of 1.4.4.
