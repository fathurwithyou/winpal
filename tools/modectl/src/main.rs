#![windows_subsystem = "windows"]

use std::path::PathBuf;
use std::str::FromStr;

use winutil::{Result, WinError};

const TITLE: &str = "Mode Control";

enum Mode {
    Focus,
    Presentation,
    Away,
    Bedtime,
    Normal,
}

impl Mode {
    const fn steps(self) -> &'static [(&'static str, &'static [&'static str])] {
        match self {
            Self::Focus => &[("brightctl", &["40"]), ("caffctl", &["2h"])],
            Self::Presentation => &[("brightctl", &["100"]), ("caffctl", &["forever"])],
            Self::Away => &[("caffctl", &["forever"]), ("dispctl", &["off"])],
            Self::Bedtime => &[
                ("brightctl", &["10"]),
                ("dispctl", &["dark"]),
                ("caffctl", &["stop"]),
            ],
            Self::Normal => &[("brightctl", &["60"]), ("caffctl", &["stop"])],
        }
    }
}

impl FromStr for Mode {
    type Err = WinError;

    fn from_str(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "focus" => Ok(Self::Focus),
            "presentation" | "present" => Ok(Self::Presentation),
            "away" | "ssh" => Ok(Self::Away),
            "bedtime" | "night" => Ok(Self::Bedtime),
            "normal" | "reset" => Ok(Self::Normal),
            other => Err(WinError::invalid(format!(
                "Unknown mode: \"{other}\"\nUse: focus, presentation, away, bedtime, normal"
            ))),
        }
    }
}

fn sibling_bin(name: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(format!("{name}.exe"))))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default())
                .join(".local")
                .join("bin")
                .join(format!("{name}.exe"))
        })
}

fn main() {
    let Some(arg) = std::env::args().nth(1) else {
        return;
    };
    winutil::run_app(TITLE, || {
        let mode: Mode = arg.parse()?;
        for &(tool, args) in mode.steps() {
            let exe = sibling_bin(tool);
            let _ = winutil::start_hidden(&exe.to_string_lossy(), args);
        }
        Ok(())
    });
}
