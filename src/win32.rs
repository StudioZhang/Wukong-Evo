//! 杂项 Win32 帮助：宽字符、系统鼠标参数、开机自启、前台进程、键鼠注入。

use windows_sys::Win32::Foundation::{CloseHandle, HWND};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ, REG_OPTION_NON_VOLATILE,
};
use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetSystemMetrics, GetWindowThreadProcessId, SystemParametersInfoW,
};

/// 右手人体工学鼠标不支持左右键互换：启动时若发现系统交换设置被异常开启则恢复。
pub fn ensure_right_handed_mouse() {
    let swapped = unsafe { GetSystemMetrics(23) } != 0;
    if swapped {
        unsafe {
            SystemParametersInfoW(0x0021, 0, std::ptr::null_mut(), 0x03);
        }
    }
}

pub const MOD_NOREPEAT: u32 = 0x4000;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

// ---------- 系统指针设置 ----------
pub fn get_pointer_speed() -> i32 {
    let mut v: i32 = 10;
    unsafe {
        SystemParametersInfoW(
            0x0070,
            0,
            &mut v as *mut i32 as *mut core::ffi::c_void,
            0,
        );
    }
    v.clamp(1, 20)
}

pub fn set_pointer_speed(speed: i32) {
    unsafe {
        SystemParametersInfoW(0x0071, 0, speed as isize as *mut core::ffi::c_void, 0x03);
    }
}

pub fn get_pointer_accel() -> bool {
    let mut arr = [6i32, 10, 1];
    unsafe {
        SystemParametersInfoW(0x0003, 0, arr.as_mut_ptr() as *mut core::ffi::c_void, 0);
    }
    arr[2] != 0
}

pub fn set_pointer_accel(on: bool) {
    let mut arr = [6i32, 10, if on { 1 } else { 0 }];
    unsafe {
        SystemParametersInfoW(0x0003, 0, arr.as_mut_ptr() as *mut core::ffi::c_void, 0);
        if arr[0] <= 0 { arr[0] = 6; }
        if arr[1] <= 0 { arr[1] = 10; }
        arr[2] = if on { 1 } else { 0 };
        SystemParametersInfoW(0x0004, 0, arr.as_mut_ptr() as *mut core::ffi::c_void, 0x03);
    }
}

pub fn get_wheel_lines() -> i32 {
    let mut v: i32 = 3;
    unsafe {
        SystemParametersInfoW(0x0068, 0, &mut v as *mut i32 as *mut core::ffi::c_void, 0);
    }
    if v < 1 { 3 } else { v.clamp(1, 15) }
}

pub fn set_wheel_lines(lines: i32) {
    // 行数放在 uiParam，pvParam 必须为 NULL
    unsafe {
        SystemParametersInfoW(0x0069, lines.clamp(1, 15) as u32, std::ptr::null_mut(), 0x03);
    }
}

// ---------- 开机自启动 ----------
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE: &str = "WukongEvo";

fn open_run_key(write: bool) -> Option<HKEY> {
    let path = wide(RUN_KEY);
    let mut key: HKEY = std::ptr::null_mut();
    let access = if write { KEY_READ | KEY_SET_VALUE } else { KEY_READ };
    let r = unsafe {
        RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, access, &mut key)
    };
    if r == 0 {
        return Some(key);
    }
    if write {
        let mut disp: u32 = 0;
        let r = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_NON_VOLATILE,
                access,
                std::ptr::null(),
                &mut key,
                &mut disp,
            )
        };
        if r == 0 {
            return Some(key);
        }
    }
    None
}

pub fn autostart_enabled() -> bool {
    let Some(key) = open_run_key(false) else { return false };
    let name = wide(RUN_VALUE);
    let mut ty: u32 = 0;
    let mut size: u32 = 0;
    let r = unsafe {
        RegQueryValueExW(key, name.as_ptr(), std::ptr::null(), &mut ty, std::ptr::null_mut(), &mut size)
    };
    unsafe { RegCloseKey(key) };
    r == 0 && size > 2
}

pub fn set_autostart(enabled: bool) -> bool {
    let Some(key) = open_run_key(true) else { return false };
    let name = wide(RUN_VALUE);
    let r = if enabled {
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().trim_start_matches("\\\\?\\").to_string())
            .unwrap_or_default();
        let value = wide(&format!("\"{}\"", exe));
        let bytes = (value.len() * 2) as u32;
        unsafe {
            RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, value.as_ptr() as *const u8, bytes)
        }
    } else {
        unsafe { RegDeleteValueW(key, name.as_ptr()) }
    };
    unsafe { RegCloseKey(key) };
    r == 0
}

// ---------- 前台进程 ----------
pub fn foreground_process_name() -> String {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return String::new();
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return String::new();
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 {
            return String::new();
        }
        let full = from_wide(&buf[..len as usize]);
        let name = full.rsplit(['\\', '/']).next().unwrap_or(&full).to_string();
        name.to_ascii_lowercase()
    }
}

// ---------- 键鼠注入 ----------
pub fn is_extended_vk(vk: u16) -> bool {
    matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | 0x5B | 0x5C | 0xA3 | 0xA5) || (0xAD..=0xB3).contains(&vk)
}

