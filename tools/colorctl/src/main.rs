#![windows_subsystem = "windows"]

use std::collections::HashMap;
use std::fmt;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::thread;
use std::time::Duration;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC, HDC};
use windows::Win32::System::Performance::QueryPerformanceCounter;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
use winutil::{Result, WinError};

const TITLE: &str = "Color Picker";
const VK_LWIN: u8 = 0x5B;
const VK_LSHIFT: u8 = 0xA0;
const VK_C: u8 = 0x43;

const CSS_COLORS: &[(&str, Rgb)] = &[
    ("black", Rgb::new(0, 0, 0)),
    ("white", Rgb::new(255, 255, 255)),
    ("red", Rgb::new(255, 0, 0)),
    ("crimson", Rgb::new(220, 20, 60)),
    ("coral", Rgb::new(255, 127, 80)),
    ("tomato", Rgb::new(255, 99, 71)),
    ("orange", Rgb::new(255, 165, 0)),
    ("gold", Rgb::new(255, 215, 0)),
    ("yellow", Rgb::new(255, 255, 0)),
    ("khaki", Rgb::new(240, 230, 140)),
    ("lime", Rgb::new(0, 255, 0)),
    ("limegreen", Rgb::new(50, 205, 50)),
    ("forestgreen", Rgb::new(34, 139, 34)),
    ("green", Rgb::new(0, 128, 0)),
    ("emerald", Rgb::new(16, 185, 129)),
    ("teal", Rgb::new(0, 128, 128)),
    ("cyan", Rgb::new(0, 255, 255)),
    ("turquoise", Rgb::new(64, 224, 208)),
    ("skyblue", Rgb::new(135, 206, 235)),
    ("dodgerblue", Rgb::new(30, 144, 255)),
    ("royalblue", Rgb::new(65, 105, 225)),
    ("blue", Rgb::new(0, 0, 255)),
    ("navy", Rgb::new(0, 0, 128)),
    ("indigo", Rgb::new(75, 0, 130)),
    ("slateblue", Rgb::new(106, 90, 205)),
    ("purple", Rgb::new(128, 0, 128)),
    ("violet", Rgb::new(238, 130, 238)),
    ("magenta", Rgb::new(255, 0, 255)),
    ("hotpink", Rgb::new(255, 105, 180)),
    ("pink", Rgb::new(255, 192, 203)),
    ("brown", Rgb::new(165, 42, 42)),
    ("chocolate", Rgb::new(210, 105, 30)),
    ("tan", Rgb::new(210, 180, 140)),
    ("beige", Rgb::new(245, 245, 220)),
    ("ivory", Rgb::new(255, 255, 240)),
    ("silver", Rgb::new(192, 192, 192)),
    ("gray", Rgb::new(128, 128, 128)),
    ("slategray", Rgb::new(112, 128, 144)),
    ("dimgray", Rgb::new(105, 105, 105)),
    ("charcoal", Rgb::new(54, 69, 79)),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Rgb {
    r: u8,
    g: u8,
    b: u8,
}

impl Rgb {
    const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    fn to_hsl(self) -> (u16, u8, u8) {
        let r = f64::from(self.r) / 255.0;
        let g = f64::from(self.g) / 255.0;
        let b = f64::from(self.b) / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let l = (max + min) / 2.0;
        let d = max - min;
        if d == 0.0 {
            return (0, 0, (l * 100.0).round() as u8);
        }
        let s = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        let mut h = if max == r {
            (g - b) / d + if g < b { 6.0 } else { 0.0 }
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        h *= 60.0;
        (
            h.round() as u16 % 360,
            (s * 100.0).round() as u8,
            (l * 100.0).round() as u8,
        )
    }

    fn to_hsv(self) -> (u16, u8, u8) {
        let r = f64::from(self.r) / 255.0;
        let g = f64::from(self.g) / 255.0;
        let b = f64::from(self.b) / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let d = max - min;
        let (h, _, _) = self.to_hsl();
        let s = if max == 0.0 { 0.0 } else { d / max };
        (h, (s * 100.0).round() as u8, (max * 100.0).round() as u8)
    }

    fn to_cmyk(self) -> (u8, u8, u8, u8) {
        let r = f64::from(self.r) / 255.0;
        let g = f64::from(self.g) / 255.0;
        let b = f64::from(self.b) / 255.0;
        let k = 1.0 - r.max(g).max(b);
        if (1.0 - k).abs() < f64::EPSILON {
            return (0, 0, 0, 100);
        }
        let c = (1.0 - r - k) / (1.0 - k);
        let m = (1.0 - g - k) / (1.0 - k);
        let y = (1.0 - b - k) / (1.0 - k);
        (
            (c * 100.0).round() as u8,
            (m * 100.0).round() as u8,
            (y * 100.0).round() as u8,
            (k * 100.0).round() as u8,
        )
    }

    fn from_hsl(h: f64, s: f64, l: f64) -> Self {
        let h = ((h % 360.0) + 360.0) % 360.0;
        let s = s.clamp(0.0, 100.0) / 100.0;
        let l = l.clamp(0.0, 100.0) / 100.0;
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = l - c / 2.0;
        let (r1, g1, b1) = match h as u16 {
            0..=59 => (c, x, 0.0),
            60..=119 => (x, c, 0.0),
            120..=179 => (0.0, c, x),
            180..=239 => (0.0, x, c),
            240..=299 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        Self::new(
            ((r1 + m) * 255.0).round() as u8,
            ((g1 + m) * 255.0).round() as u8,
            ((b1 + m) * 255.0).round() as u8,
        )
    }

    fn nearest_name(self) -> &'static str {
        CSS_COLORS
            .iter()
            .min_by_key(|(_, c)| {
                let dr = i32::from(self.r) - i32::from(c.r);
                let dg = i32::from(self.g) - i32::from(c.g);
                let db = i32::from(self.b) - i32::from(c.b);
                dr * dr + dg * dg + db * db
            })
            .map(|(name, _)| *name)
            .unwrap_or("unknown")
    }
}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (h, s, l) = self.to_hsl();
        let (hv, sv, vv) = self.to_hsv();
        let (c, m, y, k) = self.to_cmyk();
        write!(
            f,
            "HEX:  {}\nRGB:  rgb({}, {}, {})\nHSL:  hsl({}deg, {}%, {}%)\nHSV:  hsv({}deg, {}%, {}%)\nCMYK: cmyk({}%, {}%, {}%, {}%)\nName: {}",
            self.hex(),
            self.r,
            self.g,
            self.b,
            h,
            s,
            l,
            hv,
            sv,
            vv,
            c,
            m,
            y,
            k,
            self.nearest_name()
        )
    }
}

