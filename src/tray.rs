//! 系统托盘图标：左键恢复主窗口，右键菜单（打开 / 查找我的鼠标 / 退出），提示与气泡。

use crate::events::{emit, AppEvent};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO,
    NIIF_WARNING, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics, IMAGE_ICON, LoadIconW,
    LR_LOADFROMFILE, LoadImageW, MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassExW,
    RegisterWindowMessageW, SetForegroundWindow, TrackPopupMenuEx, TranslateMessage, MSG,
    WNDCLASSEXW,
};

const WM_DESTROY: u32 = 0x0002;
const WM_NULL: u32 = 0x0000;
const WM_APP: u32 = 0x8000;
const WM_TRAY_CALLBACK: u32 = WM_APP + 0x10;
const WM_APP_TIP: u32 = WM_APP + 0x11;
const WM_APP_BALLOON: u32 = WM_APP + 0x12;
const WM_APP_QUIT: u32 = WM_APP + 0x13;

const CMD_OPEN: usize = 0x4F01;
const CMD_FIND: usize = 0x4F02;
const CMD_EXIT: usize = 0x4F03;
const ICON_UID: u32 = 1;

struct TrayState {
    started: AtomicBool,
    hwnd: AtomicIsize,
    tip: Mutex<String>,
    balloon: Mutex<Option<(String, String, bool)>>,
}

fn state() -> &'static TrayState {
    static S: OnceLock<TrayState> = OnceLock::new();
    S.get_or_init(|| TrayState {
        started: AtomicBool::new(false),
        hwnd: AtomicIsize::new(0),
        tip: Mutex::new("Wukong Evo".into()),
        balloon: Mutex::new(None),
    })
}

pub fn start() {
    if state().started.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("WukongEvo.Tray".into())
        .spawn(tray_thread);
}

pub fn set_tooltip(text: &str) {
    {
        let mut t = state().tip.lock().unwrap_or_else(|e| e.into_inner());
        *t = if text.is_empty() { "Wukong Evo".into() } else { text.to_string() };
    }
    let h = state().hwnd.load(Ordering::Acquire);
    if h != 0 {
        unsafe {
            PostMessageW(h as HWND, WM_APP_TIP, 0, 0);
        }
    }
}

pub fn show_balloon(title: &str, text: &str, warning: bool) {
    {
        let mut b = state().balloon.lock().unwrap_or_else(|e| e.into_inner());
        *b = Some((title.to_string(), text.to_string(), warning));
    }
    let h = state().hwnd.load(Ordering::Acquire);
    if h != 0 {
        unsafe {
            PostMessageW(h as HWND, WM_APP_BALLOON, 0, 0);
        }
    }
}

fn base_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = ICON_UID;
    nid
}

fn set_tip_text(nid: &mut NOTIFYICONDATAW, tip: &str) {
    let units: Vec<u16> = tip.encode_utf16().take(127).collect();
    for (i, u) in units.iter().enumerate() {
        nid.szTip[i] = *u;
    }
    nid.szTip[units.len()] = 0;
}

