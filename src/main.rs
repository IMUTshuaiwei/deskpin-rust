#![windows_subsystem = "windows"]
#![allow(non_snake_case, clippy::missing_safety_doc)]

pub mod app;
pub mod autopin;
pub mod layer_wnd;
pub mod mainwnd;
pub mod opts_dlg;
pub mod options;
pub mod pin_shape;
pub mod pin_wnd;
pub mod tray;

use windows::core::{w, PCWSTR};
use windows::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

use app::{AppState, STATE};
use options::{to_wide, Options};
use pin_shape::{make_pin_cursor, PinShape};

fn main() {
    unsafe {
        if let Err(e) = run() {
            let msg = to_wide(&format!("Fatal: {e}"));
            MessageBoxW(None, PCWSTR(msg.as_ptr()), w!("DeskPins"), MB_ICONERROR | MB_OK);
        }
    }
}

unsafe fn run() -> windows::core::Result<()> {
    let hinstance: HINSTANCE = GetModuleHandleW(None)?.into();

    // Single-instance
    let cls_wide = to_wide(mainwnd::CLASS_NAME);
    if let Ok(existing) = FindWindowW(PCWSTR(cls_wide.as_ptr()), PCWSTR::null()) {
        if !existing.0.is_null() {
            SetForegroundWindow(existing);
            return Ok(());
        }
    }

    let mut options = Options::default();
    options.load();

    let pin_cursor = make_pin_cursor();

    STATE.with(|cell| {
        *cell.borrow_mut() = Some(AppState {
            inst:           hinstance,
            main_wnd:       HWND(std::ptr::null_mut()),
            layer_wnd:      HWND(std::ptr::null_mut()),
            about_dlg:      HWND(std::ptr::null_mut()),
            sm_icon:        HICON(std::ptr::null_mut()),
            sm_clr_icon:    HICON(std::ptr::null_mut()),
            pin_shape:      PinShape::default(),
            pins_used:      0,
            pin_data:       std::collections::HashMap::new(),
            win_event_hook: 0,
            options,
        });
    });

    mainwnd::register_class(hinstance);
    layer_wnd::register_class(hinstance, pin_cursor);
    pin_wnd::register_class(
        hinstance,
        LoadCursorW(None, IDC_ARROW).unwrap_or_default().into(),
    );

    let hwnd = mainwnd::create(hinstance);
    if hwnd.0.is_null() {
        return Err(windows::core::Error::from_win32());
    }

    let mut msg = MSG::default();
    loop {
        let r = GetMessageW(&mut msg, None, 0, 0);
        if r.0 == 0 || r.0 == -1 { break; }
        let about = app::with_state(|s| s.about_dlg);
        if !about.0.is_null() && IsDialogMessageW(about, &msg).as_bool() {
            continue;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    app::with_state(|s| s.options.save());
    Ok(())
}
