# Test report — 2026-12-26

Toolchain: rustc 1.100.1 (20ddd017a 2026-11-25), cargo 1.100.1, Node v24.21.0,
npm 12.2.0, tauri-cli 2.13.1, NSIS 3.13 (downloaded to `.build-tools/nsis`,
removed from the source ZIP; not needed at runtime).

## Checks run

| Check | Command | Result |
| --- | --- | --- |
| Baseline tests (original `Stillwave/`, after `npm ci --ignore-scripts`) | `cd Stillwave && node test_score.js && node test_social.mjs` | score 3 passed, 0 failed; social `PASS room isolation, mutual friends, disconnect and guest privacy` |
| Rust unit tests | `cd stillwave-rust/src-tauri && cargo test --offline` (with the cached registry source selected) | 44 passed, 0 failed (2.72 s) |
| Rust HTTP integration test | same command, `tests/service.rs` | 4 passed, 0 failed (0.17 s) |
| Frontend tests (ported, identical to baseline) | `cd stillwave-rust && npm test` | 4 passed, 0 failed |
| Frontend production build | `npm run build` | Vite build completed (305 ms), `dist/` written |
| Rust release build | `cargo build --release --offline` (with the cached registry source selected) | Finished; `stillwave.exe` 15,779,328 bytes, SHA-256 `e6f1ac44…c97ec` |
| Installer build | `makensis.exe stillwave.nsi` (from `installer/`) | `Stillwave_1.4.4_x64-setup.exe`, 27,376,308 bytes |
| Installer silent install | `Start-Process setup.exe -ArgumentList "/S","/D=<isolated dir>" -Wait` | exit 0; 5 files present (`Stillwave.exe`, `yt-dlp.exe`, `LICENSE.txt`, `THIRD-PARTY-NOTICES.txt`, `uninstall.exe`) |
| Installer silent uninstall | `uninstall.exe /S` | exit 0; install folder removed |

Test files: `src-tauri/src/*.rs` (`#[cfg(test)]` modules), `src-tauri/tests/service.rs`,
`test_score.js`, `test_social.mjs`. `test_score.js` and `test_social.mjs` are
byte-identical to the originals in `../Stillwave/`.

The HTTP integration test starts the real axum router on a random loopback
port and checks: root 403 without key / 200 readiness with key, CORS header,
storage snapshot and clear-with-keep, search/detail/warm/audio validation
errors, import 422 message, presence 404 without desktop, and audio full,
`Range` 206, open-ended range, 416 and HEAD responses.

## Not run in this environment (blockers)

- **GUI launch and screenshots.** `stillwave.exe` reached Tauri setup but
  WebView2 window creation failed with `HRESULT 0x8000FFFF` in the sandbox
  (both with the default profile and with `STILLWAVE_WEBVIEW_DATA` pointed
  inside the project). No visual, focus, shortcut, island or theme check was
  done here. `docs/home.png` is the original v1.4.4 reference image.
- **Tauri CLI bundling.** `CI=true npm run tauri build` compiled the app but
  the NSIS bundling step failed with `Access is denied (os error 5)` while
  extracting its NSIS tool cache to `%LOCALAPPDATA%\tauri`. The included
  `installer/stillwave.nsi` script is used instead.
- **yt-dlp sidecar execution.** `yt-dlp.exe --version` failed in the sandbox
  with PyInstaller error "Failed to create parent directory structure", so
  live resolving/downloading was not exercised.
- **Live network features** (YouTube Music catalog, lyric providers, playlist
  imports, Discord RPC) were not run end-to-end.
- **Baseline tests in `../Stillwave`.** That folder had no `node_modules`;
  after `npm ci --ignore-scripts` there, its own test files pass (3 score
  tests + 1 social scenario).

## Warnings seen

One compiler warning remains: unused `static RENDERER_RE` in
`src-tauri/src/ytmusic.rs:226`. It is dead code only and does not affect
behaviour.
