# powerctl

A native Rust Win32 utility for Windows session actions (`LockWorkStation`, sleep, hibernate, confirmed restart/shutdown) and power plan switching.

## Command Palette Actions (`Power Control`)

| Shortcut Name | Argument | Behavior |
| :--- | :--- | :--- |
| `Lock PC` | `lock` | Lock the Windows session |
| `Sleep PC` | `sleep` | Put the PC to sleep |
| `Hibernate PC` | `hibernate` | Hibernate the PC |
| `Restart PC` | `restart` | Restart the PC (confirmation dialog) |
| `Shutdown PC` | `shutdown` | Shut down the PC (confirmation dialog) |
| `Power Plan Saver` | `saver` | Activate Power Saver plan |
| `Power Plan Balanced` | `balanced` | Activate Balanced power plan |
| `Power Plan Performance` | `performance` | Activate High Performance power plan |
| `Power Plan Status` | `status` | Display the active Windows power plan |

## Direct Usage

```powershell
powerctl lock
powerctl balanced
powerctl status
```

> **Note:** On some Modern Standby laptops, legacy `powercfg` plans (Saver / High Performance) may be hidden by Windows firmware.
