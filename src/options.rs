use windows::core::PCWSTR;
use windows::Win32::{
    Foundation::*,
    System::{LibraryLoader::GetModuleFileNameW, Registry::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

#[derive(Clone, Copy, PartialEq)]
pub struct HotKey { pub id: i32, pub vk: u16, pub mods: u32 }

impl HotKey {
    pub const fn new(id: i32) -> Self { HotKey { id, vk: 0, mods: 0 } }

    pub unsafe fn set(&self, wnd: HWND) -> bool {
        if self.vk == 0 { return true; }
        RegisterHotKey(wnd, self.id, HOT_KEY_MODIFIERS(self.mods), self.vk as u32).is_ok()
    }
    pub unsafe fn unset(&self, wnd: HWND) {
        if self.vk != 0 { UnregisterHotKey(wnd, self.id).ok(); }
    }
}

#[derive(Clone)]
pub struct AutoPinRule {
    pub descr: String, pub title: String, pub class: String, pub enabled: bool,
}
impl AutoPinRule {
    pub fn new() -> Self { AutoPinRule { descr:"New Rule".into(), title:String::new(), class:String::new(), enabled:true } }
    pub fn matches(&self, hwnd: HWND) -> bool {
        if !self.enabled { return false; }
        unsafe {
            let mut b = vec![0u16;256];
            let n = GetWindowTextW(hwnd, &mut b) as usize;
            let title = String::from_utf16_lossy(&b[..n]);
            let n2 = GetClassNameW(hwnd, &mut b) as usize;
            let class = String::from_utf16_lossy(&b[..n2]);
            wc_match_str(&self.title, &title) && wc_match_str(&self.class, &class)
        }
    }
}

fn wc_match_str(pat: &str, txt: &str) -> bool {
    if pat.is_empty() { return true; }
    let p: Vec<char> = pat.to_lowercase().chars().collect();
    let t: Vec<char> = txt.to_lowercase().chars().collect();
    wc_match(&p, &t)
}
fn wc_match(p: &[char], t: &[char]) -> bool {
    match (p.first(), t.first()) {
        (None, None) => true,
        (Some(&'*'), _) => (0..=t.len()).any(|i| wc_match(&p[1..], &t[i..])),
        (Some(&'?'), Some(_)) => wc_match(&p[1..], &t[1..]),
        (Some(pc), Some(tc)) if pc == tc => wc_match(&p[1..], &t[1..]),
        _ => false,
    }
}

pub struct Options {
    pub pin_clr: u32, pub track_rate: i32, pub dbl_clk_tray: bool, pub run_on_startup: bool,
    pub hotkeys_on: bool, pub hot_enter_pin: HotKey, pub hot_toggle_pin: HotKey,
    pub autopin_on: bool, pub autopin_rules: Vec<AutoPinRule>, pub autopin_delay: i32,
}
impl Default for Options {
    fn default() -> Self {
        Options {
            pin_clr: 0x0000FF, track_rate: 100, dbl_clk_tray: false, run_on_startup: false,
            hotkeys_on: false,
            hot_enter_pin: HotKey::new(crate::app::HOTID_ENTERPINMODE),
            hot_toggle_pin: HotKey::new(crate::app::HOTID_TOGGLEPIN),
            autopin_on: false, autopin_rules: Vec::new(), autopin_delay: 1000,
        }
    }
}

const REG_PATH: &str = "Software\\Elias Fotinis\\DeskPins";
const REG_PATH_RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

impl Options {
    pub fn load(&mut self) {
        unsafe {
            let path = to_wide(REG_PATH);
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(path.as_ptr()), 0, KEY_READ, &mut hkey).is_ok() {
                if let Some(v) = rget_u32(hkey,"PinClr")       { self.pin_clr    = v; }
                if let Some(v) = rget_u32(hkey,"PollRate")     { self.track_rate = v as i32; }
                if let Some(v) = rget_u32(hkey,"TrayDblClk")   { self.dbl_clk_tray = v != 0; }
                if let Some(v) = rget_u32(hkey,"HotkeysOn")    { self.hotkeys_on = v != 0; }
                if let Some(v) = rget_u32(hkey,"AutoPinOn")    { self.autopin_on = v != 0; }
                if let Some(v) = rget_u32(hkey,"AutoPinDelay") { self.autopin_delay = v as i32; }
                if let Some(v) = rget_u32(hkey,"HotNewPin")    { self.hot_enter_pin.vk=(v&0xFF)as u16; self.hot_enter_pin.mods=(v>>8)&0xFF; }
                if let Some(v) = rget_u32(hkey,"HotTogglePin") { self.hot_toggle_pin.vk=(v&0xFF)as u16; self.hot_toggle_pin.mods=(v>>8)&0xFF; }
                let cnt = rget_u32(hkey,"AutoPinCount").unwrap_or(0) as usize;
                for i in 0..cnt {
                    self.autopin_rules.push(AutoPinRule {
                        descr:   rget_str(hkey, &format!("AutoPinRule{}Descr",i)).unwrap_or_default(),
                        title:   rget_str(hkey, &format!("AutoPinRule{}Title",i)).unwrap_or_default(),
                        class:   rget_str(hkey, &format!("AutoPinRule{}Class",i)).unwrap_or_default(),
                        enabled: rget_u32(hkey, &format!("AutoPinRule{}En",   i)).unwrap_or(1) != 0,
                    });
                }
                RegCloseKey(hkey).ok();
            }
        }
    }
    pub fn save(&self) {
        unsafe {
            let path = to_wide(REG_PATH);
            let mut hkey = HKEY::default();
            
            if RegCreateKeyW(HKEY_CURRENT_USER, PCWSTR(path.as_ptr()), &mut hkey).is_ok() {
                rset_u32(hkey,"PinClr",       self.pin_clr);
                rset_u32(hkey,"PollRate",      self.track_rate as u32);
                rset_u32(hkey,"TrayDblClk",    self.dbl_clk_tray as u32);
                rset_u32(hkey,"HotkeysOn",     self.hotkeys_on as u32);
                rset_u32(hkey,"AutoPinOn",     self.autopin_on as u32);
                rset_u32(hkey,"AutoPinDelay",  self.autopin_delay as u32);
                rset_u32(hkey,"HotNewPin",     self.hot_enter_pin.vk as u32 | (self.hot_enter_pin.mods<<8));
                rset_u32(hkey,"HotTogglePin",  self.hot_toggle_pin.vk as u32 | (self.hot_toggle_pin.mods<<8));
                rset_u32(hkey,"AutoPinCount",  self.autopin_rules.len() as u32);
                for (i, r) in self.autopin_rules.iter().enumerate() {
                    rset_str(hkey, &format!("AutoPinRule{}Descr",i), &r.descr);
                    rset_str(hkey, &format!("AutoPinRule{}Title",i), &r.title);
                    rset_str(hkey, &format!("AutoPinRule{}Class",i), &r.class);
                    rset_u32(hkey, &format!("AutoPinRule{}En",   i), r.enabled as u32);
                }
                RegCloseKey(hkey).ok();
            }
            // run on startup
            let rp = to_wide(REG_PATH_RUN);
            let mut hr = HKEY::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(rp.as_ptr()), 0, KEY_WRITE, &mut hr).is_ok() {
                let name = to_wide("DeskPins");
                if self.run_on_startup {
                    let mut exe = vec![0u16; 512];
                    let n = GetModuleFileNameW(None, &mut exe) as usize;
                    RegSetValueExW(hr, PCWSTR(name.as_ptr()), 0, REG_SZ,
                        Some(std::slice::from_raw_parts(exe.as_ptr() as *const u8, n*2))).ok();
                } else {
                    RegDeleteValueW(hr, PCWSTR(name.as_ptr())).ok();
                }
                RegCloseKey(hr).ok();
            }
        }
    }
}