fn add_icon(hwnd: HWND) {
    let mut nid = base_data(hwnd);
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY_CALLBACK;
    // 从 assets/app.ico 加载（exe 未内嵌图标资源）
    let ico_path = crate::ui::common::asset("app.ico");
    let wpath = crate::win32::wide(&ico_path.to_string_lossy());
    let cx = unsafe { GetSystemMetrics(493) }; // SM_CXSMICON
    let cy = unsafe { GetSystemMetrics(494) };
    let icon = unsafe {
        LoadImageW(
            std::ptr::null_mut(),
            wpath.as_ptr(),
            IMAGE_ICON,
            cx,
            cy,
            LR_LOADFROMFILE,
        ) as *mut core::ffi::c_void
    };
    let icon = if icon.is_null() {
        unsafe { LoadIconW(std::ptr::null_mut(), 32512usize as *const u16) }
    } else {
        icon
    };
    nid.hIcon = icon;
    let tip = state().tip.lock().map(|t| t.clone()).unwrap_or_else(|_| "Wukong Evo".into());
    set_tip_text(&mut nid, &tip);
    unsafe {
        if Shell_NotifyIconW(NIM_ADD, &nid) == 0 {
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }
}

fn update_tip(hwnd: HWND) {
    let mut nid = base_data(hwnd);
    nid.uFlags = NIF_TIP;
    let tip = state().tip.lock().map(|t| t.clone()).unwrap_or_else(|_| "Wukong Evo".into());
    set_tip_text(&mut nid, &tip);
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn show_balloon_now(hwnd: HWND) {
    let data = state().balloon.lock().ok().and_then(|mut b| b.take());
    let Some((title, text, warning)) = data else { return };
    let mut nid = base_data(hwnd);
    nid.uFlags = NIF_INFO;
    let title_u: Vec<u16> = title.encode_utf16().take(63).collect();
    let text_u: Vec<u16> = text.encode_utf16().take(255).collect();
    for (i, u) in title_u.iter().enumerate() {
        nid.szInfoTitle[i] = *u;
    }
    for (i, u) in text_u.iter().enumerate() {
        nid.szInfo[i] = *u;
    }
    nid.dwInfoFlags = if warning { NIIF_WARNING } else { NIIF_INFO };
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn show_menu(hwnd: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let open = crate::win32::wide("打开 Wukong Evo");
        let find = crate::win32::wide("查找我的鼠标");
        let exit = crate::win32::wide("退出 Wukong Evo");
        AppendMenuW(menu, 0, CMD_OPEN, open.as_ptr());
        AppendMenuW(menu, 0, CMD_FIND, find.as_ptr());
        AppendMenuW(menu, 0x0800, 0, std::ptr::null());
        AppendMenuW(menu, 0, CMD_EXIT, exit.as_ptr());
        let mut pt: POINT = std::mem::zeroed();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenuEx(menu, 0x0002 | 0x0080 | 0x0100, pt.x, pt.y, hwnd, std::ptr::null());
        DestroyMenu(menu);
        match cmd as usize {
            CMD_OPEN => emit(AppEvent::ShowWindow),
            CMD_FIND => emit(AppEvent::TriggerFinder),
            CMD_EXIT => emit(AppEvent::ExitApp),
            _ => {}
        }
        PostMessageW(hwnd, WM_NULL, 0, 0);
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_TRAY_CALLBACK => {
                let ev = (lparam as u32) & 0xFFFF;
                match ev {
                    0x0202 | 0x0203 => emit(AppEvent::ShowWindow), // WM_LBUTTONUP / DBLCLK
                    0x0205 | 0x007B => show_menu(hwnd),             // WM_RBUTTONUP / WM_CONTEXTMENU
                    _ => {}
                }
                0
            }
            WM_APP_TIP => {
                update_tip(hwnd);
                0
            }
            WM_APP_BALLOON => {
                show_balloon_now(hwnd);
                0
            }
            WM_APP_QUIT => {
                let nid = base_data(hwnd);
                Shell_NotifyIconW(NIM_DELETE, &nid);
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                let nid = base_data(hwnd);
                Shell_NotifyIconW(NIM_DELETE, &nid);
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn tray_thread() {
    unsafe {
        let class_name = crate::win32::wide("WukongEvoTrayWindow");
        let title = crate::win32::wide("WukongEvo Tray");
        let hinst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        let taskbar_created = RegisterWindowMessageW(crate::win32::wide("TaskbarCreated").as_ptr());
        let mut wc: WNDCLASSEXW = std::mem::zeroed();
        wc.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        wc.lpfnWndProc = Some(wnd_proc);
        wc.hInstance = hinst;
        wc.lpszClassName = class_name.as_ptr();
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }
        state().hwnd.store(hwnd as isize, Ordering::Release);
        add_icon(hwnd);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if taskbar_created != 0 && msg.message == taskbar_created {
                add_icon(hwnd);
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        state().hwnd.store(0, Ordering::Release);
        let _ = (GetSystemMetrics, MessageBoxW);
    }
}
