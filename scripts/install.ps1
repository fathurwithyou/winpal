param(
    [ValidateSet("all", "winctl", "caffctl", "brightctl", "audioctl", "dispctl", "powerctl", "netctl", "modectl", "shotctl", "colorctl", "sysctl", "notectl")]
    [string]$Tool = "all",
    [switch]$NoReload
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$binDir   = Join-Path $env:USERPROFILE ".local\bin"
$iconDir  = Join-Path $env:USERPROFILE ".local\share\winpal\icons"
$programs = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$ws       = New-Object -ComObject WScript.Shell

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "Rust/Cargo is not installed or not in PATH. Install from https://rustup.rs/ or via: winget install Rustlang.Rustup"
}

if (-not (Test-Path $binDir)) {
    New-Item -ItemType Directory -Path $binDir -Force | Out-Null
}
if (-not (Test-Path $iconDir)) {
    New-Item -ItemType Directory -Path $iconDir -Force | Out-Null
}

$srcIcons = Join-Path $repoRoot "assets\icons"
if (Test-Path $srcIcons) {
    Get-ChildItem $srcIcons -Filter "*.ico" | ForEach-Object {
        $dst = Join-Path $iconDir $_.Name
        if (-not (Test-Path $dst) -or (Get-Item $dst).Length -ne $_.Length) {
            Copy-Item $_.FullName $dst -Force -ErrorAction SilentlyContinue
        }
    }
}

function Get-Icon {
    param([string]$Name)
    $p = Join-Path $iconDir "$Name.ico"
    if (Test-Path $p) { return "$p,0" }
    return "C:\Windows\System32\shell32.dll,24"
}

# Build once via Cargo (entire workspace or single package) for maximum speed
Push-Location $repoRoot
try {
    if ($Tool -eq "all") {
        Write-Host "Building all winpal tools (release, LTO, stripped)..." -ForegroundColor Cyan
        & cargo build --release --workspace
    } else {
        Write-Host "Building $Tool (release, LTO, stripped)..." -ForegroundColor Cyan
        & cargo build --release -p $Tool
    }
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed."
    }
} finally {
    Pop-Location
}

$releaseDir = Join-Path $repoRoot "target\release"

function Install-Bin {
    param([string]$Name)
    $src = Join-Path $releaseDir "$Name.exe"
    $dst = Join-Path $binDir "$Name.exe"
    Stop-Process -Name $Name -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 100
    Copy-Item $src $dst -Force
    $kb = [Math]::Round((Get-Item $dst).Length / 1KB)
    Write-Host "  [OK] $dst ($kb KB)" -ForegroundColor Green
    return $dst
}

function Install-Shortcuts {
    param(
        [string]$FolderName,
        [string]$TargetExe,
        [string]$IconLocation,
        [array]$Items
    )
    $dir = Join-Path $programs $FolderName
    New-Item -ItemType Directory -Path $dir -Force | Out-Null
    foreach ($it in $Items) {
        $lnk = $ws.CreateShortcut((Join-Path $dir $it.Name))
        $lnk.TargetPath   = $TargetExe
        $lnk.Arguments    = $it.Args
        $lnk.Description  = $it.Desc
        $lnk.WindowStyle  = 1
        $lnk.IconLocation = if ($it.ContainsKey("Icon")) { $it.Icon } else { $IconLocation }
        $lnk.Save()
    }
    Write-Host "  [OK] Created $($Items.Count) shortcuts in '$FolderName'" -ForegroundColor Green
}

