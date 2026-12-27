mod inputbox;

use std::ffi::OsStr;
use std::fmt;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::str::FromStr;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_SAM_FLAGS, REG_VALUE_TYPE,
};
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_TOPMOST,
    MB_YESNO, MESSAGEBOX_STYLE, SW_SHOWNORMAL,
};

pub use inputbox::prompt_input;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CF_UNICODETEXT: u32 = 13;

#[derive(Debug)]
pub enum WinError {
    Api { api: &'static str, detail: String },
    InvalidInput(String),
    NotFound(String),
    Command { program: String, detail: String },
}

impl WinError {
    pub fn api(api: &'static str, detail: impl fmt::Display) -> Self {
        Self::Api {
            api,
            detail: detail.to_string(),
        }
    }

    pub fn invalid(msg: impl Into<String>) -> Self {
        Self::InvalidInput(msg.into())
    }

    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::NotFound(msg.into())
    }
}

impl fmt::Display for WinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api { api, detail } => write!(f, "{api}: {detail}"),
            Self::InvalidInput(msg) | Self::NotFound(msg) => f.write_str(msg),
            Self::Command { program, detail } => write!(f, "{program}: {detail}"),
        }
    }
}

impl std::error::Error for WinError {}

pub type Result<T> = std::result::Result<T, WinError>;

pub fn run_app(title: &str, f: impl FnOnce() -> Result<()>) {
    if let Err(err) = f() {
        msg_warn(title, &err.to_string());
    }
}

struct HandleGuard(HANDLE);
impl Drop for HandleGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

struct ClipboardGuard;
impl ClipboardGuard {
    fn open() -> Result<Self> {
        unsafe { OpenClipboard(HWND::default()).map_err(|e| WinError::api("OpenClipboard", e))? };
        Ok(Self)
    }
}
impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

struct RegKeyGuard(HKEY);
impl RegKeyGuard {
    fn open_hkcu(subkey: &str, access: REG_SAM_FLAGS) -> Result<Self> {
        let sub_w = to_wide(subkey);
        let mut hkey = HKEY::default();
        unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(sub_w.as_ptr()),
                0,
                access,
                &mut hkey,
            )
            .ok()
            .map_err(|e| WinError::api("RegOpenKeyExW", e))?;
        }
        Ok(Self(hkey))
    }
}
impl Drop for RegKeyGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

pub fn msg_info(title: &str, text: &str) {
    msg_box(title, text, MB_OK | MB_ICONINFORMATION);
}

pub fn msg_warn(title: &str, text: &str) {
    msg_box(title, text, MB_OK | MB_ICONWARNING);
}

pub fn msg_confirm(title: &str, text: &str) -> bool {
    msg_box(title, text, MB_YESNO | MB_ICONQUESTION) == IDYES.0
}

fn msg_box(title: &str, text: &str, style: MESSAGEBOX_STYLE) -> i32 {
    let t = to_wide(title);
    let m = to_wide(text);
    unsafe {
        MessageBoxW(
            HWND::default(),
            PCWSTR(m.as_ptr()),
            PCWSTR(t.as_ptr()),
            style | MB_TOPMOST,
        )
        .0
    }
}

pub fn set_clipboard_text(text: &str) -> Result<()> {
    let wide = to_wide(text);
    let bytes = wide.len() * std::mem::size_of::<u16>();

    let _clip = ClipboardGuard::open()?;
    unsafe {
        let _ = EmptyClipboard();
        let hmem: HGLOBAL =
            GlobalAlloc(GMEM_MOVEABLE, bytes).map_err(|e| WinError::api("GlobalAlloc", e))?;
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            let _ = GlobalFree(hmem);
            return Err(WinError::api("GlobalLock", "returned null"));
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(hmem);

        if let Err(e) = SetClipboardData(CF_UNICODETEXT, HANDLE(hmem.0)) {
            let _ = GlobalFree(hmem);
            return Err(WinError::api("SetClipboardData", e));
        }
    }
    Ok(())
}

