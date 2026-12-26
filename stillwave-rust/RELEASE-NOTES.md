# Stillwave 1.4.4 — Rust + Tauri 2 release notes

## Highlights

- Native desktop host rewritten in Rust with Tauri 2: main window, floating
  player island, tray, native menu with F11/Ctrl+Q, single-instance focus,
  window state persistence, legacy state and cache migration, graceful quit.
- Local HTTP service rewritten in Rust (axum) with the same route surface and
  per-launch `x-stillwave` key; progressive audio cache, byte-range streaming,
  prefetch, cancellation, offline copies and playlist import in Rust.
- YouTube Music catalog, lyric providers, playlist imports, disk memoisation
  and Discord presence are Rust modules.
- Installer (`Stillwave_1.4.4_x64-setup.exe`), portable ZIP and SHA-256
  manifest in `release/`.
- Tests: 44 Rust unit tests, 4 HTTP integration tests, 4 frontend tests.

## What stays the same

- Visual design, layout, CSS, themes, icons, fonts and React components of
  v1.4.4 are unchanged source files.
- Cloud accounts, Friends rooms, library and player behaviour use the same
  frontend code.
- `yt-dlp.exe` is bundled beside the app as the audio source resolver and
  downloader (Unlicense); see `installer/THIRD-PARTY-NOTICES.txt`.

## Known limitations

- Word-level acoustic alignment has no ONNX model runtime linked; lines stay
  on line-level timing and the UI shows the alignment reason instead.
- Electron browser-profile data (local library, playlists stored only on the
  device, offline copies, sign-in session) is not exported/imported; sign in
  again or re-add local items. See `MIGRATION-ROLLBACK.md`.
- Builds are unsigned; Windows SmartScreen may warn on first run.
- Auto-update is not built in; Help → Check for Updates opens the releases page.
- GUI launch, live playback and live provider calls were not executable in
  the build sandbox; see `TEST-REPORT.md` and `PARITY-REPORT.md`.
