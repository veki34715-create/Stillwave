# Stillwave 3.0.0 for Windows x64

Download **Stillwave_3.0.0_x64-setup.exe** for a per-user installation or extract **Stillwave_3.0.0_x64-portable.zip** and run Stillwave.exe. Quit earlier versions first. Microsoft Edge WebView2 is required. The binaries are unsigned.

> **Online playback caveat** — YouTube Music returned HTTP 403 during final live search testing after earlier successful requests. Cached search results and local playback worked. Fresh searches and online playback may be unavailable while the provider refuses requests. End-to-end streaming is unverified.

## Changes

- The Rust and Tauri application is now the sole Windows build. The previous Electron and Python implementation remains accessible at tag v2.0.
- Playback progress updates the footer independently of the rest of the interface. The floating player receives continuous time updates while the main window is hidden.
- Rust borrows catalog and playlist metadata directly from parsed responses. The lyric index is processed one record at a time, and disk cache writes use buffered serialization with separate temporary files.
- Audio streaming avoids allocating new paths per chunk. The build skips unused static and dynamic library outputs.

## Compatibility and checks

The WebView2 profile identifier, CSS, player controls and cloud schema are retained. The interface still runs React and the package includes yt-dlp. Local acoustic alignment still lacks an ONNX runtime. Lyric timing depends on the selected source. Online availability varies by provider.

47 Rust unit tests, 4 HTTP integration tests and 4 JavaScript tests passed. Windows checks covered local WAV import, playback, seeking, pause, bookmarking and cached catalog search. Floating controls opened and closed in three consecutive cycles, taking 0.6 to 5.4 seconds to open. The installer payload was checked against the portable binaries. The installation flow, every external provider, live account synchronization and Discord were not fully tested.

## Windows playback measurements

Two baseline runs and one final release run, each with a fresh profile, the same silent 90-second local WAV, WebView2 debugging enabled and the On this device view open. Each sample covers 10 seconds. CPU is summed process time as a percentage of one logical core for processes present at both endpoints. Memory is total process-tree private bytes at the end of each interval, including WebView2. Background activity and startup work varied.

| Version | Playback CPU | Playback MiB | Paused CPU | Paused MiB |
| --- | --- | --- | --- | --- |
| 2.0 run 1 | 7.50% | 290.1 | 0.47% | 305.0 |
| 2.0 run 2 | 5.00% | 286.9 | 0.62% | 319.5 |
| 3.0 final | 2.66% | 296.2 | 0.47% | 316.2 |

Playback CPU was lower in this sample. Earlier development builds varied considerably. These measurements do not establish lower overall RAM, battery consumption or a ranking against other players.
