# audioctl

A native Rust Win32/COM utility to control default Windows audio output volume, master mute, and microphone mute directly via the Core Audio COM API (`IMMDeviceEnumerator` / `IAudioEndpointVolume`) with zero PowerShell overhead.

## Command Palette Actions (`Audio Control`)

| Shortcut Name | Argument | Behavior |
| :--- | :--- | :--- |
| `Audio Mute Toggle` | `mute` | Toggle master output mute |
| `Mic Mute Toggle` | `mic` | Toggle default microphone mute and show state |
| `Volume Custom` | `custom` | Prompt for any volume (`0–100`) or relative step (`+10`, `-10`) |
| `Volume 25%` – `100%` | `25`, `50`, `75`, `100` | Set master volume to preset percentage |
| `Volume +10%` / `-10%` | `+10`, `-10` | Adjust master volume relative to current level |
| `Audio Status` | `status` | Show current volume, output mute, and mic mute state |

## Direct Usage

```powershell
audioctl 40
audioctl +10
audioctl mute
audioctl mic
audioctl status
```
