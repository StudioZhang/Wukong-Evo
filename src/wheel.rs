//! 电磁滚轮转速探测：只读监听标准鼠标 HID 输入报告，按滚轮增量估算转速。

use crate::events::{emit, AppEvent};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, GENERIC_READ};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};

const ERROR_IO_PENDING: u32 = 997;
const WINDOW_MS: u128 = 420;
const IDLE_MS: u128 = 260;

#[derive(Clone, Debug)]
pub struct WheelSnapshot {
    pub status: String,
    pub rate_text: String,
    pub rpm_text: String,
    pub last_delta: String,
    pub total_delta: String,
    pub frame_rate: String,
    pub last_raw: String,
}

impl Default for WheelSnapshot {
    fn default() -> Self {
        Self {
            status: "未启动".into(),
            rate_text: "—".into(),
            rpm_text: "—".into(),
            last_delta: "—".into(),
            total_delta: "—".into(),
            frame_rate: "—".into(),
            last_raw: "—".into(),
        }
    }
}

#[derive(Default)]
struct WheelState {
    samples: VecDeque<(Instant, i32)>,
    frames: VecDeque<Instant>,
    last_delta: i32,
    total_delta: i64,
    last_raw: String,
    last_at: Option<Instant>,
    status: String,
}

static STATE: OnceLock<Mutex<WheelState>> = OnceLock::new();

fn state() -> &'static Mutex<WheelState> {
    STATE.get_or_init(|| Mutex::new(WheelState::default()))
}

pub fn snapshot() -> WheelSnapshot {
    let mut st = state().lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    while let Some((t, _)) = st.samples.front() {
        if now.duration_since(*t).as_millis() > WINDOW_MS {
            st.samples.pop_front();
        } else {
            break;
        }
    }
    while let Some(t) = st.frames.front() {
        if now.duration_since(*t).as_millis() > WINDOW_MS {
            st.frames.pop_front();
        } else {
            break;
        }
    }
    let idle = st.last_at.map(|t| now.duration_since(t).as_millis() > IDLE_MS).unwrap_or(true);
    let sum: i64 = st.samples.iter().map(|(_, d)| (*d).abs() as i64).sum();
    let units_per_sec = if idle || st.samples.len() < 2 {
        0.0
    } else {
        let span = st.samples.front().map(|(t, _)| now.duration_since(*t).as_secs_f64().max(0.02))
            .unwrap_or(0.1);
        sum as f64 / span
    };
    let frame_rate = if idle || st.frames.len() < 2 {
        0.0
    } else {
        let span = st.frames.front().map(|t| now.duration_since(*t).as_secs_f64().max(0.02))
            .unwrap_or(0.1);
        st.frames.len() as f64 / span
    };
    // 判别增量单位：>=100 视为 Windows 规范化的 120 单位/格（每圈 24 格），
    // 否则视为编码器原始脉冲（按 120 脉冲/圈估算）。
    let coarse = st.samples.iter().any(|(_, d)| d.abs() >= 100);
    let (rate_text, rpm_text) = if idle || units_per_sec <= 0.0 {
        ("0 单位/秒".into(), "≈ 0 RPM".into())
    } else {
        let rpm = if coarse {
            units_per_sec / 120.0 / 24.0 * 60.0
        } else {
            units_per_sec / 120.0 * 60.0
        };
        let note = if coarse { "120 单位/格，24 格/圈" } else { "120 脉冲/圈" };
        (format!("{:.0} 单位/秒", units_per_sec), format!("≈ {:.0} RPM ({})", rpm, note))
    };
    WheelSnapshot {
        status: st.status.clone(),
        rate_text,
        rpm_text,
        last_delta: if idle { "0".into() } else { format!("{:+} / 帧", st.last_delta) },
        total_delta: format!("{:+}（会话累计）", st.total_delta),
        frame_rate: format!("{:.0} 帧/秒", frame_rate),
        last_raw: if st.last_raw.is_empty() { "—".into() } else { st.last_raw.clone() },
    }
}

static LAST_EMIT: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
static RESET_PENDING: AtomicBool = AtomicBool::new(false);

