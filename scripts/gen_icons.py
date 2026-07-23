#!/usr/bin/env python3
"""生成 VibePad 的托盘图标和应用图标（纯标准库，无 PIL 依赖）。"""
import math
import struct
import sys
import zlib
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "src-tauri" / "icons"


def write_png(path, w, h, pixels):
    raw = b"".join(
        b"\x00" + b"".join(struct.pack("4B", *px) for px in row) for row in pixels
    )

    def chunk(tag, data):
        body = tag + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 9))
    png += chunk(b"IEND", b"")
    path.write_bytes(png)
    print(f"wrote {path} ({w}x{h})")


def gamepad_alpha(x, y, size):
    """在 size×size 画布上返回手柄剪影的 alpha（0..1），带十字键和按钮镂空。"""
    s = size / 44.0  # 以 44 为设计基准
    x, y = x / s, y / s

    # 机身：胶囊（线段 (13,22)-(31,22)，半径 9.5）
    px = min(max(x, 13), 31)
    body = math.hypot(x - px, y - 22) - 9.5
    a = min(max(0.5 - body, 0.0), 1.0)
    if a <= 0:
        return 0.0

    # 十字键镂空（中心 14,22）
    if (abs(x - 14) < 4.5 and abs(y - 22) < 1.5) or (
        abs(x - 14) < 1.5 and abs(y - 22) < 4.5
    ):
        return 0.0
    # 按钮镂空（菱形四点，中心 30,22）
    for bx, by in [(30, 18.2), (26.2, 22), (33.8, 22), (30, 25.8)]:
        if math.hypot(x - bx, y - by) < 1.7:
            return 0.0
    return a


def tray_icon(size=44):
    pixels = [
        [(0, 0, 0, int(gamepad_alpha(x + 0.5, y + 0.5, size) * 255)) for x in range(size)]
        for y in range(size)
    ]
    write_png(OUT / "tray.png", size, size, pixels)


def app_icon(size=512):
    pixels = []
    r_corner = size * 0.22
    for y in range(size):
        row = []
        t = y / size
        # 深空渐变底
        bg = (int(10 + 12 * t), int(14 + 14 * t), int(24 + 26 * t))
        for x in range(size):
            # 圆角矩形裁剪
            dx = max(r_corner - x, x - (size - 1 - r_corner), 0)
            dy = max(r_corner - y, y - (size - 1 - r_corner), 0)
            if math.hypot(dx, dy) > r_corner:
                row.append((0, 0, 0, 0))
                continue
            # 手柄玻璃霓虹：主体蓝，靠右渐粉
            ga = gamepad_alpha(x / size * 44 * (44 / 34) - 6.5, y / size * 44 * (44 / 34) - 6.5, 44)
            if ga > 0:
                mix = x / size
                col = (
                    int(77 + (255 - 77) * mix * 0.6),
                    int(163 - 70 * mix * 0.6),
                    255,
                )
                row.append((*col, int(255 * ga)))
            else:
                row.append((*bg, 255))
        pixels.append(row)
    write_png(OUT / "icon.png", size, size, pixels)


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    tray_icon()
    app_icon()
    sys.exit(0)
