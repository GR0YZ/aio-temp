#!/usr/bin/env python3
"""Генератор app.ico для AIO-Temp: кольцевой индикатор + термометр.

Запуск:  python make-icon.py [выходной.ico]
Нужен Pillow (pip install pillow). Рисует в большом разрешении и уменьшает —
получается гладко на любом размере. Для 16/24 px рисунок упрощён (без кольца),
иначе он превращается в кашу.
ICO собирается вручную: 256 px — PNG, остальные — 32-бит BMP (максимальная
совместимость с csc /win32icon, Inno Setup, System.Drawing.Icon).
"""
import io
import math
import struct
import sys

from PIL import Image, ImageDraw

SS = 2048  # рабочий холст


def lerp(a, b, t):
    return tuple(int(round(a[i] + (b[i] - a[i]) * t)) for i in range(3))


def grad(stops, t):
    t = max(0.0, min(1.0, t))
    for i in range(len(stops) - 1):
        t0, c0 = stops[i]
        t1, c1 = stops[i + 1]
        if t <= t1:
            return lerp(c0, c1, (t - t0) / (t1 - t0) if t1 > t0 else 0)
    return stops[-1][1]


RING = [(0.0, (45, 212, 255)), (0.45, (52, 211, 153)), (0.75, (251, 191, 36)), (1.0, (239, 68, 68))]


def render(size, simple):
    u = SS / 1024.0  # коэффициент от «1024-системы координат» к холсту
    im = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)

    # --- плитка с вертикальным градиентом -----------------------------------
    tile = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    td = ImageDraw.Draw(tile)
    top, bot = (40, 44, 56), (16, 17, 23)
    for y in range(SS):
        td.line([(0, y), (SS, y)], fill=lerp(top, bot, y / SS) + (255,))
    mask = Image.new("L", (SS, SS), 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        [28 * u, 28 * u, (1024 - 28) * u, (1024 - 28) * u], radius=230 * u, fill=255)
    im.paste(tile, (0, 0), mask)
    d = ImageDraw.Draw(im)
    d.rounded_rectangle([28 * u, 28 * u, (1024 - 28) * u, (1024 - 28) * u], radius=230 * u,
                        outline=(255, 255, 255, 38), width=int(6 * u))

    cx = cy = 512 * u

    # --- кольцо-индикатор (только на крупных размерах) ----------------------
    if not simple:
        r, w = 372 * u, 74 * u
        bbox = [cx - r, cy - r, cx + r, cy + r]
        start, sweep, fill_part = 135, 270, 0.70
        d.arc(bbox, start, start + sweep, fill=(44, 48, 60, 255), width=int(w))
        for a in (start, start + sweep):  # скруглённые концы дорожки
            x = cx + r * math.cos(math.radians(a))
            y = cy + r * math.sin(math.radians(a))
            d.ellipse([x - w / 2, y - w / 2, x + w / 2, y + w / 2], fill=(44, 48, 60, 255))
        steps = 270
        for i in range(int(steps * fill_part)):
            a0 = start + sweep * i / steps
            col = grad(RING, i / (steps * fill_part)) + (255,)
            d.arc(bbox, a0, a0 + sweep / steps + 1.2, fill=col, width=int(w))
        for a, t in ((start, 0.0), (start + sweep * fill_part, 1.0)):
            x = cx + r * math.cos(math.radians(a))
            y = cy + r * math.sin(math.radians(a))
            col = grad(RING, t) + (255,)
            d.ellipse([x - w / 2, y - w / 2, x + w / 2, y + w / 2], fill=col)

    # --- термометр ----------------------------------------------------------
    s = 1.0 if not simple else 1.5           # на мелких размерах — крупнее
    ty = (0 if not simple else -20)          # небольшой сдвиг вверх
    tube_w = 128 * s
    tube_top = (300 + ty) * u if not simple else (185) * u
    bulb_r = 118 * s
    bulb_cy = (655 + ty) * u if not simple else (700) * u
    tube_l, tube_r = cx - tube_w / 2 * u, cx + tube_w / 2 * u
    light = (236, 240, 246, 255)

    d.rounded_rectangle([tube_l, tube_top, tube_r, bulb_cy], radius=tube_w / 2 * u, fill=light)
    d.ellipse([cx - bulb_r * u, bulb_cy - bulb_r * u, cx + bulb_r * u, bulb_cy + bulb_r * u], fill=light)

    ch_w = 60 * s
    ch_top = tube_top + 52 * u * s
    # канал (тёмный) + ртуть: градиент снизу вверх (тёплые тона)
    d.rounded_rectangle([cx - ch_w / 2 * u, ch_top, cx + ch_w / 2 * u, bulb_cy],
                        radius=ch_w / 2 * u, fill=(30, 33, 42, 255))
    inner_r = (bulb_r - 30 * s) * u
    d.ellipse([cx - inner_r, bulb_cy - inner_r, cx + inner_r, bulb_cy + inner_r], fill=(30, 33, 42, 255))

    merc_top = ch_top + (bulb_cy - ch_top) * 0.38
    y0, y1 = int(merc_top), int(bulb_cy)
    merc = Image.new("RGBA", (SS, SS), (0, 0, 0, 0))
    md = ImageDraw.Draw(merc)
    hot = [(0.0, (239, 68, 68)), (1.0, (251, 146, 60))]
    for y in range(y0, y1 + 1):
        md.line([(0, y), (SS, y)], fill=grad(hot, (y - y0) / max(1, (y1 - y0))) + (255,))
    mm = Image.new("L", (SS, SS), 0)
    mmd = ImageDraw.Draw(mm)
    mw = 36 * s * u
    mmd.rounded_rectangle([cx - mw / 2, merc_top, cx + mw / 2, bulb_cy], radius=mw / 2, fill=255)
    br = inner_r - 14 * u
    mmd.ellipse([cx - br, bulb_cy - br, cx + br, bulb_cy + br], fill=255)
    im.paste(merc, (0, 0), mm)

    # блик на трубке
    d.rounded_rectangle([tube_l + 14 * u * s, tube_top + 24 * u, tube_l + 30 * u * s, ch_top + 60 * u],
                        radius=8 * u, fill=(255, 255, 255, 120))

    return im.resize((size, size), Image.LANCZOS)


