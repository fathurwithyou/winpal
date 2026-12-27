# modectl

A lightweight composite launcher that chains tools from `win-cmd-pal-tools` into single-command workspace presets.

## Command Palette Actions (`Modes`)

| Shortcut Name | Argument | Actions Triggered |
| :--- | :--- | :--- |
| `Mode Focus` | `focus` | Brightness `40%` + Caffeinate `2h` |
| `Mode Presentation` | `presentation` | Brightness `100%` + Caffeinate `forever` |
| `Mode Away SSH` | `away` | Caffeinate `forever` + Screen Off |
| `Mode Bedtime` | `bedtime` | Brightness `10%` + Dark Mode + Stop Caffeinate |
| `Mode Normal` | `normal` | Brightness `60%` + Stop Caffeinate |

## Direct Usage

```powershell
modectl focus
modectl away
modectl normal
```