impl FromStr for Rgb {
    type Err = WinError;

    fn from_str(raw: &str) -> Result<Self> {
        let s = raw.trim();
        let lower = s.to_ascii_lowercase();

        if let Some((_, color)) = CSS_COLORS.iter().find(|(n, _)| *n == lower) {
            return Ok(*color);
        }

        if let Some(hex) = lower.strip_prefix('#').or_else(|| {
            (lower.len() == 6 && lower.chars().all(|c| c.is_ascii_hexdigit()))
                .then_some(lower.as_str())
        }) {
            return match hex.len() {
                3 => {
                    let expand = |i: usize| {
                        u8::from_str_radix(&hex[i..=i], 16)
                            .map(|v| v * 17)
                            .map_err(|_| WinError::invalid(format!("Invalid hex color: \"{raw}\"")))
                    };
                    Ok(Self::new(expand(0)?, expand(1)?, expand(2)?))
                }
                6 => {
                    let byte = |i: usize| {
                        u8::from_str_radix(&hex[i..i + 2], 16)
                            .map_err(|_| WinError::invalid(format!("Invalid hex color: \"{raw}\"")))
                    };
                    Ok(Self::new(byte(0)?, byte(2)?, byte(4)?))
                }
                _ => Err(WinError::invalid(format!("Invalid hex color: \"{raw}\""))),
            };
        }

        if let Some(inner) = lower.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
            let nums: Vec<u8> = inner
                .split(',')
                .map(|p| p.trim().parse::<u8>())
                .collect::<std::result::Result<_, _>>()
                .map_err(|_| WinError::invalid(format!("Invalid rgb() color: \"{raw}\"")))?;
            if nums.len() == 3 {
                return Ok(Self::new(nums[0], nums[1], nums[2]));
            }
        }

        if let Some(inner) = lower.strip_prefix("hsl(").and_then(|v| v.strip_suffix(')')) {
            let nums: Vec<f64> = inner
                .split(',')
                .map(|p| {
                    p.trim()
                        .trim_end_matches("deg")
                        .trim_end_matches('%')
                        .parse::<f64>()
                })
                .collect::<std::result::Result<_, _>>()
                .map_err(|_| WinError::invalid(format!("Invalid hsl() color: \"{raw}\"")))?;
            if nums.len() == 3 {
                return Ok(Self::from_hsl(nums[0], nums[1], nums[2]));
            }
        }

        Err(WinError::invalid(format!(
            "Unrecognized color \"{raw}\"\nExamples: #1E90FF, rgb(30, 144, 255), hsl(210, 100%, 56%), coral"
        )))
    }
}

enum Action {
    Pick,
    Cursor,
    Convert(Option<String>),
    Generate,
    Name(Option<String>),
    Extract(Option<PathBuf>),
}

