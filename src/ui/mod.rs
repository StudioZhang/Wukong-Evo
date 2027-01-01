//! WinUI 3 主界面（windows-reactor 声明式组件）。

mod about;
mod appearance;
mod buttons;
pub(crate) mod common;
mod device;
mod diag;
mod dpi;
mod finder;
mod keyshape;
mod profiles;
mod mouse_settings;
mod smart;

use crate::events::{recv_timeout, AppEvent};
use crate::hid::{self, ConnectionMode, DeviceInfo, MouseStatus};
use crate::keymap::KeyBinding;
use crate::settings::{self, AppProfileRule};
use common::*;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::OnceLock;
use windows_reactor::*;

const WM_CLOSE: u32 = 0x0010;
const WM_APP_OPEN: u32 = 0x8040;
const GWLP_WNDPROC: i32 = -4;
const SW_SHOWNORMAL: i32 = 1;
const SW_HIDE: i32 = 0;

static EXITING: AtomicBool = AtomicBool::new(false);
static OLD_WNDPROC: AtomicIsize = AtomicIsize::new(0);
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static TRAY_HINT_SHOWN: AtomicBool = AtomicBool::new(false);

pub fn run() {
    if let Err(e) = App::run_component::<Root>(()) {
        eprintln!("Wukong Evo 启动失败: {e:?}");
    }
}

fn clock_text() -> String {
    // 简化时间戳：以本地时间显示 HH:MM:SS（GetLocalTime）
    let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe {
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st);
    }
    format!("{:02}:{:02}:{:02}", st.wHour, st.wMinute, st.wSecond)
}

unsafe extern "system" fn main_window_proc(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, PostMessageW, SetForegroundWindow, ShowWindow,
    };
    let old = OLD_WNDPROC.load(Ordering::Acquire);
    match msg {
        WM_APP_OPEN => {
            unsafe {
                ShowWindow(hwnd, SW_SHOWNORMAL);
                SetForegroundWindow(hwnd);
            }
            0
        }
        WM_CLOSE => {
            if !EXITING.load(Ordering::Acquire) && settings::read().minimize_to_tray {
                unsafe {
                    ShowWindow(hwnd, SW_HIDE);
                }
                if !TRAY_HINT_SHOWN.swap(true, Ordering::AcqRel) {
                    crate::tray::show_balloon(
                        "Wukong Evo 仍在后台运行",
                        "已最小化到系统托盘，点击托盘图标可重新打开窗口。",
                        false,
                    );
                }
                let _ = PostMessageW;
                return 0;
            }
            unsafe { CallWindowProcW(std::mem::transmute::<isize, Option<unsafe extern "system" fn(*mut core::ffi::c_void, u32, usize, isize) -> isize>>(old), hwnd, msg, wparam, lparam) }
        }
        _ => {
            if old != 0 {
                unsafe {
                    CallWindowProcW(
                        std::mem::transmute::<isize, Option<unsafe extern "system" fn(*mut core::ffi::c_void, u32, usize, isize) -> isize>>(old),
                        hwnd,
                        msg,
                        wparam,
                        lparam,
                    )
                }
            } else {
                unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
        }
    }
}

fn install_subclass(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    MAIN_HWND.store(hwnd, Ordering::Release);
    if OLD_WNDPROC.load(Ordering::Acquire) != 0 {
        return;
    }
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW;
        let h = hwnd as windows_sys::Win32::Foundation::HWND;
        let old = SetWindowLongPtrW(
            h,
            GWLP_WNDPROC,
            main_window_proc as *const () as isize,
        );
        OLD_WNDPROC.store(old, Ordering::Release);
    }
}

fn show_main_window() {
    let h = MAIN_HWND.load(Ordering::Acquire);
    if h != 0 {
        crate::win32::post_message(h as windows_sys::Win32::Foundation::HWND, WM_APP_OPEN, 0, 0);
    }
}

fn exit_app() {
    EXITING.store(true, Ordering::Release);
    let h = MAIN_HWND.load(Ordering::Acquire);
    if h != 0 {
        crate::win32::post_message(h as windows_sys::Win32::Foundation::HWND, WM_CLOSE, 0, 0);
    }
}

fn start_device_watcher() {
    static ONCE: OnceLock<()> = OnceLock::new();
    if ONCE.set(()).is_err() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("WukongEvo.DeviceWatcher".into())
        .spawn(|| {
            let mut prev_keys: Vec<String> = Vec::new();
            loop {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                let devices = hid::enumerate_devices();
                let keys: Vec<String> = devices
                    .iter()
                    .map(|d| format!("{}:{}:{}", d.vid, d.pid, d.path))
                    .collect();
                if keys != prev_keys {
                    let first = prev_keys.is_empty();
                    prev_keys = keys.clone();
                    if hid::is_connected() {
                        if !hid::device_is_present() {
                            hid::disconnect();
                        } else if hid::session().lock().map(|s| s.mode == ConnectionMode::WirelessReceiver).unwrap_or(false) {
                            // 有线优先：无线接收器连接期间出现有线设备则切到有线
                            if let Some(wired) = devices.iter().find(|d| d.mode == ConnectionMode::Wired) {
                                let _ = hid::connect(wired);
                            }
                        }
                    } else if !devices.is_empty() && (first || !keys.is_empty()) {
                        let preferred = devices
                            .iter()
                            .find(|d| d.mode == ConnectionMode::Wired)
                            .or_else(|| devices.first())
                            .cloned();
                        if let Some(d) = preferred {
                            let _ = hid::connect(&d);
                        }
                    }
                    crate::events::emit(AppEvent::DevicesChanged);
                }
            }
        });
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Device,
    Dpi,
    Buttons,
    Profiles,
    Settings,
    Smart,
    Finder,
    Appearance,
    About,
    Diag,
}

impl Page {
    fn tag(self) -> &'static str {
        match self {
            Self::Device => "device",
            Self::Dpi => "dpi",
            Self::Buttons => "buttons",
            Self::Profiles => "profiles",
            Self::Settings => "settings",
            Self::Smart => "smart",
            Self::Finder => "finder",
            Self::Appearance => "appearance",
            Self::About => "about",
            Self::Diag => "diagnostic",
        }
    }
    fn from_tag(tag: &str) -> Option<Self> {
        Some(match tag {
            "device" => Self::Device,
            "dpi" => Self::Dpi,
            "buttons" => Self::Buttons,
            "profiles" => Self::Profiles,
            "settings" => Self::Settings,
            "smart" => Self::Smart,
            "finder" => Self::Finder,
            "appearance" => Self::Appearance,
            "about" => Self::About,
            "diagnostic" => Self::Diag,
            _ => return None,
        })
    }
}

