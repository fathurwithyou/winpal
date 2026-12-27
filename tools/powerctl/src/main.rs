#![windows_subsystem = "windows"]

use std::str::FromStr;

use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL, LUID};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED,
    SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::System::Power::{
    PowerGetActiveScheme, PowerReadFriendlyName, PowerSetActiveScheme, SetSuspendState,
};
use windows::Win32::System::Shutdown::{
    ExitWindowsEx, LockWorkStation, EWX_POWEROFF, EWX_REBOOT, EXIT_WINDOWS_FLAGS,
    SHTDN_REASON_MAJOR_OTHER,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use winutil::{Result, WinError};

const TITLE: &str = "Power Control";

#[derive(Clone, Copy)]
enum PowerPlan {
    Saver,
    Balanced,
    Performance,
}

impl PowerPlan {
    const fn guid(self) -> GUID {
        match self {
            Self::Saver => GUID::from_u128(0xa1841308_3541_4fab_bc81_f71556f20b4a),
            Self::Balanced => GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e),
            Self::Performance => GUID::from_u128(0x8c5e7fda_e8bf_4a96_9a85_a6e23a8c635c),
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Saver => "Power Saver",
            Self::Balanced => "Balanced",
            Self::Performance => "High Performance",
        }
    }
}

enum Action {
    Lock,
    Sleep,
    Hibernate,
    Restart,
    Shutdown,
    Plan(PowerPlan),
    Status,
}

impl FromStr for Action {
    type Err = WinError;

    fn from_str(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "lock" => Ok(Self::Lock),
            "sleep" => Ok(Self::Sleep),
            "hibernate" => Ok(Self::Hibernate),
            "restart" => Ok(Self::Restart),
            "shutdown" => Ok(Self::Shutdown),
            "saver" | "efficiency" => Ok(Self::Plan(PowerPlan::Saver)),
            "balanced" => Ok(Self::Plan(PowerPlan::Balanced)),
            "performance" | "high" => Ok(Self::Plan(PowerPlan::Performance)),
            "status" => Ok(Self::Status),
            other => Err(WinError::invalid(format!(
                "Unknown action: \"{other}\"\nUse: lock, sleep, hibernate, restart, shutdown, saver, balanced, performance, status"
            ))),
        }
    }
}

fn enable_shutdown_privilege() -> Result<()> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
        .map_err(|e| WinError::api("OpenProcessToken", e))?;

        let mut luid = LUID::default();
        let lookup = LookupPrivilegeValueW(PCWSTR::null(), SE_SHUTDOWN_NAME, &mut luid);
        if let Err(e) = lookup {
            let _ = CloseHandle(token);
            return Err(WinError::api("LookupPrivilegeValueW", e));
        }

        let tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        let res = AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None);
        let _ = CloseHandle(token);
        res.map_err(|e| WinError::api("AdjustTokenPrivileges", e))
    }
}

fn exit_windows(flags: EXIT_WINDOWS_FLAGS) -> Result<()> {
    enable_shutdown_privilege()?;
    unsafe {
        ExitWindowsEx(flags, SHTDN_REASON_MAJOR_OTHER)
            .map_err(|e| WinError::api("ExitWindowsEx", e))
    }
}

fn active_plan_name() -> Result<String> {
    unsafe {
        let mut ptr: *mut GUID = std::ptr::null_mut();
        PowerGetActiveScheme(None, &mut ptr)
            .ok()
            .map_err(|e| WinError::api("PowerGetActiveScheme", e))?;
        let guid = *ptr;
        let _ = LocalFree(HLOCAL(ptr as *mut _));

        let mut size = 0u32;
        let _ = PowerReadFriendlyName(None, Some(&guid), None, None, None, &mut size);
        if size == 0 {
            return Ok(format!("{guid:?}"));
        }
        let mut buf = vec![0u8; size as usize];
        PowerReadFriendlyName(
            None,
            Some(&guid),
            None,
            None,
            Some(buf.as_mut_ptr()),
            &mut size,
        )
        .ok()
        .map_err(|e| WinError::api("PowerReadFriendlyName", e))?;

        let u16s: Vec<u16> = buf
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        let end = u16s.iter().position(|&c| c == 0).unwrap_or(u16s.len());
        Ok(String::from_utf16_lossy(&u16s[..end]))
    }
}

fn main() {
    let Some(arg) = std::env::args().nth(1) else {
        return;
    };
    winutil::run_app(TITLE, || {
        match arg.parse::<Action>()? {
            Action::Lock => unsafe {
                let _ = LockWorkStation();
            },
            Action::Sleep => {
                enable_shutdown_privilege()?;
                unsafe {
                    let _ = SetSuspendState(false, false, false);
                }
            }
            Action::Hibernate => {
                enable_shutdown_privilege()?;
                unsafe {
                    let _ = SetSuspendState(true, false, false);
                }
            }
            Action::Restart => {
                if winutil::msg_confirm_action(
                    TITLE,
                    "Restart this PC?",
                    "All open apps will close and your computer will restart immediately.",
                    "Restart",
                    false,
                ) {
                    exit_windows(EWX_REBOOT)?;
                }
            }
            Action::Shutdown => {
                if winutil::msg_confirm_action(
                    TITLE,
                    "Shut down this PC?",
                    "All open apps will close and your computer will power off immediately.",
                    "Shut Down",
                    true,
                ) {
                    exit_windows(EWX_POWEROFF)?;
                }
            }
            Action::Plan(plan) => {
                let guid = plan.guid();
                unsafe { PowerSetActiveScheme(None, Some(&guid)) }
                    .ok()
                    .map_err(|e| {
                        WinError::invalid(format!(
                            "Failed to activate {} plan:\n{e}\n\nNote: Some Modern Standby laptops hide legacy power plans.",
                            plan.label()
                        ))
                    })?;
            }
            Action::Status => {
                let name = active_plan_name()?;
                winutil::msg_info(TITLE, &format!("Active power plan: {name}"));
            }
        }
        Ok(())
    });
}
