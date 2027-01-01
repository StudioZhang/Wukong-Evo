//! 按键映射页：读取设备按键、重新映射（鼠标键/键盘/多媒体/DPI/回报率/配置档/智能操作/查找我的鼠标/禁用/默认）。

use super::keyshape;
use super::*;
use crate::keymap::{
    self, KeyBinding, KeyFunc, LOOP_ACTIONS, MEDIA_KEYS, MODIFIERS, MOUSE_BUTTONS,
};
/// 可选的按键功能类型（显示名称, 内部标识）。
pub const KEY_TYPES: &[(&str, &str)] = &[
    ("鼠标功能", "mouse"),
    ("键盘按键", "keyboard"),
    ("多媒体", "media"),
    ("DPI 切换", "dpi"),
    ("回报率切换", "rate"),
    ("配置档切换", "profile"),
    ("智能操作", "smart"),
    ("查找我的鼠标", "find"),
    ("禁用", "disable"),
    ("默认（不绑定）", "remove"),
];

/// 功能类型内部标识。
pub fn kind_of(type_idx: usize) -> &'static str {
    KEY_TYPES.get(type_idx).map(|(_, k)| *k).unwrap_or("remove")
}

/// 指定按键可选的功能类型（返回 (显示名称, KEY_TYPES 全局下标)）。
/// 左键 / 右键 / 滚轮（中键与上下滚动）移除「禁用」选项，避免核心按键被误禁用。
pub fn key_types_for(index: usize) -> Vec<(String, usize)> {
    let protected = keymap::is_primary_device_key(index);
    KEY_TYPES
        .iter()
        .enumerate()
        .filter(|(_, (_, k))| !(protected && *k == "disable"))
        .map(|(gi, (label, _))| ((*label).to_string(), gi))
        .collect()
}

/// KEY_TYPES 全局下标 → 该按键下拉列表中的本地下标。
pub fn local_type_index(index: usize, global: usize) -> Option<usize> {
    key_types_for(index).iter().position(|(_, g)| *g == global)
}

/// 该按键下拉列表中的本地下标 → KEY_TYPES 全局下标。
pub fn global_type_index(index: usize, local: usize) -> Option<usize> {
    key_types_for(index).get(local).map(|(_, g)| *g)
}

/// 参数下拉的标题（按功能类型）。
pub fn option_label(kind: &str) -> &'static str {
    match kind {
        "mouse" => "鼠标功能",
        "keyboard" => "按键",
        "media" => "多媒体键",
        "dpi" | "rate" => "动作",
        "profile" => "目标配置档",
        "smart" => "目标智能操作",
        _ => "选项",
    }
}

/// 给定功能类型下的可选项（显示名称, 写入值）。空表示该类型无需选择参数。
pub fn key_dialog_options(type_idx: usize) -> Vec<(String, i32)> {
    let kind = KEY_TYPES.get(type_idx).map(|(_, k)| *k).unwrap_or("");
    match kind {
        "mouse" => MOUSE_BUTTONS
            .iter()
            .map(|(n, v)| ((*n).to_string(), *v))
            .collect(),
        "keyboard" => keymap::keys()
            .into_iter()
            .map(|(n, u)| (n, u as i32))
            .collect(),
        "media" => MEDIA_KEYS
            .iter()
            .map(|(n, v)| ((*n).to_string(), *v))
            .collect(),
        "dpi" | "rate" => LOOP_ACTIONS
            .iter()
            .map(|(n, v)| ((*n).to_string(), *v))
            .collect(),
        "profile" => (0..4).map(|i| (format!("配置档 {}", i + 1), i)).collect(),
        "smart" => {
            let s = settings::read();
            if s.host_actions.is_empty() {
                vec![("（尚未创建智能操作）".to_string(), -1)]
            } else {
                s.host_actions
                    .iter()
                    .enumerate()
                    .map(|(i, a)| {
                        let name = if a.name.trim().is_empty() {
                            "未命名"
                        } else {
                            a.name.trim()
                        };
                        (format!("F{}：{}", i + 1, name), i as i32)
                    })
                    .collect()
            }
        }
        _ => vec![],
    }
}