if ($Tool -in @("all", "winctl")) {
    Write-Host "`n=== Installing winctl ===" -ForegroundColor Yellow
    $exe = Install-Bin "winctl"
    $items = @(
        @{ Name = "Maximize Window.lnk";        Args = "maximize";        Desc = "Maximize the active window" }
        @{ Name = "Unmaximize Window.lnk";      Args = "unmaximize";      Desc = "Restore or resize active window to 75% centered" }
        @{ Name = "Restore Previous Window.lnk"; Args = "restore";        Desc = "Restore window to its previous size and position" }
        @{ Name = "Minimize Window.lnk";        Args = "minimize";        Desc = "Minimize the active window" }
        @{ Name = "Center Window.lnk";          Args = "center";          Desc = "Center active window at 80% of work area" }
        @{ Name = "Almost Maximize.lnk";        Args = "almostmax";       Desc = "Resize active window to 92% centered" }
        @{ Name = "Reasonable Size.lnk";        Args = "reasonable";      Desc = "Resize active window to comfortable 65% x 80% centered" }
        @{ Name = "Maximize Height.lnk";        Args = "maxheight";       Desc = "Maximize active window height" }
        @{ Name = "Maximize Width.lnk";         Args = "maxwidth";        Desc = "Maximize active window width" }
        @{ Name = "Toggle Fullscreen.lnk";      Args = "fullscreen";      Desc = "Toggle borderless fullscreen for active window" }
        @{ Name = "Make Larger.lnk";            Args = "larger";          Desc = "Increase active window size by 15%" }
        @{ Name = "Make Smaller.lnk";           Args = "smaller";         Desc = "Decrease active window size by 15%" }
        @{ Name = "Left Half.lnk";              Args = "left";            Desc = "Snap active window to left half" }
        @{ Name = "Right Half.lnk";             Args = "right";           Desc = "Snap active window to right half" }
        @{ Name = "Top Half.lnk";               Args = "top";             Desc = "Snap active window to top half" }
        @{ Name = "Bottom Half.lnk";            Args = "bottom";          Desc = "Snap active window to bottom half" }
        @{ Name = "Center Half.lnk";            Args = "centerhalf";      Desc = "Snap active window to center 50% width" }
        @{ Name = "First Third.lnk";            Args = "firstthird";      Desc = "Snap active window to left third" }
        @{ Name = "Center Third.lnk";           Args = "centerthird";     Desc = "Snap active window to center third" }
        @{ Name = "Last Third.lnk";             Args = "lastthird";       Desc = "Snap active window to right third" }
        @{ Name = "First Two Thirds.lnk";       Args = "firsttwothirds";  Desc = "Snap active window to left two thirds" }
        @{ Name = "Last Two Thirds.lnk";        Args = "lasttwothirds";   Desc = "Snap active window to right two thirds" }
        @{ Name = "Top Left Quarter.lnk";       Args = "topleft";         Desc = "Snap active window to top-left quarter" }
        @{ Name = "Top Right Quarter.lnk";      Args = "topright";        Desc = "Snap active window to top-right quarter" }
        @{ Name = "Bottom Left Quarter.lnk";    Args = "bottomleft";      Desc = "Snap active window to bottom-left quarter" }
        @{ Name = "Bottom Right Quarter.lnk";   Args = "bottomright";     Desc = "Snap active window to bottom-right quarter" }
        @{ Name = "Move to Next Display.lnk";   Args = "nextdisplay";     Desc = "Move active window to next monitor" }
        @{ Name = "Move to Previous Display.lnk"; Args = "prevdisplay";   Desc = "Move active window to previous monitor" }
        @{ Name = "Focus Next App Window.lnk";  Args = "focusnext";       Desc = "Cycle to next window of the same app" }
        @{ Name = "Focus Previous App Window.lnk"; Args = "focusprev";    Desc = "Cycle to previous window of the same app" }
        @{ Name = "Minimize on This Display.lnk"; Args = "minimizedisplay"; Desc = "Minimize all windows on current monitor" }
        @{ Name = "Show Desktop.lnk";           Args = "showdesktop";     Desc = "Toggle Show Desktop" }
        @{ Name = "Next Virtual Desktop.lnk";   Args = "desktopnext";     Desc = "Switch to next Virtual Desktop" }
        @{ Name = "Previous Virtual Desktop.lnk"; Args = "desktopprev";   Desc = "Switch to previous Virtual Desktop" }
        @{ Name = "New Virtual Desktop.lnk";    Args = "desktopnew";      Desc = "Create a new Virtual Desktop" }
        @{ Name = "Close Virtual Desktop.lnk";  Args = "desktopclose";    Desc = "Close current Virtual Desktop" }
        @{ Name = "Snap Layouts.lnk";           Args = "snaplayouts";     Desc = "Open Windows Snap Layouts (Win + Z)" }
        @{ Name = "Native Split Left.lnk";      Args = "splitleft";       Desc = "Native Windows snap left (Win + Left)" }
        @{ Name = "Native Split Right.lnk";     Args = "splitright";      Desc = "Native Windows snap right (Win + Right)" }
    )
    Install-Shortcuts -FolderName "Window Management" -TargetExe $exe -IconLocation (Get-Icon "window") -Items $items
}

