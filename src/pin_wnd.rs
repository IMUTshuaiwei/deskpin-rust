use windows::core::{w, PCWSTR};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};

use crate::app::{with_state, PinData, WM_PINSTATUS, WM_PIN_ASSIGNWND,
                 WM_PIN_GETPINNEDWND, WM_PIN_RESETTIMER};
use crate::options::to_wide;

pub const CLASS_NAME: &str = "EFPinWnd";
const POLL_TIMER: usize = 1;

pub unsafe fn register_class(hinstance: HINSTANCE, cursor: HCURSOR) {
    let cls = to_wide(CLASS_NAME);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(proc), hInstance: hinstance, hCursor: cursor,
        lpszClassName: PCWSTR(cls.as_ptr()),
        ..Default::default()
    };
    RegisterClassW(&wc);
}

pub unsafe fn create(parent: HWND) -> HWND {
    let hinstance = with_state(|s| s.inst);
    let cls = to_wide(CLASS_NAME);
    CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        PCWSTR(cls.as_ptr()), w!(""),
        WS_POPUP,
        0, 0, 1, 1,
        parent, HMENU(std::ptr::null_mut()), hinstance, None,
    ).unwrap_or_default()
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE       => { ev_create(hwnd); LRESULT(0) }
        WM_DESTROY      => { ev_destroy(hwnd); LRESULT(0) }
        WM_TIMER        => { if wparam.0 == POLL_TIMER { ev_timer(hwnd); } LRESULT(0) }
        WM_PAINT        => { ev_paint(hwnd); LRESULT(0) }
        WM_LBUTTONDOWN  => { DestroyWindow(hwnd).ok(); LRESULT(0) }
        m if m == WM_PIN_RESETTIMER => {
            with_state(|s| {
                if let Some(pd) = s.pin_data.get(&(hwnd.0 as usize)) {
                    if !pd.topmost_wnd.0.is_null() {
                        SetTimer(hwnd, POLL_TIMER, wparam.0 as u32, None);
                    }
                }
            });
            LRESULT(0)
        }
        m if m == WM_PIN_ASSIGNWND => {
            let target = HWND(wparam.0 as *mut _);
            let poll   = lparam.0 as u32;
            LRESULT(ev_assign_wnd(hwnd, target, poll) as isize)
        }
        m if m == WM_PIN_GETPINNEDWND => {
            let r = with_state(|s| s.pin_data.get(&(hwnd.0 as usize))
                .map(|pd| pd.topmost_wnd.0 as isize).unwrap_or(0));
            LRESULT(r)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn ev_create(hwnd: HWND) {
    let main_wnd = with_state(|s| s.main_wnd);
    with_state(|s| {
        s.pin_data.insert(hwnd.0 as usize, PinData {
            topmost_wnd: HWND(std::ptr::null_mut()),
            proxy_wnd:   HWND(std::ptr::null_mut()),
            proxy_mode:  false,
            callback_wnd: s.main_wnd,
        });
    });
    PostMessageW(main_wnd, WM_PINSTATUS, WPARAM(hwnd.0 as usize), LPARAM(1)).ok();
    let mut rc = RECT::default();
    GetWindowRect(hwnd, &mut rc).ok();
    let sw = GetSystemMetrics(SM_CXSCREEN); let sh = GetSystemMetrics(SM_CYSCREEN);
    SetWindowPos(hwnd, HWND(std::ptr::null_mut()),
        (sw-(rc.right-rc.left))/2, (sh-(rc.bottom-rc.top))/2,
        0, 0, SWP_NOZORDER | SWP_NOSIZE).ok();
}

unsafe fn ev_destroy(hwnd: HWND) {
    let (topmost, main_wnd) = with_state(|s| {
        let pd = s.pin_data.remove(&(hwnd.0 as usize));
        (pd.map(|p| p.topmost_wnd).unwrap_or_default(), s.main_wnd)
    });
    if !topmost.0.is_null() {
        SetWindowPos(topmost, HWND_NOTOPMOST, 0,0,0,0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).ok();
    }
    PostMessageW(main_wnd, WM_PINSTATUS, WPARAM(hwnd.0 as usize), LPARAM(0)).ok();
}

unsafe fn ev_timer(hwnd: HWND) {
    let (topmost, proxy_mode, proxy_wnd) = with_state(|s| {
        let pd = s.pin_data.get(&(hwnd.0 as usize)).unwrap();
        (pd.topmost_wnd, pd.proxy_mode, pd.proxy_wnd)
    });
    if topmost.0.is_null() || !IsWindow(topmost).as_bool() { DestroyWindow(hwnd).ok(); return; }
    if proxy_mode && (proxy_wnd.0.is_null() || !IsWindowVisible(proxy_wnd).as_bool()) {
        if !select_proxy(hwnd) { return; }
    }
    if !fix_visible(hwnd) { return; }
    fix_top_style(hwnd);
    fix_popup_z_order(hwnd);
    place_on_caption(hwnd);
}

unsafe fn ev_paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let bmp = with_state(|s| s.pin_shape.bmp);
    if !bmp.0.is_null() {
        let (w,h) = with_state(|s| (s.pin_shape.w, s.pin_shape.h));
        let mdc = CreateCompatibleDC(hdc);
        let old = SelectObject(mdc, bmp);
        BitBlt(hdc,0,0,w,h,mdc,0,0,SRCCOPY).ok();
        SelectObject(mdc, old); DeleteDC(mdc);
    }
    EndPaint(hwnd, &ps);
}