fn func_type_idx(b: &KeyBinding) -> usize {
    if settings::is_find_binding(b) {
        return KEY_TYPES.iter().position(|(_, k)| *k == "find").unwrap_or(7);
    }
    if settings::host_action_slot(b).is_some() {
        return KEY_TYPES.iter().position(|(_, k)| *k == "smart").unwrap_or(6);
    }
    let kind = match b.func {
        KeyFunc::Mouse => "mouse",
        KeyFunc::Keyboard => "keyboard",
        KeyFunc::Media => "media",
        KeyFunc::Dpi => "dpi",
        KeyFunc::PollingRate => "rate",
        KeyFunc::Profile => "profile",
        KeyFunc::Disable => "disable",
        _ => "remove",
    };
    KEY_TYPES.iter().position(|(_, k)| *k == kind).unwrap_or(9)
}

/// 由当前绑定构造左侧面板内联编辑的初始状态。
pub fn build_key_edit(index: usize, current: Option<&KeyBinding>) -> KeyEditState {
    let mut type_idx = KEY_TYPES.iter().position(|(_, k)| *k == "remove").unwrap_or(9);
    let mut opt_idx: Option<usize> = None;
    let mut mods = [false; 4];

    if let Some(b) = current {
        type_idx = func_type_idx(b);
        // 核心按键没有「禁用」选项：若设备当前读出 Disable，则回落到「默认」显示
        let current_kind = KEY_TYPES.get(type_idx).map(|(_, k)| *k).unwrap_or("remove");
        if keymap::is_primary_device_key(index) && current_kind == "disable" {
            type_idx = KEY_TYPES.iter().position(|(_, k)| *k == "remove").unwrap_or(9);
        }
        let kind = KEY_TYPES[type_idx].1;
        match kind {
            "mouse" => {
                let v = if b.data.len() >= 3 {
                    ((b.data[0] as i32) << 16) | ((b.data[1] as i32) << 8) | b.data[2] as i32
                } else {
                    0
                };
                opt_idx = MOUSE_BUTTONS.iter().position(|(_, val)| *val == v);
            }
            "keyboard" => {
                let m = b.data.first().copied().unwrap_or(0);
                mods = [
                    (m & 1) != 0,
                    (m & 2) != 0,
                    (m & 4) != 0,
                    (m & 8) != 0,
                ];
                if b.data.len() > 1 {
                    opt_idx = keymap::keys().iter().position(|(_, u)| *u == b.data[1]);
                }
            }
            "media" => {
                let v = if b.data.len() >= 2 {
                    (b.data[0] as i32) | ((b.data[1] as i32) << 8)
                } else {
                    0
                };
                opt_idx = MEDIA_KEYS.iter().position(|(_, val)| *val == v);
            }
            "dpi" | "rate" => {
                let v = b.data.first().copied().unwrap_or(0) as i32;
                opt_idx = LOOP_ACTIONS.iter().position(|(_, val)| *val == v);
            }
            "profile" => {
                let p = b.data.first().copied().unwrap_or(0) as usize;
                if p < 4 {
                    opt_idx = Some(p);
                }
            }
            "smart" => {
                opt_idx = settings::host_action_slot(b);
                if opt_idx.is_none() {
                    let opts = key_dialog_options(type_idx);
                    if !opts.is_empty() {
                        opt_idx = Some(0);
                    }
                }
            }
            _ => {}
        }
    }
    if opt_idx.is_none() {
        let opts = key_dialog_options(type_idx);
        if !opts.is_empty() {
            opt_idx = Some(0);
        }
    }
    KeyEditState {
        index,
        type_idx,
        opt_idx,
        mods,
    }
}

