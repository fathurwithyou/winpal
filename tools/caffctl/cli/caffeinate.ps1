<#
.SYNOPSIS
    macOS `caffeinate`-style keep-awake CLI for Windows with custom duration support.
.EXAMPLE
    caffeinate                  # Stay awake indefinitely until Ctrl+C
    caffeinate 30m              # Stay awake for 30 minutes (foreground countdown)
    caffeinate 1h30m            # Stay awake for 1 hour 30 minutes
    caffeinate 3600             # Stay awake for 3600 seconds (1 hour)
    caffeinate --bg 2h          # Run 2 hours in background via PowerToys Awake
    caffeinate --no-display 1h  # Keep system awake while allowing display to turn off
    caffeinate --stop           # Stop background PowerToys Awake process
    caffeinate --status         # Check whether PowerToys Awake is running
#>

param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$RawArgs
)

$ErrorActionPreference = "Stop"
$awakeExe = Join-Path $env:LOCALAPPDATA "PowerToys\PowerToys.Awake.exe"
if (-not (Test-Path $awakeExe)) {
    $awakeExe = Join-Path $env:ProgramFiles "PowerToys\PowerToys.Awake.exe"
}

function Show-Help {
    Write-Host @"
caffeinate - prevent Windows from sleeping (macOS caffeinate equivalent)

Usage:
  caffeinate [duration] [options]

Duration formats:
  30s / 3600      seconds
  30m             minutes
  1h              hours
  1h30m           combined hours/minutes/seconds
  (empty)         indefinitely until Ctrl+C

Options:
  --bg            run in background via PowerToys Awake (terminal/SSH may close)
  --no-display    keep system awake while allowing the display to turn off
  --stop          stop background PowerToys Awake process
  --status        check whether PowerToys Awake is active
  --prompt        prompt interactively for duration
  -h, --help      show this help message
"@
}

function Parse-Duration {
    param([string]$InputText)
    if ([string]::IsNullOrWhiteSpace($InputText)) { return 0 }
    $t = $InputText.Trim().ToLower()
    if ($t -in @("0", "inf", "infinite", "forever", "indefinite")) { return 0 }

    if ($t -match '^\d+$') {
        return [int]$t
    }

    if ($t -match '^(?:(\d+)h)?(?:(\d+)m)?(?:(\d+)s)?$') {
        $h = if ($Matches[1]) { [int]$Matches[1] } else { 0 }
        $m = if ($Matches[2]) { [int]$Matches[2] } else { 0 }
        $s = if ($Matches[3]) { [int]$Matches[3] } else { 0 }
        $total = ($h * 3600) + ($m * 60) + $s
        if ($total -gt 0) { return $total }
    }

    throw "Invalid duration format: '$InputText'. Examples: 30m, 1h, 1h30m, 90s, 3600"
}

function Format-Remaining {
    param([int]$Seconds)
    $ts = [TimeSpan]::FromSeconds([Math]::Max(0, $Seconds))
    if ($ts.TotalHours -ge 1) {
        return ("{0:D2}:{1:D2}:{2:D2}" -f [int][Math]::Floor($ts.TotalHours), $ts.Minutes, $ts.Seconds)
    }
    return ("{0:D2}:{1:D2}" -f $ts.Minutes, $ts.Seconds)
}

function Start-AwakeBackground {
    param([int]$Seconds, [bool]$KeepDisplay)
    if (-not (Test-Path $awakeExe)) {
        throw "PowerToys.Awake.exe was not found. Install Microsoft PowerToys or run without --bg."
    }
    $displayVal = if ($KeepDisplay) { "true" } else { "false" }
    $argsList = @("--use-pt-config", "false", "--display-on", $displayVal)
    if ($Seconds -gt 0) {
        $argsList += @("--time-limit", "$Seconds")
    }
    Start-Process -FilePath $awakeExe -ArgumentList $argsList | Out-Null
    $label = if ($Seconds -gt 0) { Format-Remaining $Seconds } else { "indefinite" }
    $dispLabel = if ($KeepDisplay) { "display stays on" } else { "display may turn off" }
    Write-Host "[OK] Caffeinate active in background ($label, $dispLabel)." -ForegroundColor Green
}

function Stop-AwakeBackground {
    $procs = Get-Process -Name "PowerToys.Awake" -ErrorAction SilentlyContinue
    if ($procs) {
        $procs | Stop-Process -Force
        Write-Host "[OK] PowerToys.Awake stopped." -ForegroundColor Green
    } else {
        Write-Host "[INFO] PowerToys.Awake is not currently running." -ForegroundColor Yellow
    }
}

