# winpal

[![CI](https://github.com/fathurwithyou/winpal/actions/workflows/ci.yml/badge.svg)](https://github.com/fathurwithyou/winpal/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D4?logo=windows&logoColor=white)](https://learn.microsoft.com/en-us/windows/powertoys/command-palette/overview)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

**Blazing-fast, native Rust Win32/COM utilities for Microsoft PowerToys Command Palette (`Win + Alt + Space`) on Windows 10 & 11.**

Bring Raycast-style speed to Windows with **zero PowerShell subprocesses** inside any binary — native Core Audio COM, native WMI COM, native GDI `BitBlt` screenshots, native Win32 Registry & Clipboard APIs, and a native Win32 input dialog. Every tool compiles with LTO + strip (`#![windows_subsystem = "windows"]`) into a tiny silent executable (~150–350 KB) that launches in milliseconds with zero console flicker.

## Included Tools (83 Command Palette Actions)

| Tool | Actions | Native APIs Used | Start Menu Folder | Docs |
| :--- | :---: | :--- | :--- | :--- |
| **`winctl`** | 18 | Per-Monitor DPI v2, `DwmGetWindowAttribute`, `SetWindowPos` | `Window Management` | [tools/winctl](tools/winctl/README.md) |
| **`caffctl`** | 9 | Toolhelp32 process API, PowerToys Awake, `SetThreadExecutionState` | `Caffeinate` | [tools/caffctl](tools/caffctl/README.md) |
| **`brightctl`** | 9 | Native WMI COM (`IWbemLocator` → `WmiMonitorBrightnessMethods`) | `Brightness` | [tools/brightctl](tools/brightctl/README.md) |
| **`audioctl`** | 10 | Native Core Audio COM (`IMMDeviceEnumerator` → `IAudioEndpointVolume`) | `Audio Control` | [tools/audioctl](tools/audioctl/README.md) |
| **`dispctl`** | 6 | Native `RegSetValueExW`, `SC_MONITORPOWER`, `ShellExecuteW` | `Display Control` | [tools/dispctl](tools/dispctl/README.md) |
| **`powerctl`** | 9 | Native `LockWorkStation`, `powercfg`, confirmed `shutdown` | `Power Control` | [tools/powerctl](tools/powerctl/README.md) |
| **`netctl`** | 6 | Native `UdpSocket` route lookup, Win32 Clipboard, `tailscale` | `Network Control` | [tools/netctl](tools/netctl/README.md) |
| **`modectl`** | 5 | Composite workspace presets (`focus`, `presentation`, `away`, `bedtime`, `normal`) | `Modes` | [tools/modectl](tools/modectl/README.md) |
| **`shotctl`** | 5 | Native GDI `BitBlt`, pure-Rust `png`, `CF_DIB` clipboard, `ms-screenclip:` | `Screenshots` | [tools/shotctl](tools/shotctl/README.md) |
| **`colorctl`** | 6 | Eyedropper (`Win+Shift+C`), cursor pixel pick, HEX/RGB/HSL/HSV/CMYK convert, palette gen, PNG extract | `Color Picker` | [tools/colorctl](tools/colorctl/README.md) |

## Why `winpal`?

- **Millisecond execution**: Pure native Rust + Win32/COM — no PowerShell cold starts, no Electron, no background daemon overhead.
- **Tiny silent binaries**: LTO-optimized, stripped GUI executables (`#![windows_subsystem = "windows"]`) with zero console flicker.
- **Native Win32 input dialog**: Custom duration, brightness, and volume prompts open in <5 ms via `CreateWindowExW`.
- **Instant Command Palette integration**: Registers cleanly into `%APPDATA%\Microsoft\Windows\Start Menu\Programs\` so every action works in both **PowerToys Command Palette** (`Win + Alt + Space`) and Windows Search.

## Prerequisites

- **Windows 10 / 11** (64-bit)
- **Rust toolchain** ([rustup.rs](https://rustup.rs/) or `winget install Rustlang.Rustup`)
- **Microsoft PowerToys** with **Command Palette** enabled (`winget install Microsoft.PowerToys`)

## Quick Start (Windows)

```powershell
git clone https://github.com/fathurwithyou/winpal.git
cd winpal
.\scripts\install.ps1
```

Press **`Win + Alt + Space`** and type `maximize`, `caf`, `bright`, `mic`, `screenshot`, `screen off`, `tailscale`, or `mode`.

### Install a Single Tool

```powershell
.\scripts\install.ps1 -Tool audioctl
.\scripts\install.ps1 -Tool brightctl
.\scripts\install.ps1 -Tool shotctl
```

Valid `-Tool` values: `all`, `winctl`, `caffctl`, `brightctl`, `audioctl`, `dispctl`, `powerctl`, `netctl`, `modectl`, `shotctl`, `colorctl`.

> **Execution policy note:** If PowerShell blocks `.ps1` scripts, run:
> ```powershell
> powershell -ExecutionPolicy Bypass -File .\scripts\install.ps1
> ```

### Optional: Add `%USERPROFILE%\.local\bin` to `PATH`

Required only if you want to invoke tools or the `caffeinate` CLI directly from PowerShell, CMD, or SSH:

```powershell
$bin = "$env:USERPROFILE\.local\bin"
$current = [Environment]::GetEnvironmentVariable("Path", "User")
if ($current -notlike "*$bin*") {
    [Environment]::SetEnvironmentVariable("Path", "$current;$bin", "User")
}
```

## Reloading Command Palette & Uninstalling

```powershell
# Re-index Start Menu shortcuts in PowerToys Command Palette
.\scripts\reload-cmdpal.ps1

# Uninstall everything (or pass -Tool <name> to remove a single tool)
.\scripts\uninstall.ps1
```

## Workspace Structure

```text
winpal/
├── .github/workflows/ci.yml   # GitHub Actions CI (rustfmt, clippy, test, PS lint, release build)
├── .githooks/pre-commit       # Versioned pre-commit hook (enable via scripts/setup-hooks.ps1)
├── Cargo.toml                 # Cargo workspace + release size/LTO profile
├── crates/
│   └── winutil/               # Shared Win32 crate (InputBox, MsgBox, Clipboard, Registry, Toolhelp32)
├── scripts/
│   ├── install.ps1            # cargo build --release, install to ~/.local/bin, shortcuts, reload CmdPal
│   ├── uninstall.ps1          # Remove Start Menu shortcuts and installed binaries
│   ├── reload-cmdpal.ps1      # Restart Microsoft.CmdPal.UI to re-index shortcuts
│   └── setup-hooks.ps1        # Configure Git to use .githooks/
├── tools/
│   ├── winctl/                # Window management
│   ├── caffctl/               # Keep-awake + cli/ (caffeinate.ps1, caffeinate.cmd)
│   ├── brightctl/             # Display brightness (native WMI COM)
│   ├── audioctl/              # Volume & mic mute (native Core Audio COM)
│   ├── dispctl/               # Screen off & Dark/Light theme (native Registry)
│   ├── powerctl/              # Lock, sleep, hibernate, power plans
│   ├── netctl/                # Tailscale & IP clipboard helpers
│   ├── modectl/               # Composite workspace presets
│   ├── shotctl/               # Screenshots (native GDI BitBlt + PNG + CF_DIB)
│   └── colorctl/              # Color picker, converter, palette generator, PNG extractor
├── CONTRIBUTING.md
├── LICENSE
└── README.md
```

## Troubleshooting

- **Shortcuts do not appear in Command Palette:** Run `.\scripts\reload-cmdpal.ps1` and wait 2–3 seconds before pressing `Win + Alt + Space`.
- **`brightctl` on external monitors:** WMI controls built-in laptop panels; external monitors require DDC/CI support.
- **`powerctl` power plans missing:** Some Modern Standby laptops hide legacy `powercfg` schemes (Power Saver / High Performance).
- **`caffctl` without PowerToys Awake:** Falls back automatically to native `SetThreadExecutionState`.

## Contributing & License

Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md). Licensed under the [MIT License](LICENSE).
