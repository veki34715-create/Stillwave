# Stillwave 3.1.5 for Windows x64

- Large lists now render the visible songs and a small scroll buffer. Cover images load as needed.
- The main window asks WebView2 to use less memory while minimized. Local playback and floating controls remain available.
- Stillwave keeps up to six speculative audio openings in memory and closes the unused lookup helper after eight seconds. Some songs may take longer to start after idle time.

In a synthetic 2,000-song library test, private resident memory across the app's processes fell from 227 MB to 131 MB. Home stayed near 114 MB. Results vary by device and workload. See the [benchmark and limitations](https://github.com/veki34715-create/Stillwave/blob/v3.1.5/stillwave-rust/MEMORY.md).

Quit Stillwave before updating. Choose the Windows x64 installer or extract the portable ZIP into its own folder. The builds are unsigned and require WebView2. Source code and SHA-256 checksums are attached.
