//! 设备页：连接状态、可用设备列表与设备信息。

use super::*;

impl Root {
    pub(super) fn view_device(&self, ctx: &mut ViewContext<Self>) -> View {
        let header = page_header("设备", "");

        // ---------- 顶部状态卡 ----------
        let name = if self.connected {
            self.device_name.clone()
        } else {
            "未连接设备".to_string()
        };
        let status = if self.connected {
            "已连接，现在可以调整鼠标的各项设置。".to_string()
        } else {
            "在下方选择一个设备并连接，连接后即可调整各项设置。".to_string()
        };
        let mut actions: Vec<View> = Vec::new();
        if self.connected {
            actions.push(
                Button::new()
                    .content("断开连接")
                    .on_click(ctx.message(Msg::DisconnectDevice))
                    .into(),
            );
        } else {
            actions.push(
                Button::new()
                    .style(ButtonStyle::Accent)
                    .content("连接所选设备")
                    .is_enabled(self.selected_device < self.devices.len())
                    .on_click(ctx.message(Msg::ConnectSelected))
                    .into(),
            );
        }
        actions.push(
            Button::new()
                .style(ButtonStyle::Subtle)
                .content("刷新设备列表")
                .on_click(ctx.message(Msg::RefreshDevices))
                .into(),
        );
        let hero = card_padded(
            Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(18.0)
                .children((
                    fill(
                        StackPanel::new().spacing(6.0).children((
                            TextBlock::new()
                                .text(&name)
                                .font_size(28.0)
                                .font_weight(FontWeight::SEMI_BOLD)
                                .text_wrapping(TextWrapping::Wrap),
                            TextBlock::new()
                                .text(&status)
                                .font_size(15.0)
                                .text_wrapping(TextWrapping::Wrap),
                            hspace(8.0),
                            hstack(10.0, actions),
                        )),
                    )
                    .grid_column(0)
                    .vertical_alignment(VerticalAlignment::Center),
                    asset_image("mouse_hero.png")
                        .max_height(200.0)
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center),
                )),
            24.0,
        );

        // ---------- 可用设备 ----------
        let mut rows: Vec<View> = Vec::new();
        for (i, d) in self.devices.iter().enumerate() {
            let selected = i == self.selected_device;
            let this_connected = self.connected && self.path == d.path;
            let info = vstack(
                1.0,
                vec![
                    TextBlock::new()
                        .text(&d.name)
                        .font_size(15.0)
                        .font_weight(FontWeight::SEMI_BOLD)
                        .text_wrapping(TextWrapping::Wrap)
                        .into(),
                    TextBlock::new()
                        .text(d.mode.short_label())
                        .font_size(14.5)
                        .into(),
                ],
            );
            let action: View = if this_connected {
                TextBlock::new()
                    .text("正在使用")
                    .font_size(15.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .into()
            } else {
                Button::new()
                    .style(ButtonStyle::Accent)
                    .content("连接")
                    .automation_name(format!("连接 {}（{}）", d.name, d.mode.short_label()))
                    .is_enabled(!this_connected)
                    .on_click(ctx.callback(move |_: ()| Msg::ConnectDevice(i)))
                    .into()
            };
            let row = Border::new()
                .background(ThemeBrush::CardBackground)
                .border_brush(if selected {
                    ThemeBrush::Accent
                } else {
                    ThemeBrush::CardStroke
                })
                .border_thickness(Thickness::uniform(if selected { 1.5 } else { 1.0 }))
                .corner_radius(CornerRadius::uniform(8.0))
                .padding(Thickness::new(12.0, 10.0, 10.0, 10.0))
                .content(
                    Grid::new()
                        .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
                        .column_spacing(10.0)
                        .children((
                            fill(dot(if this_connected { GREEN } else { GRAY }, 8.0))
                                .grid_column(0)
                                .vertical_alignment(VerticalAlignment::Center),
                            fill(info)
                                .grid_column(1)
                                .vertical_alignment(VerticalAlignment::Center),
                            fill(action)
                                .grid_column(2)
                                .vertical_alignment(VerticalAlignment::Center),
                        )),
                );
            rows.push(row.into());
        }
        if rows.is_empty() {
            rows.push(
                TextBlock::new()
                    .text("没有检测到设备。请检查鼠标或接收器是否已经插好，然后刷新列表。")
                    .font_size(15.0)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
        }
        let devices_card = card(vstack(
            12.0,
            vec![
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(12.0)
                    .children((
                        fill(section_title("可用设备")).grid_column(0),
                        fill(
                            Button::new()
                                .style(ButtonStyle::Subtle)
                                .content("刷新")
                                .on_click(ctx.message(Msg::RefreshDevices)),
                        )
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center),
                    ))
                    .into(),
                vstack(8.0, rows),
            ],
        ));

        // ---------- 设备信息 ----------
        let items = vec![
            (
                "固件版本",
                if self.connected {
                    self.firmware.clone()
                } else {
                    "—".into()
                },
            ),
            (
                "连接模式",
                if self.connected {
                    self.mode.label().to_string()
                } else {
                    "—".into()
                },
            ),
            ("电池电量", self.battery_text.clone()),
            ("自动休眠", self.sleep_text.clone()),
        ];
        let info_card = card(vstack(
            12.0,
            vec![section_title("设备信息"), info_grid(items)],
        ));

        // 两栏等高对齐
        let two_cols = Grid::new()
            .columns([GridLength::Star(1.0), GridLength::Star(1.0)])
            .column_spacing(16.0)
            .children((
                fill(devices_card)
                    .grid_column(0)
                    .vertical_alignment(VerticalAlignment::Stretch),
                fill(info_card)
                    .grid_column(1)
                    .vertical_alignment(VerticalAlignment::Stretch),
            ));

        page_scroll(vstack(18.0, vec![header, hero, two_cols.into()]))
    }
}
