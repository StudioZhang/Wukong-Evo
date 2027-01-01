//! 鼠标设置页：按键防抖、传感器特性、Windows 指针与滚轮行为、应用行为。

use super::*;

fn row(title: &str, control: impl Into<View>) -> View {
    let control = control.into();
    Grid::new()
        .columns([GridLength::STAR, GridLength::Auto])
        .column_spacing(16.0)
        .children((
            fill(
                TextBlock::new()
                    .text(title)
                    .font_size(14.0)
                    .font_weight(FontWeight::SEMI_BOLD)
                    .text_wrapping(TextWrapping::Wrap),
            )
            .grid_column(0)
            .vertical_alignment(VerticalAlignment::Center),
            fill(control)
                .grid_column(1)
                .vertical_alignment(VerticalAlignment::Center),
        ))
        .into()
}

fn divider() -> View {
    Border::new()
        .height(1.0)
        .background(ThemeBrush::CardStroke)
        .into()
}

impl Root {
    pub(super) fn view_settings(&self, ctx: &mut ViewContext<Self>) -> View {
        let header = page_header("鼠标设置", "");
        let mut children: Vec<View> = vec![header];

        if !self.connected {
            children.push(
                InfoBar::new()
                    .title("未连接设备")
                    .severity(InfoBarSeverity::Informational)
                    .is_open(true)
                    .is_closable(false)
                    .into(),
            );
        }

        let status = self.status.as_ref();
        let device_ready = self.connected && status.is_some();

        // ---------- 按键防抖 ----------
        let current_debounce = status.map(|s| s.debounce_ms).unwrap_or(-1);
        let mut debounce_options: Vec<i32> = vec![0, 2, 4, 6, 8, 10, 12, 14, 16];
        if current_debounce > 0 && !debounce_options.contains(&current_debounce) {
            debounce_options.push(current_debounce);
            debounce_options.sort_unstable();
        }
        let mut debounce_btns: Vec<View> = Vec::new();
        for ms in debounce_options {
            let checked = current_debounce == ms;
            let tb = ToggleButton::new()
                .is_checked(checked)
                .content(format!("{ms} ms"))
                .is_enabled(device_ready)
                .on_is_checked_changed(ctx.callback(move |on: Option<bool>| {
                    if on.unwrap_or(false) {
                        Msg::DebounceSet(ms, true)
                    } else {
                        Msg::Noop
                    }
                }));
            debounce_btns.push(tb.into());
        }
        let debounce_card = card(vstack(
            12.0,
            vec![section_title("按键防抖"), hstack(8.0, debounce_btns)],
        ));
        children.push(debounce_card);

        // ---------- 按键映射 ----------
        let lock_card = card(vstack(
            12.0,
            vec![
                section_title("按键映射"),
                divider(),
                row(
                    "锁定左键、右键与滚轮功能",
                    ToggleSwitch::new()
                        .is_on(self.lock_primary_buttons)
                        .on_toggled(ctx.callback(|on: bool| Msg::PrimaryLockToggled(on))),
                ),
            ],
        ));
        children.push(lock_card);

        // ---------- 滚轮 ----------
        let scroll_card = card(vstack(
            14.0,
            vec![
                section_title("滚轮"),
                divider(),
                row(
                    "主滚轮方向反转",
                    ToggleSwitch::new()
                        .is_on(status.map(|s| s.scroll_dir_reverse).unwrap_or(false))
                        .is_enabled(device_ready)
                        .on_toggled(ctx.callback(|on: bool| Msg::SensorToggled(3, on))),
                ),
                divider(),
                row(
                    "侧滚轮方向反转",
                    ToggleSwitch::new()
                        .is_on(self.side_scroll_reverse)
                        .is_enabled(device_ready && self.side_scroll_supported && !self.side_scroll_busy)
                        .on_toggled(ctx.callback(|on: bool| Msg::SideScrollToggled(on))),
                ),
            ],
        ));
        children.push(scroll_card);

        // ---------- 传感器特性 ----------
        let sensor_card = card(vstack(
            14.0,
            vec![
                section_title("传感器特性"),
                divider(),
                row(
                    "涟漪控制（Ripple Control）",
                    ToggleSwitch::new()
                        .is_on(status.map(|s| s.ripple).unwrap_or(false))
                        .is_enabled(device_ready)
                        .on_toggled(ctx.callback(|on: bool| Msg::SensorToggled(0, on))),
                ),
                divider(),
                row(
                    "直线修正（Angle Snapping）",
                    ToggleSwitch::new()
                        .is_on(status.map(|s| s.angle_snap).unwrap_or(false))
                        .is_enabled(device_ready)
                        .on_toggled(ctx.callback(|on: bool| Msg::SensorToggled(1, on))),
                ),
                divider(),
                row(
                    "MotionSync",
                    ToggleSwitch::new()
                        .is_on(status.map(|s| s.motion_sync).unwrap_or(false))
                        .is_enabled(device_ready)
                        .on_toggled(ctx.callback(|on: bool| Msg::SensorToggled(2, on))),
                ),
            ],
        ));
        children.push(sensor_card);

        // ---------- Windows 鼠标行为 ----------
        let speed_ctrl = hstack(
            10.0,
            vec![
                Slider::new()
                    .minimum(1.0)
                    .maximum(20.0)
                    .step_frequency(1.0)
                    .value(self.pointer_speed)
                    .width(220.0)
                    .on_value_changed(ctx.callback(|v: f64| Msg::PointerSpeedChanged(v)))
                    .into(),
                TextBlock::new()
                    .text(format!("{:.0}", self.pointer_speed))
                    .font_size(13.0)
                    .width(28.0)
                    .text_alignment(TextAlignment::Right)
                    .vertical_alignment(VerticalAlignment::Center)
                    .into(),
            ],
        );
        let wheel_ctrl = hstack(
            10.0,
            vec![
                Slider::new()
                    .minimum(1.0)
                    .maximum(15.0)
                    .step_frequency(1.0)
                    .value(self.wheel_lines)
                    .width(220.0)
                    .on_value_changed(ctx.callback(|v: f64| Msg::WheelLinesChanged(v)))
                    .into(),
                TextBlock::new()
                    .text(format!("{:.0} 行/格", self.wheel_lines))
                    .font_size(13.0)
                    .width(64.0)
                    .text_alignment(TextAlignment::Right)
                    .vertical_alignment(VerticalAlignment::Center)
                    .into(),
            ],
        );
        let win_card = card(vstack(
            14.0,
            vec![
                section_title("Windows 鼠标行为"),
                divider(),
                row("指针速度", speed_ctrl),
                divider(),
                row(
                    "提高指针精确度",
                    ToggleSwitch::new()
                        .is_on(self.pointer_accel)
                        .on_toggled(ctx.callback(|on: bool| Msg::PointerAccelToggled(on))),
                ),
                divider(),
                row("滚轮滚动行数", wheel_ctrl),
            ],
        ));
        children.push(win_card);

        // ---------- 应用行为 ----------
        let app_card = card(vstack(
            14.0,
            vec![
                section_title("应用行为"),
                divider(),
                row(
                    "最小化到系统托盘",
                    ToggleSwitch::new()
                        .is_on(self.minimize_to_tray)
                        .on_toggled(ctx.callback(|on: bool| Msg::MinimizeToTrayToggled(on))),
                ),
                divider(),
                row(
                    "开机自动启动",
                    ToggleSwitch::new()
                        .is_on(self.autostart)
                        .on_toggled(ctx.callback(|on: bool| Msg::AutoStartToggled(on))),
                ),
                divider(),
                row(
                    "屏幕提示（OSD）",
                    ToggleSwitch::new()
                        .is_on(self.osd_enabled)
                        .on_toggled(ctx.callback(|on: bool| Msg::OsdToggled(on))),
                ),
            ],
        ));
        children.push(app_card);

        page_scroll(vstack(18.0, children))
    }
}
