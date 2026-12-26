# Stillwave 3.1.0 for Windows x64

## Private listening parties

Sign in, publish a listening profile and open **Friends → Start party**. Copy your invitation and send it privately. Everyone else opens **Friends**, pastes the code and chooses **Join**. Use version 3.1.0 on every device.

The code field and Join button stay inside the invitation form and stack on narrow panels.

Everyone sees the roster. The leader controls each session separately. New arrivals start in **Listen only**.

| Access | What a member can do |
| --- | --- |
| Listen only | Follow the shared player |
| Half | Pause only |
| Full | Play, pause, skip, select an online track, seek and adjust party volume |
| Custom | Choose play, pause, skip, seek and volume individually. Selecting a different track requires both play and skip. |

Volume applies to the app on every connected device. Check your volume before joining. The leader owns the queue and can revoke permissions or end the party. Rejoining creates a fresh session. Only the leader sees the invitation in the party panel. Anyone who receives the code can forward it. End the party and start another one to replace it.

The leader checks incoming commands and broadcasts playback updates over Supabase Realtime. Each listener obtains the track independently. Position correction compensates for network delay, buffering and playback speed. Network conditions, device output latency and regional availability can affect sync. Local files are excluded.

## Playback and installation

This release also includes first-play fixes for provider availability timing, stalled transfers, media types and retries. The app can open YouTube Music or use a local copy if streaming fails.

Choose the Windows installer or extract the portable ZIP with yt-dlp.exe beside Stillwave.exe. Windows 10 or 11 x64 with WebView2 is required. The installer is unsigned.
