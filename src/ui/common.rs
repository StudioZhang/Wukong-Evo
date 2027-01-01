//! 通用 UI 构建块与配色约定。

use std::path::PathBuf;
use windows_reactor::*;

use crate::hid::ConnectionMode;

pub const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

pub fn asset(name: &str) -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join("assets").join(name);
            if p.exists() {
                return p;
            }
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets").join(name)
}

pub fn asset_image(name: &str) -> Image {
    Image::new().source_file(asset(name)).unwrap_or_default()
}

pub fn icon_glyph(glyph: &str, size: f64) -> FontIcon {
    FontIcon::new().glyph(glyph).font_size(size)
}

pub fn h1(text: &str) -> View {
    TextBlock::new()
        .text(text)
        .font_size(26.0)
        .font_weight(FontWeight::SEMI_BOLD)
        .into()
}

pub fn section_title(text: &str) -> View {
    TextBlock::new()
        .text(text)
        .font_size(15.0)
        .font_weight(FontWeight::SEMI_BOLD)
        .into()
}

pub fn section_sub(text: &str) -> View {
    TextBlock::new()
        .text(text)
        .font_size(14.5)
        .text_wrapping(TextWrapping::Wrap)
        .into()
}

pub fn strong(text: &str, size: f64) -> View {
    TextBlock::new()
        .text(text)
        .font_size(size)
        .font_weight(FontWeight::SEMI_BOLD)
        .text_wrapping(TextWrapping::Wrap)
        .into()
}

pub fn muted(text: &str, size: f64) -> View {
    TextBlock::new()
        .text(text)
        .font_size(size.max(14.5))
        .text_wrapping(TextWrapping::Wrap)
        .into()
}

pub fn card(content: impl Into<View>) -> View {
    Border::new()
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(Thickness::uniform(1.0))
        .corner_radius(CornerRadius::uniform(8.0))
        .padding(20.0)
        .content(content)
        .into()
}

pub fn card_padded(content: impl Into<View>, padding: f64) -> View {
    Border::new()
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(Thickness::uniform(1.0))
        .corner_radius(CornerRadius::uniform(10.0))
        .padding(padding)
        .content(content)
        .into()
}

pub fn icon_box(glyph: &str) -> Border {
    let icon: View = icon_glyph(glyph, 17.0).into();
    Border::new()
        .width(36.0)
        .height(36.0)
        .corner_radius(CornerRadius::uniform(8.0))
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(Thickness::uniform(1.0))
        .content(icon)
}

/// 卡片设置行：图标 + 标题（可选说明） + 右侧控件。
pub fn setting_row(glyph: &str, title: &str, desc: &str, control: impl Into<View>) -> View {
    let mut text_children: Vec<View> = vec![
        TextBlock::new()
            .text(title)
            .font_size(14.0)
            .font_weight(FontWeight::SEMI_BOLD)
            .text_wrapping(TextWrapping::Wrap)
            .into(),
    ];
    if !desc.is_empty() {
        text_children.push(
            TextBlock::new()
                .text(desc)
                .font_size(14.0)
                .text_wrapping(TextWrapping::Wrap)
                .into(),
        );
    }
    let text = StackPanel::new()
        .spacing(if desc.is_empty() { 0.0 } else { 2.0 })
        .grid_column(1)
        .children(text_children);
    let ctrl = StackPanel::new().grid_column(2).vertical_alignment(VerticalAlignment::Center).children((control.into(),));
    let grid = Grid::new()
        .columns([GridLength::Auto, GridLength::STAR, GridLength::Auto])
        .column_spacing(14.0)
        .children((icon_box(glyph).grid_column(0), text, ctrl));
    card(grid)
}

pub fn page_scroll(content: View) -> View {
    let panel = StackPanel::new()
        .spacing(18.0)
        .max_width(1080.0)
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .children((content,));
    let padded = Border::new()
        .padding(Thickness::new(32.0, 20.0, 32.0, 32.0))
        .background(Color::transparent())
        .content(panel);
    ScrollViewer::new()
        .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
        .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
        .content(padded)
        .into()
}

