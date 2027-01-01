//! 键位功能类型与 VIA/NAPE 鼠标按键编解码（移植自 Keymap.cs / ShortcutUtil.cs）。

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum KeyFunc {
    Remove = 0,
    Mouse = 1,
    Keyboard = 2,
    Media = 3,
    Macro = 4,
    Dpi = 5,
    Light = 6,
    Game = 7,
    ShortCut = 8,
    Disable = 9,
    Profile = 10,
    Fn = 11,
    PollingRate = 13,
    Custom = 15,
}

impl KeyFunc {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Remove,
            1 => Self::Mouse,
            2 => Self::Keyboard,
            3 => Self::Media,
            4 => Self::Macro,
            5 => Self::Dpi,
            6 => Self::Light,
            7 => Self::Game,
            8 => Self::ShortCut,
            9 => Self::Disable,
            10 => Self::Profile,
            11 => Self::Fn,
            13 => Self::PollingRate,
            15 => Self::Custom,
            _ => Self::Custom,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyBinding {
    pub func: KeyFunc,
    pub data: Vec<u8>,
}

impl KeyBinding {
    /// 比较写入值与设备回读值是否等价：
    /// - 「默认」与「禁用」不携带功能数据，设备会保留 data 区历史字节，这类残留忽略；
    /// - 「默认」与「禁用」必须严格区分（本机固件把左键写成禁用会让左键直接失灵）；
    /// - 其他类型忽略长度差异带来的尾部补零。
    pub fn equivalent(&self, other: &Self) -> bool {
        let dataless = |f: KeyFunc| matches!(f, KeyFunc::Remove | KeyFunc::Disable);
        if dataless(self.func) || dataless(other.func) {
            return self.func == other.func;
        }
        if self.func != other.func {
            return false;
        }
        let n = self.data.len().max(other.data.len());
        (0..n).all(|i| {
            self.data.get(i).copied().unwrap_or(0) == other.data.get(i).copied().unwrap_or(0)
        })
    }
    pub fn keyboard(mods: u8, usage: u8) -> Self {
        Self { func: KeyFunc::Keyboard, data: vec![mods, usage, 0] }
    }
    pub fn from_mouse(value: i32) -> Self {
        Self {
            func: KeyFunc::Mouse,
            data: vec![(value >> 16) as u8, (value >> 8) as u8, value as u8],
        }
    }
    pub fn from_media(value: i32) -> Self {
        Self { func: KeyFunc::Media, data: vec![value as u8, (value >> 8) as u8] }
    }
    pub fn from_loop(func: KeyFunc, value: i32) -> Self {
        Self { func, data: vec![value as u8] }
    }
    pub fn disable() -> Self {
        Self { func: KeyFunc::Disable, data: vec![0, 0, 0, 0] }
    }
    pub fn unassigned() -> Self {
        Self { func: KeyFunc::Remove, data: vec![] }
    }
    pub fn from_response(r: &[u8]) -> Self {
        if r.len() < 4 {
            return Self::unassigned();
        }
        let ty = KeyFunc::from_u8(r[3]);
        let end = r.len().min(8);
        // 「默认 / 禁用」没有功能数据，回读里的历史残留字节不参与比较与界面还原
        let data = if matches!(ty, KeyFunc::Remove | KeyFunc::Disable) {
            vec![]
        } else if r.len() > 4 {
            r[4..end].to_vec()
        } else {
            vec![]
        };
        Self { func: ty, data }
    }
}

pub const MOUSE_SCROLL_LEFT: i32 = 0x0000FE;
pub const MOUSE_SCROLL_RIGHT: i32 = 0x000002;

pub const MOUSE_BUTTONS: &[(&str, i32)] = &[
    ("左键", 0x010000),
    ("右键", 0x020000),
    ("中键", 0x040000),
    ("前侧键", 0x100000),
    ("后侧键", 0x080000),
    ("向上滚动", 0x000200),
    ("向下滚动", 0x00FE00),
    ("向左滚动", MOUSE_SCROLL_LEFT),
    ("向右滚动", MOUSE_SCROLL_RIGHT),
    ("双击左键", 0x800000),
];

/// 判断某个键位是否为指定的鼠标动作（如向左/向右滚动）。
pub fn is_mouse_action(b: &KeyBinding, value: i32) -> bool {
    if b.func != KeyFunc::Mouse || b.data.len() < 3 {
        return false;
    }
    let v = ((b.data[0] as i32) << 16) | ((b.data[1] as i32) << 8) | b.data[2] as i32;
    v == value
}

/// 侧滚轮左右方向的键位状态，返回 `(是否反转, 是否支持反转)`。
/// 设备上 index 10 对应默认向右滚动，index 11 对应默认向左滚动：
/// - 正常：10 为向右滚动或默认，11 为向左滚动或默认；
/// - 反转：10 = 向左滚动，11 = 向右滚动（两个方向互换）；
/// - 两个键被映射为其它功能时视为不支持，避免开关覆盖用户自定义键位。
pub fn side_scroll_state(k10: &KeyBinding, k11: &KeyBinding) -> (bool, bool) {
    let is_default = |b: &KeyBinding| b.func == KeyFunc::Remove;
    let is_left = |b: &KeyBinding| is_mouse_action(b, MOUSE_SCROLL_LEFT);
    let is_right = |b: &KeyBinding| is_mouse_action(b, MOUSE_SCROLL_RIGHT);
    if is_left(k10) && is_right(k11) {
        return (true, true);
    }
    let normal = (is_default(k10) || is_right(k10)) && (is_default(k11) || is_left(k11));
    if normal {
        (false, true)
    } else {
        (false, false)
    }
}

pub const MEDIA_KEYS: &[(&str, i32)] = &[
    ("音量 +", 233),
    ("音量 -", 234),
    ("静音", 226),
    ("播放 / 暂停", 205),
    ("播放器", 387),
    ("上一曲", 182),
    ("下一曲", 181),
    ("停止", 183),
];

pub const LOOP_ACTIONS: &[(&str, i32)] = &[("循环切换", 1), ("下一档", 2), ("上一档", 3)];

pub const MODIFIERS: &[(&str, u8)] = &[("Ctrl", 1), ("Shift", 2), ("Alt", 4), ("Win", 8)];

pub fn keys() -> Vec<(String, u8)> {
    let mut list: Vec<(String, u8)> = Vec::new();
    for i in 0..26u8 {
        list.push((((b'A' + i) as char).to_string(), 4 + i));
    }
    for i in 0..9u8 {
        list.push((((b'1' + i) as char).to_string(), 30 + i));
    }
    list.push(("0".into(), 39));
    let extra: &[(&str, u8)] = &[
        ("Enter", 40), ("Esc", 41), ("Backspace", 42), ("Tab", 43), ("Space", 44),
        ("-", 45), ("=", 46), ("[", 47), ("]", 48), ("\\", 49), (";", 51), ("'", 52),
        ("`", 53), (",", 54), (".", 55), ("/", 56), ("Caps Lock", 57),
        ("F1", 58), ("F2", 59), ("F3", 60), ("F4", 61), ("F5", 62), ("F6", 63),
        ("F7", 64), ("F8", 65), ("F9", 66), ("F10", 67), ("F11", 68), ("F12", 69),
        ("Print Screen", 70), ("Scroll Lock", 71), ("Pause", 72), ("Insert", 73),
        ("Home", 74), ("Page Up", 75), ("Delete", 76), ("End", 77), ("Page Down", 78),
        ("方向键 →", 79), ("方向键 ←", 80), ("方向键 ↓", 81), ("方向键 ↑", 82),
        ("Num Lock", 83), ("小键盘 /", 84), ("小键盘 *", 85), ("小键盘 -", 86),
        ("小键盘 +", 87), ("小键盘 Enter", 88),
        ("小键盘 1", 89), ("小键盘 2", 90), ("小键盘 3", 91), ("小键盘 4", 92),
        ("小键盘 5", 93), ("小键盘 6", 94), ("小键盘 7", 95), ("小键盘 8", 96),
        ("小键盘 9", 97), ("小键盘 0", 98), ("小键盘 .", 99),
    ];
    for (n, v) in extra {
        list.push(((*n).to_string(), *v));
    }
    list
}

pub fn key_name(usage: u8) -> String {
    match keys().into_iter().find(|(_, u)| *u == usage) {
        Some((n, _)) => n,
        None => format!("键 0x{:02X}", usage),
    }
}

pub fn device_key_name(index: usize) -> String {
    match index {
        0 => "左键".into(),
        1 => "中键".into(),
        2 => "右键".into(),
        3 => "前侧键".into(),
        4 => "后侧键".into(),
        5 => "DPI 键".into(),
        10 => "向右滚动".into(),
        11 => "向左滚动".into(),
        13 => "向上滚动".into(),
        14 => "向下滚动".into(),
        _ => format!("按键 {}", index),
    }
}

/// 原版配置中的全部 10 个可编程按键索引。
pub const ALL_DEVICE_KEYS: [usize; 10] = [0, 1, 2, 3, 4, 5, 10, 11, 13, 14];

/// 默认锁定功能的按键：左键(0)、右键(2)、向上滚动(13)、向下滚动(14)。
/// 中键(1)不参与自动锁定，可自由修改功能。
pub const LOCKED_DEVICE_KEYS: [usize; 4] = [0, 2, 13, 14];

pub fn is_locked_device_key(index: usize) -> bool {
    LOCKED_DEVICE_KEYS.contains(&index)
}

/// 核心按键：左键(0)、中键(1)、右键(2)、向上滚动(13)、向下滚动(14)。
/// 这些按键不提供「禁用」选项，避免误操作导致鼠标无法点击或滚轮失灵。
pub const PRIMARY_DEVICE_KEYS: [usize; 5] = [0, 1, 2, 13, 14];

pub fn is_primary_device_key(index: usize) -> bool {
    PRIMARY_DEVICE_KEYS.contains(&index)
}

pub fn is_known_device_key(index: usize) -> bool {
    ALL_DEVICE_KEYS.contains(&index)
}

fn loop_name(d: &[u8]) -> &'static str {
    if d.is_empty() {
        return "切换";
    }
    for (n, v) in LOOP_ACTIONS {
        if *v == d[0] as i32 {
            return n;
        }
    }
    "切换"
}

