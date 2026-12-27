#![windows_subsystem = "windows"]

use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::thread;
use std::time::Duration;

use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_D,
    VK_F4, VK_LCONTROL, VK_LEFT, VK_LWIN, VK_RIGHT, VK_Z,
};
use windows::Win32::UI::Shell::{IShellDispatch4, Shell};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowLongW, GetWindowRect, GetWindowTextLengthW,
    GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, IsZoomed, SetForegroundWindow,
    SetWindowLongW, SetWindowPos, ShowWindow, GWL_EXSTYLE, GWL_STYLE, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOZORDER, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, WS_CAPTION,
    WS_EX_TOOLWINDOW, WS_THICKFRAME,
};
use winutil::{Result, WinError};

const TITLE: &str = "Window Management";

enum Action {
    Maximize,
    Unmaximize,
    RestorePrev,
    Minimize,
    Smaller,
    Larger,
    Left,
    Right,
    Top,
    Bottom,
    CenterHalf,
    FirstThird,
    CenterThird,
    LastThird,
    FirstTwoThirds,
    LastTwoThirds,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
    AlmostMax,
    Reasonable,
    MaxHeight,
    MaxWidth,
    Fullscreen,
    NextDisplay,
    PrevDisplay,
    FocusNextApp,
    FocusPrevApp,
    MinimizeDisplay,
    ShowDesktop,
    SnapLayouts,
    SplitLeft,
    SplitRight,
    DesktopNext,
    DesktopPrev,
    DesktopNew,
    DesktopClose,
}

impl FromStr for Action {
    type Err = WinError;

    fn from_str(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "maximize" | "max" => Ok(Self::Maximize),
            "unmaximize" => Ok(Self::Unmaximize),
            "restore" | "undo" => Ok(Self::RestorePrev),
            "minimize" | "min" => Ok(Self::Minimize),
            "smaller" => Ok(Self::Smaller),
            "larger" => Ok(Self::Larger),
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            "top" => Ok(Self::Top),
            "bottom" => Ok(Self::Bottom),
            "centerhalf" | "center-half" => Ok(Self::CenterHalf),
            "firstthird" | "first-third" | "third1" => Ok(Self::FirstThird),
            "centerthird" | "center-third" | "third2" => Ok(Self::CenterThird),
            "lastthird" | "last-third" | "third3" => Ok(Self::LastThird),
            "firsttwothirds" | "first-two-thirds" => Ok(Self::FirstTwoThirds),
            "lasttwothirds" | "last-two-thirds" => Ok(Self::LastTwoThirds),
            "topleft" => Ok(Self::TopLeft),
            "topright" => Ok(Self::TopRight),
            "bottomleft" => Ok(Self::BottomLeft),
            "bottomright" => Ok(Self::BottomRight),
            "center" => Ok(Self::Center),
            "almostmax" => Ok(Self::AlmostMax),
            "reasonable" => Ok(Self::Reasonable),
            "maxheight" | "max-height" => Ok(Self::MaxHeight),
            "maxwidth" | "max-width" => Ok(Self::MaxWidth),
            "fullscreen" | "toggle-fullscreen" => Ok(Self::Fullscreen),
            "nextdisplay" | "next-display" => Ok(Self::NextDisplay),
            "prevdisplay" | "prev-display" => Ok(Self::PrevDisplay),
            "focusnext" | "focus-next" => Ok(Self::FocusNextApp),
            "focusprev" | "focus-prev" => Ok(Self::FocusPrevApp),
            "minimizedisplay" | "minimize-display" => Ok(Self::MinimizeDisplay),
            "showdesktop" | "show-desktop" | "desktop" => Ok(Self::ShowDesktop),
            "snaplayouts" => Ok(Self::SnapLayouts),
            "splitleft" => Ok(Self::SplitLeft),
            "splitright" => Ok(Self::SplitRight),
            "desktopnext" | "desktop-next" => Ok(Self::DesktopNext),
            "desktopprev" | "desktop-prev" => Ok(Self::DesktopPrev),
            "desktopnew" | "desktop-new" => Ok(Self::DesktopNew),
            "desktopclose" | "desktop-close" => Ok(Self::DesktopClose),
            other => Err(WinError::invalid(format!(
                "Unknown winctl action: \"{other}\""
            ))),
        }
    }
}

fn state_path() -> PathBuf {
    let dir = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("winpal");
    let _ = fs::create_dir_all(&dir);
    dir.join("winctl.state")
}

#[derive(Clone, Copy)]
struct SavedWin {
    hwnd: isize,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    style: i32,
}

