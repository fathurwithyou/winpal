use std::sync::Mutex;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, RoundRect, SelectObject, SetBkMode, SetTextColor, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DEFAULT_PITCH, DEFAULT_QUALITY, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
    DT_WORDBREAK, FF_SWISS, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetSystemMetrics, PostQuitMessage, RegisterClassW, SendMessageW, SetForegroundWindow,
    ShowWindow, TranslateMessage, BS_OWNERDRAW, CS_HREDRAW, CS_VREDRAW, HMENU, IDCANCEL, IDOK, MSG,
    SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_DRAWITEM, WM_KEYDOWN,
    WM_PAINT, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME, WS_EX_TOPMOST, WS_SYSMENU,
    WS_TABSTOP, WS_VISIBLE,
};

use crate::{reg_get_hkcu_dword, to_wide};

const PERSONALIZE_SUBKEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Themes\Personalize";

pub struct Theme {
    pub dark: bool,
    pub bg: u32,
    pub text: u32,
    pub subtext: u32,
    pub sec_bg: u32,
    pub sec_border: u32,
    pub accent: u32,
}

pub fn current_theme(accent: u32) -> Theme {
    let dark = reg_get_hkcu_dword(PERSONALIZE_SUBKEY, "AppsUseLightTheme").unwrap_or(0) == 0;
    if dark {
        Theme {
            dark: true,
            bg: 0x0020_2020,
            text: 0x00FF_FFFF,
            subtext: 0x00C8_C8C8,
            sec_bg: 0x002D_2D2D,
            sec_border: 0x0045_4545,
            accent,
        }
    } else {
        Theme {
            dark: false,
            bg: 0x00F3_F3F3,
            text: 0x001A_1A1A,
            subtext: 0x0055_5555,
            sec_bg: 0x00FF_FFFF,
            sec_border: 0x00D0_D0D0,
            accent,
        }
    }
}

pub fn apply_win11_chrome(hwnd: HWND, dark: bool) {
    unsafe {
        let dark_val: i32 = i32::from(dark);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_val as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &round as *const _ as *const _,
            std::mem::size_of_val(&round) as u32,
        );
    }
}

pub fn create_segoe_font(height: i32, weight: i32) -> HFONT {
    let face = to_wide("Segoe UI");
    unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            DEFAULT_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            PCWSTR(face.as_ptr()),
        )
    }
}

struct DialogData {
    heading: String,
    body: String,
    ok_label: String,
    cancel_label: Option<String>,
    accent: u32,
    confirmed: bool,
}

static DIALOG: Mutex<Option<DialogData>> = Mutex::new(None);

