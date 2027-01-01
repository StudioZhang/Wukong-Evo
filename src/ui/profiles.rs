//! 配置档页：设备板载配置档切换 + 按应用自动切换规则。

use super::*;
use std::rc::Rc;

impl Root {
    pub(super) fn view_profiles(&self, ctx: &mut ViewContext<Self>) -> View {
        let header = page_header("配置档", "");
        let mut children: Vec<View> = vec![header];

        // ---------- 板载配置档 ----------
        let mut profile_views: Vec<View> = Vec::new();
        match (&self.status, self.connected) {
            (_, false) => {
                profile_views.push(
                    InfoBar::new()
                        .title("未连接设备")
                        .severity(InfoBarSeverity::Informational)
                        .is_open(true)
                        .is_closable(false)
                        .into(),
                );
            }
            (None, true) => {
                profile_views.push(muted("尚未读取到设备状态", 12.5));
                profile_views.push(
                    Button::new()
                        .content("读取")
                        .on_click(ctx.message(Msg::RefreshStatus))
                        .into(),
                );
            }
            (Some(st), true) if !st.profile_support => {
                profile_views.push(
                    InfoBar::new()
                        .title("设备不支持配置档")
                        .severity(InfoBarSeverity::Warning)
                        .is_open(true)
                        .is_closable(false)
                        .into(),
                );
            }
            (Some(st), true) => {
                let count = st.profile_count.clamp(1, 16) as usize;
                let current = st.current_profile;
                let mut rows: Vec<View> = Vec::new();
                for i in 0..count {
                    let is_cur = i as i32 == current;
                    let control: View = if is_cur {
                        pill("使用中")
                    } else {
                        Button::new()
                            .style(ButtonStyle::Accent)
                            .content("切换")
                            .automation_name(format!("切换到配置档 {}", i + 1))
                            .on_click(ctx.callback(move |_: ()| Msg::SwitchProfile(i)))
                            .into()
                    };
                    rows.push(setting_row(
                        "\u{E8B7}",
                        &format!("配置档 {}", i + 1),
                        "",
                        control,
                    ));
                }
                profile_views.push(vstack(10.0, rows));
            }
        }
        children.push(card(vstack(
            14.0,
            vec![
                Grid::new()
                    .columns([GridLength::STAR, GridLength::Auto])
                    .column_spacing(12.0)
                    .children((
                        fill(section_title("板载配置档")).grid_column(0),
                        fill(
                            Button::new()
                                .style(ButtonStyle::Subtle)
                                .content("读取状态")
                                .is_enabled(self.connected)
                                .on_click(ctx.message(Msg::RefreshStatus)),
                        )
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center),
                    ))
                    .into(),
                vstack(14.0, profile_views),
            ],
        )));

        // ---------- 按应用自动切换 ----------
        let profile_count = self
            .status
            .as_ref()
            .map(|s| s.profile_count.clamp(1, 16) as usize)
            .unwrap_or(4);
        let profile_items: Vec<String> = (0..profile_count)
            .map(|i| format!("配置档 {}", i + 1))
            .collect();
        let sel_profile = self.rule_profile.min(profile_count.saturating_sub(1));

        let add_row = Grid::new()
            .columns([
                GridLength::STAR,
                GridLength::Pixel(170.0),
                GridLength::Auto,
            ])
            .column_spacing(10.0)
            .children((
                TextBox::new()
                    .placeholder_text("进程名，例如 notepad.exe")
                    .text(&self.rule_process)
                    .grid_column(0)
                    .on_text_changed(ctx.callback(|t: Rc<str>| Msg::RuleProcessChanged(t.to_string()))),
                ComboBox::new()
                    .items_source(profile_items)
                    .selected_index(sel_profile)
                    .grid_column(1)
                    .on_selection_changed(ctx.callback(|idx: Option<usize>| Msg::RuleProfileChanged(idx))),
                Button::new()
                    .style(ButtonStyle::Accent)
                    .content("添加规则")
                    .grid_column(2)
                    .on_click(ctx.message(Msg::AddRule)),
            ));

        let mut rule_rows: Vec<View> = Vec::new();
        for (i, r) in self.rules.iter().enumerate() {
            let name = r.process.clone();
            let text = Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(12.0)
                .children((
                    TextBlock::new()
                        .text(&name)
                        .font_size(13.5)
                        .font_weight(FontWeight::SEMI_BOLD)
                        .text_trimming(TextTrimming::CharacterEllipsis)
                        .grid_column(0)
                        .vertical_alignment(VerticalAlignment::Center),
                    fill(pill(&format!("配置档 {}", r.profile.clamp(0, 15) + 1)))
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center),
                ));
            let row = Grid::new()
                .columns([GridLength::STAR, GridLength::Auto])
                .column_spacing(10.0)
                .children((
                    fill(text)
                        .grid_column(0)
                        .vertical_alignment(VerticalAlignment::Center),
                    Button::new()
                        .style(ButtonStyle::Subtle)
                        .content("删除")
                        .grid_column(1)
                        .on_click(ctx.callback(move |_: ()| Msg::RemoveRule(i))),
                ));
            rule_rows.push(list_row(row).into());
        }
        if rule_rows.is_empty() {
            rule_rows.push(muted("暂无规则", 12.5).into());
        }

        let auto_card = card(vstack(
            14.0,
            vec![
                setting_row(
                    "\u{E7E8}",
                    "按应用自动切换配置档",
                    "",
                    ToggleSwitch::new()
                        .is_on(self.auto_switch)
                        .on_toggled(ctx.callback(|on: bool| Msg::AutoSwitchToggled(on))),
                ),
                section_title("添加规则"),
                add_row.into(),
                hspace(2.0),
                vstack(8.0, rule_rows),
            ],
        ));
        children.push(auto_card);

        page_scroll(vstack(18.0, children))
    }
}
