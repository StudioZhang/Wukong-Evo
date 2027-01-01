//! DPI 与回报率页：档位切换、自定义 DPI、回报率切换。

use super::*;
use std::rc::Rc;

impl Root {
    pub(super) fn view_dpi(&self, ctx: &mut ViewContext<Self>) -> View {
        let header = page_header("DPI 与回报率", "");

        if !self.connected {
            let body = card(strong("未连接设备", 16.0));
            return page_scroll(vstack(18.0, vec![header, body]));
        }

        let Some(status) = self.status.as_ref() else {
            let body = card(vstack(
                10.0,
                vec![
                    strong("正在读取设备状态…", 16.0),
                    hspace(2.0),
                    Button::new()
                        .content("重新读取")
                        .on_click(ctx.message(Msg::RefreshStatus))
                        .into(),
                ],
            ));
            return page_scroll(vstack(18.0, vec![header, body]));
        };

        let levels = &status.dpi_levels;
        let count = levels.len().min(5);
        let current = status.current_dpi_level.max(0) as usize;

        // ---------- DPI 档位卡片 ----------
        let mut stage_btns: Vec<View> = Vec::new();
        for i in 0..count {
            let is_cur = i == current;
            let dpi = levels[i];
            let content = vstack(
                1.0,
                vec![
                    TextBlock::new()
                        .text(format!("{}", dpi))
                        .font_size(21.0)
                        .font_weight(FontWeight::SEMI_BOLD)
                        .into(),
                    TextBlock::new()
                        .text("DPI")
                        .font_size(11.0)
                        .opacity(0.7)
                        .into(),
                ],
            );
            let btn = Button::new()
                .style(if is_cur {
                    ButtonStyle::Accent
                } else {
                    ButtonStyle::Default
                })
                .padding(Thickness::new(16.0, 10.0, 16.0, 10.0))
                .content(content)
                .automation_name(format!("档位 {}，{} DPI", i + 1, dpi))
                .is_enabled(!self.dpi_busy)
                .on_click(ctx.callback(move |_: ()| Msg::SelectStage(i)));
            stage_btns.push(btn.into());
        }

        let edit_btn = Button::new()
            .style(ButtonStyle::Subtle)
            .content(FontIcon::new().glyph("\u{E70F}").font_size(16.0))
            .automation_name("编辑自定义 DPI 档位")
            .on_click(ctx.message(Msg::OpenDpiDialog))
            .tooltip("编辑自定义 DPI 档位");

        let dpi_card = card(vstack(
            14.0,
            vec![
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(12.0)
                    .children((
                        fill(section_title("DPI 档位")).grid_column(0),
                        fill(edit_btn)
                            .grid_column(1)
                            .vertical_alignment(VerticalAlignment::Center),
                    ))
                    .into(),
                hstack(10.0, stage_btns),
                hspace(2.0),
                Grid::new()
                    .columns([GridLength::Auto, GridLength::Auto])
                    .column_spacing(10.0)
                    .children((
                        TextBox::new()
                            .placeholder_text("输入自定义 DPI")
                            .text(&self.custom_dpi_text)
                            .width(220.0)
                            .is_enabled(!self.dpi_busy)
                            .on_text_changed(ctx.callback(|t: Rc<str>| Msg::DpiText(t.to_string())))
                            .grid_column(0),
                        Button::new()
                            .style(ButtonStyle::Accent)
                            .content("应用")
                            .is_enabled(!self.dpi_busy)
                            .on_click(ctx.message(Msg::ApplyCustomDpi))
                            .grid_column(1),
                    ))
                    .into(),
            ],
        ));

        // ---------- 回报率卡片 ----------
        let mut rate_btns: Vec<View> = Vec::new();
        for gear in &status.polling_gears {
            let hz = if *gear >= 0 && (*gear as usize) < crate::hid::RATE_TABLE.len() {
                crate::hid::RATE_TABLE[*gear as usize]
            } else {
                0
            };
            let checked = *gear == status.current_polling_gear;
            let g = *gear;
            let tb = ToggleButton::new()
                .is_checked(checked)
                .content(format!("{hz} Hz"))
                .is_enabled(!self.dpi_busy)
                .on_is_checked_changed(ctx.callback(move |on: Option<bool>| {
                    if on.unwrap_or(false) {
                        Msg::SelectRate(g as usize)
                    } else {
                        Msg::Noop
                    }
                }));
            rate_btns.push(tb.into());
        }
        if rate_btns.is_empty() {
            rate_btns.push(muted("设备未上报可用的回报率档位。", 12.5));
        }
        let cur_rate = status.current_polling_rate();
        let rate_card = card(vstack(
            12.0,
            vec![
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(12.0)
                    .children((
                        fill(section_title("回报率")).grid_column(0),
                        fill(pill(&format!("当前 {} Hz", cur_rate)))
                            .grid_column(1)
                            .vertical_alignment(VerticalAlignment::Center),
                    ))
                    .into(),
                hstack(10.0, rate_btns),
            ],
        ));

        page_scroll(vstack(18.0, vec![header, dpi_card, rate_card]))
    }

