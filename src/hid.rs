//! JZ M5 HID 协议：SetupAPI 枚举、overlapped 读写、NAPE/辅通道命令。

use crate::events::{emit, AppEvent};
use crate::keymap::{KeyBinding, KeyFunc};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetPreparsedData, HidD_GetProductString, HidP_GetCaps,
    HIDD_ATTRIBUTES, HIDP_CAPS,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE, GENERIC_READ, GENERIC_WRITE,
    WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};

pub const JZ_VID: u16 = 0x362D;
pub const JZ_PID_WIRED: u16 = 0xD20F;
pub const JZ_PID_WIRELESS: u16 = 0xD107;
/// 盒内附带的 Type-C 接收器（与 D107 的 A 口接收器同为主接口 0xFFC1、64 字节报告）。
pub const JZ_PID_WIRELESS_C: u16 = 0xD108;
const ERROR_IO_PENDING: u32 = 997;

const GUID_DEVINTERFACE_HID: GUID = GUID {
    data1: 0x4D1E55B2,
    data2: 0xF16F,
    data3: 0x11CF,
    data4: [0x88, 0xCB, 0x00, 0x11, 0x11, 0x00, 0x00, 0x30],
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConnectionMode {
    Wired,
    WirelessReceiver,
    Bluetooth,
    Unknown,
}

impl ConnectionMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Wired => "USB 有线直连",
            Self::WirelessReceiver => "2.4G 无线接收器",
            Self::Bluetooth => "蓝牙",
            Self::Unknown => "未知",
        }
    }
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Wired => "有线",
            Self::WirelessReceiver => "2.4G 无线",
            Self::Bluetooth => "蓝牙",
            Self::Unknown => "未知",
        }
    }
}

pub fn mode_for_pid(pid: u16) -> ConnectionMode {
    if pid == JZ_PID_WIRED {
        ConnectionMode::Wired
    } else if pid == JZ_PID_WIRELESS || pid == JZ_PID_WIRELESS_C {
        ConnectionMode::WirelessReceiver
    } else {
        ConnectionMode::Unknown
    }
}

pub fn is_supported(vid: u16, pid: u16) -> bool {
    vid == JZ_VID && (pid == JZ_PID_WIRED || pid == JZ_PID_WIRELESS || pid == JZ_PID_WIRELESS_C)
}

#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub vid: u16,
    pub pid: u16,
    pub name: String,
    pub path: String,
    pub mode: ConnectionMode,
    pub input_len: u16,
    pub output_len: u16,
}

struct RawInterface {
    info: DeviceInfo,
    usage_page: u16,
    usage: u16,
}

fn path_from_detail(buf: &[u8]) -> String {
    // SP_DEVICE_INTERFACE_DETAIL_DATA_W: cbSize(4) + DevicePath WCHAR[]
    let start = std::mem::size_of::<u32>();
    let mut units: Vec<u16> = Vec::new();
    let mut i = start;
    while i + 1 < buf.len() {
        let v = u16::from_le_bytes([buf[i], buf[i + 1]]);
        if v == 0 {
            break;
        }
        units.push(v);
        i += 2;
    }
    String::from_utf16_lossy(&units)
}

