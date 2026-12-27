#![windows_subsystem = "windows"]

use std::path::Path;
use std::str::FromStr;
use std::thread;
use std::time::Duration;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject, PROCESS_NAME_FORMAT,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
};
use windows::Win32::UI::Shell::{
    SHChangeNotify, SHEmptyRecycleBinW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHERB_NOCONFIRMATION,
    SHERB_NOPROGRESSUI, SHERB_NOSOUND,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowLongW, GetWindowRect, GetWindowTextLengthW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, SendMessageTimeoutW,
    ShowWindow, GWL_EXSTYLE, HWND_BROADCAST, SMTO_ABORTIFHUNG, SW_MINIMIZE, WM_CLOSE,
    WM_SETTINGCHANGE, WS_EX_TOOLWINDOW,
};
use winutil::{Result, WinError};

const TITLE: &str = "System Control";
const EXPLORER_ADV_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";

enum Action {
    EmptyTrash,
    OpenTrash,
    ToggleHiddenFiles,
    HideOthers,
    QuitOthers,
    RestartApp,
}

impl FromStr for Action {
    type Err = WinError;

    fn from_str(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "empty-trash" | "empty-bin" => Ok(Self::EmptyTrash),
            "open-trash" | "trash" | "recycle-bin" => Ok(Self::OpenTrash),
            "hidden-files" | "toggle-hidden" => Ok(Self::ToggleHiddenFiles),
            "hide-others" => Ok(Self::HideOthers),
            "quit-others" => Ok(Self::QuitOthers),
            "restart-app" => Ok(Self::RestartApp),
            other => Err(WinError::invalid(format!(
                "Unknown sysctl action: \"{other}\"\nUse: empty-trash, open-trash, hidden-files, hide-others, quit-others, restart-app"
            ))),
        }
    }
}

fn get_class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    if n <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..n as usize])
}

fn get_process_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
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
        if ok {
            Some(String::from_utf16_lossy(&buf[..size as usize]))
        } else {
            None
        }
    }
}

fn get_process_name(hwnd: HWND) -> (u32, String) {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    let name = get_process_path(pid)
        .and_then(|p| {
            Path::new(&p)
                .file_name()
                .map(|f| f.to_string_lossy().to_ascii_lowercase())
        })
        .unwrap_or_default();
    (pid, name)
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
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
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TOOLWINDOW.0 != 0 || GetWindowTextLengthW(hwnd) == 0 {
            return true;
        }
        if matches!(
            get_class_name(hwnd).as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
        ) {
            return true;
        }
        let (_, proc_name) = get_process_name(hwnd);
        if proc_name.starts_with("microsoft.cmdpal")
            || proc_name.starts_with("powertoys")
            || matches!(
                proc_name.as_str(),
                "searchhost.exe"
                    | "startmenuexperiencehost.exe"
                    | "shellexperiencehost.exe"
                    | "textinputhost.exe"
                    | "sysctl.exe"
            )
        {
            return true;
        }
        let mut r = RECT::default();
        let _ = GetWindowRect(hwnd, &mut r);
        (r.right - r.left) < 80 || (r.bottom - r.top) < 80
    }
}

unsafe extern "system" fn collect_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if !should_skip(hwnd) {
        let list = &mut *(lparam.0 as *mut Vec<HWND>);
        list.push(hwnd);
    }
    BOOL(1)
}

fn visible_windows() -> Vec<HWND> {
    let mut list = Vec::new();
    unsafe {
        let _ = EnumWindows(
            Some(collect_cb),
            LPARAM(&mut list as *mut Vec<HWND> as isize),
        );
    }
    list
}

