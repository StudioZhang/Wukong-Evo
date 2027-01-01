//! 屏幕底部胶囊提示（OSD）：切换 DPI、回报率或配置档时短暂显示。
//! 独立消息线程 + 分层窗口，按像素 Alpha 抗锯齿绘制，滑入保持淡出。

use crate::hid::{PushKind, PushState};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW,
    GetDC, GetMonitorInfoW, GetTextExtentPoint32W, MonitorFromPoint, ReleaseDC, SelectObject,
    SetBkMode, SetTextColor, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, DIB_RGB_COLORS, HDC,
    HFONT, HGDIOBJ,
};
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    GetSystemMetrics, KillTimer, PostMessageW, PostQuitMessage, RegisterClassExW, SetTimer,
    SetWindowPos, ShowWindow, TranslateMessage, UpdateLayeredWindow, MSG, WNDCLASSEXW,
};

const WM_DESTROY: u32 = 0x0002;
const WM_TIMER: u32 = 0x0113;
const WM_APP_SHOW: u32 = 0x8001;
const WM_APP_QUIT: u32 = 0x8002;
const TIMER_ID: usize = 1;

const IN_MS: f64 = 300.0;
const HOLD_MS: f64 = 1450.0;
const OUT_MS: f64 = 300.0;
const SLIDE_PX: f64 = 20.0;
const MAX_ALPHA: f64 = 240.0;

struct Pending {
    main: String,
    sub: String,
    stamp: u64,
}

struct Shared {
    hwnd: AtomicIsize,
    pending: Mutex<Pending>,
    started: AtomicBool,
}

fn shared() -> &'static Shared {
    static SHARED: OnceLock<Shared> = OnceLock::new();
    SHARED.get_or_init(|| Shared {
        hwnd: AtomicIsize::new(0),
        pending: Mutex::new(Pending { main: String::new(), sub: String::new(), stamp: 0 }),
        started: AtomicBool::new(false),
    })
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn start() {
    let s = shared();
    if s.started.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("WukongEvo.Osd".into())
        .spawn(|| {
            osd_thread();
        });
}

fn post_show() {
    let h = shared().hwnd.load(Ordering::Acquire);
    if h != 0 {
        unsafe {
            PostMessageW(h as HWND, WM_APP_SHOW, 0, 0);
        }
    }
}

pub fn show(main: &str, sub: &str) {
    if main.trim().is_empty() {
        return;
    }
    if !crate::settings::read().osd_enabled {
        return;
    }
    {
        let mut p = shared().pending.lock().unwrap_or_else(|e| e.into_inner());
        p.main = main.to_string();
        p.sub = sub.to_string();
        p.stamp = now_ms();
    }
    post_show();
}

pub fn show_dpi(dpi: i32, rate: i32) {
    let sub = if rate > 0 { format!("回报率 {} Hz", rate) } else { String::new() };
    show(&format!("{} DPI", dpi), &sub);
}

pub fn show_rate(rate: i32) {
    show(&format!("{} Hz", rate), "回报率");
}

pub fn show_profile(number: i32, sub: &str) {
    show(&format!("配置档 {}", number), sub);
}

// ---------- 设备上报联动 ----------
struct Tracker {
    last_level: i32,
    last_gear: i32,
    busy: bool,
}

fn tracker() -> &'static Mutex<Tracker> {
    static T: OnceLock<Mutex<Tracker>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(Tracker { last_level: -1, last_gear: -1, busy: false }))
}

pub fn reset_device() {
    let mut t = tracker().lock().unwrap_or_else(|e| e.into_inner());
    t.last_level = -1;
    t.last_gear = -1;
}

pub fn prime_device() {
    reset_device();
    let dev = crate::hid::current_device();
    let Some(dev) = dev else { return };
    let _ = std::thread::Builder::new().name("WukongEvo.OsdPrime".into()).spawn(move || {
        if let Some(st) = dev.get_status() {
            let mut t = tracker().lock().unwrap_or_else(|e| e.into_inner());
            if t.last_level < 0 && t.last_gear < 0 {
                t.last_level = st.current_dpi_level;
                t.last_gear = st.current_polling_gear;
            }
        }
    });
}

