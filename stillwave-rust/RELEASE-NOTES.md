# Stillwave 2.0.0 — Rust + Tauri 2 release notes

## Highlights

- Lower memory and CPU use with the same features:
  - The mini player (island) window is created only while the main window is
    minimized and is closed on restore, so its WebView2 process no longer runs
    in the background.
  - The app's web view runs with a capped JavaScript heap (192 MB) and without
    Chromium background services, so it collects memory early instead of
    growing and stays quiet while idle.
  - Track prefetching runs one track at a time instead of three, and the two
    fixed startup prefetches plus the home-page featured-artist prefetch were
    removed; audio resolution now happens only for songs you are viewing or
    about to play.
  - Audio streaming reuses one open file handle instead of reopening the file
    for every 128 KiB chunk.
  - Lyric word-fill repaints are capped at about 30 fps instead of every display
    frame, and the A–B loop check runs 20 times a second instead of 60.
  - Friends room polling and cloud library sync pause while the window is
    hidden and catch up as soon as it is visible again.
- Version 2.0.0 of the Rust + Tauri 2 desktop app: main window, floating player
  island, tray, native menu with F11/Ctrl+Q, single-instance focus, window state
  persistence, legacy state and cache migration, graceful quit.
- Local HTTP service in Rust (axum) with the same route surface and per-launch
  `x-stillwave` key; progressive audio cache, byte-range streaming, prefetch,
  cancellation, offline copies and playlist import.
- YouTube Music catalog, lyric providers, playlist imports, disk memoisation
  and Discord presence are Rust modules.
- Installer (`Stillwave_2.0.0_x64-setup.exe`), portable ZIP and SHA-256
  manifest in `release/`.

## What stays the same

- Visual design, layout, CSS, themes, icons, fonts and React components are
  unchanged.
- All features remain: home, search, artists, albums, playlists, radio,
  library, liked songs, recently played, offline copies, lyrics with
  providers, Studio equalizer, Friends rooms, cloud account sync, imports,
  mini player, tray and menu shortcuts.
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
