//! 后台常驻任务：智能操作快捷键、按应用自动切换配置档、电量监测。

use crate::events::{emit, AppEvent};
use crate::hid;
use crate::settings;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

const HOTKEY_BASE: i32 = 0x6100;
const WM_HOTKEY: u32 = 0x0312;
const WM_APP_RELOAD: u32 = 0x8201;
const WM_APP_QUIT: u32 = 0x8202;

#[derive(Clone)]
struct SlotAction {
    kind: String,
    value: String,
}

struct ActionState {
    slots: Mutex<Vec<Option<SlotAction>>>,
    thread_id: AtomicU32,
    started: AtomicBool,
}

fn action_state() -> &'static ActionState {
    static S: OnceLock<ActionState> = OnceLock::new();
    S.get_or_init(|| ActionState {
        slots: Mutex::new(vec![None; settings::HOST_ACTION_MAX_SLOTS]),
        thread_id: AtomicU32::new(0),
        started: AtomicBool::new(false),
    })
}

fn build_slots() -> Vec<Option<SlotAction>> {
    let s = settings::read();
    let mut arr: Vec<Option<SlotAction>> = vec![None; settings::HOST_ACTION_MAX_SLOTS];
    for (i, a) in s.host_actions.iter().enumerate() {
        if i >= arr.len() {
            break;
        }
        if a.name.trim().is_empty() || a.value.trim().is_empty() {
            continue;
        }
        arr[i] = Some(SlotAction {
            kind: a.kind.clone(),
            value: a.value.clone(),
        });
    }
    arr
}

pub fn start_host_actions() {
    let st = action_state();
    if st.started.swap(true, Ordering::SeqCst) {
        return;
    }
    {
        let mut slots = st.slots.lock().unwrap_or_else(|e| e.into_inner());
        *slots = build_slots();
    }
    let _ = std::thread::Builder::new()
        .name("WukongEvo.HostActions".into())
        .spawn(host_action_thread);
}

pub fn update_host_actions() {
    let st = action_state();
    {
        let mut slots = st.slots.lock().unwrap_or_else(|e| e.into_inner());
        *slots = build_slots();
    }
    let tid = st.thread_id.load(Ordering::Acquire);
    if tid != 0 {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(tid, WM_APP_RELOAD, 0, 0);
        }
    }
}

fn execute(act: SlotAction) {
    std::thread::spawn(move || match act.kind.as_str() {
        "launch" => {
            let v = act.value.trim().to_string();
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", &v]).spawn();
        }
        "url" => {
            let mut url = act.value.trim().to_string();
            if !url.contains("://") {
                url = format!("https://{}", url);
            }
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", &url]).spawn();
        }
        "text" => crate::win32::send_unicode_text(&act.value),
        "keys" => crate::win32::send_key_sequence(&act.value),
        _ => {}
    });
}

fn host_action_thread() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, PeekMessageW, PostQuitMessage, MSG};
    let st = action_state();
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, 0);
        st.thread_id.store(
            windows_sys::Win32::System::Threading::GetCurrentThreadId(),
            Ordering::Release,
        );
    }
    register_all();
    loop {
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        let r = unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) };
        if r <= 0 {
            break;
        }
        if msg.message == WM_HOTKEY {
            let slot = msg.wParam as i32 - HOTKEY_BASE;
            if slot >= 0 && (slot as usize) < settings::HOST_ACTION_MAX_SLOTS {
                let act = st
                    .slots
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get(slot as usize)
                    .cloned()
                    .flatten();
                if let Some(act) = act {
                    execute(act);
                }
            }
        } else if msg.message == WM_APP_RELOAD {
            unregister_all();
            register_all();
        } else if msg.message == WM_APP_QUIT {
            unregister_all();
            unsafe { PostQuitMessage(0) };
            break;
        }
    }
    st.thread_id.store(0, Ordering::Release);
}

fn register_all() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::RegisterHotKey;
    let st = action_state();
    let has = st
        .slots
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|s| s.is_some())
        .collect::<Vec<_>>();
    for (i, present) in has.iter().enumerate() {
        if !present {
            continue;
        }
        let mods = 0x0001 | 0x0002 | 0x0004 | 0x4000; // Ctrl+Shift+Alt+NoRepeat
        unsafe {
            RegisterHotKey(std::ptr::null_mut(), HOTKEY_BASE + i as i32, mods, 0x70 + i as u32);
        }
    }
}

fn unregister_all() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::UnregisterHotKey;
    for i in 0..settings::HOST_ACTION_MAX_SLOTS {
        unsafe {
            UnregisterHotKey(std::ptr::null_mut(), HOTKEY_BASE + i as i32);
        }
    }
}

