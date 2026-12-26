# Performance and size — measured values

Measured on the build machine on 2026-12-26 (Windows x64, release profile with
`strip = true`, `lto = "thin"`). Values are file sizes from `ls -l` and test
durations from `cargo test`; nothing below is estimated.

| Metric | Value |
| --- | --- |
| Main executable `stillwave.exe` | 15,779,328 bytes (~15.0 MiB) |
| Bundled `yt-dlp.exe` | 23,676,803 bytes (~22.6 MiB) |
| Installer `Stillwave_1.4.4_x64-setup.exe` | 27,376,308 bytes (~26.1 MiB) |
| Portable ZIP `Stillwave_1.4.4_x64-portable.zip` | 28,913,936 bytes (~27.6 MiB) |
| Rust unit tests (44) | 2.73 s |
| Rust HTTP integration test (4) | 0.17 s |
| Frontend tests (4, `node --test`) | 1.65 s |

The Rust executable is self-contained apart from the system WebView2 Runtime
and the `yt-dlp.exe` sidecar. There is no Electron runtime, no Chromium bundle
inside the installer, and no Python process.

## Not measured here

- Cold/warm app launch time, window-ready time, idle and playback memory, CPU
  use: the sandbox could not create a WebView2 window (`HRESULT 0x8000FFFF`), so
  no running-app numbers exist. `PERFORMANCE.md` lists only what could be
  measured; a side-by-side launch/memory comparison with the Electron build
  remains to be done on a normal desktop.
- First-audio time, seek latency, cache hit rate: the local streaming and cache
  logic is covered by unit and HTTP tests (byte ranges, prefetch, cancellation),
  but wall-clock playback timings need a running window and an audio device.

## Design choices that affect performance

- Progressive cache: first 256 KiB prefetched as a prefix, playback can start
  once ~12 KiB are on disk, shared across requests and players.
- `reqwest` uses `rustls` (no OpenSSL dependency).
- Release binary is stripped with thin LTO and 4 codegen units.
- The frontend is unchanged from v1.4.4 and Vite-tree-shaken at build time.