fn load_states() -> Vec<SavedWin> {
    let Ok(text) = fs::read_to_string(state_path()) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| {
            let p: Vec<&str> = line.split(',').collect();
            if p.len() != 6 {
                return None;
            }
            let hwnd = p[0].parse::<isize>().ok()?;
            if !unsafe { IsWindow(HWND(hwnd as *mut _)).as_bool() } {
                return None;
            }
            Some(SavedWin {
                hwnd,
                left: p[1].parse().ok()?,
                top: p[2].parse().ok()?,
                right: p[3].parse().ok()?,
                bottom: p[4].parse().ok()?,
                style: p[5].parse().ok()?,
            })
        })
        .collect()
}

fn save_states(entries: &[SavedWin]) {
    let body: String = entries
        .iter()
        .rev()
        .take(16)
        .rev()
        .map(|s| {
            format!(
                "{},{},{},{},{},{}",
                s.hwnd, s.left, s.top, s.right, s.bottom, s.style
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let _ = fs::write(state_path(), body);
}

fn record_window_state(hwnd: HWND) {
    let r = get_visible_rect(hwnd);
    let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) };
    let mut entries = load_states();
    entries.retain(|s| s.hwnd != hwnd.0 as isize);
    entries.push(SavedWin {
        hwnd: hwnd.0 as isize,
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
        style,
    });
    save_states(&entries);
}

fn pop_window_state(hwnd: HWND) -> Option<SavedWin> {
    let mut entries = load_states();
    let idx = entries.iter().position(|s| s.hwnd == hwnd.0 as isize)?;
    let entry = entries.remove(idx);
    save_states(&entries);
    Some(entry)
}

fn get_class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    if n <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..n as usize])
}

fn get_process_name(hwnd: HWND) -> String {
    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return String::new();
        }
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        Path::new(&full)
            .file_name()
            .map(|f| f.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default()
    }
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
    }
}

fn should_skip(hwnd: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || is_cloaked(hwnd) {
            return true;
        }
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex_style & WS_EX_TOOLWINDOW.0 != 0 {
            return true;
        }
        if GetWindowTextLengthW(hwnd) == 0 {
            return true;
        }
        let cls = get_class_name(hwnd);
        if matches!(
            cls.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
        ) {
            return true;
        }
        let proc_name = get_process_name(hwnd);
        if proc_name.starts_with("microsoft.cmdpal")
            || proc_name.starts_with("powertoys")
            || matches!(
                proc_name.as_str(),
                "searchhost.exe"
                    | "startmenuexperiencehost.exe"
                    | "shellexperiencehost.exe"
                    | "textinputhost.exe"
                    | "winctl.exe"
            )
        {
            return true;
        }
        let mut r = RECT::default();
        let _ = GetWindowRect(hwnd, &mut r);
        (r.right - r.left) < 80 || (r.bottom - r.top) < 80
    }
}

unsafe extern "system" fn collect_windows_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if !should_skip(hwnd) {
        let list = &mut *(lparam.0 as *mut Vec<HWND>);
        list.push(hwnd);
    }
    BOOL(1)
}

fn list_visible_windows() -> Vec<HWND> {
    let mut list = Vec::new();
    unsafe {
        let _ = EnumWindows(
            Some(collect_windows_cb),
            LPARAM(&mut list as *mut Vec<HWND> as isize),
        );
    }
    list
}

fn find_target_window() -> Option<HWND> {
    list_visible_windows().into_iter().next()
}

unsafe extern "system" fn enum_monitors_cb(
    hmon: HMONITOR,
    _: HDC,
    _: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<(HMONITOR, MONITORINFO)>);
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(hmon, &mut mi).as_bool() {
        list.push((hmon, mi));
    }
    BOOL(1)
}

fn list_monitors() -> Vec<(HMONITOR, MONITORINFO)> {
    let mut list: Vec<(HMONITOR, MONITORINFO)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_monitors_cb),
            LPARAM(&mut list as *mut Vec<(HMONITOR, MONITORINFO)> as isize),
        );
    }
    list.sort_by_key(|(_, mi)| (mi.rcMonitor.left, mi.rcMonitor.top));
    list
}

fn get_frame_insets(hwnd: HWND) -> (i32, i32, i32, i32) {
    let mut wr = RECT::default();
    let mut er = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut wr);
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut er as *mut RECT as *mut _,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_err()
        {
            return (0, 0, 0, 0);
        }
    }
    (
        er.left - wr.left,
        er.top - wr.top,
        wr.right - er.right,
        wr.bottom - er.bottom,
    )
}

fn get_visible_rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut RECT as *mut _,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_err()
        {
            let _ = GetWindowRect(hwnd, &mut r);
        }
    }
    r
}

