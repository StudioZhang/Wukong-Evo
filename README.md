# Wukong Evo

JZ M5 鼠标的 Windows 本地配置工具。用 Rust 编写界面与逻辑（WinUI 3 / windows-reactor），通过 USB HID 直接与鼠标通信，在本地完成网页驱动（`wukong.jd.com`）的各项设置，无需浏览器。

## 功能

- 设备：连接方式（有线 / 2.4G 接收器）、固件版本、电量、休眠时间，多设备切换与自动重连
- DPI 与回报率：读取 5 档 DPI、切换当前档位、自定义档位、切换回报率，写入后读回校验
- 按键映射：左键、右键、中键、DPI 键与侧键，映射到鼠标功能、键盘按键、快捷操作或智能操作（打开网址、输入文本等）；默认功能受保护，写入失败可识别
- 智能操作：保存一组可复用的动作（网址、文本等），供按键映射与按应用规则引用
- 鼠标设置：防抖时间、传感器开关、主滚轮与侧滚轮方向反转、指针速度与指针加速
- 按应用规则：为不同应用保存独立配置档，切换时弹出屏幕提示
- 外观：Mica / MicaAlt / Acrylic 三种窗口材质，浅色、深色与跟随系统
- 查找我的鼠标：全屏压暗并显示跟随光标的聚光灯，叠加层由 D3D11 与 DirectComposition 合成，移动跟手、不影响其他窗口操作
- 托盘常驻、开机自启、单实例运行

## 环境要求

- Windows 10 19041 及以上（x64 或 ARM64）
- Windows App Runtime 2.6.4 及以上
- 支持的设备

| 设备 | VID | PID | 说明 |
|---|---|---|---|
| JZ M5 | 0x362D | 0xD20F | USB 有线直连 |
| Wireless Link-KM | 0x362D | 0xD107 | 2.4G 接收器（USB-A） |
| Wireless Link-KM | 0x362D | 0xD108 | 2.4G 接收器（USB-C） |

## 构建

需要 Rust 1.95 及以上（edition 2024）。Windows 上使用 GNU 工具链时，需保证 `as`、`dlltool` 等 binutils 在 PATH 中；MSVC 工具链同样可用。

x64 构建：

```bash
cargo build --release
cp -r assets/. target/release/assets/     # 运行期从 exe 同目录的 assets 读取图片与图标
./target/release/wukong-evo.exe
```

ARM64 交叉编译（需 `rustup target add aarch64-pc-windows-msvc`，以及 ARM64 的 Windows SDK/CRT 链接库）：

```bash
cargo build --release --target aarch64-pc-windows-msvc
cp -r assets/. target/aarch64-pc-windows-msvc/release/assets/
```

打包安装程序（Inno Setup 7，按用户安装，无需管理员权限）：

```bash
cd installer
"$LOCALAPPDATA/Programs/Inno Setup 7/ISCC.exe" wukong-evo.iss
"$LOCALAPPDATA/Programs/Inno Setup 7/ISCC.exe" /DBuildArch=arm64 wukong-evo.iss
# 产物：dist/WukongEvo-<版本>-x64-Setup.exe、dist/WukongEvo-<版本>-arm64-Setup.exe
```

图标与关于页 Logo 由 1024×1024 源图生成（`assets/app_logo.png` 供界面缩放使用，`assets/app.ico` 含 16~256 九档帧）：

```bash
python tools/build_app_icon.py <1024x1024源图.png>
```

电池图标素材由脚本生成，可重复执行，输出稳定：

```bash
python tools/gen_battery_svgs.py
```

## 目录结构

```
.
├── Cargo.toml / Cargo.lock
├── src/
│   ├── main.rs              程序入口、单实例
│   ├── hid.rs               HID 收发与协议编解码
│   ├── settings.rs          设置持久化（%LocalAppData%\WukongEvo\settings.json）
│   ├── hostactions.rs       开机自启、指针参数、按应用规则、电量
│   ├── osd.rs               屏幕提示（分层窗口）
│   ├── finder.rs            查找我的鼠标：全屏叠加层与事件
│   ├── overlay.rs           聚光灯 GPU 合成（D3D11 + DXGI + DirectComposition）
│   ├── tray.rs              托盘图标与菜单
│   ├── wheel.rs             滚轮相关
│   ├── keymap.rs            按键编码与默认键值
│   └── ui/                  各页面：设备、DPI、按键映射、按应用规则、鼠标设置、智能操作、查找我的鼠标、外观、关于
├── assets/                  运行期图片、图标（app.ico / app_logo.png）与 168 个电池 SVG
├── tools/gen_battery_svgs.py
├── tools/build_app_icon.py  由 1024 源图生成 app_logo.png 与多尺寸 app.ico
├── installer/wukong-evo.iss
├── LICENSE
└── THIRD-PARTY-NOTICES.md
```

## 许可

[MIT](LICENSE)。第三方组件、行为参考与内置素材的来源见 [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)。

内置的鼠标产品图来自 JZ M5 产品接口的公开图片，权利属于原厂商，不属于本项目的 MIT 许可范围。

本项目为互操作性目的独立实现，与 JZ、Keychron、Logitech、Microsoft 均无关联，仓库不包含厂商固件、驱动或网页脚本。

## 已知限制

- 仅适配 JZ M5 及其接收器；蓝牙模式未实测
- 2.4G 接收器在鼠标深度休眠或无线转发通道异常时，配置命令会超时无应答（鼠标移动不受影响）；软件会自动重试，链路恢复后自动填回按键与电量，持续无应答时需将鼠标电源开关关闭再打开让鼠标重新上电（实测拔插接收器无效，鼠标端电源重启才会重建无线链路）
- 显示器热插拔或分辨率切换后，聚光灯叠加层不会重建，重新触发「查找我的鼠标」即可恢复
- 按应用规则依赖前台窗口变化，全屏独占游戏下可能不触发
