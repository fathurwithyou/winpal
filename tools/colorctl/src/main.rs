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
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, GetDC, GetPixel,
    GetStockObject, InvalidateRect, ReleaseDC, SelectObject, SetBkMode, SetTextColor, TextOutW,
    DEFAULT_GUI_FONT, HDC, HGDIOBJ, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Performance::QueryPerformanceCounter;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, PeekMessageW,
    RegisterClassW, SetWindowPos, ShowWindow, TranslateMessage, CS_HREDRAW, CS_VREDRAW, HMENU,
    HWND_TOPMOST, MSG, PM_REMOVE, SWP_NOACTIVATE, SWP_NOSIZE, SW_SHOWNOACTIVATE, WM_PAINT,
    WNDCLASSW, WS_BORDER, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};
use winutil::{Result, WinError};

const TITLE: &str = "Color Picker";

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

    fn adjust_lightness(self, delta: f64) -> Self {
        let (h, s, l) = self.to_hsl();
        Self::from_hsl(
            f64::from(h),
            f64::from(s),
            (f64::from(l) + delta).clamp(0.0, 100.0),
        )
    }

    const fn invert(self) -> Self {
        Self::new(255 - self.r, 255 - self.g, 255 - self.b)
    }

    fn luminance(self) -> f64 {
        let lin = |c: u8| {
            let v = f64::from(c) / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(self.r) + 0.7152 * lin(self.g) + 0.0722 * lin(self.b)
    }

    fn contrast_ratio(self, other: Self) -> f64 {
        let l1 = self.luminance();
        let l2 = other.luminance();
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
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
    Lighten(Option<String>),
    Darken(Option<String>),
    Invert(Option<String>),
    Contrast(Option<String>, Option<String>),
}

impl Action {
    fn from_args(args: &[String]) -> Result<Self> {
        let Some(cmd) = args.get(1) else {
            return Ok(Self::Pick);
        };
        let arg1 = args.get(2).cloned();
        let arg2 = args.get(3).cloned();
        match cmd.trim().to_ascii_lowercase().as_str() {
            "pick" | "eyedropper" => Ok(Self::Pick),
            "cursor" | "pixel" => Ok(Self::Cursor),
            "convert" => Ok(Self::Convert(arg1)),
            "generate" | "palette" | "random" => Ok(Self::Generate),
            "name" | "names" => Ok(Self::Name(arg1)),
            "extract" | "image" => Ok(Self::Extract(arg1.map(PathBuf::from))),
            "lighten" => Ok(Self::Lighten(arg1)),
            "darken" => Ok(Self::Darken(arg1)),
            "invert" => Ok(Self::Invert(arg1)),
            "contrast" | "wcag" => Ok(Self::Contrast(arg1, arg2)),
            other => Err(WinError::invalid(format!(
                "Unknown action: \"{other}\"\nUse: pick, cursor, convert, generate, name, extract, lighten, darken, invert, contrast"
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

static LIVE_COLOR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

unsafe extern "system" fn preview_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_PAINT {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let packed = LIVE_COLOR.load(std::sync::atomic::Ordering::Relaxed);
        let rgb = Rgb::new(
            ((packed >> 16) & 0xFF) as u8,
            ((packed >> 8) & 0xFF) as u8,
            (packed & 0xFF) as u8,
        );

        let bg = CreateSolidBrush(COLORREF(0x0022_2222));
        let full = RECT {
            left: 0,
            top: 0,
            right: 190,
            bottom: 52,
        };
        FillRect(hdc, &full, bg);
        let _ = DeleteObject(bg);

        let cr = u32::from(rgb.r) | (u32::from(rgb.g) << 8) | (u32::from(rgb.b) << 16);
        let swatch_brush = CreateSolidBrush(COLORREF(cr));
        let swatch = RECT {
            left: 8,
            top: 8,
            right: 42,
            bottom: 42,
        };
        FillRect(hdc, &swatch, swatch_brush);
        let _ = DeleteObject(swatch_brush);

        let font = GetStockObject(DEFAULT_GUI_FONT);
        let prev_font: HGDIOBJ = SelectObject(hdc, font);
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(0x00FF_FFFF));
        let line1 = winutil::to_wide(&rgb.hex());
        let _ = TextOutW(hdc, 52, 9, &line1[..line1.len() - 1]);
        SetTextColor(hdc, COLORREF(0x00BB_BBBB));
        let line2 = winutil::to_wide(rgb.nearest_name());
        let _ = TextOutW(hdc, 52, 27, &line2[..line2.len() - 1]);
        SelectObject(hdc, prev_font);

        let _ = EndPaint(hwnd, &ps);
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn interactive_pick() -> Result<Option<Rgb>> {
    thread::sleep(Duration::from_millis(120));
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(PCWSTR::null())
            .map_err(|e| WinError::api("GetModuleHandleW", e))?
            .into();
        let cls = winutil::to_wide("WinPalColorPreview");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(preview_proc),
            hInstance: hinst,
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(cls.as_ptr()),
            PCWSTR::null(),
            WS_POPUP | WS_BORDER | WS_VISIBLE,
            0,
            0,
            190,
            52,
            HWND::default(),
            HMENU::default(),
            hinst,
            None,
        )
        .map_err(|e| WinError::api("CreateWindowExW", e))?;

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        while (GetAsyncKeyState(i32::from(VK_LBUTTON.0)) as u16 & 0x8000) != 0 {
            thread::sleep(Duration::from_millis(10));
        }

        let mut picked = None;
        let mut msg = MSG::default();
        loop {
            while PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if (GetAsyncKeyState(i32::from(VK_ESCAPE.0)) as u16 & 0x8000) != 0
                || (GetAsyncKeyState(i32::from(VK_RBUTTON.0)) as u16 & 0x8000) != 0
            {
                break;
            }

            let mut pt = POINT::default();
            if GetCursorPos(&mut pt).is_ok() {
                let color = sample_pixel(pt.x, pt.y)?;
                let packed =
                    (u32::from(color.r) << 16) | (u32::from(color.g) << 8) | u32::from(color.b);
                LIVE_COLOR.store(packed, std::sync::atomic::Ordering::Relaxed);
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    pt.x + 18,
                    pt.y + 18,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE,
                );
                let _ = InvalidateRect(hwnd, None, false);

                if (GetAsyncKeyState(i32::from(VK_LBUTTON.0)) as u16 & 0x8000) != 0 {
                    picked = Some(color);
                    break;
                }
            }
            thread::sleep(Duration::from_millis(16));
        }

        let _ = DestroyWindow(hwnd);
        Ok(picked)
    }
}

fn sample_pixel(x: i32, y: i32) -> Result<Rgb> {
    unsafe {
        let dc = ScreenDc(GetDC(HWND::default()));
        if dc.0.is_invalid() {
            return Err(WinError::api("GetDC", "returned null"));
        }
        let cr = GetPixel(dc.0, x, y).0;
        Ok(Rgb::new(
            (cr & 0xFF) as u8,
            ((cr >> 8) & 0xFF) as u8,
            ((cr >> 16) & 0xFF) as u8,
        ))
    }
}

fn pick_cursor_color() -> Result<Rgb> {
    let mut pt = POINT::default();
    unsafe {
        GetCursorPos(&mut pt).map_err(|e| WinError::api("GetCursorPos", e))?;
    }
    sample_pixel(pt.x, pt.y)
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
            if let Some(color) = interactive_pick()? {
                winutil::set_clipboard_text(&color.hex())?;
                winutil::msg_info(
                    TITLE,
                    &format!("Copied {} to clipboard\n\n{color}", color.hex()),
                );
            }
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
        Action::Lighten(input) => {
            let Some(raw) = input.or_else(|| {
                winutil::prompt_input("Lighten Color", "Enter color to lighten (+15%):", "#1E90FF")
            }) else {
                return Ok(());
            };
            let out = raw.parse::<Rgb>()?.adjust_lightness(15.0);
            winutil::set_clipboard_text(&out.hex())?;
            winutil::msg_info(
                "Lighten Color",
                &format!("Copied {} to clipboard\n\n{out}", out.hex()),
            );
            Ok(())
        }
        Action::Darken(input) => {
            let Some(raw) = input.or_else(|| {
                winutil::prompt_input("Darken Color", "Enter color to darken (-15%):", "#1E90FF")
            }) else {
                return Ok(());
            };
            let out = raw.parse::<Rgb>()?.adjust_lightness(-15.0);
            winutil::set_clipboard_text(&out.hex())?;
            winutil::msg_info(
                "Darken Color",
                &format!("Copied {} to clipboard\n\n{out}", out.hex()),
            );
            Ok(())
        }
        Action::Invert(input) => {
            let Some(raw) = input.or_else(|| {
                winutil::prompt_input("Invert Color", "Enter color to invert:", "#1E90FF")
            }) else {
                return Ok(());
            };
            let out = raw.parse::<Rgb>()?.invert();
            winutil::set_clipboard_text(&out.hex())?;
            winutil::msg_info(
                "Invert Color",
                &format!("Copied {} to clipboard\n\n{out}", out.hex()),
            );
            Ok(())
        }
        Action::Contrast(c1_in, c2_in) => {
            let (raw1, raw2) = match (c1_in, c2_in) {
                (Some(a), Some(b)) => (a, b),
                _ => {
                    let Some(pair) = winutil::prompt_input(
                        "WCAG Contrast",
                        "Enter two colors separated by space (e.g. #FFFFFF #1E90FF):",
                        "#FFFFFF #1E90FF",
                    ) else {
                        return Ok(());
                    };
                    let mut parts = pair.split_whitespace();
                    let Some(a) = parts.next() else {
                        return Ok(());
                    };
                    let Some(b) = parts.next() else {
                        return Err(WinError::invalid(
                            "Please enter two colors separated by a space.",
                        ));
                    };
                    (a.to_string(), b.to_string())
                }
            };
            let a: Rgb = raw1.parse()?;
            let b: Rgb = raw2.parse()?;
            let ratio = a.contrast_ratio(b);
            let aa_norm = if ratio >= 4.5 { "PASS" } else { "FAIL" };
            let aa_large = if ratio >= 3.0 { "PASS" } else { "FAIL" };
            let aaa_norm = if ratio >= 7.0 { "PASS" } else { "FAIL" };
            let summary = format!("{ratio:.2}:1");
            winutil::set_clipboard_text(&summary)?;
            winutil::msg_info(
                "WCAG Contrast",
                &format!(
                    "{} vs {}\nRatio: {summary} (copied)\n\nAA Normal (>=4.5): {aa_norm}\nAA Large  (>=3.0): {aa_large}\nAAA Normal (>=7.0): {aaa_norm}",
                    a.hex(),
                    b.hex()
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

    #[test]
    fn computes_invert_and_wcag_contrast() {
        assert_eq!(Rgb::new(0, 0, 0).invert(), Rgb::new(255, 255, 255));
        let bw = Rgb::new(0, 0, 0).contrast_ratio(Rgb::new(255, 255, 255));
        assert!((bw - 21.0).abs() < 0.01);
        let same = Rgb::new(100, 100, 100).contrast_ratio(Rgb::new(100, 100, 100));
        assert!((same - 1.0).abs() < 0.01);
    }
}