pub fn find_pids_by_name(exe_name: &str) -> Vec<u32> {
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return Vec::new();
    };
    let _guard = HandleGuard(snap);

    let mut pe = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut pids = Vec::new();
    unsafe {
        if Process32FirstW(snap, &mut pe).is_ok() {
            loop {
                let end = pe
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(pe.szExeFile.len());
                if String::from_utf16_lossy(&pe.szExeFile[..end]).eq_ignore_ascii_case(exe_name) {
                    pids.push(pe.th32ProcessID);
                }
                if Process32NextW(snap, &mut pe).is_err() {
                    break;
                }
            }
        }
    }
    pids
}

pub fn kill_by_name(exe_name: &str) -> bool {
    let pids = find_pids_by_name(exe_name);
    for &pid in &pids {
        if let Ok(h) = unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
            let _guard = HandleGuard(h);
            unsafe {
                let _ = TerminateProcess(h, 0);
            }
        }
    }
    !pids.is_empty()
}

pub fn find_other_pids_by_name(exe_name: &str) -> Vec<u32> {
    let me = std::process::id();
    find_pids_by_name(exe_name)
        .into_iter()
        .filter(|&pid| pid != me)
        .collect()
}

pub fn kill_other_by_name(exe_name: &str) -> bool {
    let pids = find_other_pids_by_name(exe_name);
    for &pid in &pids {
        if let Ok(h) = unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
            let _guard = HandleGuard(h);
            unsafe {
                let _ = TerminateProcess(h, 0);
            }
        }
    }
    !pids.is_empty()
}

pub fn reg_get_hkcu_dword(subkey: &str, name: &str) -> Result<u32> {
    let key = RegKeyGuard::open_hkcu(subkey, KEY_READ)?;
    let name_w = to_wide(name);
    let mut val = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let mut typ = REG_VALUE_TYPE::default();
    unsafe {
        RegQueryValueExW(
            key.0,
            PCWSTR(name_w.as_ptr()),
            None,
            Some(&mut typ),
            Some(&mut val as *mut u32 as *mut u8),
            Some(&mut size),
        )
        .ok()
        .map_err(|e| WinError::api("RegQueryValueExW", e))?;
    }
    Ok(val)
}

pub fn reg_set_hkcu_dword(subkey: &str, name: &str, val: u32) -> Result<()> {
    let key = RegKeyGuard::open_hkcu(subkey, KEY_SET_VALUE)?;
    let name_w = to_wide(name);
    let bytes = val.to_le_bytes();
    unsafe {
        RegSetValueExW(key.0, PCWSTR(name_w.as_ptr()), 0, REG_DWORD, Some(&bytes))
            .ok()
            .map_err(|e| WinError::api("RegSetValueExW", e))?;
    }
    Ok(())
}

