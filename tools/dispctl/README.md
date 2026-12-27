# dispctl

A native Rust Win32 utility for quick Windows display and Dark/Light theme actions using direct Registry and `SC_MONITORPOWER` APIs.

## Command Palette Actions (`Display Control`)

| Shortcut Name | Argument | Behavior |
| :--- | :--- | :--- |
| `Screen Off` | `off` | Turn off the monitor immediately without sleeping the PC (pairs well with `caffctl` / SSH) |
| `Dark Mode` | `dark` | Switch Windows apps and system UI to Dark Mode |
| `Light Mode` | `light` | Switch Windows apps and system UI to Light Mode |
| `Toggle Theme` | `theme` | Toggle between Dark and Light Mode |
| `Night Light Settings` | `nightlight` | Open Windows Night Light settings |
| `Display Settings` | `display` | Open Windows Display / HDR settings |

## Direct Usage

```powershell
dispctl off
dispctl dark
dispctl theme
```
