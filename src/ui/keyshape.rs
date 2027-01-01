//! 按键形状热区与高亮素材：由 `tools/redraw_keys.py` 按 Affinity 图层色块重绘。
//!
//! - 中键与滚轮、DPI 键：按实测物理边界重绘为几何圆角矩形（固定）；
//! - 左键 / 右键 / 侧滚轮与侧键：沿手绘色块轮廓取弧长高斯平滑（sigma=15px）后矢量重绘；
//! - 五个选区互不重叠：滚轮/DPI 优先，左/右/侧区遇到即让位裁剪，侧区再让位于左/右键。
//!
//! - `key_hit_rle.bin`：642×966 的半分辨率 ID 图（RLE 压缩），值 0 表示空白、
//!   1..=5 对应左键 / 中键与滚轮 / 右键 / DPI 键 / 侧滚轮与侧键。
//! - `HL`：各按键高亮 PNG 在 700×700 示意图内的位置与尺寸（DIP）。

use std::sync::OnceLock;

pub const SRC_W: usize = 1284;
pub const SRC_H: usize = 1932;
const HIT_W: usize = 642;
const HIT_H: usize = 966;

pub const IMG_X: f64 = 150.0;
pub const IMG_Y: f64 = 56.0;
pub const IMG_W: f64 = 400.0;
pub const IMG_H: f64 = 602.0;

/// (图片文件名, x, y, w, h)，按按键部件顺序：左键、中键与滚轮、右键、DPI 键、侧滚轮与侧键。
pub const HL: [(&str, f64, f64, f64, f64); 5] = [
    ("key_hl_left.png", 278.97, 61.30, 127.41, 281.68),
    ("key_hl_mid.png", 382.09, 141.07, 43.30, 105.32),
    ("key_hl_right.png", 402.96, 71.27, 135.51, 275.14),
    ("key_hl_dpi.png", 391.43, 297.49, 28.97, 47.99),
    ("key_hl_side.png", 239.72, 204.63, 72.59, 210.95),
];

/// 各按键标签卡与锚点（DIP）：(部件, 名称, 卡片 x, y, 锚点 x, y)。
pub const CARDS: [(usize, &str, f64, f64, f64, f64); 5] = [
    (0, "左键", 6.0, 130.0, 283.6, 170.4),
    (1, "中键与滚轮", 333.0, 0.0, 402.0, 146.5),
    (2, "右键", 548.0, 118.0, 524.1, 157.9),
    (3, "DPI 键", 548.0, 372.0, 416.4, 341.0),
    (4, "侧滚轮与侧键", 6.0, 290.0, 241.3, 321.8),
];

static HIT_MAP: OnceLock<Vec<u8>> = OnceLock::new();

fn hit_map() -> &'static [u8] {
    HIT_MAP.get_or_init(|| {
        let rle = include_bytes!("key_hit_rle.bin");
        let mut out = Vec::with_capacity(HIT_W * HIT_H);
        let mut i = 0usize;
        while i + 2 < rle.len() {
            let id = rle[i];
            let len = u16::from_le_bytes([rle[i + 1], rle[i + 2]]) as usize;
            out.extend(std::iter::repeat(id).take(len));
            i += 3;
        }
        out.truncate(HIT_W * HIT_H);
        out
    })
}

/// 图片局部坐标（DIP，相对 400×602 图片框）命中测试，返回按键部件索引。
pub fn hit_part(x: f64, y: f64) -> Option<usize> {
    if !(0.0..=IMG_W).contains(&x) || !(0.0..=IMG_H).contains(&y) {
        return None;
    }
    let px = x / IMG_W * SRC_W as f64;
    let py = y / IMG_H * SRC_H as f64;
    let hx = ((px * 0.5) as usize).min(HIT_W - 1);
    let hy = ((py * 0.5) as usize).min(HIT_H - 1);
    let map = hit_map();
    let id = map.get(hy * HIT_W + hx).copied().unwrap_or(0);
    if id == 0 {
        None
    } else {
        Some(id as usize - 1)
    }
}