fn move_to_rect(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, save: bool) {
    if save {
        record_window_state(hwnd);
    }
    unsafe {
        if IsZoomed(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            thread::sleep(Duration::from_millis(50));
        }
        for i in 0..2 {
            let (il, it, ir, ib) = get_frame_insets(hwnd);
            let _ = SetWindowPos(
                hwnd,
                HWND::default(),
                x - il,
                y - it,
                w + il + ir,
                h + it + ib,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            if i == 0 {
                thread::sleep(Duration::from_millis(25));
            }
        }
        let _ = SetForegroundWindow(hwnd);
    }
}

fn send_keys(keys: &[VIRTUAL_KEY]) {
    let mut inputs = Vec::with_capacity(keys.len() * 2);
    for &vk in keys {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    ..Default::default()
                },
            },
        });
    }
    for &vk in keys.iter().rev() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        });
    }
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

fn toggle_desktop() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| WinError::api("CoInitializeEx", e))?;
        let res = CoCreateInstance::<_, IShellDispatch4>(&Shell, None, CLSCTX_ALL)
            .and_then(|s| s.ToggleDesktop())
            .map_err(|e| WinError::api("IShellDispatch4::ToggleDesktop", e));
        CoUninitialize();
        res
    }
}

fn move_to_display(hwnd: HWND, step: isize) {
    let monitors = list_monitors();
    if monitors.len() < 2 {
        return;
    }
    let cur_mon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let Some(idx) = monitors.iter().position(|(m, _)| *m == cur_mon) else {
        return;
    };
    let next_idx = (idx as isize + step).rem_euclid(monitors.len() as isize) as usize;
    let src = monitors[idx].1.rcWork;
    let dst = monitors[next_idx].1.rcWork;
    let cur = get_visible_rect(hwnd);

    let src_w = (src.right - src.left).max(1) as f64;
    let src_h = (src.bottom - src.top).max(1) as f64;
    let dst_w = (dst.right - dst.left) as f64;
    let dst_h = (dst.bottom - dst.top) as f64;

    let rx = (cur.left - src.left) as f64 / src_w;
    let ry = (cur.top - src.top) as f64 / src_h;
    let rw = (cur.right - cur.left) as f64 / src_w;
    let rh = (cur.bottom - cur.top) as f64 / src_h;

    let nx = dst.left + (rx * dst_w).round() as i32;
    let ny = dst.top + (ry * dst_h).round() as i32;
    let nw = ((rw * dst_w).round() as i32).clamp(320, dst.right - dst.left);
    let nh = ((rh * dst_h).round() as i32).clamp(240, dst.bottom - dst.top);

    move_to_rect(hwnd, nx, ny, nw, nh, true);
}

fn focus_same_app(hwnd: HWND, reverse: bool) {
    let target_exe = get_process_name(hwnd);
    if target_exe.is_empty() {
        return;
    }
    let same: Vec<HWND> = list_visible_windows()
        .into_iter()
        .filter(|&h| get_process_name(h) == target_exe)
        .collect();
    if same.len() < 2 {
        return;
    }
    let next = if reverse {
        *same.last().unwrap()
    } else {
        same[1]
    };
    unsafe {
        let _ = ShowWindow(next, SW_RESTORE);
        let _ = SetForegroundWindow(next);
    }
}

