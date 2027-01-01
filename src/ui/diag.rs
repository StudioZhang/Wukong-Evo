//! 协议诊断页（开发者模式）：原始状态帧与运行日志。

use super::*;

impl Root {
    pub(super) fn view_diag(&self, ctx: &mut ViewContext<Self>) -> View {
        let header = page_header(
            "协议诊断",
            "查看设备原始数据帧与应用运行日志，便于排查连接与协议问题。在导航栏左下角连续点击版本号 5 次可切换开发者模式。",
        );
        let mut children: Vec<View> = vec![header];

        if self.connected {
            children.push(
                InfoBar::new()
                    .title("已连接设备")
                    .message(format!(
                        "{}，固件 {}，{}",
                        self.device_name,
                        self.firmware,
                        self.mode.label()
                    ))
                    .severity(InfoBarSeverity::Success)
                    .is_open(true)
                    .is_closable(false)
                    .into(),
            );
        } else {
            children.push(
                InfoBar::new()
                    .title("未连接设备")
                    .message("请先在「设备」页连接鼠标，再读取原始状态帧。")
                    .severity(InfoBarSeverity::Informational)
                    .is_open(true)
                    .is_closable(false)
                    .into(),
            );
        }

        // ---------- 设备信息 ----------
        let info_items = vec![
            (
                "设备名称",
                if self.connected {
                    self.device_name.clone()
                } else {
                    "—".into()
                },
            ),
            ("固件版本", self.firmware.clone()),
            (
                "连接模式",
                if self.connected {
                    self.mode.label().to_string()
                } else {
                    "—".into()
                },
            ),
            ("设备标识", self.identity.clone()),
        ];
        let mut info_children: Vec<View> = vec![section_title("设备信息"), info_grid(info_items)];
        if !self.path.is_empty() {
            info_children.push(hspace(2.0));
            info_children.push(muted("设备接口路径", 11.5));
            info_children.push(
                TextBlock::new()
                    .text(&self.path)
                    .font_size(11.5)
                    .opacity(0.78)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );
        }
        children.push(card(vstack(12.0, info_children)));

        // ---------- 原始数据帧 ----------
        let raw_card = card(vstack(
            12.0,
            vec![
                section_title("原始数据帧"),
                section_sub("通过主通道发送 GetStatus（0x06）或回报率命令获取的原始十六进制返回帧。"),
                hstack(
                    10.0,
                    vec![
                        Button::new()
                            .style(ButtonStyle::Accent)
                            .content("读取状态原始帧")
                            .is_enabled(self.connected)
                            .on_click(ctx.message(Msg::DiagRawStatus))
                            .into(),
                        Button::new()
                            .content("读取回报率原始帧")
                            .is_enabled(self.connected)
                            .on_click(ctx.message(Msg::DiagRawRate))
                            .into(),
                    ],
                ),
                field(
                    "状态帧（GetStatus / 0x06）",
                    TextBox::new()
                        .text(&self.diag_raw_status)
                        .is_read_only(true)
                        .accepts_return(true)
                        .text_wrapping(TextWrapping::Wrap)
                        .height(76.0)
                        .horizontal_alignment(HorizontalAlignment::Stretch),
                ),
                field(
                    "回报率帧（PollingRate / 0x41）",
                    TextBox::new()
                        .text(&self.diag_raw_rate)
                        .is_read_only(true)
                        .accepts_return(true)
                        .text_wrapping(TextWrapping::Wrap)
                        .height(76.0)
                        .horizontal_alignment(HorizontalAlignment::Stretch),
                ),
            ],
        ));
        children.push(raw_card);

        // ---------- 滚轮转速（电磁滚轮探测） ----------
        let w = crate::wheel::snapshot();
        let wheel_card = card(vstack(
            12.0,
            vec![
                section_title("滚轮转速"),
                info_grid(vec![
                    ("监听状态", w.status),
                    ("滚轮增量速率", w.rate_text),
                    ("估算转速", w.rpm_text),
                    ("最近增量", w.last_delta),
                    ("累计增量", w.total_delta),
                    ("报告帧率", w.frame_rate),
                ]),
                field(
                    "最近标准鼠标输入报告",
                    TextBox::new()
                        .text(&w.last_raw)
                        .is_read_only(true)
                        .accepts_return(true)
                        .text_wrapping(TextWrapping::Wrap)
                        .height(56.0)
                        .horizontal_alignment(HorizontalAlignment::Stretch),
                ),
            ],
        ));
        children.push(wheel_card);

        // ---------- 运行日志 ----------
        let log_text = self.log.join("\n");
        let log_card = card(vstack(
            12.0,
            vec![
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(12.0)
                    .children((
                        fill(vstack(
                            2.0,
                            vec![
                                section_title("运行日志"),
                                section_sub(&format!("最近 {} 条事件（最新在前，最多保留 300 条）。", self.log.len())),
                            ],
                        ))
                        .grid_column(0),
                        fill(
                            Button::new()
                                .style(ButtonStyle::Subtle)
                                .content("清空日志")
                                .on_click(ctx.message(Msg::ClearLog)),
                        )
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center),
                    ))
                    .into(),
                TextBox::new()
                    .text(&log_text)
                    .is_read_only(true)
                    .accepts_return(true)
                    .text_wrapping(TextWrapping::Wrap)
                    .height(280.0)
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .into(),
            ],
        ));
        children.push(log_card);

        page_scroll(vstack(18.0, children))
    }
}