#[derive(Clone)]
pub struct KeyEditState {
    pub index: usize,
    pub type_idx: usize,
    pub opt_idx: Option<usize>,
    pub mods: [bool; 4],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DpiDialogPhase {
    Opening,
    Open,
    Closing,
}

#[derive(Clone)]
pub struct DpiDialogState {
    pub values: Vec<String>,
    pub phase: DpiDialogPhase,
    pub primary: bool,
}

#[derive(Clone)]
pub struct ShortcutDialogState {
    pub mods: [bool; 4],
    pub key_idx: Option<usize>,
}

#[derive(Clone)]
pub struct ActionDialogState {
    pub edit: Option<usize>,
    pub name: String,
    pub kind_idx: usize,
    pub value: String,
}

#[derive(Clone)]
pub enum Msg {
    App(AppEvent),
    Noop,
    GotHwnd(isize),
    WindowSized(f64),
    Nav(Option<String>),
    PageAnimStep(u8, u64),
    VersionClick,
    // 设备页
    DevicesLoaded(Vec<DeviceInfo>),
    RefreshDevices,
    ConnectSelected,
    ConnectDevice(usize),
    ConnectDone(Result<(), String>),
    DisconnectDevice,
    // 通用状态
    StatusLoaded(Option<MouseStatus>),
    RefreshStatus,
    // DPI 页
    DpiText(String),
    ApplyCustomDpi,
    OpenDpiDialog,
    DpiDraft(usize, String),
    DpiDialogEnter,
    DpiDialogDismiss(bool),
    DpiDialogFinished,
    SelectStage(usize),
    SelectRate(usize),
    // 按键页
    ReadKeys,
    KeysLoaded(Vec<(usize, Option<KeyBinding>)>, u64),
    KeysFailed(&'static str, u64),
    KeysRetry(u64),
    // applied = 写入应答成功，verified = 回读与写入一致
    KeysApplied(Vec<(usize, Option<KeyBinding>)>, bool, bool, u64),
    SelectButtonPart(usize),
    HitButtonImage(f64, f64),
    KeyTypeChanged(usize, Option<usize>),
    KeyOptionChanged(usize, Option<usize>),
    KeyModToggled(usize, usize, bool),
    // 配置档
    SwitchProfile(usize),
    AutoSwitchToggled(bool),
    RuleProcessChanged(String),
    RuleProfileChanged(Option<usize>),
    AddRule,
    RemoveRule(usize),
    // 鼠标设置
    DebounceSet(i32, bool),
    SensorToggled(usize, bool),
    SideScrollToggled(bool),
    SideScrollApplied(bool, bool),
    SideScrollLoaded(Option<(bool, bool)>),
    PointerSpeedChanged(f64),
    PointerAccelToggled(bool),
    WheelLinesChanged(f64),
    MinimizeToTrayToggled(bool),
    AutoStartToggled(bool),
    OsdToggled(bool),
    /// 按键映射页：左键/右键/滚轮功能锁定开关（默认开启）
    PrimaryLockToggled(bool),
    // 鼠标实用工具
    FindEnabledToggled(bool),
    FindActivationChanged(Option<usize>),
    FindRadiusChanged(f64),
    FindOpacityChanged(f64),
    FindAnimChanged(f64),
    FindExcludedChanged(String),
    FindExcludedApply,
    OpenShortcutDialog,
    ShortcutModToggled(usize, bool),
    ShortcutKeyChanged(Option<usize>),
    ShortcutDialogClosed(ContentDialogResult),
    PreviewFinder,
    // 外观
    SetMaterial(String),
    SetTheme(String),
    OpenConfigFolder,
    // 智能操作
    OpenActionDialog(Option<usize>),
    ActionNameChanged(String),
    ActionKindChanged(Option<usize>),
    ActionValueChanged(String),
    ActionDialogClosed(ContentDialogResult),
    DeleteAction(usize),
    // 诊断
    DiagRawStatus,
    DiagRawRate,
    DiagStatusRaw(String),
    DiagRateRaw(String),
    ClearLog,
}

pub struct Root {
    pub page: Page,
    pub hwnd: isize,
    pub connected: bool,
    pub device_name: String,
    pub firmware: String,
    pub identity: String,
    pub path: String,
    pub mode: ConnectionMode,
    pub devices: Vec<DeviceInfo>,
    pub selected_device: usize,
    pub status: Option<MouseStatus>,
    pub log: Vec<String>,
    pub devices_loading: bool,
    // DPI
    pub custom_dpi_text: String,
    pub custom_stage: Option<(usize, i32)>,
    pub dpi_dialog: Option<DpiDialogState>,
    pub dpi_busy: bool,
    // 按键
    pub keys: Vec<(usize, Option<KeyBinding>)>,
    pub keys_loaded: bool,
    pub buttons_part: usize,
    pub key_edits: Vec<KeyEditState>,
    pub key_seq: u64,
    pub key_fail_streak: u32,
    pub status_fail_streak: u32,
    pub key_notice: Option<String>,
    // 配置档
    pub auto_switch: bool,
    pub rules: Vec<AppProfileRule>,
    pub rule_process: String,
    pub rule_profile: usize,
    // 设置
    pub pointer_speed: f64,
    pub pointer_accel: bool,
    pub wheel_lines: f64,
    pub minimize_to_tray: bool,
    pub autostart: bool,
    pub osd_enabled: bool,
    pub lock_primary_buttons: bool,
    /// 侧滚轮方向是否已反转（通过交换设备上左右滚动键 10/11 的功能实现）
    pub side_scroll_reverse: bool,
    /// 左右滚动键仍是滚动类键位时才能使用反转开关
    pub side_scroll_supported: bool,
    pub side_scroll_busy: bool,
    // 查找我的鼠标
    pub find_enabled: bool,
    pub find_activation_idx: usize,
    pub find_radius: f64,
    pub find_opacity: f64,
    pub find_anim: f64,
    pub find_excluded: String,
    pub shortcut_dialog: Option<ShortcutDialogState>,
    // 外观
    pub material: String,
    pub theme: String,
    // 智能操作
    pub action_dialog: Option<ActionDialogState>,
    // 诊断/杂项
    pub battery_text: String,
    pub battery_pct: Option<i32>,
    pub battery_charging: bool,
    pub sleep_text: String,
    pub diag_raw_status: String,
    pub diag_raw_rate: String,
    pub version_clicks: u32,
    pub dev_mode: bool,
    pub page_anim_step: u8,
    pub page_anim_seq: u64,
    pub window_width: f64,
}

impl Root {
    fn listen(&self, ctx: &ComponentContext<Self>) {
        let _ = ctx.spawn_background(|token| loop {
            if token.is_cancelled() {
                return Msg::Noop;
            }
            if let Some(ev) = recv_timeout(120) {
                return Msg::App(ev);
            }
        });
    }

    fn start_page_animation(&mut self, ctx: &ComponentContext<Self>) {
        // WinUI 3 原生 Vector3Transition：12px -> 0 单次滑动，200ms 一气呵成。
        // 起始态必须留出足够时间提交并渲染到合成器，过早切终态会被合并成瞬时跳变。
        self.page_anim_seq += 1;
        let seq = self.page_anim_seq;
        self.page_anim_step = 1;
        let _ = ctx.spawn_background(move |_| {
            std::thread::sleep(std::time::Duration::from_millis(32));
            Msg::PageAnimStep(2, seq)
        });
        let _ = ctx.spawn_background(move |_| {
            std::thread::sleep(std::time::Duration::from_millis(248));
            Msg::PageAnimStep(3, seq)
        });
    }

    pub fn log(&mut self, text: &str) {
        self.log.insert(0, format!("[{}] {}", clock_text(), text));
        if self.log.len() > 300 {
            self.log.truncate(300);
        }
    }

    pub fn sync_snapshot(&mut self) {
        let s = hid::session().lock().unwrap_or_else(|e| e.into_inner());
        self.connected = s.mouse.is_some();
        if self.connected {
            self.device_name = s.name.clone();
            self.firmware = s.firmware.clone();
            self.identity = s.identity.clone();
            self.path = s.path.clone();
            self.mode = s.mode;
        } else {
            self.device_name.clear();
            self.firmware = "—".into();
            self.identity = "—".into();
            self.path.clear();
            self.mode = ConnectionMode::Unknown;
        }
    }

    pub fn apply_status(&mut self, status: MouseStatus) {
        if (1..=100).contains(&status.battery_value) {
            self.battery_charging = status.battery_state != 0;
            self.battery_pct = Some(status.battery_value);
            self.battery_text = if self.battery_charging {
                format!("{}%，充电中", status.battery_value)
            } else {
                format!("{}%", status.battery_value)
            };
        } else {
            self.battery_pct = None;
            self.battery_charging = false;
            self.battery_text = "—".into();
        }
        self.sleep_text = if status.sleep_minutes > 0 {
            format!("{} 分钟", status.sleep_minutes)
        } else {
            "—".into()
        };
        // 自定义 DPI 值生效中：显示档位保存值；设备端离开该档后恢复保存值
        let mut st = status;
        if let Some((idx, base)) = self.custom_stage {
            if st.current_dpi_level == idx as i32 {
                if let Some(slot) = st.dpi_levels.get_mut(idx) {
                    *slot = base;
                }
            } else {
                // 设备端物理切换档位：自定义值失效并恢复档位保存值
                if let Some(slot) = st.dpi_levels.get_mut(idx) {
                    *slot = base;
                }
                let levels = st.dpi_levels.clone();
                let cur = st.current_dpi_level;
                self.custom_stage = None;
                self.custom_dpi_text.clear();
                let _ = std::thread::Builder::new().spawn(move || {
                    if let Some(dev) = hid::current_device() {
                        let _ = dev.set_dpi_levels(cur, &levels);
                    }
                });
            }
        }
        self.status = Some(st);
    }

