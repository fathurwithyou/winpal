#![windows_subsystem = "windows"]

use std::ptr;
use std::str::FromStr;

use windows::core::{BSTR, PCWSTR, VARIANT};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoInitializeSecurity, CoSetProxyBlanket, CoUninitialize,
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
    RPC_C_AUTHN_LEVEL_DEFAULT, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY,
    WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_INFINITE,
};
use winutil::{LevelAdjust, Result, WinError};

const TITLE: &str = "Brightness Control";

enum Action {
    Status,
    Custom,
    Set(LevelAdjust),
}

impl FromStr for Action {
    type Err = WinError;

    fn from_str(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "status" | "get" => Ok(Self::Status),
            "custom" | "prompt" => Ok(Self::Custom),
            other => Ok(Self::Set(other.parse()?)),
        }
    }
}

struct ComGuard;

impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

struct WmiSession {
    services: IWbemServices,
    _com: ComGuard,
}

impl WmiSession {
    fn connect() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED)
                .ok()
                .map_err(|e| WinError::api("CoInitializeEx", e))?;
            let com = ComGuard;

            let _ = CoInitializeSecurity(
                None,
                -1,
                None,
                None,
                RPC_C_AUTHN_LEVEL_DEFAULT,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
                None,
            );

            let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| WinError::api("CoCreateInstance(WbemLocator)", e))?;

            let services = locator
                .ConnectServer(
                    &BSTR::from(r"root\WMI"),
                    &BSTR::new(),
                    &BSTR::new(),
                    &BSTR::new(),
                    0,
                    &BSTR::new(),
                    None,
                )
                .map_err(|e| WinError::api("ConnectServer(root\\WMI)", e))?;

            CoSetProxyBlanket(
                &services,
                RPC_C_AUTHN_WINNT,
                RPC_C_AUTHZ_NONE,
                PCWSTR::null(),
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )
            .map_err(|e| WinError::api("CoSetProxyBlanket", e))?;

            Ok(Self {
                services,
                _com: com,
            })
        }
    }

    fn query_first(&self, wql: &str) -> Result<IWbemClassObject> {
        unsafe {
            let enumerator = self
                .services
                .ExecQuery(
                    &BSTR::from("WQL"),
                    &BSTR::from(wql),
                    WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                    None,
                )
                .map_err(|e| WinError::api("ExecQuery", e))?;

            let mut objs: [Option<IWbemClassObject>; 1] = [None];
            let mut returned = 0u32;
            let _ = enumerator.Next(WBEM_INFINITE, &mut objs, &mut returned);
            objs[0].take().filter(|_| returned > 0).ok_or_else(|| {
                WinError::not_found("No WMI brightness-capable built-in display found.")
            })
        }
    }

    fn get_brightness(&self) -> Result<i32> {
        let obj = self.query_first("SELECT CurrentBrightness FROM WmiMonitorBrightness")?;
        let prop = winutil::to_wide("CurrentBrightness");
        let mut val = VARIANT::default();
        unsafe {
            obj.Get(PCWSTR(prop.as_ptr()), 0, &mut val, None, None)
                .map_err(|e| WinError::api("Get(CurrentBrightness)", e))?;
            let level = i32::try_from(&val).map_err(|e| WinError::api("CurrentBrightness", e))?;
            Ok(level)
        }
    }

    fn set_brightness(&self, level: i32) -> Result<()> {
        let clamped = level.clamp(0, 100) as u8;
        let inst = self.query_first("SELECT __RELPATH FROM WmiMonitorBrightnessMethods")?;
        let rel_prop = winutil::to_wide("__RELPATH");
        unsafe {
            let mut rel_var = VARIANT::default();
            inst.Get(PCWSTR(rel_prop.as_ptr()), 0, &mut rel_var, None, None)
                .map_err(|e| WinError::api("Get(__RELPATH)", e))?;
            let relpath = BSTR::try_from(&rel_var).map_err(|e| WinError::api("__RELPATH", e))?;

            let mut class_obj: Option<IWbemClassObject> = None;
            self.services
                .GetObject(
                    &BSTR::from("WmiMonitorBrightnessMethods"),
                    Default::default(),
                    None,
                    Some(&mut class_obj),
                    None,
                )
                .map_err(|e| WinError::api("GetObject", e))?;
            let class_obj =
                class_obj.ok_or_else(|| WinError::not_found("WmiMonitorBrightnessMethods"))?;

            let method_w = winutil::to_wide("WmiSetBrightness");
            let mut in_sig: Option<IWbemClassObject> = None;
            class_obj
                .GetMethod(PCWSTR(method_w.as_ptr()), 0, &mut in_sig, ptr::null_mut())
                .map_err(|e| WinError::api("GetMethod", e))?;
            let params = in_sig
                .ok_or_else(|| WinError::not_found("WmiSetBrightness signature"))?
                .SpawnInstance(0)
                .map_err(|e| WinError::api("SpawnInstance", e))?;

            let timeout_w = winutil::to_wide("Timeout");
            params
                .Put(PCWSTR(timeout_w.as_ptr()), 0, &VARIANT::from(0i32), 0)
                .map_err(|e| WinError::api("Put(Timeout)", e))?;

            let bright_w = winutil::to_wide("Brightness");
            params
                .Put(PCWSTR(bright_w.as_ptr()), 0, &VARIANT::from(clamped), 0)
                .map_err(|e| WinError::api("Put(Brightness)", e))?;

            self.services
                .ExecMethod(
                    &relpath,
                    &BSTR::from("WmiSetBrightness"),
                    Default::default(),
                    None,
                    &params,
                    None,
                    None,
                )
                .map_err(|e| WinError::api("ExecMethod(WmiSetBrightness)", e))?;
        }
        Ok(())
    }
}

fn main() {
    winutil::run_app(TITLE, || {
        let action: Action = std::env::args().nth(1).unwrap_or_default().parse()?;
        let wmi = WmiSession::connect()?;
        match action {
            Action::Status => {
                let cur = wmi.get_brightness()?;
                winutil::msg_info(TITLE, &format!("Current brightness: {cur}%"));
            }
            Action::Custom => {
                let def = wmi
                    .get_brightness()
                    .map(|v| v.to_string())
                    .unwrap_or_else(|_| "50".into());
                if let Some(ans) = winutil::prompt_input(
                    TITLE,
                    "Enter brightness (0-100) or relative (+10 / -10):",
                    &def,
                ) {
                    let target = ans.parse::<LevelAdjust>()?.apply(|| wmi.get_brightness())?;
                    wmi.set_brightness(target)?;
                }
            }
            Action::Set(adj) => {
                let target = adj.apply(|| wmi.get_brightness())?;
                wmi.set_brightness(target)?;
            }
        }
        Ok(())
    });
}