$bg = $false
$keepDisplay = $true
$stop = $false
$status = $false
$promptMode = $false
$durationArg = $null

foreach ($a in $RawArgs) {
    switch ($a.ToLower()) {
        { $_ -in @("-h", "--help", "/?") } { Show-Help; exit 0 }
        { $_ -in @("-bg", "--bg", "--background") } { $bg = $true }
        { $_ -in @("-nodisplay", "--no-display", "-s") } { $keepDisplay = $false }
        { $_ -in @("-stop", "--stop", "stop", "off") } { $stop = $true }
        { $_ -in @("-status", "--status", "status") } { $status = $true }
        { $_ -in @("-prompt", "--prompt") } { $promptMode = $true }
        default {
            if (-not $durationArg) { $durationArg = $a }
            else { Write-Host "[ERROR] Unknown argument: $a" -ForegroundColor Red; exit 1 }
        }
    }
}

if ($status) {
    $procs = Get-Process -Name "PowerToys.Awake" -ErrorAction SilentlyContinue
    if ($procs) {
        Write-Host "[ACTIVE] PowerToys.Awake is running (PID: $(($procs | Select-Object -ExpandProperty Id) -join ', '))." -ForegroundColor Green
    } else {
        Write-Host "[INACTIVE] PowerToys.Awake is not running." -ForegroundColor Yellow
    }
    exit 0
}

if ($stop) {
    Stop-AwakeBackground
    exit 0
}

if ($promptMode) {
    $bg = $true
    Write-Host "=== Caffeinate (PowerToys Awake) ===" -ForegroundColor Cyan
    Write-Host "Examples: 15m | 30m | 1h | 1h30m | 2h | forever | 0 (stop)" -ForegroundColor Gray
    $ans = Read-Host "Keep awake for how long?"
    if ([string]::IsNullOrWhiteSpace($ans)) { exit 0 }
    if ($ans.Trim().ToLower() -in @("0", "stop", "off")) {
        Stop-AwakeBackground
        Start-Sleep -Seconds 1
        exit 0
    }
    try {
        $seconds = Parse-Duration $ans
        Start-AwakeBackground -Seconds $seconds -KeepDisplay $keepDisplay
        Start-Sleep -Seconds 1.5
    } catch {
        Write-Host "[ERROR] $($_.Exception.Message)" -ForegroundColor Red
        Read-Host "Press Enter to close"
        exit 1
    }
    exit 0
}

try {
    $seconds = Parse-Duration $durationArg
} catch {
    Write-Host "[ERROR] $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}

if ($bg) {
    Start-AwakeBackground -Seconds $seconds -KeepDisplay $keepDisplay
    exit 0
}

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class CaffeinateNative {
    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern uint SetThreadExecutionState(uint esFlags);
}
"@

$ES_CONTINUOUS       = [BitConverter]::ToUInt32([BitConverter]::GetBytes(0x80000000), 0)
$ES_SYSTEM_REQUIRED  = [uint32]0x00000001
$ES_DISPLAY_REQUIRED = [uint32]0x00000002

$flags = $ES_CONTINUOUS -bor $ES_SYSTEM_REQUIRED
if ($keepDisplay) { $flags = $flags -bor $ES_DISPLAY_REQUIRED }

$dispText = if ($keepDisplay) { "display stays on" } else { "display may turn off" }
[void][CaffeinateNative]::SetThreadExecutionState($flags)

try {
    if ($seconds -gt 0) {
        $endTime = (Get-Date).AddSeconds($seconds)
        Write-Host "[ON] Caffeinate active for $(Format-Remaining $seconds) ($dispText). Press Ctrl+C to stop early." -ForegroundColor Green
        while ((Get-Date) -lt $endTime) {
            $rem = [int][Math]::Ceiling(($endTime - (Get-Date)).TotalSeconds)
            Write-Host -NoNewline "`rRemaining: $(Format-Remaining $rem)   "
            Start-Sleep -Seconds 1
        }
        Write-Host "`r[DONE] Time elapsed. Caffeinate finished.   " -ForegroundColor Cyan
    } else {
        Write-Host "[ON] Caffeinate active indefinitely ($dispText). Press Ctrl+C to stop." -ForegroundColor Green
        while ($true) {
            Start-Sleep -Seconds 5
        }
    }
} finally {
    [void][CaffeinateNative]::SetThreadExecutionState($ES_CONTINUOUS)
}
