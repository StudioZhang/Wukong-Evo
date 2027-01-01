//! 查找我的鼠标：全屏遮罩聚光灯（对齐 PowerToys FindMyMouse 的动画与晃动检测）。
//!
//! 叠加层由 `overlay::Overlay`（D3D11 + DirectComposition）在 GPU 上渲染并随垂直同步提交。

use crate::keymap::{to_win_hotkey_modifiers, vk_from_hid};
use crate::overlay::Overlay;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, RAWINPUTDEVICE,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetDoubleClickTime, RegisterHotKey, UnregisterHotKey,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos,
    GetForegroundWindow, GetMessageW, GetSystemMetrics, GetWindowThreadProcessId, KillTimer,
    PeekMessageW, PostMessageW, PostQuitMessage, RegisterClassExW, SetTimer, SetWindowPos,
    ShowWindow, TranslateMessage, MSG, PM_REMOVE, WNDCLASSEXW,
};

const WM_DESTROY: u32 = 0x0002;
const WM_NCHITTEST: u32 = 0x0084;
const HTTRANSPARENT: isize = -1;
const WM_TIMER: u32 = 0x0113;
const WM_INPUT: u32 = 0x00FF;
const WM_HOTKEY: u32 = 0x0312;
const WM_QUIT: u32 = 0x0012;
const WM_APP_RELOAD: u32 = 0x8001;
const WM_APP_TRIGGER: u32 = 0x8002;
const WM_APP_QUIT: u32 = 0x8003;

const TIMER_POLL_ID: usize = 1;
const HOTKEY_ID: i32 = 0x51A7;
const IDLE_DISMISS_MS: f64 = 1000.0;
const FADE_OUT_MS: f64 = 160.0;
const SPOTLIGHT_ZOOM: f64 = 9.0;
const SHAKE_WINDOW_MS: f64 = 1000.0;
const SHAKE_MIN_DISTANCE: f64 = 1000.0;
const SHAKE_RATIO: f64 = 4.0;

#[derive(Clone)]
pub struct FinderOptions {
    pub enabled: bool,
    pub activation: String,
    pub shortcut_mods: i32,
    pub shortcut_hid: i32,
    pub radius: i32,
    pub opacity: i32,
    pub animation_ms: i32,
    pub excluded: Vec<String>,
}

impl Default for FinderOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            activation: "shake".into(),
            shortcut_mods: crate::settings::DEFAULT_MODS,
            shortcut_hid: crate::settings::DEFAULT_HID,
            radius: 100,
            opacity: 50,
            animation_ms: 500,
            excluded: vec![],
        }
    }
}

impl FinderOptions {
    pub fn from_settings() -> Self {
        let s = crate::settings::read();
        Self {
            enabled: s.find_my_mouse_enabled,
            activation: s.find_activation.clone(),
            shortcut_mods: s.find_shortcut_mods,
            shortcut_hid: s.find_shortcut_hid,
            radius: s.find_radius,
            opacity: s.find_opacity,
            animation_ms: s.find_animation_ms,
            excluded: s.find_excluded_apps.iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
        }
    }
}

struct Global {
    hwnd: AtomicIsize,
    started: AtomicBool,
    hotkey_ok: AtomicBool,
    pending: Mutex<(FinderOptions, u64)>,
    version: Mutex<u64>,
}

fn global() -> &'static Global {
    static G: OnceLock<Global> = OnceLock::new();
    G.get_or_init(|| Global {
        hwnd: AtomicIsize::new(0),
        started: AtomicBool::new(false),
        hotkey_ok: AtomicBool::new(false),
        pending: Mutex::new((FinderOptions::default(), 0)),
        version: Mutex::new(0),
    })
}

pub fn start() {
    let g = global();
    if g.started.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("WukongEvo.MouseFinder".into())
        .spawn(finder_thread);
}

