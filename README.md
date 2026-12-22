# Stillwave

[Download for Windows x64](https://github.com/veki34715-create/Stillwave/releases/latest) · [MIT license](LICENSE) · [Report an issue](https://github.com/veki34715-create/Stillwave/issues)

Stillwave is a desktop music player with no ads, subscription or account setup. Search YouTube Music, explore an artist's discography, save playlists and follow lyrics as you listen.

![Stillwave home screen](docs/home.png)

## Install on Windows

1. Download the x64 setup executable from [Releases](https://github.com/veki34715-create/Stillwave/releases).
2. Run the installer and choose the installation directory. The installer is unsigned, so Windows may display a publisher warning. To check the download, compare the output of the following command with the release's SHA256SUMS.txt file.

       Get-FileHash .\Stillwave-Setup-1.0.0-x64.exe -Algorithm SHA256

3. Open Stillwave from the Start menu. An internet connection is required. The installer bundles Electron, Python, Node.js, yt-dlp and audio decoding libraries. No separate development tools are needed.

## Desktop data and privacy

Library data is local to your desktop profile. It does not sync with the browser edition. The desktop app starts a private service on 127.0.0.1 port 48723 and stops it when the window closes. If startup fails, check that port and the service.log file under %APPDATA%\Stillwave.

Tracks are prepared on demand. A first play may take several seconds. The desktop edition uses WebM audio and PyAV for local decoding. Close Stillwave before clearing %APPDATA%\Stillwave\music-cache. Clearing this folder removes cached audio, metadata, lyrics and the alignment model while keeping your library.

## Build the Windows app

Use a fresh checkout on Windows x64 with Python 3.14 x64, Node.js 24 x64, npm and PowerShell. Run the following in the project root.

    .\build-desktop.ps1

The script installs locked JavaScript dependencies, builds the React client, verifies the embedded Python archive, installs the music service and builds the NSIS installer in release. The unpacked app is in release/win-unpacked. For a live desktop test, close the app first, install Playwright with python -m pip install playwright and run python test_desktop.py. This test uses an isolated profile, restricts PATH to Windows system directories, and checks playback and lyric highlighting.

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

Press / to search, then Enter. Click a cover to play or an artist name to open the profile. Use the three dots to add to queue, view an album, or toggle playlist membership. The microphone opens lyrics. Click a line to seek. Space toggles playback when focus is outside a button or input. Escape closes overlays.

The home selection and three editable starter playlists are curated. Likes, follows, saved albums, playlists, recent plays, volume and theme live in the current profile's local storage for this origin. There is no cross-device sync.

## Providers and limitations

- ytmusicapi supplies search, artwork, artist profiles and discographies. Missing photos, metadata, region restrictions and unavailable tracks depend on the provider. Searches and media requests go to external services.
- yt-dlp with Node and FFmpeg prepares the selected recording before playback. First play can take time. Cancel stops waiting for playback but an in-progress cache job can finish. Older audio files are eligible for cleanup after 24 hours on a subsequent download. Stop the app and delete .cache to clear local metadata, audio, model and lyric files. If extraction breaks, check the installed yt-dlp version and upstream status.
- LRCLIB receives track and artist names. Stillwave selects synced results within five seconds of the audio duration. English-looking tracks under 15 minutes use a local CTC alignment pass with the quantized Xenova/wav2vec2-base-960h ONNX model from Hugging Face (about 95 MB on first use, SHA-256 checked). FFmpeg decodes mono 16 kHz audio. The algorithm matches the lyric spelling to acoustic scores in each line. Timestamps are estimates. Vocals, instrumental sections, alternate recordings and inaccurate line times can produce errors. Other tracks or skipped lines use line timing when available. No timed result means lyrics are unavailable.
- The player is independent of Spotify, Apple and YouTube. No public hosting, redistribution service or catalog rights are included.

## Checks

Run python -m unittest test_timing with the virtual environment active. For the live smoke test, install playwright in the same environment, have Edge installed and start the server, then run python test_ui.py. It uses a fresh browser context, plays a real track, and writes desktop, mobile and artist screenshots. Provider changes can affect this test.


## Contributing

Issues and pull requests are welcome. Include the app version and steps to reproduce playback problems. Keep personal data, media files, tokens and local caches out of reports and commits. Run the timing tests and build the client before submitting changes.

## License

Stillwave code is released under the [MIT license](LICENSE). Third-party software retains its own licenses. The distribution includes license notices for the bundled runtimes, React, Lucide, Manrope and Python packages. YouTube Music is an external proprietary catalog. The code license does not grant rights to recordings, images, lyrics or model weights. Use content you have permission to access and follow the relevant provider terms.