pub fn describe(b: &KeyBinding) -> String {
    let d = &b.data;
    match b.func {
        KeyFunc::Remove => "默认".into(),
        KeyFunc::Disable => "禁用".into(),
        KeyFunc::Mouse => {
            if d.len() >= 3 {
                let v = ((d[0] as i32) << 16) | ((d[1] as i32) << 8) | d[2] as i32;
                for (n, val) in MOUSE_BUTTONS {
                    if *val == v {
                        return (*n).into();
                    }
                }
                format!("鼠标 0x{:06X}", v)
            } else {
                "鼠标键".into()
            }
        }
        KeyFunc::Keyboard => {
            let mut parts = Vec::new();
            let mods = d.first().copied().unwrap_or(0);
            for (n, bit) in MODIFIERS {
                if (mods & *bit) != 0 {
                    parts.push((*n).to_string());
                }
            }
            if d.len() > 1 && d[1] != 0 {
                parts.push(key_name(d[1]));
            }
            if d.len() > 2 && d[2] != 0 && d[2] != d[1] {
                parts.push(key_name(d[2]));
            }
            if parts.is_empty() { "未分配".into() } else { parts.join(" + ") }
        }
        KeyFunc::Media => {
            if d.len() >= 2 {
                let v = (d[0] as i32) | ((d[1] as i32) << 8);
                for (n, val) in MEDIA_KEYS {
                    if *val == v {
                        return (*n).into();
                    }
                }
                format!("媒体 0x{:03X}", v)
            } else {
                "媒体键".into()
            }
        }
        KeyFunc::Dpi => format!("DPI {}", loop_name(d)),
        KeyFunc::PollingRate => format!("回报率 {}", loop_name(d)),
        KeyFunc::Macro => {
            if d.is_empty() { "宏".into() } else { format!("宏 {}", d[0]) }
        }
        KeyFunc::Light => "灯光".into(),
        KeyFunc::Game => "游戏模式".into(),
        KeyFunc::ShortCut => "快捷指令".into(),
        KeyFunc::Profile => {
            if d.is_empty() { "配置档".into() } else { format!("配置档 {}", d[0] + 1) }
        }
        KeyFunc::Fn => "Fn".into(),
        KeyFunc::Custom => "自定义".into(),
    }
}

