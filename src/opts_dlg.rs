use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::{HBRUSH, COLOR_BTNFACE},
    UI::{Controls::*, WindowsAndMessaging::*},
};
use crate::app::{with_state, CM_OPTIONS};
use crate::options::to_wide;

thread_local! { static OPEN: std::cell::Cell<bool> = std::cell::Cell::new(false); }

pub unsafe fn show(parent: HWND) {
    if OPEN.with(|c| c.get()) { return; }
    OPEN.with(|c| c.set(true));
    let hi = with_state(|s| s.inst);
    let dlg = mk_dlg(parent, hi);
    if dlg.0.is_null() { OPEN.with(|c| c.set(false)); return; }
    fill(dlg);
    ShowWindow(dlg, SW_SHOW);
    SetForegroundWindow(dlg);
    let mut msg = MSG::default();
    loop {
        if GetMessageW(&mut msg, None, 0, 0).0 <= 0 { break; }
        if !IsDialogMessageW(dlg, &msg).as_bool() { TranslateMessage(&msg); DispatchMessageW(&msg); }
        if !IsWindow(dlg).as_bool() { break; }
    }
}

// Control IDs
const IDC_TAB: i32 = 100;
const IDC_PINCLR: i32 = 201; const IDC_POLL: i32 = 202;
const IDC_DBLCLK: i32 = 203; const IDC_STARTUP: i32 = 204;
const IDC_APON: i32 = 210;   const IDC_APDELAY: i32 = 211;
const IDC_HKON: i32 = 220;   const IDC_HKENTER: i32 = 221; const IDC_HKTOG: i32 = 222;
const IDC_OK: i32 = 1; const IDC_CANCEL: i32 = 2; const IDC_APPLY: i32 = 105;

unsafe fn mk_dlg(parent: HWND, hi: HINSTANCE) -> HWND {
    let cls = to_wide("DPOptDlg"); let title = to_wide("DeskPins Options");
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(dlg_proc), hInstance: hi,
        hbrBackground: HBRUSH((COLOR_BTNFACE.0+1) as *mut _),
        lpszClassName: PCWSTR(cls.as_ptr()), ..Default::default()
    };
    RegisterClassExW(&wc);
    let sw = GetSystemMetrics(SM_CXSCREEN); let sh = GetSystemMetrics(SM_CYSCREEN);
    CreateWindowExW(WS_EX_DLGMODALFRAME|WS_EX_WINDOWEDGE,
        PCWSTR(cls.as_ptr()), PCWSTR(title.as_ptr()),
        WS_CAPTION|WS_SYSMENU|WS_POPUP,
        (sw-370)/2, (sh-310)/2, 370, 310,
        parent, HMENU(std::ptr::null_mut()), hi, None,
    ).unwrap_or_default()
}