pub fn to_wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

unsafe fn rget_u32(hk: HKEY, name: &str) -> Option<u32> {
    let wn = to_wide(name); let mut v = 0u32; let mut sz = 4u32;
    let mut kind = REG_VALUE_TYPE::default();
    if RegQueryValueExW(hk, PCWSTR(wn.as_ptr()), None, Some(&mut kind),
        Some(&mut v as *mut u32 as *mut u8), Some(&mut sz)).is_ok() { Some(v) } else { None }
}
unsafe fn rset_u32(hk: HKEY, name: &str, v: u32) {
    let wn = to_wide(name);
    RegSetValueExW(hk, PCWSTR(wn.as_ptr()), 0, REG_DWORD,
        Some(std::slice::from_raw_parts(&v as *const u32 as *const u8, 4))).ok();
}
unsafe fn rget_str(hk: HKEY, name: &str) -> Option<String> {
    let wn = to_wide(name); let mut sz = 0u32;
    if RegQueryValueExW(hk, PCWSTR(wn.as_ptr()), None, None, None, Some(&mut sz)).is_err() { return None; }
    let mut buf = vec![0u8; sz as usize];
    let mut kind = REG_VALUE_TYPE::default();
    if RegQueryValueExW(hk, PCWSTR(wn.as_ptr()), None, Some(&mut kind), Some(buf.as_mut_ptr()), Some(&mut sz)).is_ok() {
        let wide = std::slice::from_raw_parts(buf.as_ptr() as *const u16, sz as usize/2);
        Some(String::from_utf16_lossy(&wide.iter().copied().take_while(|&c| c!=0).collect::<Vec<_>>()))
    } else { None }
}
unsafe fn rset_str(hk: HKEY, name: &str, val: &str) {
    let wn = to_wide(name); let wv = to_wide(val);
    RegSetValueExW(hk, PCWSTR(wn.as_ptr()), 0, REG_SZ,
        Some(std::slice::from_raw_parts(wv.as_ptr() as *const u8, wv.len()*2))).ok();
}