/// 将编辑状态转换为要写入设备的绑定；参数不完整时返回 None。
pub fn resolve_key_edit(d: &KeyEditState) -> Option<KeyBinding> {
    let kind = KEY_TYPES.get(d.type_idx).map(|(_, k)| *k)?;
    // 核心按键永远不允许解析成「禁用」
    if kind == "disable" && keymap::is_primary_device_key(d.index) {
        return None;
    }
    let opts = key_dialog_options(d.type_idx);
    let val = d.opt_idx.and_then(|i| opts.get(i)).map(|(_, v)| *v);
    match kind {
        "mouse" => val.map(KeyBinding::from_mouse),
        "keyboard" => {
            let usage = val?;
            if usage <= 0 || usage > 255 {
                return None;
            }
            let mut m = 0u8;
            for (i, on) in d.mods.iter().enumerate() {
                if *on {
                    m |= 1 << i;
                }
            }
            Some(KeyBinding::keyboard(m, usage as u8))
        }
        "media" => val.map(KeyBinding::from_media),
        "dpi" => val.map(|v| KeyBinding::from_loop(KeyFunc::Dpi, v)),
        "rate" => val.map(|v| KeyBinding::from_loop(KeyFunc::PollingRate, v)),
        "profile" => val.map(|v| KeyBinding {
            func: KeyFunc::Profile,
            data: vec![v.clamp(0, 15) as u8],
        }),
        "smart" => {
            let slot = val?;
            if slot < 0 || slot as usize >= settings::HOST_ACTION_MAX_SLOTS {
                return None;
            }
            let slot = slot as usize;
            settings::action_for_slot(slot)?;
            Some(KeyBinding::keyboard(
                settings::HOST_ACTION_MODS as u8,
                settings::host_action_hid(slot),
            ))
        }
        "find" => Some(settings::find_binding()),
        "disable" => Some(KeyBinding::disable()),
        "remove" => Some(KeyBinding::unassigned()),
        _ => None,
    }
}

fn binding_summary(b: &KeyBinding) -> String {
    if settings::is_find_binding(b) {
        return format!("查找我的鼠标（{}）", settings::find_shortcut_display());
    }
    if let Some(slot) = settings::host_action_slot(b) {
        if let Some(a) = settings::action_for_slot(slot) {
            let name = if a.name.trim().is_empty() {
                "未命名"
            } else {
                a.name.trim()
            };
            return format!("智能操作：{}（Ctrl + Shift + Alt + F{}）", name, slot + 1);
        }
        return format!("智能操作（Ctrl + Shift + Alt + F{}，尚未创建）", slot + 1);
    }
    keymap::describe(b)
}

