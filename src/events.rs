//! 全局事件通道：后台线程（HID 读取线程、托盘、单实例、配置档轮询）→ UI。

use std::sync::mpsc::{channel as mpsc_channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug)]
pub enum AppEvent {
    /// 托盘 / 第二实例请求显示主窗口
    ShowWindow,
    /// 托盘请求退出
    ExitApp,
    /// 托盘请求预览「查找我的鼠标」
    TriggerFinder,
    /// 设备主动上报了状态
    DevicePush,
    /// 连接状态变化（已连接 / 已断开）
    SessionChanged,
    /// 按应用自动切换配置档已执行
    ProfileChanged,
    /// 设备列表发生变化（热插拔）
    DevicesChanged,
    /// 标准鼠标输入报告更新（滚轮增量）
    WheelTick,
}

struct Channel {
    tx: Sender<AppEvent>,
    rx: Mutex<Receiver<AppEvent>>,
}

static CHANNEL: OnceLock<Channel> = OnceLock::new();

fn channel() -> &'static Channel {
    CHANNEL.get_or_init(|| {
        let (tx, rx) = mpsc_channel();
        Channel { tx, rx: Mutex::new(rx) }
    })
}

pub fn emit(event: AppEvent) {
    let _ = channel().tx.send(event);
}

/// 阻塞等待下一个事件（供组件后台监听任务调用）。
pub fn recv_timeout(ms: u64) -> Option<AppEvent> {
    let ch = channel();
    let rx = ch.rx.lock().unwrap_or_else(|e| e.into_inner());
    match rx.recv_timeout(std::time::Duration::from_millis(ms)) {
        Ok(e) => Some(e),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            drop(rx);
            None
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            drop(rx);
            std::thread::sleep(std::time::Duration::from_millis(50));
            None
        }
    }
}