fn empty_recycle_bin() -> Result<()> {
    if !winutil::msg_confirm_action(
        "Empty Recycle Bin",
        "Empty the Recycle Bin?",
        "All deleted items in the Recycle Bin will be permanently removed.",
        "Empty Bin",
        true,
    ) {
        return Ok(());
    }
    let res = unsafe {
        SHEmptyRecycleBinW(
            HWND::default(),
            PCWSTR::null(),
            SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
        )
    };
    match res {
        Ok(()) => {
            winutil::msg_info("Recycle Bin", "Recycle Bin emptied.");
            Ok(())
        }
        Err(e) if e.code().0 as u32 == 0x8000_FFFF => {
            winutil::msg_info("Recycle Bin", "Recycle Bin is already empty.");
            Ok(())
        }
        Err(e) => Err(WinError::api("SHEmptyRecycleBinW", e)),
    }
}

fn toggle_hidden_files() -> Result<()> {
    let cur = winutil::reg_get_hkcu_dword(EXPLORER_ADV_SUBKEY, "Hidden").unwrap_or(2);
    let show = cur != 1;
    let next = if show { 1 } else { 2 };
    winutil::reg_set_hkcu_dword(EXPLORER_ADV_SUBKEY, "Hidden", next)?;
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        let param = winutil::to_wide("ShellState");
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(param.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            500,
            None,
        );
    }
    winutil::msg_info(
        TITLE,
        if show {
            "Hidden files are now SHOWN in File Explorer."
        } else {
            "Hidden files are now HIDDEN in File Explorer."
        },
    );
    Ok(())
}

fn restart_frontmost_app() -> Result<()> {
    thread::sleep(Duration::from_millis(60));
    let windows = visible_windows();
    let Some(&hwnd) = windows.first() else {
        return Err(WinError::not_found("No active application window found."));
    };
    let (pid, name) = get_process_name(hwnd);
    if name == "applicationframehost.exe" {
        return Err(WinError::invalid(
            "Restarting UWP/Store apps hosted by ApplicationFrameHost is not supported.",
        ));
    }
    let exe_path = get_process_path(pid).ok_or_else(|| {
        WinError::invalid("Cannot read executable path (app may be running elevated).")
    })?;

    unsafe {
        let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let _ = WaitForSingleObject(h, 3000);
            let _ = CloseHandle(h);
        }
    }
    thread::sleep(Duration::from_millis(200));
    winutil::start_hidden(&exe_path, &[])
}

fn main() {
    let Some(arg) = std::env::args().nth(1) else {
        return;
    };
    winutil::run_app(TITLE, || match arg.parse::<Action>()? {
        Action::EmptyTrash => empty_recycle_bin(),
        Action::OpenTrash => {
            winutil::open_uri("shell:RecycleBinFolder");
            Ok(())
        }
        Action::ToggleHiddenFiles => toggle_hidden_files(),
        Action::HideOthers => {
            thread::sleep(Duration::from_millis(60));
            let wins = visible_windows();
            if let Some((&front, rest)) = wins.split_first() {
                let (_, front_exe) = get_process_name(front);
                for &h in rest {
                    let (_, exe) = get_process_name(h);
                    if exe != front_exe {
                        unsafe {
                            let _ = ShowWindow(h, SW_MINIMIZE);
                        }
                    }
                }
            }
            Ok(())
        }
        Action::QuitOthers => {
            thread::sleep(Duration::from_millis(60));
            let wins = visible_windows();
            let Some((&front, rest)) = wins.split_first() else {
                return Ok(());
            };
            let (_, front_exe) = get_process_name(front);
            let targets: Vec<HWND> = rest
                .iter()
                .copied()
                .filter(|&h| get_process_name(h).1 != front_exe)
                .collect();
            if targets.is_empty() {
                return Ok(());
            }
            if winutil::msg_confirm_action(
                "Quit Other Apps",
                &format!("Close {} other window(s)?", targets.len()),
                "Apps with unsaved documents will prompt before closing.",
                "Quit Others",
                true,
            ) {
                for h in targets {
                    unsafe {
                        let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                }
            }
            Ok(())
        }
        Action::RestartApp => restart_frontmost_app(),
    });
}
