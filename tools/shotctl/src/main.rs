#![windows_subsystem = "windows"]

use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, RECT, SYSTEMTIME};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
    HGDIOBJ, SRCCOPY,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_CONTROL, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetSystemMetrics, GetWindowRect, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};
use winutil::{Result, WinError};

const TITLE: &str = "Screenshot";
const CF_DIB: u32 = 8;

enum Action {
    Area,
    Full,
    Window,
    Delay5,
    PasteLatest,
    OpenFolder,
}

impl FromStr for Action {
    type Err = WinError;

    fn from_str(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "area" | "snip" | "region" => Ok(Self::Area),
            "full" | "fullscreen" | "screen" => Ok(Self::Full),
            "window" | "win" => Ok(Self::Window),
            "delay" | "delay5" | "5s" => Ok(Self::Delay5),
            "latest" | "paste-latest" | "paste" => Ok(Self::PasteLatest),
            "folder" | "open" => Ok(Self::OpenFolder),
            other => Err(WinError::invalid(format!(
                "Unknown action: \"{other}\"\nUse: area, full, window, delay, paste-latest, folder"
            ))),
        }
    }
}

fn paste_latest_screenshot() -> Result<()> {
    let dir = screenshots_dir();
    let latest = std::fs::read_dir(&dir)
        .map_err(|e| WinError::api("read_dir", e))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|s| s.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("png"))
        })
        .filter_map(|p| {
            let m = p.metadata().ok()?.modified().ok()?;
            Some((m, p))
        })
        .max_by_key(|(m, _)| *m)
        .map(|(_, p)| p)
        .ok_or_else(|| WinError::not_found("No PNG screenshots found in Pictures\\Screenshots."))?;

    let file = File::open(&latest).map_err(|e| WinError::api("File::open", e))?;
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
    let w = info.width as usize;
    let h = info.height as usize;

    let stride = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        _ => return Err(WinError::invalid("Unsupported PNG format")),
    };

    let mut bgra_bottom_up = vec![0u8; w * h * 4];
    for y in 0..h {
        let dst_row = (h - 1 - y) * w * 4;
        let src_row = y * w * stride;
        for x in 0..w {
            let s = src_row + x * stride;
            let d = dst_row + x * 4;
            let (r, g, b, a) = match stride {
                4 => (bytes[s], bytes[s + 1], bytes[s + 2], bytes[s + 3]),
                3 => (bytes[s], bytes[s + 1], bytes[s + 2], 255),
                2 => (bytes[s], bytes[s], bytes[s], bytes[s + 1]),
                _ => (bytes[s], bytes[s], bytes[s], 255),
            };
            bgra_bottom_up[d] = b;
            bgra_bottom_up[d + 1] = g;
            bgra_bottom_up[d + 2] = r;
            bgra_bottom_up[d + 3] = a;
        }
    }

    copy_dib_to_clipboard(w as i32, h as i32, &bgra_bottom_up);
    thread::sleep(Duration::from_millis(80));
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_CONTROL,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_V,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_V,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_CONTROL,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        },
    ];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
    Ok(())
}

struct ScreenDc(HDC);
impl Drop for ScreenDc {
    fn drop(&mut self) {
        unsafe {
            ReleaseDC(HWND::default(), self.0);
        }
    }
}

struct MemDc(HDC);
impl Drop for MemDc {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.0);
        }
    }
}

struct OwnedBitmap(HBITMAP);
impl Drop for OwnedBitmap {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.0);
        }
    }
}

struct SelectedObj {
    dc: HDC,
    prev: HGDIOBJ,
}
impl Drop for SelectedObj {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.prev);
        }
    }
}

fn screenshots_dir() -> PathBuf {
    let dir = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default())
        .join("Pictures")
        .join("Screenshots");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn timestamp_path(prefix: &str) -> PathBuf {
    let st: SYSTEMTIME = unsafe { GetLocalTime() };
    screenshots_dir().join(format!(
        "{prefix}-{:04}-{:02}-{:02}_{:02}-{:02}-{:02}.png",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
    ))
}