fn enumerate_raw() -> Vec<RawInterface> {
    let mut result = Vec::new();
    unsafe {
        let set = SetupDiGetClassDevsW(
            &GUID_DEVINTERFACE_HID,
            std::ptr::null(),
            std::ptr::null_mut(),
            0x02 | 0x10, // DIGCF_PRESENT | DIGCF_DEVICEINTERFACE
        );
        if set == -1 || set == 0 {
            return result;
        }
        let mut index = 0u32;
        loop {
            let mut ifdata: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
            ifdata.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(set, std::ptr::null(), &GUID_DEVINTERFACE_HID, index, &mut ifdata) == 0 {
                break;
            }
            index += 1;

            let mut needed = 0u32;
            SetupDiGetDeviceInterfaceDetailW(
                set,
                &ifdata,
                std::ptr::null_mut(),
                0,
                &mut needed,
                std::ptr::null_mut(),
            );
            if needed < 8 {
                continue;
            }
            let mut buf = vec![0u8; needed as usize];
            let cb = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            buf[0..4].copy_from_slice(&cb.to_le_bytes());
            let ok = SetupDiGetDeviceInterfaceDetailW(
                set,
                &ifdata,
                buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W,
                needed,
                &mut needed,
                std::ptr::null_mut(),
            );
            if ok == 0 {
                continue;
            }
            let path = path_from_detail(&buf);
            if path.is_empty() {
                continue;
            }
            let wpath = crate::win32::wide(&path);
            let handle = CreateFileW(
                wpath.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                std::ptr::null_mut(),
            );
            if handle.is_null() || handle == INVALID_HANDLE_VALUE {
                continue;
            }
            let mut attrs = HIDD_ATTRIBUTES { Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32, VendorID: 0, ProductID: 0, VersionNumber: 0 };
            let got_attr = HidD_GetAttributes(handle, &mut attrs);
            if got_attr == 0 || (attrs.VendorID != JZ_VID && !is_supported(attrs.VendorID, attrs.ProductID)) {
                CloseHandle(handle);
                continue;
            }
            let mut name_buf = [0u16; 128];
            let name = if HidD_GetProductString(handle, name_buf.as_mut_ptr() as *mut core::ffi::c_void, (name_buf.len() * 2) as u32) != 0 {
                let s = crate::win32::from_wide(&name_buf);
                if s.is_empty() { format!("JZ M5 ({:04X}:{:04X})", attrs.VendorID, attrs.ProductID) } else { s }
            } else {
                format!("JZ M5 ({:04X}:{:04X})", attrs.VendorID, attrs.ProductID)
            };
            let is_bluetooth = path.to_ascii_uppercase().contains("BTHENUM")
                || name.to_ascii_uppercase().contains("BLUETOOTH");
            // 蓝牙 HID 走 BTHENUM 枚举，PID 可能与有线/接收器不同
            if !(is_bluetooth && attrs.VendorID == JZ_VID) && !is_supported(attrs.VendorID, attrs.ProductID) {
                CloseHandle(handle);
                continue;
            }
            let mode = if is_bluetooth {
                ConnectionMode::Bluetooth
            } else {
                mode_for_pid(attrs.ProductID)
            };
            let mut input_len = 64u16;
            let mut output_len = 64u16;
            let mut usage_page = 0u16;
            let mut usage = 0u16;
            let mut prep: isize = 0;
            if HidD_GetPreparsedData(handle, &mut prep) != 0 && prep != 0 {
                let mut caps: HIDP_CAPS = std::mem::zeroed();
                if HidP_GetCaps(prep, &mut caps) >= 0 {
                    input_len = caps.InputReportByteLength.max(1);
                    output_len = caps.OutputReportByteLength.max(1);
                    usage_page = caps.UsagePage;
                    usage = caps.Usage;
                }
                HidD_FreePreparsedData(prep);
            }
            CloseHandle(handle);
            result.push(RawInterface {
                info: DeviceInfo {
                    vid: attrs.VendorID,
                    pid: attrs.ProductID,
                    name,
                    path,
                    mode,
                    input_len,
                    output_len,
                },
                usage_page,
                usage,
            });
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    result
}

fn is_main_interface(raw: &RawInterface) -> bool {
    raw.usage_page == 0xFFC1 || raw.info.output_len == 64
}

/// 标准鼠标输入接口（UsagePage 0x01 / Usage 0x04），用于监听滚轮增量。
pub fn enumerate_mouse_input_interfaces() -> Vec<DeviceInfo> {
    enumerate_raw()
        .into_iter()
        .filter(|r| r.usage_page == 0x01 && r.usage == 0x04 && r.info.input_len >= 4)
        .map(|r| r.info)
        .collect()
}

/// 枚举受支持的设备（按 VID:PID 分组，每组选主接口）。
pub fn enumerate_devices() -> Vec<DeviceInfo> {
    let raw = enumerate_raw();
    let mut groups: Vec<(u16, u16, DeviceInfo)> = Vec::new();
    for r in raw {
        if !is_main_interface(&r) {
            continue;
        }
        if let Some(g) = groups.iter_mut().find(|(v, p, _)| *v == r.info.vid && *p == r.info.pid) {
            if r.info.output_len > g.2.output_len || (r.usage_page == 0xFFC1 && g.2.output_len != 64) {
                g.2 = r.info;
            }
        } else {
            groups.push((r.info.vid, r.info.pid, r.info));
        }
    }
    groups.into_iter().map(|(_, _, info)| info).collect()
}

pub fn is_present(vid: u16, pid: u16) -> bool {
    enumerate_raw().iter().any(|r| r.info.vid == vid && r.info.pid == pid)
}

// ---------- 传输层 ----------
#[allow(dead_code)]
pub struct Transport {
    handle: HANDLE,
    read_event: HANDLE,
    write_event: HANDLE,
    report_len: usize,
    input_len: usize,
    pub vid: u16,
    pub pid: u16,
    pub name: String,
    pub path: String,
    incoming: Mutex<VecDeque<Vec<u8>>>,
    write_lock: Mutex<()>,
    request_lock: Mutex<()>,
    closed: AtomicBool,
    read_thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

unsafe impl Send for Transport {}
unsafe impl Sync for Transport {}

impl Transport {
    pub fn open(info: &DeviceInfo) -> Result<Arc<Self>, String> {
        let raw = enumerate_raw();
        let chosen = raw
            .iter()
            .filter(|r| r.info.vid == info.vid && r.info.pid == info.pid && r.info.output_len >= 32)
            .max_by_key(|r| ((r.usage_page == 0xFFC1) as u8, r.info.output_len == 64, r.info.output_len))
            .ok_or_else(|| "未找到可用的通信接口".to_string())?;
        let wpath = crate::win32::wide(&chosen.info.path);
        let handle = unsafe {
            CreateFileW(
                wpath.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                std::ptr::null_mut(),
            )
        };
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return Err("打开 HID 设备失败".into());
        }
        let read_event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        let write_event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        if read_event.is_null() || write_event.is_null() {
            unsafe {
                CloseHandle(handle);
                if !read_event.is_null() { CloseHandle(read_event); }
                if !write_event.is_null() { CloseHandle(write_event); }
            }
            return Err("创建 I/O 事件失败".into());
        }
        let report_len = chosen.info.output_len.max(64) as usize;
        let input_len = chosen.info.input_len.max(64) as usize;
        let t = Arc::new(Self {
            handle,
            read_event,
            write_event,
            report_len,
            input_len,
            vid: info.vid,
            pid: info.pid,
            name: info.name.clone(),
            path: info.path.clone(),
            incoming: Mutex::new(VecDeque::new()),
            write_lock: Mutex::new(()),
            request_lock: Mutex::new(()),
            closed: AtomicBool::new(false),
            read_thread: Mutex::new(None),
        });
        let weak = Arc::downgrade(&t);
        let jh = std::thread::Builder::new()
            .name("WukongEvo.HidRead".into())
            .spawn(move || {
                if let Some(t) = weak.upgrade() {
                    t.read_loop();
                }
            })
            .map_err(|e| e.to_string())?;
        *t.read_thread.lock().unwrap() = Some(jh);
        Ok(t)
    }

    fn read_loop(self: &Arc<Self>) {
        let mut buf = vec![0u8; self.input_len];
        loop {
            if self.closed.load(Ordering::Acquire) {
                break;
            }
            let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
            ov.hEvent = self.read_event;
            unsafe { ResetEvent(self.read_event) };
            let mut n = 0u32;
            let ok = unsafe {
                ReadFile(
                    self.handle,
                    buf.as_mut_ptr(),
                    self.input_len as u32,
                    &mut n,
                    &mut ov,
                )
            };
            let mut got = ok != 0;
            if !got {
                let err = unsafe { GetLastError() };
                if err == ERROR_IO_PENDING {
                    unsafe { WaitForSingleObject(self.read_event, 0xFFFFFFFF) };
                    let mut transferred = 0u32;
                    let r = unsafe { GetOverlappedResult(self.handle, &ov, &mut transferred, 0) };
                    if r != 0 {
                        n = transferred;
                        got = true;
                    }
                }
            }
            if self.closed.load(Ordering::Acquire) {
                break;
            }
            if !got || n == 0 {
                if got {
                    continue;
                }
                break;
            }
            let frame = buf[..n as usize].to_vec();
            {
                let mut q = self.incoming.lock().unwrap_or_else(|e| e.into_inner());
                if q.len() >= 128 {
                    q.pop_front();
                }
                q.push_back(frame.clone());
            }
            if let Some(push) = try_parse_notification(&frame) {
                on_push(push);
            }
        }
    }

    fn write_frame(&self, report_id: u8, data: &[u8]) -> Result<(), String> {
        if self.closed.load(Ordering::Acquire) {
            return Err("HID 设备已关闭".into());
        }
        let mut frame = vec![0u8; self.report_len];
        frame[0] = report_id;
        let room = self.report_len - 1;
        let n = data.len().min(room);
        frame[1..1 + n].copy_from_slice(&data[..n]);
        let _guard = self.write_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.hEvent = self.write_event;
        unsafe { ResetEvent(self.write_event) };
        let mut written = 0u32;
        let ok = unsafe {
            WriteFile(
                self.handle,
                frame.as_ptr(),
                self.report_len as u32,
                &mut written,
                &mut ov,
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            if err == ERROR_IO_PENDING {
                let w = unsafe { WaitForSingleObject(self.write_event, 2000) };
                if w != WAIT_OBJECT_0 {
                    return Err("写入超时".into());
                }
                let mut transferred = 0u32;
                let r = unsafe { GetOverlappedResult(self.handle, &ov, &mut transferred, 0) };
                if r == 0 {
                    return Err("写入失败".into());
                }
            } else {
                return Err(format!("写入失败 (错误 {})", err));
            }
        }
        Ok(())
    }

    pub fn request<F: Fn(&[u8]) -> bool>(
        &self,
        data: &[u8],
        matcher: F,
        alt: bool,
        timeout_ms: u64,
        response_rid: Option<u8>,
        any_channel: bool,
    ) -> Result<Vec<u8>, String> {
        let _guard = self.request_lock.lock().unwrap_or_else(|e| e.into_inner());
        {
            let mut q = self.incoming.lock().unwrap_or_else(|e| e.into_inner());
            q.clear();
        }
        self.write_frame(if alt { 0xB5 } else { 0xB3 }, data)?;
        let expected = response_rid.unwrap_or(if alt { 0xB6 } else { 0xB4 });
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms);
        while std::time::Instant::now() < deadline {
            let frame = {
                let mut q = self.incoming.lock().unwrap_or_else(|e| e.into_inner());
                q.pop_front()
            };
            if let Some(frame) = frame {
                if frame.is_empty() {
                    continue;
                }
                let rid = frame[0];
                let rid_ok = if any_channel { rid == 0xB4 || rid == 0xB6 } else { rid == expected };
                if !rid_ok {
                    continue;
                }
                let body = &frame[1..];
                if matcher(body) {
                    return Ok(body.to_vec());
                }
                // 不匹配的帧（例如通知推送）丢弃
                continue;
            }
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        Err("等待 HID 响应超时".into())
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Release);
        unsafe {
            CancelIoEx(self.handle, std::ptr::null());
        }
        if let Some(jh) = self.read_thread.lock().ok().and_then(|mut g| g.take()) {
            let _ = jh.join();
        }
        unsafe {
            CloseHandle(self.handle);
            CloseHandle(self.read_event);
            CloseHandle(self.write_event);
        }
    }
}

// ---------- 设备推送通知 ----------
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PushKind {
    Base,
    Profile,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct PushState {
    pub kind: PushKind,
    pub dpi_level: Option<i32>,
    pub polling_gear: Option<i32>,
    pub dpi_level_count: Option<i32>,
    pub work_mode: Option<i32>,
    pub connected: Option<i32>,
    pub power_state: Option<i32>,
    pub power_value: Option<i32>,
    pub profile: Option<i32>,
}

pub fn try_parse_notification(frame: &[u8]) -> Option<PushState> {
    if frame.len() < 2 {
        return None;
    }
    let off = if frame[0] == 0xE2 || frame[0] == 0xE5 {
        0usize
    } else if (frame[0] == 0xB4 || frame[0] == 0xB6) && (frame[1] == 0xE2 || frame[1] == 0xE5) {
        1usize
    } else {
        return None;
    };
    if frame[off] == 0xE2 {
        if frame.len() < off + 8 {
            return None;
        }
        Some(PushState {
            kind: PushKind::Base,
            dpi_level: Some(frame[off + 5] as i32),
            polling_gear: Some(frame[off + 6] as i32),
            dpi_level_count: Some(frame[off + 7] as i32),
            work_mode: Some(frame[off + 1] as i32),
            connected: Some(frame[off + 2] as i32),
            power_state: Some(frame[off + 3] as i32),
            power_value: Some(frame[off + 4] as i32),
            profile: None,
        })
    } else {
        if frame.len() < off + 2 {
            return None;
        }
        Some(PushState {
            kind: PushKind::Profile,
            dpi_level: None,
            polling_gear: None,
            dpi_level_count: None,
            work_mode: None,
            connected: None,
            power_state: None,
            power_value: None,
            profile: Some(frame[off + 1] as i32),
        })
    }
}

fn on_push(push: PushState) {
    // 设备主动上报里带有电量（power.state = 充电中，power.value = 百分比）
    if let (Some(state), Some(value)) = (push.power_state, push.power_value) {
        set_last_power(state, value);
    }
    crate::osd::on_device_push(push.clone());
    emit(AppEvent::DevicePush);
}

// ---------- 最近一次电量上报 ----------
static LAST_POWER: OnceLock<Mutex<Option<(i32, i32)>>> = OnceLock::new();

fn last_power_cell() -> &'static Mutex<Option<(i32, i32)>> {
    LAST_POWER.get_or_init(|| Mutex::new(None))
}

/// 最近一次设备上报的电量：(充电中, 百分比)
pub fn last_power() -> Option<(i32, i32)> {
    *last_power_cell().lock().unwrap_or_else(|e| e.into_inner())
}

fn set_last_power(state: i32, value: i32) {
    *last_power_cell().lock().unwrap_or_else(|e| e.into_inner()) = Some((state, value));
}

// ---------- 状态结构 ----------
pub const RATE_TABLE: [i32; 7] = [125, 500, 1000, 2000, 4000, 8000, 250];

#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub struct MouseStatus {
    pub current_profile: i32,
    pub profile_count: i32,
    pub current_dpi_level: i32,
    pub dpi_levels: Vec<i32>,
    pub dpi_level_count: i32,
    pub max_dpi: i32,
    pub dpi_step: i32,
    pub current_polling_gear: i32,
    pub polling_gears: Vec<i32>,
    pub debounce_ms: i32,
    pub sleep_minutes: i32,
    pub battery_value: i32,
    pub battery_state: i32,
    pub lod: i32,
    pub ripple: bool,
    pub angle_snap: bool,
    pub motion_sync: bool,
    pub scroll_dir_reverse: bool,
    pub fps20k: bool,
    pub profile_support: bool,
    pub polling_gears_support: bool,
    pub debounce_support: bool,
}

impl MouseStatus {
    pub fn current_polling_rate(&self) -> i32 {
        let g = self.current_polling_gear;
        // 设备上报的档位既可能是 RATE_TABLE 值（与 PollingGears 元素同域），也可能是其下标
        if self.polling_gears.contains(&g) && (g as usize) < RATE_TABLE.len() {
            return RATE_TABLE[g as usize];
        }
        if g >= 0 && (g as usize) < self.polling_gears.len() {
            let idx = self.polling_gears[g as usize];
            if idx >= 0 && (idx as usize) < RATE_TABLE.len() {
                return RATE_TABLE[idx as usize];
            }
        }
        0
    }
    pub fn current_dpi(&self) -> i32 {
        let l = self.current_dpi_level;
        if l >= 0 && (l as usize) < self.dpi_levels.len() {
            self.dpi_levels[l as usize]
        } else {
            0
        }
    }
}

// ---------- 鼠标设备命令 ----------
pub struct MouseDevice {
    pub transport: Arc<Transport>,
}

impl MouseDevice {
    pub fn new(transport: Arc<Transport>) -> Self {
        Self { transport }
    }

    fn main_cmd(&self, cmd: u8, args: &[u8], timeout_ms: u64) -> Result<Vec<u8>, String> {
        let mut data = [0u8; 60];
        data[0] = cmd;
        let n = args.len().min(59);
        data[1..1 + n].copy_from_slice(&args[..n]);
        // 失败/拒绝应答：E4 02 <cmd>（鼠标休眠时接收器对转发命令立即回此包），直接当错误返回
        let r = self.transport.request(
            &data[..60],
            |r| r.first() == Some(&cmd) || (r.len() >= 3 && r[0] == 0xE4 && r[2] == cmd),
            false,
            timeout_ms,
            None,
            false,
        )?;
        if r.first() == Some(&0xE4) {
            return Err(format!("设备未响应（0x{:02X}）", cmd));
        }
        Ok(r)
    }

    fn alt_cmd(&self, cmd: u8, args: &[u8], timeout_ms: u64) -> Result<Vec<u8>, String> {
        let mut data = [0u8; 60];
        data[0] = cmd;
        let n = args.len().min(59);
        data[1..1 + n].copy_from_slice(&args[..n]);
        let r = self.transport.request(
            &data[..60],
            |r| r.first() == Some(&cmd) || (r.len() >= 3 && r[0] == 0xE4 && r[2] == cmd),
            true,
            timeout_ms,
            None,
            false,
        )?;
        if r.first() == Some(&0xE4) {
            return Err(format!("设备未响应（0x{:02X}）", cmd));
        }
        Ok(r)
    }

    pub fn firmware_version(&self) -> String {
        match self.main_cmd(0x04, &[], 1200) {
            Ok(r) => {
                if r.len() < 3 {
                    return "—".into();
                }
                let len = (r[1] as usize).min(r.len() - 2);
                let s = String::from_utf8_lossy(&r[2..2 + len]).trim_end_matches(['\0', ' ']).to_string();
                if s.trim().is_empty() { "—".into() } else { s }
            }
            Err(_) => "—".into(),
        }
    }

    pub fn device_info(&self) -> Option<(u16, u16)> {
        let r = self.alt_cmd(0x02, &[], 1200).ok()?;
        if r.len() > 7 {
            let vid = ((r[4] as u16) << 8) | r[3] as u16;
            let pid = ((r[6] as u16) << 8) | r[5] as u16;
            Some((vid, pid))
        } else {
            None
        }
    }

    pub fn get_status(&self) -> Option<MouseStatus> {
        let r = self.main_cmd(0x06, &[], 1200).ok()?;
        if r.len() < 55 {
            return None;
        }
        let mut levels = [0i32; 5];
        for i in 0..5 {
            levels[i] = r[5 + i * 2] as i32 | ((r[6 + i * 2] as i32) << 8);
        }
        let mut level_count = r[16] as i32;
        if !(1..=5).contains(&level_count) {
            level_count = 5;
        }
        let mut max_dpi = r[40] as i32 | ((r[41] as i32) << 8);
        if max_dpi <= 0 {
            max_dpi = 6000;
        }
        let mut step = r[42] as i32;
        if step <= 0 {
            step = 50;
        }
        let mut gear_count = r[49] as i32;
        if !(1..=6).contains(&gear_count) {
            gear_count = 3;
        }
        let gears: Vec<i32> = (0..gear_count).map(|i| r[43 + i as usize] as i32).collect();
        let flags = r[26];
        let sys = r[15];
        let mut profile_count = r[50] as i32;
        if !(1..=16).contains(&profile_count) {
            profile_count = 1;
        }
        Some(MouseStatus {
            current_profile: r[1] as i32,
            profile_count,
            current_dpi_level: (r[2] & 0x0F) as i32,
            dpi_levels: levels.to_vec(),
            dpi_level_count: level_count,
            max_dpi,
            dpi_step: step,
            current_polling_gear: ((r[2] >> 4) & 0x0F) as i32,
            polling_gears: gears,
            debounce_ms: r[17] as i32,
            sleep_minutes: r[18] as i32,
            battery_value: (r[19] & 0x7F) as i32,
            battery_state: (r[19] >> 7) as i32,
            lod: (sys & 0x03) as i32,
            ripple: ((sys >> 2) & 1) == 1,
            angle_snap: ((sys >> 3) & 1) == 1,
            motion_sync: ((sys >> 4) & 1) == 1,
            scroll_dir_reverse: ((sys >> 6) & 1) == 1,
            fps20k: (r[52] & 1) == 1,
            profile_support: (flags & 0x20) != 0,
            polling_gears_support: (flags & 0x10) != 0,
            debounce_support: (flags & 0x02) != 0,
        })
    }

    pub fn get_dpi_raw(&self) -> String {
        match self.main_cmd(0x06, &[], 1200) {
            Ok(r) => hex(&r),
            Err(e) => format!("— ({})", e),
        }
    }

    pub fn get_polling_rate_raw(&self) -> String {
        match self.alt_cmd(0x0B, &[0x02], 1200) {
            Ok(r) => hex(&r),
            Err(e) => format!("— ({})", e),
        }
    }

    /// 读按键：`62 <index>`，响应 `62 <index> 00 <type> <data0..3>`（主通道 0xB4）。
    pub fn get_key(&self, index: usize) -> Option<KeyBinding> {
        self.get_key_detail(index).ok()
    }

    /// 读键（带失败原因）：用于区分鼠标休眠拒绝（E4 02）与转发通道无应答（超时）
    pub fn get_key_detail(&self, index: usize) -> Result<KeyBinding, String> {
        let r = self.main_cmd(0x62, &[index as u8], 1200).map_err(|e| {
            if e.starts_with("设备未响应") { format!("refused:{e}") } else { format!("timeout:{e}") }
        })?;
        if r.len() < 4 {
            return Err("timeout:short response".into());
        }
        Ok(KeyBinding::from_response(&r))
    }

    pub fn get_extra_key_list(&self) -> Vec<usize> {
        let mut list = Vec::new();
        let Ok(r) = self.main_cmd(0x61, &[], 1200) else { return list };
        if r.len() < 2 {
            return list;
        }
        let count = r[1] as usize;
        let data = &r[2..];
        let mut pos = 0usize;
        for _ in 0..count {
            if pos >= data.len() {
                break;
            }
            let head = data[pos];
            let index = (head & 31) as usize;
            let len = 2 + (head >> 5) as usize;
            if index > 0 {
                list.push(index);
            }
            pos += len;
        }
        list
    }

    /// 写按键：`52 <index> 00 <type> <data...>`，应答 `E4 00 52` 由辅助读通道 0xB6 返回。
    pub fn set_key(&self, index: usize, binding: &KeyBinding) -> bool {
        let mut payload = [0u8; 60];
        payload[0] = 0x52;
        payload[1] = index as u8;
        payload[3] = binding.func as u8;
        for (i, b) in binding.data.iter().enumerate() {
            if 4 + i < payload.len() {
                payload[4 + i] = *b;
            }
        }
        // 成功应答为 `E4 00 52`；失败（如鼠标休眠）为 `E4 02 52`，必须看状态字节而非只看命令码
        match self.transport.request(
            &payload,
            |r| r.len() >= 3 && r[0] == 0xE4 && r[2] == 0x52,
            false,
            1500,
            Some(0xB6),
            false,
        ) {
            Ok(r) => r.len() >= 3 && r[1] == 0x00,
            Err(_) => false,
        }
    }

    pub fn set_dpi_levels(&self, active_level: i32, levels: &[i32]) -> bool {
        let mut payload = [0u8; 60];
        payload[0] = 0x40;
        payload[1] = active_level as u8;
        payload[2] = active_level as u8;
        payload[3] = active_level as u8;
        for i in 0..5 {
            let v = levels.get(i).copied().unwrap_or(0);
            payload[4 + i * 2] = (v & 0xFF) as u8;
            payload[5 + i * 2] = ((v >> 8) & 0xFF) as u8;
        }
        payload[14] = 5;
        self.transport
            .request(&payload, |r| r.first() == Some(&0xE4) || r.first() == Some(&0x40), false, 1500, None, true)
            .is_ok()
    }

    pub fn set_polling_gear(&self, gear: i32, supported: &[i32]) -> bool {
        let mut payload = [0u8; 60];
        payload[0] = 0x41;
        payload[1] = gear as u8;
        payload[2] = gear as u8;
        for (i, g) in supported.iter().take(6).enumerate() {
            payload[3 + i] = *g as u8;
        }
        payload[9] = supported.len().min(6) as u8;
        self.transport
            .request(&payload, |r| r.first() == Some(&0xE4) || r.first() == Some(&0x41), true, 1500, None, true)
            .is_ok()
    }

    pub fn set_profile(&self, profile: i32) -> bool {
        let mut payload = [0u8; 20];
        payload[0] = 0x0E;
        payload[1] = profile as u8;
        self.transport
            .request(&payload, |r| r.len() >= 3 && r[0] == 0xE4 && r[1] == 0x00 && r[2] == 0x0E, true, 1500, None, true)
            .is_ok()
    }

    pub fn set_debounce(&self, ms: i32) -> bool {
        let mut payload = [0u8; 20];
        payload[0] = 0x43;
        payload[1] = ms as u8;
        self.transport
            .request(&payload, |r| r.len() >= 3 && r[0] == 0xE4 && r[2] == 0x43, true, 1500, None, true)
            .is_ok()
    }

    pub fn set_sensor_features(&self, lod: i32, ripple: bool, angle_snap: bool, motion_sync: bool, scroll_reverse: bool, fps20k: bool) -> bool {
        let mut payload = [0u8; 20];
        payload[0] = 0x42;
        payload[1] = lod as u8;
        payload[2] = if ripple { 1 } else { 2 };
        payload[3] = if angle_snap { 1 } else { 2 };
        payload[4] = if motion_sync { 1 } else { 2 };
        payload[6] = if scroll_reverse { 2 } else { 1 };
        payload[8] = if fps20k { 2 } else { 1 };
        self.transport
            .request(&payload, |r| r.len() >= 3 && r[0] == 0xE4 && r[2] == 0x42, true, 1500, None, true)
            .is_ok()
    }
}

pub fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join("-")
}