unsafe fn ev_assign_wnd(hwnd: HWND, target: HWND, poll_rate: u32) -> bool {
    let already = with_state(|s| s.pin_data.get(&(hwnd.0 as usize))
        .map(|pd| !pd.topmost_wnd.0.is_null()).unwrap_or(false));
    if already { return false; }
    with_state(|s| {
        if let Some(pd) = s.pin_data.get_mut(&(hwnd.0 as usize)) {
            pd.topmost_wnd = target;
            if !IsWindowVisible(target).as_bool() || is_rect_empty(target) {
                pd.proxy_mode = true;
            }
        }
    });
    SetWindowPos(target, HWND_TOPMOST, 0,0,0,0, SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE).ok();
    // Set window region from pin shape
    let (rgn, w, h) = with_state(|s| (s.pin_shape.rgn, s.pin_shape.w, s.pin_shape.h));
    if !rgn.0.is_null() {
        let rgn_copy = CreateRectRgn(0,0,0,0);
        if CombineRgn(rgn_copy, rgn, HRGN(std::ptr::null_mut()), RGN_COPY).0 != 0 {
            if SetWindowRgn(hwnd, rgn_copy, FALSE) == 0 {
                DeleteObject(rgn_copy).ok();
            }
        }
    }
    SetWindowPos(hwnd, HWND(std::ptr::null_mut()), 0,0,w,h,
        SWP_NOMOVE|SWP_NOZORDER|SWP_NOACTIVATE).ok();
    place_on_caption(hwnd);
    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    SetForegroundWindow(target);
    SetTimer(hwnd, POLL_TIMER, poll_rate, None);
    true
}

unsafe fn fix_visible(hwnd: HWND) -> bool {
    let (topmost, pin_owner) = with_state(|s| {
        let pd = s.pin_data.get(&(hwnd.0 as usize)).unwrap();
        (pd.topmost_wnd, pd.get_pin_owner())
    });
    if !IsWindow(topmost).as_bool() || pin_owner.0.is_null() { return false; }
    let ov = IsWindowVisible(pin_owner).as_bool() && !IsIconic(pin_owner).as_bool();
    let pv = IsWindowVisible(hwnd).as_bool();
    if ov != pv { ShowWindow(hwnd, if ov { SW_SHOWNOACTIVATE } else { SW_HIDE }); }
    ov
}

unsafe fn fix_top_style(hwnd: HWND) {
    let topmost = with_state(|s| s.pin_data.get(&(hwnd.0 as usize)).map(|pd| pd.topmost_wnd).unwrap_or_default());
    if topmost.0.is_null() { return; }
    let ex = GetWindowLongW(topmost, GWL_EXSTYLE) as u32;
    if (ex & WS_EX_TOPMOST.0) == 0 {
        SetWindowPos(topmost, HWND_TOPMOST, 0,0,0,0, SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE).ok();
    }
}

