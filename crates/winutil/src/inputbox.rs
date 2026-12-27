use std::sync::Mutex;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_BTNFACE, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetSystemMetrics, GetWindowTextLengthW, GetWindowTextW, PostQuitMessage, RegisterClassW,
    SendMessageW, SetForegroundWindow, ShowWindow, TranslateMessage, BS_DEFPUSHBUTTON,
    BS_PUSHBUTTON, CS_HREDRAW, CS_VREDRAW, ES_AUTOHSCROLL, HMENU, IDCANCEL, IDOK, MSG, SM_CXSCREEN,
    SM_CYSCREEN, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_KEYDOWN, WM_SETFONT, WNDCLASSW,
    WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME, WS_EX_TOPMOST, WS_SYSMENU, WS_TABSTOP,
    WS_VISIBLE,
};

use crate::dialog::{apply_win11_chrome, create_segoe_font, current_theme};
use crate::to_wide;

const ID_EDIT: usize = 1001;
const EM_SETSEL: u32 = 0x00B1;

struct DialogState {
    edit_hwnd: isize,
    result: Option<String>,
}

static STATE: Mutex<DialogState> = Mutex::new(DialogState {
    edit_hwnd: 0,
    result: None,
});

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            if id == IDOK.0 {
                if let Ok(mut st) = STATE.lock() {
                    let edit = HWND(st.edit_hwnd as *mut _);
                    let len = GetWindowTextLengthW(edit);
                    let mut buf = vec![0u16; (len + 1) as usize];
                    let copied = GetWindowTextW(edit, &mut buf);
                    st.result = Some(String::from_utf16_lossy(&buf[..copied as usize]));
                }
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            } else if id == IDCANCEL.0 {
                if let Ok(mut st) = STATE.lock() {
                    st.result = None;
                }
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
        }
        WM_CLOSE => {
            if let Ok(mut st) = STATE.lock() {
                st.result = None;
            }
            let _ = DestroyWindow(hwnd);
            return LRESULT(0);
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn prompt_input(title: &str, prompt: &str, default_val: &str) -> Option<String> {
    if let Ok(mut st) = STATE.lock() {
        st.edit_hwnd = 0;
        st.result = None;
    }

    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(PCWSTR::null()).ok()?.into();
        let class_name = to_wide("WinCmdPalInputBox");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as *mut _),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let w = 420;
        let h = 165;
        let sx = GetSystemMetrics(SM_CXSCREEN);
        let sy = GetSystemMetrics(SM_CYSCREEN);
        let x = (sx - w) / 2;
        let y = (sy - h) / 2;

        let title_w = to_wide(title);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_DLGMODALFRAME,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            x,
            y,
            w,
            h,
            HWND::default(),
            HMENU::default(),
            hinst,
            None,
        )
        .ok()?;

        let theme = current_theme(0x00D4_7800);
        apply_win11_chrome(hwnd, theme.dark);
        let font = create_segoe_font(14, 400);

        let static_cls = to_wide("STATIC");
        let prompt_w = to_wide(prompt);
        if let Ok(lbl) = CreateWindowExW(
            Default::default(),
            PCWSTR(static_cls.as_ptr()),
            PCWSTR(prompt_w.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            16,
            12,
            376,
            36,
            hwnd,
            HMENU::default(),
            hinst,
            None,
        ) {
            SendMessageW(lbl, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        }

        let edit_cls = to_wide("EDIT");
        let def_w = to_wide(default_val);
        let edit = CreateWindowExW(
            Default::default(),
            PCWSTR(edit_cls.as_ptr()),
            PCWSTR(def_w.as_ptr()),
            WS_CHILD
                | WS_VISIBLE
                | WS_BORDER
                | WS_TABSTOP
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            16,
            54,
            376,
            26,
            hwnd,
            HMENU(ID_EDIT as *mut _),
            hinst,
            None,
        )
        .ok()?;
        SendMessageW(edit, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        SendMessageW(edit, EM_SETSEL, WPARAM(0), LPARAM(-1));

        if let Ok(mut st) = STATE.lock() {
            st.edit_hwnd = edit.0 as isize;
        }

        let btn_cls = to_wide("BUTTON");
        let ok_w = to_wide("OK");
        if let Ok(ok_btn) = CreateWindowExW(
            Default::default(),
            PCWSTR(btn_cls.as_ptr()),
            PCWSTR(ok_w.as_ptr()),
            WS_CHILD
                | WS_VISIBLE
                | WS_TABSTOP
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
            224,
            92,
            80,
            28,
            hwnd,
            HMENU(IDOK.0 as *mut _),
            hinst,
            None,
        ) {
            SendMessageW(ok_btn, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        }

        let cancel_w = to_wide("Cancel");
        if let Ok(cancel_btn) = CreateWindowExW(
            Default::default(),
            PCWSTR(btn_cls.as_ptr()),
            PCWSTR(cancel_w.as_ptr()),
            WS_CHILD
                | WS_VISIBLE
                | WS_TABSTOP
                | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_PUSHBUTTON as u32),
            312,
            92,
            80,
            28,
            hwnd,
            HMENU(IDCANCEL.0 as *mut _),
            hinst,
            None,
        ) {
            SendMessageW(cancel_btn, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        }

        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(edit);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            if msg.message == WM_KEYDOWN {
                if msg.wParam.0 == 0x0D {
                    SendMessageW(hwnd, WM_COMMAND, WPARAM(IDOK.0 as usize), LPARAM(0));
                    continue;
                } else if msg.wParam.0 == 0x1B {
                    SendMessageW(hwnd, WM_COMMAND, WPARAM(IDCANCEL.0 as usize), LPARAM(0));
                    continue;
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    STATE
        .lock()
        .ok()
        .and_then(|mut st| st.result.take())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