// ---------- 全局设备会话 ----------
#[derive(Default)]
pub struct SessionInner {
    pub mouse: Option<Arc<MouseDevice>>,
    pub name: String,
    pub firmware: String,
    pub identity: String,
    pub path: String,
    pub mode: ConnectionMode,
    pub vid: u16,
    pub pid: u16,
}

impl Default for ConnectionMode {
    fn default() -> Self {
        Self::Unknown
    }
}

static SESSION: OnceLock<Mutex<SessionInner>> = OnceLock::new();

pub fn session() -> &'static Mutex<SessionInner> {
    SESSION.get_or_init(|| Mutex::new(SessionInner::default()))
}

pub fn current_device() -> Option<Arc<MouseDevice>> {
    session().lock().unwrap_or_else(|e| e.into_inner()).mouse.clone()
}

pub fn is_connected() -> bool {
    session().lock().unwrap_or_else(|e| e.into_inner()).mouse.is_some()
}

pub fn device_name() -> String {
    let s = session().lock().unwrap_or_else(|e| e.into_inner());
    if s.mouse.is_some() { s.name.clone() } else { "未连接".into() }
}

pub fn device_is_present() -> bool {
    let s = session().lock().unwrap_or_else(|e| e.into_inner());
    s.mouse.is_some() && is_present(s.vid, s.pid)
}

