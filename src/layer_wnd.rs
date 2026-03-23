use windows::core::{w, PCWSTR};
use windows::Win32::{
    Foundation::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use crate::app::{with_state, WM_PINREQ};
use crate::options::to_wide;

pub const CLASS_NAME: &str = "EFPinLayerWnd";

thread_local! {
    static GOT_INIT: std::cell::Cell<bool> = std::cell::Cell::new(false);
}

pub unsafe fn register_class(hinstance: HINSTANCE, cursor: HCURSOR) {
    let cls = to_wide(CLASS_NAME);
    let wc = WNDCLASSW {
        lpfnWndProc:   Some(proc),
        hInstance:     hinstance,
        hCursor:       cursor,
        lpszClassName: PCWSTR(cls.as_ptr()),
        ..Default::default()
    };
    RegisterClassW(&wc);
}

pub unsafe fn create(parent: HWND) -> HWND {
    let hinstance = with_state(|s| s.inst);
    let cls = to_wide(CLASS_NAME);
    let (x, y) = if is_win8_or_greater() { (100, 100) } else { (0, 0) };
    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW,
        PCWSTR(cls.as_ptr()), w!("DeskPin"),
        WS_POPUP | WS_VISIBLE,
        x, y, 1, 1,
        parent, HMENU(std::ptr::null_mut()), hinstance, None,
    ).unwrap_or_default();
    if !hwnd.0.is_null() {
        ShowWindow(hwnd, SW_SHOW);
        let mut pt = POINT::default();
        GetCursorPos(&mut pt).ok();
        SetCursorPos(x, y);
        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
        SetCursorPos(pt.x, pt.y);
    }
    hwnd
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => { GOT_INIT.with(|c| c.set(false)); LRESULT(0) }
        WM_DESTROY => {
            mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
            with_state(|s| { if s.layer_wnd == hwnd { s.layer_wnd = HWND(std::ptr::null_mut()); } });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let got = GOT_INIT.with(|c| c.get());
            SetCapture(hwnd);
            if !got {
                GOT_INIT.with(|c| c.set(true));
            } else {
                ReleaseCapture().ok();
                // Use current cursor position (screen coords) instead of ClientToScreen
                let mut pt = POINT::default();
                GetCursorPos(&mut pt).ok();
                let parent = GetParent(hwnd).unwrap_or_default();
                PostMessageW(parent, WM_PINREQ,
                    WPARAM(pt.x as usize), LPARAM(pt.y as isize)).ok();
                DestroyWindow(hwnd).ok();
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            ReleaseCapture().ok(); DestroyWindow(hwnd).ok(); LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KILLFOCUS => {
            ReleaseCapture().ok(); DestroyWindow(hwnd).ok(); LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn is_win8_or_greater() -> bool {
    use windows::Win32::System::SystemInformation::*;
    unsafe {
        let mut vi = OSVERSIONINFOEXW {
            dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOEXW>() as u32,
            dwMajorVersion: 6, dwMinorVersion: 2,
            ..Default::default()
        };
        // VER_GREATER_EQUAL = 3
        let mask = VerSetConditionMask(
            VerSetConditionMask(0, VER_MAJORVERSION, 3),
            VER_MINORVERSION, 3);
        VerifyVersionInfoW(&mut vi, VER_MAJORVERSION | VER_MINORVERSION, mask).is_ok()
    }
}