    /// DPI 弹窗以窗口内覆盖层呈现：淡入 + 自下向上滑入（300ms，缓出），关闭时反向滑出。
    pub(super) fn build_dpi_overlay(&self, ctx: &mut ViewContext<Self>) -> View {
        let Some(d) = self.dpi_dialog.as_ref() else {
            return Border::new().background(Color::transparent()).into();
        };
        let (opacity, offset_y) = match d.phase {
            DpiDialogPhase::Opening => (0.0, 20.0),
            DpiDialogPhase::Open => (1.0, 0.0),
            DpiDialogPhase::Closing => (0.0, 20.0),
        };

        let mut rows: Vec<View> = Vec::new();
        for (i, v) in d.values.iter().enumerate() {
            let label = fill(
                TextBlock::new()
                    .text(format!("档位 {}", i + 1))
                    .font_size(14.0)
                    .vertical_alignment(VerticalAlignment::Center),
            )
            .grid_column(0)
            .vertical_alignment(VerticalAlignment::Center);
            let tb = TextBox::new()
                .text(v)
                .automation_name(format!("档位 {}", i + 1))
                .is_enabled(d.phase != DpiDialogPhase::Closing)
                .on_text_changed(ctx.callback(move |t: Rc<str>| Msg::DpiDraft(i, t.to_string())));
            let unit = fill(
                TextBlock::new()
                    .text("DPI")
                    .font_size(13.0)
                    .opacity(0.66)
                    .vertical_alignment(VerticalAlignment::Center),
            )
            .grid_column(2)
            .vertical_alignment(VerticalAlignment::Center);
            let row = Grid::new()
                .columns([GridLength::Pixel(64.0), GridLength::STAR, GridLength::Auto])
                .column_spacing(12.0)
                .children((label, fill(tb).grid_column(1), unit));
            rows.push(row.into());
        }

        let cancel_cb = ctx.callback(|_: ()| Msg::DpiDialogDismiss(false));
        let save_cb = ctx.callback(|_: ()| Msg::DpiDialogDismiss(true));
        let buttons = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .horizontal_alignment(HorizontalAlignment::Right)
            .spacing(8.0)
            .children((
                Button::new()
                    .content("取消")
                    .min_width(112.0)
                    .on_click(cancel_cb.clone()),
                Button::new()
                    .style(ButtonStyle::Accent)
                    .content("保存并应用")
                    .min_width(112.0)
                    .on_click(save_cb.clone()),
            ));

        let title = TextBlock::new()
            .text("自定义 DPI 档位")
            .font_size(20.0)
            .font_weight(FontWeight::SEMI_BOLD);
        let content = StackPanel::new().spacing(16.0).children((
            title,
            StackPanel::new().spacing(8.0).children(rows),
            buttons,
        ));

        let key_save = save_cb;
        let key_cancel = cancel_cb;
        let on_key = RoutedCallback::new(move |info: KeyEventInfo| match info.key {
            VirtualKey::ESCAPE => {
                key_cancel.call(());
                true
            }
            VirtualKey::ENTER => {
                key_save.call(());
                true
            }
            _ => false,
        });

        let card = Border::new()
            .width(392.0)
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
            .background(ThemeBrush::SolidBackground)
            .border_brush(ThemeBrush::CardStroke)
            .border_thickness(Thickness::uniform(1.0))
            .corner_radius(CornerRadius::uniform(8.0))
            .padding(Thickness::new(24.0, 22.0, 24.0, 24.0))
            .opacity(opacity)
            .opacity_transition(std::time::Duration::from_millis(300))
            .translation(0.0, offset_y)
            .translation_transition(std::time::Duration::from_millis(300))
            .on_preview_key_down(on_key)
            .content(content);

        let dim = Border::new()
            .background(Color::argb(0x66, 0x00, 0x00, 0x00))
            .opacity(opacity)
            .opacity_transition(std::time::Duration::from_millis(300));

        Grid::new().children((dim, card)).into()
    }
}