pub fn page_header(title: &str, _sub: &str) -> View { h1(title) }

pub fn hstack(spacing: f64, children: Vec<View>) -> View {
    StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(spacing)
        .children(children)
        .into()
}

pub fn vstack(spacing: f64, children: Vec<View>) -> View {
    StackPanel::new().spacing(spacing).children(children).into()
}

pub fn pill(text: &str) -> View {
    TextBlock::new()
        .text(text)
        .font_size(14.5)
        .text_wrapping(TextWrapping::Wrap)
        .into()
}

pub fn dot(color: Color, size: f64) -> View {
    Ellipse::new()
        .width(size)
        .height(size)
        .fill(Color::rgb(color.r, color.g, color.b))
        .vertical_alignment(VerticalAlignment::Center)
        .into()
}

pub const GREEN: Color = Color::rgb(46, 178, 92);
pub const GRAY: Color = Color::rgb(140, 140, 148);

/// 嵌入 5% 步进的电池 SVG 资源表；`$theme` 为 light/dark，`$fill` 为 mono/red/blue/green。
macro_rules! battery_svgs {
    ($name:ident, $theme:literal, $fill:literal) => {
        fn $name(step: i32) -> &'static [u8] {
            const FILES: [&[u8]; 21] = [
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-0.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-5.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-10.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-15.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-20.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-25.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-30.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-35.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-40.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-45.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-50.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-55.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-60.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-65.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-70.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-75.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-80.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-85.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-90.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-95.svg")),
                include_bytes!(concat!("../../assets/battery/", $theme, "-", $fill, "-100.svg")),
            ];
            FILES[(step / 5).clamp(0, 20) as usize]
        }
    };
}

battery_svgs!(battery_svg_light_mono, "light", "mono");
battery_svgs!(battery_svg_light_red, "light", "red");
battery_svgs!(battery_svg_light_blue, "light", "blue");
battery_svgs!(battery_svg_light_green, "light", "green");
battery_svgs!(battery_svg_dark_mono, "dark", "mono");
battery_svgs!(battery_svg_dark_red, "dark", "red");
battery_svgs!(battery_svg_dark_blue, "dark", "blue");
battery_svgs!(battery_svg_dark_green, "dark", "green");

#[derive(Clone, Copy)]
enum BatteryFill {
    Mono,
    Red,
    Blue,
    Green,
}

/// 电池图标：圆角外框 + 按电量填充 + 右侧电极（Windows 状态栏样式）。
/// 图形取自 `assets/battery` 下按 5% 步进预制的 SVG（由 `tools/gen_battery_svgs.py` 生成），
/// 外框与电极随明暗主题取色，填充按连接方式取色，避免逐矩形拼装在高 DPI 下产生偏移。
pub fn battery_icon(pct: i32, mode: ConnectionMode, dark: bool) -> View {
    let pct = pct.clamp(0, 100);
    let kind = if pct < 20 {
        BatteryFill::Red
    } else {
        match mode {
            ConnectionMode::Bluetooth => BatteryFill::Blue,
            ConnectionMode::Wired => BatteryFill::Green,
            ConnectionMode::WirelessReceiver | ConnectionMode::Unknown => BatteryFill::Mono,
        }
    };
    battery_icon_of(pct, kind, dark)
}

