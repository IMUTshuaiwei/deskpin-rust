use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};

pub struct PinShape {
    pub bmp: HBITMAP, pub rgn: HRGN, pub w: i32, pub h: i32,
}
impl Default for PinShape {
    fn default() -> Self { PinShape { bmp: HBITMAP(std::ptr::null_mut()), rgn: HRGN(std::ptr::null_mut()), w:1, h:1 } }
}
impl Drop for PinShape {
    fn drop(&mut self) {
        unsafe {
            if !self.bmp.0.is_null() { DeleteObject(self.bmp).ok(); }
            if !self.rgn.0.is_null() { DeleteObject(self.rgn).ok(); }
        }
    }
}

pub const PIN_W: i32 = 13;
pub const PIN_H: i32 = 21;

impl PinShape {
    pub unsafe fn init_shape(&mut self) {
        if !self.rgn.0.is_null() { DeleteObject(self.rgn).ok(); self.rgn = HRGN(std::ptr::null_mut()); }
        self.w = PIN_W; self.h = PIN_H;
        let mask = pin_mask();
        let combined = CreateRectRgn(0, 0, 0, 0);
        for row in 0..PIN_H {
            let mut start: Option<i32> = None;
            for col in 0..PIN_W {
                let op = mask[(row*PIN_W+col) as usize];
                match (op, start) {
                    (true, None) => start = Some(col),
                    (false, Some(s)) => {
                        let r = CreateRectRgn(s, row, col, row+1);
                        CombineRgn(combined, combined, r, RGN_OR);
                        DeleteObject(r).ok(); start = None;
                    }
                    _ => {}
                }
            }
            if let Some(s) = start {
                let r = CreateRectRgn(s, row, PIN_W, row+1);
                CombineRgn(combined, combined, r, RGN_OR);
                DeleteObject(r).ok();
            }
        }
        self.rgn = combined;
    }

    pub unsafe fn init_image(&mut self, pin_clr: u32) {
        if !self.bmp.0.is_null() { DeleteObject(self.bmp).ok(); self.bmp = HBITMAP(std::ptr::null_mut()); }
        let hdc_screen = GetDC(None);
        let hdc = CreateCompatibleDC(hdc_screen);
        let bmp = CreateCompatibleBitmap(hdc_screen, PIN_W, PIN_H);
        let old = SelectObject(hdc, bmp);
        draw_pin_gdi(hdc, pin_clr, PIN_W, PIN_H);
        SelectObject(hdc, old);
        DeleteDC(hdc); ReleaseDC(None, hdc_screen);
        self.bmp = bmp;
    }
}

fn pin_mask() -> Vec<bool> {
    let rows: &[(i32,i32)] = &[
        (3,9),(2,10),(1,11),(1,11),(1,11),(1,11),(2,10),(3,9),
        (5,7),(5,7),(5,7),(5,7),(5,7),(5,7),(5,7),(5,7),(5,7),(5,7),(5,7),(5,7),(6,6),
    ];
    let mut m = vec![false; (PIN_W*PIN_H) as usize];
    for (row, &(s,e)) in rows.iter().enumerate() {
        for col in s..=e { if col < PIN_W { m[row*PIN_W as usize+col as usize]=true; } }
    }
    m
}

unsafe fn draw_pin_gdi(hdc: HDC, pin_clr: u32, w: i32, h: i32) {
    let r=(pin_clr&0xFF)as u8; let g=((pin_clr>>8)&0xFF)as u8; let b=((pin_clr>>16)&0xFF)as u8;
    let light = cr(r.saturating_add(80), g.saturating_add(80), b.saturating_add(80));
    let mid   = cr(r, g, b);
    let dark  = cr(r.saturating_sub(60), g.saturating_sub(60), b.saturating_sub(60));
    // background = magenta (transparent colour)
    let bg = CreateSolidBrush(COLORREF(0x00FF00FF));
    let rc = RECT{left:0,top:0,right:w,bottom:h};
    FillRect(hdc, &rc, bg); DeleteObject(bg).ok();
    // head
    let hb = CreateSolidBrush(mid);
    let hr = RECT{left:1,top:0,right:w-1,bottom:8}; FillRect(hdc, &hr, hb); DeleteObject(hb).ok();
    let hlb = CreateSolidBrush(light);
    let hl = RECT{left:2,top:1,right:w/2,bottom:4}; FillRect(hdc, &hl, hlb); DeleteObject(hlb).ok();
    let shb = CreateSolidBrush(dark);
    let sh = RECT{left:w/2,top:4,right:w-2,bottom:7}; FillRect(hdc, &sh, shb); DeleteObject(shb).ok();
    // shaft
    let sb = CreateSolidBrush(dark);
    let sr = RECT{left:5,top:8,right:8,bottom:h}; FillRect(hdc, &sr, sb); DeleteObject(sb).ok();
}

fn cr(r:u8,g:u8,b:u8)->COLORREF { COLORREF((r as u32)|((g as u32)<<8)|((b as u32)<<16)) }