pub fn open_uri(uri: &str) {
    let op = to_wide("open");
    let target = to_wide(uri);
    unsafe {
        ShellExecuteW(
            HWND::default(),
            PCWSTR(op.as_ptr()),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn run_hidden(program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| WinError::Command {
            program: program.into(),
            detail: e.to_string(),
        })?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(WinError::Command {
            program: program.into(),
            detail: if stderr.is_empty() {
                format!("exited with {}", out.status)
            } else {
                stderr
            },
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn start_hidden(program: &str, args: &[&str]) -> Result<()> {
    Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| WinError::Command {
            program: program.into(),
            detail: e.to_string(),
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelAdjust {
    Absolute(i32),
    Relative(i32),
}

impl LevelAdjust {
    pub fn apply(self, current: impl FnOnce() -> Result<i32>) -> Result<i32> {
        let next = match self {
            Self::Absolute(v) => v,
            Self::Relative(delta) => current()? + delta,
        };
        Ok(next.clamp(0, 100))
    }
}

impl FromStr for LevelAdjust {
    type Err = WinError;

    fn from_str(raw: &str) -> Result<Self> {
        let s = raw.trim().trim_end_matches('%');
        let val = s.parse::<i32>().map_err(|_| {
            WinError::invalid(format!("Invalid level \"{raw}\" (use 0-100, +10, or -10)"))
        })?;
        Ok(if s.starts_with('+') || s.starts_with('-') {
            Self::Relative(val)
        } else {
            Self::Absolute(val)
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurationSpec {
    Indefinite,
    Timed(u64),
}

impl DurationSpec {
    pub fn seconds(self) -> u64 {
        match self {
            Self::Indefinite => 0,
            Self::Timed(s) => s,
        }
    }
}

impl FromStr for DurationSpec {
    type Err = WinError;

    fn from_str(raw: &str) -> Result<Self> {
        let t = raw.trim().to_ascii_lowercase();
        if matches!(
            t.as_str(),
            "" | "0" | "inf" | "infinite" | "forever" | "indefinite"
        ) {
            return Ok(Self::Indefinite);
        }
        if let Ok(secs) = t.parse::<u64>() {
            return Ok(if secs == 0 {
                Self::Indefinite
            } else {
                Self::Timed(secs)
            });
        }

        let mut total = 0u64;
        let mut digits = String::new();
        let mut saw_unit = false;
        for ch in t.chars() {
            if ch.is_ascii_digit() {
                digits.push(ch);
                continue;
            }
            let mult = match ch {
                'h' => 3600,
                'm' => 60,
                's' => 1,
                _ => {
                    return Err(WinError::invalid(format!(
                        "Invalid duration \"{raw}\" (examples: 15m, 30m, 1h, 1h30m, 2h, forever)"
                    )))
                }
            };
            let n = digits.parse::<u64>().map_err(|_| {
                WinError::invalid(format!(
                    "Invalid duration \"{raw}\" (examples: 15m, 30m, 1h, 1h30m, 2h, forever)"
                ))
            })?;
            digits.clear();
            saw_unit = true;
            total = n
                .checked_mul(mult)
                .and_then(|v| total.checked_add(v))
                .ok_or_else(|| WinError::invalid(format!("Duration overflow: \"{raw}\"")))?;
        }
        if !digits.is_empty() || !saw_unit || total == 0 {
            return Err(WinError::invalid(format!(
                "Invalid duration \"{raw}\" (examples: 15m, 30m, 1h, 1h30m, 2h, forever)"
            )));
        }
        Ok(Self::Timed(total))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_duration_specs() {
        assert_eq!(
            "".parse::<DurationSpec>().unwrap(),
            DurationSpec::Indefinite
        );
        assert_eq!(
            "forever".parse::<DurationSpec>().unwrap(),
            DurationSpec::Indefinite
        );
        assert_eq!(
            "45".parse::<DurationSpec>().unwrap(),
            DurationSpec::Timed(45)
        );
        assert_eq!(
            "15m".parse::<DurationSpec>().unwrap(),
            DurationSpec::Timed(900)
        );
        assert_eq!(
            "1h30m".parse::<DurationSpec>().unwrap(),
            DurationSpec::Timed(5400)
        );
        assert_eq!(
            "  2H15M10S ".parse::<DurationSpec>().unwrap(),
            DurationSpec::Timed(8110)
        );
        assert!("abc".parse::<DurationSpec>().is_err());
        assert!("0h0m".parse::<DurationSpec>().is_err());
        assert!("1d".parse::<DurationSpec>().is_err());
    }

    #[test]
    fn parses_level_adjustments() {
        assert_eq!(
            "50".parse::<LevelAdjust>().unwrap(),
            LevelAdjust::Absolute(50)
        );
        assert_eq!(
            "75%".parse::<LevelAdjust>().unwrap(),
            LevelAdjust::Absolute(75)
        );
        assert_eq!(
            "+10%".parse::<LevelAdjust>().unwrap(),
            LevelAdjust::Relative(10)
        );
        assert_eq!(
            "-15".parse::<LevelAdjust>().unwrap(),
            LevelAdjust::Relative(-15)
        );
        assert_eq!(LevelAdjust::Relative(20).apply(|| Ok(90)).unwrap(), 100);
        assert_eq!(LevelAdjust::Relative(-30).apply(|| Ok(10)).unwrap(), 0);
        assert!("loud".parse::<LevelAdjust>().is_err());
    }
}