// ---------- 快捷键工具 ----------
const VK_TO_HID: &[(u16, u8)] = &[
    (0x41, 4), (0x42, 5), (0x43, 6), (0x44, 7), (0x45, 8), (0x46, 9), (0x47, 10), (0x48, 11),
    (0x49, 12), (0x4A, 13), (0x4B, 14), (0x4C, 15), (0x4D, 16), (0x4E, 17), (0x4F, 18),
    (0x50, 19), (0x51, 20), (0x52, 21), (0x53, 22), (0x54, 23), (0x55, 24), (0x56, 25),
    (0x57, 26), (0x58, 27), (0x59, 28), (0x5A, 29),
    (0x31, 30), (0x32, 31), (0x33, 32), (0x34, 33), (0x35, 34), (0x36, 35), (0x37, 36),
    (0x38, 37), (0x39, 38), (0x30, 39),
    (0x70, 58), (0x71, 59), (0x72, 60), (0x73, 61), (0x74, 62), (0x75, 63), (0x76, 64),
    (0x77, 65), (0x78, 66), (0x79, 67), (0x7A, 68), (0x7B, 69),
    (0x0D, 40), (0x1B, 41), (0x08, 42), (0x09, 43), (0x20, 44),
    (0xBD, 45), (0xBB, 46), (0xDB, 47), (0xDD, 48), (0xDC, 49), (0xBA, 51), (0xDE, 52),
    (0xC0, 53), (0xBC, 54), (0xBE, 55), (0xBF, 56), (0x14, 57),
    (0x2C, 70), (0x91, 71), (0x13, 72), (0x2D, 73), (0x24, 74), (0x21, 75), (0x2E, 76),
    (0x23, 77), (0x22, 78), (0x27, 79), (0x25, 80), (0x28, 81), (0x26, 82),
    (0x90, 83), (0x6F, 84), (0x6A, 85), (0x6D, 86), (0x6B, 87),
    (0x60, 89), (0x61, 90), (0x62, 91), (0x63, 92), (0x64, 93), (0x65, 94), (0x66, 95),
    (0x67, 96), (0x68, 97), (0x69, 98), (0x6E, 99),
];

pub fn vk_from_hid(hid: u8) -> u16 {
    VK_TO_HID.iter().find(|(_, h)| *h == hid).map(|(v, _)| *v).unwrap_or(0)
}

/// 设备快捷键修饰位（Ctrl=1,Shift=2,Alt=4,Win=8） → RegisterHotKey 修饰位（Alt=1,Ctrl=2,Shift=4,Win=8）
pub fn to_win_hotkey_modifiers(mods: i32) -> u32 {
    let mut r = 0u32;
    if (mods & 1) != 0 { r |= 0x0002; }
    if (mods & 2) != 0 { r |= 0x0004; }
    if (mods & 4) != 0 { r |= 0x0001; }
    if (mods & 8) != 0 { r |= 0x0008; }
    r
}
