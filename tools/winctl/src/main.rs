#![windows_subsystem = "windows"]

use std::path::Path;
use std::thread;
use std::time::Duration;

use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowLongW, GetWindowRect, GetWindowTextLengthW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, SetForegroundWindow,
    SetWindowPos, ShowWindow, GWL_EXSTYLE, SWP_NOACTIVATE, SWP_NOZORDER, SW_MAXIMIZE, SW_MINIMIZE,
    SW_RESTORE, WS_EX_TOOLWINDOW,
};

const VK_LWIN: u8 = 0x5B;
const VK_LEFT: u8 = 0x25;
const VK_RIGHT: u8 = 0x27;
const VK_Z: u8 = 0x5A;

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

unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if should_skip(hwnd) {
        return BOOL(1);
    }
    let out = lparam.0 as *mut HWND;
    *out = hwnd;
    BOOL(0)
}

fn find_target_window() -> HWND {
    let mut target = HWND::default();
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut target as *mut HWND as isize));
    }
    target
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

fn move_to_rect(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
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

fn send_win_combo(vk: u8) {
    unsafe {
        keybd_event(VK_LWIN, 0, KEYBD_EVENT_FLAGS(0), 0);
        thread::sleep(Duration::from_millis(25));
        keybd_event(vk, 0, KEYBD_EVENT_FLAGS(0), 0);
        thread::sleep(Duration::from_millis(25));
        keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
        thread::sleep(Duration::from_millis(25));
        keybd_event(VK_LWIN, 0, KEYEVENTF_KEYUP, 0);
    }
}

fn main() {
    let Some(arg) = std::env::args().nth(1) else {
        return;
    };
    let action = arg.trim().to_ascii_lowercase();

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    thread::sleep(Duration::from_millis(60));

    let hwnd = find_target_window();
    if hwnd.0.is_null() {
        return;
    }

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

    match action.as_str() {
        "maximize" | "max" => unsafe {
            let _ = ShowWindow(hwnd, SW_MAXIMIZE);
            let _ = SetForegroundWindow(hwnd);
        },
        "unmaximize" | "restore" => unsafe {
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
                );
            }
        },
        "smaller" => unsafe {
            if IsZoomed(hwnd).as_bool() {
                let w = (wa_w * 3) / 4;
                let h = (wa_h * 3) / 4;
                move_to_rect(
                    hwnd,
                    wa.left + (wa_w - w) / 2,
                    wa.top + (wa_h - h) / 2,
                    w,
                    h,
                );
            } else {
                let cur = get_visible_rect(hwnd);
                let cw = cur.right - cur.left;
                let ch = cur.bottom - cur.top;
                let nw = ((cw * 85) / 100).clamp(480, wa_w);
                let nh = ((ch * 85) / 100).clamp(360, wa_h);
                let nx = (cur.left + (cw - nw) / 2).clamp(wa.left, wa.right - nw);
                let ny = (cur.top + (ch - nh) / 2).clamp(wa.top, wa.bottom - nh);
                move_to_rect(hwnd, nx, ny, nw, nh);
            }
        },
        "larger" => {
            let cur = get_visible_rect(hwnd);
            let cw = cur.right - cur.left;
            let ch = cur.bottom - cur.top;
            let nw = ((cw * 115) / 100).clamp(480, wa_w);
            let nh = ((ch * 115) / 100).clamp(360, wa_h);
            let nx = (cur.left + (cw - nw) / 2).clamp(wa.left, wa.right - nw);
            let ny = (cur.top + (ch - nh) / 2).clamp(wa.top, wa.bottom - nh);
            move_to_rect(hwnd, nx, ny, nw, nh);
        }
        "minimize" | "min" => unsafe {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
        },
        "left" => move_to_rect(hwnd, wa.left, wa.top, wa_w / 2, wa_h),
        "right" => move_to_rect(hwnd, wa.left + wa_w / 2, wa.top, wa_w - wa_w / 2, wa_h),
        "top" => move_to_rect(hwnd, wa.left, wa.top, wa_w, wa_h / 2),
        "bottom" => move_to_rect(hwnd, wa.left, wa.top + wa_h / 2, wa_w, wa_h - wa_h / 2),
        "topleft" => move_to_rect(hwnd, wa.left, wa.top, wa_w / 2, wa_h / 2),
        "topright" => move_to_rect(hwnd, wa.left + wa_w / 2, wa.top, wa_w - wa_w / 2, wa_h / 2),
        "bottomleft" => move_to_rect(hwnd, wa.left, wa.top + wa_h / 2, wa_w / 2, wa_h - wa_h / 2),
        "bottomright" => move_to_rect(
            hwnd,
            wa.left + wa_w / 2,
            wa.top + wa_h / 2,
            wa_w - wa_w / 2,
            wa_h - wa_h / 2,
        ),
        "center" => {
            let w = (wa_w * 4) / 5;
            let h = (wa_h * 4) / 5;
            move_to_rect(
                hwnd,
                wa.left + (wa_w - w) / 2,
                wa.top + (wa_h - h) / 2,
                w,
                h,
            );
        }
        "almostmax" => {
            let w = (wa_w * 92) / 100;
            let h = (wa_h * 92) / 100;
            move_to_rect(
                hwnd,
                wa.left + (wa_w - w) / 2,
                wa.top + (wa_h - h) / 2,
                w,
                h,
            );
        }
        "snaplayouts" => unsafe {
            let _ = SetForegroundWindow(hwnd);
            thread::sleep(Duration::from_millis(60));
            send_win_combo(VK_Z);
        },
        "splitleft" => unsafe {
            let _ = SetForegroundWindow(hwnd);
            thread::sleep(Duration::from_millis(60));
            send_win_combo(VK_LEFT);
        },
        "splitright" => unsafe {
            let _ = SetForegroundWindow(hwnd);
            thread::sleep(Duration::from_millis(60));
            send_win_combo(VK_RIGHT);
        },
        _ => {}
    }
}
