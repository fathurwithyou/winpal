# caffctl

A macOS `caffeinate`-style keep-awake utility for Windows written in Go with zero external dependencies. It provides both **PowerToys Command Palette** shortcuts (silent GUI binary via `PowerToys.Awake.exe`) and a companion **CLI wrapper** (`caffeinate`) for PowerShell, Command Prompt, Git Bash, and SSH sessions.

## Features

- Preset durations (`15m`, `30m`, `1h`, `2h`, `4h`, `forever`) right inside Command Palette
- Interactive **Custom** duration prompt (`15m`, `30m`, `1h`, `1h30m`, `2h`, `forever`, or `0` to stop)
- Replaces any previous running `PowerToys.Awake.exe` instance cleanly when setting a new timer
- Optional `--no-display` / `nodisplay` mode (keeps the PC awake while allowing the screen to turn off)
- Falls back to the native Windows `SetThreadExecutionState` API if `PowerToys.Awake.exe` is not found
- Companion `caffeinate` CLI with live countdown timer in foreground mode

## Installation

From the repository root:

```powershell
.\scripts\install.ps1 -Tool caffctl
```

This:
1. Builds `caffctl.exe` into `%USERPROFILE%\.local\bin\caffctl.exe`
2. Installs `caffeinate.ps1` and `caffeinate.cmd` into `%USERPROFILE%\.local\bin\`
3. Creates shortcuts under `Start Menu\Programs\Caffeinate\` using the PowerToys Awake icon
4. Reloads PowerToys Command Palette

## Command Palette Actions

Press **`Win + Alt + Space`** and type **`caf`**:

| Shortcut Name | Argument | Behavior |
| :--- | :--- | :--- |
| `Caffeinate Custom` | `custom` | Open an input dialog to enter any duration (`15m`, `1h30m`, `2h`, `forever`, `0` to stop) |
| `Caffeinate 15m` | `15m` | Keep PC & display awake for 15 minutes |
| `Caffeinate 30m` | `30m` | Keep PC & display awake for 30 minutes |
| `Caffeinate 1 Hour` | `1h` | Keep PC & display awake for 1 hour |
| `Caffeinate 2 Hours` | `2h` | Keep PC & display awake for 2 hours |
| `Caffeinate 4 Hours` | `4h` | Keep PC & display awake for 4 hours |
| `Caffeinate Forever` | `forever` | Keep PC & display awake indefinitely |
| `Caffeinate Status` | `status` | Show whether PowerToys Awake is currently running |
| `Caffeinate Stop` | `stop` | Stop PowerToys Awake immediately |

## Direct GUI Binary Usage

```powershell
caffctl 45m
caffctl 1h30m
caffctl nodisplay 2h
caffctl custom
caffctl status
caffctl stop
```

## Terminal / SSH CLI Usage (`caffeinate`)

The companion scripts in `cli/` expose a familiar `caffeinate` command in your `PATH`:

```powershell
caffeinate                  # Stay awake indefinitely until Ctrl+C
caffeinate 30m              # Stay awake for 30 minutes (foreground countdown)
caffeinate 1h30m            # Stay awake for 1 hour 30 minutes
caffeinate 3600             # Stay awake for 3600 seconds (1 hour)
caffeinate --bg 2h          # Run in background via PowerToys Awake (terminal/SSH may close)
caffeinate --no-display 1h  # Keep system awake, allow display to turn off
caffeinate --status         # Check whether PowerToys Awake is active
caffeinate --stop           # Stop background PowerToys Awake process
```

### Supported Duration Formats

- Pure integers: seconds (e.g., `90`, `3600`)
- Suffixed units: `h` (hours), `m` (minutes), `s` (seconds), combinable (e.g., `15m`, `2h`, `1h30m`, `1h15m30s`)
- Indefinite: `0`, `inf`, `infinite`, `forever`, `indefinite` (or empty in CLI mode)

## Manual Build

```powershell
cd tools\caffctl
go build -ldflags "-H=windowsgui -s -w" -o "$env:USERPROFILE\.local\bin\caffctl.exe" .
```
