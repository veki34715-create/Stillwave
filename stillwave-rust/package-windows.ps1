param([string]$MakeNsis = "makensis.exe")
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $version = (Get-Content package.json -Raw | ConvertFrom-Json).version
    $binary = Get-Item src-tauri/target/release/stillwave.exe
    if ($binary.VersionInfo.ProductVersion -ne $version) { throw 'Rebuild the release binary first' }
    $helper = Get-Item src-tauri/target/release/yt-dlp.exe
    if ((Get-FileHash $helper).Hash -ne 'AC8ABEF21E2C2A6A341CFF7969B05497AAD40390B22BEB5AB1BD1CDCF8792DF5') { throw 'Unexpected yt-dlp build' }
    $folder = New-Item -ItemType Directory -Force "release/portable-$version"
    Copy-Item $binary "$folder/Stillwave.exe"
    Copy-Item $helper "$folder/yt-dlp.exe"
    Copy-Item LICENSE "$folder/LICENSE.txt"
    Copy-Item installer/README-PORTABLE.txt,installer/THIRD-PARTY-NOTICES.txt $folder
    $files = 'Stillwave.exe','yt-dlp.exe','LICENSE.txt','README-PORTABLE.txt','THIRD-PARTY-NOTICES.txt' | ForEach-Object {Join-Path $folder $_}
    Compress-Archive -LiteralPath $files -DestinationPath "release/Stillwave_${version}_x64-portable.zip" -Force
    & $MakeNsis /V2 installer/stillwave.nsi
    if ($LASTEXITCODE -ne 0) { throw 'Installer build failed' }
    Get-Item "release/Stillwave_${version}_x64-setup.exe"
} finally { Pop-Location }
