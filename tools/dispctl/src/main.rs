#![windows_subsystem = "windows"]

use std::str::FromStr;
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    SendMessageW, HWND_BROADCAST, SC_MONITORPOWER, WM_SYSCOMMAND,
};
use winutil::{Result, WinError};

const TITLE: &str = "Display Control";
const PERSONALIZE_SUBKEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize";

enum Action {
    ScreenOff,
    Dark,
    Light,
    ToggleTheme,
    NightLight,
    DisplaySettings,
}

impl FromStr for Action {
    type Err = WinError;

    fn from_str(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "off" | "screen-off" => Ok(Self::ScreenOff),
            "dark" => Ok(Self::Dark),
            "light" => Ok(Self::Light),
            "theme" | "toggle-theme" => Ok(Self::ToggleTheme),
            "nightlight" | "night" => Ok(Self::NightLight),
            "display" | "settings" | "hdr" => Ok(Self::DisplaySettings),
            other => Err(WinError::invalid(format!(
                "Unknown action: \"{other}\"\nUse: off, dark, light, theme, nightlight, display"
            ))),
        }
    }
}

fn set_theme(dark: bool) -> Result<()> {
    let val = u32::from(!dark);
    winutil::reg_set_hkcu_dword(PERSONALIZE_SUBKEY, "AppsUseLightTheme", val)?;
    winutil::reg_set_hkcu_dword(PERSONALIZE_SUBKEY, "SystemUsesLightTheme", val)
}

fn main() {
    let Some(arg) = std::env::args().nth(1) else {
        return;
    };
    winutil::run_app(TITLE, || {
        match arg.parse::<Action>()? {
            Action::ScreenOff => {
                thread::sleep(Duration::from_millis(500));
                unsafe {
                    SendMessageW(
                        HWND_BROADCAST,
                        WM_SYSCOMMAND,
                        WPARAM(SC_MONITORPOWER as usize),
                        LPARAM(2),
                    );
                }
            }
            Action::Dark => set_theme(true)?,
            Action::Light => set_theme(false)?,
            Action::ToggleTheme => {
                let is_light =
                    winutil::reg_get_hkcu_dword(PERSONALIZE_SUBKEY, "AppsUseLightTheme")? == 1;
                set_theme(is_light)?;
            }
            Action::NightLight => winutil::open_uri("ms-settings:nightlight"),
            Action::DisplaySettings => winutil::open_uri("ms-settings:display"),
        }
        Ok(())
    });
}
