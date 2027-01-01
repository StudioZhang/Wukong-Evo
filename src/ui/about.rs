//! 关于页：应用信息、支持设备、功能一览与配置目录入口。

use super::*;

fn divider() -> View {
    Border::new()
        .height(1.0)
        .background(ThemeBrush::CardStroke)
        .into()
}

fn info_row(label: &str, value: &str) -> View {
    let label_view: View = TextBlock::new().text(label).font_size(15.0).into();
    let value_view: View = TextBlock::new()
        .text(value)
        .font_size(15.0)
        .font_weight(FontWeight::SEMI_BOLD)
        .horizontal_alignment(HorizontalAlignment::Right)
        .text_alignment(TextAlignment::Right)
        .text_wrapping(TextWrapping::Wrap)
        .into();
    Grid::new()
        .columns([GridLength::Auto, GridLength::STAR])
        .column_spacing(16.0)
        .children((
            fill(label_view)
                .grid_column(0)
                .vertical_alignment(VerticalAlignment::Center),
            fill(value_view)
                .grid_column(1)
                .vertical_alignment(VerticalAlignment::Center),
        ))
        .into()
}

fn license_row(name: &str, detail: &str, license: &str) -> View {
    let text = StackPanel::new().spacing(2.0).children((
        TextBlock::new()
            .text(name)
            .font_size(15.0)
            .font_weight(FontWeight::SEMI_BOLD),
        TextBlock::new()
            .text(detail)
            .font_size(14.0)
            .text_wrapping(TextWrapping::Wrap)
            .is_text_selection_enabled(true),
    ));
    let badge: View = TextBlock::new()
        .text(license)
        .font_size(14.0)
        .font_weight(FontWeight::SEMI_BOLD)
        .horizontal_alignment(HorizontalAlignment::Right)
        .text_alignment(TextAlignment::Right)
        .text_wrapping(TextWrapping::Wrap)
        .is_text_selection_enabled(true)
        .into();
    Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .column_spacing(24.0)
        .children((
            fill(text).grid_column(0),
            fill(badge)
                .grid_column(1)
                .vertical_alignment(VerticalAlignment::Top),
        ))
        .into()
}

fn license_text(text: &str) -> View {
    TextBlock::new()
        .text(text)
        .font_family("Consolas")
        .font_size(13.5)
        .line_height(19.0)
        .text_wrapping(TextWrapping::Wrap)
        .is_text_selection_enabled(true)
        .into()
}

fn license_expander(title: &str, text: &str) -> View {
    let header: View = TextBlock::new()
        .text(title)
        .font_size(14.5)
        .font_weight(FontWeight::SEMI_BOLD)
        .into();
    Expander::new()
        .header(header)
        .content(license_text(text))
        .is_expanded(false)
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .into()
}

const MIT_LICENSE: &str = "MIT License\n\nCopyright (c) 2027 XYZ Studio\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\nof this software and associated documentation files (the \"Software\"), to deal\nin the Software without restriction, including without limitation the rights\nto use, copy, modify, merge, publish, distribute, sublicense, and/or sell\ncopies of the Software, and to permit persons to whom the Software is\nfurnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all\ncopies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR\nIMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,\nFITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE\nAUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER\nLIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,\nOUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE\nSOFTWARE.";

const UNICODE_LICENSE: &str = "UNICODE LICENSE V3\n\nCOPYRIGHT AND PERMISSION NOTICE\n\nCopyright (c) 1991-2023 Unicode, Inc.\n\nNOTICE TO USER: Carefully read the following legal agreement. BY\nDOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR\nSOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE\nTERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT\nDOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.\n\nPermission is hereby granted, free of charge, to any person obtaining a\ncopy of data files and any associated documentation (the \"Data Files\") or\nsoftware and any associated documentation (the \"Software\") to deal in the\nData Files or Software without restriction, including without limitation\nthe rights to use, copy, modify, merge, publish, distribute, and/or sell\ncopies of the Data Files or Software, and to permit persons to whom the\nData Files or Software are furnished to do so, provided that either (a)\nthis copyright and permission notice appear with all copies of the Data\nFiles or Software, or (b) this copyright and permission notice appear in\nassociated Documentation.\n\nTHE DATA FILES AND SOFTWARE ARE PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY\nKIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF\nMERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF\nTHIRD PARTY RIGHTS.\n\nIN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE\nBE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,\nOR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,\nWHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,\nARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA\nFILES OR SOFTWARE.\n\nExcept as contained in this notice, the name of a copyright holder shall\nnot be used in advertising or otherwise to promote the sale, use or other\ndealings in these Data Files or Software without prior written\nauthorization of the copyright holder.";

