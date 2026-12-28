#!/usr/bin/env pwsh
# Copy the GStreamer DLLs needed by Moto next to the executable.

param(
    [Parameter(Mandatory = $true, Position = 0)]
    [string]$Destination
)

$ErrorActionPreference = 'Stop'

$RepoRoot = Split-Path -Parent $PSScriptRoot
$ManifestPath = Join-Path $RepoRoot 'gstreamer\windows-dlls.txt'
$Root = if ($env:GSTREAMER_1_0_ROOT_MSVC_X86_64) {
    $env:GSTREAMER_1_0_ROOT_MSVC_X86_64
} else {
    'C:\gstreamer\1.0\msvc_x86_64'
}

New-Item -ItemType Directory -Force -Path $Destination | Out-Null

foreach ($line in Get-Content -LiteralPath $ManifestPath) {
    $relativePath = $line.Trim()
    if (-not $relativePath -or $relativePath.StartsWith('#')) {
        continue
    }

    $source = Join-Path $Root ($relativePath -replace '/', '\')
    if (-not (Test-Path -LiteralPath $source)) {
        throw "Missing GStreamer file: $source"
    }
    Copy-Item -LiteralPath $source -Destination (Join-Path $Destination (Split-Path -Leaf $source)) -Force
}