pub fn connect(info: &DeviceInfo) -> Result<(), String> {
    disconnect_silent();
    let transport = Transport::open(info)?;
    let mouse = Arc::new(MouseDevice::new(transport));
    let firmware = mouse.firmware_version();
    let identity = match mouse.device_info() {
        Some((vid, pid)) => format!("{:04X}:{:04X}", vid, pid),
        None => "—".into(),
    };
    {
        let mut s = session().lock().unwrap_or_else(|e| e.into_inner());
        s.name = info.name.clone();
        s.firmware = firmware;
        s.identity = identity;
        s.path = info.path.clone();
        s.mode = info.mode;
        s.vid = info.vid;
        s.pid = info.pid;
        s.mouse = Some(mouse);
    }
    crate::osd::prime_device();
    crate::events::emit(AppEvent::SessionChanged);
    crate::events::emit(AppEvent::ProfileChanged); // 让配置档相关逻辑复位
    Ok(())
}

fn disconnect_silent() {
    let mut s = session().lock().unwrap_or_else(|e| e.into_inner());
    s.mouse = None;
    s.name.clear();
    s.firmware = "—".into();
    s.identity = "—".into();
    s.path.clear();
    s.mode = ConnectionMode::Unknown;
}

pub fn disconnect() {
    disconnect_silent();
    crate::events::emit(AppEvent::SessionChanged);
    crate::events::emit(AppEvent::ProfileChanged);
}

// KeyFunc 引用一下避免未使用警告（协议默认值语义）
#[allow(dead_code)]
pub fn func_for_key(b: &KeyBinding) -> KeyFunc {
    b.func
}