fn copy_dib_to_clipboard(w: i32, h: i32, bgra_bottom_up: &[u8]) {
    let header = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w,
        biHeight: h,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: bgra_bottom_up.len() as u32,
        ..Default::default()
    };
    let hdr_size = std::mem::size_of::<BITMAPINFOHEADER>();
    let total = hdr_size + bgra_bottom_up.len();

    unsafe {
        if OpenClipboard(HWND::default()).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, total) {
            let hmem: HGLOBAL = hmem;
            let ptr = GlobalLock(hmem) as *mut u8;
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(
                    &header as *const BITMAPINFOHEADER as *const u8,
                    ptr,
                    hdr_size,
                );
                std::ptr::copy_nonoverlapping(
                    bgra_bottom_up.as_ptr(),
                    ptr.add(hdr_size),
                    bgra_bottom_up.len(),
                );
                let _ = GlobalUnlock(hmem);
                if SetClipboardData(CF_DIB, HANDLE(hmem.0)).is_err() {
                    let _ = GlobalFree(hmem);
                }
            } else {
                let _ = GlobalFree(hmem);
            }
        }
        let _ = CloseClipboard();
    }
}

fn capture_rect(x: i32, y: i32, w: i32, h: i32, out_path: &Path) -> Result<()> {
    if w <= 0 || h <= 0 {
        return Err(WinError::invalid("Invalid capture dimensions"));
    }

    let (mut bgra_top_down, bgra_bottom_up) = unsafe {
        let screen_dc = ScreenDc(GetDC(HWND::default()));
        if screen_dc.0.is_invalid() {
            return Err(WinError::api("GetDC", "returned null"));
        }
        let mem_dc = MemDc(CreateCompatibleDC(screen_dc.0));
        let bmp = OwnedBitmap(CreateCompatibleBitmap(screen_dc.0, w, h));
        let _sel = SelectedObj {
            dc: mem_dc.0,
            prev: SelectObject(mem_dc.0, bmp.0),
        };

        BitBlt(mem_dc.0, 0, 0, w, h, screen_dc.0, x, y, SRCCOPY)
            .map_err(|e| WinError::api("BitBlt", e))?;

        let buf_len = (w as usize) * (h as usize) * 4;
        let mut top_down = vec![0u8; buf_len];
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        GetDIBits(
            mem_dc.0,
            bmp.0,
            0,
            h as u32,
            Some(top_down.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        );

        let mut bottom_up = vec![0u8; buf_len];
        bmi.bmiHeader.biHeight = h;
        GetDIBits(
            mem_dc.0,
            bmp.0,
            0,
            h as u32,
            Some(bottom_up.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        );

        (top_down, bottom_up)
    };

    for px in bgra_top_down.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
        px[3] = 255;
    }

    let file = File::create(out_path).map_err(|e| WinError::api("File::create", e))?;
    let mut enc = png::Encoder::new(BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .map_err(|e| WinError::api("png::write_header", e))?
        .write_image_data(&bgra_top_down)
        .map_err(|e| WinError::api("png::write_image_data", e))?;

    copy_dib_to_clipboard(w, h, &bgra_bottom_up);
    Ok(())
}

fn capture_full(out: &Path) -> Result<()> {
    let (x, y, w, h) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    capture_rect(x, y, w, h, out)
}

fn capture_window(out: &Path) -> Result<()> {
    let rect = unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return Err(WinError::not_found("No active foreground window"));
        }
        let mut r = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut RECT as *mut _,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_err()
        {
            GetWindowRect(hwnd, &mut r).map_err(|e| WinError::api("GetWindowRect", e))?;
        }
        r
    };
    capture_rect(
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
        out,
    )
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    winutil::run_app(TITLE, || {
        match std::env::args()
            .nth(1)
            .unwrap_or_default()
            .parse::<Action>()?
        {
            Action::Area => winutil::open_uri("ms-screenclip:"),
            Action::OpenFolder => winutil::open_uri(&screenshots_dir().to_string_lossy()),
            Action::Full => {
                thread::sleep(Duration::from_millis(300));
                let out = timestamp_path("screenshot");
                capture_full(&out)?;
                winutil::msg_info(
                    TITLE,
                    &format!("Saved & copied to clipboard:\n{}", out.display()),
                );
            }
            Action::Window => {
                thread::sleep(Duration::from_millis(450));
                let out = timestamp_path("window");
                capture_window(&out)?;
                winutil::msg_info(
                    TITLE,
                    &format!("Saved & copied to clipboard:\n{}", out.display()),
                );
            }
            Action::Delay5 => {
                thread::sleep(Duration::from_secs(5));
                let out = timestamp_path("screenshot");
                capture_full(&out)?;
                winutil::msg_info(
                    TITLE,
                    &format!("Saved & copied to clipboard:\n{}", out.display()),
                );
            }
            Action::PasteLatest => paste_latest_screenshot()?,
        }
        Ok(())
    });
}
