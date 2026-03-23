// src/app.rs — Global application state (mirrors App in app.h/app.cpp)

use std::cell::RefCell;
use std::collections::HashMap;

use windows::Win32::{
    Foundation::*,
    UI::WindowsAndMessaging::*,
};

use crate::pin_shape::PinShape;

// ── Custom window messages ────────────────────────────────────────────────────
pub const WM_TRAYICON:         u32 = WM_APP + 1;
pub const WM_PINREQ:           u32 = WM_APP + 2;
pub const WM_PINSTATUS:        u32 = WM_APP + 3;
pub const WM_QUEUEWINDOW:      u32 = WM_APP + 4;
pub const WM_PIN_RESETTIMER:   u32 = WM_APP + 100;
pub const WM_PIN_ASSIGNWND:    u32 = WM_APP + 101;
pub const WM_PIN_GETPINNEDWND: u32 = WM_APP + 102;

// ── Hotkey IDs ────────────────────────────────────────────────────────────────
pub const HOTID_ENTERPINMODE: i32 = 1;
pub const HOTID_TOGGLEPIN:    i32 = 2;

// ── Timer IDs ─────────────────────────────────────────────────────────────────
pub const TIMERID_AUTOPIN: usize = 1;

// ── Tray UID ──────────────────────────────────────────────────────────────────
pub const TRAY_UID: u32 = 1;

// ── Commands ──────────────────────────────────────────────────────────────────
pub const CM_NEWPIN:     usize = 100;
pub const CM_REMOVEPINS: usize = 101;
pub const CM_OPTIONS:    usize = 102;
pub const CM_ABOUT:      usize = 103;
pub const CM_CLOSE:      usize = 104;

// ── Per-pinned-window data tracked by PinWnd ──────────────────────────────────
pub struct PinData {
    pub topmost_wnd:  HWND,
    pub proxy_wnd:    HWND,
    pub proxy_mode:   bool,
    pub callback_wnd: HWND,
}

impl PinData {
    pub fn get_pin_owner(&self) -> HWND {
        if self.proxy_mode && !self.proxy_wnd.0.is_null() {
            self.proxy_wnd
        } else {
            self.topmost_wnd
        }
    }
}

// ── Application state ─────────────────────────────────────────────────────────
pub struct AppState {
    pub inst:        HINSTANCE,
    pub main_wnd:    HWND,
    pub layer_wnd:   HWND,
    pub about_dlg:   HWND,
    pub sm_icon:     HICON,
    pub sm_clr_icon: HICON,
    pub pin_shape:   PinShape,
    pub pins_used:   i32,
    pub pin_data:    HashMap<usize, PinData>,
    pub win_event_hook: usize,
    pub options:     crate::options::Options,
}

// SAFETY: single-threaded Win32 message loop
unsafe impl Send for AppState {}

thread_local! {
    pub static STATE: RefCell<Option<AppState>> = RefCell::new(None);
}

pub fn with_state<F, R>(f: F) -> R
where
    F: FnOnce(&mut AppState) -> R,
{
    STATE.with(|c| f(c.borrow_mut().as_mut().expect("AppState not init")))
}

pub fn try_with_state<F, R>(f: F) -> Option<R>
where
    F: FnOnce(&mut AppState) -> R,
{
    STATE.with(|c| c.borrow_mut().as_mut().map(f))
}
