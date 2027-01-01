//! 智能操作页：绑定 Ctrl + Shift + Alt + F1…F12 的全局快捷动作。

use super::*;
use std::rc::Rc;

/// 智能操作类型（显示名称, 内部标识）。
pub const ACTION_KINDS: &[(&str, &str)] = &[
    ("打开应用或文件", "launch"),
    ("打开网址", "url"),
    ("输入文本", "text"),
    ("发送按键序列", "keys"),
];

fn kind_label(kind: &str) -> &'static str {
    ACTION_KINDS
        .iter()
        .find(|(_, k)| *k == kind)
        .map(|(l, _)| *l)
        .unwrap_or("打开应用或文件")
}

fn summarize(value: &str, max_chars: usize) -> String {
    let flat: String = value
        .chars()
        .map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c })
        .collect();
    let trimmed = flat.trim();
    let mut out = String::new();
    for (i, ch) in trimmed.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

impl Root {
    pub(super) fn view_smart(&self, ctx: &mut ViewContext<Self>) -> View {
        let header = page_header("智能操作", "");
        let s = settings::read();
        let actions = s.host_actions.clone();
        drop(s);

        let mut children: Vec<View> = vec![header];

        let top = card(vstack(
            12.0,
            vec![
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(12.0)
                    .children((
                        fill(section_title("操作列表")).grid_column(0),
                        fill(
                            Button::new()
                                .style(ButtonStyle::Accent)
                                .content("新建智能操作")
                                .is_enabled(actions.len() < settings::HOST_ACTION_MAX_SLOTS)
                                .on_click(ctx.message(Msg::OpenActionDialog(None))),
                        )
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center),
                    ))
                    .into(),
            ],
        ));
        children.push(top);

        // ---------- 操作列表 ----------
        let mut rows: Vec<View> = Vec::new();
        for (i, a) in actions.iter().enumerate() {
            let slot = i;
            let name = if a.name.trim().is_empty() {
                "未命名操作".to_string()
            } else {
                a.name.clone()
            };
            let desc = format!(
                "{}：{}",
                kind_label(&a.kind),
                summarize(&a.value, 80)
            );
            let shortcut = format!("Ctrl + Shift + Alt + F{}", slot + 1);
            let control = hstack(
                8.0,
                vec![
                    pill(&shortcut),
                    Button::new()
                        .style(ButtonStyle::Subtle)
                        .content("编辑")
                        .automation_name(format!("编辑 {}", name))
                        .on_click(ctx.callback(move |_: ()| Msg::OpenActionDialog(Some(slot))))
                        .into(),
                    Button::new()
                        .style(ButtonStyle::Subtle)
                        .content("删除")
                        .automation_name(format!("删除 {}", name))
                        .on_click(ctx.callback(move |_: ()| Msg::DeleteAction(slot)))
                        .into(),
                ],
            );
            rows.push(setting_row("\u{E945}", &name, &desc, control));
        }
        if rows.is_empty() {
            rows.push(muted("暂无智能操作", 12.5).into());
        }
        children.push(vstack(10.0, rows));

        page_scroll(vstack(18.0, children))
    }

    pub(super) fn build_action_dialog(&self, ctx: &mut ViewContext<Self>) -> ContentDialog {
        let Some(d) = self.action_dialog.as_ref() else {
            return ContentDialog::new();
        };
        let kind = ACTION_KINDS
            .get(d.kind_idx)
            .map(|(_, k)| *k)
            .unwrap_or("launch");
        let placeholder = match kind {
            "launch" => "notepad.exe",
            "url" => "https://example.com",
            "text" => "输入文本",
            _ => "ctrl+c, wait 150, ctrl+v",
        };

        let name_tb = TextBox::new()
            .text(&d.name)
            .placeholder_text("例如：打开计算器")
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .on_text_changed(ctx.callback(|t: Rc<str>| Msg::ActionNameChanged(t.to_string())));
        let kind_combo = ComboBox::new()
            .items_source(ACTION_KINDS.iter().map(|(l, _)| (*l).to_string()))
            .selected_index(d.kind_idx)
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .on_selection_changed(ctx.callback(|idx: Option<usize>| Msg::ActionKindChanged(idx)));
        let value_tb = TextBox::new()
            .text(&d.value)
            .placeholder_text(placeholder)
            .accepts_return(true)
            .text_wrapping(TextWrapping::Wrap)
            .height(110.0)
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .on_text_changed(ctx.callback(|t: Rc<str>| Msg::ActionValueChanged(t.to_string())));

        let content = StackPanel::new().spacing(12.0).children((
            field("名称", name_tb),
            field("操作类型", kind_combo),
            field("内容", value_tb),
        ));

        ContentDialog::new()
            .title(if d.edit.is_some() {
                "编辑智能操作"
            } else {
                "新建智能操作"
            })
            .content(content)
            .primary_button_text("保存")
            .close_button_text("取消")
            .default_button(ContentDialogButton::Primary)
            .is_open(true)
            .on_closed(ctx.callback(|r: ContentDialogResult| Msg::ActionDialogClosed(r)))
    }
}