unsafe fn draw_pin_icon_gdi(hdc: HDC, pin_clr: u32, w: i32, h: i32, active: bool) {
    let bg = if active { COLORREF(0x0000CC) } else { COLORREF(0x005020) };
    let brbg = CreateSolidBrush(bg);
    let rc = RECT{left:0,top:0,right:w,bottom:h};
    FillRect(hdc, &rc, brbg); DeleteObject(brbg).ok();
    let r=(pin_clr&0xFF)as u8; let g=((pin_clr>>8)&0xFF)as u8; let b=((pin_clr>>16)&0xFF)as u8;
    let head_clr = cr(r.saturating_add(60), g.saturating_add(60), b.saturating_add(60));
    let hb = CreateSolidBrush(head_clr);
    let hx=(w/6) as i32; let hy=0i32; let hw=w-2*hx; let hh=(h*8/PIN_H).max(4);
    let hr=RECT{left:hx,top:hy,right:hx+hw,bottom:hy+hh}; FillRect(hdc,&hr,hb); DeleteObject(hb).ok();
    let sb = CreateSolidBrush(cr(r,g,b));
    let sx=w*5/PIN_W; let sy=h*8/PIN_H; let sw=(w*3/PIN_W).max(2);
    let sr=RECT{left:sx,top:sy,right:sx+sw,bottom:h}; FillRect(hdc,&sr,sb); DeleteObject(sb).ok();
}

pub unsafe fn make_tray_icon(pin_clr: u32, active: bool) -> HICON {
    let size = GetSystemMetrics(SM_CXSMICON).max(16);
    let hdc_screen = GetDC(None);
    let hdc = CreateCompatibleDC(hdc_screen);
    let hbm = CreateCompatibleBitmap(hdc_screen, size, size);
    let old = SelectObject(hdc, hbm);
    draw_pin_icon_gdi(hdc, pin_clr, size, size, active);
    let hbm_mask = CreateBitmap(size, size, 1, 1, None);
    { let hm=CreateCompatibleDC(None); let om=SelectObject(hm,hbm_mask);
      let br=CreateSolidBrush(COLORREF(0)); let rc=RECT{left:0,top:0,right:size,bottom:size};
      FillRect(hm,&rc,br); DeleteObject(br).ok(); SelectObject(hm,om); DeleteDC(hm); }
    SelectObject(hdc, old); DeleteDC(hdc); ReleaseDC(None, hdc_screen);
    let ii = ICONINFO { fIcon:BOOL(1), xHotspot:(size/2)as u32, yHotspot:(size/2)as u32,
        hbmMask:hbm_mask, hbmColor:hbm };
    let icon = CreateIconIndirect(&ii).unwrap_or_default();
    DeleteObject(hbm).ok(); DeleteObject(hbm_mask).ok();
    icon
}

pub unsafe fn make_pin_cursor() -> HCURSOR {
    let size = 32i32;
    let hdc_screen = GetDC(None);
    let hdc = CreateCompatibleDC(hdc_screen);
    let hbm = CreateCompatibleBitmap(hdc_screen, size, size);
    let old = SelectObject(hdc, hbm);
    let hbr_w = CreateSolidBrush(COLORREF(0x00FFFFFF));
    let rc = RECT{left:0,top:0,right:size,bottom:size};
    FillRect(hdc,&rc,hbr_w); DeleteObject(hbr_w).ok();
    let pen = CreatePen(PS_SOLID, 3, COLORREF(0x00000088));
    let thin = CreatePen(PS_SOLID, 2, COLORREF(0x00000088));
    let brsh = CreateSolidBrush(COLORREF(0x00000088));
    let op = SelectObject(hdc, pen); let ob = SelectObject(hdc, brsh);
    Ellipse(hdc, size/2-2, 2, size-2, size/3+2);
    SelectObject(hdc, thin);
    MoveToEx(hdc, size/2, size/3+1, None); LineTo(hdc, size/2-10, size-3);
    MoveToEx(hdc, size/2-7, size/6, None); LineTo(hdc, size-3, size/6);
    SelectObject(hdc, op); SelectObject(hdc, ob);
    DeleteObject(pen).ok(); DeleteObject(thin).ok(); DeleteObject(brsh).ok();
    let hbm_mask = CreateBitmap(size, size, 1, 1, None);
    { let hm=CreateCompatibleDC(None); let om=SelectObject(hm,hbm_mask);
      BitBlt(hm,0,0,size,size,hdc,0,0,SRCCOPY).ok();
      SelectObject(hm,om); DeleteDC(hm); }
    SelectObject(hdc, old); DeleteDC(hdc); ReleaseDC(None, hdc_screen);
    let ii = ICONINFO { fIcon:BOOL(0), xHotspot:(size/2-10)as u32, yHotspot:(size-3)as u32,
        hbmMask:hbm_mask, hbmColor:hbm };
    let hcur = CreateIconIndirect(&ii).unwrap_or_default();
    DeleteObject(hbm).ok(); DeleteObject(hbm_mask).ok();
    HCURSOR(hcur.0)
}
