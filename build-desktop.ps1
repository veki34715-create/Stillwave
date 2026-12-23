$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
function Invoke-Checked {
    param([string]$Program,[string[]]$Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program exited with $LASTEXITCODE" }
}
Invoke-Checked npm.cmd @('ci')
Invoke-Checked node @('node_modules/electron/install.js')
Invoke-Checked npm.cmd @('run','build')
$version = '3.14.7'
Invoke-WebRequest "https://www.python.org/ftp/python/$version/python-$version-embed-amd64.zip" -OutFile python.zip
if ((Get-FileHash python.zip).Hash -ne 'D297E5FF019966817AD8502465176139F2D3D840FA4ED84B13BED399A6AB1F15') {
    throw 'Unexpected Python archive checksum'
}
Expand-Archive python.zip runtime -Force
Set-Content runtime/python314._pth "python314.zip`n.`npackages`nimport site" -Encoding ascii
Invoke-Checked python @('-m','pip','install','--upgrade','--only-binary=:all:','--no-compile','-t','runtime/packages','-r','requirements-desktop.txt')
$nodeVersion = node -v
Copy-Item (Get-Command node.exe).Source runtime/node.exe -Force
Invoke-WebRequest "https://raw.githubusercontent.com/nodejs/node/$nodeVersion/LICENSE" -OutFile runtime/NODE-LICENSE.txt
Copy-Item server.py,timing.py,playback.py,imports.py,providers.py runtime -Force
Copy-Item dist runtime -Recurse -Force
foreach ($lib in 'react','react-dom','scheduler','lucide-react','@fontsource-variable/manrope') {
    $label = Split-Path $lib -Leaf
    Copy-Item "node_modules/$lib/LICENSE" "runtime/$label-LICENSE.txt" -Force
}
Get-ChildItem node_modules/@supabase -Directory | ForEach-Object {
    $libName = $_.Name
    Copy-Item "$($_.FullName)/LICENSE*" "runtime/$libName-LICENSE.txt" -Force
}
foreach ($lib in '@braccato/parsers','@braccato/types','@nodable/entities','anynum','fast-xml-builder','fast-xml-parser','is-unsafe','path-expression-matcher','strnum','xml-naming') {
    $label = $lib.Replace('/', '-')
    Copy-Item "node_modules/$lib/LICENSE*" "runtime/$label-LICENSE.txt" -Force -ErrorAction Stop
}
Invoke-Checked npm.cmd @('run','package')