    fn refresh_status(&self, ctx: &ComponentContext<Self>) {
        let _ = ctx.spawn_background(|_| {
            let st = hid::current_device().and_then(|d| d.get_status());
            Msg::StatusLoaded(st)
        });
    }

    fn refresh_side_scroll(&self, ctx: &ComponentContext<Self>) {
        let _ = ctx.spawn_background(|_| {
            let Some(dev) = hid::current_device() else { return Msg::SideScrollLoaded(None) };
            match (dev.get_key_detail(10), dev.get_key_detail(11)) {
                (Ok(k10), Ok(k11)) => {
                    let (rev, sup) = crate::keymap::side_scroll_state(&k10, &k11);
                    Msg::SideScrollLoaded(Some((rev, sup)))
                }
                _ => Msg::SideScrollLoaded(None),
            }
        });
    }

    fn load_devices(&self, ctx: &ComponentContext<Self>) {
        let _ = ctx.spawn_background(|_| Msg::DevicesLoaded(hid::enumerate_devices()));
    }

    pub fn load_keys(&mut self, ctx: &ComponentContext<Self>) {
        self.key_seq = self.key_seq.wrapping_add(1);
        let seq = self.key_seq;
        let _ = ctx.spawn_background(move |_| {
            let Some(dev) = hid::current_device() else { return Msg::KeysLoaded(vec![], seq) };
            let mut indexes: Vec<usize> = crate::keymap::ALL_DEVICE_KEYS.to_vec();
            for extra in dev.get_extra_key_list() {
                if !indexes.contains(&extra) && crate::keymap::is_known_device_key(extra) {
                    indexes.push(extra);
                }
            }
            indexes.retain(|i| crate::keymap::is_known_device_key(*i));
            let mut refused = 0usize;
            let mut answered_none = 0usize;
            let mut keys: Vec<(usize, Option<KeyBinding>)> = Vec::new();
            for i in indexes {
                match dev.get_key_detail(i) {
                    Ok(b) => keys.push((i, Some(b))),
                    Err(e) => {
                        if e.starts_with("refused:") { refused += 1; } else { answered_none += 1; }
                        keys.push((i, None));
                    }
                }
            }
            if keys.iter().all(|(_, b)| b.is_none()) {
                // 全部 E4 02 拒绝 → 休眠；全部超时无应答 → 转发链路未就绪或通道挂起
                let reason = if refused > 0 && answered_none == 0 { "sleep" } else { "noack" };
                return Msg::KeysFailed(reason, seq);
            }
            Msg::KeysLoaded(keys, seq)
        });
    }

    fn apply_settings_to_finder(&self) {
        crate::finder::update_options(crate::finder::FinderOptions::from_settings());
    }

    fn on_session_changed(&mut self, ctx: &ComponentContext<Self>) {
        let was_connected = hid::is_connected();
        self.sync_snapshot();
        self.status = None;
        self.keys.clear();
        self.keys_loaded = false;
        self.key_fail_streak = 0;
        self.status_fail_streak = 0;
        self.key_edits.clear();
        self.key_notice = None;
        self.custom_stage = None;
        self.custom_dpi_text.clear();
        self.side_scroll_reverse = false;
        self.side_scroll_supported = true;
        self.side_scroll_busy = false;
        self.battery_text = "—".into();
        self.battery_pct = None;
        self.battery_charging = false;
        self.sleep_text = "—".into();
        if was_connected {
            self.log(&format!("已连接 {} ({}) / 固件 {}", self.device_name, self.identity, self.firmware));
            self.refresh_status(ctx);
            self.refresh_side_scroll(ctx);
            if self.page == Page::Buttons {
                self.load_keys(ctx);
            }
        } else {
            self.log("设备已断开");
        }
        crate::hostactions::reset_profile_tracker();
    }

    fn load_rules(&mut self) {
        let s = settings::read();
        self.auto_switch = s.app_profile_auto_switch;
        self.rules = s.app_profile_rules.clone();
    }

    fn open_shortcut_dialog_state(&mut self) {
        let s = settings::read();
        let hid = s.find_shortcut_hid as u8;
        let keys = crate::keymap::keys();
        let key_idx = keys.iter().position(|(_, u)| *u == hid);
        let mods = s.find_shortcut_mods;
        self.shortcut_dialog = Some(ShortcutDialogState {
            mods: [
                (mods & 1) != 0,
                (mods & 2) != 0,
                (mods & 4) != 0,
                (mods & 8) != 0,
            ],
            key_idx,
        });
    }
}

impl Component for Root {
    type Input = ();
    type Message = Msg;

    fn create(_input: &(), ctx: &ComponentContext<Self>) -> Self {
        let s = settings::read();
        let auto_switch = s.app_profile_auto_switch;
        let rules = s.app_profile_rules.clone();
        let material = s.material.clone();
        let theme = s.theme.clone();
        let find_enabled = s.find_my_mouse_enabled;
        let find_activation_idx = match s.find_activation.as_str() {
            "leftctrl" => 1,
            "rightctrl" => 2,
            "shortcut" => 3,
            _ => 0,
        };
        let find_radius = s.find_radius.clamp(60, 260) as f64;
        let find_opacity = s.find_opacity.clamp(20, 85) as f64;
        let find_anim = s.find_animation_ms.clamp(0, 800) as f64;
        let find_excluded = s.find_excluded_apps.join("\n");
        let minimize_to_tray = s.minimize_to_tray;
        let osd_enabled = s.osd_enabled;
        let lock_primary_buttons = s.lock_primary_buttons;
        drop(s);

        let mut root = Self {
            page: Page::Device,
            hwnd: 0,
            connected: false,
            device_name: String::new(),
            firmware: "—".into(),
            identity: "—".into(),
            path: String::new(),
            mode: ConnectionMode::Unknown,
            devices: Vec::new(),
            selected_device: 0,
            status: None,
            log: Vec::new(),
            devices_loading: false,
            custom_dpi_text: String::new(),
            custom_stage: None,
            dpi_dialog: None,
            dpi_busy: false,
            keys: Vec::new(),
            keys_loaded: false,
            buttons_part: 0,
            key_edits: Vec::new(),
            key_seq: 0,
            key_fail_streak: 0,
            status_fail_streak: 0,
            key_notice: None,
            auto_switch,
            rules,
            rule_process: String::new(),
            rule_profile: 0,
            pointer_speed: crate::win32::get_pointer_speed() as f64,
            pointer_accel: crate::win32::get_pointer_accel(),
            wheel_lines: crate::win32::get_wheel_lines() as f64,
            minimize_to_tray,
            autostart: crate::win32::autostart_enabled(),
            osd_enabled,
            lock_primary_buttons,
            side_scroll_reverse: false,
            side_scroll_supported: true,
            side_scroll_busy: false,
            find_enabled,
            find_activation_idx,
            find_radius,
            find_opacity,
            find_anim,
            find_excluded,
            shortcut_dialog: None,
            material,
            theme,
            action_dialog: None,
            battery_text: "—".into(),
            battery_pct: None,
            battery_charging: false,
            sleep_text: "—".into(),
            diag_raw_status: "—".into(),
            diag_raw_rate: "—".into(),
            version_clicks: 0,
            dev_mode: false,
            page_anim_step: 0,
            page_anim_seq: 0,
            window_width: 1220.0,
        };
        root.sync_snapshot();
        root.listen(ctx);
        root.load_devices(ctx);
        let _ = ctx.run_window(|handle| Msg::GotHwnd(handle.as_raw() as isize));
        start_device_watcher();
        root
    }

