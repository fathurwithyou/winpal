#![windows_subsystem = "windows"]

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::str::FromStr;

use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::SystemInformation::GetLocalTime;
use winutil::{Result, WinError};

const TITLE: &str = "Quick Notes";

enum Action {
    Add(Option<String>),
    Open,
    Copy,
    Clear,
    Folder,
}

impl Action {
    fn from_args(args: &[String]) -> Result<Self> {
        let Some(cmd) = args.get(1) else {
            return Ok(Self::Add(None));
        };
        let rest = if args.len() > 2 {
            Some(args[2..].join(" "))
        } else {
            None
        };
        match cmd.trim().to_ascii_lowercase().as_str() {
            "add" | "quick" | "new" => Ok(Self::Add(rest)),
            "open" | "edit" => Ok(Self::Open),
            "copy" => Ok(Self::Copy),
            "clear" => Ok(Self::Clear),
            "folder" | "dir" => Ok(Self::Folder),
            other => Err(WinError::invalid(format!(
                "Unknown notectl action: \"{other}\"\nUse: add, open, copy, clear, folder"
            ))),
        }
    }
}

impl FromStr for Action {
    type Err = WinError;

    fn from_str(raw: &str) -> Result<Self> {
        Self::from_args(&[String::new(), raw.to_string()])
    }
}

fn notes_dir() -> PathBuf {
    let dir = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default())
        .join("Documents")
        .join("WinPal Notes");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn scratchpad_path() -> PathBuf {
    notes_dir().join("scratchpad.md")
}

fn timestamp() -> String {
    let st: SYSTEMTIME = unsafe { GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute
    )
}

fn append_note(text: &str) -> Result<PathBuf> {
    let path = scratchpad_path();
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| WinError::api("OpenOptions::open", e))?;
    writeln!(file, "- [{}] {}", timestamp(), text.trim())
        .map_err(|e| WinError::api("writeln", e))?;
    Ok(path)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    winutil::run_app(TITLE, || match Action::from_args(&args)? {
        Action::Add(note) => {
            let Some(text) = note.or_else(|| {
                winutil::prompt_input(TITLE, "Enter quick note (appends to scratchpad.md):", "")
            }) else {
                return Ok(());
            };
            append_note(&text)?;
            Ok(())
        }
        Action::Open => {
            let path = scratchpad_path();
            if !path.exists() {
                let _ = fs::write(&path, "# WinPal Scratchpad\n\n");
            }
            winutil::open_uri(&path.to_string_lossy());
            Ok(())
        }
        Action::Copy => {
            let content = fs::read_to_string(scratchpad_path())
                .map_err(|_| WinError::not_found("Scratchpad is empty."))?;
            winutil::set_clipboard_text(&content)?;
            winutil::msg_info(TITLE, "Copied scratchpad contents to clipboard.");
            Ok(())
        }
        Action::Clear => {
            let path = scratchpad_path();
            if winutil::msg_confirm_action(
                TITLE,
                "Clear scratchpad.md?",
                "All notes in scratchpad.md will be cleared.",
                "Clear",
                true,
            ) {
                fs::write(&path, "# WinPal Scratchpad\n\n")
                    .map_err(|e| WinError::api("fs::write", e))?;
            }
            Ok(())
        }
        Action::Folder => {
            winutil::open_uri(&notes_dir().to_string_lossy());
            Ok(())
        }
    });
}
