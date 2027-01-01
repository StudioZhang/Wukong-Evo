# -*- coding: utf-8 -*-
"""从 1024x1024 源图生成应用图标与关于页 Logo。

用法：
    python tools/build_app_icon.py <1024x1024源图.png>

产物：
    assets/app_logo.png   512x512 RGBA，关于页等界面直接使用（避免 ICO 低分辨率帧放大发虚）
    assets/app.ico        16/20/24/32/40/48/64/128/256 九档 PNG 帧 ICO
"""
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
EDGE_CANDIDATES = [
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
]


def find_edge() -> str:
    for p in EDGE_CANDIDATES:
        if Path(p).exists():
            return p
    raise SystemExit("找不到 Microsoft Edge，无法栅格化缩放")


def resize_png(edge: str, src: Path, size: int, out: Path, tmpdir: Path) -> None:
    html = tmpdir / f"resize_{size}.html"
    html.write_text(
        "<!doctype html><html><head><meta charset='utf-8'><style>"
        "html,body{margin:0;padding:0;background:transparent;overflow:hidden;}"
        f"img{{display:block;width:{size}px;height:{size}px;}}"
        f"</style></head><body><img src='{src.as_uri()}'></body></html>",
        encoding="utf-8",
    )
    subprocess.run(
        [
            edge,
            "--headless",
            "--disable-gpu",
            "--no-sandbox",
            "--hide-scrollbars",
            "--force-device-scale-factor=1",
            "--default-background-color=00000000",
            f"--window-size={size},{size}",
            f"--screenshot={out}",
            html.as_uri(),
        ],
        check=True,
        capture_output=True,
        timeout=120,
    )
    data = out.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise SystemExit(f"缩放 {size}px 失败：输出不是 PNG")


def build_ico(frames: dict[int, bytes], out: Path) -> None:
    count = len(frames)
    header = struct.pack("<HHH", 0, 1, count)
    entries = b""
    blobs = b""
    offset = 6 + 16 * count
    for size in sorted(frames):
        blob = frames[size]
        entries += struct.pack(
            "<BBBBHHII",
            0 if size >= 256 else size,
            0 if size >= 256 else size,
            0,
            0,
            1,
            32,
            len(blob),
            offset,
        )
        blobs += blob
        offset += len(blob)
    out.write_bytes(header + entries + blobs)


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit("用法: python tools/build_app_icon.py <1024x1024源图.png>")
    src = Path(sys.argv[1]).resolve()
    if not src.exists():
        raise SystemExit(f"源图不存在: {src}")
    edge = find_edge()
    tmp = Path(tempfile.mkdtemp(prefix="appicon_"))
    try:
        # 512 关于页 Logo
        logo_512 = tmp / "logo512.png"
        resize_png(edge, src, 512, logo_512, tmp)
        shutil.copyfile(logo_512, ASSETS / "app_logo.png")

        frames: dict[int, bytes] = {}
        for size in SIZES:
            p = tmp / f"ico_{size}.png"
            resize_png(edge, src, size, p, tmp)
            frames[size] = p.read_bytes()
        build_ico(frames, ASSETS / "app.ico")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    print("assets/app_logo.png:", (ASSETS / "app_logo.png").stat().st_size, "bytes")
    print("assets/app.ico:", (ASSETS / "app.ico").stat().st_size, "bytes")


if __name__ == "__main__":
    main()