pub fn on_device_push(push: PushState) {
    if push.kind == PushKind::Profile {
        if let Some(p) = push.profile {
            if p >= 0 {
                show_profile(p + 1, "已切换配置档");
            }
        }
        return;
    }
    if push.dpi_level.is_none() && push.polling_gear.is_none() {
        return;
    }
    {
        let mut t = tracker().lock().unwrap_or_else(|e| e.into_inner());
        if t.busy {
            return;
        }
        t.busy = true;
    }
    let _ = std::thread::Builder::new().name("WukongEvo.OsdPush".into()).spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(70));
        let dev = crate::hid::current_device();
        if let Some(dev) = dev {
            if crate::hid::is_connected() {
                if let Some(st) = dev.get_status() {
                    let (prev_level, prev_gear) = {
                        let mut t = tracker().lock().unwrap_or_else(|e| e.into_inner());
                        let p = (t.last_level, t.last_gear);
                        t.last_level = st.current_dpi_level;
                        t.last_gear = st.current_polling_gear;
                        p
                    };
                    let rate = st.current_polling_rate();
                    let dpi_changed = prev_level >= 0 && st.current_dpi_level != prev_level;
                    let gear_changed = prev_gear >= 0 && st.current_polling_gear != prev_gear;
                    let first_seen = prev_level < 0 && prev_gear < 0;
                    if dpi_changed || (first_seen && push.dpi_level.is_some() && st.current_dpi() > 0) {
                        if st.current_dpi() > 0 {
                            show_dpi(st.current_dpi(), rate);
                        }
                    } else if gear_changed || (first_seen && push.polling_gear.is_some()) {
                        show_rate(rate);
                    }
                }
            }
        }
        let mut t = tracker().lock().unwrap_or_else(|e| e.into_inner());
        t.busy = false;
    });
}

// ---------- OSD 状态 ----------
struct OsdState {
    hwnd: HWND,
    mem_dc: HDC,
    dib: isize,
    old_bitmap: isize,
    bits: *mut u32,
    w: i32,
    h: i32,
    raw: Vec<u32>,
    cov: Vec<f32>,
    shadow: Vec<f32>,
    phase: i32,
    show_start: Instant,
    out_start: Instant,
    scale: f64,
    last_alpha: i32,
    last_offset: i32,
    shown_stamp: u64,
    main: String,
    sub: String,
}

thread_local! {
    static STATE: RefCell<Option<OsdState>> = const { RefCell::new(None) };
}

fn ease_out_cubic(t: f64) -> f64 {
    1.0 - (1.0 - t).powi(3)
}
fn ease_in_cubic(t: f64) -> f64 {
    t * t * t
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            if wparam == TIMER_ID {
                tick();
            }
            0
        }
        WM_APP_SHOW => {
            apply_pending();
            0
        }
        WM_APP_QUIT => {
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_DESTROY => {
            unsafe {
                KillTimer(hwnd, TIMER_ID);
                ShowWindow(hwnd, 0);
                PostQuitMessage(0);
            }
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    cleanup_dib(st);
                }
            });
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn osd_thread() {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let class_name = crate::win32::wide("WukongEvoOsd");
        let title = crate::win32::wide("WukongEvo OSD");
        let hinst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        let mut wc: WNDCLASSEXW = std::mem::zeroed();
        wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        wc.lpfnWndProc = Some(wnd_proc);
        wc.hInstance = hinst;
        wc.lpszClassName = class_name.as_ptr();
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            0x00080000 | 0x00000020 | 0x00000008 | 0x00000080 | 0x08000000,
            class_name.as_ptr(),
            title.as_ptr(),
            0x80000000,
            0,
            0,
            10,
            10,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }
        shared().hwnd.store(hwnd as isize, Ordering::Release);
        STATE.with(|s| {
            *s.borrow_mut() = Some(OsdState {
                hwnd,
                mem_dc: std::ptr::null_mut(),
                dib: 0,
                old_bitmap: 0,
                bits: std::ptr::null_mut(),
                w: 0,
                h: 0,
                raw: Vec::new(),
                cov: Vec::new(),
                shadow: Vec::new(),
                phase: 0,
                show_start: Instant::now(),
                out_start: Instant::now(),
                scale: 1.0,
                last_alpha: -1,
                last_offset: -1,
                shown_stamp: 0,
                main: String::new(),
                sub: String::new(),
            });
        });
        if shared().pending.lock().map(|p| p.stamp > 0).unwrap_or(false) {
            apply_pending();
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        STATE.with(|s| {
            if let Some(st) = s.borrow_mut().as_mut() {
                cleanup_dib(st);
            }
        });
        shared().hwnd.store(0, Ordering::Release);
    }
}

