# Stillwave 1.4.4 — Rust + Tauri 2 edition

This folder is the Windows x64 Rust port of Stillwave v1.4.4. The Electron main
process and the Python backend are replaced by a Rust Tauri 2 shell
(`src-tauri/src/lib.rs`) and a Rust local HTTP service (`server.rs`,
`playback.rs`, `providers.rs`, `ytmusic.rs`, `imports.rs`, `timing.rs`). The
React interface, CSS, assets, parsers and cloud code are the original v1.4.4
files, built by Vite. There is no Electron, Node or Python at runtime.

Release files in `release/`:

- `Stillwave_1.4.4_x64-setup.exe` — per-user installer (no admin prompt)
- `Stillwave_1.4.4_x64-portable.zip` — unzip and run `Stillwave.exe`
- `Stillwave-1.4.4-source-rust.zip` — source snapshot
- `SHA256SUMS.txt` — SHA-256 checksums
- `THIRD-PARTY-NOTICES.txt` — bundled `yt-dlp.exe` (Unlicense) and libraries

Build and test (from `stillwave-rust/`):

```bash
npm install
npm test                                  # 4 frontend tests
npm run build                             # Vite build -> dist/
npm run dev                               # vite build + tauri dev
cd src-tauri && cargo test --offline      # 44 unit + 4 HTTP integration tests
cargo build --release --offline
```

Installer from source: `CI=true npm run tauri build`, or run `makensis
stillwave.nsi` in `installer/` with NSIS 3.13 (the script writes
`release/Stillwave_1.4.4_x64-setup.exe` and bundles the release binary plus
`yt-dlp.exe`). `yt-dlp.exe` sits next to `Stillwave.exe` and is supervised by
`source.rs`; it is the one external binary kept beside the Rust code.

Environment variables: `STILLWAVE_DATA`, `STILLWAVE_CACHE`, `STILLWAVE_PORT`,
`STILLWAVE_TEST_PROFILE=1`, `STILLWAVE_YTDLP`, `STILLWAVE_WEBVIEW_DATA`.
Default data folder: `%APPDATA%\Stillwave`. Default local port: `48723`.
The local service binds to `127.0.0.1` and requires the per-launch
`x-stillwave` key on private routes; audio range requests are served without
the key.

Checks, verification limits and open gaps: `PARITY-REPORT.md`,
`TEST-REPORT.md`, `PERFORMANCE.md`. Moving from Electron and rolling back:
`MIGRATION-ROLLBACK.md`. Release summary: `RELEASE-NOTES.md`.

> **Not verified in the build environment:** the GUI could not create a
> WebView2 window in the sandbox, so visual parity, audio playback, live
> provider calls and the installer wizard were not exercised here. See
> `PARITY-REPORT.md` for the manual checklist. The build is unsigned.

The rest of this file is the original v1.4.4 feature description.

---

# Stillwave

