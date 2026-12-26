# Windows x64 build

Run these commands from stillwave-rust in PowerShell with Node 24, npm, stable Rust MSVC, Visual Studio C++ Build Tools, WebView2 and NSIS on PATH. Use the Windows x64 yt-dlp.exe from the Stillwave 3.0.0 portable package or the matching yt-dlp 2026.12.06 release. The packaging script checks its SHA-256.

```powershell
New-Item -ItemType Directory -Force src-tauri/binaries
Copy-Item (Get-Command yt-dlp.exe).Source src-tauri/binaries/yt-dlp-x86_64-pc-windows-msvc.exe
npm ci
npm test
npm run build
cargo test --manifest-path src-tauri/Cargo.toml --release --locked
cargo build --manifest-path src-tauri/Cargo.toml --release --locked
./package-windows.ps1
```

The installer and portable archive appear in release/. Pass -MakeNsis with the path to makensis.exe if needed. Vite builds the two HTML entry points and copies public/bridge into dist/. Cargo embeds dist/ in the desktop executable. Rebuild the frontend before compiling UI changes.

For isolated testing use separate STILLWAVE_DATA, STILLWAVE_CACHE and STILLWAVE_WEBVIEW_DATA paths and an unused STILLWAVE_PORT. Quit any other running instance first. The default profile uses %APPDATA%\Stillwave for shell state and music-cache and %LOCALAPPDATA%\com.stillwave.desktop for WebView2.