fn apply_pending() {
    let (main, sub, stamp) = {
        let p = shared().pending.lock().unwrap_or_else(|e| e.into_inner());
        (p.main.clone(), p.sub.clone(), p.stamp)
    };
    if main.is_empty() {
        return;
    }
    STATE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(st) = borrow.as_mut() else { return };
        if !build(st, &main, &sub) {
            return;
        }
        st.main = main;
        st.sub = sub;
        st.shown_stamp = stamp;
        st.show_start = Instant::now();
        st.phase = 1;
        st.last_alpha = -1;
        st.last_offset = -1;
        unsafe {
            SetTimer(st.hwnd, TIMER_ID, 15, None);
        }
        tick_locked(st);
    });
}

fn tick() {
    STATE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if let Some(st) = borrow.as_mut() {
            tick_locked(st);
        }
    });
}

fn tick_locked(st: &mut OsdState) {
    if st.phase == 0 {
        return;
    }
    let now = Instant::now();
    let (alpha, offset): (f64, f64);
    if st.phase == 1 {
        let p = (now.duration_since(st.show_start).as_secs_f64() * 1000.0 / IN_MS).clamp(0.0, 1.0);
        let e = ease_out_cubic(p);
        alpha = MAX_ALPHA * e;
        offset = (1.0 - e) * SLIDE_PX * st.scale;
        if p >= 1.0 {
            st.phase = 2;
        }
    } else if st.phase == 2 {
        alpha = MAX_ALPHA;
        offset = 0.0;
        if now.duration_since(st.show_start).as_secs_f64() * 1000.0 >= IN_MS + HOLD_MS {
            st.phase = 3;
            st.out_start = now;
        }
    } else {
        let p = (now.duration_since(st.out_start).as_secs_f64() * 1000.0 / OUT_MS).clamp(0.0, 1.0);
        let e = ease_in_cubic(p);
        alpha = MAX_ALPHA * (1.0 - e);
        offset = e * SLIDE_PX * st.scale;
        if p >= 1.0 {
            st.phase = 0;
            unsafe {
                KillTimer(st.hwnd, TIMER_ID);
                ShowWindow(st.hwnd, 0);
            }
            cleanup_dib(st);
            return;
        }
    }
    let ai = alpha.round() as i32;
    let oi = offset.round() as i32;
    let pending_stamp = shared().pending.lock().map(|p| p.stamp).unwrap_or(0);
    if ai == st.last_alpha && oi == st.last_offset && st.shown_stamp == pending_stamp {
        return;
    }
    st.last_alpha = ai;
    st.last_offset = oi;
    if render_frame(st, ai) {
        upload(st, oi);
    }
}

