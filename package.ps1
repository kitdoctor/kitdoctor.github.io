# GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
# Package a local release. This script never sends files to GitHub.
[CmdletBinding()]
param(
    [string]$Executable = (Join-Path $PSScriptRoot 'target\release\KitDoctor.exe')
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$exe = (Resolve-Path -LiteralPath $Executable).Path
$files = [ordered]@{
    'KitDoctor/KitDoctor.exe' = $exe
    'KitDoctor/README.md' = Join-Path $PSScriptRoot 'QUICKSTART.md'
    'KitDoctor/NOTICE' = Join-Path $PSScriptRoot 'NOTICE'
    'KitDoctor/LICENSE' = Join-Path $PSScriptRoot 'LICENSE'
    'KitDoctor/THIRD_PARTY.txt' = Join-Path $PSScriptRoot 'THIRD_PARTY.txt'
    'KitDoctor/demo/demo-recording.json' = Join-Path $PSScriptRoot 'demo\demo-recording.json'
    'KitDoctor/demo/notes.chart' = Join-Path $PSScriptRoot 'demo\notes.chart'
}
$out = Join-Path $PSScriptRoot 'dist\KitDoctor-windows.zip'
New-Item -ItemType Directory -Force (Split-Path -Parent $out) | Out-Null
$temp = "$out.$([Guid]::NewGuid()).tmp"
$zip = [System.IO.Compression.ZipFile]::Open($temp, 'Create')
try {
    foreach ($pair in $files.GetEnumerator()) {
        [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $pair.Value, $pair.Key, 'Optimal')
    }
} finally {
    $zip.Dispose()
}
Move-Item -LiteralPath $temp -Destination $out -Force
Get-FileHash -LiteralPath $out -Algorithm SHA256