[Download for Windows x64](https://github.com/veki34715-create/Stillwave/releases/latest) · [MIT license](LICENSE) · [Report an issue](https://github.com/veki34715-create/Stillwave/issues)

Stillwave is a desktop music player with no ads or subscription and optional cloud accounts. Search YouTube Music, explore an artist's discography, save playlists and follow lyrics as you listen.

![Stillwave home screen](docs/home.png)

## New in 1.4

**Lyrics sources.** Open Lyrics to check Better Lyrics (TTML and QQ Music), NetEase, KuGou, YouTube Music and Lyrics.ovh in addition to AMLL and LRCLIB. The selector lists successful matches with timing detail. When YouTube supplies a credit such as Musixmatch, the menu shows it. Auto prioritizes imported lyrics, then word-level sources, followed by timed lines and plain text. A stored choice takes precedence when available. External catalogs can lack a song, match another version, return partial results, or change availability. The Better Lyrics integration uses only publicly cached results.

Opening Lyrics on an online song sends relevant title, artist, album, duration or video ID to these providers for matching. Results are cached on the device. Local files skip provider lookups. The GitHub-based AMLL catalog, local alignment and LRCLIB still run independently. See [Better Lyrics providers](https://docs.betterlyrics.org/docs/providers) and [cache access](https://docs.betterlyrics.org/docs/authentication).

**Saved moments.** Press B to bookmark the playhead. Reopen Saved moments from the sidebar to play from that point. The last 200 bookmarks, with a matching line when available, are saved in the current account's local browser storage. Press R to set A, R again at least half a second later to loop, then R to clear. These keys yield to any custom bindings. Both tools are also in the expanded player.

**Faster starts.** The home page can display the last successful result while refreshing. Stillwave retries busy preparation slots for up to six likely tracks, reserves one extra worker for pointer or keyboard intent, and serves prepared opening bytes directly from memory. Actual first-play time depends on provider readiness and network speed.

## Library and player

- **Lyrics** automatically checks the [AMLL community collection](https://github.com/amll-dev/amll-ttml-db) for a title and artist match with plausible timing. The metadata index and matching TTML files are retrieved from GitHub and cached locally. Select LRCLIB or import your own TTML, enhanced LRC, QRC, SRT, RichSync JSON or plain text. The [Braccato parsers](https://github.com/better-lyrics/braccato) handle structured formats. Timed syllables drive the word highlight. Translations and romanization depend on the source. Local files, source preferences and timing adjustments stay on this device. Use Forget file to remove an imported lyric.
- **Floating player** appears automatically when you minimize Stillwave. Drag the song title to move it. Scrub the progress bar to seek, scroll over the artwork or controls to adjust volume, or click the artwork to reopen Stillwave. Use previous, play/pause and next without restoring the window. Turn off **Settings → Floating player on minimize** to keep it hidden. Restoring Stillwave hides it until the next minimize.
- **Mini player** opens an always-on-top lyrics window from Lyrics or Now playing. Escape restores the main window.
- **Sound & settings** includes a five-band equalizer, speed with optional pitch following, sleep timer, output selection when exposed by the system, appearance options, keyboard bindings, autoplay, optional queue restoration, cache controls and a manual GitHub release check. Discord sharing is off by default. It requires a Discord application ID and the desktop client and sends the song title and artist to Discord.
- **Library** supports public YouTube playlists, search and sorting inside lists, renaming and sharing playlists as .stillwave files, queue editing, song links, history in Discover and track radio. Daily mixes rotate seeds from your library and home picks, then request recommendations from YouTube Music.
- **On this device** stores local music and intentional offline copies in IndexedDB under the current account or guest profile. Only save music you have permission to keep. These copies persist separately from the temporary streaming cache. Remove copies individually from the song menu. Local file names are excluded from cloud library history and social sharing.
- **Friends** requires a signed-in account. Publishing a separate handle and bio makes them searchable by signed-in users. The profile is optional. Only mutual friends can read a live room. Starting a room shares the song ID, title, artist, position and play state with them. A guest streams their own audio and periodically corrects the position. Playback can drift with network latency and device clocks. When an app exits unexpectedly the last snapshot can remain stored, but friends lose read access after 16 seconds with synchronized clocks. Removing the profile removes its connections and room.

Stillwave uses independent player code and services. It does not use Liner servers, accounts or assets. The Windows build does not provide Google/YouTube account sign-in, a shared editable room queue, a macOS Touch Bar integration, or automatic binary updates.

## Word timing and playback

Open the microphone icon during playback. The lyrics view follows the playhead with a gradual word highlight. Click a word to seek to it, or turn on **Times** to see start times to hundredths of a second. Display precision does not guarantee timing accuracy. Scroll to browse and choose **Live** to resume following the song. Use **−** and **+** to adjust the lyrics by 0.1 seconds and click **Sync** to reset. Offsets stay on this device for each track.

For faster starts, Stillwave may fetch up to 256 KiB from the opening of a likely track into memory. The buffer holds up to 30 selections. Playback resumes from that point and saves the full recording to the local cache. Normal queue playback also buffers the next track. First plays can take longer while the provider prepares audio.

## Install on Windows

Choose a dedicated installation directory separate from source code and personal files. To run without installing, extract the portable ZIP to a new folder and launch Stillwave.exe. It stores data in your Windows profile.

1. Download the x64 setup executable from [Releases](https://github.com/veki34715-create/Stillwave/releases).
2. Run the installer and choose the installation directory. The installer is unsigned, so Windows may display a publisher warning. To check the download, compare the output of the following command with the release's SHA256SUMS-1.4.4.txt file.

       Get-FileHash .\Stillwave-Setup-1.4.4-x64.exe -Algorithm SHA256

3. Open Stillwave from the Start menu. An internet connection is required for streaming and cloud features. The installer bundles Electron, Python, Node.js, yt-dlp and audio decoding libraries. No separate development tools are needed.

## Queue and playlist tools

- Open Queue to shuffle only the upcoming tracks, remove duplicates while keeping the current song, or undo the last queue edit before changing tracks.
- Select **Stop after song** to pause at the end of the current track. Starting another song or setting a loop cancels this one-time option.
- **Save as playlist** keeps the queue order and excludes local files. **Duplicate** creates a separate copy of a playlist. **Queue all** and **Shuffle play** use the current filtered list.
- In Friends, preview your name and bio before publishing. Filter for mutual friends, incoming requests or live rooms. Publishing a profile does not share playback.

## Accounts and playlist imports

Open **Sign in → Create account**. Use a unique username of 3–30 letters, numbers or underscores and a password of 10–70 characters. Store it safely. There is no email recovery. Sign in on a second device with the same username and password. **Settings → Copy guest library** adds guest items to the current account without removing the originals.

Choose **Import playlist** in the sidebar. Paste a public Spotify, Apple Music or SoundCloud playlist link. The app searches YouTube Music for each visible track and checks the title, artist and duration when available. Choose **Review uncertain matches** to select substitutes or search for a different version. Only selected songs are imported, in source order. The resulting playlist is a snapshot. Private playlists, some shortened links and tracks omitted from public previews may be unavailable. Check the visible track count before importing.

## Desktop data and privacy

Guest data stays in the current profile. Signed-in libraries sync through Supabase, including likes, listening history, saved albums, followed artists and playlists. Account data is cached locally per user, including after sign-out. Use separate Windows profiles on shared computers. A signed-in client checks for changes when focused and every 20 seconds. Audio files and the alignment model stay on device. The desktop app starts a private service on 127.0.0.1 port 48723 and stops it when the window closes. If startup fails, check that port and the service.log file under %APPDATA%\Stillwave.

Stillwave resolves likely selections in advance and buffers the next track during normal queue playback. A new play can still take several seconds when the provider delays access to audio. The desktop edition uses WebM audio and PyAV for local decoding. Close Stillwave before clearing %APPDATA%\Stillwave\music-cache. Clearing this folder removes cached audio, metadata, lyrics and the alignment model while keeping your library.

## Build the Windows app

Use a fresh checkout on Windows x64 with Python 3.14 x64, Node.js 24 x64, npm and PowerShell. Run the following in the project root.

    .\build-desktop.ps1

The script installs locked JavaScript dependencies, builds the React client, verifies the embedded Python archive, installs the music service and builds the NSIS installer in release. The unpacked app is in release/win-unpacked. For a live desktop test, close the app first, install Playwright with python -m pip install playwright and run python test_desktop.py. This test uses an isolated profile, restricts PATH to Windows system directories, and checks playback and lyric highlighting.

## Hosting your own account service

For an independent deployment use a dedicated Supabase project, run [schema.sql](schema.sql) then [social.sql](social.sql) once each and configure username-based signup with email confirmation disabled. The client maps usernames to synthetic addresses under accounts.stillwave.invalid. No mailbox is involved. Replace the project URL and publishable key in cloud.jsx and the matching connect-src origin in server.py. Never bundle a service-role key. The database enforces ownership through row-level security and limits each library section to 4 MiB.

## Run the browser edition from source

Install Python 3.14, Node.js 24 with npm, and FFmpeg including ffprobe. Ensure all are on PATH. On Windows double-click Stillwave.cmd. It creates a virtual environment and builds the client on first use. Leave the server window open and visit http://127.0.0.1:8787 in Edge or Chrome. Stop the server with Ctrl+C.

For manual setup on other platforms run the following in the project directory.

    python3 -m venv .venv
    source .venv/bin/activate
    python -m pip install -r requirements.txt
    npm ci
    npm run build
    python launch.py

Rebuild after editing the client. The app serves dist through FastAPI. Use npm start with the virtual environment active to run without opening a browser.

## Use

Press / to search, then Enter. Click a cover to play or an artist name to open the profile. Use the three dots to add to queue, view an album, or toggle playlist membership. The microphone opens lyrics. Click a word to seek. Space toggles playback when focus is outside a button or input. Escape closes overlays.

The home selection and three editable starter playlists are curated. Likes, follows, saved albums, playlists, recent plays, volume and theme live in the current profile's local storage for this origin. Volume and theme remain device preferences.

## Providers and limitations

- ytmusicapi supplies search, artwork, artist profiles and discographies. Missing photos, metadata, region restrictions and unavailable tracks depend on the provider. Searches and media requests go to external services.
- yt-dlp with Node prepares the selected audio. The player starts as bytes arrive. First play can take time. Cancel stops waiting for playback but an in-progress cache job can finish. Older audio files are eligible for cleanup after 24 hours on a subsequent download. Stop the app and delete .cache to clear local metadata, audio, model and lyric files. If extraction breaks, check the installed yt-dlp version and upstream status.
- LRCLIB receives track and artist names. Stillwave selects synced results within five seconds of the audio duration. English-looking tracks under 15 minutes use a local CTC alignment pass with the quantized Xenova/wav2vec2-base-960h ONNX model from Hugging Face (about 95 MB on first use, SHA-256 checked). FFmpeg decodes mono 16 kHz audio. The algorithm matches the lyric spelling to acoustic scores in each line. Timestamps are estimates. Vocals, instrumental sections, alternate recordings and inaccurate line times can produce errors. When only line timing is available, Stillwave estimates individual word starts from the line length and labels them as estimates. No timed result means lyrics are unavailable.
- The player is independent of Spotify, Apple, SoundCloud and YouTube. No public hosting, redistribution service or catalog rights are included.

## Checks

Run `node --test test_score.js` and `python -m unittest test_imports test_timing test_playback test_providers` with the virtual environment active. For the live smoke test, install playwright in the same environment, have Edge installed and start the server, then run `python test_ui.py` and `python test_studio.py`. It uses a fresh browser context, plays a real track, and writes desktop, mobile and artist screenshots. Provider changes can affect this test.

## Contributing

Issues and pull requests are welcome. Include the app version and steps to reproduce playback problems. Keep personal data, media files, tokens and local caches out of reports and commits. Run the timing tests and build the client before submitting changes.

## License

Stillwave code is released under the [MIT license](LICENSE). Third-party software retains its own licenses. The distribution includes license notices for the bundled runtimes, React, Lucide, Manrope and Python packages. YouTube Music is an external proprietary catalog. The code license does not grant rights to recordings, images, lyrics or model weights. Use content you have permission to access and follow the relevant provider terms.

Run `node test_social.mjs` to check room access and friend policies against a temporary PGlite database.