unsafe extern "system" fn dialog_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Ok(guard) = DIALOG.lock() {
                if let Some(d) = guard.as_ref() {
                    let theme = current_theme(d.accent);
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    let bg = CreateSolidBrush(COLORREF(theme.bg));
                    FillRect(hdc, &rc, bg);
                    let _ = DeleteObject(bg);

                    SetBkMode(hdc, TRANSPARENT);

                    let head_font = create_segoe_font(20, 600);
                    let prev: HGDIOBJ = SelectObject(hdc, head_font);
                    SetTextColor(hdc, COLORREF(theme.text));
                    let mut head_rc = RECT {
                        left: 24,
                        top: 20,
                        right: rc.right - 24,
                        bottom: 52,
                    };
                    let mut head_w = to_wide(&d.heading);
                    head_w.pop();
                    DrawTextW(hdc, &mut head_w, &mut head_rc, DT_WORDBREAK);
                    SelectObject(hdc, prev);
                    let _ = DeleteObject(head_font);

                    let body_font = create_segoe_font(14, 400);
                    let prev2: HGDIOBJ = SelectObject(hdc, body_font);
                    SetTextColor(hdc, COLORREF(theme.subtext));
                    let mut body_rc = RECT {
                        left: 24,
                        top: 56,
                        right: rc.right - 24,
                        bottom: rc.bottom - 64,
                    };
                    let mut body_w = to_wide(&d.body);
                    body_w.pop();
                    DrawTextW(hdc, &mut body_w, &mut body_rc, DT_WORDBREAK);
                    SelectObject(hdc, prev2);
                    let _ = DeleteObject(body_font);
                }
            }
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        WM_DRAWITEM => {
            let dis = &*(lparam.0 as *const DRAWITEMSTRUCT);
            if let Ok(guard) = DIALOG.lock() {
                if let Some(d) = guard.as_ref() {
                    let theme = current_theme(d.accent);
                    let is_primary = dis.CtlID as i32 == IDOK.0;
                    let fill_col = if is_primary {
                        theme.accent
                    } else {
                        theme.sec_bg
                    };
                    let border_col = if is_primary {
                        theme.accent
                    } else {
                        theme.sec_border
                    };
                    let text_col = if is_primary { 0x00FF_FFFF } else { theme.text };

                    let bg = CreateSolidBrush(COLORREF(theme.bg));
                    FillRect(dis.hDC, &dis.rcItem, bg);
                    let _ = DeleteObject(bg);

                    let pen = CreatePen(PS_SOLID, 1, COLORREF(border_col));
                    let brush = CreateSolidBrush(COLORREF(fill_col));
                    let old_pen = SelectObject(dis.hDC, pen);
                    let old_brush = SelectObject(dis.hDC, brush);
                    let _ = RoundRect(
                        dis.hDC,
                        dis.rcItem.left,
                        dis.rcItem.top,
                        dis.rcItem.right,
                        dis.rcItem.bottom,
                        8,
                        8,
                    );
                    SelectObject(dis.hDC, old_pen);
                    SelectObject(dis.hDC, old_brush);
                    let _ = DeleteObject(pen);
                    let _ = DeleteObject(brush);

                    let label = if is_primary {
                        d.ok_label.as_str()
                    } else {
                        d.cancel_label.as_deref().unwrap_or("Cancel")
                    };
                    let font = create_segoe_font(14, if is_primary { 600 } else { 400 });
                    let old_font = SelectObject(dis.hDC, font);
                    SetBkMode(dis.hDC, TRANSPARENT);
                    SetTextColor(dis.hDC, COLORREF(text_col));
                    let mut rc = dis.rcItem;
                    let mut lbl_w = to_wide(label);
                    lbl_w.pop();
                    DrawTextW(
                        dis.hDC,
                        &mut lbl_w,
                        &mut rc,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                    SelectObject(dis.hDC, old_font);
                    let _ = DeleteObject(font);
                }
            }
            return LRESULT(1);
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            if id == IDOK.0 {
                if let Ok(mut guard) = DIALOG.lock() {
                    if let Some(d) = guard.as_mut() {
                        d.confirmed = true;
                    }
                }
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            } else if id == IDCANCEL.0 {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
        }
        WM_CLOSE => {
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

pub fn show_modern_dialog(
    title: &str,
    heading: &str,
    body: &str,
    ok_label: &str,
    cancel_label: Option<&str>,
    accent: u32,
) -> bool {
    let lines = body.lines().count().max(1);
    let body_h = (lines as i32 * 22).clamp(44, 260);
    let w = 440;
    let h = 152 + body_h;
    let theme = current_theme(accent);

    if let Ok(mut guard) = DIALOG.lock() {
        *guard = Some(DialogData {
            heading: heading.into(),
            body: body.into(),
            ok_label: ok_label.into(),
            cancel_label: cancel_label.map(str::to_string),
            accent,
            confirmed: false,
        });
    }

    unsafe {
        let Ok(hmod) = GetModuleHandleW(PCWSTR::null()) else {
            return false;
        };
        let hinst: HINSTANCE = hmod.into();
        let cls = to_wide("WinPalModernDialog");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(dialog_proc),
            hInstance: hinst,
            lpszClassName: PCWSTR(cls.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let sx = GetSystemMetrics(SM_CXSCREEN);
        let sy = GetSystemMetrics(SM_CYSCREEN);
        let title_w = to_wide(title);
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_DLGMODALFRAME,
            PCWSTR(cls.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            (sx - w) / 2,
            (sy - h) / 2,
            w,
            h,
            HWND::default(),
            HMENU::default(),
            hinst,
            None,
        ) else {
            return false;
        };

        apply_win11_chrome(hwnd, theme.dark);

        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let btn_w = 104;
        let btn_h = 34;
        let btn_y = rc.bottom - btn_h - 18;
        let btn_cls = to_wide("BUTTON");

        if let Some(cancel_lbl) = cancel_label {
            let ok_w = to_wide(ok_label);
            let _ = CreateWindowExW(
                Default::default(),
                PCWSTR(btn_cls.as_ptr()),
                PCWSTR(ok_w.as_ptr()),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_TABSTOP
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_OWNERDRAW as u32),
                rc.right - 24 - btn_w * 2 - 10,
                btn_y,
                btn_w,
                btn_h,
                hwnd,
                HMENU(IDOK.0 as *mut _),
                hinst,
                None,
            );

            let cancel_w = to_wide(cancel_lbl);
            let _ = CreateWindowExW(
                Default::default(),
                PCWSTR(btn_cls.as_ptr()),
                PCWSTR(cancel_w.as_ptr()),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_TABSTOP
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_OWNERDRAW as u32),
                rc.right - 24 - btn_w,
                btn_y,
                btn_w,
                btn_h,
                hwnd,
                HMENU(IDCANCEL.0 as *mut _),
                hinst,
                None,
            );
        } else {
            let ok_w = to_wide(ok_label);
            let _ = CreateWindowExW(
                Default::default(),
                PCWSTR(btn_cls.as_ptr()),
                PCWSTR(ok_w.as_ptr()),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_TABSTOP
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_OWNERDRAW as u32),
                rc.right - 24 - btn_w,
                btn_y,
                btn_w,
                btn_h,
                hwnd,
                HMENU(IDOK.0 as *mut _),
                hinst,
                None,
            );
        }

        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);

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

    DIALOG
        .lock()
        .ok()
        .and_then(|mut g| g.take())
        .map(|d| d.confirmed)
        .unwrap_or(false)
}