if ($Tool -in @("all", "caffctl")) {
    Write-Host "`n=== Installing caffctl ===" -ForegroundColor Yellow
    $exe = Install-Bin "caffctl"
    Copy-Item (Join-Path $repoRoot "tools\caffctl\cli\caffeinate.ps1") (Join-Path $binDir "caffeinate.ps1") -Force
    Copy-Item (Join-Path $repoRoot "tools\caffctl\cli\caffeinate.cmd") (Join-Path $binDir "caffeinate.cmd") -Force
    Write-Host "  [OK] Installed CLI wrappers (caffeinate.ps1, caffeinate.cmd)" -ForegroundColor Green

    $awakeIcon = Join-Path $env:LOCALAPPDATA "PowerToys\PowerToys.Awake.exe"
    if (-not (Test-Path $awakeIcon)) {
        $awakeIcon = Join-Path $env:ProgramFiles "PowerToys\PowerToys.Awake.exe"
    }
    $iconLoc = if (Test-Path $awakeIcon) { "$awakeIcon,0" } else { "C:\Windows\System32\shell32.dll,24" }

    $items = @(
        @{ Name = "Caffeinate Custom.lnk";  Args = "custom";  Desc = "Prompt for custom keep-awake duration (e.g. 15m, 1h30m, 2h)" }
        @{ Name = "Caffeinate 15m.lnk";     Args = "15m";     Desc = "Keep PC and display awake for 15 minutes" }
        @{ Name = "Caffeinate 30m.lnk";     Args = "30m";     Desc = "Keep PC and display awake for 30 minutes" }
        @{ Name = "Caffeinate 1 Hour.lnk";  Args = "1h";      Desc = "Keep PC and display awake for 1 hour" }
        @{ Name = "Caffeinate 2 Hours.lnk"; Args = "2h";      Desc = "Keep PC and display awake for 2 hours" }
        @{ Name = "Caffeinate 4 Hours.lnk"; Args = "4h";      Desc = "Keep PC and display awake for 4 hours" }
        @{ Name = "Caffeinate Forever.lnk"; Args = "forever"; Desc = "Keep PC and display awake indefinitely" }
        @{ Name = "Caffeinate Status.lnk";  Args = "status";  Desc = "Show current PowerToys Awake status" }
        @{ Name = "Caffeinate Stop.lnk";    Args = "stop";    Desc = "Stop PowerToys Awake" }
    )
    Install-Shortcuts -FolderName "Caffeinate" -TargetExe $exe -IconLocation (Get-Icon "caffeinate") -Items $items
}

if ($Tool -in @("all", "brightctl")) {
    Write-Host "`n=== Installing brightctl ===" -ForegroundColor Yellow
    $exe = Install-Bin "brightctl"
    $items = @(
        @{ Name = "Brightness Custom.lnk"; Args = "custom"; Desc = "Prompt for custom brightness (0-100, +10, -10)" }
        @{ Name = "Brightness 10%.lnk";    Args = "10";     Desc = "Set display brightness to 10%" }
        @{ Name = "Brightness 25%.lnk";    Args = "25";     Desc = "Set display brightness to 25%" }
        @{ Name = "Brightness 50%.lnk";    Args = "50";     Desc = "Set display brightness to 50%" }
        @{ Name = "Brightness 75%.lnk";    Args = "75";     Desc = "Set display brightness to 75%" }
        @{ Name = "Brightness 100%.lnk";   Args = "100";    Desc = "Set display brightness to 100%" }
        @{ Name = "Brightness +10%.lnk";   Args = "+10";    Desc = "Increase display brightness by 10%" }
        @{ Name = "Brightness -10%.lnk";   Args = "-10";    Desc = "Decrease display brightness by 10%" }
        @{ Name = "Brightness Status.lnk"; Args = "status"; Desc = "Show current display brightness" }
    )
    Install-Shortcuts -FolderName "Brightness" -TargetExe $exe -IconLocation (Get-Icon "brightness") -Items $items
}

