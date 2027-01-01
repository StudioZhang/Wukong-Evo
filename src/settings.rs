//! 应用设置持久化（%LocalAppData%\WukongEvo\settings.json）。

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard};

pub const DEFAULT_MODS: i32 = 5; // Ctrl + Alt
pub const DEFAULT_HID: i32 = 9;  // F
pub const HOST_ACTION_MAX_SLOTS: usize = 12;
pub const HOST_ACTION_MODS: i32 = 7; // Ctrl + Shift + Alt

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AppSettings {
    pub material: String,
    pub theme: String,
    pub find_my_mouse_enabled: bool,
    pub find_activation: String,
    pub find_shortcut_mods: i32,
    pub find_shortcut_hid: i32,
    pub find_radius: i32,
    pub find_opacity: i32,
    pub find_animation_ms: i32,
    pub find_excluded_apps: Vec<String>,
    pub host_actions: Vec<HostActionDef>,
    pub app_profile_auto_switch: bool,
    pub app_profile_rules: Vec<AppProfileRule>,
    pub minimize_to_tray: bool,
    pub osd_enabled: bool,
    /// 默认开启：锁定左键、右键、滚轮（中键与上下滚动）的功能，禁止随意修改
    pub lock_primary_buttons: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            material: "mica".into(),
            theme: "system".into(),
            find_my_mouse_enabled: true,
            find_activation: "shake".into(),
            find_shortcut_mods: DEFAULT_MODS,
            find_shortcut_hid: DEFAULT_HID,
            find_radius: 100,
            find_opacity: 50,
            find_animation_ms: 500,
            find_excluded_apps: vec![],
            host_actions: vec![],
            app_profile_auto_switch: true,
            app_profile_rules: vec![],
            minimize_to_tray: true,
            osd_enabled: true,
            lock_primary_buttons: true,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct HostActionDef {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub value: String,
}

impl Default for HostActionDef {
    fn default() -> Self {
        Self { id: String::new(), name: String::new(), kind: "launch".into(), value: String::new() }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct AppProfileRule {
    pub process: String,
    pub profile: i32,
}

pub fn config_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("WukongEvo")
}

fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

fn load() -> AppSettings {
    let path = settings_path();
    if let Ok(text) = std::fs::read_to_string(&path) {
        if let Ok(mut s) = serde_json::from_str::<AppSettings>(&text) {
            for a in &mut s.host_actions {
                if a.id.is_empty() {
                    a.id = new_id();
                }
                if a.kind.is_empty() {
                    a.kind = "launch".into();
                }
            }
            return s;
        }
    }
    AppSettings::default()
}

pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{:x}{:04x}", t, n & 0xffff)
}

static SETTINGS: OnceLock<RwLock<AppSettings>> = OnceLock::new();

fn cell() -> &'static RwLock<AppSettings> {
    SETTINGS.get_or_init(|| RwLock::new(load()))
}

pub fn read() -> RwLockReadGuard<'static, AppSettings> {
    cell().read().unwrap_or_else(|e| e.into_inner())
}

pub fn write() -> RwLockWriteGuard<'static, AppSettings> {
    cell().write().unwrap_or_else(|e| e.into_inner())
}

pub fn save() {
    let data = {
        let s = read();
        match serde_json::to_string_pretty(&*s) {
            Ok(t) => t,
            Err(_) => return,
        }
    };
    let path = settings_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, data);
}

// ---------- 智能操作保留快捷键（Ctrl+Shift+Alt+F1..F12） ----------
pub fn host_action_hid(slot: usize) -> u8 {
    0x3Au8.saturating_add(slot as u8)
}

/// 若绑定是智能操作快捷键则返回槽位（0..12）。
pub fn host_action_slot(binding: &crate::keymap::KeyBinding) -> Option<usize> {
    if binding.func != crate::keymap::KeyFunc::Keyboard || binding.data.len() < 2 {
        return None;
    }
    if binding.data[0] as i32 != HOST_ACTION_MODS {
        return None;
    }
    let slot = binding.data[1] as i32 - 0x3A;
    if slot >= 0 && (slot as usize) < HOST_ACTION_MAX_SLOTS {
        Some(slot as usize)
    } else {
        None
    }
}

pub fn action_for_slot(slot: usize) -> Option<HostActionDef> {
    let s = read();
    s.host_actions.get(slot).cloned()
}

pub fn is_find_binding(binding: &crate::keymap::KeyBinding) -> bool {
    let s = read();
    binding.func == crate::keymap::KeyFunc::Keyboard
        && binding.data.len() >= 2
        && binding.data[0] as i32 == s.find_shortcut_mods
        && binding.data[1] as i32 == s.find_shortcut_hid
}

pub fn find_binding() -> crate::keymap::KeyBinding {
    let s = read();
    crate::keymap::KeyBinding::keyboard(s.find_shortcut_mods as u8, s.find_shortcut_hid as u8)
}

pub fn shortcut_display(mods: i32, hid: i32) -> String {
    let mut parts = Vec::new();
    for (name, bit) in crate::keymap::MODIFIERS {
        if (mods & (*bit as i32)) != 0 {
            parts.push((*name).to_string());
        }
    }
    parts.push(crate::keymap::key_name(hid as u8));
    parts.join(" + ")
}

pub fn find_shortcut_display() -> String {
    let s = read();
    shortcut_display(s.find_shortcut_mods, s.find_shortcut_hid)
}
