param(
    [ValidateSet("all", "winctl", "caffctl", "brightctl", "audioctl", "dispctl", "powerctl", "netctl", "modectl", "shotctl", "colorctl", "sysctl", "notectl")]
    [string]$Tool = "all",
    [switch]$NoReload
)

$ErrorActionPreference = "Stop"

$binDir   = Join-Path $env:USERPROFILE ".local\bin"
$programs = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"

function Remove-Tool {
    param([string]$FolderName, [string[]]$Files)
    if ($FolderName) {
        Remove-Item (Join-Path $programs $FolderName) -Recurse -Force -ErrorAction SilentlyContinue
    }
    foreach ($f in $Files) {
        Remove-Item (Join-Path $binDir $f) -Force -ErrorAction SilentlyContinue
    }
    Write-Host "[OK] Removed $FolderName ($($Files -join ', '))." -ForegroundColor Green
}

if ($Tool -in @("all", "winctl"))    { Remove-Tool -FolderName "Window Management" -Files @("winctl.exe") }
if ($Tool -in @("all", "caffctl"))   { Remove-Tool -FolderName "Caffeinate"        -Files @("caffctl.exe", "caffeinate.ps1", "caffeinate.cmd") }
if ($Tool -in @("all", "brightctl")) { Remove-Tool -FolderName "Brightness"        -Files @("brightctl.exe") }
if ($Tool -in @("all", "audioctl"))  { Remove-Tool -FolderName "Audio Control"     -Files @("audioctl.exe") }
if ($Tool -in @("all", "dispctl"))   { Remove-Tool -FolderName "Display Control"   -Files @("dispctl.exe") }
if ($Tool -in @("all", "powerctl"))  { Remove-Tool -FolderName "Power Control"     -Files @("powerctl.exe") }
if ($Tool -in @("all", "netctl"))    { Remove-Tool -FolderName "Network Control"   -Files @("netctl.exe") }
if ($Tool -in @("all", "modectl"))   { Remove-Tool -FolderName "Modes"             -Files @("modectl.exe") }
if ($Tool -in @("all", "shotctl"))   { Remove-Tool -FolderName "Screenshots"       -Files @("shotctl.exe") }
if ($Tool -in @("all", "colorctl"))  { Remove-Tool -FolderName "Color Picker"      -Files @("colorctl.exe") }
if ($Tool -in @("all", "sysctl"))    { Remove-Tool -FolderName "System Control"    -Files @("sysctl.exe") }
if ($Tool -in @("all", "notectl"))   { Remove-Tool -FolderName "Quick Notes"       -Files @("notectl.exe") }

if ($Tool -eq "all") {
    Remove-Item (Join-Path $env:USERPROFILE ".local\share\winpal") -Recurse -Force -ErrorAction SilentlyContinue
}

if (-not $NoReload) {
    & (Join-Path $PSScriptRoot "reload-cmdpal.ps1")
}