fn toggle_fullscreen(hwnd: HWND, mon: RECT) {
    unsafe {
        let cur_style = GetWindowLongW(hwnd, GWL_STYLE);
        let chrome = (WS_CAPTION.0 | WS_THICKFRAME.0) as i32;
        if (cur_style & chrome) != 0 {
            record_window_state(hwnd);
            if IsZoomed(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            SetWindowLongW(hwnd, GWL_STYLE, cur_style & !chrome);
            let _ = SetWindowPos(
                hwnd,
                HWND::default(),
                mon.left,
                mon.top,
                mon.right - mon.left,
                mon.bottom - mon.top,
                SWP_NOZORDER | SWP_FRAMECHANGED,
            );
        } else if let Some(saved) = pop_window_state(hwnd) {
            SetWindowLongW(hwnd, GWL_STYLE, saved.style);
            let _ = SetWindowPos(
                hwnd,
                HWND::default(),
                saved.left,
                saved.top,
                saved.right - saved.left,
                saved.bottom - saved.top,
                SWP_NOZORDER | SWP_FRAMECHANGED,
            );
        } else {
            SetWindowLongW(hwnd, GWL_STYLE, cur_style | chrome);
            let _ = SetWindowPos(
                hwnd,
                HWND::default(),
                0,
                0,
                0,
                0,
                SWP_NOZORDER | SWP_FRAMECHANGED,
            );
        }
    }
}

fn main() {
    let Some(arg) = std::env::args().nth(1) else {
        return;
    };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    winutil::run_app(TITLE, || {
        let action: Action = arg.parse()?;
        thread::sleep(Duration::from_millis(60));

        match action {
            Action::ShowDesktop => return toggle_desktop(),
            Action::DesktopNext => {
                send_keys(&[VK_LCONTROL, VK_LWIN, VK_RIGHT]);
                return Ok(());
            }
            Action::DesktopPrev => {
                send_keys(&[VK_LCONTROL, VK_LWIN, VK_LEFT]);
                return Ok(());
            }
            Action::DesktopNew => {
                send_keys(&[VK_LCONTROL, VK_LWIN, VK_D]);
                return Ok(());
            }
            Action::DesktopClose => {
                send_keys(&[VK_LCONTROL, VK_LWIN, VK_F4]);
                return Ok(());
            }
            _ => {}
        }

        let Some(hwnd) = find_target_window() else {
            return Ok(());
        };

        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let _ = GetMonitorInfoW(hmon, &mut mi);
        }
        let wa = mi.rcWork;
        let wa_w = wa.right - wa.left;
        let wa_h = wa.bottom - wa.top;

        match action {
            Action::Maximize => {
                record_window_state(hwnd);
                unsafe {
                    let _ = ShowWindow(hwnd, SW_MAXIMIZE);
                    let _ = SetForegroundWindow(hwnd);
                }
            }
            Action::Unmaximize => unsafe {
                if IsZoomed(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetForegroundWindow(hwnd);
                } else {
                    let w = (wa_w * 3) / 4;
                    let h = (wa_h * 3) / 4;
                    move_to_rect(
                        hwnd,
                        wa.left + (wa_w - w) / 2,
                        wa.top + (wa_h - h) / 2,
                        w,
                        h,
                        true,
                    );
                }
            },
            Action::RestorePrev => {
                if let Some(saved) = pop_window_state(hwnd) {
                    move_to_rect(
                        hwnd,
                        saved.left,
                        saved.top,
                        saved.right - saved.left,
                        saved.bottom - saved.top,
                        false,
                    );
                } else {
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                        let _ = SetForegroundWindow(hwnd);
                    }
                }
            }
            Action::Smaller => unsafe {
                if IsZoomed(hwnd).as_bool() {
                    let w = (wa_w * 3) / 4;
                    let h = (wa_h * 3) / 4;
                    move_to_rect(
                        hwnd,
                        wa.left + (wa_w - w) / 2,
                        wa.top + (wa_h - h) / 2,
                        w,
                        h,
                        true,
                    );
                } else {
                    let cur = get_visible_rect(hwnd);
                    let cw = cur.right - cur.left;
                    let ch = cur.bottom - cur.top;
                    let nw = ((cw * 85) / 100).clamp(480, wa_w);
                    let nh = ((ch * 85) / 100).clamp(360, wa_h);
                    let nx = (cur.left + (cw - nw) / 2).clamp(wa.left, wa.right - nw);
                    let ny = (cur.top + (ch - nh) / 2).clamp(wa.top, wa.bottom - nh);
                    move_to_rect(hwnd, nx, ny, nw, nh, true);
                }
            },
            Action::Larger => {
                let cur = get_visible_rect(hwnd);
                let cw = cur.right - cur.left;
                let ch = cur.bottom - cur.top;
                let nw = ((cw * 115) / 100).clamp(480, wa_w);
                let nh = ((ch * 115) / 100).clamp(360, wa_h);
                let nx = (cur.left + (cw - nw) / 2).clamp(wa.left, wa.right - nw);
                let ny = (cur.top + (ch - nh) / 2).clamp(wa.top, wa.bottom - nh);
                move_to_rect(hwnd, nx, ny, nw, nh, true);
            }
            Action::Minimize => unsafe {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            },
            Action::Left => move_to_rect(hwnd, wa.left, wa.top, wa_w / 2, wa_h, true),
            Action::Right => move_to_rect(
                hwnd,
                wa.left + wa_w / 2,
                wa.top,
                wa_w - wa_w / 2,
                wa_h,
                true,
            ),
            Action::Top => move_to_rect(hwnd, wa.left, wa.top, wa_w, wa_h / 2, true),
            Action::Bottom => move_to_rect(
                hwnd,
                wa.left,
                wa.top + wa_h / 2,
                wa_w,
                wa_h - wa_h / 2,
                true,
            ),
            Action::CenterHalf => {
                let w = wa_w / 2;
                move_to_rect(hwnd, wa.left + (wa_w - w) / 2, wa.top, w, wa_h, true);
            }
            Action::FirstThird => move_to_rect(hwnd, wa.left, wa.top, wa_w / 3, wa_h, true),
            Action::CenterThird => {
                let w = wa_w / 3;
                move_to_rect(hwnd, wa.left + w, wa.top, w, wa_h, true);
            }
            Action::LastThird => {
                let w = wa_w / 3;
                move_to_rect(hwnd, wa.left + w * 2, wa.top, wa_w - w * 2, wa_h, true);
            }
            Action::FirstTwoThirds => {
                move_to_rect(hwnd, wa.left, wa.top, (wa_w * 2) / 3, wa_h, true)
            }
            Action::LastTwoThirds => {
                let x = wa.left + wa_w / 3;
                move_to_rect(hwnd, x, wa.top, wa.right - x, wa_h, true);
            }
            Action::TopLeft => move_to_rect(hwnd, wa.left, wa.top, wa_w / 2, wa_h / 2, true),
            Action::TopRight => move_to_rect(
                hwnd,
                wa.left + wa_w / 2,
                wa.top,
                wa_w - wa_w / 2,
                wa_h / 2,
                true,
            ),
            Action::BottomLeft => move_to_rect(
                hwnd,
                wa.left,
                wa.top + wa_h / 2,
                wa_w / 2,
                wa_h - wa_h / 2,
                true,
            ),
            Action::BottomRight => move_to_rect(
                hwnd,
                wa.left + wa_w / 2,
                wa.top + wa_h / 2,
                wa_w - wa_w / 2,
                wa_h - wa_h / 2,
                true,
            ),
            Action::Center => {
                let w = (wa_w * 4) / 5;
                let h = (wa_h * 4) / 5;
                move_to_rect(
                    hwnd,
                    wa.left + (wa_w - w) / 2,
                    wa.top + (wa_h - h) / 2,
                    w,
                    h,
                    true,
                );
            }
            Action::AlmostMax => {
                let w = (wa_w * 92) / 100;
                let h = (wa_h * 92) / 100;
                move_to_rect(
                    hwnd,
                    wa.left + (wa_w - w) / 2,
                    wa.top + (wa_h - h) / 2,
                    w,
                    h,
                    true,
                );
            }
            Action::Reasonable => {
                let w = ((wa_w * 65) / 100).clamp(800, 1280).min(wa_w);
                let h = ((wa_h * 80) / 100).clamp(600, 900).min(wa_h);
                move_to_rect(
                    hwnd,
                    wa.left + (wa_w - w) / 2,
                    wa.top + (wa_h - h) / 2,
                    w,
                    h,
                    true,
                );
            }
            Action::MaxHeight => {
                let cur = get_visible_rect(hwnd);
                move_to_rect(hwnd, cur.left, wa.top, cur.right - cur.left, wa_h, true);
            }
            Action::MaxWidth => {
                let cur = get_visible_rect(hwnd);
                move_to_rect(hwnd, wa.left, cur.top, wa_w, cur.bottom - cur.top, true);
            }
            Action::Fullscreen => toggle_fullscreen(hwnd, mi.rcMonitor),
            Action::NextDisplay => move_to_display(hwnd, 1),
            Action::PrevDisplay => move_to_display(hwnd, -1),
            Action::FocusNextApp => focus_same_app(hwnd, false),
            Action::FocusPrevApp => focus_same_app(hwnd, true),
            Action::MinimizeDisplay => {
                let target_mon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
                for h in list_visible_windows() {
                    if unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) } == target_mon {
                        unsafe {
                            let _ = ShowWindow(h, SW_MINIMIZE);
                        }
                    }
                }
            }
            Action::SnapLayouts => {
                unsafe {
                    let _ = SetForegroundWindow(hwnd);
                }
                thread::sleep(Duration::from_millis(60));
                send_keys(&[VK_LWIN, VK_Z]);
            }
            Action::SplitLeft => {
                unsafe {
                    let _ = SetForegroundWindow(hwnd);
                }
                thread::sleep(Duration::from_millis(60));
                send_keys(&[VK_LWIN, VK_LEFT]);
            }
            Action::SplitRight => {
                unsafe {
                    let _ = SetForegroundWindow(hwnd);
                }
                thread::sleep(Duration::from_millis(60));
                send_keys(&[VK_LWIN, VK_RIGHT]);
            }
            Action::ShowDesktop
            | Action::DesktopNext
            | Action::DesktopPrev
            | Action::DesktopNew
            | Action::DesktopClose => {}
        }
        Ok(())
    });
}
