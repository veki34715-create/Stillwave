# Stillwave 3.1.1 for Windows x64

- Stillwave now retries a stream that sends too little data to start playback, even when the connection stays open.
- Prefetched audio waits for the server to confirm the next part of the track. If the server rejects the requested range, Stillwave can restart the download without mixing old and new audio.
- During solo playback, the player tries to resume a stalled stream once from the last position. Artist spotlight requests also have a time limit.
- The Friends tab keeps the party code field and Join button inside the invitation form on narrow screens.

Tracks that the provider declines may still be unavailable.
