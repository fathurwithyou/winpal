# shotctl

A native Rust Win32 GDI (`BitBlt`) + pure-Rust PNG screenshot utility for **Windows PowerToys Command Palette**. Captures save timestamped PNGs to `%USERPROFILE%\Pictures\Screenshots\` and copy `CF_DIB` straight to the clipboard with zero PowerShell overhead.

## Command Palette Actions (`Screenshots`)

| Shortcut Name | Argument | Behavior |
| :--- | :--- | :--- |
| `Screenshot Area (Snip)` | `area` | Open the native Windows Snipping Tool overlay (`ms-screenclip:`, same as `Win + Shift + S`) |
| `Screenshot Fullscreen` | `full` | Capture all monitors, save PNG, and copy to clipboard |
| `Screenshot Active Window` | `window` | Capture the active window (using DWM bounds), save PNG, and copy to clipboard |
| `Screenshot Delay 5s` | `delay` | Wait 5 seconds, capture all monitors, save PNG, and copy to clipboard |
| `Open Screenshots Folder` | `folder` | Open `%USERPROFILE%\Pictures\Screenshots\` in Explorer |

## Direct Usage

```powershell
shotctl area
shotctl full
shotctl window
shotctl delay
shotctl folder
```
