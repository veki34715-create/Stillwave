# Stillwave 1.4.4 Rust port — parity report

Status on 2026-12-26 for `stillwave-rust/` (version 1.4.4, Windows x64).
Legend: **Done** = implemented and covered by a passing automated check;
**Done, not run-verified** = code is in the build and unit/integration tests
cover its contracts, but the end-to-end path could not be exercised in this
build environment; **Not done** = known gap.

Environment limits that affect verification: the build sandbox could not create
a WebView2 window (Tauri setup failed with `HRESULT 0x8000FFFF` while creating
the webview), the Tauri NSIS bundler could not write its cache under
`%LOCALAPPDATA%`, and `yt-dlp.exe` could not start (its PyInstaller extraction
folder is blocked). So no GUI screenshot, audio playback, installer GUI or
live-provider download was verified here. All items below marked
"not run-verified" need a manual pass on an ordinary Windows desktop.

## Shell and lifecycle

| Item | Original | Rust implementation | Verification | Status |
| --- | --- | --- | --- | --- |
| Single instance / focus existing window | Electron lock + second-instance | named-pipe plugin in `lib.rs` | compiled; not exercised with two processes | Done, not run-verified |
| Main window size/bounds | `desktop.cjs`, `state.js` | `state.rs` defaults 1360x890, min 780x580; persisted to `window-state.json` | unit tests for save/restore/legacy migration | Done |
| Floating player (minimized island) | `island.cjs` + preload | `island` Tauri window, `set_mini`, `update_island`, `island_control`, `sync_island` | compiled; not run-verified | Done, not run-verified |
| Mini lyrics always-on-top window | Electron window | Tauri window command + `set_always_on_top` | compiled; not run-verified | Done, not run-verified |
| `window.desktop` API | `preload.cjs` | `bridge/desktop-bridge.js` over Tauri `invoke`/events | frontend tests pass; not run-verified in Tauri | Done, not run-verified |
| Menu and shortcuts | Electron menu | Tauri menu: import, quit (Ctrl+Q), edit roles, reload, F11 fullscreen, updates link, About; tray icon | compiled | Done, not run-verified |
| Graceful quit / state capture on exit | `before-quit` | `ExitRequested`/`Exit` captures state; `app.exit(0)` | compiled; unit-tested state save | Done |
| Dialogs / file links | Electron shell | `tauri-plugin-dialog`, `open_release` opens the releases page | compiled | Done, not run-verified |
| WebView2 profile relocation | n/a | `STILLWAVE_WEBVIEW_DATA` override in `lib.rs` | used during launch attempts | Done |
| UI look, themes, layout, motion | v1.4.4 JSX/CSS | unchanged files, rebuilt with Vite | `npm run build` passes; visual comparison **not performed** (no WebView2) | Done, not run-verified |

## Local service (port of `server.py`)

Routes match the Python service: `/`, `/api/home`, `/api/search`,
`/api/detail/{kind}/{id}`, `/api/radio/{id}`, `/api/lyrics/{id}`,
`/api/provider/{provider}/{video}`, `/api/score`, `/api/version`,
`/api/storage`, `/api/storage/clear`, `/api/import`, `/api/match`,
`/api/presence`, `/api/warm/{id}`, `/api/next/{id}`, `/api/audio/{id}`.
Loopback-only bind, `x-stillwave` key on private routes, CORS header,
error JSON shapes (`{"detail": ...}` / `{"error": ..., "message": ...}`).

| Item | Verification | Status |
| --- | --- | --- |
| Auth, root readiness, CORS, validation errors, presence 404 without desktop | integration test `tests/service.rs` over real TCP | Done |
| Storage snapshot / clear keep-current | integration test | Done |
| Audio full stream, byte ranges, open range, 416, HEAD, no key needed for audio | integration test | Done |
| Home/search/detail/radio/lyrics/provider/score/match against live YouTube Music and lyric providers | not exercised (sandbox, no live run) | Done, not run-verified |
| 24 h disk memo with stale fallback (`memo.rs`) | unit tests | Done |
| Discord RPC presence (`discord.rs`) | not exercised against a running Discord client | Done, not run-verified |
| `STILLWAVE_PYTHON` path | kept as env override for compatibility; no Python service is used | n/a |

## Playback and cache (port of `playback.py`)

