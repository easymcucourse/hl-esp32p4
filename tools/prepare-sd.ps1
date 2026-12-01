# SPDX-License-Identifier: GPL-2.0-or-later
<#
.SYNOPSIS
  Build the hl-psx disc image from your own Half-Life install and copy it to
  the SD card at \HLPSX\ (the firmware opens /sdcard/HLPSX/hl-psx.cue).

.DESCRIPTION
  Runs hl-psx's own builder (`cargo hl-build build`) in third_party/hl-psx,
  then copies dist\hl-psx.cue and dist\hl-psx.bin to <SdDrive>:\HLPSX\ and
  checks the copied sizes. Converted data stays local: never redistribute it.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\prepare-sd.ps1
  powershell -ExecutionPolicy Bypass -File tools\prepare-sd.ps1 -SdDrive F -HalfLife "D:\SteamLibrary\steamapps\common\Half-Life"
#>
param(
    [string]$HalfLife = "${env:ProgramFiles(x86)}\Steam\steamapps\common\Half-Life",
    [string]$SdDrive = "",
    [switch]$SkipBuild
)
$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$hlpsx = Join-Path $root 'third_party\hl-psx'
$dist = Join-Path $hlpsx 'dist'

function Fail($msg) { Write-Host "error: $msg" -ForegroundColor Red; exit 1 }

# ---- SD card ---------------------------------------------------------------
if (-not $SdDrive) {
    $cands = @(Get-Volume | Where-Object { $_.DriveType -eq 'Removable' -and $_.DriveLetter })
    if ($cands.Count -ne 1) {
        Fail "found $($cands.Count) removable drives; pass -SdDrive <letter>"
    }
    $SdDrive = "$($cands[0].DriveLetter)"
}
$SdDrive = $SdDrive.TrimEnd(':', '\')
$vol = Get-Volume -DriveLetter $SdDrive -ErrorAction SilentlyContinue
if (-not $vol) { Fail "drive ${SdDrive}: not found" }
Write-Host "SD card: ${SdDrive}: ($($vol.FileSystemType), $([math]::Round($vol.SizeRemaining/1GB,1)) GB free)"

# ---- build -----------------------------------------------------------------
if (-not $SkipBuild) {
    if (-not (Test-Path (Join-Path $HalfLife 'valve'))) {
        Fail "no Half-Life install at '$HalfLife' (expected a 'valve' folder). Install Half-Life in Steam or pass -HalfLife."
    }
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        Fail "cargo not found: install rustup (https://rustup.rs); hl-psx selects its own nightly toolchain"
    }
    if (-not (Get-Command ffmpeg -ErrorAction SilentlyContinue)) {
        Fail "ffmpeg not on PATH (needed to cook the startup movie)"
    }
    Push-Location $hlpsx
    try {
        & cargo hl-build build --half-life $HalfLife
        if ($LASTEXITCODE -ne 0) { Fail "cargo hl-build failed ($LASTEXITCODE)" }
    } finally { Pop-Location }
}

$cue = Join-Path $dist 'hl-psx.cue'
$bin = Join-Path $dist 'hl-psx.bin'
if (-not (Test-Path $cue) -or -not (Test-Path $bin)) { Fail "missing $cue / $bin" }
$binSize = (Get-Item $bin).Length
if ($vol.FileSystemType -eq 'FAT32' -and $binSize -ge 4GB) { Fail "hl-psx.bin is over 4 GiB; FAT32 cannot hold it" }
if ($binSize -gt $vol.SizeRemaining) { Fail "not enough space on ${SdDrive}:" }

# The CUE's FILE entry must name the .bin that sits next to it on the card.
$fileLine = Select-String -Path $cue -Pattern '^\s*FILE\s+"([^"]+)"' | Select-Object -First 1
if (-not $fileLine -or $fileLine.Matches[0].Groups[1].Value -ne 'hl-psx.bin') {
    Fail "unexpected FILE entry in hl-psx.cue: $($fileLine.Line)"
}

# ---- copy ------------------------------------------------------------------
$dst = "${SdDrive}:\HLPSX"
New-Item -ItemType Directory -Force -Path $dst | Out-Null
Write-Host "copying $([math]::Round($binSize/1MB)) MB to $dst ..."
Copy-Item $cue $dst -Force
Copy-Item $bin $dst -Force

foreach ($f in @($cue, $bin)) {
    $a = (Get-Item $f).Length
    $b = (Get-Item (Join-Path $dst (Split-Path $f -Leaf))).Length
    if ($a -ne $b) { Fail "size mismatch for $(Split-Path $f -Leaf): $a vs $b" }
}
Write-Host "done: $dst\hl-psx.cue + hl-psx.bin" -ForegroundColor Green
