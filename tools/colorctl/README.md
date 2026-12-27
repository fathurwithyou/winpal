# colorctl

A native Rust Win32 color picker, converter, palette generator, and PNG dominant-color extractor for **Windows PowerToys Command Palette**.

## Command Palette Actions (`Color Picker`)

| Shortcut Name | Argument | Behavior |
| :--- | :--- | :--- |
| `Pick Color` | `pick` | Native live floating color preview following the cursor; left-click to pick & copy `#HEX`, right-click/Esc to cancel |
| `Pick Pixel Under Cursor` | `cursor` | Sample the exact pixel under the mouse cursor, copy `#HEX`, and show all formats |
| `Convert Color` | `convert` | Prompt for HEX, `rgb()`, `hsl()`, or CSS name and convert to HEX, RGB, HSL, HSV, CMYK, and CSS name |
| `Generate Colors` | `generate` | Generate a harmonious 5-color palette and copy HEX values to clipboard |
| `Color Names` | `name` | Find the nearest CSS color name for any HEX/RGB color |
| `Extract Color from Image` | `extract` | Pick a PNG image and extract its top 5 dominant colors to clipboard |

## Direct Usage

```powershell
colorctl pick
colorctl cursor
colorctl convert "#1E90FF"
colorctl generate
colorctl name "#FF6347"
colorctl extract C:\path\to\image.png
```
