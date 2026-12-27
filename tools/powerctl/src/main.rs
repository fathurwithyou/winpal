#![windows_subsystem = "windows"]

use std::str::FromStr;

use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL, LUID};
use windows::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED,
    SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Power::{
    PowerGetActiveScheme, PowerReadFriendlyName, PowerSetActiveScheme, SetSuspendState,
};
use windows::Win32::System::Shutdown::{
    ExitWindowsEx, LockWorkStation, EWX_LOGOFF, EWX_POWEROFF, EWX_REBOOT, EXIT_WINDOWS_FLAGS,
    SHTDN_REASON_MAJOR_OTHER,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, HWND_BROADCAST, WM_SYSCOMMAND};
use winutil::{Result, WinError};

const TITLE: &str = "Power Control";
const SC_SCREENSAVE: usize = 0xF140;
const OVERLAY_BETTER_BATTERY: GUID = GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a);
const OVERLAY_BALANCED: GUID = GUID::from_u128(0x00000000_0000_0000_0000_000000000000);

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
    LogOut,
    ScreenSaver,
    EnergySaver,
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
            "logout" | "signout" | "log-out" => Ok(Self::LogOut),
            "screensaver" | "screen-saver" => Ok(Self::ScreenSaver),
            "energysaver" | "energy-saver" | "battery-saver" => Ok(Self::EnergySaver),
            "saver" | "efficiency" => Ok(Self::Plan(PowerPlan::Saver)),
            "balanced" => Ok(Self::Plan(PowerPlan::Balanced)),
            "performance" | "high" => Ok(Self::Plan(PowerPlan::Performance)),
            "status" => Ok(Self::Status),
            other => Err(WinError::invalid(format!(
                "Unknown action: \"{other}\"\nUse: lock, sleep, hibernate, restart, shutdown, logout, screensaver, energysaver, saver, balanced, performance, status"
            ))),
        }
    }
}

fn toggle_energy_saver() -> Result<bool> {
    let dll = winutil::to_wide("powrprof.dll");
    unsafe {
        let hmod = LoadLibraryW(PCWSTR(dll.as_ptr()))
            .map_err(|e| WinError::api("LoadLibraryW(powrprof.dll)", e))?;
        let get_fn = GetProcAddress(
            hmod,
            windows::core::PCSTR(c"PowerGetEffectiveOverlayScheme".as_ptr().cast()),
        );
        let set_fn = GetProcAddress(
            hmod,
            windows::core::PCSTR(c"PowerSetActiveOverlayScheme".as_ptr().cast()),
        );
        let (Some(gf), Some(sf)) = (get_fn, set_fn) else {
            let _ = windows::Win32::Foundation::FreeLibrary(hmod);
            return Err(WinError::not_found(
                "Power overlay APIs unavailable on this Windows build.",
            ));
        };
        let get_overlay: unsafe extern "system" fn(*mut GUID) -> u32 = std::mem::transmute(gf);
        let set_overlay: unsafe extern "system" fn(*const GUID) -> u32 = std::mem::transmute(sf);

        let mut cur = GUID::zeroed();
        let _ = get_overlay(&mut cur);
        let enable_saver = cur != OVERLAY_BETTER_BATTERY;
        let next = if enable_saver {
            OVERLAY_BETTER_BATTERY
        } else {
            OVERLAY_BALANCED
        };
        let rc = set_overlay(&next);
        let _ = windows::Win32::Foundation::FreeLibrary(hmod);
        if rc != 0 {
            return Err(WinError::api("PowerSetActiveOverlayScheme", rc));
        }
        Ok(enable_saver)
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
            Action::LogOut => {
                if winutil::msg_confirm_action(
                    TITLE,
                    "Sign out of Windows?",
                    "All open apps will close and you will be returned to the sign-in screen.",
                    "Sign Out",
                    true,
                ) {
                    unsafe {
                        ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_MAJOR_OTHER)
                            .map_err(|e| WinError::api("ExitWindowsEx(EWX_LOGOFF)", e))?;
                    }
                }
            }
            Action::ScreenSaver => unsafe {
                let _ = PostMessageW(
                    HWND_BROADCAST,
                    WM_SYSCOMMAND,
                    windows::Win32::Foundation::WPARAM(SC_SCREENSAVE),
                    windows::Win32::Foundation::LPARAM(0),
                );
            },
            Action::EnergySaver => {
                let enabled = toggle_energy_saver()?;
                winutil::msg_info(
                    TITLE,
                    if enabled {
                        "Power mode set to Best Power Efficiency."
                    } else {
                        "Power mode set to Balanced."
                    },
                );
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
