# netctl

A native Rust Win32 utility for quick network, IP clipboard (`OpenClipboard`/`SetClipboardData`), and Tailscale controls on Windows.

## Command Palette Actions (`Network Control`)

| Shortcut Name | Argument | Behavior |
| :--- | :--- | :--- |
| `Copy Tailscale IP` | `copy-tailscale` | Copy Tailscale IPv4 address to clipboard |
| `Copy Local IP` | `copy-ip` | Copy active Wi-Fi/Ethernet IPv4 address to clipboard |
| `Tailscale Status` | `tailscale-status` | Show `tailscale status` output |
| `Tailscale Up` | `tailscale-up` | Connect Tailscale |
| `Tailscale Down` | `tailscale-down` | Disconnect Tailscale |
| `Flush DNS` | `flush-dns` | Flush Windows DNS resolver cache |

## Direct Usage

```powershell
netctl copy-tailscale
netctl copy-ip
netctl tailscale-status
netctl flush-dns
```