fn cleanup_dib(st: &mut OsdState) {
    unsafe {
        if st.old_bitmap != 0 && !st.mem_dc.is_null() {
            SelectObject(st.mem_dc, st.old_bitmap as HGDIOBJ);
        }
        if st.dib != 0 {
            DeleteObject(st.dib as HGDIOBJ);
        }
        if !st.mem_dc.is_null() {
            DeleteDC(st.mem_dc);
        }
    }
    st.dib = 0;
    st.old_bitmap = 0;
    st.mem_dc = std::ptr::null_mut();
    st.bits = std::ptr::null_mut();
    st.raw.clear();
    st.cov.clear();
    st.shadow.clear();
    st.w = 0;
    st.h = 0;
}

fn create_font(height: i32, weight: i32) -> HFONT {
    let face = crate::win32::wide("Microsoft YaHei UI");
    unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1, // DEFAULT_CHARSET
            0,
            0,
            5, // CLEARTYPE_QUALITY
            0,
            face.as_ptr(),
        )
    }
}

fn sdf_round_rect(px: f64, py: f64, w: f64, h: f64, r: f64) -> f64 {
    let cx = w / 2.0;
    let cy = h / 2.0;
    let qx = (px - cx).abs() - (cx - r);
    let qy = (py - cy).abs() - (cy - r);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

fn blend_rgb(raw: u32, col: u32, k: f64) -> u32 {
    let k = k.clamp(0.0, 1.0);
    let mix = |c: u32, t: u32| -> u32 {
        (c as f64 * (1.0 - k) + t as f64 * k).round().clamp(0.0, 255.0) as u32
    };
    let r = mix((raw >> 16) & 0xFF, (col >> 16) & 0xFF);
    let g = mix((raw >> 8) & 0xFF, (col >> 8) & 0xFF);
    let b = mix(raw & 0xFF, col & 0xFF);
    (r << 16) | (g << 8) | b
}

fn build(st: &mut OsdState, main: &str, sub: &str) -> bool {
    cleanup_dib(st);
    let scale = unsafe {
        let mut pt: POINT = std::mem::zeroed();
        let has = GetCursorPos(&mut pt) != 0;
        let mon = MonitorFromPoint(if has { pt } else { POINT { x: 0, y: 0 } }, 2);
        let mut dx = 96u32;
        let mut dy = 96u32;
        let _ = GetDpiForMonitor(mon, 0, &mut dx, &mut dy);
        (dx.max(96) as f64) / 96.0
    };
    st.scale = scale;
    let s = scale.max(1.0);
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let mem_dc = CreateCompatibleDC(screen);
        ReleaseDC(std::ptr::null_mut(), screen);
        if mem_dc.is_null() {
            return false;
        }
        st.mem_dc = mem_dc;

        let title_px = ((20.0 * s).round() as i32).max(10);
        let sub_px = ((13.0 * s).round() as i32).max(8);
        let title_font = create_font(title_px, 600);
        let sub_font = create_font(sub_px, 400);

        let wmain: Vec<u16> = main.encode_utf16().collect();
        let wsub: Vec<u16> = sub.encode_utf16().collect();

        let old_font = SelectObject(mem_dc, title_font as HGDIOBJ);
        let mut msz: SIZE = std::mem::zeroed();
        GetTextExtentPoint32W(mem_dc, wmain.as_ptr(), wmain.len() as i32, &mut msz);
        let mut ssz: SIZE = std::mem::zeroed();
        if !wsub.is_empty() {
            SelectObject(mem_dc, sub_font as HGDIOBJ);
            GetTextExtentPoint32W(mem_dc, wsub.as_ptr(), wsub.len() as i32, &mut ssz);
        }

        let px = |v: f64| (v * s).round() as i32;
        let margin = px(16.0);
        let radius = 8.0 * s;
        let pad_x = px(16.0);
        let pad_y = px(11.0);
        let dot = px(9.0).max(4);
        let gap_dot = px(11.0);
        let gap_text = px(2.0);
        let text_w = msz.cx.max(ssz.cx);
        let text_h = if wsub.is_empty() { msz.cy } else { msz.cy + gap_text + ssz.cy };
        let content_h = text_h.max(dot);
        let card_w = pad_x * 2 + dot + gap_dot + text_w;
        let card_h = pad_y * 2 + content_h;
        let w = card_w + margin * 2;
        let h = card_h + margin * 2;
        st.w = w;
        st.h = h;

        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let dib = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if dib.is_null() || bits.is_null() {
            SelectObject(mem_dc, old_font);
            DeleteObject(title_font as HGDIOBJ);
            DeleteObject(sub_font as HGDIOBJ);
            cleanup_dib(st);
            return false;
        }
        st.dib = dib as isize;
        st.bits = bits as *mut u32;
        st.old_bitmap = SelectObject(mem_dc, dib as HGDIOBJ) as isize;

        let light = crate::win32::system_uses_light_theme();
        let (bg, title_col, sub_col, accent, border_col, border_k): (u32, u32, u32, u32, u32, f64) = if light {
            (0x00F9F9F9, 0x001B1B1B, 0x005F5F5F, 0x00005FB8, 0x00000000, 0.10)
        } else {
            (0x002B2B2B, 0x00FFFFFF, 0x00C8C8C8, 0x0060CDFF, 0x00FFFFFF, 0.10)
        };

        let n = (w * h) as usize;
        let p = st.bits;
        for i in 0..n {
            *p.add(i) = bg;
        }

        SetBkMode(mem_dc, 1); // TRANSPARENT
        SetTextColor(mem_dc, title_col);
        SelectObject(mem_dc, title_font as HGDIOBJ);
        let x_text = margin + pad_x + dot + gap_dot;
        let text_y = margin + pad_y + (content_h - text_h) / 2;
        let mut r_main = RECT { left: x_text, top: text_y, right: w - margin - pad_x, bottom: text_y + msz.cy };
        DrawTextW(mem_dc, wmain.as_ptr(), wmain.len() as i32, &mut r_main, 0x20 | 0x100);
        if !wsub.is_empty() {
            SetTextColor(mem_dc, sub_col);
            SelectObject(mem_dc, sub_font as HGDIOBJ);
            let sub_top = text_y + msz.cy + gap_text;
            let mut r_sub = RECT { left: x_text, top: sub_top, right: w - margin - pad_x, bottom: sub_top + ssz.cy };
            DrawTextW(mem_dc, wsub.as_ptr(), wsub.len() as i32, &mut r_sub, 0x20 | 0x100);
        }

        st.raw.clear();
        st.raw.reserve(n);
        for i in 0..n {
            st.raw.push(*p.add(i));
        }

        // 左侧强调色圆点
        let dcx = margin as f64 + pad_x as f64 + dot as f64 / 2.0;
        let dcy = margin as f64 + card_h as f64 / 2.0;
        let dr = dot as f64 / 2.0;
        let y0 = (dcy - dr - 1.0).floor().max(0.0) as i32;
        let y1 = (dcy + dr + 1.0).ceil().min((h - 1) as f64) as i32;
        let x0 = (dcx - dr - 1.0).floor().max(0.0) as i32;
        let x1 = (dcx + dr + 1.0).ceil().min((w - 1) as f64) as i32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dxp = x as f64 + 0.5 - dcx;
                let dyp = y as f64 + 0.5 - dcy;
                let covd = (dr + 0.5 - (dxp * dxp + dyp * dyp).sqrt()).clamp(0.0, 1.0);
                if covd > 0.0 {
                    let idx = (y * w + x) as usize;
                    st.raw[idx] = blend_rgb(st.raw[idx], accent, covd);
                }
            }
        }

        st.cov = vec![0f32; n];
        st.shadow = vec![0f32; n];
        let card_x = margin as f64;
        let card_y = margin as f64;
        let card_wf = card_w as f64;
        let card_hf = card_h as f64;
        let border_t = (1.0 * s).max(1.0);
        let sigma = (4.0 * s).max(2.0);
        let sh_off = (2.0 * s).round();
        for y in 0..h {
            let fy = y as f64 + 0.5;
            for x in 0..w {
                let fx = x as f64 + 0.5;
                let sd = sdf_round_rect(fx - card_x, fy - card_y, card_wf, card_hf, radius);
                let cov = (0.5 - sd).clamp(0.0, 1.0);
                let idx = (y * w + x) as usize;
                st.cov[idx] = cov as f32;
                if cov > 0.0 {
                    let e = (border_t - (-sd)).clamp(0.0, 1.0);
                    if e > 0.0 {
                        st.raw[idx] = blend_rgb(st.raw[idx], border_col, e * border_k);
                    }
                }
                let sdy = sdf_round_rect(fx - card_x, fy - (card_y + sh_off as f64), card_wf, card_hf, radius);
                let k = (sdy / sigma).max(0.0);
                st.shadow[idx] = (0.30 * (-k * k).exp()) as f32;
            }
        }

        SelectObject(mem_dc, if old_font.is_null() { title_font as HGDIOBJ } else { old_font });
        DeleteObject(title_font as HGDIOBJ);
        DeleteObject(sub_font as HGDIOBJ);
    }
    true
}