impl Root {
    pub(super) fn view_buttons(&self, ctx: &mut ViewContext<Self>) -> View {
        // 页面顶部：标题 + 读取按键
        let header = Grid::new()
            .columns([GridLength::STAR, GridLength::Auto])
            .children((
                fill(page_header("按键映射", "")).grid_column(0),
                Button::new()
                    .content("读取按键")
                    .is_enabled(self.connected)
                    .on_click(ctx.message(Msg::ReadKeys))
                    .grid_column(1),
            ));

        let mut children: Vec<View> = vec![header.into()];
        if !self.connected {
            children.push(
                InfoBar::new()
                    .title("未连接设备")
                    .message("连接鼠标后可读取并修改按键绑定。")
                    .severity(InfoBarSeverity::Informational)
                    .is_open(true)
                    .is_closable(false)
                    .into(),
            );
        }

        // ---------- 鼠标正面大图 + 按真实轮廓命中 ----------
        // 热区与高亮取自 Affinity 图层导出的色块蒙版（见 keyshape.rs），
        // 点击图片上按键本身即可选中，不再使用手写矩形。
        let accent = Color::rgb(0x2B, 0x7B, 0xF8);

        let summary_for = |index: usize| -> String {
            if !self.keys_loaded {
                return "未读取".into();
            }
            self.keys
                .iter()
                .find(|(i, _)| *i == index)
                .and_then(|(_, b)| b.clone())
                .map(|b| binding_summary(&b))
                .unwrap_or_else(|| "默认".into())
        };

        let mut canvas_children: Vec<View> = Vec::new();

        // 图片本身作为命中层：透明背景的 Border 覆盖整张图片，指针坐标相对它。
        canvas_children.push(
            Border::new()
                .width(keyshape::IMG_W)
                .height(keyshape::IMG_H)
                .canvas_left(keyshape::IMG_X)
                .canvas_top(keyshape::IMG_Y)
                .background(Color::transparent())
                .on_pointer_pressed(
                    ctx.callback(|info: PointerEventInfo| Msg::HitButtonImage(info.x, info.y)),
                )
                .content(
                    asset_image("mouse_front.png")
                        .stretch(Stretch::Fill)
                        .width(keyshape::IMG_W)
                        .height(keyshape::IMG_H),
                )
                .into(),
        );

        // 选中按键的轮廓高亮（不拦截指针）
        if let Some(&(hl_file, x, y, w, h)) = keyshape::HL.get(self.buttons_part) {
            canvas_children.push(
                asset_image(hl_file)
                    .stretch(Stretch::Fill)
                    .width(w)
                    .height(h)
                    .canvas_left(x)
                    .canvas_top(y)
                    .is_hit_test_visible(false)
                    .into(),
            );
        }

        // 引线与锚点
        for (part, _name, lx, ly, ax, ay) in keyshape::CARDS {
            let selected = self.buttons_part == part;
            let col = if selected { accent } else { Color::argb(255, 0x8A, 0x8A, 0x92) };
            canvas_children.push(
                Line::new()
                    .x1(lx + 73.0)
                    .y1(ly + 22.0)
                    .x2(ax)
                    .y2(ay)
                    .stroke(col)
                    .stroke_thickness(if selected { 1.6 } else { 1.1 })
                    .into(),
            );
            canvas_children.push(
                Ellipse::new()
                    .width(7.0)
                    .height(7.0)
                    .fill(col)
                    .canvas_left(ax - 3.5)
                    .canvas_top(ay - 3.5)
                    .into(),
            );
        }

        // 标签按钮：标注按键名字与当前功能
        for (part, name, lx, ly, _ax, _ay) in keyshape::CARDS {
            let selected = self.buttons_part == part;
            let sub = match part {
                0 => summary_for(0),
                1 => format!("中键：{}", summary_for(1)),
                2 => summary_for(2),
                3 => summary_for(5),
                _ => format!("左滚：{}", summary_for(11)),
            };
            let label = vstack(
                1.0,
                vec![
                    TextBlock::new()
                        .text(name)
                        .font_size(12.5)
                        .font_weight(FontWeight::SEMI_BOLD)
                        .max_lines(1)
                        .text_trimming(TextTrimming::CharacterEllipsis)
                        .into(),
                    TextBlock::new()
                        .text(sub)
                        .font_size(11.0)
                        .opacity(0.7)
                        .max_lines(1)
                        .text_trimming(TextTrimming::CharacterEllipsis)
                        .into(),
                ],
            );
            // 整张标签卡都是点击热区：按钮填满 146 宽的卡片，而不是只有文字那一小块
            canvas_children.push(
                Border::new()
                    .width(146.0)
                    .min_height(46.0)
                    .canvas_left(lx)
                    .canvas_top(ly)
                    .background(ThemeBrush::CardBackground)
                    .border_brush({ let b: Brush = if selected { accent.into() } else { ThemeBrush::CardStroke.into() }; b })
                    .border_thickness(if selected { 2.0 } else { 1.0 })
                    .corner_radius(CornerRadius::uniform(8.0))
                    .content(
                        Button::new()
                            .style(ButtonStyle::Subtle)
                            .content(label)
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .vertical_alignment(VerticalAlignment::Stretch)
                            .horizontal_content_alignment(HorizontalAlignment::Stretch)
                            .vertical_content_alignment(VerticalAlignment::Center)
                            .padding(Thickness::new(8.0, 4.0, 8.0, 4.0))
                            .automation_name(format!("选择{name}"))
                            .on_click(ctx.callback(move |_: ()| Msg::SelectButtonPart(part))),
                    )
                    .into(),
            );
        }

        let diagram = Canvas::new()
            .width(700.0)
            .height(700.0)
            .children(canvas_children);

        // ---------- 左侧编辑面板：选中部件的按键与内联下拉编辑 ----------
        // 功能直接在下拉菜单中选择并立即写入设备，不再弹出「更改按键」对话框。
        let (part_title, indices): (&str, Vec<usize>) = match self.buttons_part {
            1 => ("中键与滚轮", vec![1, 13, 14]),
            2 => ("右键", vec![2]),
            3 => ("DPI 键", vec![5]),
            4 => ("侧滚轮与侧键", vec![11, 10, 3, 4]),
            _ => ("左键", vec![0]),
        };
        let single = indices.len() == 1;
        let divider = || -> View {
            Border::new()
                .height(1.0)
                .background(ThemeBrush::CardStroke)
                .opacity(0.7)
                .into()
        };
        let mut rows: Vec<View> = vec![section_title(part_title), divider()];
        // 核心按键锁定时，在面板顶部明确提示去哪里解锁
        let panel_locked = self.lock_primary_buttons
            && indices.iter().any(|i| keymap::is_locked_device_key(*i));
        if panel_locked {
            rows.push(
                InfoBar::new()
                    .title("功能已锁定")
                    .message("需在「鼠标设置」中关闭锁定后再修改。")
                    .severity(InfoBarSeverity::Informational)
                    .is_open(true)
                    .is_closable(false)
                    .into(),
            );
        }
        if let Some(notice) = self.key_notice.clone() {
            rows.push(
                InfoBar::new()
                    .message(notice)
                    .severity(InfoBarSeverity::Warning)
                    .is_open(true)
                    .is_closable(false)
                    .into(),
            );
        }
        for (n, idx) in indices.into_iter().enumerate() {
            if n > 0 {
                rows.push(divider());
            }
            let name = keymap::device_key_name(idx);
            let locked = self.lock_primary_buttons && keymap::is_locked_device_key(idx);
            let current = self
                .keys
                .iter()
                .find(|(i, _)| *i == idx)
                .and_then(|(_, b)| b.clone());
            let desc = if self.keys_loaded {
                current
                    .as_ref()
                    .map(binding_summary)
                    .unwrap_or_else(|| "默认".into())
            } else {
                "未读取".into()
            };
            let edit = self
                .key_edits
                .iter()
                .find(|e| e.index == idx)
                .cloned()
                .unwrap_or_else(|| buttons::build_key_edit(idx, current.as_ref()));
            let kind = buttons::kind_of(edit.type_idx);

            let mut block: Vec<View> = Vec::new();
            if !single {
                block.push(
                    TextBlock::new()
                        .text(&name)
                        .font_size(13.5)
                        .font_weight(FontWeight::SEMI_BOLD)
                        .text_wrapping(TextWrapping::Wrap)
                        .into(),
                );
            }
            block.push(
                TextBlock::new()
                    .text(&desc)
                    .font_size(11.5)
                    .opacity(0.65)
                    .text_wrapping(TextWrapping::Wrap)
                    .into(),
            );

            if self.connected {
                // 核心按键的类型列表不含「禁用」，并按锁定状态禁用编辑控件
                let type_list = buttons::key_types_for(idx);
                let local_type = buttons::local_type_index(idx, edit.type_idx).or_else(|| {
                    let fallback = KEY_TYPES.iter().position(|(_, k)| *k == "remove").unwrap_or(9);
                    buttons::local_type_index(idx, fallback)
                });
                let type_combo = ComboBox::new()
                    .items_source(type_list.iter().map(|(l, _)| l.clone()))
                    .selected_index(if self.keys_loaded { local_type } else { None })
                    .placeholder_text(if self.keys_loaded { "请选择…" } else { "未读取" })
                    .is_enabled(self.keys_loaded && !locked)
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .automation_name(format!("{name} 功能类型"))
                    .on_selection_changed(
                        ctx.callback(move |i: Option<usize>| Msg::KeyTypeChanged(idx, i)),
                    );
                block.push(field("功能类型", type_combo));

                let opts = key_dialog_options(edit.type_idx);
                if !opts.is_empty() {
                    let labels: Vec<String> = opts.iter().map(|(l, _)| l.clone()).collect();
                    let label = option_label(kind);
                    let opt_combo = ComboBox::new()
                        .items_source(labels)
                        .selected_index(edit.opt_idx)
                        .placeholder_text("请选择…")
                        .is_enabled(!locked)
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .automation_name(format!("{name} {label}"))
                        .on_selection_changed(
                            ctx.callback(move |i: Option<usize>| Msg::KeyOptionChanged(idx, i)),
                        );
                    block.push(field(label, opt_combo));
                }

                if kind == "keyboard" {
                    let mut mod_btns: Vec<View> = Vec::new();
                    for (m, (label, _)) in MODIFIERS.iter().enumerate() {
                        let tb = ToggleButton::new()
                            .is_checked(edit.mods[m])
                            .is_enabled(!locked)
                            .content(TextBlock::new().text(*label).font_size(12.0))
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .automation_name(format!("{name} 修饰键 {label}"))
                            .on_is_checked_changed(ctx.callback(
                                move |on: Option<bool>| Msg::KeyModToggled(idx, m, on.unwrap_or(false)),
                            ));
                        mod_btns.push(
                            tb.grid_row((m / 2) as i32)
                                .grid_column((m % 2) as i32)
                                .into(),
                        );
                    }
                    let grid = Grid::new()
                        .rows([GridLength::Auto, GridLength::Auto])
                        .columns([GridLength::Star(1.0), GridLength::Star(1.0)])
                        .column_spacing(4.0)
                        .row_spacing(4.0)
                        .children(mod_btns);
                    block.push(field("修饰键", grid));
                }
            }
            rows.push(vstack(8.0, block));
        }
        let panel = card_padded(vstack(12.0, rows), 14.0);

        // 自适应布局：宽窗口左右排布（左定宽编辑面板 + 右等比缩放示意图）；
        // 窄窗口改为上下排布（示意图在上），避免鼠标图片被挤出可视区。
        let diagram_box = Viewbox::new()
            .stretch(Stretch::Uniform)
            .max_width(700.0)
            .horizontal_alignment(HorizontalAlignment::Center)
            .content(diagram.clone());
        let body: View = if self.window_width >= 960.0 {
            Grid::new()
                .columns([GridLength::Auto, GridLength::STAR])
                .column_spacing(12.0)
                .children((
                    fill(panel)
                        .width(280.0)
                        .grid_column(0)
                        .vertical_alignment(VerticalAlignment::Top),
                    diagram_box
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Top),
                ))
                .into()
        } else {
            // 窄窗口：示意图按可用宽度等比缩放并居中，避免右侧被裁切
            let narrow_diagram = Viewbox::new()
                .stretch(Stretch::Uniform)
                .height(380.0)
                .horizontal_alignment(HorizontalAlignment::Center)
                .content(diagram);
            vstack(14.0, vec![narrow_diagram.into(), panel.into()])
        };
        children.push(body);