if ($Tool -in @("all", "audioctl")) {
    Write-Host "`n=== Installing audioctl ===" -ForegroundColor Yellow
    $exe = Install-Bin "audioctl"
    $items = @(
        @{ Name = "Audio Mute Toggle.lnk";  Args = "mute";     Desc = "Toggle master audio mute" }
        @{ Name = "Mic Mute Toggle.lnk";    Args = "mic";      Desc = "Toggle default microphone mute"; Icon = (Get-Icon "mic") }
        @{ Name = "Active App Mute.lnk";    Args = "app-mute"; Desc = "Mute or unmute the currently focused app" }
        @{ Name = "Active App Volume +10%.lnk"; Args = "app-up"; Desc = "Increase focused app volume by 10%" }
        @{ Name = "Active App Volume -10%.lnk"; Args = "app-down"; Desc = "Decrease focused app volume by 10%" }
        @{ Name = "Media Play Pause.lnk";   Args = "play";     Desc = "Play or pause active media" }
        @{ Name = "Media Next Track.lnk";   Args = "next";     Desc = "Skip to next media track" }
        @{ Name = "Media Previous Track.lnk"; Args = "prev";   Desc = "Go to previous media track" }
        @{ Name = "Volume Custom.lnk";      Args = "custom";   Desc = "Prompt for custom volume (0-100, +10, -10)" }
        @{ Name = "Volume 25%.lnk";         Args = "25";       Desc = "Set master volume to 25%" }
        @{ Name = "Volume 50%.lnk";         Args = "50";       Desc = "Set master volume to 50%" }
        @{ Name = "Volume 75%.lnk";         Args = "75";       Desc = "Set master volume to 75%" }
        @{ Name = "Volume 100%.lnk";        Args = "100";      Desc = "Set master volume to 100%" }
        @{ Name = "Volume +10%.lnk";        Args = "+10";      Desc = "Increase master volume by 10%" }
        @{ Name = "Volume -10%.lnk";        Args = "-10";      Desc = "Decrease master volume by 10%" }
        @{ Name = "Audio Status.lnk";       Args = "status";   Desc = "Show current volume and mute status" }
    )
    Install-Shortcuts -FolderName "Audio Control" -TargetExe $exe -IconLocation (Get-Icon "audio") -Items $items
}

if ($Tool -in @("all", "dispctl")) {
    Write-Host "`n=== Installing dispctl ===" -ForegroundColor Yellow
    $exe = Install-Bin "dispctl"
    $items = @(
        @{ Name = "Screen Off.lnk";           Args = "off";        Desc = "Turn off monitor immediately without sleeping" }
        @{ Name = "Dark Mode.lnk";            Args = "dark";       Desc = "Switch Windows apps and system to Dark Mode" }
        @{ Name = "Light Mode.lnk";           Args = "light";      Desc = "Switch Windows apps and system to Light Mode" }
        @{ Name = "Toggle Theme.lnk";         Args = "theme";      Desc = "Toggle between Dark and Light Mode" }
        @{ Name = "Night Light Settings.lnk"; Args = "nightlight"; Desc = "Open Windows Night Light settings" }
        @{ Name = "Display Settings.lnk";     Args = "display";    Desc = "Open Windows Display / HDR settings" }
    )
    Install-Shortcuts -FolderName "Display Control" -TargetExe $exe -IconLocation (Get-Icon "display") -Items $items
}

if ($Tool -in @("all", "powerctl")) {
    Write-Host "`n=== Installing powerctl ===" -ForegroundColor Yellow
    $exe = Install-Bin "powerctl"
    $items = @(
        @{ Name = "Lock PC.lnk";                Args = "lock";        Desc = "Lock the Windows session"; Icon = (Get-Icon "lock") }
        @{ Name = "Sleep PC.lnk";               Args = "sleep";       Desc = "Put the PC to sleep"; Icon = (Get-Icon "sleep") }
        @{ Name = "Hibernate PC.lnk";           Args = "hibernate";   Desc = "Hibernate the PC"; Icon = (Get-Icon "sleep") }
        @{ Name = "Restart PC.lnk";             Args = "restart";     Desc = "Restart the PC (with confirmation)"; Icon = (Get-Icon "restart") }
        @{ Name = "Shutdown PC.lnk";            Args = "shutdown";    Desc = "Shut down the PC (with confirmation)"; Icon = (Get-Icon "power") }
        @{ Name = "Log Out.lnk";                Args = "logout";      Desc = "Sign out of Windows (with confirmation)"; Icon = (Get-Icon "lock") }
        @{ Name = "Show Screen Saver.lnk";      Args = "screensaver"; Desc = "Start Windows Screen Saver"; Icon = (Get-Icon "sleep") }
        @{ Name = "Toggle Energy Saver.lnk";    Args = "energysaver"; Desc = "Toggle Best Power Efficiency / Balanced power mode"; Icon = (Get-Icon "power") }
        @{ Name = "Power Plan Saver.lnk";       Args = "saver";       Desc = "Activate Power Saver plan"; Icon = (Get-Icon "power") }
        @{ Name = "Power Plan Balanced.lnk";    Args = "balanced";    Desc = "Activate Balanced power plan"; Icon = (Get-Icon "power") }
        @{ Name = "Power Plan Performance.lnk"; Args = "performance"; Desc = "Activate High Performance power plan"; Icon = (Get-Icon "power") }
        @{ Name = "Power Plan Status.lnk";      Args = "status";      Desc = "Show active Windows power plan"; Icon = (Get-Icon "power") }
    )
    Install-Shortcuts -FolderName "Power Control" -TargetExe $exe -IconLocation (Get-Icon "power") -Items $items
}