unsafe fn fix_popup_z_order(hwnd: HWND) {
    let topmost = with_state(|s| s.pin_data.get(&(hwnd.0 as usize)).map(|pd| pd.topmost_wnd).unwrap_or_default());
    if topmost.0.is_null() { return; }
    let tid = GetWindowThreadProcessId(topmost, None);
    let mut wnds: Vec<HWND> = Vec::new();
    EnumThreadWindows(tid, Some(enum_thread_cb), LPARAM(&mut wnds as *mut _ as isize));
    let mut need = false;
    for i in 1..wnds.len() {
        if !is_enabled(wnds[i-1]) && is_enabled(wnds[i]) { need = true; break; }
    }
    if !need { return; }
    if let Some(&le) = wnds.iter().rev().find(|&&w| is_enabled(w)) {
        for &w in wnds.iter().rev() {
            if !is_enabled(w) {
                SetWindowPos(w, le, 0,0,0,0, SWP_NOACTIVATE|SWP_NOMOVE|SWP_NOSIZE|SWP_NOOWNERZORDER).ok();
            }
        }
    }
}

unsafe extern "system" fn enum_thread_cb(wnd: HWND, param: LPARAM) -> BOOL {
    let list = &mut *(param.0 as *mut Vec<HWND>);
    list.push(wnd); TRUE
}

unsafe fn place_on_caption(hwnd: HWND) {
    let pin_owner = with_state(|s| s.pin_data.get(&(hwnd.0 as usize)).map(|pd| pd.get_pin_owner()).unwrap_or_default());
    if pin_owner.0.is_null() { return; }
    let style   = GetWindowLongW(pin_owner, GWL_STYLE) as u32;
    let ex      = GetWindowLongW(pin_owner, GWL_EXSTYLE) as u32;
    let has_sys = (style & WS_SYSMENU.0) != 0;
    let has_mm  = (style & (WS_MINIMIZEBOX.0|WS_MAXIMIZEBOX.0)) != 0;
    let both_mm = (style & (WS_MINIMIZEBOX.0|WS_MAXIMIZEBOX.0)) == (WS_MINIMIZEBOX.0|WS_MAXIMIZEBOX.0);
    let has_help= (ex & WS_EX_CONTEXTHELP.0) != 0;
    let mut btns: i32 = 0;
    if has_sys { btns += 1; if has_mm { btns += 2; } if has_help && (!has_mm || !both_mm) { btns += 1; } }
    let btn_w = GetSystemMetrics(SM_CXSIZE);
    let pin_w = with_state(|s| s.pin_shape.w);
    let mut pr = RECT::default();
    GetWindowRect(pin_owner, &mut pr).ok();
    let x = pr.right - (btns*btn_w + pin_w + 10);
    SetWindowPos(hwnd, HWND(std::ptr::null_mut()), x, pr.top+3, 0, 0,
        SWP_NOSIZE|SWP_NOZORDER|SWP_NOACTIVATE|SWP_NOOWNERZORDER).ok();
}

unsafe fn select_proxy(hwnd: HWND) -> bool {
    let topmost = with_state(|s| s.pin_data.get(&(hwnd.0 as usize)).map(|pd| pd.topmost_wnd).unwrap_or_default());
    if !IsWindow(topmost).as_bool() { return false; }
    let tid = GetWindowThreadProcessId(topmost, None);
    let p = ProxyParam { pin: hwnd, app_wnd: topmost };
    EnumThreadWindows(tid, Some(enum_proxy_cb), LPARAM(&p as *const _ as isize));
    with_state(|s| s.pin_data.get(&(hwnd.0 as usize)).map(|pd| !pd.proxy_wnd.0.is_null()).unwrap_or(false))
}

struct ProxyParam { pin: HWND, app_wnd: HWND }

unsafe extern "system" fn enum_proxy_cb(wnd: HWND, param: LPARAM) -> BOOL {
    let p = &*(param.0 as *const ProxyParam);
    let owner = GetWindow(wnd, GW_OWNER).unwrap_or_default();
    if owner == p.app_wnd && IsWindowVisible(wnd).as_bool() && !IsIconic(wnd).as_bool() && !is_rect_empty(wnd) {
        with_state(|s| {
            if let Some(pd) = s.pin_data.get_mut(&(p.pin.0 as usize)) {
                pd.proxy_wnd = wnd;
                SetWindowPos(wnd, p.pin, 0,0,0,0, SWP_NOACTIVATE|SWP_NOMOVE|SWP_NOSIZE).ok();
            }
        });
        return FALSE;
    }
    TRUE
}

unsafe fn is_rect_empty(hwnd: HWND) -> bool {
    let mut rc = RECT::default();
    GetWindowRect(hwnd, &mut rc).ok();
    rc.right <= rc.left || rc.bottom <= rc.top
}

// IsWindowEnabled replacement using GWL_STYLE
unsafe fn is_enabled(hwnd: HWND) -> bool {
    (GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_DISABLED.0) == 0
}