pub fn update_options(opts: FinderOptions) {
    let g = global();
    {
        let mut p = g.pending.lock().unwrap_or_else(|e| e.into_inner());
        p.0 = opts;
        let mut v = g.version.lock().unwrap_or_else(|e| e.into_inner());
        *v += 1;
        p.1 = *v;
    }
    let h = g.hwnd.load(Ordering::Acquire);
    if h != 0 {
        unsafe {
            PostMessageW(h as HWND, WM_APP_RELOAD, 0, 0);
        }
    }
}

pub fn trigger() {
    let h = global().hwnd.load(Ordering::Acquire);
    if h != 0 {
        unsafe {
            PostMessageW(h as HWND, WM_APP_TRIGGER, 0, 0);
        }
    }
}

pub fn hotkey_registered() -> bool {
    global().hotkey_ok.load(Ordering::Acquire)
}

fn now_ms() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

struct Sample {
    t: f64,
    x: i32,
    y: i32,
}

struct Finder {
    hwnd: HWND,
    opts: FinderOptions,
    timer_on: bool,
    raw_registered: bool,
    reg_mods: i32,
    reg_vk: i32,
    hotkey_active: bool,

    last_cursor: (i32, i32),
    last_move_ms: f64,
    prev_buttons_down: bool,

    has_ctrl_candidate: bool,
    ctrl_side: i32,
    last_ctrl_down_ms: f64,
    last_ctrl_up_ms: f64,
    ctrl_down_pos: (i32, i32),

    samples: Vec<Sample>,

    overlay: Option<Overlay>,
    /// 当前叠加层覆盖的虚拟屏幕矩形 (x, y, w, h)。
    screen: (i32, i32, i32, i32),

    visible: bool,
    hiding: bool,
    looping: bool,
    show_start_ms: f64,
    hide_start_ms: f64,
    hide_from_opacity: f64,
    overlay_opacity: f64,
    spot: (i32, i32),
}

thread_local! {
    static FINDER: RefCell<Option<Finder>> = const { RefCell::new(None) };
}

