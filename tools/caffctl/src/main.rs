#![windows_subsystem = "windows"]

use std::path::PathBuf;
use std::str::FromStr;
use std::thread;
use std::time::Duration;

use windows::Win32::System::Power::{
    SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};
use winutil::{DurationSpec, Result, WinError};

const TITLE: &str = "Caffeinate";
const AWAKE_EXE: &str = "PowerToys.Awake.exe";

enum Action {
    Start {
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

fn find_awake_exe() -> Option<PathBuf> {
    ["LOCALAPPDATA", "ProgramFiles"]
        .into_iter()
        .filter_map(|var| std::env::var(var).ok())
        .map(|base| PathBuf::from(base).join("PowerToys").join(AWAKE_EXE))
        .find(|p| p.is_file())
}

fn start_awake(duration: DurationSpec, keep_display: bool) -> Result<()> {
    if winutil::kill_by_name(AWAKE_EXE) {
        thread::sleep(Duration::from_millis(120));
    }

    if let Some(exe) = find_awake_exe() {
        let disp = if keep_display { "true" } else { "false" };
        let secs = duration.seconds().to_string();
        let mut args = vec!["--use-pt-config", "false", "--display-on", disp];
        if matches!(duration, DurationSpec::Timed(_)) {
            args.extend(["--time-limit", &secs]);
        }
        return winutil::start_hidden(&exe.to_string_lossy(), &args);
    }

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
    Ok(())
}

fn dispatch(action: Action) -> Result<()> {
    match action {
        Action::Stop => {
            winutil::kill_by_name(AWAKE_EXE);
        }
        Action::Status => {
            let msg = if winutil::find_pids_by_name(AWAKE_EXE).is_empty() {
                "PowerToys Awake is currently INACTIVE."
            } else {
                "PowerToys Awake is currently ACTIVE."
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
                winutil::kill_by_name(AWAKE_EXE);
            } else {
                start_awake(DurationSpec::from_str(&ans)?, true)?;
            }
        }
        Action::Start {
            duration,
            keep_display,
        } => start_awake(duration, keep_display)?,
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
