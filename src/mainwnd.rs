use windows::core::{w, PCWSTR};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::{HBRUSH, InvalidateRect, COLOR_BTNFACE},
    UI::{Accessibility::HWINEVENTHOOK, WindowsAndMessaging::*},
};

use crate::app::*;
use crate::autopin::PendingWindows;
use crate::options::to_wide;
use crate::pin_shape::make_tray_icon;
use crate::{autopin, layer_wnd, opts_dlg, pin_wnd, tray};

pub const CLASS_NAME: &str = "EFDeskPins";

pub unsafe fn register_class(hinstance: HINSTANCE) {
    let cls = to_wide(CLASS_NAME);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(proc), hInstance: hinstance,
        lpszClassName: PCWSTR(cls.as_ptr()),
        ..Default::default()
    };
    RegisterClassW(&wc);
}

pub unsafe fn create(hinstance: HINSTANCE) -> HWND {
    let cls = to_wide(CLASS_NAME); let title = to_wide("DeskPins");
    CreateWindowExW(WINDOW_EX_STYLE::default(),
        PCWSTR(cls.as_ptr()), PCWSTR(title.as_ptr()),
        WS_POPUP, 0,0,1,1, None, None, hinstance, None,
    ).unwrap_or_default()
}

fn tray_tip(n: i32) -> String {
    if n==0 { "DeskPins \u{2014} Click to pin".into() }
    else { format!("DeskPins \u{2014} {} pinned", n) }
}