pub fn ease_out_cubic(t: f64) -> f64 {
    1.0 - (1.0 - t).powi(3)
}
pub fn ease_in_out_sine(t: f64) -> f64 {
    0.5 - 0.5 * (std::f64::consts::PI * t).cos()
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // 叠加层不是分层窗口，需要显式放行鼠标命中测试，否则会吞掉整个桌面的点击
        WM_NCHITTEST => HTTRANSPARENT,
        WM_INPUT => {
            handle_raw_input(lparam);
            0
        }
        WM_TIMER => {
            if wparam == TIMER_POLL_ID {
                // 可见期间的采样与绘制由帧循环负责，定时器只在隐藏时做晃动检测
                with_finder(|f| {
                    if !f.visible {
                        f.on_poll();
                    }
                });
            }
            0
        }
        WM_HOTKEY => {
            if wparam as i32 == HOTKEY_ID {
                with_finder(|f| {
                    if f.visible {
                        f.begin_hide();
                    } else {
                        f.activate();
                    }
                });
            }
            0
        }
        WM_APP_RELOAD => {
            let opts = global().pending.lock().map(|p| p.0.clone()).unwrap_or_default();
            with_finder(|f| f.apply_options(opts));
            0
        }
        WM_APP_TRIGGER => {
            with_finder(|f| f.activate());
            0
        }
        WM_APP_QUIT => {
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn with_finder<R>(f: impl FnOnce(&mut Finder) -> R) -> Option<R> {
    FINDER.with(|cell| cell.borrow_mut().as_mut().map(f))
}

fn finder_thread() {
    unsafe {
        let class_name = crate::win32::wide("WukongEvoMouseFinder");
        let title = crate::win32::wide("WukongEvo Mouse Finder");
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
        FINDER.with(|cell| {
            *cell.borrow_mut() = Some(Finder {
                hwnd,
                opts: FinderOptions::default(),
                timer_on: false,
                raw_registered: false,
                reg_mods: -1,
                reg_vk: -1,
                hotkey_active: false,
                last_cursor: (i32::MIN, i32::MIN),
                last_move_ms: 0.0,
                prev_buttons_down: false,
                has_ctrl_candidate: false,
                ctrl_side: 0,
                last_ctrl_down_ms: 0.0,
                last_ctrl_up_ms: 0.0,
                ctrl_down_pos: (0, 0),
                samples: Vec::new(),
                overlay: None,
                screen: (0, 0, 0, 0),
                visible: false,
                hiding: false,
                looping: false,
                show_start_ms: 0.0,
                hide_start_ms: 0.0,
                hide_from_opacity: 0.0,
                overlay_opacity: 0.0,
                spot: (0, 0),
            });
        });
        global().hwnd.store(hwnd as isize, Ordering::Release);
        let opts = global().pending.lock().map(|p| p.0.clone()).unwrap_or_default();
        with_finder(|f| f.apply_options(opts));

        let mut msg: MSG = std::mem::zeroed();
        // 主循环：隐藏时阻塞等待消息（定时器做晃动检测、热键/重载消息）；
        // 可见时由逐帧循环驱动：派发消息后提交一帧，`Present(1)` 的垂直同步等待即帧节拍。
        'outer: loop {
            let visible = with_finder(|f| f.visible).unwrap_or(false);
            if visible {
                // 在 FINDER 借用之外派发消息，避免 wnd_proc 内 with_finder 重入
                while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) > 0 {
                    if msg.message == WM_QUIT {
                        break 'outer;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                with_finder(|f| f.frame_tick());
            } else {
                let r = GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0);
                if r <= 0 {
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        with_finder(|f| {
            f.cleanup_resources();
            if f.raw_registered {
                f.unregister_raw_input();
            }
            if f.hotkey_active {
                UnregisterHotKey(f.hwnd, HOTKEY_ID);
            }
        });
        global().hwnd.store(0, Ordering::Release);
    }
}

impl Finder {
    fn apply_options(&mut self, opts: FinderOptions) {
        self.opts = opts;
        if !self.opts.enabled {
            self.hide_immediate();
            self.stop_polling();
            self.unregister_raw_input();
            self.unregister_hotkey();
            return;
        }
        self.start_polling();
        let need_raw = self.opts.activation == "leftctrl" || self.opts.activation == "rightctrl";
        if need_raw {
            self.register_raw_input();
        } else {
            self.unregister_raw_input();
        }
        let vk = vk_from_hid(self.opts.shortcut_hid as u8) as i32;
        self.update_hotkey(self.opts.shortcut_mods, vk);
    }

    fn start_polling(&mut self) {
        if self.timer_on {
            return;
        }
        unsafe {
            timeBeginPeriod(1);
            SetTimer(self.hwnd, TIMER_POLL_ID, 4, None);
        }
        self.timer_on = true;
    }
    fn stop_polling(&mut self) {
        if !self.timer_on {
            return;
        }
        unsafe {
            KillTimer(self.hwnd, TIMER_POLL_ID);
            timeEndPeriod(1);
        }
        self.timer_on = false;
    }

    fn update_hotkey(&mut self, device_mods: i32, vk: i32) {
        if vk == 0 {
            self.unregister_hotkey();
            return;
        }
        if self.hotkey_active && self.reg_mods == device_mods && self.reg_vk == vk {
            global().hotkey_ok.store(true, Ordering::Release);
            return;
        }
        self.unregister_hotkey();
        let win_mods = to_win_hotkey_modifiers(device_mods) | crate::win32::MOD_NOREPEAT;
        let ok = unsafe { RegisterHotKey(self.hwnd, HOTKEY_ID, win_mods, vk as u32) } != 0;
        self.reg_mods = device_mods;
        self.reg_vk = vk;
        self.hotkey_active = ok;
        global().hotkey_ok.store(ok, Ordering::Release);
    }

    fn unregister_hotkey(&mut self) {
        if self.hotkey_active {
            unsafe {
                UnregisterHotKey(self.hwnd, HOTKEY_ID);
            }
            self.hotkey_active = false;
        }
        self.reg_mods = -1;
        self.reg_vk = -1;
        global().hotkey_ok.store(false, Ordering::Release);
    }

    fn register_raw_input(&mut self) {
        if self.raw_registered {
            return;
        }
        let rid = RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x06,
            dwFlags: 0x00000100, // RIDEV_INPUTSINK
            hwndTarget: self.hwnd,
        };
        let ok = unsafe { RegisterRawInputDevices(&rid, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32) };
        self.raw_registered = ok != 0;
    }

    fn unregister_raw_input(&mut self) {
        if !self.raw_registered {
            return;
        }
        let rid = RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x06,
            dwFlags: 0x00000001, // RIDEV_REMOVE
            hwndTarget: std::ptr::null_mut(),
        };
        unsafe {
            RegisterRawInputDevices(&rid, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
        }
        self.raw_registered = false;
        self.has_ctrl_candidate = false;
    }
}

fn handle_raw_input(lparam: LPARAM) {
    with_finder(|f| {
        let mut size = 0u32;
        unsafe {
            let r = GetRawInputData(lparam as *mut core::ffi::c_void, 0x10000003, std::ptr::null_mut(), &mut size, 24);
            if r != 0 || size == 0 {
                return;
            }
            let cap = size.min(256) as usize;
            let mut buf = [0u8; 256];
            let mut sz = size;
            let got = GetRawInputData(lparam as *mut core::ffi::c_void, 0x10000003, buf.as_mut_ptr() as *mut core::ffi::c_void, &mut sz, 24);
            if got != size && got != cap as u32 {
                return;
            }
            let hdr = 24usize;
            if (buf.len() as usize) < hdr + 16 {
                return;
            }
            let r#type = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
            if r#type != 1 {
                return;
            }
            let kb = &buf[hdr..];
            let flags = u16::from_le_bytes([kb[2], kb[3]]);
            let vk = u16::from_le_bytes([kb[6], kb[7]]);
            let message = u32::from_le_bytes([kb[8], kb[9], kb[10], kb[11]]);
            let key_down = (message & 1) == 0;
            let now = now_ms();
            if vk == 0x11 {
                let side = if (flags & 2) != 0 { 2 } else { 1 };
                if !key_down {
                    if f.ctrl_side == side {
                        f.last_ctrl_up_ms = now;
                    }
                    return;
                }
                let want_side = match f.opts.activation.as_str() {
                    "leftctrl" => side == 1,
                    "rightctrl" => side == 2,
                    _ => false,
                };
                let dbl_time = GetDoubleClickTime() as f64;
                let double_ctrl = want_side
                    && f.has_ctrl_candidate
                    && f.ctrl_side == side
                    && f.last_ctrl_up_ms > f.last_ctrl_down_ms
                    && now - f.last_ctrl_up_ms <= dbl_time
                    && f.last_ctrl_down_ms > 0.0
                    && now - f.last_ctrl_down_ms >= 100.0;
                if double_ctrl {
                    let cur = cursor_pos();
                    if cur == f.ctrl_down_pos {
                        f.has_ctrl_candidate = false;
                        if !f.visible {
                            f.activate();
                        }
                        return;
                    }
                }
                if f.visible {
                    f.begin_hide();
                }
                if want_side {
                    let pos = cursor_pos();
                    f.has_ctrl_candidate = true;
                    f.ctrl_side = side;
                    f.last_ctrl_down_ms = now;
                    f.ctrl_down_pos = pos;
                } else {
                    f.has_ctrl_candidate = false;
                }
                return;
            }
            if key_down {
                f.has_ctrl_candidate = false;
                if f.visible {
                    f.begin_hide();
                }
            }
        }
    });
}

fn cursor_pos() -> (i32, i32) {
    let mut p: POINT = unsafe { std::mem::zeroed() };
    unsafe {
        GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

fn is_key_down(vk: i32) -> bool {
    (unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000) != 0
}

fn any_mouse_button_down() -> bool {
    is_key_down(0x01) || is_key_down(0x02) || is_key_down(0x04) || is_key_down(0x05) || is_key_down(0x06)
}

impl Finder {
    fn on_poll(&mut self) {
        if !self.opts.enabled && !self.visible {
            return;
        }
        let now = now_ms();
        let cur = cursor_pos();
        let moved = cur != self.last_cursor;
        if self.opts.enabled && self.opts.activation == "shake" && !self.visible {
            self.track_shake(cur, now, moved);
        }
        self.last_cursor = cur;
        if !self.visible {
            return;
        }
        if moved {
            self.last_move_ms = now;
            self.spot = cur;
        }
        let down = any_mouse_button_down();
        if down && !self.prev_buttons_down && !self.hiding {
            self.prev_buttons_down = down;
            self.begin_hide();
            return;
        }
        self.prev_buttons_down = down;
        if !self.hiding && self.last_move_ms > 0.0 && now - self.last_move_ms >= IDLE_DISMISS_MS {
            self.begin_hide();
        }
        self.update_animation(now);
    }

    fn track_shake(&mut self, cur: (i32, i32), now: f64, moved: bool) {
        if !moved && self.samples.is_empty() {
            return;
        }
        if moved || self.samples.is_empty() {
            let add = match self.samples.last() {
                Some(last) => last.x != cur.0 || last.y != cur.1,
                None => true,
            };
            if add {
                self.samples.push(Sample { t: now, x: cur.0, y: cur.1 });
            }
        }
        let mut remove = 0usize;
        while remove < self.samples.len() && now - self.samples[remove].t > SHAKE_WINDOW_MS {
            remove += 1;
        }
        if remove > 0 {
            self.samples.drain(0..remove);
        }
        if self.samples.len() < 4 {
            return;
        }
        let mut path = 0.0f64;
        let mut min_x = self.samples[0].x;
        let mut max_x = min_x;
        let mut min_y = self.samples[0].y;
        let mut max_y = min_y;
        for i in 1..self.samples.len() {
            let dx = (self.samples[i].x - self.samples[i - 1].x) as f64;
            let dy = (self.samples[i].y - self.samples[i - 1].y) as f64;
            path += (dx * dx + dy * dy).sqrt();
            min_x = min_x.min(self.samples[i].x);
            max_x = max_x.max(self.samples[i].x);
            min_y = min_y.min(self.samples[i].y);
            max_y = max_y.max(self.samples[i].y);
        }
        let diag = (((max_x - min_x) as f64).powi(2) + ((max_y - min_y) as f64).powi(2)).sqrt();
        if path >= SHAKE_MIN_DISTANCE && diag > 1.0 && path / diag >= SHAKE_RATIO {
            self.samples.clear();
            self.activate();
        }
    }

    fn is_foreground_excluded(&self) -> bool {
        if self.opts.excluded.is_empty() {
            return false;
        }
        let exe = crate::win32::foreground_process_name();
        if exe.is_empty() {
            return false;
        }
        self.opts.excluded.iter().any(|token| {
            let t = token.trim();
            !t.is_empty() && exe.to_ascii_lowercase().contains(&t.to_ascii_lowercase())
        })
    }

    fn activate(&mut self) {
        if self.is_foreground_excluded() || self.visible {
            return;
        }
        let now = now_ms();
        let cur = cursor_pos();
        self.ensure_resources();
        if !self.timer_on {
            self.start_polling();
        }
        self.samples.clear();
        self.visible = true;
        self.hiding = false;
        self.show_start_ms = now;
        self.last_move_ms = now;
        self.overlay_opacity = 0.0;
        self.spot = cur;
        self.last_cursor = cur;
        self.prev_buttons_down = any_mouse_button_down();
        unsafe {
            ShowWindow(self.hwnd, 4);
            SetWindowPos(self.hwnd, -1isize as HWND, 0, 0, 0, 0, 0x0002 | 0x0001 | 0x0010 | 0x0040);
        }
        // 首帧以完全透明呈现，后续帧由帧循环按垂直同步节拍提交
        self.update_animation(now);
    }

    /// 可见期间的单个垂直同步帧：采样光标与按键、推进动画并提交。
    fn frame_tick(&mut self) {
        if !self.visible {
            return;
        }
        if !self.hiding {
            let now = now_ms();
            let cur = cursor_pos();
            if cur != self.last_cursor {
                self.last_cursor = cur;
                self.last_move_ms = now;
                self.spot = cur;
            }
            let down = any_mouse_button_down();
            if down && !self.prev_buttons_down {
                self.prev_buttons_down = down;
                self.begin_hide();
                return;
            }
            self.prev_buttons_down = down;
            if self.last_move_ms > 0.0 && now - self.last_move_ms >= IDLE_DISMISS_MS {
                self.begin_hide();
            }
        }
        let now = now_ms();
        self.update_animation(now);
    }

    fn begin_hide(&mut self) {
        if !self.visible || self.hiding {
            return;
        }
        self.hiding = true;
        self.hide_start_ms = now_ms();
        self.hide_from_opacity = self.overlay_opacity;
    }

    fn hide_immediate(&mut self) {
        if !self.visible {
            return;
        }
        self.visible = false;
        self.hiding = false;
        self.overlay_opacity = 0.0;
        unsafe {
            ShowWindow(self.hwnd, 0);
        }
    }

    fn finish_hide(&mut self) {
        self.visible = false;
        self.hiding = false;
        self.overlay_opacity = 0.0;
        unsafe {
            ShowWindow(self.hwnd, 0);
        }
        if !self.opts.enabled {
            self.stop_polling();
        }
    }

    fn update_animation(&mut self, now: f64) {
        let target_radius = self.opts.radius.max(1) as f64;
        let anim = self.opts.animation_ms as f64;
        if self.hiding {
            if anim <= 0.0 {
                self.finish_hide();
                return;
            }
            let t = ((now - self.hide_start_ms) / FADE_OUT_MS).clamp(0.0, 1.0);
            let opacity = self.hide_from_opacity * (1.0 - ease_in_out_sine(t));
            let radius = target_radius * (SPOTLIGHT_ZOOM + (1.0 - SPOTLIGHT_ZOOM) * opacity);
            self.overlay_opacity = opacity;
            self.render(opacity, radius, self.spot);
            if t >= 1.0 {
                self.finish_hide();
            }
            return;
        }
        let p = if anim <= 0.0 { 1.0 } else { ((now - self.show_start_ms) / anim).clamp(0.0, 1.0) };
        let eased = ease_out_cubic(p);
        let radius_now = target_radius * (SPOTLIGHT_ZOOM + (1.0 - SPOTLIGHT_ZOOM) * eased);
        self.overlay_opacity = eased;
        self.render(eased, radius_now, self.spot);
    }

    fn ensure_resources(&mut self) {
        unsafe {
            let vx = GetSystemMetrics(76);
            let vy = GetSystemMetrics(77);
            let vw = GetSystemMetrics(78);
            let vh = GetSystemMetrics(79);
            if vw <= 0 || vh <= 0 {
                return;
            }
            if self.overlay.is_some() && self.screen == (vx, vy, vw, vh) {
                return;
            }
            self.overlay = None;
            self.screen = (vx, vy, vw, vh);
            self.overlay = Overlay::new(self.hwnd as isize, vx, vy, vw, vh);
        }
    }

    fn cleanup_resources(&mut self) {
        self.overlay = None;
        self.screen = (0, 0, 0, 0);
    }

    fn render(&mut self, root_opacity: f64, radius: f64, spot: (i32, i32)) {
        let Some(gpu) = self.overlay.as_mut() else {
            return;
        };
        let bg_a = (255.0 * (self.opts.opacity.clamp(0, 100) as f64) / 100.0).round();
        gpu.draw(
            spot.0,
            spot.1,
            radius as f32,
            (bg_a / 255.0) as f32,
            root_opacity.clamp(0.0, 1.0) as f32,
        );
    }
}

#[allow(dead_code)]
fn suppress_warnings(_: Option<HWND>, _: Option<WPARAM>) {
    let _ = GetForegroundWindow;
    let _ = GetWindowThreadProcessId;
}