| Item | Verification | Status |
| --- | --- | --- |
| Progressive shared cache, prefix prefetch, start threshold, range serving | unit tests (18 in `playback.rs`) | Done |
| Deduplication, user-intent priority, queued preparation | unit tests | Done |
| Cancellation on song change, request dedup | unit tests | Done |
| Offline copies (save/remove/list) and cache pruning | unit tests | Done |
| Stream/start/seek/skip timings in a real window | not measured (no WebView2/audio device) | Not verified |
| Audio source resolution and range-resume download via yt-dlp | parser/unit tests; live download not run | Done, not run-verified |

## Catalog, imports, lyrics, sync

| Item | Verification | Status |
| --- | --- | --- |
| YouTube Music search/home/detail/radio/playlist/lyrics (`ytmusic.rs`) | unit tests for parsers; live calls not run | Done, not run-verified |
| Playlist import for Spotify / YouTube / Apple Music / SoundCloud (`imports.rs`), host allowlist, short-link redirects, hop cap | 14 unit tests | Done |
| Lyric providers (AMLL/LRCLIB/NetEase/KuGou/QQ/Better Lyrics style matchers, YRC parsing) (`providers.rs`) | unit tests; live lookups not run | Done, not run-verified |
| Score (`score.js`, `useScore.js`) and `test_score.js` | `npm test` 4/4 | Done |
| Word-level timing: CTC Viterbi decoder, spans, peaked frames (`timing.rs`) | unit tests | Done |
| Acoustic ONNX wav2vec2 inference | no ONNX runtime crate is linked; `align` leaves lines un-timed and reports why | **Partial — no-model fallback only** |
| Lyrics UI, word highlight, imports, offsets, translations | original `Lyrics.jsx` unchanged; visual/audio check not run | Done, not run-verified |
| Cloud accounts and Friends (`cloud.jsx`, `Social.jsx`, `social.sql`) | unchanged; not tested against a backend (no production data touched) | Done, not run-verified |
| Guest library, likes, history, local files, per-account storage | original frontend code unchanged; WebView2 storage path differs from Electron | Done, not run-verified |

## Data migration (from Electron)

| Item | Implementation | Status |
| --- | --- | --- |
| Legacy cache folders (audio/lyrics) copied without overwriting | `paths::migrate_legacy_cache` + unit test | Done |
| Legacy window / island position | `state::migrate_legacy_state` + unit tests | Done |
| Export/import of Electron Chromium profile (IndexedDB library, offline copies, playlists, Supabase session, preferences) | no exporter/importer tool | **Not done** |
| Interrupted-import staging, dedupe, blob hash comparison | only cache-copy non-overwrite rule exists | **Not done** |

Electron (Chromium) and Tauri (WebView2) use different profile origins; a user
moving to this build re-signs in and sees an empty WebView2 library unless they
re-add playlists. The original Electron app and its `%APPDATA%\Stillwave` data
are left untouched, so rollback is simply running the old build. See
`MIGRATION-ROLLBACK.md`.

## Packaging

| Item | Verification | Status |
| --- | --- | --- |
| Release binary `target/release/stillwave.exe` | `cargo build --release --offline` | Done |
| Installer `release/Stillwave_1.4.4_x64-setup.exe` | NSIS 3.13; silent install to an isolated folder then silent uninstall, both exit 0 | Done |
| Portable ZIP `release/Stillwave_1.4.4_x64-portable.zip` | built from `release/portable/` | Done |
| SHA-256 manifest `release/SHA256SUMS.txt` | covers installer, portable ZIP, source ZIP | Done |
| Code signing | unsigned (no certificate in repo or environment) | Not done — unsigned build |
| Auto-update | manual "Check for Updates" opens the GitHub releases page | Not done (same as v1.4.4) |

## Untested scenarios on a real desktop (manual checklist)

1. Launch `Stillwave.exe`; confirm WebView2 window at 1360x890, tray, menu,
   F11, Ctrl+Q, and that a second launch focuses the first.
2. Play a public track; test cold/warm start, quick track changes, seek before
   buffered, network failure, retry, end of track, offline copy, launch offline.
3. Lyrics providers, word highlight, import/remove lyrics, offsets.
4. Minimize to the floating island; drag, scrub, volume wheel, artwork click,
   controls; mini lyrics window; move, always-on-top, Escape to restore.
5. Guest library and a test cloud account on a non-production backend; Friends
   room between two test accounts.
6. Settings persistence across restarts; cache clear; check-for-updates link.
7. Install/upgrade/uninstall with a real user profile; portable folder run.