fn render_frame(st: &mut OsdState, alpha: i32) -> bool {
    if st.bits.is_null() || st.raw.len() != (st.w * st.h) as usize {
        return false;
    }
    let fa = alpha.clamp(0, 255) as f32 / 255.0;
    let n = (st.w * st.h) as usize;
    let p = st.bits;
    unsafe {
        for i in 0..n {
            let ca = st.cov[i] * fa;
            let sa = st.shadow[i] * fa;
            if ca <= 0.0 && sa <= 0.0 {
                *p.add(i) = 0;
                continue;
            }
            let raw = st.raw[i];
            let r = ((raw >> 16) & 0xFF) as f32 * ca;
            let g = ((raw >> 8) & 0xFF) as f32 * ca;
            let b = (raw & 0xFF) as f32 * ca;
            let out_a = (ca + sa * (1.0 - ca)).clamp(0.0, 1.0);
            let a = (out_a * 255.0 + 0.5).min(255.0) as u32;
            let af = a as f32;
            let rr = (r + 0.5).min(af) as u32;
            let gg = (g + 0.5).min(af) as u32;
            let bb = (b + 0.5).min(af) as u32;
            *p.add(i) = (a << 24) | (rr << 16) | (gg << 8) | bb;
        }
    }
    true
}

fn upload(st: &OsdState, offset_y: i32) {
    if st.hwnd.is_null() || st.mem_dc.is_null() {
        return;
    }
    unsafe {
        let x;
        let y;
        let mut pt: POINT = std::mem::zeroed();
        let mut placed = false;
        let mut rx = 0i32;
        let mut ry = 0i32;
        if GetCursorPos(&mut pt) != 0 {
            let mon = MonitorFromPoint(pt, 2);
            let mut mi: windows_sys::Win32::Graphics::Gdi::MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<windows_sys::Win32::Graphics::Gdi::MONITORINFO>() as u32;
            if GetMonitorInfoW(mon, &mut mi) != 0 {
                rx = mi.rcWork.left + (mi.rcWork.right - mi.rcWork.left - st.w) / 2;
                ry = mi.rcWork.bottom - (56.0 * st.scale).round() as i32 - st.h + offset_y;
                placed = true;
            }
        }
        if placed {
            x = rx;
            y = ry;
        } else {
            x = (GetSystemMetrics(0) - st.w) / 2;
            y = GetSystemMetrics(1) - (88.0 * st.scale).round() as i32 - st.h + offset_y;
        }
        let size = SIZE { cx: st.w, cy: st.h };
        let dst = POINT { x, y };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
        UpdateLayeredWindow(st.hwnd, std::ptr::null_mut(), &dst, &size, st.mem_dc, &src, 0, &blend, 2);
        ShowWindow(st.hwnd, 4); // SW_SHOWNOACTIVATE
        // SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE | SWP_SHOWWINDOW
        SetWindowPos(st.hwnd, -1isize as HWND, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010 | 0x0040);
    }
}