    fn update(&mut self, message: Msg, ctx: &ComponentContext<Self>) {
        match message {
            Msg::Noop => {}
            Msg::App(ev) => {
                // 切页过渡期间跳过高频后台刷新，避免视图树重建打断合成器动画
                let skip = (self.page_anim_step == 1 || self.page_anim_step == 2)
                    && matches!(ev, AppEvent::WheelTick | AppEvent::DevicePush | AppEvent::ProfileChanged);
                if !skip {
                match ev {
                    AppEvent::ShowWindow => show_main_window(),
                    AppEvent::ExitApp => exit_app(),
                    AppEvent::TriggerFinder => crate::finder::trigger(),
                    AppEvent::DevicePush => {
                        self.refresh_status(ctx);
                    }
                    AppEvent::SessionChanged => {
                        self.on_session_changed(ctx);
                    }
                    AppEvent::ProfileChanged => {
                        if self.connected && self.page == Page::Profiles {
                            self.refresh_status(ctx);
                        }
                    }
                    AppEvent::DevicesChanged => {
                        self.load_devices(ctx);
                    }
                    AppEvent::WheelTick => {}
                }
                }
                self.listen(ctx);
            }
            Msg::GotHwnd(h) => {
                self.hwnd = h;
                install_subclass(h);
            }
            Msg::WindowSized(w) => {
                self.window_width = w;
            }
            Msg::Nav(tag) => {
                if let Some(tag) = tag {
                    if let Some(page) = Page::from_tag(&tag) {
                        if self.page != page {
                            self.page = page;
                            self.start_page_animation(ctx);
                            match page {
                                Page::Dpi => {
                                    if self.connected && self.status.is_none() {
                                        self.refresh_status(ctx);
                                    }
                                }
                                Page::Buttons => {
                                    if self.connected && !self.keys_loaded {
                                        self.load_keys(ctx);
                                    }
                                }
                                Page::Profiles => {
                                    self.load_rules();
                                    if self.connected {
                                        self.refresh_status(ctx);
                                    }
                                }
                                Page::Device => {
                                    if self.connected {
                                        self.refresh_status(ctx);
                                    }
                                }
                                Page::Settings => {
                                    if self.connected {
                                        self.refresh_side_scroll(ctx);
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            Msg::VersionClick => {
                self.version_clicks += 1;
                if self.version_clicks >= 5 {
                    self.version_clicks = 0;
                    self.dev_mode = !self.dev_mode;
                    if !self.dev_mode && self.page == Page::Diag {
                        self.page = Page::Device;
                        self.start_page_animation(ctx);
                    }
                }
            }
            Msg::PageAnimStep(step, seq) => {
                if seq == self.page_anim_seq {
                    self.page_anim_step = step;
                }
            }
            // ---------- 设备页 ----------
            Msg::DevicesLoaded(list) => {
                let sel = list
                    .iter()
                    .position(|d| d.mode == ConnectionMode::Wired)
                    .unwrap_or(0);
                self.devices = list;
                self.selected_device = sel.min(self.devices.len().saturating_sub(1));
                self.devices_loading = false;
            }
            Msg::RefreshDevices => {
                self.load_devices(ctx);
            }
            Msg::ConnectSelected => {
                if let Some(info) = self.devices.get(self.selected_device).cloned() {
                    if self.connected {
                        hid::disconnect();
                    }
                    self.log(&format!("正在连接 {} …", info.name));
                    let _ = ctx.spawn_background(move |_| Msg::ConnectDone(hid::connect(&info)));
                }
            }
            Msg::ConnectDevice(i) => {
                if i < self.devices.len() {
                    self.selected_device = i;
                    if let Some(info) = self.devices.get(i).cloned() {
                        if self.connected {
                            hid::disconnect();
                        }
                        self.log(&format!("正在连接 {} …", info.name));
                        let _ = ctx.spawn_background(move |_| Msg::ConnectDone(hid::connect(&info)));
                    }
                }
            }
            Msg::ConnectDone(res) => {
                match res {
                    Ok(()) => {
                        self.log("连接成功");
                    }
                    Err(e) => {
                        self.log(&format!("连接失败：{}", e));
                    }
                }
                self.sync_snapshot();
                if self.connected {
                    self.refresh_status(ctx);
                    self.refresh_side_scroll(ctx);
                    if self.page == Page::Buttons {
                        self.load_keys(ctx);
                    }
                }
            }
            Msg::DisconnectDevice => {
                hid::disconnect();
                self.sync_snapshot();
                self.status = None;
                self.keys.clear();
            }
            Msg::StatusLoaded(st) => {
                if self.connected {
                    if let Some(status) = st {
                        self.status_fail_streak = 0;
                        self.apply_status(status);
                    } else {
                        // 状态暂时读不到（鼠标休眠或转发未就绪）时保留上次电量，图标不消失
                        self.status_fail_streak = self.status_fail_streak.saturating_add(1);
                        let delay = if self.status_fail_streak <= 5 { 1200 } else { 4000 };
                        let _ = ctx.spawn_background(move |_| {
                            std::thread::sleep(std::time::Duration::from_millis(delay));
                            Msg::StatusLoaded(hid::current_device().and_then(|d| d.get_status()))
                        });
                    }
                } else {
                    self.status_fail_streak = 0;
                    self.status = None;
                }
                self.dpi_busy = false;
            }
            Msg::RefreshStatus => {
                if self.connected {
                    self.refresh_status(ctx);
                }
            }
            // ---------- DPI 页 ----------
            Msg::DpiText(text) => {
                self.custom_dpi_text = text;
            }
            Msg::ApplyCustomDpi => {
                let Some(status) = self.status.clone() else { return };
                let Ok(input) = self.custom_dpi_text.trim().parse::<i32>() else { return };
                if self.dpi_busy {
                    return;
                }
                let step = if status.dpi_step > 0 { status.dpi_step } else { 50 };
                let max = if status.max_dpi > 0 { status.max_dpi } else { 6000 };
                let value = (((input as f64 / step as f64).round() as i32) * step).clamp(50, max);
                let idx = status.current_dpi_level.max(0) as usize;
                let Some(base) = status.dpi_levels.get(idx).copied() else { return };
                self.custom_stage = Some((idx, base));
                let mut levels = status.dpi_levels.clone();
                levels[idx] = value;
                crate::osd::show_dpi(value, status.current_polling_rate());
                self.dpi_busy = true;
                let _ = ctx.spawn_background(move |_| {
                    if let Some(dev) = hid::current_device() {
                        let _ = dev.set_dpi_levels(idx as i32, &levels);
                    }
                    Msg::StatusLoaded(hid::current_device().and_then(|d| d.get_status()))
                });
            }
            Msg::OpenDpiDialog => {
                let Some(status) = &self.status else { return };
                if self.dpi_dialog.as_ref().is_some_and(|d| d.phase != DpiDialogPhase::Closing) {
                    return;
                }
                self.dpi_dialog = Some(DpiDialogState {
                    values: status.dpi_levels.iter().map(|v| v.to_string()).collect(),
                    phase: DpiDialogPhase::Opening,
                    primary: false,
                });
                // 先以起始状态（透明、下移 20px）提交一帧，再切换到终态触发隐式过渡动画。
                let _ = ctx.spawn_background(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(24));
                    Msg::DpiDialogEnter
                });
            }
            Msg::DpiDraft(i, text) => {
                if let Some(d) = self.dpi_dialog.as_mut() {
                    if i < d.values.len() {
                        d.values[i] = text;
                    }
                }
            }
            Msg::DpiDialogEnter => {
                if let Some(d) = self.dpi_dialog.as_mut() {
                    if d.phase == DpiDialogPhase::Opening {
                        d.phase = DpiDialogPhase::Open;
                    }
                }
            }
            Msg::DpiDialogDismiss(primary) => {
                if let Some(d) = self.dpi_dialog.as_mut() {
                    if d.phase != DpiDialogPhase::Closing {
                        d.phase = DpiDialogPhase::Closing;
                        d.primary = primary;
                        let _ = ctx.spawn_background(|_| {
                            std::thread::sleep(std::time::Duration::from_millis(320));
                            Msg::DpiDialogFinished
                        });
                    }
                }
            }
            Msg::DpiDialogFinished => {
                let dialog = self.dpi_dialog.take();
                let Some(d) = dialog else { return };
                if !d.primary {
                    return;
                }
                if self.dpi_busy {
                    return;
                }
                let Some(status) = self.status.clone() else { return };
                let step = if status.dpi_step > 0 { status.dpi_step } else { 50 };
                let max = if status.max_dpi > 0 { status.max_dpi } else { 6000 };
                let mut levels = status.dpi_levels.clone();
                for (i, slot) in levels.iter_mut().enumerate() {
                    if let Some(text) = d.values.get(i) {
                        if let Ok(v) = text.trim().parse::<f64>() {
                            let iv = ((v / step as f64).round() as i32) * step;
                            *slot = iv.clamp(50, max);
                        }
                    }
                }
                let cur = status.current_dpi_level;
                self.custom_stage = None;
                self.custom_dpi_text.clear();
                crate::osd::show_dpi(
                    levels.get(cur.max(0) as usize).copied().unwrap_or(0),
                    status.current_polling_rate(),
                );
                self.dpi_busy = true;
                let _ = ctx.spawn_background(move |_| {
                    if let Some(dev) = hid::current_device() {
                        let _ = dev.set_dpi_levels(cur, &levels);
                    }
                    Msg::StatusLoaded(hid::current_device().and_then(|d| d.get_status()))
                });
            }
            Msg::SelectStage(idx) => {
                if self.dpi_busy {
                    return;
                }
                let Some(status) = self.status.clone() else { return };
                if idx >= status.dpi_levels.len() {
                    return;
                }
                if idx as i32 == status.current_dpi_level && self.custom_stage.is_none() {
                    return;
                }
                self.custom_stage = None;
                self.custom_dpi_text.clear();
                let levels = status.dpi_levels.clone();
                crate::osd::show_dpi(levels[idx], status.current_polling_rate());
                let optimistic = MouseStatus { current_dpi_level: idx as i32, ..status };
                self.status = Some(optimistic);
                self.dpi_busy = true;
                let _ = ctx.spawn_background(move |_| {
                    if let Some(dev) = hid::current_device() {
                        let _ = dev.set_dpi_levels(idx as i32, &levels);
                    }
                    Msg::StatusLoaded(hid::current_device().and_then(|d| d.get_status()))
                });
            }
            Msg::SelectRate(gear) => {
                if self.dpi_busy {
                    return;
                }
                let Some(status) = self.status.clone() else { return };
                if gear as i32 == status.current_polling_gear {
                    return;
                }
                let gears = status.polling_gears.clone();
                if !gears.iter().any(|g| *g == gear as i32) {
                    return;
                }
                let optimistic = MouseStatus { current_polling_gear: gear as i32, ..status };
                crate::osd::show_rate(optimistic.current_polling_rate());
                self.status = Some(optimistic);
                self.dpi_busy = true;
                let _ = ctx.spawn_background(move |_| {
                    if let Some(dev) = hid::current_device() {
                        let _ = dev.set_polling_gear(gear as i32, &gears);
                    }
                    Msg::StatusLoaded(hid::current_device().and_then(|d| d.get_status()))
                });
            }
            // ---------- 按键页 ----------
            Msg::ReadKeys => {
                self.key_fail_streak = 0;
                if self.connected {
                    self.load_keys(ctx);
                }
            }
            Msg::KeysLoaded(v, seq) => {
                if seq != self.key_seq {
                    return;
                }
                self.keys = v;
                self.keys_loaded = true;
                self.key_fail_streak = 0;
                self.key_notice = None;
                self.key_edits = self
                    .keys
                    .iter()
                    .map(|(i, b)| buttons::build_key_edit(*i, b.as_ref()))
                    .collect();
            }
            Msg::KeysFailed(reason, seq) => {
                if seq != self.key_seq {
                    return;
                }
                // 鼠标休眠时接收器回 E4 02 拒绝；转发链路未就绪或通道挂起时完全无应答
                self.keys_loaded = false;
                self.key_edits.clear();
                self.key_fail_streak = self.key_fail_streak.saturating_add(1);
                self.key_notice = Some(if reason == "sleep" {
                    "读取按键失败：鼠标休眠中，移动鼠标唤醒后会自动重新读取".into()
                } else {
                    "未收到鼠标应答：请将鼠标电源开关关闭再打开让鼠标重新连接（会自动重读；拔插接收器通常无效）".into()
                });
                // 前几次 1.2s 快重试，持续无应答退到 5s 慢重试，避免空转刷请求
                let delay = if self.key_fail_streak <= 6 { 1200 } else { 5000 };
                let _ = ctx.spawn_background(move |_| {
                    std::thread::sleep(std::time::Duration::from_millis(delay));
                    Msg::KeysRetry(seq)
                });
            }
            Msg::KeysRetry(seq) => {
                if seq == self.key_seq && self.connected && !self.keys_loaded && self.page == Page::Buttons {
                    self.load_keys(ctx);
                }
            }
            Msg::KeysApplied(v, ok, verified, seq) => {
                if seq != self.key_seq {
                    return;
                }
                let Some((index, read)) = v.first().map(|(i, b)| (*i, b.clone())) else { return };
                if read.is_some() {
                    // 只合并本次回读的按键，其他键位保持原值
                    if let Some(entry) = self.keys.iter_mut().find(|(i, _)| *i == index) {
                        entry.1 = read.clone();
                    } else {
                        self.keys.push((index, read.clone()));
                    }
                    self.keys_loaded = true;
                }
                if ok && verified {
                    // 回读确认已生效：保留当前下拉/修饰键编辑状态
                    self.key_notice = None;
                } else if ok && read.is_none() {
                    // 写入应答成功但回读超时（如鼠标刚休眠）：不误报失败、不回退下拉
                    self.key_notice =
                        Some("已写入，但回读超时；请移动鼠标后点击「读取按键」确认".into());
                } else if ok {
                    // 设备应答成功但回读不一致：仅将该键下拉回退为设备当前值
                    self.key_notice =
                        Some("写入未生效：设备回读与所选功能不一致，已恢复为设备当前值".into());
                    let current = self.keys.iter().find(|(i, _)| *i == index).and_then(|(_, b)| b.as_ref());
                    if let Some(edit) = self.key_edits.iter_mut().find(|e| e.index == index) {
                        *edit = buttons::build_key_edit(index, current);
                    }
                } else {
                    self.key_notice = Some("写入失败：请移动鼠标将其唤醒后重试".into());
                    let current = self.keys.iter().find(|(i, _)| *i == index).and_then(|(_, b)| b.as_ref());
                    if let Some(edit) = self.key_edits.iter_mut().find(|e| e.index == index) {
                        *edit = buttons::build_key_edit(index, current);
                    }
                }
            }
            Msg::SelectButtonPart(part) => {
                self.buttons_part = part;
            }
            Msg::HitButtonImage(x, y) => {
                if let Some(part) = keyshape::hit_part(x, y) {
                    self.buttons_part = part;
                }
            }
            // 左侧面板内联编辑：功能类型下拉（选项下标为当前按键过滤后的本地下标）
            Msg::KeyTypeChanged(index, ty) => {
                let Some(local) = ty else { return };
                if self.lock_primary_buttons && crate::keymap::is_locked_device_key(index) {
                    return;
                }
                let Some(ty) = buttons::global_type_index(index, local) else { return };
                if ty >= buttons::KEY_TYPES.len() {
                    return;
                }
                if crate::keymap::is_primary_device_key(index)
                    && buttons::kind_of(ty) == "disable"
                {
                    return;
                }
                let has_opts = !buttons::key_dialog_options(ty).is_empty();
                let binding = {
                    let Some(d) = self.key_edits.iter_mut().find(|e| e.index == index) else { return };
                    if d.type_idx == ty {
                        return;
                    }
                    d.type_idx = ty;
                    d.opt_idx = None;
                    d.mods = [false; 4];
                    // 无需参数的类型（查找我的鼠标 / 禁用 / 默认）直接生效；
                    // 需要参数的类型等待用户在第二级下拉中选定后再写入。
                    if has_opts {
                        None
                    } else {
                        buttons::resolve_key_edit(d)
                    }
                };
                if let Some(binding) = binding {
                    self.apply_key_binding(ctx, index, binding);
                }
            }
            // 参数下拉（鼠标功能 / 按键 / 多媒体 / 动作 / 配置档 / 智能操作）
            Msg::KeyOptionChanged(index, opt) => {
                let Some(opt) = opt else { return };
                if self.lock_primary_buttons && crate::keymap::is_locked_device_key(index) {
                    return;
                }
                let binding = {
                    let Some(d) = self.key_edits.iter_mut().find(|e| e.index == index) else { return };
                    if d.opt_idx == Some(opt) {
                        return;
                    }
                    d.opt_idx = Some(opt);
                    buttons::resolve_key_edit(d)
                };
                if let Some(binding) = binding {
                    self.apply_key_binding(ctx, index, binding);
                }
            }
            // 键盘按键的修饰键切换
            Msg::KeyModToggled(index, m, on) => {
                if m >= 4 {
                    return;
                }
                if self.lock_primary_buttons && crate::keymap::is_locked_device_key(index) {
                    return;
                }
                let binding = {
                    let Some(d) = self.key_edits.iter_mut().find(|e| e.index == index) else { return };
                    if d.mods[m] == on {
                        return;
                    }
                    d.mods[m] = on;
                    if buttons::kind_of(d.type_idx) != "keyboard" || d.opt_idx.is_none() {
                        return;
                    }
                    buttons::resolve_key_edit(d)
                };
                if let Some(binding) = binding {
                    self.apply_key_binding(ctx, index, binding);
                }
            }
            // ---------- 配置档 ----------
            Msg::SwitchProfile(index) => {
                let Some(status) = self.status.clone() else { return };
                if index as i32 == status.current_profile {
                    return;
                }
                if !status.profile_support {
                    return;
                }
                self.status = Some(MouseStatus { current_profile: index as i32, ..status });
                crate::osd::show_profile(index as i32 + 1, "已切换配置档");
                let _ = ctx.spawn_background(move |_| {
                    if let Some(dev) = hid::current_device() {
                        let _ = dev.set_profile(index as i32);
                    }
                    Msg::StatusLoaded(hid::current_device().and_then(|d| d.get_status()))
                });
            }
            Msg::AutoSwitchToggled(on) => {
                self.auto_switch = on;
                settings::write().app_profile_auto_switch = on;
                settings::save();
                crate::hostactions::reset_profile_tracker();
            }
            Msg::RuleProcessChanged(text) => {
                self.rule_process = text;
            }
            Msg::RuleProfileChanged(idx) => {
                if let Some(i) = idx {
                    self.rule_profile = i;
                }
            }
            Msg::AddRule => {
                let proc_name = self.rule_process.trim().to_string();
                if proc_name.is_empty() {
                    return;
                }
                let mut p = proc_name.to_ascii_lowercase();
                if !p.ends_with(".exe") {
                    p.push_str(".exe");
                }
                let profile = self.rule_profile.min(15) as i32;
                {
                    let mut s = settings::write();
                    s.app_profile_rules.retain(|r| {
                        let mut rp = r.process.trim().to_ascii_lowercase();
                        if !rp.ends_with(".exe") {
                            rp.push_str(".exe");
                        }
                        rp != p
                    });
                    s.app_profile_rules.push(AppProfileRule { process: proc_name.clone(), profile });
                }
                settings::save();
                self.rule_process.clear();
                self.load_rules();
                crate::hostactions::reset_profile_tracker();
            }
            Msg::RemoveRule(i) => {
                {
                    let mut s = settings::write();
                    if i < s.app_profile_rules.len() {
                        s.app_profile_rules.remove(i);
                    }
                }
                settings::save();
                self.load_rules();
                crate::hostactions::reset_profile_tracker();
            }
            // ---------- 鼠标设置 ----------
            Msg::DebounceSet(ms, on) => {
                if !on {
                    return;
                }
                let Some(status) = self.status.clone() else { return };
                if status.debounce_ms == ms {
                    return;
                }
                self.status = Some(MouseStatus { debounce_ms: ms, ..status });
                let _ = ctx.spawn_background(move |_| {
                    if let Some(dev) = hid::current_device() {
                        let _ = dev.set_debounce(ms);
                    }
                    Msg::StatusLoaded(hid::current_device().and_then(|d| d.get_status()))
                });
            }
            Msg::SensorToggled(which, on) => {
                let Some(status) = self.status.clone() else { return };
                let mut next = status.clone();
                match which {
                    0 => next.ripple = on,
                    1 => next.angle_snap = on,
                    2 => next.motion_sync = on,
                    3 => next.scroll_dir_reverse = on,
                    _ => return,
                }
                if (which == 0 && status.ripple == on)
                    || (which == 1 && status.angle_snap == on)
                    || (which == 2 && status.motion_sync == on)
                    || (which == 3 && status.scroll_dir_reverse == on)
                {
                    return;
                }
                self.status = Some(next.clone());
                let _ = ctx.spawn_background(move |_| {
                    if let Some(dev) = hid::current_device() {
                        let _ = dev.set_sensor_features(
                            next.lod,
                            next.ripple,
                            next.angle_snap,
                            next.motion_sync,
                            next.scroll_dir_reverse,
                            next.fps20k,
                        );
                    }
                    Msg::StatusLoaded(hid::current_device().and_then(|d| d.get_status()))
                });
            }
            Msg::SideScrollToggled(on) => {
                if !self.connected || self.side_scroll_busy || !self.side_scroll_supported {
                    return;
                }
                if self.side_scroll_reverse == on {
                    return;
                }
                self.side_scroll_busy = true;
                let _ = ctx.spawn_background(move |_| {
                    let Some(dev) = hid::current_device() else {
                        return Msg::SideScrollApplied(false, on);
                    };
                    let (Ok(k10), Ok(k11)) = (dev.get_key_detail(10), dev.get_key_detail(11)) else {
                        return Msg::SideScrollApplied(false, on);
                    };
                    let (_, supported) = crate::keymap::side_scroll_state(&k10, &k11);
                    if !supported {
                        return Msg::SideScrollApplied(false, on);
                    }
                    // 反转 = 交换物理左/右滚动键的功能；关闭时恢复原厂默认（10=默认向右滚动，11=向左滚动）
                    let ok = if on {
                        let a = dev.set_key(11, &KeyBinding::from_mouse(crate::keymap::MOUSE_SCROLL_RIGHT));
                        let b = dev.set_key(10, &KeyBinding::from_mouse(crate::keymap::MOUSE_SCROLL_LEFT));
                        a && b
                    } else {
                        let a = dev.set_key(11, &KeyBinding::from_mouse(crate::keymap::MOUSE_SCROLL_LEFT));
                        let b = dev.set_key(10, &KeyBinding::unassigned());
                        a && b
                    };
                    Msg::SideScrollApplied(ok, on)
                });
            }
            Msg::SideScrollApplied(_ok, _want) => {
                self.side_scroll_busy = false;
                // 不直接信任写入结果，统一回读设备上的实际键位状态
                self.refresh_side_scroll(ctx);
            }
            Msg::SideScrollLoaded(state) => {
                if let Some((reverse, supported)) = state {
                    self.side_scroll_reverse = reverse;
                    self.side_scroll_supported = supported;
                }
            }
            Msg::PointerSpeedChanged(v) => {
                let speed = v.round().clamp(1.0, 20.0) as i32;
                if speed != self.pointer_speed.round() as i32 {
                    self.pointer_speed = speed as f64;
                    crate::win32::set_pointer_speed(speed);
                }
            }
            Msg::PointerAccelToggled(on) => {
                if self.pointer_accel != on {
                    self.pointer_accel = on;
                    crate::win32::set_pointer_accel(on);
                }
            }
            Msg::WheelLinesChanged(v) => {
                let lines = v.round().clamp(1.0, 15.0) as i32;
                if lines != self.wheel_lines.round() as i32 {
                    self.wheel_lines = lines as f64;
                    crate::win32::set_wheel_lines(lines);
                }
            }
            Msg::MinimizeToTrayToggled(on) => {
                self.minimize_to_tray = on;
                settings::write().minimize_to_tray = on;
                settings::save();
            }
            Msg::PrimaryLockToggled(on) => {
                if self.lock_primary_buttons != on {
                    self.lock_primary_buttons = on;
                    settings::write().lock_primary_buttons = on;
                    settings::save();
                    self.key_notice = None;
                }
            }
            Msg::AutoStartToggled(on) => {
                crate::win32::set_autostart(on);
                let actual = crate::win32::autostart_enabled();
                self.autostart = actual;
            }
            Msg::OsdToggled(on) => {
                self.osd_enabled = on;
                settings::write().osd_enabled = on;
                settings::save();
                if on {
                    crate::osd::show("屏幕提示已开启", "已开启");
                }
            }
            // ---------- 查找我的鼠标 ----------
            Msg::FindEnabledToggled(on) => {
                self.find_enabled = on;
                settings::write().find_my_mouse_enabled = on;
                settings::save();
                self.apply_settings_to_finder();
            }
            Msg::FindActivationChanged(idx) => {
                let i = idx.unwrap_or(0);
                let name = match i {
                    1 => "leftctrl",
                    2 => "rightctrl",
                    3 => "shortcut",
                    _ => "shake",
                };
                if self.find_activation_idx != i {
                    self.find_activation_idx = i;
                    settings::write().find_activation = name.into();
                    settings::save();
                    self.apply_settings_to_finder();
                }
            }
            Msg::FindRadiusChanged(v) => {
                let r = ((v / 10.0).round() * 10.0).clamp(60.0, 260.0) as i32;
                if r != self.find_radius.round() as i32 {
                    self.find_radius = r as f64;
                    settings::write().find_radius = r;
                    settings::save();
                    self.apply_settings_to_finder();
                }
            }
            Msg::FindOpacityChanged(v) => {
                let o = ((v / 5.0).round() * 5.0).clamp(20.0, 85.0) as i32;
                if o != self.find_opacity.round() as i32 {
                    self.find_opacity = o as f64;
                    settings::write().find_opacity = o;
                    settings::save();
                    self.apply_settings_to_finder();
                }
            }
            Msg::FindAnimChanged(v) => {
                let a = ((v / 50.0).round() * 50.0).clamp(0.0, 800.0) as i32;
                if a != self.find_anim.round() as i32 {
                    self.find_anim = a as f64;
                    settings::write().find_animation_ms = a;
                    settings::save();
                    self.apply_settings_to_finder();
                }
            }
            Msg::FindExcludedChanged(text) => {
                self.find_excluded = text;
            }
            Msg::FindExcludedApply => {
                let mut apps: Vec<String> = Vec::new();
                for line in self.find_excluded.split(['\r', '\n']) {
                    let t = line.trim();
                    if !t.is_empty() && !apps.iter().any(|a| a.eq_ignore_ascii_case(t)) {
                        apps.push(t.to_string());
                    }
                }
                settings::write().find_excluded_apps = apps.clone();
                settings::save();
                self.find_excluded = apps.join("\n");
                self.apply_settings_to_finder();
            }
            Msg::OpenShortcutDialog => {
                self.open_shortcut_dialog_state();
            }
            Msg::ShortcutModToggled(i, on) => {
                if let Some(d) = self.shortcut_dialog.as_mut() {
                    if i < 4 {
                        d.mods[i] = on;
                    }
                }
            }
            Msg::ShortcutKeyChanged(idx) => {
                if let Some(d) = self.shortcut_dialog.as_mut() {
                    d.key_idx = idx;
                }
            }
            Msg::ShortcutDialogClosed(result) => {
                let dialog = self.shortcut_dialog.take();
                if result != ContentDialogResult::Primary {
                    return;
                }
                let Some(d) = dialog else { return };
                let Some(key_idx) = d.key_idx else { return };
                let mut mods = 0i32;
                for (i, on) in d.mods.iter().enumerate() {
                    if *on {
                        mods |= 1 << i;
                    }
                }
                if mods == 0 {
                    return;
                }
                let keys = crate::keymap::keys();
                let Some((_, hid_usage)) = keys.get(key_idx) else { return };
                let old_mods;
                let old_hid;
                {
                    let mut s = settings::write();
                    old_mods = s.find_shortcut_mods;
                    old_hid = s.find_shortcut_hid;
                    if old_mods == mods && old_hid == *hid_usage as i32 {
                        return;
                    }
                    s.find_shortcut_mods = mods;
                    s.find_shortcut_hid = *hid_usage as i32;
                }
                settings::save();
                self.apply_settings_to_finder();
                let new_binding = settings::find_binding();
                // 已绑定到「查找我的鼠标」的设备按键同步更新为新快捷键
                let _ = ctx.spawn_background(move |_| {
                    let Some(dev) = hid::current_device() else { return Msg::Noop };
                    let old = KeyBinding::keyboard(old_mods as u8, old_hid as u8);
                    let lock_primary = settings::read().lock_primary_buttons;
                    for index in [5usize, 10, 11, 13, 14] {
                        // 核心按键锁定时不改写滚轮上/下滚动
                        if lock_primary && crate::keymap::is_locked_device_key(index) {
                            continue;
                        }
                        if let Some(cur) = dev.get_key(index) {
                            if cur.func == old.func && cur.data == old.data {
                                let _ = dev.set_key(index, &new_binding);
                            }
                        }
                    }
                    Msg::Noop
                });
            }
            Msg::PreviewFinder => {
                self.apply_settings_to_finder();
                crate::finder::trigger();
            }
            // ---------- 外观 ----------
            Msg::SetMaterial(m) => {
                if self.material != m {
                    self.material = m.clone();
                    settings::write().material = m;
                    settings::save();
                }
            }
            Msg::SetTheme(t) => {
                if self.theme != t {
                    self.theme = t.clone();
                    settings::write().theme = t;
                    settings::save();
                }
            }
            Msg::OpenConfigFolder => {
                let dir = settings::config_dir();
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::process::Command::new("explorer.exe").arg(&dir).spawn();
            }
            // ---------- 智能操作 ----------
            Msg::OpenActionDialog(edit) => {
                let s = settings::read();
                if let Some(idx) = edit {
                    if let Some(a) = s.host_actions.get(idx) {
                        let kind_idx = smart::ACTION_KINDS
                            .iter()
                            .position(|(_, k)| *k == a.kind)
                            .unwrap_or(0);
                        self.action_dialog = Some(ActionDialogState {
                            edit: Some(idx),
                            name: a.name.clone(),
                            kind_idx,
                            value: a.value.clone(),
                        });
                    }
                } else if s.host_actions.len() < settings::HOST_ACTION_MAX_SLOTS {
                    self.action_dialog = Some(ActionDialogState {
                        edit: None,
                        name: String::new(),
                        kind_idx: 0,
                        value: String::new(),
                    });
                }
            }
            Msg::ActionNameChanged(t) => {
                if let Some(d) = self.action_dialog.as_mut() {
                    d.name = t;
                }
            }
            Msg::ActionKindChanged(idx) => {
                if let (Some(d), Some(i)) = (self.action_dialog.as_mut(), idx) {
                    if i < smart::ACTION_KINDS.len() {
                        d.kind_idx = i;
                    }
                }
            }
            Msg::ActionValueChanged(t) => {
                if let Some(d) = self.action_dialog.as_mut() {
                    d.value = t;
                }
            }
            Msg::ActionDialogClosed(result) => {
                let dialog = self.action_dialog.take();
                if result != ContentDialogResult::Primary {
                    return;
                }
                let Some(d) = dialog else { return };
                let name = d.name.trim().to_string();
                let value = d.value.trim().to_string();
                if name.is_empty() || value.is_empty() {
                    return;
                }
                let kind = smart::ACTION_KINDS
                    .get(d.kind_idx)
                    .map(|(_, k)| k.to_string())
                    .unwrap_or_else(|| "launch".into());
                {
                    let mut s = settings::write();
                    if let Some(idx) = d.edit {
                        if let Some(a) = s.host_actions.get_mut(idx) {
                            a.name = name;
                            a.kind = kind;
                            a.value = value;
                        }
                    } else {
                        if s.host_actions.len() >= settings::HOST_ACTION_MAX_SLOTS {
                            return;
                        }
                        s.host_actions.push(settings::HostActionDef {
                            id: settings::new_id(),
                            name,
                            kind,
                            value,
                        });
                    }
                }
                settings::save();
                crate::hostactions::update_host_actions();
            }
            Msg::DeleteAction(idx) => {
                {
                    let mut s = settings::write();
                    if idx < s.host_actions.len() {
                        s.host_actions.remove(idx);
                    }
                }
                settings::save();
                crate::hostactions::update_host_actions();
            }
            // ---------- 诊断 ----------
            Msg::DiagRawStatus => {
                if let Some(dev) = hid::current_device() {
                    let s = dev.get_dpi_raw();
                    self.diag_raw_status = s;
                }
                let _ = ctx.spawn_background(|_| {
                    let s = hid::current_device().map(|d| d.get_dpi_raw()).unwrap_or_else(|| "—".into());
                    Msg::DiagStatusRaw(s)
                });
            }
            Msg::DiagRawRate => {
                if let Some(dev) = hid::current_device() {
                    let s = dev.get_polling_rate_raw();
                    self.diag_raw_rate = s;
                }
                let _ = ctx.spawn_background(|_| {
                    let s = hid::current_device().map(|d| d.get_polling_rate_raw()).unwrap_or_else(|| "—".into());
                    Msg::DiagRateRaw(s)
                });
            }
            Msg::DiagStatusRaw(s) => {
                self.diag_raw_status = s;
            }
            Msg::DiagRateRaw(s) => {
                self.diag_raw_rate = s;
            }
            Msg::ClearLog => {
                self.log.clear();
            }
        }
    }

    fn view(&self, _input: &(), ctx: &mut ViewContext<Self>) -> View {
        ctx.on_window_size(ctx.callback(|size: WindowSize| Msg::WindowSized(size.width)));
        let backdrop = match self.material.as_str() {
            "micaalt" => SystemBackdrop::MicaAlt,
            "acrylic" => SystemBackdrop::Acrylic,
            _ => SystemBackdrop::Mica,
        };
        let theme = match self.theme.as_str() {
            "light" => WindowTheme::Light,
            "dark" => WindowTheme::Dark,
            _ => WindowTheme::System,
        };
        ctx.window_visuals(
            WindowVisuals::new()
                .backdrop(backdrop)
                .client_size(1220.0, 820.0)
                .icon(asset("app.ico").to_string_lossy().to_string())
                .theme(theme),
        );
        ctx.window_title("Wukong Evo");

        let page_view: View = match self.page {
            Page::Device => self.view_device(ctx),
            Page::Dpi => self.view_dpi(ctx),
            Page::Buttons => self.view_buttons(ctx),
            Page::Profiles => self.view_profiles(ctx),
            Page::Settings => self.view_settings(ctx),
            Page::Smart => self.view_smart(ctx),
            Page::Finder => self.view_finder(ctx),
            Page::Appearance => self.view_appearance(ctx),
            Page::About => self.view_about(ctx),
            Page::Diag => self.view_diag(ctx),
        };
        // 页面切换：单次原生 Vector3Transition 位移（12px -> 0，200ms），
        // 不透明度恒定 1.0；transition 先于 translation 声明，保证隐式过渡生效。
        // 切页过渡：用 keyed 子节点 + WinUI 原生 EntranceThemeTransition，
        // 每次切换页面都会生成新元素并触发一次平滑滑入，稳定不丢帧。
        let mut content_with_dialogs: View = Grid::new()
            .children_transitions([ThemeTransition::Entrance])
            .keyed_children([keyed(self.page.tag(), page_view)])
            .into();
        if self.shortcut_dialog.is_some() {
            content_with_dialogs = content_with_dialogs.content_dialog(self.build_shortcut_dialog(ctx));
        }
        if self.action_dialog.is_some() {
            content_with_dialogs = content_with_dialogs.content_dialog(self.build_action_dialog(ctx));
        }

        let nav = self.build_nav(content_with_dialogs, ctx);

        // DPI 弹窗为窗口内的 Fluent 覆盖层（覆盖整个内容区，含侧栏）。
        let body_content: View = if self.dpi_dialog.is_some() {
            Grid::new()
                .children((nav, self.build_dpi_overlay(ctx)))
                .into()
        } else {
            Grid::new().children((nav,)).into()
        };
        let body = Border::new()
            .grid_row(1)
            .background(Color::transparent())
            .content(body_content);

        let title_icon = Icon::image_file(asset("app.ico"))
            .unwrap_or_else(|_| Icon::font("\u{E962}"));
        let title_bar = TitleBar::new()
            .title("Wukong Evo")
            .subtitle(if self.connected {
                self.device_name.clone()
            } else {
                "未连接设备".into()
            })
            .icon(title_icon);

        Grid::new()
            .rows([GridLength::Auto, GridLength::STAR])
            .background(Color::transparent())
            .children((title_bar, body))
            .into()
    }
}

impl Root {
    fn build_nav(&self, content: View, ctx: &mut ViewContext<Self>) -> View {
        let status_dot: View = if self.connected {
            dot(GREEN, 7.0)
        } else {
            dot(GRAY, 7.0)
        };
        let mut status_row = vec![
            status_dot,
            TextBlock::new()
                .text(if self.connected { "已连接" } else { "未连接" })
                .font_size(11.0)
                .opacity(0.66)
                .into(),
        ];
        if self.connected {
            let dark = match self.theme.as_str() {
                "dark" => true,
                "light" => false,
                _ => !crate::win32::system_uses_light_theme(),
            };
            status_row.push(
                Border::new()
                    .margin(Thickness::new(6.0, 0.0, 0.0, 0.0))
                    .content(battery_chip(self.battery_pct, self.mode, dark))
                    .into(),
            );
        }
        let header_text = StackPanel::new().grid_column(1).vertical_alignment(VerticalAlignment::Center).spacing(2.0).children((
            TextBlock::new()
                .text(if self.connected { self.device_name.as_str() } else { "未连接" })
                .font_size(13.0)
                .font_weight(FontWeight::SEMI_BOLD)
                .text_trimming(TextTrimming::CharacterEllipsis),
            StackPanel::new().orientation(Orientation::Horizontal).spacing(5.0).children(status_row),
        ));
        let header = Border::new()
            .margin(Thickness::new(12.0, 6.0, 12.0, 8.0))
            .background(ThemeBrush::CardBackground)
            .border_brush(ThemeBrush::CardStroke)
            .border_thickness(Thickness::uniform(1.0))
            .corner_radius(CornerRadius::uniform(8.0))
            .padding(Thickness::new(12.0, 10.0, 12.0, 10.0))
            .content(
                Grid::new()
                    .columns([GridLength::Auto, GridLength::STAR])
                    .column_spacing(10.0)
                    .children((icon_box("\u{E962}").grid_column(0), header_text)),
            );

        let item = |page: Page, glyph: &str, label: &str| -> View {
            NavigationViewItem::new()
                .tag(page.tag())
                .content(label)
                .icon(Icon::font(glyph))
                .is_selected(self.page == page)
                .into()
        };
        let mut items: Vec<View> = vec![
            item(Page::Device, "\u{E962}", "设备"),
            item(Page::Dpi, "\u{E9E9}", "DPI 与回报率"),
        ];
        let header_item = |text: &str| -> View {
            NavigationViewItem::new()
                .content(TextBlock::new().text(text).font_size(12.0).opacity(0.6))
                .selects_on_invoked(false)
                .is_selected(false)
                .into()
        };
        items.push(header_item("个性化"));
        items.push(item(Page::Buttons, "\u{E8DE}", "按键映射"));
        items.push(item(Page::Profiles, "\u{E8B7}", "配置档"));
        items.push(item(Page::Settings, "\u{E713}", "鼠标设置"));
        items.push(header_item("工具"));
        items.push(item(Page::Smart, "\u{E945}", "智能操作"));
        items.push(item(Page::Finder, "\u{E721}", "鼠标实用工具"));
        items.push(item(Page::Appearance, "\u{E790}", "外观"));
        items.push(item(Page::About, "\u{E946}", "关于"));
        if self.dev_mode {
            items.push(header_item("开发者"));
            items.push(item(Page::Diag, "\u{E9D9}", "协议诊断"));
        }

        let version_label = if self.dev_mode {
            format!("{}（开发者模式）", VERSION)
        } else {
            VERSION.to_string()
        };
        let footer = Border::new()
            .background(Color::transparent())
            .padding(Thickness::new(18.0, 8.0, 18.0, 14.0))
            .content(
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .content(
                        TextBlock::new()
                            .text(version_label)
                            .font_size(11.0)
                            .opacity(0.6),
                    )
                    .on_click(ctx.message(Msg::VersionClick)),
            );

        NavigationView::new()
            .pane_display_mode(NavigationViewPaneDisplayMode::Left)
            .is_settings_visible(false)
            .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
            .is_pane_toggle_button_visible(false)
            .open_pane_length(248.0)
            .is_pane_open(true)
            .always_show_header(false)
            .pane_header(header)
            .pane_footer(footer)
            .menu_items(items)
            .content(content)
            .on_selected_tag_changed(ctx.callback(|tag: Option<std::rc::Rc<str>>| {
                Msg::Nav(tag.map(|t| t.to_string()).filter(|t| !t.is_empty()))
            }))
            .into()
    }
}
