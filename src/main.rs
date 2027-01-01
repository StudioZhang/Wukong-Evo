#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod events;
mod finder;
mod hid;
mod hostactions;
mod keymap;
mod osd;
mod overlay;
mod settings;
mod tray;
mod ui;
mod wheel;
mod win32;

use events::{emit, AppEvent};
use windows_sys::Win32::Foundation::{GetLastError, HANDLE};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject,
};

const ERROR_ALREADY_EXISTS: u32 = 183;
const EVENT_MODIFY_STATE: u32 = 0x0002;

/// 单实例：已有实例运行时唤回其主窗口并退出本次启动。
fn single_instance() -> Option<HANDLE> {
    unsafe {
        let name = win32::wide("WukongEvo.SingleInstance");
        let mutex = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let ev_name = win32::wide("WukongEvo.ShowWindow");
            let ev = OpenEventW(EVENT_MODIFY_STATE, 0, ev_name.as_ptr());
            if !ev.is_null() {
                SetEvent(ev);
            }
            return None;
        }
        let ev_name = win32::wide("WukongEvo.ShowWindow");
        let show_event = CreateEventW(std::ptr::null(), 0, 0, ev_name.as_ptr());
        if !show_event.is_null() {
            let ev_addr = show_event as isize;
            std::thread::Builder::new()
                .name("WukongEvo.SingleInstanceWatch".into())
                .spawn(move || loop {
                    let ev = ev_addr as HANDLE;
                    let r = WaitForSingleObject(ev, 0xFFFFFFFF);
                    if r == 0 {
                        emit(AppEvent::ShowWindow);
                    }
                })
                .ok();
        }
        Some(mutex)
    }
}

fn main() {
    let _mutex = match single_instance() {
        Some(m) => m,
        None => return,
    };

    win32::ensure_right_handed_mouse();
    // 依据当前设置启动后台服务
    let finder_opts = finder::FinderOptions::from_settings();
    finder::start();
    finder::update_options(finder_opts);
    osd::start();
    tray::start();
    hostactions::start_host_actions();
    hostactions::start_app_profiles();
    hostactions::start_battery_monitor();
    wheel::start();

    ui::run();
    // 进程退出时系统自动清理托盘图标与线程
}