if ($Tool -in @("all", "netctl")) {
    Write-Host "`n=== Installing netctl ===" -ForegroundColor Yellow
    $exe = Install-Bin "netctl"
    $items = @(
        @{ Name = "Copy Tailscale IP.lnk"; Args = "copy-tailscale";   Desc = "Copy Tailscale IPv4 address to clipboard" }
        @{ Name = "Copy Local IP.lnk";     Args = "copy-ip";          Desc = "Copy active local IPv4 address to clipboard" }
        @{ Name = "Toggle Wi-Fi.lnk";      Args = "wifi";             Desc = "Toggle Wi-Fi radio on or off" }
        @{ Name = "Toggle Bluetooth.lnk";  Args = "bluetooth";        Desc = "Toggle Bluetooth radio on or off" }
        @{ Name = "Tailscale Status.lnk";  Args = "tailscale-status"; Desc = "Show Tailscale network status" }
        @{ Name = "Tailscale Up.lnk";      Args = "tailscale-up";     Desc = "Connect Tailscale" }
        @{ Name = "Tailscale Down.lnk";    Args = "tailscale-down";   Desc = "Disconnect Tailscale" }
        @{ Name = "Flush DNS.lnk";         Args = "flush-dns";        Desc = "Flush Windows DNS resolver cache" }
    )
    Install-Shortcuts -FolderName "Network Control" -TargetExe $exe -IconLocation (Get-Icon "network") -Items $items
}

if ($Tool -in @("all", "modectl")) {
    Write-Host "`n=== Installing modectl ===" -ForegroundColor Yellow
    $exe = Install-Bin "modectl"
    $items = @(
        @{ Name = "Mode Focus.lnk";        Args = "focus";        Desc = "Brightness 40% + Caffeinate 2h" }
        @{ Name = "Mode Presentation.lnk"; Args = "presentation"; Desc = "Brightness 100% + Caffeinate forever" }
        @{ Name = "Mode Away SSH.lnk";     Args = "away";         Desc = "Caffeinate forever + turn screen off" }
        @{ Name = "Mode Bedtime.lnk";      Args = "bedtime";      Desc = "Brightness 10% + Dark Mode + stop Caffeinate" }
        @{ Name = "Mode Normal.lnk";       Args = "normal";       Desc = "Brightness 60% + stop Caffeinate" }
    )
    Install-Shortcuts -FolderName "Modes" -TargetExe $exe -IconLocation (Get-Icon "modes") -Items $items
}

if ($Tool -in @("all", "shotctl")) {
    Write-Host "`n=== Installing shotctl ===" -ForegroundColor Yellow
    $exe = Install-Bin "shotctl"
    $items = @(
        @{ Name = "Screenshot Area (Snip).lnk";   Args = "area";        Desc = "Open Windows Snipping Tool overlay (Win+Shift+S)" }
        @{ Name = "Screenshot Fullscreen.lnk";    Args = "full";        Desc = "Capture full screen, save PNG, and copy to clipboard" }
        @{ Name = "Screenshot Active Window.lnk"; Args = "window";      Desc = "Capture active window, save PNG, and copy to clipboard" }
        @{ Name = "Screenshot Delay 5s.lnk";      Args = "delay";       Desc = "Wait 5s then capture full screen" }
        @{ Name = "Paste Latest Screenshot.lnk";  Args = "paste-latest"; Desc = "Copy newest screenshot to clipboard and paste it" }
        @{ Name = "Open Screenshots Folder.lnk";  Args = "folder";      Desc = "Open Pictures\\Screenshots in Explorer" }
    )
    Install-Shortcuts -FolderName "Screenshots" -TargetExe $exe -IconLocation (Get-Icon "screenshot") -Items $items
}