// ---------- 按应用自动切换配置档 ----------
pub fn start_app_profiles() {
    let _ = std::thread::Builder::new()
        .name("WukongEvo.AppProfiles".into())
        .spawn(|| loop {
            std::thread::sleep(std::time::Duration::from_millis(600));
            let _ = std::panic::catch_unwind(profile_tick);
        });
}

fn normalize_process(name: &str) -> String {
    let mut p = name.trim().to_ascii_lowercase();
    if !p.ends_with(".exe") {
        p.push_str(".exe");
    }
    p
}

struct ProfileTracker {
    last_process: String,
    failed_process: String,
    failed_at: Option<std::time::Instant>,
}

fn profile_tracker() -> &'static Mutex<ProfileTracker> {
    static T: OnceLock<Mutex<ProfileTracker>> = OnceLock::new();
    T.get_or_init(|| {
        Mutex::new(ProfileTracker {
            last_process: String::new(),
            failed_process: String::new(),
            failed_at: None,
        })
    })
}

pub fn reset_profile_tracker() {
    let mut t = profile_tracker().lock().unwrap_or_else(|e| e.into_inner());
    t.last_process.clear();
    t.failed_process.clear();
    t.failed_at = None;
}

fn profile_tick() {
    let (auto, rules) = {
        let s = settings::read();
        (s.app_profile_auto_switch, s.app_profile_rules.clone())
    };
    if !auto || rules.is_empty() {
        reset_profile_tracker();
        return;
    }
    if !hid::is_connected() {
        let mut t = profile_tracker().lock().unwrap_or_else(|e| e.into_inner());
        t.last_process.clear();
        return;
    }
    let proc_name = crate::win32::foreground_process_name();
    if proc_name.is_empty() {
        return;
    }
    let changed;
    let retry;
    {
        let mut t = profile_tracker().lock().unwrap_or_else(|e| e.into_inner());
        if !t.last_process.eq_ignore_ascii_case(&proc_name) {
            t.last_process = proc_name.clone();
            t.failed_process.clear();
            t.failed_at = None;
            changed = true;
            retry = false;
        } else {
            changed = false;
            let due = t.failed_process.eq_ignore_ascii_case(&proc_name)
                && t.failed_at.map(|at| at.elapsed().as_secs() >= 4).unwrap_or(false);
            retry = due;
        }
    }
    if !changed && !retry {
        return;
    }
    let Some(rule) = rules.iter().find(|r| normalize_process(&r.process) == proc_name) else {
        return;
    };
    let Some(dev) = hid::current_device() else { return };
    if dev.set_profile(rule.profile) {
        {
            let mut t = profile_tracker().lock().unwrap_or_else(|e| e.into_inner());
            t.failed_process.clear();
            t.failed_at = None;
        }
        emit(AppEvent::ProfileChanged);
        crate::osd::show_profile(rule.profile + 1, "按应用自动切换");
    } else {
        let mut t = profile_tracker().lock().unwrap_or_else(|e| e.into_inner());
        t.failed_process = proc_name;
        t.failed_at = Some(std::time::Instant::now());
    }
}

// ---------- 电量监测 ----------
pub fn start_battery_monitor() {
    let _ = std::thread::Builder::new()
        .name("WukongEvo.Battery".into())
        .spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(6));
            let mut last_tip = String::new();
            let mut last_poll: Option<std::time::Instant> = None;
            let mut low_notified = false;
            let mut was_connected = false;
            loop {
                let connected = hid::is_connected();
                let mut tip = String::new();
                if !connected {
                    tip = "Wukong Evo\n未连接设备".into();
                    low_notified = false;
                } else {
                    let name = hid::device_name();
                    let due = last_poll.map(|t| t.elapsed().as_secs() >= 180).unwrap_or(true) || !was_connected;
                    if due {
                        last_poll = Some(std::time::Instant::now());
                        if let Some(dev) = hid::current_device() {
                            match dev.get_status() {
                                Some(st) if (1..=100).contains(&st.battery_value) => {
                                    let charging = st.battery_state != 0;
                                    tip = if charging {
                                        format!("Wukong Evo\n{}，{}% 充电中", name, st.battery_value)
                                    } else {
                                        format!("Wukong Evo\n{}，{}%", name, st.battery_value)
                                    };
                                    if !charging && st.battery_value <= 20 {
                                        if !low_notified {
                                            low_notified = true;
                                            crate::tray::show_balloon(
                                                "鼠标电量偏低",
                                                &format!("{} 剩余 {}%，记得及时充电", name, st.battery_value),
                                                true,
                                            );
                                        }
                                    } else if charging || st.battery_value > 25 {
                                        low_notified = false;
                                    }
                                }
                                _ => {
                                    tip = format!("Wukong Evo\n{}", name);
                                }
                            }
                        }
                    } else {
                        tip = last_tip.clone();
                    }
                }
                was_connected = connected;
                if tip != last_tip {
                    last_tip = tip.clone();
                    crate::tray::set_tooltip(&tip);
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        });
}