def bmp_entry(img):
    """32-бит DIB для ICO: BITMAPINFOHEADER + пиксели BGRA снизу вверх + AND-маска."""
    w, h = img.size
    px = img.load()
    rows = []
    for y in range(h - 1, -1, -1):
        row = bytearray()
        for x in range(w):
            r, g, b, a = px[x, y]
            row += bytes((b, g, r, a))
        rows.append(bytes(row))
    pix = b"".join(rows)
    mask_row = ((w + 31) // 32) * 4
    mask = bytes(mask_row * h)
    header = struct.pack("<IiiHHIIiiII", 40, w, h * 2, 1, 32, 0, len(pix) + len(mask), 0, 0, 0, 0)
    return header + pix + mask


def build_ico(path, sizes=(16, 20, 24, 32, 40, 48, 64, 128, 256)):
    entries = []
    for s in sizes:
        img = render(s, simple=(s <= 24))
        if s >= 256:
            buf = io.BytesIO()
            img.save(buf, "PNG", optimize=True)
            data = buf.getvalue()
        else:
            data = bmp_entry(img)
        entries.append((s, data))
    out = bytearray(struct.pack("<HHH", 0, 1, len(entries)))
    offset = 6 + 16 * len(entries)
    for s, data in entries:
        out += struct.pack("<BBBBHHII", 0 if s >= 256 else s, 0 if s >= 256 else s, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    for _, data in entries:
        out += data
    with open(path, "wb") as f:
        f.write(out)
    return entries


if __name__ == "__main__":
    target = sys.argv[1] if len(sys.argv) > 1 else "app.ico"
    e = build_ico(target)
    print("OK:", target, [s for s, _ in e])
