#![windows_subsystem = "windows"]

use std::net::UdpSocket;
use std::path::PathBuf;
use std::str::FromStr;

use windows::core::{PCSTR, PCWSTR};
use windows::Devices::Radios::{Radio, RadioKind, RadioState};
use windows::Win32::Foundation::FreeLibrary;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use winutil::{Result, WinError};

const TITLE: &str = "Network Control";

enum Action {
    CopyTailscale,
    CopyLocalIp,
    TailscaleStatus,
    TailscaleUp,
    TailscaleDown,
    FlushDns,
    ToggleWifi,
    ToggleBluetooth,
}

impl FromStr for Action {
    type Err = WinError;

    fn from_str(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "copy-tailscale" | "ts-ip" => Ok(Self::CopyTailscale),
            "copy-ip" | "ip" => Ok(Self::CopyLocalIp),
            "tailscale-status" | "ts-status" => Ok(Self::TailscaleStatus),
            "tailscale-up" | "ts-up" => Ok(Self::TailscaleUp),
            "tailscale-down" | "ts-down" => Ok(Self::TailscaleDown),
            "flush-dns" | "dns" => Ok(Self::FlushDns),
            "wifi" | "toggle-wifi" => Ok(Self::ToggleWifi),
            "bluetooth" | "bt" | "toggle-bluetooth" => Ok(Self::ToggleBluetooth),
            other => Err(WinError::invalid(format!(
                "Unknown action: \"{other}\"\nUse: copy-tailscale, copy-ip, tailscale-status, tailscale-up, tailscale-down, flush-dns, wifi, bluetooth"
            ))),
        }
    }
}

fn require_tailscale() -> Result<String> {
    if let Ok(pf) = std::env::var("ProgramFiles") {
        let p = PathBuf::from(pf).join("Tailscale").join("tailscale.exe");
        if p.is_file() {
            return Ok(p.to_string_lossy().into_owned());
        }
    }
    if winutil::run_hidden("where", &["tailscale.exe"]).is_ok() {
        return Ok("tailscale.exe".into());
    }
    Err(WinError::not_found("Tailscale is not installed."))
}

fn local_ipv4() -> Result<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").map_err(|e| WinError::api("UdpSocket::bind", e))?;
    sock.connect("8.8.8.8:80")
        .map_err(|e| WinError::api("UdpSocket::connect", e))?;
    let ip = sock
        .local_addr()
        .map_err(|e| WinError::api("local_addr", e))?
        .ip();
    if ip.is_ipv4() && !ip.is_loopback() {
        Ok(ip.to_string())
    } else {
        Err(WinError::not_found("No active local IPv4 address found."))
    }
}

fn flush_dns_native() -> Result<()> {
    let dll = winutil::to_wide("dnsapi.dll");
    unsafe {
        let hmod = LoadLibraryW(PCWSTR(dll.as_ptr()))
            .map_err(|e| WinError::api("LoadLibraryW(dnsapi.dll)", e))?;
        let proc = GetProcAddress(hmod, PCSTR(c"DnsFlushResolverCache".as_ptr().cast()));
        let ok = match proc {
            Some(f) => {
                let flush: unsafe extern "system" fn() -> i32 = std::mem::transmute(f);
                flush() != 0
            }
            None => false,
        };
        let _ = FreeLibrary(hmod);
        if ok {
            Ok(())
        } else {
            Err(WinError::api("DnsFlushResolverCache", "failed"))
        }
    }
}

fn toggle_radio(kind: RadioKind, label: &str) -> Result<bool> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|e| WinError::api("CoInitializeEx", e))?;
    }
    let result = (|| -> Result<bool> {
        let _ = Radio::RequestAccessAsync()
            .map_err(|e| WinError::api("Radio::RequestAccessAsync", e))?
            .get();
        let radios = Radio::GetRadiosAsync()
            .map_err(|e| WinError::api("Radio::GetRadiosAsync", e))?
            .get()
            .map_err(|e| WinError::api("GetRadiosAsync::get", e))?;

        let mut target_on = None;
        for radio in radios {
            if radio.Kind().ok() != Some(kind) {
                continue;
            }
            let cur = radio
                .State()
                .map_err(|e| WinError::api("Radio::State", e))?;
            let next_on = cur != RadioState::On;
            let next_state = if next_on {
                RadioState::On
            } else {
                RadioState::Off
            };
            radio
                .SetStateAsync(next_state)
                .map_err(|e| WinError::api("Radio::SetStateAsync", e))?
                .get()
                .map_err(|e| WinError::api("SetStateAsync::get", e))?;
            target_on = Some(next_on);
        }
        target_on.ok_or_else(|| WinError::not_found(format!("No {label} radio found on this PC.")))
    })();
    unsafe {
        CoUninitialize();
    }
    result
}

fn main() {
    let Some(arg) = std::env::args().nth(1) else {
        return;
    };
    winutil::run_app(TITLE, || {
        match arg.parse::<Action>()? {
            Action::CopyTailscale => {
                let ts = require_tailscale()?;
                let out = winutil::run_hidden(&ts, &["ip", "-4"])?;
                let ip = out
                    .lines()
                    .next()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        WinError::not_found("Tailscale IPv4 unavailable. Is Tailscale connected?")
                    })?;
                winutil::set_clipboard_text(ip)?;
                winutil::msg_info(TITLE, &format!("Copied Tailscale IP to clipboard:\n{ip}"));
            }
            Action::CopyLocalIp => {
                let ip = local_ipv4()?;
                winutil::set_clipboard_text(&ip)?;
                winutil::msg_info(TITLE, &format!("Copied local IP to clipboard:\n{ip}"));
            }
            Action::TailscaleStatus => {
                let ts = require_tailscale()?;
                let out = winutil::run_hidden(&ts, &["status"])?;
                winutil::msg_info("Tailscale Status", &out);
            }
            Action::TailscaleUp => {
                let ts = require_tailscale()?;
                winutil::run_hidden(&ts, &["up"])?;
                winutil::msg_info("Tailscale", "Tailscale is now UP.");
            }
            Action::TailscaleDown => {
                let ts = require_tailscale()?;
                winutil::run_hidden(&ts, &["down"])?;
                winutil::msg_info("Tailscale", "Tailscale is now DOWN.");
            }
            Action::FlushDns => {
                flush_dns_native()?;
                winutil::msg_info(
                    TITLE,
                    "Successfully flushed the Windows DNS Resolver Cache.",
                );
            }
            Action::ToggleWifi => {
                let on = toggle_radio(RadioKind::WiFi, "Wi-Fi")?;
                winutil::msg_info(
                    TITLE,
                    if on {
                        "Wi-Fi is now ON."
                    } else {
                        "Wi-Fi is now OFF."
                    },
                );
            }
            Action::ToggleBluetooth => {
                let on = toggle_radio(RadioKind::Bluetooth, "Bluetooth")?;
                winutil::msg_info(
                    TITLE,
                    if on {
                        "Bluetooth is now ON."
                    } else {
                        "Bluetooth is now OFF."
                    },
                );
            }
        }
        Ok(())
    });
}