impl Action {
    fn from_args(args: &[String]) -> Result<Self> {
        let Some(cmd) = args.get(1) else {
            return Ok(Self::Pick);
        };
        let rest = args.get(2).cloned();
        match cmd.trim().to_ascii_lowercase().as_str() {
            "pick" | "eyedropper" => Ok(Self::Pick),
            "cursor" | "pixel" => Ok(Self::Cursor),
            "convert" => Ok(Self::Convert(rest)),
            "generate" | "palette" | "random" => Ok(Self::Generate),
            "name" | "names" => Ok(Self::Name(rest)),
            "extract" | "image" => Ok(Self::Extract(rest.map(PathBuf::from))),
            other => Err(WinError::invalid(format!(
                "Unknown action: \"{other}\"\nUse: pick, cursor, convert, generate, name, extract"
            ))),
        }
    }
}

struct ScreenDc(HDC);
impl Drop for ScreenDc {
    fn drop(&mut self) {
        unsafe {
            ReleaseDC(HWND::default(), self.0);
        }
    }
}

fn trigger_powertoys_picker() {
    thread::sleep(Duration::from_millis(80));
    unsafe {
        keybd_event(VK_LWIN, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_LSHIFT, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_C, 0, KEYBD_EVENT_FLAGS(0), 0);
        thread::sleep(Duration::from_millis(30));
        keybd_event(VK_C, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_LSHIFT, 0, KEYEVENTF_KEYUP, 0);
        keybd_event(VK_LWIN, 0, KEYEVENTF_KEYUP, 0);
    }
}

fn pick_cursor_color() -> Result<Rgb> {
    let mut pt = POINT::default();
    unsafe {
        GetCursorPos(&mut pt).map_err(|e| WinError::api("GetCursorPos", e))?;
        let dc = ScreenDc(GetDC(HWND::default()));
        if dc.0.is_invalid() {
            return Err(WinError::api("GetDC", "returned null"));
        }
        let cr = GetPixel(dc.0, pt.x, pt.y).0;
        Ok(Rgb::new(
            (cr & 0xFF) as u8,
            ((cr >> 8) & 0xFF) as u8,
            ((cr >> 16) & 0xFF) as u8,
        ))
    }
}

fn generate_palette() -> Vec<Rgb> {
    let mut counter = 0i64;
    unsafe {
        let _ = QueryPerformanceCounter(&mut counter);
    }
    let seed = (counter as u64)
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    let base_h = (seed % 360) as f64;
    let base_s = 58.0 + ((seed >> 16) % 28) as f64;
    let base_l = 45.0 + ((seed >> 32) % 18) as f64;

    [
        (base_h, base_s, base_l),
        (base_h + 30.0, base_s, (base_l + 8.0).min(85.0)),
        (base_h + 180.0, base_s, base_l),
        (
            base_h + 210.0,
            (base_s - 10.0).max(25.0),
            (base_l - 12.0).max(20.0),
        ),
        (base_h, (base_s - 25.0).max(15.0), (base_l + 28.0).min(92.0)),
    ]
    .into_iter()
    .map(|(h, s, l)| Rgb::from_hsl(h, s, l))
    .collect()
}

fn pick_png_file() -> Option<PathBuf> {
    let mut buf = vec![0u16; 1024];
    let filter: Vec<u16> = "PNG Images (*.png)\0*.png\0All Files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let title = winutil::to_wide("Select PNG Image to Extract Colors");
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST,
        ..Default::default()
    };
    let ok = unsafe { GetOpenFileNameW(&mut ofn).as_bool() };
    if !ok {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..end])))
}