fn emit_ui() {
    let m = LAST_EMIT.get_or_init(|| Mutex::new(None));
    let mut last = m.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    if last.map(|t| now.duration_since(t).as_millis() < 50).unwrap_or(false) {
        return;
    }
    *last = Some(now);
    emit(AppEvent::WheelTick);
}

fn on_frame(frame: &[u8]) {
    // 9 字节：ReportID + 按键 + X + Y + 滚轮 + 水平滚动 + ...
    // 8 字节：无 ReportID，滚轮在偏移 3
    let wheel_off = if frame.len() >= 9 { 4 } else { 3 };
    let delta = if frame.len() > wheel_off {
        frame[wheel_off] as i8 as i32
    } else {
        0
    };
    let now = Instant::now();
    let mut st = state().lock().unwrap_or_else(|e| e.into_inner());
    st.last_delta = delta;
    st.total_delta += delta as i64;
    st.last_at = Some(now);
    st.frames.push_back(now);
    while st.frames.len() > 512 {
        st.frames.pop_front();
    }
    st.last_raw = frame.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join(" ");
    if delta != 0 {
        st.samples.push_back((now, delta));
        while st.samples.len() > 256 {
            st.samples.pop_front();
        }
    }
    drop(st);
    emit_ui();
    if delta != 0 && !RESET_PENDING.swap(true, Ordering::AcqRel) {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(360));
            RESET_PENDING.store(false, Ordering::Release);
            emit(AppEvent::WheelTick);
        });
    }
}

fn listen(path: String, input_len: usize) {
    let wpath = crate::win32::wide(&path);
    let handle = unsafe {
        CreateFileW(
            wpath.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            std::ptr::null_mut(),
        )
    };
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        if let Ok(mut st) = state().lock() {
            st.status = "无法打开标准鼠标接口".into();
        }
        return;
    }
    let ev = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
    if ev.is_null() {
        unsafe { CloseHandle(handle); }
        return;
    }
    let mut buf = vec![0u8; input_len.max(8)];
    loop {
        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.hEvent = ev;
        unsafe { ResetEvent(ev) };
        let mut n = 0u32;
        let ok = unsafe { ReadFile(handle, buf.as_mut_ptr(), buf.len() as u32, &mut n, &mut ov) };
        let mut got = ok != 0;
        if !got {
            let err = unsafe { windows_sys::Win32::Foundation::GetLastError() };
            if err == ERROR_IO_PENDING {
                unsafe { WaitForSingleObject(ev, 0xFFFFFFFF) };
                let mut transferred = 0u32;
                if unsafe { GetOverlappedResult(handle, &ov, &mut transferred, 0) } != 0 {
                    n = transferred;
                    got = true;
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        if !got || n == 0 {
            break;
        }
        on_frame(&buf[..n as usize]);
    }
    unsafe {
        CancelIoEx(handle, std::ptr::null());
        CloseHandle(ev);
        CloseHandle(handle);
    }
    emit(AppEvent::WheelTick);
}

/// 启动标准鼠标输入报告监听（只读取，不影响命令通道）。
pub fn start() {
    let ifaces = crate::hid::enumerate_mouse_input_interfaces();
    if ifaces.is_empty() {
        if let Ok(mut st) = state().lock() {
            st.status = "未找到标准鼠标接口".into();
        }
        return;
    }
    // 优先只监听当前已连接鼠标（VID/PID 与主接口一致）的标准 HID 接口，
    // 避免误读系统其它鼠标；找不到匹配时退回全部标准鼠标接口。
    let target_ids: Vec<(u16, u16)> = crate::hid::enumerate_devices()
        .into_iter()
        .map(|d| (d.vid, d.pid))
        .collect();
    let picked: Vec<_> = if target_ids.is_empty() {
        ifaces
    } else {
        let matched: Vec<_> = ifaces
            .iter()
            .filter(|i| target_ids.contains(&(i.vid, i.pid)))
            .cloned()
            .collect();
        if matched.is_empty() { ifaces } else { matched }
    };
    if let Ok(mut st) = state().lock() {
        st.status = format!("监听中（{} 个接口）", picked.len());
    }
    for info in picked {
        let len = info.input_len as usize;
        let _ = std::thread::Builder::new()
            .name("WukongEvo.WheelMonitor".into())
            .spawn(move || listen(info.path, len));
    }
}