if ($Tool -in @("all", "colorctl")) {
    Write-Host "`n=== Installing colorctl ===" -ForegroundColor Yellow
    $exe = Install-Bin "colorctl"
    $items = @(
        @{ Name = "Pick Color.lnk";               Args = "pick";     Desc = "Native live floating color eyedropper" }
        @{ Name = "Pick Pixel Under Cursor.lnk";  Args = "cursor";   Desc = "Sample pixel under cursor and copy HEX to clipboard" }
        @{ Name = "Convert Color.lnk";            Args = "convert";  Desc = "Convert HEX, RGB, HSL, or CSS name to all formats" }
        @{ Name = "Generate Colors.lnk";          Args = "generate"; Desc = "Generate a harmonious 5-color palette" }
        @{ Name = "Color Names.lnk";              Args = "name";     Desc = "Find nearest CSS color name for any HEX/RGB color" }
        @{ Name = "Extract Color from Image.lnk"; Args = "extract";  Desc = "Extract top 5 dominant colors from a PNG image" }
        @{ Name = "Lighten Color.lnk";            Args = "lighten";  Desc = "Lighten a color by 15% and copy HEX" }
        @{ Name = "Darken Color.lnk";             Args = "darken";   Desc = "Darken a color by 15% and copy HEX" }
        @{ Name = "Invert Color.lnk";             Args = "invert";   Desc = "Invert a color and copy HEX" }
        @{ Name = "Check Color Contrast.lnk";     Args = "contrast"; Desc = "Check WCAG AA/AAA contrast ratio between two colors" }
    )
    Install-Shortcuts -FolderName "Color Picker" -TargetExe $exe -IconLocation (Get-Icon "color") -Items $items
}

if ($Tool -in @("all", "sysctl")) {
    Write-Host "`n=== Installing sysctl ===" -ForegroundColor Yellow
    $exe = Install-Bin "sysctl"
    $items = @(
        @{ Name = "Empty Recycle Bin.lnk";     Args = "empty-trash";  Desc = "Permanently empty the Recycle Bin (with confirmation)" }
        @{ Name = "Open Recycle Bin.lnk";      Args = "open-trash";   Desc = "Open the Recycle Bin in File Explorer" }
        @{ Name = "Toggle Hidden Files.lnk";   Args = "hidden-files"; Desc = "Show or hide hidden files in File Explorer" }
        @{ Name = "Hide Other Apps.lnk";       Args = "hide-others";  Desc = "Minimize all windows except the active app" }
        @{ Name = "Quit Other Apps.lnk";       Args = "quit-others";  Desc = "Close all other windows gracefully (with confirmation)" }
        @{ Name = "Restart Frontmost App.lnk"; Args = "restart-app";  Desc = "Close and relaunch the currently focused desktop app" }
    )
    Install-Shortcuts -FolderName "System Control" -TargetExe $exe -IconLocation (Get-Icon "sys") -Items $items
}

if ($Tool -in @("all", "notectl")) {
    Write-Host "`n=== Installing notectl ===" -ForegroundColor Yellow
    $exe = Install-Bin "notectl"
    $items = @(
        @{ Name = "Quick Note.lnk";        Args = "add";    Desc = "Append a timestamped note to scratchpad.md" }
        @{ Name = "Open Scratchpad.lnk";   Args = "open";   Desc = "Open scratchpad.md in your default editor" }
        @{ Name = "Copy Scratchpad.lnk";   Args = "copy";   Desc = "Copy scratchpad.md contents to clipboard" }
        @{ Name = "Clear Scratchpad.lnk";  Args = "clear";  Desc = "Clear scratchpad.md (with confirmation)" }
        @{ Name = "Open Notes Folder.lnk"; Args = "folder"; Desc = "Open WinPal Notes folder in Explorer" }
    )
    Install-Shortcuts -FolderName "Quick Notes" -TargetExe $exe -IconLocation (Get-Icon "notes") -Items $items
}

if (-not $NoReload) {
    Write-Host "`n=== Reloading Command Palette ===" -ForegroundColor Yellow
    & (Join-Path $PSScriptRoot "reload-cmdpal.ps1")
}

Write-Host "`nDone! Press Win + Alt + Space to use winpal." -ForegroundColor Green
