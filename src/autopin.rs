// src/autopin.rs — Window creation monitoring for auto-pin

use windows::Win32::{
    Foundation::*,
    UI::{Accessibility::*, WindowsAndMessaging::*},
};

use crate::app::{with_state, WM_QUEUEWINDOW};

pub unsafe fn install(_notify_wnd: HWND) -> HWINEVENTHOOK {
    SetWinEventHook(
        EVENT_OBJECT_SHOW,
        EVENT_OBJECT_SHOW,
        None,
        Some(win_event_proc),
        0, 0,
        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
    )
}

pub unsafe fn uninstall(hook: HWINEVENTHOOK) {
    if !hook.0.is_null() { UnhookWinEvent(hook); }
}

unsafe extern "system" fn win_event_proc(
    _hook:         HWINEVENTHOOK,
    event:         u32,
    hwnd:          HWND,
    id_object:     i32,
    id_child:      i32,
    _event_thread: u32,
    _event_time:   u32,
) {
    if event != EVENT_OBJECT_SHOW || id_object != 0 || id_child != 0 { return; }
    if hwnd.0.is_null() { return; }

    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    if (style & WS_CHILD.0) != 0 { return; }
    if !IsWindowVisible(hwnd).as_bool() { return; }

    let notify = with_state(|s| s.main_wnd);
    if !notify.0.is_null() {
        PostMessageW(notify, WM_QUEUEWINDOW, WPARAM(hwnd.0 as usize), LPARAM(0)).ok();
    }
}

// ── PendingWindows queue ──────────────────────────────────────────────────────
use std::collections::VecDeque;

pub struct PendingWindows {
    queue: VecDeque<(HWND, std::time::Instant)>,
}

impl PendingWindows {
    pub fn new() -> Self { PendingWindows { queue: VecDeque::new() } }

    pub fn add(&mut self, hwnd: HWND) {
        if !self.queue.iter().any(|(w, _)| *w == hwnd) {
            self.queue.push_back((hwnd, std::time::Instant::now()));
        }
    }

    pub unsafe fn check(
        &mut self,
        main_wnd:  HWND,
        delay_ms:  i32,
        rules:     &[crate::options::AutoPinRule],
        track_rate: i32,
    ) {
        let now   = std::time::Instant::now();
        let delay = std::time::Duration::from_millis(delay_ms as u64);

        let mut ready = Vec::new();
        self.queue.retain(|(hwnd, t)| {
            if now.duration_since(*t) >= delay { ready.push(*hwnd); false } else { true }
        });

        for hwnd in ready {
            if !IsWindow(hwnd).as_bool() { continue; }
            if rules.iter().any(|r| r.matches(hwnd)) {
                crate::mainwnd::pin_window(main_wnd, hwnd, track_rate);
            }
        }
    }
}
