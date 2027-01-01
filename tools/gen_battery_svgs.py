#!/usr/bin/env python3
"""生成侧栏电池图标的 SVG 资源（5% 步进，按明暗主题与填充色分档）。

用法：py -3.12 tools/gen_battery_svgs.py
输出：assets/battery/<theme>-<fill>-<pct>.svg
  theme = light | dark
  fill  = mono | red | blue | green
  pct   = 0, 5, ..., 100

几何（viewBox 0 0 29 14，纵轴以 y=7 对称）：
  外框中心线 x0.6 y1.1 w24.8 h11.8 圆角 3.2 描边 1.2
    → 外沿 x0..26 y0.5..13.5，内沿 x1.2..24.8 y1.7..12.3
  内部填充 x3.0 y3.5 h7.0 圆角 1.4，宽 20*pct%
    → 与内沿四边间距恒为 1.8（左 3.0-1.2，右 24.8-23.0，上 3.5-1.7，下 12.3-10.5）
  电极 x26.6 y4.7 w2 h4.6 圆角 0.8
    → 与外框外沿相距 0.6，纵向居中于 y=7
"""
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "battery"

FRAME = {"light": "#000000", "dark": "#FFFFFF"}
FILL = {"mono": None, "red": "#F54242", "blue": "#007AFF", "green": "#2EB25C"}


def svg(frame: str, fill: str | None, pct: int) -> str:
    lines = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 29 14" width="29" height="14">',
        f'  <rect x="0.6" y="1.1" width="24.8" height="11.8" rx="3.2" ry="3.2" fill="none" stroke="{frame}" stroke-width="1.2"/>',
    ]
    w = 20.0 * pct / 100.0
    if w > 0:
        rx = min(1.4, w / 2.0)
        lines.append(
            f'  <rect x="3" y="3.5" width="{w:g}" height="7" rx="{rx:g}" ry="{rx:g}" fill="{fill or frame}"/>'
        )
    lines.append(
        f'  <rect x="26.6" y="4.7" width="2" height="4.6" rx="0.8" ry="0.8" fill="{frame}"/>'
    )
    lines.append("</svg>")
    return "\n".join(lines) + "\n"


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    n = 0
    for theme, frame in FRAME.items():
        for fill_name, fill_color in FILL.items():
            for pct in range(0, 101, 5):
                path = OUT / f"{theme}-{fill_name}-{pct}.svg"
                path.write_text(svg(frame, fill_color, pct), encoding="utf-8")
                n += 1
    print(f"generated {n} svg files in {OUT}")


if __name__ == "__main__":
    main()