fn extract_dominant_colors(path: &Path, count: usize) -> Result<Vec<Rgb>> {
    let file = File::open(path).map_err(|e| WinError::api("File::open", e))?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| WinError::api("png::read_info", e))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| WinError::api("png::next_frame", e))?;
    let bytes = &buf[..info.buffer_size()];

    let stride = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        _ => return Err(WinError::invalid("Unsupported PNG color format")),
    };

    #[derive(Default)]
    struct Bucket {
        count: u64,
        r: u64,
        g: u64,
        b: u64,
    }

    let mut buckets: HashMap<(u8, u8, u8), Bucket> = HashMap::new();
    let step = (bytes.len() / stride / 20_000).max(1) * stride;
    let mut i = 0;
    while i + stride <= bytes.len() {
        let (r, g, b, a) = match stride {
            4 => (bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]),
            3 => (bytes[i], bytes[i + 1], bytes[i + 2], 255),
            2 => (bytes[i], bytes[i], bytes[i], bytes[i + 1]),
            _ => (bytes[i], bytes[i], bytes[i], 255),
        };
        if a >= 128 {
            let entry = buckets.entry((r >> 4, g >> 4, b >> 4)).or_default();
            entry.count += 1;
            entry.r += u64::from(r);
            entry.g += u64::from(g);
            entry.b += u64::from(b);
        }
        i += step;
    }

    let mut ranked: Vec<Bucket> = buckets.into_values().collect();
    ranked.sort_unstable_by_key(|b| std::cmp::Reverse(b.count));
    Ok(ranked
        .into_iter()
        .take(count)
        .map(|b| {
            Rgb::new(
                (b.r / b.count) as u8,
                (b.g / b.count) as u8,
                (b.b / b.count) as u8,
            )
        })
        .collect())
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let args: Vec<String> = std::env::args().collect();
    winutil::run_app(TITLE, || match Action::from_args(&args)? {
        Action::Pick => {
            trigger_powertoys_picker();
            Ok(())
        }
        Action::Cursor => {
            let color = pick_cursor_color()?;
            winutil::set_clipboard_text(&color.hex())?;
            winutil::msg_info(
                TITLE,
                &format!("Copied {} to clipboard\n\n{color}", color.hex()),
            );
            Ok(())
        }
        Action::Convert(input) => {
            let raw = match input {
                Some(v) => v,
                None => match winutil::prompt_input(
                    "Convert Color",
                    "Enter color (#HEX, rgb(r,g,b), hsl(h,s%,l%), or CSS name):",
                    "#1E90FF",
                ) {
                    Some(v) => v,
                    None => return Ok(()),
                },
            };
            let color: Rgb = raw.parse()?;
            winutil::set_clipboard_text(&color.hex())?;
            winutil::msg_info(
                "Convert Color",
                &format!("Copied {} to clipboard\n\n{color}", color.hex()),
            );
            Ok(())
        }
        Action::Generate => {
            let palette = generate_palette();
            let csv = palette
                .iter()
                .map(|c| c.hex())
                .collect::<Vec<_>>()
                .join(", ");
            winutil::set_clipboard_text(&csv)?;
            let lines = palette
                .iter()
                .map(|c| format!("{}  ({})", c.hex(), c.nearest_name()))
                .collect::<Vec<_>>()
                .join("\n");
            winutil::msg_info(
                "Generate Colors",
                &format!("Copied palette to clipboard:\n{csv}\n\n{lines}"),
            );
            Ok(())
        }
        Action::Name(input) => {
            let raw = match input {
                Some(v) => v,
                None => match winutil::prompt_input(
                    "Color Name",
                    "Enter HEX or RGB to find nearest CSS color name:",
                    "#FF6347",
                ) {
                    Some(v) => v,
                    None => return Ok(()),
                },
            };
            let color: Rgb = raw.parse()?;
            let name = color.nearest_name();
            winutil::set_clipboard_text(name)?;
            winutil::msg_info(
                "Color Name",
                &format!("Copied \"{name}\" to clipboard\n\n{color}"),
            );
            Ok(())
        }
        Action::Extract(path) => {
            let Some(img_path) = path.or_else(pick_png_file) else {
                return Ok(());
            };
            let colors = extract_dominant_colors(&img_path, 5)?;
            let csv = colors
                .iter()
                .map(|c| c.hex())
                .collect::<Vec<_>>()
                .join(", ");
            winutil::set_clipboard_text(&csv)?;
            let lines = colors
                .iter()
                .map(|c| format!("{}  ({})", c.hex(), c.nearest_name()))
                .collect::<Vec<_>>()
                .join("\n");
            winutil::msg_info(
                "Extract Colors",
                &format!(
                    "Copied dominant palette to clipboard:\n{csv}\n\n{lines}\n\nFile: {}",
                    img_path.display()
                ),
            );
            Ok(())
        }
    });
}

#[cfg(test)]
mod tests {
    use super::Rgb;

    #[test]
    fn parses_hex_rgb_hsl_and_names() {
        assert_eq!("#1e90ff".parse::<Rgb>().unwrap(), Rgb::new(30, 144, 255));
        assert_eq!("#f0a".parse::<Rgb>().unwrap(), Rgb::new(255, 0, 170));
        assert_eq!(
            "rgb(255, 99, 71)".parse::<Rgb>().unwrap(),
            Rgb::new(255, 99, 71)
        );
        assert_eq!(
            "hsl(0, 100%, 50%)".parse::<Rgb>().unwrap(),
            Rgb::new(255, 0, 0)
        );
        assert_eq!("coral".parse::<Rgb>().unwrap(), Rgb::new(255, 127, 80));
        assert_eq!(Rgb::new(255, 99, 71).nearest_name(), "tomato");
        assert!("notacolor".parse::<Rgb>().is_err());
    }
}
