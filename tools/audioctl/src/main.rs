#![windows_subsystem = "windows"]

use std::path::Path;
use std::ptr;
use std::str::FromStr;

use windows::core::{Interface, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eMultimedia, eRender, EDataFlow, IAudioSessionControl2, IAudioSessionManager2,
    IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use winutil::{LevelAdjust, Result, WinError};

const TITLE: &str = "Audio Control";

enum Action {
    Status,
    MuteOutput,
    MuteMic,
    Custom,
    Set(LevelAdjust),
    MediaPlayPause,
    MediaNext,
    MediaPrev,
    AppMute,
    AppVolume(LevelAdjust),
}

impl FromStr for Action {
    type Err = WinError;

    fn from_str(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "status" => Ok(Self::Status),
            "mute" | "toggle-mute" => Ok(Self::MuteOutput),
            "mic" | "mic-mute" | "toggle-mic" => Ok(Self::MuteMic),
            "custom" | "prompt" => Ok(Self::Custom),
            "play" | "pause" | "play-pause" => Ok(Self::MediaPlayPause),
            "next" | "next-track" => Ok(Self::MediaNext),
            "prev" | "previous" | "prev-track" => Ok(Self::MediaPrev),
            "app-mute" => Ok(Self::AppMute),
            "app-up" => Ok(Self::AppVolume(LevelAdjust::Relative(10))),
            "app-down" => Ok(Self::AppVolume(LevelAdjust::Relative(-10))),
            other => Ok(Self::Set(other.parse()?)),
        }
    }
}

fn send_media_key(vk: VIRTUAL_KEY) {
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        },
    ];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

fn exe_name_for_pid(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        Path::new(&full)
            .file_name()
            .map(|f| f.to_string_lossy().to_ascii_lowercase())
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

    fn default_device(&self, flow: EDataFlow) -> Result<windows::Win32::Media::Audio::IMMDevice> {
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| WinError::api("MMDeviceEnumerator", e))?;
            enumerator
                .GetDefaultAudioEndpoint(flow, eMultimedia)
                .map_err(|e| WinError::api("GetDefaultAudioEndpoint", e))
        }
    }

    fn endpoint(&self, flow: EDataFlow) -> Result<IAudioEndpointVolume> {
        let dev = self.default_device(flow)?;
        unsafe {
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

    fn active_app_sessions(&self) -> Result<(String, Vec<ISimpleAudioVolume>)> {
        let hwnd = unsafe { GetForegroundWindow() };
        let mut fg_pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut fg_pid));
        }
        let target_exe = exe_name_for_pid(fg_pid)
            .ok_or_else(|| WinError::not_found("Could not identify active application."))?;

        let dev = self.default_device(eRender)?;
        let mut matched = Vec::new();
        unsafe {
            let mgr: IAudioSessionManager2 = dev
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| WinError::api("IAudioSessionManager2", e))?;
            let list = mgr
                .GetSessionEnumerator()
                .map_err(|e| WinError::api("GetSessionEnumerator", e))?;
            let count = list.GetCount().map_err(|e| WinError::api("GetCount", e))?;
            for i in 0..count {
                let Ok(ctrl) = list.GetSession(i) else {
                    continue;
                };
                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                let Ok(pid) = ctrl2.GetProcessId() else {
                    continue;
                };
                if pid == fg_pid || exe_name_for_pid(pid).as_deref() == Some(target_exe.as_str()) {
                    if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                        matched.push(vol);
                    }
                }
            }
        }
        if matched.is_empty() {
            return Err(WinError::not_found(format!(
                "No active audio session found for {target_exe}."
            )));
        }
        Ok((target_exe, matched))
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
        match action {
            Action::MediaPlayPause => {
                send_media_key(VK_MEDIA_PLAY_PAUSE);
                return Ok(());
            }
            Action::MediaNext => {
                send_media_key(VK_MEDIA_NEXT_TRACK);
                return Ok(());
            }
            Action::MediaPrev => {
                send_media_key(VK_MEDIA_PREV_TRACK);
                return Ok(());
            }
            _ => {}
        }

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
            Action::AppMute => {
                let (app, sessions) = audio.active_app_sessions()?;
                let next_muted = unsafe {
                    !sessions[0]
                        .GetMute()
                        .map_err(|e| WinError::api("GetMute", e))?
                        .as_bool()
                };
                for s in &sessions {
                    unsafe {
                        let _ = s.SetMute(next_muted, ptr::null());
                    }
                }
                winutil::msg_info(
                    TITLE,
                    &format!(
                        "{app} is now {}.",
                        if next_muted { "MUTED" } else { "UNMUTED" }
                    ),
                );
            }
            Action::AppVolume(adj) => {
                let (_, sessions) = audio.active_app_sessions()?;
                let cur = unsafe {
                    (sessions[0]
                        .GetMasterVolume()
                        .map_err(|e| WinError::api("GetMasterVolume", e))?
                        * 100.0)
                        .round() as i32
                };
                let target = adj.apply(|| Ok(cur))?;
                let scalar = target as f32 / 100.0;
                for s in &sessions {
                    unsafe {
                        let _ = s.SetMasterVolume(scalar, ptr::null());
                    }
                }
            }
            Action::MediaPlayPause | Action::MediaNext | Action::MediaPrev => {}
        }
        Ok(())
    });
}
