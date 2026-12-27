#![windows_subsystem = "windows"]

use std::net::UdpSocket;
use std::path::PathBuf;
use std::str::FromStr;

use winutil::{Result, WinError};

const TITLE: &str = "Network Control";

enum Action {
    CopyTailscale,
    CopyLocalIp,
    TailscaleStatus,
    TailscaleUp,
    TailscaleDown,
    FlushDns,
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
            other => Err(WinError::invalid(format!(
                "Unknown action: \"{other}\"\nUse: copy-tailscale, copy-ip, tailscale-status, tailscale-up, tailscale-down, flush-dns"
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
                let out = winutil::run_hidden("ipconfig", &["/flushdns"])?;
                winutil::msg_info(TITLE, &out);
            }
        }
        Ok(())
    });
}
