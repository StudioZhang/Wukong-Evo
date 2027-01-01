# 第三方组件与素材声明

Wukong Evo 以 MIT 许可证发布（见 [LICENSE](LICENSE)）。本文汇总随仓库分发、链接进可执行文件或用于构建的第三方组件，以及内置素材的来源与权利归属。

## 1. Rust 依赖

可执行文件 `wukong-evo.exe` 静态链接以下 crates。版本锁定于仓库根目录的 `Cargo.lock`。

| 组件 | 版本 | 许可证（SPDX） | 上游 |
|---|---|---|---|
| `windows` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-collections` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-core` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-future` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-implement` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-interface` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-link` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-numerics` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-reactor` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-reference` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-result` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-strings` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-sys` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-threading` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-time` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `windows-window` | 0.101.0 | MIT OR Apache-2.0 | https://github.com/microsoft/windows-rs |
| `serde` | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `serde_core` | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `serde_derive` | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `serde_json` | 1.0.157 | MIT OR Apache-2.0 | https://github.com/serde-rs/json |
| `itoa` | 1.0.19 | MIT OR Apache-2.0 | https://github.com/dtolnay/itoa |
| `memchr` | 2.8.4 | Unlicense OR MIT | https://github.com/BurntSushi/memchr |
| `proc-macro2` | 1.0.107 | MIT OR Apache-2.0 | https://github.com/dtolnay/proc-macro2 |
| `quote` | 1.0.47 | MIT OR Apache-2.0 | https://github.com/dtolnay/quote |
| `syn` | 2.0.119 | MIT OR Apache-2.0 | https://github.com/dtolnay/syn |
| `syn` | 3.0.10 | MIT OR Apache-2.0 | https://github.com/dtolnay/syn |
| `unicode-ident` | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | https://github.com/dtolnay/unicode-ident |
| `zmij` | 1.0.23 | MIT | https://github.com/dtolnay/zmij |

许可适用方式：

- 标为 `MIT OR Apache-2.0` 的组件统一按 **MIT** 许可使用；`memchr` 按 **MIT** 使用。
- `unicode-ident` 同时受 **Unicode-3.0** 约束，其许可正文见第 2 节。
- `windows-*` 系列版权归 Microsoft Corporation 所有；其余各组件版权归其各自作者所有，版权声明一并列于第 2 节 MIT 正文之后。

## 2. 许可正文

### 2.1 MIT License

适用对象：本项目 Wukong Evo，以及上表中按 MIT 使用的全部组件。

```
MIT License

Copyright (c) 2027 XYZ Studio

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

第三方组件的版权声明：

- `windows` 及 `windows-*`：Copyright (c) Microsoft Corporation
- `serde`、`serde_core`、`serde_derive`、`serde_json`：Copyright (c) Erick Tryzelaar、David Tolnay
- `itoa`、`proc-macro2`、`quote`、`syn`、`unicode-ident`、`zmij`：Copyright (c) David Tolnay
- `memchr`：Copyright (c) 2015 Andrew Gallant

### 2.2 Unicode License V3

适用对象：`unicode-ident`（随 `proc-macro2`、`syn`、`serde_derive` 作为编译期依赖引入）。

```
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2023 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.
```

## 3. 系统组件与运行时

程序调用的 Direct3D 11、DXGI、DirectComposition、DirectWrite、DWM、GDI、SetupAPI、HID 等均为 Windows 操作系统自带组件，不随本仓库分发。界面框架依赖 .NET 的 `Microsoft.WindowsAppRuntime`（Windows App Runtime 2.6.4 及以上），由用户环境提供或在安装时由系统组件部署，仓库内不包含其二进制文件。

## 4. 行为参考，不含第三方代码

- **Microsoft PowerToys**（MIT，Copyright (c) Microsoft Corporation）：本项目在「查找我的鼠标」聚光灯、按键映射、按应用规则等功能的交互行为与参数上以其为参考。仓库内不包含 PowerToys 的源代码，亦未复制其文件；若后续引入其代码，须在本节补列 Microsoft 的版权与许可声明。
- **Logitech Options+**：仅在界面信息架构与命名习惯上作为功能参照。本项目与 Logitech 无任何关联，亦未使用其代码或素材。

## 5. 内置素材

| 文件 | 来源与权利归属 |
|---|---|
| `assets/mouse_hero.png`、`mouse_view_left.png`、`mouse_view_right.png`、`mouse_front.png`、`mouse_keys_light.png`、`mouse_keys_dark.png` | 裁剪、去底与合成自 `launcher.keychron.cn` 上 JZ M5 产品接口返回的公开图片。图片版权归原权利人（JZ / Keychron）所有，此处仅用于展示对应设备外观；本项目不主张其著作权，也不对其授予再许可。 |
| `assets/key_hl_dpi.png`、`key_hl_left.png`、`key_hl_mid.png`、`key_hl_right.png`、`key_hl_side.png` | 作者用 Affinity 绘制的按键色块蒙版，按颜色提取轮廓并与上表照片合成，属本项目制作。 |
| `assets/app.ico` | 作者自制图像生成的应用程序图标。 |
| `assets/battery/*.svg` | 由 `tools/gen_battery_svgs.py` 程序化生成的电池状态图标，本项目原创。 |
| `src/ui/key_hit_rle.bin` 等由源码生成的查找表 | 由上述素材计算得出，属本项目制作。 |

厂商网页驱动的页面、脚本与设备配置 JSON（`launcher.keychron.cn` / `wukong.jd.com`）不属于本项目，也未包含在仓库中。

厂商素材的再分发提示：内置产品图的权利属于原厂商而非本项目。若计划公开托管本仓库，请确认符合原厂商对图片使用的要求；如收到权利人异议，应移除或替换对应文件。替换后程序仍可构建，仅设备外观图显示为缺省占位。

## 6. 构建与打包工具（不随仓库分发）

| 工具 | 用途 | 许可证 |
|---|---|---|
| Rust 工具链（rustc、cargo、rustfmt、clippy） | 编译 | MIT OR Apache-2.0 |
| Inno Setup 7 | 生成 Windows 安装包 | Inno Setup License |
| Python 3、Pillow | 运行素材生成脚本 | PSF License、MIT-CMU |

## 7. 互操作性说明

本项目为互操作性目的独立实现，通过 USB HID 与 JZ M5 鼠标通信，用于在 Windows 上替代厂商配置软件。仓库不包含厂商固件、驱动程序或网页脚本；`PROJECT.md` 中记录的协议细节来自对自有设备 USB 通信的观察。程序仅在用户主动操作时按需写入设备参数，不修改固件。
