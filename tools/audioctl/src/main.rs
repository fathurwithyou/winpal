#![windows_subsystem = "windows"]

use std::ptr;
use std::str::FromStr;

use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eMultimedia, eRender, EDataFlow, IMMDeviceEnumerator, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use winutil::{LevelAdjust, Result, WinError};

const TITLE: &str = "Audio Control";

enum Action {
    Status,
    MuteOutput,
    MuteMic,
    Custom,
    Set(LevelAdjust),
}

impl FromStr for Action {
    type Err = WinError;

    fn from_str(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "status" => Ok(Self::Status),
            "mute" | "toggle-mute" => Ok(Self::MuteOutput),
            "mic" | "mic-mute" | "toggle-mic" => Ok(Self::MuteMic),
            "custom" | "prompt" => Ok(Self::Custom),
            other => Ok(Self::Set(other.parse()?)),
        }
    }
}

struct AudioSession;

impl AudioSession {
    fn init() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(|e| WinError::api("CoInitializeEx", e))?;
        }
        Ok(Self)
    }

    fn endpoint(&self, flow: EDataFlow) -> Result<IAudioEndpointVolume> {
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| WinError::api("MMDeviceEnumerator", e))?;
            let dev = enumerator
                .GetDefaultAudioEndpoint(flow, eMultimedia)
                .map_err(|e| WinError::api("GetDefaultAudioEndpoint", e))?;
            dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                .map_err(|e| WinError::api("IAudioEndpointVolume", e))
        }
    }

    fn volume(&self, flow: EDataFlow) -> Result<i32> {
        let ep = self.endpoint(flow)?;
        let scalar = unsafe {
            ep.GetMasterVolumeLevelScalar()
                .map_err(|e| WinError::api("GetMasterVolumeLevelScalar", e))?
        };
        Ok((scalar * 100.0).round() as i32)
    }

    fn set_volume(&self, flow: EDataFlow, pct: i32) -> Result<()> {
        let ep = self.endpoint(flow)?;
        let scalar = pct.clamp(0, 100) as f32 / 100.0;
        unsafe {
            ep.SetMasterVolumeLevelScalar(scalar, ptr::null())
                .map_err(|e| WinError::api("SetMasterVolumeLevelScalar", e))
        }
    }

    fn is_muted(&self, flow: EDataFlow) -> Result<bool> {
        let ep = self.endpoint(flow)?;
        unsafe {
            Ok(ep
                .GetMute()
                .map_err(|e| WinError::api("GetMute", e))?
                .as_bool())
        }
    }

    fn toggle_mute(&self, flow: EDataFlow) -> Result<bool> {
        let ep = self.endpoint(flow)?;
        unsafe {
            let next = !ep
                .GetMute()
                .map_err(|e| WinError::api("GetMute", e))?
                .as_bool();
            ep.SetMute(next, ptr::null())
                .map_err(|e| WinError::api("SetMute", e))?;
            Ok(next)
        }
    }
}

impl Drop for AudioSession {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

fn main() {
    winutil::run_app(TITLE, || {
        let action: Action = std::env::args().nth(1).unwrap_or_default().parse()?;
        let audio = AudioSession::init()?;
        match action {
            Action::Status => {
                let vol = audio.volume(eRender)?;
                let out_muted = audio.is_muted(eRender)?;
                let mic_muted = audio.is_muted(eCapture)?;
                winutil::msg_info(
                    TITLE,
                    &format!(
                        "Volume: {vol}%\nOutput Muted: {}\nMic Muted: {}",
                        if out_muted { "Yes" } else { "No" },
                        if mic_muted { "Yes" } else { "No" }
                    ),
                );
            }
            Action::MuteOutput => {
                audio.toggle_mute(eRender)?;
            }
            Action::MuteMic => {
                let muted = audio.toggle_mute(eCapture)?;
                winutil::msg_info(
                    "Microphone",
                    if muted {
                        "Microphone is now MUTED."
                    } else {
                        "Microphone is now UNMUTED."
                    },
                );
            }
            Action::Custom => {
                let def = audio
                    .volume(eRender)
                    .map(|v| v.to_string())
                    .unwrap_or_else(|_| "50".into());
                if let Some(ans) = winutil::prompt_input(
                    TITLE,
                    "Enter volume (0-100) or relative (+10 / -10):",
                    &def,
                ) {
                    let target = ans
                        .parse::<LevelAdjust>()?
                        .apply(|| audio.volume(eRender))?;
                    audio.set_volume(eRender, target)?;
                }
            }
            Action::Set(adj) => {
                let target = adj.apply(|| audio.volume(eRender))?;
                audio.set_volume(eRender, target)?;
            }
        }
        Ok(())
    });
}