fn battery_icon_of(pct: i32, kind: BatteryFill, dark: bool) -> View {
    let step = (pct.clamp(0, 100) + 2) / 5 * 5;
    let bytes = match (dark, kind) {
        (false, BatteryFill::Mono) => battery_svg_light_mono(step),
        (false, BatteryFill::Red) => battery_svg_light_red(step),
        (false, BatteryFill::Blue) => battery_svg_light_blue(step),
        (false, BatteryFill::Green) => battery_svg_light_green(step),
        (true, BatteryFill::Mono) => battery_svg_dark_mono(step),
        (true, BatteryFill::Red) => battery_svg_dark_red(step),
        (true, BatteryFill::Blue) => battery_svg_dark_blue(step),
        (true, BatteryFill::Green) => battery_svg_dark_green(step),
    };
    Image::new()
        .source_svg(EncodedImage::from_static(bytes))
        .width(29.0)
        .height(14.0)
        .vertical_alignment(VerticalAlignment::Center)
        .into()
}

/// 电量指示：电池图标 + 百分比文字（主文本色，浅色主题黑、深色主题白），用于侧栏设备状态区。
pub fn battery_chip(pct: Option<i32>, mode: ConnectionMode, dark: bool) -> View {
    // 未读到电量时仍保留电池位：空框占位 + --，读数恢复后自动替换
    let icon = match pct {
        Some(v) => battery_icon(v, mode, dark),
        None => battery_icon_of(0, BatteryFill::Mono, dark),
    };
    let label = match pct {
        Some(v) => format!("{v}%"),
        None => "--".into(),
    };
    hstack(
        4.0,
        vec![
            icon,
            TextBlock::new()
                .text(label)
                .font_size(10.5)
                .font_weight(FontWeight::MEDIUM)
                .foreground(ThemeBrush::PrimaryText)
                .vertical_alignment(VerticalAlignment::Center)
                .into(),
        ],
    )
}

pub fn info_grid(items: Vec<(&str, String)>) -> View {
    // 每行两项
    let mut rows: Vec<View> = Vec::new();
    let mut iter = items.into_iter();
    loop {
        let Some((label1, v1)) = iter.next() else { break };
        let cell1 = info_cell(label1, &v1).grid_column(0);
        let cell2 = match iter.next() {
            Some((label2, v2)) => info_cell(label2, &v2).grid_column(1),
            None => Border::new().grid_column(1).into(),
        };
        let row = Grid::new()
            .columns([GridLength::Star(1.0), GridLength::Star(1.0)])
            .column_spacing(12.0)
            .children((cell1, cell2));
        rows.push(row.into());
    }
    StackPanel::new().spacing(12.0).children(rows).into()
}

fn info_cell(label: &str, value: &str) -> Border {
    Border::new()
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(Thickness::uniform(1.0))
        .corner_radius(CornerRadius::uniform(6.0))
        .padding(Thickness::new(14.0, 12.0, 14.0, 12.0))
        .content(
            StackPanel::new().spacing(4.0).children((
                TextBlock::new().text(label).font_size(14.0),
                TextBlock::new().text(value).font_size(17.0).font_weight(FontWeight::SEMI_BOLD).text_wrapping(TextWrapping::Wrap),
            )),
        )
}

/// 对话框内的字段标签 + 控件。
pub fn field(label: &str, control: impl Into<View>) -> View {
    StackPanel::new()
        .spacing(6.0)
        .children((
            TextBlock::new().text(label).font_size(14.0).font_weight(FontWeight::SEMI_BOLD),
            control.into(),
        ))
        .into()
}

pub fn hspace(height: f64) -> View {
    Border::new().height(height).into()
}

/// 把任意 View 包进一个透明的 Border，用于附加 Grid 行/列等布局属性。
pub fn fill(view: impl Into<View>) -> Border {
    Border::new().background(Color::transparent()).content(view)
}

/// 轻量排行/列表行卡片。
pub fn list_row(content: impl Into<View>) -> Border {
    Border::new()
        .background(ThemeBrush::CardBackground)
        .border_brush(ThemeBrush::CardStroke)
        .border_thickness(Thickness::uniform(1.0))
        .corner_radius(CornerRadius::uniform(8.0))
        .padding(Thickness::new(14.0, 10.0, 12.0, 10.0))
        .content(content)
}
