use windows::Win32::{
    Foundation::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};
use crate::app::TRAY_UID;

pub unsafe fn add(hwnd: HWND, hicon: HICON, tip: &str, callback_msg: u32) {
    let mut nid = mk(hwnd);
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.hIcon = hicon; nid.uCallbackMessage = callback_msg;
    wtip(&mut nid.szTip, tip);
    Shell_NotifyIconW(NIM_ADD, &nid).ok();
}
pub unsafe fn remove(hwnd: HWND) { Shell_NotifyIconW(NIM_DELETE, &mk(hwnd)).ok(); }
pub unsafe fn set_tip(hwnd: HWND, tip: &str) {
    let mut nid = mk(hwnd); nid.uFlags = NIF_TIP; wtip(&mut nid.szTip, tip);
    Shell_NotifyIconW(NIM_MODIFY, &nid).ok();
}
pub unsafe fn set_icon(hwnd: HWND, hicon: HICON) {
    let mut nid = mk(hwnd); nid.uFlags = NIF_ICON; nid.hIcon = hicon;
    Shell_NotifyIconW(NIM_MODIFY, &nid).ok();
}
fn mk(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: TRAY_UID, ..Default::default() }
}
fn wtip(buf: &mut [u16;128], s: &str) {
    let w: Vec<u16> = s.encode_utf16().collect();
    let n = w.len().min(127);
    buf[..n].copy_from_slice(&w[..n]); buf[n] = 0;
}
