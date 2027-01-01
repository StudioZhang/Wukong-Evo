//! 外观页：窗口材质与明暗主题。

use super::*;

impl Root {
    pub(super) fn view_appearance(&self, ctx: &mut ViewContext<Self>) -> View {
        let header = page_header("外观", "");

        let materials: [(&str, &str); 3] = [
            ("mica", "云母"),
            ("micaalt", "云母 Alt"),
            ("acrylic", "亚克力"),
        ];
        let mut cards: Vec<View> = Vec::new();
        for (i, (id, name)) in materials.into_iter().enumerate() {
            let selected = self.material == id;
            // 预览块撑满卡片宽度，保证三张材质卡视觉重量一致
            let swatch = Border::new()
                .height(96.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .corner_radius(CornerRadius::uniform(6.0))
                .background(ThemeBrush::SolidBackground)
                .border_brush(ThemeBrush::CardStroke)
                .border_thickness(Thickness::uniform(1.0))
                .content(
                    StackPanel::new()
                        .horizontal_alignment(HorizontalAlignment::Center)
                        .vertical_alignment(VerticalAlignment::Center)
                        .children((FontIcon::new().glyph("\u{E790}").font_size(26.0),)),
                );
            let label = TextBlock::new()
                .text(name)
                .font_size(15.0)
                .font_weight(FontWeight::SEMI_BOLD)
                .max_lines(1)
                .text_trimming(TextTrimming::CharacterEllipsis);
            let content = StackPanel::new()
                .spacing(10.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .children((swatch, label));
            let btn = Button::new()
                .style(if selected {
                    ButtonStyle::Accent
                } else {
                    ButtonStyle::Default
                })
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .horizontal_content_alignment(HorizontalAlignment::Stretch)
                .vertical_content_alignment(VerticalAlignment::Top)
                .padding(Thickness::new(12.0, 12.0, 12.0, 14.0))
                .content(content)
                .automation_name(format!("材质：{}", name))
                .on_click(ctx.message(Msg::SetMaterial(id.to_string())));
            cards.push(btn.grid_column(i as i32).into());
        }
        let material_card = card(vstack(
            12.0,
            vec![
                section_title("窗口材质"),
                Grid::new()
                    .columns([
                        GridLength::Star(1.0),
                        GridLength::Star(1.0),
                        GridLength::Star(1.0),
                    ])
                    .column_spacing(14.0)
                    .children(cards)
                    .into(),
            ],
        ));

        let themes: [(&str, &str); 3] = [
            ("system", "跟随系统"),
            ("light", "浅色"),
            ("dark", "深色"),
        ];
        let mut theme_btns: Vec<View> = Vec::new();
        for (id, label) in themes {
            let checked = self.theme == id;
            let tb = ToggleButton::new()
                .is_checked(checked)
                .content(label)
                .min_width(96.0)
                .on_is_checked_changed(ctx.callback(move |on: Option<bool>| {
                    if on.unwrap_or(false) {
                        Msg::SetTheme(id.to_string())
                    } else {
                        Msg::Noop
                    }
                }));
            theme_btns.push(tb.into());
        }
        let theme_card = card(vstack(
            12.0,
            vec![section_title("明暗主题"), hstack(10.0, theme_btns)],
        ));

        page_scroll(vstack(18.0, vec![header, material_card, theme_card]))
    }
}