impl Root {
    pub(super) fn view_about(&self, ctx: &mut ViewContext<Self>) -> View {
        let header = page_header("关于", "");

        // ---------- 品牌主卡 ----------
        // 关于页用 512px 的 PNG 源图缩放显示；直接加载 app.ico 会取到最小帧再放大，文字和细节会糊
        let icon = asset_image("app_logo.png")
            .width(72.0)
            .height(72.0)
            .stretch(Stretch::Uniform);
        let mut brand: Vec<View> = vec![
            TextBlock::new()
                .text("Wukong Evo")
                .font_size(28.0)
                .font_weight(FontWeight::SEMI_BOLD)
                .into(),
            TextBlock::new()
                .text("JZ M5 本地驱动")
                .font_size(15.0)
                .into(),
        ];
        if self.dev_mode {
            brand.push(
                TextBlock::new()
                    .text("当前处于开发者模式。")
                    .font_size(15.0)
                    .foreground(Color::rgb(0x2B, 0x7B, 0xF8))
                    .into(),
            );
        }
        let intro = TextBlock::new()
            .text("面向 JZ M5 鼠标的原生桌面应用。直接与鼠标通信，可以调整 DPI、按键映射、配置档和智能操作，不必打开网页驱动。")
            .font_size(15.0)
            .text_wrapping(TextWrapping::Wrap);
        let open_btn = Button::new()
            .content("打开配置文件夹")
            .automation_name("打开配置文件夹")
            .on_click(ctx.message(Msg::OpenConfigFolder));
        let mut brand_children: Vec<View> = brand;
        brand_children.push(hspace(2.0));
        brand_children.push(intro.into());
        let hero = card_padded(
            Grid::new()
                .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                .column_spacing(20.0)
                .children((
                    icon.grid_column(0).vertical_alignment(VerticalAlignment::Top),
                    fill(
                        StackPanel::new()
                            .spacing(6.0)
                            .children(brand_children),
                    )
                    .grid_column(1)
                    .vertical_alignment(VerticalAlignment::Center),
                    fill(open_btn)
                        .grid_column(2)
                        .vertical_alignment(VerticalAlignment::Center),
                )),
            24.0,
        );

        // ---------- 设备 ----------
        let device_body: View = if self.connected {
            let fw = if self.firmware.trim().is_empty() || self.firmware == "—" {
                String::new()
            } else {
                format!("，固件版本 {}", self.firmware)
            };
            let detail = format!("{}{}", self.mode.label(), fw);
            Grid::new()
                .columns([GridLength::Auto, GridLength::STAR])
                .column_spacing(12.0)
                .children((
                    fill(dot(GREEN, 9.0))
                        .grid_column(0)
                        .vertical_alignment(VerticalAlignment::Center),
                    fill(
                        StackPanel::new().spacing(3.0).children((
                            TextBlock::new()
                                .text(&self.device_name)
                                .font_size(19.0)
                                .font_weight(FontWeight::SEMI_BOLD),
                            TextBlock::new().text(detail).font_size(15.0),
                        )),
                    )
                    .grid_column(1)
                    .vertical_alignment(VerticalAlignment::Center),
                ))
                .into()
        } else {
            StackPanel::new().spacing(3.0).children((
                TextBlock::new()
                    .text("尚未连接设备")
                    .font_size(19.0)
                    .font_weight(FontWeight::SEMI_BOLD),
                TextBlock::new()
                    .text("连接鼠标或无线接收器后，这里会显示当前设备。")
                    .font_size(15.0)
                    .text_wrapping(TextWrapping::Wrap),
            ))
            .into()
        };
        let device_card = card(vstack(
            12.0,
            vec![
                section_title("设备"),
                device_body,
                TextBlock::new()
                    .text("支持 JZ M5 鼠标和 Wireless Link-KM 2.4G 接收器。")
                    .font_size(15.0)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            ],
        ));

        // ---------- 应用信息 ----------
        let connection = if self.connected {
            let fw = if self.firmware.trim().is_empty() || self.firmware == "—" {
                String::new()
            } else {
                format!("，固件版本 {}", self.firmware)
            };
            format!("{}，{}{}", self.device_name, self.mode.label(), fw)
        } else {
            "尚未连接设备".to_string()
        };
        let config_path = settings::config_dir();
        let config_file = config_path.join("settings.json");
        let info_card = card(vstack(
            12.0,
            vec![
                section_title("应用信息"),
                info_row("应用名称", "Wukong Evo"),
                divider(),
                info_row("版本", VERSION),
                divider(),
                info_row("界面框架", "WinUI 3 和 Rust"),
                divider(),
                info_row("支持设备", "JZ M5 鼠标与 2.4G 接收器"),
                divider(),
                info_row("当前连接", &connection),
                divider(),
                info_row("数据存储", "本地设置文件"),
                divider(),
                TextBlock::new()
                    .text(format!(
                        "所有设置保存在这台电脑上，不联网上传。文件位置：{}",
                        config_file.display()
                    ))
                    .font_size(15.0)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            ],
        ));

        // ---------- 功能一览 ----------
        let features: [(&str, &str, &str); 6] = [
            (
                "\u{E8DE}",
                "按键映射",
                "10 个可编程按键，可设为鼠标、键盘、多媒体、DPI 或回报率循环、配置档与智能操作。左键、右键和滚轮默认锁定，避免误改。",
            ),
            (
                "\u{E9E9}",
                "DPI 与回报率",
                "5 档 DPI 可以自由调整并设为当前档位，回报率支持 125、500 和 1000 Hz。",
            ),
            (
                "\u{E8B7}",
                "配置档",
                "5 个板载配置档，可切换使用，也能按前台程序自动切换。",
            ),
            (
                "\u{E945}",
                "智能操作",
                "用全局快捷键触发启动程序等自定义操作，也可以直接绑定到鼠标按键上。",
            ),
            (
                "\u{E721}",
                "鼠标实用工具",
                "查找我的鼠标：摇晃鼠标、按住 Ctrl 或按下快捷键，就能高亮指针位置。",
            ),
            (
                "\u{E790}",
                "外观",
                "云母、云母 Alt 和亚克力三种窗口材质，主题可跟随系统，也可以固定为浅色或深色。",
            ),
        ];
        let mut feature_cells: Vec<View> = Vec::new();
        for (i, (glyph, title, desc)) in features.into_iter().enumerate() {
            let text = StackPanel::new()
                .spacing(4.0)
                .grid_column(1)
                .children((
                    TextBlock::new()
                        .text(title)
                        .font_size(15.0)
                        .font_weight(FontWeight::SEMI_BOLD),
                    TextBlock::new()
                        .text(desc)
                        .font_size(14.5)
                        .text_wrapping(TextWrapping::Wrap),
                ));
            let cell = Grid::new()
                .columns([GridLength::Auto, GridLength::STAR])
                .column_spacing(12.0)
                .children((
                    icon_box(glyph)
                        .grid_column(0)
                        .vertical_alignment(VerticalAlignment::Top),
                    text,
                ))
                .grid_row((i / 2) as i32)
                .grid_column((i % 2) as i32);
            feature_cells.push(cell.into());
        }
        let feature_grid = Grid::new()
            .rows([GridLength::Auto, GridLength::Auto, GridLength::Auto])
            .columns([GridLength::Star(1.0), GridLength::Star(1.0)])
            .column_spacing(20.0)
            .row_spacing(20.0)
            .children(feature_cells);
        let feature_card = card(vstack(
            14.0,
            vec![section_title("功能一览"), feature_grid.into()],
        ));

        // ---------- 开源项目与协议 ----------
        let projects: [(&str, &str, &str); 6] = [
            (
                "Windows Reactor 与 windows-rs",
                "windows、windows-sys 等 16 个 crates，0.101.0，© Microsoft Corporation",
                "MIT OR Apache-2.0",
            ),
            (
                "Serde",
                "serde、serde_core、serde_derive、serde_json，1.0.x，© Erick Tryzelaar、David Tolnay",
                "MIT OR Apache-2.0",
            ),
            (
                "dtolnay crates",
                "itoa 1.0.19、proc-macro2 1.0.107、quote 1.0.47、syn 2.0.119 与 3.0.10、zmij 1.0.23，© David Tolnay",
                "MIT OR Apache-2.0",
            ),
            (
                "memchr",
                "2.8.4，© Andrew Gallant",
                "Unlicense OR MIT",
            ),
            (
                "unicode-ident",
                "1.0.27，© David Tolnay、Unicode, Inc.",
                "(MIT OR Apache-2.0) AND Unicode-3.0",
            ),
            (
                "Rust 标准库",
                "随应用静态链接，© Rust Project Developers",
                "MIT OR Apache-2.0",
            ),
        ];
        let mut oss_children: Vec<View> = vec![
            section_title("开源项目"),
            TextBlock::new()
                .text("Wukong Evo 使用了以下开源项目，感谢作者与社区。")
                .font_size(15.0)
                .text_wrapping(TextWrapping::Wrap)
                .into(),
        ];
        for (i, (name, detail, license)) in projects.into_iter().enumerate() {
            if i > 0 {
                oss_children.push(divider());
            }
            oss_children.push(license_row(name, detail, license));
        }
        let oss_card = card(vstack(12.0, oss_children));

        let license_card = card(vstack(
            12.0,
            vec![
                section_title("开源协议"),
                TextBlock::new()
                    .text("Wukong Evo 以 MIT 许可发布。第三方组件分别适用 MIT、Apache-2.0、Unlicense 与 Unicode-3.0。完整声明见仓库根目录的 LICENSE 与 THIRD-PARTY-NOTICES.md，协议正文可在下方展开查看。")
                    .font_size(15.0)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
                license_expander("MIT License", MIT_LICENSE),
                license_expander("Unicode License V3", UNICODE_LICENSE),
            ],
        ));

        page_scroll(vstack(
            18.0,
            vec![header, hero, device_card, info_card, feature_card, oss_card, license_card],
        ))
    }
}
