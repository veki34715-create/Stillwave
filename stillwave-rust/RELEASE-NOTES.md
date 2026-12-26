# Stillwave 3.0.0 for Windows x64

Download **Stillwave_3.0.0_x64-setup.exe** for a per-user installation or extract **Stillwave_3.0.0_x64-portable.zip** and run Stillwave.exe. Quit earlier versions first. Microsoft Edge WebView2 is required. The binaries are unsigned.

## Changes

- The Rust and Tauri application is now the sole Windows build. The previous Electron and Python implementation remains accessible at tag v2.0.
- Playback progress updates the footer independently of the rest of the interface. The floating player receives continuous time updates while the main window is hidden.
- Rust borrows catalog and playlist metadata directly from parsed responses. The lyric index is processed one record at a time, and disk cache writes use buffered serialization with separate temporary files.
- Audio streaming avoids allocating new paths per chunk. The build skips unused static and dynamic library outputs.

## Compatibility and checks

The WebView2 profile identifier, CSS, player controls and cloud schema are retained. The interface still runs React and the package includes yt-dlp. Local acoustic alignment still lacks an ONNX runtime. Lyric timing depends on the selected source. Online availability varies by provider.

47 Rust unit tests, 4 HTTP integration tests and 4 JavaScript tests passed. Windows checks covered local WAV import, playback, seeking, pause and live catalog search. The installer payload was checked against the portable binaries. The installation flow, every external provider, live account synchronization and Discord were not fully tested.

## Windows playback measurements

Two short runs per version, each with a fresh profile, the same silent 90-second local WAV, WebView2 debugging enabled and the On this device view open. Each sample covers 10 seconds. CPU is summed process time as a percentage of one logical core for processes present at both endpoints. Memory is total process-tree private bytes at the end of each interval, including WebView2. Background activity and startup work varied.

| Version | Playback CPU | Playback MiB | Paused CPU | Paused MiB |
| --- | --- | --- | --- | --- |
| 2.0 run 1 | 7.50% | 290.1 | 0.47% | 305.0 |
| 3.0 run 1 | 3.12% | 383.9 | 1.09% | 337.0 |
| 3.0 run 2 | 2.50% | 270.4 | 0.47% | 290.8 |
| 2.0 run 2 | 5.00% | 286.9 | 0.62% | 319.5 |

Playback CPU was lower in both trials. Memory and paused CPU varied. These measurements do not establish lower overall RAM, battery consumption or a ranking against other players.
