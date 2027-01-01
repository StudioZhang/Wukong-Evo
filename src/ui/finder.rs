//! 鼠标实用工具页：查找我的鼠标（聚光灯）。

use super::*;
use crate::keymap::{MODIFIERS, keys};
use std::rc::Rc;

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
    pub(super) fn view_finder(&self, ctx: &mut ViewContext<Self>) -> View {
        let header = page_header("鼠标实用工具", "");
        let mut children: Vec<View> = vec![header];

        if self.find_enabled && !crate::finder::hotkey_registered() {
            children.push(
                InfoBar::new()
                    .title("快捷键可能已被占用")
                    .message(format!(
                        "{} 注册失败，请更换快捷键。",
                        settings::find_shortcut_display()
                    ))
                    .severity(InfoBarSeverity::Warning)
                    .is_open(true)
                    .is_closable(false)
                    .into(),
            );
        }

        // ---------- 总开关 ----------
        children.push(setting_row(
            "\u{E721}",
            "启用查找我的鼠标",
            "",
            ToggleSwitch::new()
                .is_on(self.find_enabled)
                .on_toggled(ctx.callback(|on: bool| Msg::FindEnabledToggled(on))),
        ));

        // ---------- 触发方式 ----------
        let activation_combo = ComboBox::new()
            .items_source([
                "晃动鼠标".to_string(),
                "双击左 Ctrl".to_string(),
                "双击右 Ctrl".to_string(),
                "自定义快捷键".to_string(),
            ])
            .selected_index(self.find_activation_idx.min(3))
            .width(220.0)
            .on_selection_changed(ctx.callback(|idx: Option<usize>| Msg::FindActivationChanged(idx)));

        let shortcut_ctrl = hstack(
            8.0,
            vec![
                Button::new()
                    .content(settings::find_shortcut_display())
                    .on_click(ctx.message(Msg::OpenShortcutDialog))
                    .into(),
                Button::new()
                    .style(ButtonStyle::Subtle)
                    .content("预览")
                    .on_click(ctx.message(Msg::PreviewFinder))
                    .into(),
            ],
        );

        let trigger_card = card(vstack(
            14.0,
            vec![
                section_title("触发方式"),
                divider(),
                row("激活方式", activation_combo),
                divider(),
                row("自定义快捷键", shortcut_ctrl),
            ],
        ));
        children.push(trigger_card);

        // ---------- 聚光灯外观 ----------
        let radius_ctrl = hstack(
            10.0,
            vec![
                Slider::new()
                    .minimum(60.0)
                    .maximum(260.0)
                    .step_frequency(10.0)
                    .value(self.find_radius)
                    .width(200.0)
                    .on_value_changed(ctx.callback(|v: f64| Msg::FindRadiusChanged(v)))
                    .into(),
                TextBlock::new()
                    .text(format!("{:.0} px", self.find_radius))
                    .font_size(13.0)
                    .width(56.0)
                    .text_alignment(TextAlignment::Right)
                    .vertical_alignment(VerticalAlignment::Center)
                    .into(),
            ],
        );
        let opacity_ctrl = hstack(
            10.0,
            vec![
                Slider::new()
                    .minimum(20.0)
                    .maximum(85.0)
                    .step_frequency(5.0)
                    .value(self.find_opacity)
                    .width(200.0)
                    .on_value_changed(ctx.callback(|v: f64| Msg::FindOpacityChanged(v)))
                    .into(),
                TextBlock::new()
                    .text(format!("{:.0}%", self.find_opacity))
                    .font_size(13.0)
                    .width(56.0)
                    .text_alignment(TextAlignment::Right)
                    .vertical_alignment(VerticalAlignment::Center)
                    .into(),
            ],
        );
        let anim_ctrl = hstack(
            10.0,
            vec![
                Slider::new()
                    .minimum(0.0)
                    .maximum(800.0)
                    .step_frequency(50.0)
                    .value(self.find_anim)
                    .width(200.0)
                    .on_value_changed(ctx.callback(|v: f64| Msg::FindAnimChanged(v)))
                    .into(),
                TextBlock::new()
                    .text(format!("{:.0} ms", self.find_anim))
                    .font_size(13.0)
                    .width(56.0)
                    .text_alignment(TextAlignment::Right)
                    .vertical_alignment(VerticalAlignment::Center)
                    .into(),
            ],
        );
        let look_card = card(vstack(
            14.0,
            vec![
                section_title("聚光灯外观"),
                divider(),
                row("聚光灯半径", radius_ctrl),
                divider(),
                row("遮罩不透明度", opacity_ctrl),
                divider(),
                row("动画时长", anim_ctrl),
            ],
        ));
        children.push(look_card);

        // ---------- 排除的应用 ----------
        let excluded_card = card(vstack(
            12.0,
            vec![
                section_title("排除的应用"),
                TextBox::new()
                    .text(&self.find_excluded)
                    .placeholder_text("每行一个进程名，例如 obs64.exe")
                    .accepts_return(true)
                    .text_wrapping(TextWrapping::Wrap)
                    .height(110.0)
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .on_text_changed(ctx.callback(|t: Rc<str>| Msg::FindExcludedChanged(t.to_string())))
                    .into(),
                Button::new()
                    .style(ButtonStyle::Accent)
                    .content("应用")
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .on_click(ctx.message(Msg::FindExcludedApply))
                    .into(),
            ],
        ));
        children.push(excluded_card);

        page_scroll(vstack(18.0, children))
    }

    pub(super) fn build_shortcut_dialog(&self, ctx: &mut ViewContext<Self>) -> ContentDialog {
        let Some(d) = self.shortcut_dialog.as_ref() else {
            return ContentDialog::new();
        };
        let mut mod_btns: Vec<View> = Vec::new();
        for (i, (label, _)) in MODIFIERS.iter().enumerate() {
            let checked = d.mods.get(i).copied().unwrap_or(false);
            mod_btns.push(
                ToggleButton::new()
                    .is_checked(checked)
                    .content(*label)
                    .on_is_checked_changed(ctx.callback(move |on: Option<bool>| {
                        Msg::ShortcutModToggled(i, on.unwrap_or(false))
                    }))
                    .into(),
            );
        }
        let key_items: Vec<String> = keys().into_iter().map(|(n, _)| n).collect();
        let key_combo = ComboBox::new()
            .items_source(key_items)
            .selected_index(d.key_idx)
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .on_selection_changed(ctx.callback(|idx: Option<usize>| Msg::ShortcutKeyChanged(idx)));

        let content = StackPanel::new().spacing(12.0).children((
            field("修饰键", hstack(8.0, mod_btns)),
            field("按键", key_combo),
        ));

        ContentDialog::new()
            .title("设置查找我的鼠标快捷键")
            .content(content)
            .primary_button_text("保存")
            .close_button_text("取消")
            .default_button(ContentDialogButton::Primary)
            .is_open(true)
            .on_closed(ctx.callback(|r: ContentDialogResult| Msg::ShortcutDialogClosed(r)))
    }
}
