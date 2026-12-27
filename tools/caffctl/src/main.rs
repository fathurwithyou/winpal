#![windows_subsystem = "windows"]

use std::str::FromStr;
use std::thread;
use std::time::Duration;

use windows::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};
use winutil::{DurationSpec, Result, WinError};

const TITLE: &str = "Caffeinate";
const SELF_EXE: &str = "caffctl.exe";

enum Action {
    Start {
        duration: DurationSpec,
        keep_display: bool,
    },
    Daemon {
        duration: DurationSpec,
        keep_display: bool,
    },
    Custom,
    Stop,
    Status,
}

impl Action {
    fn from_args(args: &[String]) -> Result<Self> {
        let Some(first) = args.get(1) else {
            return Ok(Self::Start {
                duration: DurationSpec::Indefinite,
                keep_display: true,
            });
        };
        match first.trim().to_ascii_lowercase().as_str() {
            "__daemon" => {
                let duration = args
                    .get(2)
                    .map(String::as_str)
                    .unwrap_or("0")
                    .parse::<DurationSpec>()?;
                let keep_display = args.get(3).map(String::as_str) != Some("0");
                Ok(Self::Daemon {
                    duration,
                    keep_display,
                })
            }
            "stop" | "off" => Ok(Self::Stop),
            "status" => Ok(Self::Status),
            "custom" | "prompt" => Ok(Self::Custom),
            "nodisplay" | "--no-display" => {
                let raw = args.get(2).map(String::as_str).unwrap_or("forever");
                Ok(Self::Start {
                    duration: raw.parse()?,
                    keep_display: false,
                })
            }
            raw => Ok(Self::Start {
                duration: raw.parse()?,
                keep_display: true,
            }),
        }
    }
}

fn spawn_daemon(duration: DurationSpec, keep_display: bool) -> Result<()> {
    winutil::kill_other_by_name(SELF_EXE);
    let self_exe = std::env::current_exe().map_err(|e| WinError::api("current_exe", e))?;
    let secs = duration.seconds().to_string();
    let disp = if keep_display { "1" } else { "0" };
    winutil::start_hidden(&self_exe.to_string_lossy(), &["__daemon", &secs, disp])
}

fn run_daemon(duration: DurationSpec, keep_display: bool) {
    unsafe {
        let mut flags = ES_CONTINUOUS | ES_SYSTEM_REQUIRED;
        if keep_display {
            flags |= ES_DISPLAY_REQUIRED;
        }
        SetThreadExecutionState(flags);
        match duration {
            DurationSpec::Timed(s) => thread::sleep(Duration::from_secs(s)),
            DurationSpec::Indefinite => loop {
                thread::sleep(Duration::from_secs(3600));
            },
        }
        SetThreadExecutionState(ES_CONTINUOUS);
    }
}

fn dispatch(action: Action) -> Result<()> {
    match action {
        Action::Daemon {
            duration,
            keep_display,
        } => run_daemon(duration, keep_display),
        Action::Stop => {
            winutil::kill_other_by_name(SELF_EXE);
        }
        Action::Status => {
            let pids = winutil::find_other_pids_by_name(SELF_EXE);
            let msg = if pids.is_empty() {
                "Caffeinate is currently INACTIVE."
            } else {
                "Caffeinate is currently ACTIVE (native Win32 keep-awake)."
            };
            winutil::msg_info(TITLE, msg);
        }
        Action::Custom => {
            let Some(ans) = winutil::prompt_input(
                "Caffeinate (Custom Duration)",
                "Enter duration (e.g. 15m, 30m, 1h, 1h30m, 2h, forever, or 0 to stop):",
                "1h",
            ) else {
                return Ok(());
            };
            if matches!(ans.to_ascii_lowercase().as_str(), "0" | "stop" | "off") {
                winutil::kill_other_by_name(SELF_EXE);
            } else {
                spawn_daemon(DurationSpec::from_str(&ans)?, true)?;
            }
        }
        Action::Start {
            duration,
            keep_display,
        } => spawn_daemon(duration, keep_display)?,
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    winutil::run_app(TITLE, || {
        Action::from_args(&args)
            .map_err(|e| WinError::invalid(e.to_string()))
            .and_then(dispatch)
    });
}
