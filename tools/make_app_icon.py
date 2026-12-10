# -*- coding: utf-8 -*-
"""
生成 零一便签（ZeroOne Notes）的图标源图（app-icon.png，1024x1024）。

纯标准库实现：超采样光栅化 + 手写 PNG 编码，不依赖 Pillow。
产出交给 `pnpm tauri icon app-icon.png` 生成各平台全套图标。

设计沿用了 WPF 版的图标：一张圆角便签 + 三条文本线。

用法：python tools/make_app_icon.py
"""
import os
import struct
import zlib

SIZE = 1024
SS = 2  # 超采样倍数。1024 下单边 2048，边缘足够干净又不会慢到离谱

# 便签配色（与前端 --note-yellow 系保持同一色相）
TOP = (0xF7, 0xD4, 0x67)
BOTTOM = (0xE3, 0xB1, 0x3A)
LINE = (0x8A, 0x66, 0x18)


def rounded_rect_hit(x, y, r, x0, y0, x1, y1):
    """点 (x, y) 是否落在圆角矩形内。"""
    if x < x0 or x > x1 or y < y0 or y > y1:
        return False
    if x < x0 + r and y < y0 + r:
        return (x - (x0 + r)) ** 2 + (y - (y0 + r)) ** 2 <= r * r
    if x > x1 - r and y < y0 + r:
        return (x - (x1 - r)) ** 2 + (y - (y0 + r)) ** 2 <= r * r
    if x < x0 + r and y > y1 - r:
        return (x - (x0 + r)) ** 2 + (y - (y1 - r)) ** 2 <= r * r
    if x > x1 - r and y > y1 - r:
        return (x - (x1 - r)) ** 2 + (y - (y1 - r)) ** 2 <= r * r
    return True


def render(size):
    """返回 size x size 的 RGBA 字节串。"""
    s = size * SS
    body = (0.085 * s, 0.050 * s, 0.915 * s, 0.950 * s)
    radius = 0.135 * s

    line_x0, line_x1 = 0.235 * s, 0.765 * s
    line_w = max(1.0, 0.058 * s)
    lines = [0.300 * s, 0.480 * s, 0.660 * s]
    short_ratio = 0.62  # 最后一条短一些，像真的文本段落

    out = bytearray(size * size * 4)
    inv = 1.0 / (SS * SS)

    for py in range(size):
        for px in range(size):
            acc_r = acc_g = acc_b = acc_a = 0.0
            for sy in range(SS):
                y = py * SS + sy + 0.5
                for sx in range(SS):
                    x = px * SS + sx + 0.5

                    if not rounded_rect_hit(x, y, radius, *body):
                        continue

                    t = (y - body[1]) / max(1.0, body[3] - body[1])
                    r = TOP[0] + (BOTTOM[0] - TOP[0]) * t
                    g = TOP[1] + (BOTTOM[1] - TOP[1]) * t
                    b = TOP[2] + (BOTTOM[2] - TOP[2]) * t

                    for i, ly in enumerate(lines):
                        x_end = line_x1 if i < len(lines) - 1 else line_x0 + (line_x1 - line_x0) * short_ratio
                        if abs(y - ly) <= line_w / 2 and line_x0 <= x <= x_end:
                            r, g, b = LINE
                            break

                    acc_r += r
                    acc_g += g
                    acc_b += b
                    acc_a += 255.0

            if acc_a <= 0:
                continue

            # 颜色按已覆盖的子像素取平均，alpha 按覆盖率取
            covered = acc_a / 255.0
            out[(py * size + px) * 4 + 0] = int(round(acc_r / covered))
            out[(py * size + px) * 4 + 1] = int(round(acc_g / covered))
            out[(py * size + px) * 4 + 2] = int(round(acc_b / covered))
            out[(py * size + px) * 4 + 3] = int(round(acc_a * inv))

    return bytes(out)


def png_bytes(w, h, rgba):
    stride = w * 4
    raw = bytearray()
    for y in range(h):
        raw.append(0)  # filter type 0
        raw += rgba[y * stride:(y + 1) * stride]

    def chunk(tag, data):
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )

    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def main():
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    out_path = os.path.join(root, "app-icon.png")

    print("rendering %dx%d (supersample x%d) ..." % (SIZE, SIZE, SS))
    rgba = render(SIZE)

    with open(out_path, "wb") as f:
        f.write(png_bytes(SIZE, SIZE, rgba))

    print("OK -> %s (%d bytes)" % (out_path, os.path.getsize(out_path)))
    print("next: pnpm tauri icon app-icon.png")


if __name__ == "__main__":
    main()
