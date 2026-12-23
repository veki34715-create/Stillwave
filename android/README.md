# Stillwave for Android

[Download the signed APK](https://github.com/veki34715-create/Stillwave/releases/download/v1.5.1/Stillwave-1.5.1-android.apk) · [Release notes and checksums](https://github.com/veki34715-create/Stillwave/releases/tag/v1.5.1)

## Install

1. Open the link above on an Android 8.0 or newer device with an up-to-date Android System WebView. The APK contains no architecture-specific native libraries.
2. Open the downloaded APK. If Android prompts, allow your browser or file manager to install this app. You can turn the permission off again after installation.
3. Tap **Install**, then **Open**. Use **Add music** to choose audio in the Android document picker. If Recent is empty, choose Downloads or another folder from the side menu. Long-press to select multiple songs in supported file managers, then tap **Select**.

The optional GitHub card opens the repository in a browser. Close it with × to hide it across restarts. The project and official releases stay available under **You**.

<img src="../docs/android-home.png" width="270" alt="Stillwave on Android 15 with the GitHub prompt dismissed">

## Follow YouTube

Open **Home > Follow YouTube > Open notification access** and choose **Stillwave lyrics**. This optional Android permission grants broad notification access. Stillwave does not process notification content. It checks active media sessions for YouTube and YouTube Music metadata and playback position while the Follow screen is visible. You can revoke access from **Follow settings** or Android Settings.

Start a track in the YouTube Music or YouTube app and return to Stillwave. Searches and cloud track links also open the Follow screen behind the other app. Import a timed lyric file or enable online lookup in Follow settings. The lyrics follow Android's timeline, including pauses and track changes. The timing adjustment is saved per song. Line-only lyrics use estimated word positions.

Audio, seeking and transport controls stay in the source app. This requires the source app to keep playing in the background and report a timeline to Android. Browser tabs are unsupported.

## How it works

The APK includes a mobile React interface served from its own assets, an Android MediaPlayer service, a MediaSession, lock-screen controls, a notification and handling for audio focus and headphone disconnection. The library stores references to files selected through Android's document picker, alongside metadata and compressed cover thumbnails. Removing a song from Stillwave leaves the original file alone. Moving or deleting originals can make entries unavailable. Some cloud file providers may need a connection.

Playlists, bookmarks, likes, recent tracks and imported lyrics stay in the local app profile on this phone. Sign in under **You** to read your Stillwave desktop playlists, likes and history under **Library → Cloud**. The account features use the same Supabase project as the desktop app. Local files are never uploaded via library sync.

Online lyrics matching is off by default. Turn it on under **You** to send artist, title, album and duration to LRCLIB and Better Lyrics when opening Lyrics. Availability and timing vary. A personal TTML, LRC, QRC, SRT, RichSync or text file can also be imported from the player.

This release focuses on local playback. YouTube Music opens externally. Desktop yt-dlp streaming, streaming downloads, third-party playlist URL import, social listening rooms, Discord, desktop equalizer and floating windows are not bundled in the Android APK.

## Build and sign

Use JDK 17, Android SDK Platform 35, Android SDK Build Tools 35.0.0, Node 22.12+ and Python 3.10+. Set JAVA_HOME and ANDROID_HOME. Install JavaScript dependencies from the repository root with `npm ci --ignore-scripts`. Create your own signing keystore outside this checkout with key alias `stillwave`. Use a PKCS12 keystore with a single password. Set SW_KEYSTORE to its absolute path and SW_KEY_PASS to the password from your secret manager. Run `python android/build.py` from the repository root. The script packages the Vite assets, compiles Java and DEX, aligns and signs the APK, then checks it with apksigner.

Keep a secure backup of your signing key. An APK signed with a different key cannot update the official installation in place. Never commit keystores or credentials.

The emulator check installs the signed package on Android 15. Run `python android/smoke.py` only with a fresh test emulator connected and adb on PATH. It adds a silent WAV fixture in Downloads and checks the launch, library and background session. The desktop app and local development server are not required.
