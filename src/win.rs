//! Native Win64 host. Only the window procedure knows about Win32; no web view,
//! local HTTP server, terminal, installation, update query or runtime download.
use crate::{
    client::{Act, App, Brain},
    session::{DayTime, Profile},
    sound,
    ui::View,
};
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    mem,
    ptr::{null, null_mut},
    time::Instant,
};
type Handle = isize;
type Word = usize;
type Param = isize;
type Wide = *const u16;
type WndProc = unsafe extern "system" fn(Handle, u32, Word, Param) -> Param;
#[repr(C)]
struct Class {
    style: u32,
    proc: WndProc,
    class_bytes: i32,
    extra_bytes: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu: Wide,
    name: Wide,
}
#[repr(C)]
struct Msg {
    hwnd: Handle,
    msg: u32,
    w: Word,
    l: Param,
    time: u32,
    pt: [i32; 2],
    private: u32,
}
#[repr(C)]
struct Paint {
    dc: Handle,
    erase: i32,
    rect: [i32; 4],
    restore: i32,
    update: i32,
    reserved: [u8; 32],
}
#[repr(C)]
struct Bitmap {
    size: u32,
    w: i32,
    h: i32,
    planes: u16,
    bpp: u16,
    compression: u32,
    image_size: u32,
    hppm: i32,
    vppm: i32,
    colors: u32,
    important: u32,
    rgb: u32,
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: Wide) -> Handle;
    fn GetLocalTime(time: *mut u16);
    fn CreateMutexW(attrs: *const c_void, owner: i32, name: Wide) -> Handle;
    fn GetLastError() -> u32;
    fn CloseHandle(h: Handle) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(c: *const Class) -> u16;
    fn CreateWindowExW(
        ex: u32,
        class: Wide,
        title: Wide,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Handle,
        menu: Handle,
        i: Handle,
        param: *mut c_void,
    ) -> Handle;
    fn FindWindowW(class: Wide, title: Wide) -> Handle;
    fn SetForegroundWindow(h: Handle) -> i32;
    fn SetWindowLongPtrW(h: Handle, index: i32, v: Param) -> Param;
    fn GetWindowLongPtrW(h: Handle, index: i32) -> Param;
    fn SetWindowPos(
        h: Handle,
        after: Handle,
        x: i32,
        y: i32,
        w: i32,
        height: i32,
        flags: u32,
    ) -> i32;
    fn DefWindowProcW(h: Handle, m: u32, w: Word, l: Param) -> Param;
    fn BeginPaint(h: Handle, p: *mut Paint) -> Handle;
    fn EndPaint(h: Handle, p: *const Paint) -> i32;
    fn InvalidateRect(h: Handle, rect: *const i32, erase: i32) -> i32;
    fn UpdateWindow(h: Handle) -> i32;
    fn GetClientRect(h: Handle, rect: *mut i32) -> i32;
    fn ShowWindow(h: Handle, op: i32) -> i32;
    fn IsZoomed(h: Handle) -> i32;
    fn IsIconic(h: Handle) -> i32;
    fn DestroyWindow(h: Handle) -> i32;
    fn PostQuitMessage(code: i32);
    fn PostMessageW(h: Handle, m: u32, w: Word, l: Param) -> i32;
    fn GetMessageW(buf: *mut Msg, h: Handle, lo: u32, hi: u32) -> i32;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DispatchMessageW(m: *const Msg) -> Param;
    fn SetCapture(h: Handle) -> Handle;
    fn ReleaseCapture() -> i32;
    fn SetTimer(h: Handle, id: Word, delay: u32, proc: Param) -> Word;
    fn KillTimer(h: Handle, id: Word) -> i32;
    fn GetSystemMetrics(i: i32) -> i32;
    fn LoadCursorW(module: Handle, id: Wide) -> Handle;
    fn SetCursor(cursor: Handle) -> Handle;
    fn LoadIconW(module: Handle, id: Wide) -> Handle;
    fn MessageBoxW(h: Handle, message: Wide, title: Wide, flags: u32) -> i32;
    fn MonitorFromWindow(h: Handle, flags: u32) -> Handle;
    fn GetMonitorInfoW(monitor: Handle, info: *mut i32) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn StretchDIBits(
        dc: Handle,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        sx: i32,
        sy: i32,
        sw: i32,
        sh: i32,
        src: *const u8,
        bitmap: *const Bitmap,
        usage: u32,
        rop: u32,
    ) -> i32;
    fn PatBlt(dc: Handle, x: i32, y: i32, w: i32, h: i32, rop: u32) -> i32;
}
#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(data: *const u8, module: Handle, flags: u32) -> i32;
}
const POPUP: u32 = 0x80000000;
const NORMAL: u32 = 0x00cf0000;
const REDRAW: u32 = 0x8001;
const DEACTIVATE: u32 = 0x8002;
const CLOSE: u32 = 0x8003;
const CANCEL: u32 = 0x8004;
const WINSTYLE: i32 = -16;
const TIMER: usize = 101;
thread_local! {
  static IMAGE:RefCell<Option<View>>=const{RefCell::new(None)};
  static POINTER:Cell<bool>=const{Cell::new(false)};
}
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
unsafe fn time() -> DayTime {
    let mut v = [0u16; 8];
    GetLocalTime(v.as_mut_ptr());
    DayTime {
        date: v[0] as u32 * 10000 + v[1] as u32 * 100 + v[3] as u32,
        ms: ((v[4] as u64 * 60 + v[5] as u64) * 60 + v[6] as u64) * 1000 + v[7] as u64,
    }
}
unsafe fn viewport(h: Handle) -> [i32; 6] {
    let mut r = [0i32; 4];
    GetClientRect(h, r.as_mut_ptr());
    let (cw, ch) = (r[2].max(1), r[3].max(1));
    let (vw, vh) = if cw * 9 > ch * 16 {
        (ch * 16 / 9, ch)
    } else {
        (cw, cw * 9 / 16)
    };
    [(cw - vw) / 2, (ch - vh) / 2, vw.max(1), vh.max(1), cw, ch]
}
unsafe fn place(h: Handle, windowed: bool) {
    if IsZoomed(h) != 0 {
        ShowWindow(h, 9);
    }
    let mut v = [0i32; 10];
    v[0] = 40;
    if GetMonitorInfoW(MonitorFromWindow(h, 2), v.as_mut_ptr()) == 0 {
        v[3] = GetSystemMetrics(0);
        v[4] = GetSystemMetrics(1);
        v[7] = v[3];
        v[8] = v[4];
    }
    let i = if windowed { 5 } else { 1 };
    let (cw, ch) = (v[i + 2] - v[i], v[i + 3] - v[i + 1]);
    let (width, height) = if windowed {
        let ww = (cw * 9 / 10).min((ch * 9 / 10 - 43) * 16 / 9).max(640);
        (ww, ww * 9 / 16 + 38)
    } else {
        (cw, ch)
    };
    let style = if windowed { NORMAL } else { POPUP };
    SetWindowLongPtrW(
        h,
        WINSTYLE,
        (style | (GetWindowLongPtrW(h, WINSTYLE) as u32 & 0x10000000)) as i32 as isize,
    );
    SetWindowPos(
        h,
        0,
        v[i] + (cw - width) / 2,
        v[i + 1] + (ch - height) / 2,
        width,
        height,
        0x0024,
    );
}
unsafe fn blit(h: Handle) {
    let mut p: Paint = mem::zeroed();
    let dc = BeginPaint(h, &mut p);
    let [x, y, w, hg, cw, ch] = viewport(h);
    if x > 0 || y > 0 || x + w != cw || y + hg != ch {
        for region in [
            [0, 0, cw, y],
            [0, y + hg, cw, ch - y - hg],
            [0, y, x, hg],
            [x + w, y, cw - x - w, hg],
        ] {
            if region[2] > 0 && region[3] > 0 {
                PatBlt(dc, region[0], region[1], region[2], region[3], 0x42);
            }
        }
    }
    IMAGE.with(|state| {
        if let Some(v) = state.borrow().as_ref() {
            let bmp = &v.draw.pix;
            let width = bmp.width() as i32;
            let height = bmp.height() as i32;
            let mut info: Bitmap = mem::zeroed();
            info.size = 40;
            info.planes = 1;
            info.bpp = 32;
            info.w = width;
            info.h = -height;
            StretchDIBits(
                dc,
                x,
                y,
                w,
                hg,
                0,
                0,
                width,
                height,
                bmp.data().as_ptr(),
                &info,
                0,
                0xcc0020,
            );
        }
    });
    EndPaint(h, &p);
}
unsafe fn paint(h: Handle, game: &mut App) {
    if IsIconic(h) != 0 {
        return;
    }
    let [_, _, width, height, _, _] = viewport(h);
    if width < 16 || height < 9 {
        return;
    }
    let (width, height) = (width.min(7680) as u32, height.min(4320) as u32);
    IMAGE.with(|state| {
        let mut slot = state.borrow_mut();
        let resize = slot.as_ref().map_or(true, |v| {
            v.draw.pix.width() != width || v.draw.pix.height() != height
        });
        if resize {
            *slot = None;
            *slot = Some(View::new(width, height, game.playing))
        }
        slot.as_mut().unwrap().frame(game);
    });
    InvalidateRect(h, null(), 0);
    UpdateWindow(h);
}
unsafe fn cursor() {
    let id = if POINTER.get() { 32649 } else { 32512 };
    SetCursor(LoadCursorW(0, id as Wide));
}
// Dispatch synchronous Win32 messages without mutating the live game recursively.
unsafe extern "system" fn proc(h: Handle, m: u32, w: Word, l: Param) -> Param {
    match m {
        0x0002 => PostQuitMessage(0),
        0x0005 => {
            PostMessageW(h, if w == 1 { DEACTIVATE } else { REDRAW }, 0, 0);
        }
        0x000f => blit(h),
        0x0010 => {
            PostMessageW(h, CLOSE, 0, 0);
        }
        0x0014 => return 1,
        0x001c if w == 0 => {
            PostMessageW(h, DEACTIVATE, 0, 0);
        }
        0x001f => {
            PostMessageW(h, CANCEL, 0, 0);
        }
        0x0020 if (l as u32 & 0xffff) == 1 => {
            cursor();
            return 1;
        }
        0x0024 if l != 0 => {
            let r = l as *mut i32;
            *r.add(6) = 820;
            *r.add(7) = 498;
        }
        0x02e0 if l != 0 => {
            let r = l as *const i32;
            if GetWindowLongPtrW(h, WINSTYLE) as u32 & POPUP != 0 {
                place(h, false)
            } else {
                SetWindowPos(
                    h,
                    0,
                    *r,
                    *r.add(1),
                    *r.add(2) - *r,
                    *r.add(3) - *r.add(1),
                    0x0014,
                );
            }
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}
fn profile() -> Profile {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    Profile::load(base.join("XianTingGuanDan").join("save.json"))
}
pub fn run() {
    unsafe { main_loop() }
}
unsafe fn main_loop() {
    let tag = w("XianTingGuanDan.Offline");
    let lock = CreateMutexW(null(), 0, tag.as_ptr());
    if lock != 0 && GetLastError() == 183 {
        let old = FindWindowW(tag.as_ptr(), null());
        if old != 0 {
            if IsIconic(old) != 0 {
                ShowWindow(old, 9);
            }
            SetForegroundWindow(old);
        }
        CloseHandle(lock);
        return;
    }
    let title = w("闲庭掼蛋");
    let instance = GetModuleHandleW(null());
    let c = Class {
        style: 3,
        proc,
        class_bytes: 0,
        extra_bytes: 0,
        instance,
        icon: LoadIconW(instance, 101 as Wide),
        cursor: LoadCursorW(0, 32512 as Wide),
        background: 0,
        menu: null(),
        name: tag.as_ptr(),
    };
    if RegisterClassW(&c) == 0 {
        MessageBoxW(0, w("未能创建游戏窗口").as_ptr(), title.as_ptr(), 16);
        return;
    }
    let mut a = App::new(profile());
    a.tick(0, time(), None);
    let window = CreateWindowExW(
        0,
        tag.as_ptr(),
        title.as_ptr(),
        if a.profile.windowed { NORMAL } else { POPUP },
        0,
        0,
        960,
        540,
        0,
        0,
        instance,
        null_mut(),
    );
    if window == 0 {
        MessageBoxW(0, w("无法打开游戏窗口").as_ptr(), title.as_ptr(), 16);
        return;
    }
    let brain = Brain::spawn();
    place(window, a.profile.windowed);
    paint(window, &mut a);
    ShowWindow(window, 5);
    UpdateWindow(window);
    let mut last = Instant::now();
    let mut interval = 1000u32;
    SetTimer(window, TIMER, interval, 0);
    let mut m: Msg = mem::zeroed();
    while GetMessageW(&mut m, 0, 0, 0) > 0 {
        let now = Instant::now();
        let ms = now.duration_since(last).as_millis() as u64;
        last += std::time::Duration::from_millis(ms);
        if ms > 10000 && a.active() {
            a.deactivate()
        }
        a.tick(ms, time(), Some(&brain));
        let windowed = a.profile.windowed;
        match m.msg {
            REDRAW => a.dirty = true,
            DEACTIVATE => a.deactivate(),
            CANCEL => a.cancel_pointer(),
            CLOSE => a.exit = true,
            0x0113 => {}
            0x0100 => {
                if m.l & (1 << 30) == 0 || m.w == 37 || m.w == 39 {
                    a.key(m.w)
                }
            }
            0x0200 | 0x0201 | 0x0202 | 0x0205 => {
                let [x, y, mw, mh, _, _] = viewport(window);
                let px = ((m.l as i16) as i32 - x) as f32 * 1920. / mw as f32;
                let py = (((m.l >> 16) as i16) as i32 - y) as f32 * 1080. / mh as f32;
                match m.msg {
                    0x0201 => {
                        SetCapture(window);
                        a.pointer_down(px, py)
                    }
                    0x0202 => {
                        a.pointer_up(px, py);
                        ReleaseCapture();
                    }
                    0x0205 => {
                        if a.active() {
                            a.cancel_pointer();
                            a.act(Act::Clear)
                        }
                    }
                    _ => a.pointer_move(px, py),
                }
                POINTER.set(a.hover.is_some());
                cursor()
            }
            _ => {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        if a.exit {
            break;
        }
        if windowed != a.profile.windowed {
            place(window, a.profile.windowed);
            a.dirty = true
        }
        if let Some(cue) = a.cue.take() {
            if a.profile.sound {
                PlaySoundW(sound::bytes(cue).as_ptr(), 0, 0x0007);
            } else {
                PlaySoundW(null(), 0, 0);
            }
        }
        if a.dirty {
            paint(window, &mut a)
        }
        let next = if !a.playing || a.modal.is_some() {
            1000
        } else if a.busy() {
            16
        } else if !a.my_turn() {
            50
        } else {
            92
        };
        if interval != next {
            interval = next;
            SetTimer(window, TIMER, next, 0);
        }
    }
    KillTimer(window, TIMER);
    a.save_now();
    DestroyWindow(window);
    if lock != 0 {
        CloseHandle(lock);
    }
}

// Keep our SDK-independent Win64 layouts in sync with the platform ABI.
const _: () = {
    assert!(mem::size_of::<Class>() == 72);
    assert!(mem::size_of::<Msg>() == 48);
    assert!(mem::size_of::<Paint>() == 72);
    assert!(mem::size_of::<Bitmap>() == 44);
};