thread_local! {
    static PENDING:     std::cell::RefCell<PendingWindows> = std::cell::RefCell::new(PendingWindows::new());
    static WIN_HOOK:    std::cell::Cell<usize>             = std::cell::Cell::new(0);
    static TASKBAR_MSG: std::cell::Cell<u32>               = std::cell::Cell::new(0);
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            with_state(|s| s.main_wnd = hwnd);
            TASKBAR_MSG.with(|c| c.set(RegisterWindowMessageW(w!("TaskbarCreated"))));
            let pin_clr = with_state(|s| s.options.pin_clr);
            with_state(|s| { s.pin_shape.init_shape(); s.pin_shape.init_image(pin_clr); });
            let icon = make_tray_icon(pin_clr, false);
            with_state(|s| s.sm_clr_icon = icon);
            tray::add(hwnd, icon, &tray_tip(0), WM_TRAYICON);
            let (hk_on, ok1, ok2) = with_state(|s| {
                if s.options.hotkeys_on {
                    (true, s.options.hot_enter_pin.set(hwnd), s.options.hot_toggle_pin.set(hwnd))
                } else { (false,true,true) }
            });
            if hk_on && (!ok1 || !ok2) {
                MessageBoxW(hwnd, w!("Failed to register hotkeys."), w!("DeskPins"), MB_ICONWARNING|MB_OK);
            }
            let (aon, delay) = with_state(|s| (s.options.autopin_on, s.options.autopin_delay));
            if aon {
                let h = autopin::install(hwnd);
                WIN_HOOK.with(|c| c.set(h.0 as usize));
                with_state(|s| s.win_event_hook = h.0 as usize);
                SetTimer(hwnd, TIMERID_AUTOPIN, delay as u32, None);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            with_state(|s| s.main_wnd = HWND(std::ptr::null_mut()));
            let hv = WIN_HOOK.with(|c| c.get());
            if hv != 0 { autopin::uninstall(HWINEVENTHOOK(hv as *mut _)); WIN_HOOK.with(|c| c.set(0)); }
            with_state(|s| { s.options.hot_enter_pin.unset(hwnd); s.options.hot_toggle_pin.unset(hwnd); });
            remove_all_pins();
            KillTimer(hwnd, TIMERID_AUTOPIN);
            tray::remove(hwnd);
            PostQuitMessage(0);
            LRESULT(0)
        }
        m if m == WM_TRAYICON => { ev_tray(hwnd, lparam); LRESULT(0) }
        m if m == WM_PINREQ => {
            let pt = POINT{x:wparam.0 as i32, y:lparam.0 as i32};
            let hit = WindowFromPoint(pt);
            if !hit.0.is_null() {
                let root = GetAncestor(hit, GA_ROOT);
                let target = if root.0.is_null() { hit } else { root };
                let poll = with_state(|s| s.options.track_rate);
                pin_window(hwnd, target, poll);
            }
            LRESULT(0)
        }
        m if m == WM_PINSTATUS => {
            let added = lparam.0 != 0;
            with_state(|s| { if added { s.pins_used += 1; } else { s.pins_used -= 1; } });
            let used = with_state(|s| s.pins_used);
            tray::set_tip(hwnd, &tray_tip(used));
            let about = with_state(|s| s.about_dlg);
            if !about.0.is_null() { PostMessageW(about, WM_PINSTATUS, wparam, lparam).ok(); }
            LRESULT(0)
        }
        m if m == WM_QUEUEWINDOW => {
            let target = HWND(wparam.0 as *mut _);
            PENDING.with(|p| p.borrow_mut().add(target));
            LRESULT(0)
        }
        WM_HOTKEY => {
            let layer = with_state(|s| s.layer_wnd);
            if layer.0.is_null() {
                let id = wparam.0 as i32;
                if id == HOTID_ENTERPINMODE { PostMessageW(hwnd, WM_COMMAND, WPARAM(CM_NEWPIN), LPARAM(0)).ok(); }
                else if id == HOTID_TOGGLEPIN { let fg=GetForegroundWindow(); let p=with_state(|s|s.options.track_rate); toggle_pin(hwnd,fg,p); }
            }
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMERID_AUTOPIN => {
            let (delay,on) = with_state(|s| (s.options.autopin_delay, s.options.autopin_on));
            if on {
                let (rules,poll) = with_state(|s| (s.options.autopin_rules.clone(), s.options.track_rate));
                PENDING.with(|p| p.borrow_mut().check(hwnd, delay, &rules, poll));
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            match wparam.0 & 0xFFFF {
                x if x == CM_NEWPIN     => cmd_new_pin(hwnd),
                x if x == CM_REMOVEPINS => remove_all_pins(),
                x if x == CM_OPTIONS    => opts_dlg::show(hwnd),
                x if x == CM_ABOUT      => cmd_about(hwnd),
                x if x == CM_CLOSE      => { DestroyWindow(hwnd).ok(); }
                x if x >= CM_OPTIONS+0x10000 => apply_opts(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        WM_ENDSESSION => { if wparam.0!=0 { with_state(|s| s.options.save()); } LRESULT(0) }
        _ => {
            if msg == TASKBAR_MSG.with(|c|c.get()) {
                let (icon,used) = with_state(|s|(s.sm_clr_icon,s.pins_used));
                tray::add(hwnd, icon, &tray_tip(used), WM_TRAYICON);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}

unsafe fn ev_tray(hwnd: HWND, msg: LPARAM) {
    thread_local! { static DBL: std::cell::Cell<bool> = std::cell::Cell::new(false); }
    let event = (msg.0 as u32) & 0xFFFF;
    match event {
        e if e == WM_LBUTTONUP as u32 => {
            let dbl = with_state(|s| s.options.dbl_clk_tray);
            let had = DBL.with(|c| { let v=c.get(); c.set(false); v });
            if !dbl || had { PostMessageW(hwnd, WM_COMMAND, WPARAM(CM_NEWPIN), LPARAM(0)).ok(); }
        }
        e if e == WM_LBUTTONDBLCLK as u32 => { DBL.with(|c| c.set(true)); }
        e if e == WM_RBUTTONDOWN as u32   => show_menu(hwnd),
        _ => {}
    }
}

unsafe fn show_menu(hwnd: HWND) {
    let pins = with_state(|s| s.pins_used);
    let hm = CreatePopupMenu().unwrap_or_default();
    AppendMenuW(hm, MF_STRING, CM_NEWPIN, w!("&New Pin"));
    SetMenuDefaultItem(hm, CM_NEWPIN as u32, 0).ok();
    AppendMenuW(hm, MF_SEPARATOR, 0, PCWSTR::null());
    if pins > 0 {
        let lbl: Vec<u16> = format!("Remove &All ({} active)\0", pins).encode_utf16().collect();
        AppendMenuW(hm, MF_STRING, CM_REMOVEPINS, PCWSTR(lbl.as_ptr()));
        AppendMenuW(hm, MF_SEPARATOR, 0, PCWSTR::null());
    }
    AppendMenuW(hm, MF_STRING, CM_OPTIONS, w!("&Options..."));
    AppendMenuW(hm, MF_STRING, CM_ABOUT,   w!("&About DeskPins..."));
    AppendMenuW(hm, MF_SEPARATOR, 0, PCWSTR::null());
    AppendMenuW(hm, MF_STRING, CM_CLOSE,   w!("E&xit"));
    let mut pt = POINT::default();
    GetCursorPos(&mut pt).ok();
    SetForegroundWindow(hwnd);
    TrackPopupMenu(hm, TPM_RIGHTALIGN|TPM_BOTTOMALIGN|TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, None);
    PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0)).ok();
    DestroyMenu(hm).ok();
}

unsafe fn cmd_new_pin(hwnd: HWND) {
    if !with_state(|s| s.layer_wnd).0.is_null() { return; }
    let lw = layer_wnd::create(hwnd);
    with_state(|s| s.layer_wnd = lw);
}

pub unsafe fn remove_all_pins() {
    let cls = to_wide(pin_wnd::CLASS_NAME);
    loop {
        match FindWindowW(PCWSTR(cls.as_ptr()), PCWSTR::null()) {
            Ok(w) if !w.0.is_null() => { DestroyWindow(w).ok(); }
            _ => break,
        }
    }
}

pub unsafe fn pin_window(main_wnd: HWND, target: HWND, poll_rate: i32) {
    if target.0.is_null() { return; }
    if target == with_state(|s| s.main_wnd) { return; }
    if with_state(|s| s.pin_data.values().any(|pd| pd.topmost_wnd == target)) { return; }
    let pin = pin_wnd::create(main_wnd);
    if pin.0.is_null() { return; }
    SendMessageW(pin, WM_PIN_ASSIGNWND, WPARAM(target.0 as usize), LPARAM(poll_rate as isize));
}

pub unsafe fn toggle_pin(main_wnd: HWND, target: HWND, poll_rate: i32) {
    if target.0.is_null() { return; }
    let pin = with_state(|s| s.pin_data.iter()
        .find(|(_,pd)| pd.topmost_wnd==target)
        .map(|(&k,_)| HWND(k as *mut _)));
    if let Some(p) = pin { DestroyWindow(p).ok(); }
    else { pin_window(main_wnd, target, poll_rate); }
}

unsafe fn apply_opts(hwnd: HWND) {
    with_state(|s| { s.options.hot_enter_pin.unset(hwnd); s.options.hot_toggle_pin.unset(hwnd); });
    with_state(|s| { if s.options.hotkeys_on { s.options.hot_enter_pin.set(hwnd); s.options.hot_toggle_pin.set(hwnd); } });
    let clr = with_state(|s| s.options.pin_clr);
    with_state(|s| { s.pin_shape.init_shape(); s.pin_shape.init_image(clr); });
    let icon = make_tray_icon(clr, false);
    with_state(|s| s.sm_clr_icon = icon);
    tray::set_icon(hwnd, icon);
    let poll = with_state(|s| s.options.track_rate);
    let pins: Vec<HWND> = with_state(|s| s.pin_data.keys().map(|&k| HWND(k as *mut _)).collect());
    for p in pins {
        SendMessageW(p, WM_PIN_RESETTIMER, WPARAM(poll as usize), LPARAM(0));
        InvalidateRect(p, None, TRUE);
    }
    tray::set_tip(hwnd, &tray_tip(with_state(|s| s.pins_used)));
}

unsafe fn cmd_about(hwnd: HWND) {
    let about = with_state(|s| s.about_dlg);
    if !about.0.is_null() { SetForegroundWindow(about); return; }
    let hi = with_state(|s| s.inst);
    let aw = mk_about_wnd(hwnd, hi);
    with_state(|s| s.about_dlg = aw);
    ShowWindow(aw, SW_SHOW);
}

unsafe fn mk_about_wnd(parent: HWND, hi: HINSTANCE) -> HWND {
    let cls = to_wide("DeskPinsAbout"); let title = to_wide("About DeskPins");
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(about_proc), hInstance: hi,
        hbrBackground: HBRUSH((COLOR_BTNFACE.0+1) as *mut _),
        lpszClassName: PCWSTR(cls.as_ptr()),
        ..Default::default()
    };
    RegisterClassExW(&wc);
    CreateWindowExW(WS_EX_DLGMODALFRAME|WS_EX_WINDOWEDGE,
        PCWSTR(cls.as_ptr()), PCWSTR(title.as_ptr()),
        WS_CAPTION|WS_SYSMENU|WS_POPUP,
        0,0,340,230, parent, HMENU(std::ptr::null_mut()), hi, None,
    ).unwrap_or_default()
}

unsafe extern "system" fn about_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let hi = with_state(|s| s.inst);
            let sw = GetSystemMetrics(SM_CXSCREEN); let sh = GetSystemMetrics(SM_CYSCREEN);
            SetWindowPos(hwnd, HWND(std::ptr::null_mut()), (sw-340)/2, (sh-230)/2, 0,0, SWP_NOSIZE|SWP_NOZORDER).ok();
            CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"),
                w!("DeskPins for Rust  v1.32\r\n\r\nMake any window always-on-top.\r\n\r\n\
                    \u{2022} Left-click tray to enter pin mode\r\n\
                    \u{2022} Click any window to pin / unpin\r\n\
                    \u{2022} Right-click tray for options & exit\r\n\r\n\
                    Original by Elias Fotinis."),
                WS_CHILD|WS_VISIBLE, 10,10,315,160,
                hwnd, HMENU(std::ptr::null_mut()), hi, None).ok();
            CreateWindowExW(WINDOW_EX_STYLE::default(), w!("BUTTON"), w!("OK"),
                WS_CHILD|WS_VISIBLE|WS_TABSTOP|WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
                120,185,100,28, hwnd, HMENU(1isize as *mut _), hi, None).ok();
            LRESULT(0)
        }
        WM_COMMAND => { if (wparam.0 & 0xFFFF) == 1 { DestroyWindow(hwnd).ok(); } LRESULT(0) }
        WM_DESTROY => { with_state(|s| s.about_dlg = HWND(std::ptr::null_mut())); LRESULT(0) }
        WM_CLOSE   => { DestroyWindow(hwnd).ok(); LRESULT(0) }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
