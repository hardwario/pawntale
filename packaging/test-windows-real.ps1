# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Installs the package on a real Windows without administrator rights, checks it, uses it and removes it again.
# Usage: packaging\test-windows-real.ps1 <setup.exe> <folder for pictures> [-Signed]
# -Signed: the installer and our installed programs must have a valid signature of HARDWARIO
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Pictures, [switch]$Signed)
$ErrorActionPreference = "Stop"
$project = Split-Path $PSScriptRoot
$app = Join-Path $env:LOCALAPPDATA "Pawntale"
$exe = Join-Path $app "pawntale.exe"

# The program has no console, so its words have to go through files.
function Invoke-App([string]$Name, [int]$Seconds, [string[]]$Arguments) {
    $log = Join-Path $Pictures "$Name.txt"
    $p = Start-Process $exe $Arguments -PassThru -RedirectStandardOutput $log -RedirectStandardError "$log.errors"
    $null = $p.Handle # Otherwise there is no exit code.
    if (-not $p.WaitForExit($Seconds * 1000)) { $p.Kill(); throw "$Name takes too long" }
    Get-Content $log, "$log.errors"
    if ($p.ExitCode -ne 0) { throw "$Name ended with $($p.ExitCode)" }
}

New-Item -ItemType Directory -Force $Pictures | Out-Null
$Pictures = (Resolve-Path $Pictures).Path
# First as a person does it, in English and in Czech, then once more without a window. Each time over the one before.
& "$PSScriptRoot\look-at-installer.ps1" $Setup (Join-Path $Pictures "installer-english") 1033
& "$PSScriptRoot\look-at-installer.ps1" $Setup (Join-Path $Pictures "installer-czech") 1029
$p = Start-Process $Setup "/S" -PassThru -Wait
if ($p.ExitCode -ne 0) { throw "the installer ended with $($p.ExitCode)" }
if (-not (Test-Path $exe)) { throw "it did not install $exe" }
if (-not (Test-Path (Join-Path (Split-Path $exe) "licenses\LIBRARIES.txt"))) { throw "the licences are missing" }
if ($Signed) { & "$PSScriptRoot\check-signatures.ps1" $Setup $exe (Join-Path $app "uninstall.exe") }
Invoke-App "check" 120 @("--check")
$types = "HKCU:\Software\Classes"
$command = (Get-ItemProperty "$types\Pawntale.Game\shell\open\command")."(default)"
if ($command -ne "`"$exe`" `"%1`"") { throw "a double click would start $command" }
if ((Get-ItemProperty "$types\.pawntale")."(default)" -ne "Pawntale.Game") { throw "nobody opens .pawntale files" }

# GitHub's computers have no graphics card, and then Windows needs up to 10 seconds for a picture in full size.
$env:PAWNTALE_ENGINE = "none"
$env:PAWNTALE_SCALE = "1"
$env:PAWNTALE_PATIENCE = "6"
$folder = Join-Path $Pictures "installed"
$env:PAWNTALE_DATA = Join-Path $folder "data"
New-Item -ItemType Directory -Force $env:PAWNTALE_DATA | Out-Null
[IO.File]::WriteAllText((Join-Path $env:PAWNTALE_DATA "settings.json"), '{"language":"English","asked":true}')
Invoke-App "installed" 1200 @("--stage", "`"$project\tests\ui\installed.txt`"", "`"$folder`"")

$p = Start-Process (Join-Path $app "uninstall.exe") "/S" -PassThru -Wait
Start-Sleep 5 # The uninstaller goes on in a copy of itself.
if (Test-Path $exe) { throw "it is still there after removing it" }
if (Test-Path (Join-Path ([Environment]::GetFolderPath("Desktop")) "Pawntale.lnk")) { throw "the icon on the desktop is still there" }
if ((Test-Path "$types\Pawntale.Game") -or (Test-Path "$types\.pawntale")) { throw "the file type is still there after removing it" }
"Installed, checked, used and removed"