fn send_key_event(vk: u16, scan: u16, flags: u32) {
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
}

pub fn send_unicode_text(text: &str) {
    for ch in text.chars() {
        if ch == '\r' {
            continue;
        }
        if ch == '\n' {
            tap_key(0x0D);
            continue;
        }
        let mut units = [0u16; 2];
        for u in ch.encode_utf16(&mut units) {
            send_key_event(0, *u, KEYEVENTF_UNICODE);
            send_key_event(0, *u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP);
        }
    }
}

pub fn tap_key(vk: u16) {
    let ext = if is_extended_vk(vk) { KEYEVENTF_EXTENDEDKEY } else { 0 };
    send_key_event(vk, 0, ext);
    std::thread::sleep(std::time::Duration::from_millis(12));
    send_key_event(vk, 0, ext | KEYEVENTF_KEYUP);
}

fn parse_key(token: &str) -> Option<u16> {
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    let named: &[(&str, u16)] = &[
        ("ctrl", 0x11), ("control", 0x11), ("shift", 0x10), ("alt", 0x12),
        ("win", 0x5B), ("lwin", 0x5B), ("rwin", 0x5C), ("menu", 0x5D),
        ("enter", 0x0D), ("return", 0x0D), ("tab", 0x09), ("esc", 0x1B),
        ("escape", 0x1B), ("space", 0x20), ("backspace", 0x08), ("bksp", 0x08),
        ("delete", 0x2E), ("del", 0x2E), ("insert", 0x2D), ("ins", 0x2D),
        ("up", 0x26), ("down", 0x28), ("left", 0x25), ("right", 0x27),
        ("home", 0x24), ("end", 0x23), ("pgup", 0x21), ("pageup", 0x21),
        ("pgdn", 0x22), ("pagedown", 0x22), ("capslock", 0x14), ("caps", 0x14),
        ("printscreen", 0x2C), ("prtsc", 0x2C),
        ("volumeup", 0xAF), ("volumedown", 0xAE), ("volumemute", 0xAD), ("mute", 0xAD),
        ("playpause", 0xB3), ("nexttrack", 0xB0), ("prevtrack", 0xB1), ("stopmedia", 0xB2),
        ("minus", 0xBD), ("equal", 0xBB), ("comma", 0xBC), ("period", 0xBE),
        ("slash", 0xBF), ("backslash", 0xDC), ("semicolon", 0xBA), ("quote", 0xDE),
        ("bracketleft", 0xDB), ("bracketright", 0xDD), ("backquote", 0xC0),
    ];
    if let Some((_, vk)) = named.iter().find(|(n, _)| *n == lower) {
        return Some(*vk);
    }
    if t.len() == 1 {
        let c = t.chars().next().unwrap().to_ascii_uppercase();
        if c.is_ascii_uppercase() || c.is_ascii_digit() {
            return Some(c as u16);
        }
    }
    if let Some(rest) = lower.strip_prefix('f') {
        if let Ok(n) = rest.parse::<u16>() {
            if (1..=24).contains(&n) {
                return Some(0x6F + n);
            }
        }
    }
    None
}

/// 发送按键序列：逗号/分号/换行分隔，支持 `ctrl+shift+t` 组合与 `wait 150`。
pub fn send_key_sequence(sequence: &str) {
    let normalized = sequence.replace(['\n', ';'], ",");
    for raw in normalized.split(',') {
        let token = raw.trim();
        if token.is_empty() {
            continue;
        }
        let lower = token.to_ascii_lowercase();
        if lower.starts_with("wait") || lower.starts_with("sleep") || lower.starts_with("delay") {
            let mut parts = token.split_whitespace();
            let _ = parts.next();
            if let Some(ms) = parts.next().and_then(|v| v.parse::<i64>().ok()) {
                std::thread::sleep(std::time::Duration::from_millis(ms.clamp(0, 10000) as u64));
            }
            continue;
        }
        let mut keys = Vec::new();
        let mut ok = true;
        for part in token.split('+').filter(|p| !p.trim().is_empty()) {
            match parse_key(part) {
                Some(vk) => keys.push(vk),
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok || keys.is_empty() {
            continue;
        }
        for vk in &keys {
            let ext = if is_extended_vk(*vk) { KEYEVENTF_EXTENDEDKEY } else { 0 };
            send_key_event(*vk, 0, ext);
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
        for vk in keys.iter().rev() {
            let ext = if is_extended_vk(*vk) { KEYEVENTF_EXTENDEDKEY } else { 0 };
            send_key_event(*vk, 0, ext | KEYEVENTF_KEYUP);
        }
        std::thread::sleep(std::time::Duration::from_millis(12));
    }
}

pub fn post_message(hwnd: HWND, msg: u32, wparam: usize, lparam: isize) -> bool {
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(hwnd, msg, wparam, lparam) != 0
    }
}

/// 系统当前是否使用浅色主题（AppsUseLightTheme）。
pub fn system_uses_light_theme() -> bool {
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW,
    };
    let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let val = wide("AppsUseLightTheme");
    let mut data: u32 = 1;
    let mut size: u32 = 4;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut data as *mut u32 as *mut core::ffi::c_void,
            &mut size,
        )
    };
    rc == 0 && data != 0
}
