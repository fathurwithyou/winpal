#![windows_subsystem = "windows"]

use std::str::FromStr;

use windows::Win32::System::Shutdown::LockWorkStation;
use winutil::{Result, WinError};

const TITLE: &str = "Power Control";

#[derive(Clone, Copy)]
enum PowerPlan {
    Saver,
    Balanced,
    Performance,
}

impl PowerPlan {
    const fn guid(self) -> &'static str {
        match self {
            Self::Saver => "a1841308-3541-4fab-bc81-f71556f20b4a",
            Self::Balanced => "381b4222-f694-41f0-9685-ff5bb260df2e",
            Self::Performance => "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c",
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
                winutil::run_hidden("rundll32.exe", &["powrprof.dll,SetSuspendState", "0,1,0"])?;
            }
            Action::Hibernate => {
                winutil::run_hidden("shutdown", &["/h"])?;
            }
            Action::Restart => {
                if winutil::msg_confirm(TITLE, "Restart this computer now?") {
                    winutil::run_hidden("shutdown", &["/r", "/t", "0"])?;
                }
            }
            Action::Shutdown => {
                if winutil::msg_confirm(TITLE, "Shut down this computer now?") {
                    winutil::run_hidden("shutdown", &["/s", "/t", "0"])?;
                }
            }
            Action::Plan(plan) => {
                winutil::run_hidden("powercfg", &["/setactive", plan.guid()]).map_err(|e| {
                    WinError::invalid(format!(
                        "Failed to activate {} plan:\n{e}\n\nNote: Some Modern Standby laptops hide legacy power plans.",
                        plan.label()
                    ))
                })?;
            }
            Action::Status => {
                let out = winutil::run_hidden("powercfg", &["/getactivescheme"])?;
                winutil::msg_info(TITLE, &out);
            }
        }
        Ok(())
    });
}
