# winpal

[![CI](https://github.com/fathurwithyou/winpal/actions/workflows/ci.yml/badge.svg)](https://github.com/fathurwithyou/winpal/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D4?logo=windows&logoColor=white)](https://learn.microsoft.com/en-us/windows/powertoys/command-palette/overview)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

**Blazing-fast, native Rust Win32/COM utilities for Microsoft PowerToys Command Palette (`Win + Alt + Space`) on Windows 10 & 11.**

Bring Raycast-style speed to Windows with **zero PowerShell subprocesses** inside any binary — native Core Audio COM, native WMI COM, native GDI `BitBlt` screenshots, native live color eyedropper, native Win32 Registry & Clipboard APIs, and a native Win32 input dialog. Every tool compiles with LTO + strip (`#![windows_subsystem = "windows"]`) into a tiny silent executable (~240–400 KB) that launches in milliseconds with zero console flicker.

## Step 1: Install & Enable PowerToys Command Palette

`winpal` integrates directly with **Microsoft PowerToys Command Palette** (Microsoft's fast, keyboard-first launcher for Windows 10/11). If you don't have it set up yet:

1. **Install Microsoft PowerToys** via winget (or from the [Microsoft Store](https://apps.microsoft.com/detail/xp89dcgq3k6vld)):
   ```powershell
   winget install Microsoft.PowerToys
   ```
2. **Open PowerToys** from the Start Menu and select **Command Palette** in the left sidebar.
3. Toggle **Enable Command Palette** to **On**.
4. Test it by pressing **`Win + Alt + Space`** — the Command Palette launcher should appear on screen. *(You can also customize this shortcut inside PowerToys → Command Palette → Activation shortcut.)*

Once Command Palette is running, any Start Menu shortcut installed by `winpal` becomes immediately searchable and launchable from **`Win + Alt + Space`**.

## Step 2: Install `winpal`

### Prerequisites
- **Windows 10 / 11** (64-bit)
- **Rust toolchain** ([rustup.rs](https://rustup.rs/) or `winget install Rustlang.Rustup`)

### Build & Register All Tools

```powershell
git clone https://github.com/fathurwithyou/winpal.git
cd winpal
.\scripts\install.ps1
```

The installer compiles all 12 tools in release mode (LTO + stripped), installs them to `%USERPROFILE%\.local\bin`, creates Start Menu shortcuts, and reloads Command Palette automatically.

Press **`Win + Alt + Space`** and try typing:
- `maximize` / `left half` / `center`
- `caf` (keep-awake presets & custom timer)
- `bright` (laptop display brightness)
- `mic` / `volume`
- `pick color` / `convert color` / `generate colors`
- `screenshot`
- `screen off` / `dark mode`
- `tailscale` / `flush dns`
- `mode focus` / `mode away`

### Install a Single Tool

```powershell
.\scripts\install.ps1 -Tool audioctl
.\scripts\install.ps1 -Tool colorctl
.\scripts\install.ps1 -Tool shotctl
```

Valid `-Tool` values: `all`, `winctl`, `caffctl`, `brightctl`, `audioctl`, `dispctl`, `powerctl`, `netctl`, `modectl`, `shotctl`, `colorctl`, `sysctl`, `notectl`.

> **Execution policy note:** If PowerShell blocks `.ps1` scripts, run:
> ```powershell
> powershell -ExecutionPolicy Bypass -File .\scripts\install.ps1
> ```

### Optional: Add `%USERPROFILE%\.local\bin` to `PATH`

Required only if you also want to invoke tools or the `caffeinate` CLI directly from PowerShell, CMD, or SSH:

```powershell
$bin = "$env:USERPROFILE\.local\bin"
$current = [Environment]::GetEnvironmentVariable("Path", "User")
if ($current -notlike "*$bin*") {
    [Environment]::SetEnvironmentVariable("Path", "$current;$bin", "User")
}
```

## Included Tools (131 Command Palette Actions)

| Tool | Actions | Native APIs Used | Start Menu Folder | Docs |
| :--- | :---: | :--- | :--- | :--- |
| **`winctl`** | 39 | Per-Monitor DPI v2, DWM insets, halves/thirds/quarters, restore, multi-monitor, virtual desktops, `IShellDispatch4::ToggleDesktop` | `Window Management` | [tools/winctl](tools/winctl/README.md) |
| **`caffctl`** | 9 | Native `SetThreadExecutionState` self-daemon & Toolhelp32 | `Caffeinate` | [tools/caffctl](tools/caffctl/README.md) |
| **`brightctl`** | 9 | Native WMI COM (`IWbemLocator` → `WmiMonitorBrightnessMethods`) | `Brightness` | [tools/brightctl](tools/brightctl/README.md) |
| **`audioctl`** | 16 | Native Core Audio COM (`IAudioEndpointVolume`, `IAudioSessionManager2` per-app volume/mute) & media keys | `Audio Control` | [tools/audioctl](tools/audioctl/README.md) |
| **`dispctl`** | 6 | Native `RegSetValueExW`, `SC_MONITORPOWER`, `ShellExecuteW` | `Display Control` | [tools/dispctl](tools/dispctl/README.md) |
| **`powerctl`** | 12 | Native `LockWorkStation`, `SetSuspendState`, `PowerSetActiveScheme`, `ExitWindowsEx`, Energy Saver, Screen Saver | `Power Control` | [tools/powerctl](tools/powerctl/README.md) |
| **`netctl`** | 8 | Native `UdpSocket`, Win32 Clipboard, `DnsFlushResolverCache`, WinRT `Radio` (Wi-Fi/Bluetooth), `tailscale` | `Network Control` | [tools/netctl](tools/netctl/README.md) |
| **`modectl`** | 5 | Composite workspace presets (`focus`, `presentation`, `away`, `bedtime`, `normal`) | `Modes` | [tools/modectl](tools/modectl/README.md) |
| **`shotctl`** | 6 | Native GDI `BitBlt`, pure-Rust `png`, `CF_DIB` clipboard, Paste Latest Screenshot, `ms-screenclip:` | `Screenshots` | [tools/shotctl](tools/shotctl/README.md) |
| **`colorctl`** | 10 | Native live eyedropper, cursor pixel pick, HEX/RGB/HSL/HSV/CMYK convert, palette gen, PNG extract, lighten/darken/invert, WCAG contrast | `Color Picker` | [tools/colorctl](tools/colorctl/README.md) |
| **`sysctl`** | 6 | Native `SHEmptyRecycleBinW`, Explorer Hidden Files toggle, Hide/Quit Others, Restart Frontmost App | `System Control` | [tools/sysctl](tools/sysctl/README.md) |
| **`notectl`** | 5 | Native Markdown scratchpad (`add`, `open`, `copy`, `clear`, `folder`) | `Quick Notes` | [tools/notectl](tools/notectl/README.md) |

## Reloading Command Palette & Uninstalling

```powershell
# Re-index Start Menu shortcuts in PowerToys Command Palette
.\scripts\reload-cmdpal.ps1

# Uninstall everything (or pass -Tool <name> to remove a single tool)
.\scripts\uninstall.ps1
```

## Troubleshooting

- **Shortcuts do not appear in Command Palette:** Run `.\scripts\reload-cmdpal.ps1` and wait 2–3 seconds before pressing `Win + Alt + Space`.
- **`brightctl` on external monitors:** WMI controls built-in laptop panels; external monitors require DDC/CI support.
- **`powerctl` power plans missing:** Some Modern Standby laptops hide legacy `powercfg` schemes (Power Saver / High Performance).

## Contributing & License

Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md). Licensed under the [MIT License](LICENSE).
