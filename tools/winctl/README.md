# winctl

A lightweight, DPI-aware Windows window management utility written in Go with zero external dependencies. It targets the top-most active application window (automatically skipping Command Palette, PowerToys overlays, hidden/cloaked windows, tool windows, and taskbar/shell hosts) and applies accurate positioning by compensating for invisible DWM extended frame borders.

## Features

- Per-Monitor DPI Awareness v2
- DWM extended frame inset compensation (clean snapping for Electron, Chromium, Edge, and modern Windows apps)
- Applies positioning twice so resized windows recalculate shadows/borders cleanly
- Silent GUI binary (`-H=windowsgui`) with zero console flicker
- Brief settle delay (`60 ms`) so Command Palette finishes dismissing before the action targets the underlying window

## Installation

From the repository root:

```powershell
.\scripts\install.ps1 -Tool winctl
```

This builds `winctl.exe` into `%USERPROFILE%\.local\bin\winctl.exe`, creates shortcuts under `Start Menu\Programs\Window Management\`, and reloads PowerToys Command Palette.

## Command Palette Actions

Press **`Win + Alt + Space`** and search for any of the following:

| Shortcut Name | Argument | Behavior |
| :--- | :--- | :--- |
| `Maximize Window` | `maximize` | Maximize the active window |
| `Unmaximize Window` | `unmaximize` | Restore if maximized; otherwise resize to 75% centered |
| `Minimize Window` | `minimize` | Minimize the active window |
| `Center Window` | `center` | Resize to 80% of the work area and center it |
| `Almost Maximize` | `almostmax` | Resize to 92% of the work area and center it |
| `Make Larger` | `larger` | Increase width & height by 15% (clamped to work area) |
| `Make Smaller` | `smaller` | Shrink width & height by 15% (or restore to 75% if maximized) |
| `Left Half` | `left` | Snap to left 50% of the work area |
| `Right Half` | `right` | Snap to right 50% of the work area |
| `Top Half` | `top` | Snap to top 50% of the work area |
| `Bottom Half` | `bottom` | Snap to bottom 50% of the work area |
| `Top Left Quarter` | `topleft` | Snap to top-left 25% quarter |
| `Top Right Quarter` | `topright` | Snap to top-right 25% quarter |
| `Bottom Left Quarter` | `bottomleft` | Snap to bottom-left 25% quarter |
| `Bottom Right Quarter` | `bottomright` | Snap to bottom-right 25% quarter |
| `Snap Layouts` | `snaplayouts` | Trigger Windows Snap Layouts (`Win + Z`) |
| `Native Split Left` | `splitleft` | Trigger native Windows snap left (`Win + Left`) |
| `Native Split Right` | `splitright` | Trigger native Windows snap right (`Win + Right`) |

## Direct Usage

```powershell
winctl left
winctl center
winctl maximize
```

Aliases supported in `main.go`: `max` (`maximize`), `restore` (`unmaximize`), `min` (`minimize`).

## Manual Build

```powershell
cd tools\winctl
go build -ldflags "-H=windowsgui -s -w" -o "$env:USERPROFILE\.local\bin\winctl.exe" .
```