unsafe extern "system" fn dlg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => { build(hwnd); LRESULT(0) }
        WM_NOTIFY => {
            let nm = &*(lparam.0 as *const NMHDR);
            if nm.idFrom == IDC_TAB as usize && nm.code == TCN_SELCHANGE {
                let tab = GetDlgItem(hwnd, IDC_TAB).unwrap_or_default();
                let sel = SendMessageW(tab, TCM_GETCURSEL, WPARAM(0), LPARAM(0)).0 as i32;
                show_page(hwnd, sel);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            match (wparam.0 & 0xFFFF) as i32 {
                x if x == IDC_OK     => { apply(hwnd); OPEN.with(|c| c.set(false)); DestroyWindow(hwnd).ok(); }
                x if x == IDC_CANCEL => { OPEN.with(|c| c.set(false)); DestroyWindow(hwnd).ok(); }
                x if x == IDC_APPLY  => { apply(hwnd); }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => { OPEN.with(|c| c.set(false)); LRESULT(0) }
        WM_CLOSE   => { OPEN.with(|c| c.set(false)); DestroyWindow(hwnd).ok(); LRESULT(0) }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn build(hwnd: HWND) {
    let hi = with_state(|s| s.inst);
    // Tab
    let tab = mk(hwnd, hi, "SysTabControl32", "", IDC_TAB,
        5,5,355,230, WS_CHILD|WS_VISIBLE|WS_CLIPSIBLINGS);
    for (i,lbl) in ["Pins","Auto-Pin","Hotkeys"].iter().enumerate() {
        let w = to_wide(lbl);
        let mut tci = TCITEMW { mask:TCIF_TEXT, pszText:PWSTR(w.as_ptr() as *mut u16), ..Default::default() };
        SendMessageW(tab, TCM_INSERTITEMW, WPARAM(i), LPARAM(&mut tci as *mut _ as isize));
    }
    // Buttons
    mk(hwnd,hi,"BUTTON","OK",     IDC_OK,    240,272,65,24, WS_CHILD|WS_VISIBLE|WS_TABSTOP|WINDOW_STYLE(BS_DEFPUSHBUTTON as u32));
    mk(hwnd,hi,"BUTTON","Cancel", IDC_CANCEL,310,272,55,24, WS_CHILD|WS_VISIBLE|WS_TABSTOP|WINDOW_STYLE(BS_PUSHBUTTON as u32));
    mk(hwnd,hi,"BUTTON","Apply",  IDC_APPLY, 170,272,65,24, WS_CHILD|WS_VISIBLE|WS_TABSTOP|WINDOW_STYLE(BS_PUSHBUTTON as u32));
    // Page 0
    stat(hwnd,hi,"Pin colour (COLORREF hex):",20,45,210,16);  edit(hwnd,hi,IDC_PINCLR, 235,42,100,20);
    stat(hwnd,hi,"Poll rate ms (10-1000):",   20,75,150,16);  edit(hwnd,hi,IDC_POLL,   175,72, 70,20);
    chk(hwnd,hi,"Double-click tray to enter pin mode", IDC_DBLCLK,  20,105,280,18);
    chk(hwnd,hi,"Run on Windows startup",              IDC_STARTUP, 20,130,220,18);
    // Page 1
    chk(hwnd,hi,"Enable auto-pin",IDC_APON,20,45,200,18);
    stat(hwnd,hi,"Delay ms (100-9000):",20,75,150,16);  edit(hwnd,hi,IDC_APDELAY,175,72,80,20);
    stat(hwnd,hi,"Windows matching title/class rules are auto-pinned.",20,105,310,18);
    // Page 2
    chk(hwnd,hi,"Enable global hotkeys",IDC_HKON,20,45,200,18);
    stat(hwnd,hi,"Enter pin mode (VK decimal):",   20, 75,190,16); edit(hwnd,hi,IDC_HKENTER,215, 72,55,20);
    stat(hwnd,hi,"Toggle frontmost pin (VK dec.):",20,105,195,16); edit(hwnd,hi,IDC_HKTOG,  220,102,55,20);
    stat(hwnd,hi,"(0 = disabled)",20,130,130,16);
    show_page(hwnd, 0);
}

const PAGES: [&[i32];3] = [
    &[IDC_PINCLR,IDC_POLL,IDC_DBLCLK,IDC_STARTUP],
    &[IDC_APON,IDC_APDELAY],
    &[IDC_HKON,IDC_HKENTER,IDC_HKTOG],
];

unsafe fn show_page(hwnd: HWND, page: i32) {
    for (i,ids) in PAGES.iter().enumerate() {
        let vis = i as i32 == page;
        for &id in *ids {
            if let Ok(c) = GetDlgItem(hwnd, id) { ShowWindow(c, if vis {SW_SHOW} else {SW_HIDE}); }
        }
    }
}

unsafe fn fill(hwnd: HWND) {
    set_txt(hwnd, IDC_PINCLR,  &with_state(|s| format!("{:06X}", s.options.pin_clr)));
    set_txt(hwnd, IDC_POLL,    &with_state(|s| s.options.track_rate.to_string()));
    set_chk(hwnd, IDC_DBLCLK,   with_state(|s| s.options.dbl_clk_tray));
    set_chk(hwnd, IDC_STARTUP,  with_state(|s| s.options.run_on_startup));
    set_chk(hwnd, IDC_HKON,     with_state(|s| s.options.hotkeys_on));
    set_txt(hwnd, IDC_HKENTER, &with_state(|s| s.options.hot_enter_pin.vk.to_string()));
    set_txt(hwnd, IDC_HKTOG,   &with_state(|s| s.options.hot_toggle_pin.vk.to_string()));
    set_chk(hwnd, IDC_APON,     with_state(|s| s.options.autopin_on));
    set_txt(hwnd, IDC_APDELAY, &with_state(|s| s.options.autopin_delay.to_string()));
}

unsafe fn apply(hwnd: HWND) {
    let mw = with_state(|s| s.main_wnd);
    if let Some(v) = get_hex(hwnd,IDC_PINCLR)  { with_state(|s| s.options.pin_clr=v); }
    if let Some(v) = get_i32(hwnd,IDC_POLL)    { with_state(|s| s.options.track_rate=v.clamp(10,1000)); }
    let d=get_chk(hwnd,IDC_DBLCLK);  with_state(|s| s.options.dbl_clk_tray=d);
    let d=get_chk(hwnd,IDC_STARTUP); with_state(|s| s.options.run_on_startup=d);
    let d=get_chk(hwnd,IDC_HKON);    with_state(|s| s.options.hotkeys_on=d);
    if let Some(v) = get_u32(hwnd,IDC_HKENTER) { with_state(|s| s.options.hot_enter_pin.vk=v as u16); }
    if let Some(v) = get_u32(hwnd,IDC_HKTOG)   { with_state(|s| s.options.hot_toggle_pin.vk=v as u16); }
    let d=get_chk(hwnd,IDC_APON);    with_state(|s| s.options.autopin_on=d);
    if let Some(v) = get_i32(hwnd,IDC_APDELAY) { with_state(|s| s.options.autopin_delay=v.clamp(100,9000)); }
    if !mw.0.is_null() { PostMessageW(mw, WM_COMMAND, WPARAM(CM_OPTIONS+0x10000), LPARAM(0)).ok(); }
}

// Helpers
unsafe fn mk(p: HWND, hi: HINSTANCE, cls: &str, txt: &str, id: i32, x:i32,y:i32,w:i32,h:i32, sty: WINDOW_STYLE) -> HWND {
    let wc=to_wide(cls); let wt=to_wide(txt);
    CreateWindowExW(WINDOW_EX_STYLE::default(), PCWSTR(wc.as_ptr()), PCWSTR(wt.as_ptr()), sty,
        x,y,w,h, p, HMENU(id as isize as *mut _), hi, None).unwrap_or_default()
}
unsafe fn stat(p:HWND,hi:HINSTANCE,t:&str,x:i32,y:i32,w:i32,h:i32) {
    let wt=to_wide(t);
    CreateWindowExW(WINDOW_EX_STYLE::default(),w!("STATIC"),PCWSTR(wt.as_ptr()),
        WS_CHILD|WS_VISIBLE, x,y,w,h, p,HMENU(std::ptr::null_mut()),hi,None).ok(); }
unsafe fn edit(p:HWND,hi:HINSTANCE,id:i32,x:i32,y:i32,w:i32,h:i32) {
    CreateWindowExW(WS_EX_CLIENTEDGE,w!("EDIT"),w!(""),
        WS_CHILD|WS_VISIBLE|WS_TABSTOP|WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        x,y,w,h, p,HMENU(id as isize as *mut _),hi,None).ok(); }
unsafe fn chk(p:HWND,hi:HINSTANCE,t:&str,id:i32,x:i32,y:i32,w:i32,h:i32) {
    let wt=to_wide(t);
    CreateWindowExW(WINDOW_EX_STYLE::default(),w!("BUTTON"),PCWSTR(wt.as_ptr()),
        WS_CHILD|WS_VISIBLE|WS_TABSTOP|WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
        x,y,w,h, p,HMENU(id as isize as *mut _),hi,None).ok(); }
unsafe fn set_txt(hwnd:HWND,id:i32,s:&str) {
    if let Ok(c)=GetDlgItem(hwnd,id) { let w=to_wide(s); SetWindowTextW(c,PCWSTR(w.as_ptr())); } }
unsafe fn set_chk(hwnd:HWND,id:i32,v:bool) {
    if let Ok(c)=GetDlgItem(hwnd,id) { SendMessageW(c,BM_SETCHECK,
        WPARAM(if v {BST_CHECKED.0 as usize} else {BST_UNCHECKED.0 as usize}),LPARAM(0)); } }
unsafe fn get_str(hwnd:HWND,id:i32)->String {
    if let Ok(c)=GetDlgItem(hwnd,id) {
        let mut b=vec![0u16;64]; let n=GetWindowTextW(c,&mut b) as usize;
        return String::from_utf16_lossy(&b[..n]); } String::new() }
unsafe fn get_i32(hwnd:HWND,id:i32)->Option<i32> { get_str(hwnd,id).trim().parse().ok() }
unsafe fn get_u32(hwnd:HWND,id:i32)->Option<u32> { get_str(hwnd,id).trim().parse().ok() }
unsafe fn get_hex(hwnd:HWND,id:i32)->Option<u32> {
    let s=get_str(hwnd,id); let s=s.trim().trim_start_matches("0x").trim_start_matches("0X");
    u32::from_str_radix(s,16).ok() }
unsafe fn get_chk(hwnd:HWND,id:i32)->bool {
    if let Ok(c)=GetDlgItem(hwnd,id) {
        return SendMessageW(c,BM_GETCHECK,WPARAM(0),LPARAM(0)).0==BST_CHECKED.0 as isize; } false }
