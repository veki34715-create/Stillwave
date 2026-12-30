# Stillwave 3.1.5 for Windows

[Download the Windows x64 installer or portable ZIP](https://github.com/veki34715-create/Stillwave/releases/latest) · [Build from source](stillwave-rust/README.md) · [Changes](stillwave-rust/RELEASE-NOTES.md)

Stillwave is a desktop music player with optional accounts. It uses Rust and Tauri 2 for the desktop shell, local service, catalog, imports and audio delivery. The React interface runs in Microsoft Edge WebView2. Keep the bundled yt-dlp.exe beside Stillwave.exe.

![Stillwave home](docs/home.png)

See [memory measurements](stillwave-rust/MEMORY.md) for a comparison of large libraries and minimized playback with version 3.1.4.

## Listening

Press / to search, then Enter. Click a cover to play or an artist name to open a profile. Use the track menu to manage playlists and the queue. Open **On this device** to add local audio. Use **B** to save a position and **Saved moments** to revisit it.

Open Lyrics to choose a source or seek by clicking a timed word. Timing and coverage vary by provider. Studio includes an equalizer, playback speed, sleep timer and section looping. Minimizing the window can show floating controls.

## Listening parties

Open Friends with a signed-in listening profile. Choose Start party, then copy and privately share the invite. Paste a code and choose Join to listen. The leader assigns Listen only, Half (pause only), Full, or Custom controls per session. Party volume affects every participant. The [release notes](stillwave-rust/RELEASE-NOTES.md) describe all controls.

Rooms use encrypted Realtime broadcasts. The leader verifies commands against permissions for each session key. Display names are labels supplied by the app and do not independently prove account ownership. Treat the invitation as a shared secret. The leader must stay connected. A party supports up to 64 sessions and removes inactive guests after about 16 seconds. Clients need individual access to the same online media.

## Accounts and privacy

Guest libraries and offline copies stay in the local WebView2 profile. Optional cloud accounts support library sync, friends and listening rooms. Online searches, playback and lyric lookups send relevant identifiers or track metadata to external providers. Use only material you have permission to access.

To self-host the account service, apply [schema.sql](schema.sql) followed by [social.sql](stillwave-rust/social.sql) to a dedicated Supabase project. Configure the client URL and publishable key in stillwave-rust/cloud.jsx. Keep service keys out of the application.

## Upgrading

Quit Stillwave before installation. Windows 10 or 11 x64 and WebView2 are required. The installer is unsigned. It retains the v2 application identifier and profile paths. Back up your profile before upgrading. For the previous Electron and Python sources, see [tag v2.0](https://github.com/veki34715-create/Stillwave/tree/v2.0).

[MIT license](LICENSE) · [Third-party notices](stillwave-rust/installer/THIRD-PARTY-NOTICES.txt)
