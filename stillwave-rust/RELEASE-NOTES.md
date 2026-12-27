# Stillwave 3.1.3 for Windows x64

- Stillwave preloads up to 192 KiB from the start of likely tracks, including the first search result. That lets playback begin while the rest downloads.
- Interrupted transfers can reconnect at the last received byte. The player also handles servers that send the track in several smaller ranges or ignore a request to resume.
- When a server sends the entire track again, Stillwave checks it against the portion already playing before joining the two.
- The player asks for the track size when it is missing so seeking works during playback. Streams that provide no size at all need to finish downloading before playback starts.

A first play can still take time if the opening has not been buffered. Availability depends on the provider.
