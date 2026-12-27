# sysctl

A native Rust Win32 system utilities tool for **Windows PowerToys Command Palette**.

## Command Palette Actions (`System Control`)

| Shortcut Name | Argument | Behavior |
| :--- | :--- | :--- |
| `Empty Recycle Bin` | `empty-trash` | Permanently empty the Recycle Bin (with confirmation) |
| `Open Recycle Bin` | `open-trash` | Open the Recycle Bin in File Explorer |
| `Toggle Hidden Files` | `hidden-files` | Toggle showing hidden files in File Explorer |
| `Hide Other Apps` | `hide-others` | Minimize all visible windows except the frontmost app |
| `Quit Other Apps` | `quit-others` | Gracefully close (`WM_CLOSE`) all other visible windows (with confirmation) |
| `Restart Frontmost App` | `restart-app` | Close and relaunch the currently focused desktop app |