        // 自然高度并允许滚动：左栏多按键展开编辑时不挤压示意图，窄窗口可横向滚动
        ScrollViewer::new()
            .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
            .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
            .content(
                Border::new()
                    .padding(Thickness::new(32.0, 20.0, 24.0, 24.0))
                    .background(Color::transparent())
                    .content(vstack(16.0, children)),
            )
            .into()
    }

    /// 将下拉菜单选定的绑定立即写入设备并刷新按键表。
    pub(super) fn apply_key_binding(
        &mut self,
        ctx: &ComponentContext<Self>,
        index: usize,
        binding: KeyBinding,
    ) {
        // 默认锁定按键：锁定时禁止修改；核心按键任何时候都不允许写入「禁用」，避免左键/右键/滚轮失灵
        if self.lock_primary_buttons && keymap::is_locked_device_key(index) {
            return;
        }
        if keymap::is_primary_device_key(index) && binding.func == KeyFunc::Disable {
            return;
        }
        let same = self
            .keys
            .iter()
            .find(|(i, _)| *i == index)
            .is_some_and(|(_, b)| b.as_ref().is_some_and(|cur| cur.equivalent(&binding)));
        if same {
            return;
        }
        if settings::is_find_binding(&binding) {
            // 写锁必须在读取/应用查找设置之前释放：FinderOptions::from_settings 会再取读锁，
            // 同一线程持有写锁后重入读锁会永久阻塞 UI 线程。
            let already_enabled = {
                let mut s = settings::write();
                if s.find_my_mouse_enabled {
                    true
                } else {
                    s.find_my_mouse_enabled = true;
                    false
                }
            };
            if !already_enabled {
                settings::save();
                self.find_enabled = true;
            }
            self.apply_settings_to_finder();
        }
        self.key_seq = self.key_seq.wrapping_add(1);
        let seq = self.key_seq;
        let _ = ctx.spawn_background(move |_| {
            let Some(dev) = hid::current_device() else { return Msg::KeysFailed("noack", seq) };
            let ok = dev.set_key(index, &binding);
            // 无论写入应答如何都回读一次当前键：接收器可能回 E4 02（失败）但实际已应用写入，
            // 以回读结果为准，避免「实际修改成功却提示失败」。
            let read = dev.get_key(index);
            let verified = read.as_ref().is_some_and(|b| b.equivalent(&binding));
            let applied = ok || verified;
            Msg::KeysApplied(vec![(index, read)], applied, verified, seq)
        });
    }
}
