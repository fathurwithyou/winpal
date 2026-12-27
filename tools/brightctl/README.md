# brightctl

A native Rust Win32/COM utility to control built-in laptop display brightness on Windows directly via WMI COM (`IWbemLocator` / `WmiMonitorBrightnessMethods`) with zero PowerShell overhead.

## Command Palette Actions (`Brightness`)

| Shortcut Name | Argument | Behavior |
| :--- | :--- | :--- |
| `Brightness Custom` | `custom` | Prompt for any value (`0–100`) or relative step (`+10`, `-10`) |
| `Brightness 10%` – `100%` | `10`, `25`, `50`, `75`, `100` | Set brightness to preset percentage |
| `Brightness +10%` / `-10%` | `+10`, `-10` | Adjust brightness relative to current level |
| `Brightness Status` | `status` | Display current brightness percentage |

## Direct Usage

```powershell
brightctl 50
brightctl +15
brightctl -20
brightctl status
```

> **Note:** WMI controls built-in laptop displays only. External monitors require DDC/CI support.
