# notectl

A native Rust quick scratchpad & notes utility for **Windows PowerToys Command Palette**. Notes are stored as plain Markdown in `%USERPROFILE%\Documents\WinPal Notes\scratchpad.md`.

## Command Palette Actions (`Quick Notes`)

| Shortcut Name | Argument | Behavior |
| :--- | :--- | :--- |
| `Quick Note` | `add` | Prompt for a note and append with timestamp to `scratchpad.md` |
| `Open Scratchpad` | `open` | Open `scratchpad.md` in your default Markdown editor |
| `Copy Scratchpad` | `copy` | Copy all scratchpad notes to the clipboard |
| `Clear Scratchpad` | `clear` | Clear `scratchpad.md` (with confirmation) |
| `Open Notes Folder` | `folder` | Open `%USERPROFILE%\Documents\WinPal Notes\` in Explorer |
