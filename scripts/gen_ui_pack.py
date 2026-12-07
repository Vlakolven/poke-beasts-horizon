#!/usr/bin/env python3
"""Generate PokeBeasts_UI_Theme.zip — Matching Modern Rounded Obsidian-Glass Resource Pack
for Minecraft 26.3 / Horizon!
Styles Minecraft's own Hotbar, Selector, Offhand, Hearts, Hunger, Armor, XP Bar,
Buttons, Sliders, Scrollbars, Tooltips, Popups, Inventory, and Crafting Table to match
PokeBeasts v3.1.0's rounded modern UI."""

import json
import os
import struct
import zipfile
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT_ZIP = os.path.join(ROOT, "target", "PokeBeasts_UI_Theme.zip")


def clamp_u8(v: float) -> int:
    return 0 if v < 0 else (255 if v > 255 else int(v))


def encode_png_rgba(w: int, h: int, buf: bytearray) -> bytes:
    raw = bytearray()
    stride = w * 4
    for y in range(h):
        raw.append(0)
        raw.extend(buf[y * stride:(y + 1) * stride])

    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def rounded_sdf(x: float, y: float, w: float, h: float, rad: float) -> float:
    qx = abs(x - w * 0.5) - (w * 0.5 - rad)
    qy = abs(y - h * 0.5) - (h * 0.5 - rad)
    ox = max(qx, 0.0)
    oy = max(qy, 0.0)
    return (ox * ox + oy * oy) ** 0.5 + min(max(qx, qy), 0.0) - rad


def blend_px(buf: bytearray, w: int, x: int, y: int, rgba):
    sr, sg, sb, sa = rgba
    if sa <= 0:
        return
    idx = (y * w + x) * 4
    if sa >= 255 or buf[idx + 3] == 0:
        buf[idx:idx + 4] = bytes((sr, sg, sb, sa))
        return
    a = sa / 255.0
    da = buf[idx + 3] / 255.0
    oa = a + da * (1.0 - a)
    if oa <= 1e-6:
        return
    r = (sr * a + buf[idx] * da * (1.0 - a)) / oa
    g = (sg * a + buf[idx + 1] * da * (1.0 - a)) / oa
    b = (sb * a + buf[idx + 2] * da * (1.0 - a)) / oa
    buf[idx:idx + 4] = bytes((clamp_u8(r), clamp_u8(g), clamp_u8(b), clamp_u8(oa * 255)))


THEMES = {
    "Cyber": {
        "desc": "§bPokeBeasts UI: Cyber Neon §7— Cristal obsidiana redondeado + brillo cian/oro",
        "top": (14, 20, 36), "bot": (9, 13, 25),
        "slot_top": (9, 13, 24), "slot_bot": (13, 19, 34), "slot_rim": (44, 62, 98),
        "border": (56, 178, 240), "accent1": (252, 210, 48), "accent2": (64, 216, 255),
        "xp1": (48, 198, 250), "xp2": (74, 236, 132), "rad_mult": 1.0, "stripe": None,
    },
    "Hyrule": {
        "desc": "§6PokeBeasts UI: Hyrule Pergamino §7— Madera oscura, doble marco dorado RPG",
        "top": (42, 30, 18), "bot": (26, 18, 10),
        "slot_top": (22, 16, 10), "slot_bot": (32, 22, 14), "slot_rim": (154, 124, 58),
        "border": (212, 175, 55), "accent1": (245, 205, 70), "accent2": (72, 214, 136),
        "xp1": (56, 186, 118), "xp2": (220, 196, 74), "rad_mult": 0.25, "stripe": None,
    },
    "PokeLab": {
        "desc": "§cPokeBeasts UI: PokéLab Holo §7— Acero técnico, banda carmesí y borde plata",
        "top": (32, 40, 56), "bot": (22, 28, 42),
        "slot_top": (18, 24, 36), "slot_bot": (26, 34, 48), "slot_rim": (152, 168, 194),
        "border": (226, 232, 240), "accent1": (255, 68, 92), "accent2": (248, 250, 252),
        "xp1": (255, 68, 92), "xp2": (252, 196, 72), "rad_mult": 0.35, "stripe": (255, 59, 85),
    },
    "Sakura": {
        "desc": "§dPokeBeasts UI: Sakura Zen §7— Cristal ciruela suave y pétalos rosa pastel",
        "top": (42, 22, 44), "bot": (28, 14, 30),
        "slot_top": (24, 12, 28), "slot_bot": (34, 18, 38), "slot_rim": (188, 114, 156),
        "border": (255, 158, 201), "accent1": (255, 178, 214), "accent2": (255, 226, 240),
        "xp1": (255, 132, 188), "xp2": (255, 208, 152), "rad_mult": 1.25, "stripe": None,
    },
}
CUR = THEMES["Cyber"]


def draw_round_panel(buf, bw, rx, ry, rw, rh, rad, top_rgb, bot_rgb, alpha, border_rgb=None, border_w=1.4):
    # Remap default obsidian palette dynamically to the active theme while keeping distinct custom accents!
    rad = max(1.0, rad * CUR["rad_mult"])
    if top_rgb[0] < 35 and top_rgb[2] < 60:
        top_rgb = CUR["top"]
        bot_rgb = CUR["bot"]
    if border_rgb is not None and border_rgb[2] > 180 and border_rgb[0] < 90:
        border_rgb = CUR["border"]
    x0, y0 = max(0, int(rx) - 1), max(0, int(ry) - 1)
    x1, y1 = min(bw, int(rx + rw) + 2), int(ry + rh) + 2
    bh = len(buf) // (bw * 4)
    y1 = min(bh, y1)
    for y in range(y0, y1):
        gy = max(0.0, min(1.0, (y - ry) / max(rh - 1, 1)))
        fr = top_rgb[0] * (1 - gy) + bot_rgb[0] * gy
        fg = top_rgb[1] * (1 - gy) + bot_rgb[1] * gy
        fb = top_rgb[2] * (1 - gy) + bot_rgb[2] * gy
        for x in range(x0, x1):
            d = rounded_sdf(x - rx + 0.5, y - ry + 0.5, rw, rh, rad)
            if d > 0.7:
                continue
            cov = max(0.0, min(1.0, 0.65 - d))
            if CUR["stripe"] is not None and (y - ry) < 2.2 and rh >= 14:
                sc = CUR["stripe"]
                blend_px(buf, bw, x, y, (sc[0], sc[1], sc[2], clamp_u8(cov * 255)))
            elif border_rgb is not None and d > -border_w:
                blend_px(buf, bw, x, y, (border_rgb[0], border_rgb[1], border_rgb[2], clamp_u8(cov * 255)))
            else:
                sheen = 22.0 if (y - ry) < 2.2 else 0.0
                blend_px(buf, bw, x, y, (clamp_u8(fr + sheen), clamp_u8(fg + sheen), clamp_u8(fb + sheen), clamp_u8(cov * alpha)))


def draw_slot_recess(buf, bw, sx, sy, sw=18, sh=18):
    draw_round_panel(buf, bw, sx + 0.5, sy + 0.5, sw - 1.0, sh - 1.0, 3.0, CUR["slot_top"], CUR["slot_bot"], 240, CUR["slot_rim"], 1.0)


def make_grid_png(rows, pal) -> bytes:
    h = len(rows)
    w = len(rows[0])
    buf = bytearray(w * h * 4)
    for y, line in enumerate(rows):
        for x, ch in enumerate(line):
            rgba = pal.get(ch, (0, 0, 0, 0))
            idx = (y * w + x) * 4
            buf[idx:idx + 4] = bytes(rgba)
    return encode_png_rgba(w, h, buf)


def build_hotbar() -> bytes:
    w, h = 182, 22
    buf = bytearray(w * h * 4)
    draw_round_panel(buf, w, 0, 0, w, h, 5.5, (14, 20, 36), (9, 13, 25), 228, (56, 178, 240), 1.2)
    for i in range(9):
        draw_slot_recess(buf, w, 2 + i * 20, 2, 18, 18)
    return encode_png_rgba(w, h, buf)


def build_hotbar_selection() -> bytes:
    w, h = 24, 23
    buf = bytearray(w * h * 4)
    # Glowing golden-cyan rounded selection ring (transparent interior!)
    for y in range(h):
        gy = y / (h - 1)
        a1, a2 = CUR["accent1"], CUR["accent2"]
        r = clamp_u8(a1[0] * (1 - gy) + a2[0] * gy)
        g = clamp_u8(a1[1] * (1 - gy) + a2[1] * gy)
        b = clamp_u8(a1[2] * (1 - gy) + a2[2] * gy)
        for x in range(w):
            d = rounded_sdf(x + 0.5, y + 0.5, w, h, 5.0)
            if -2.3 <= d <= 0.5:
                cov = max(0.0, min(1.0, 0.5 - d))
                blend_px(buf, w, x, y, (r, g, b, clamp_u8(cov * 255)))
            elif -3.2 <= d < -2.3:
                blend_px(buf, w, x, y, (255, 255, 255, 110))
    return encode_png_rgba(w, h, buf)


def build_offhand(left: bool) -> bytes:
    w, h = 29, 24
    buf = bytearray(w * h * 4)
    ox = 0 if left else 7
    draw_round_panel(buf, w, ox, 1, 22, 22, 5.5, (14, 20, 36), (9, 13, 25), 228, (56, 178, 240), 1.2)
    draw_slot_recess(buf, w, ox + 2, 3, 18, 18)
    return encode_png_rgba(w, h, buf)


def build_xp_bar(filled: bool) -> bytes:
    w, h = 182, 5
    buf = bytearray(w * h * 4)
    if not filled:
        draw_round_panel(buf, w, 0, 0, w, h, 2.4, (8, 12, 22), (12, 17, 30), 224, (44, 68, 108), 0.9)
    else:
        for y in range(h):
            for x in range(w):
                d = rounded_sdf(x + 0.5, y + 0.5, w, h, 2.2)
                if d <= 0.3:
                    gx = x / (w - 1)
                    x1, x2 = CUR["xp1"], CUR["xp2"]
                    hi = 1.15 if y <= 1 else 0.92
                    r = clamp_u8((x1[0] * (1 - gx) + x2[0] * gx) * hi)
                    g = clamp_u8((x1[1] * (1 - gx) + x2[1] * gx) * hi)
                    b = clamp_u8((x1[2] * (1 - gx) + x2[2] * gx) * hi)
                    cov = max(0.0, min(1.0, 0.5 - d))
                    blend_px(buf, w, x, y, (r, g, b, clamp_u8(cov * 255)))
    return encode_png_rgba(w, h, buf)


def build_button(state: str) -> bytes:
    w, h = 200, 20
    buf = bytearray(w * h * 4)
    if state == "disabled":
        draw_round_panel(buf, w, 0, 0, w, h, 6.0, (14, 18, 28), (10, 14, 22), 205, (42, 54, 78), 1.3)
    elif state == "highlighted":
        draw_round_panel(buf, w, 0, 0, w, h, 6.0, (30, 48, 84), (20, 32, 58), 246, (72, 212, 255), 1.6)
    else:
        draw_round_panel(buf, w, 0, 0, w, h, 6.0, (20, 29, 50), (13, 19, 34), 236, (58, 86, 134), 1.3)
    return encode_png_rgba(w, h, buf)


def build_slider(highlighted: bool) -> bytes:
    w, h = 200, 20
    buf = bytearray(w * h * 4)
    border = (72, 212, 255) if highlighted else (52, 74, 114)
    draw_round_panel(buf, w, 0, 4, w, 12, 5.5, (10, 14, 26), (14, 20, 36), 232, border, 1.3)
    return encode_png_rgba(w, h, buf)


def build_slider_handle(highlighted: bool) -> bytes:
    w, h = 8, 20
    buf = bytearray(w * h * 4)
    top = (252, 212, 62) if highlighted else (72, 204, 252)
    bot = (240, 168, 28) if highlighted else (34, 136, 216)
    draw_round_panel(buf, w, 0, 1, w, 18, 3.5, top, bot, 255, (255, 255, 255), 1.0)
    return encode_png_rgba(w, h, buf)


def build_tooltip_bg() -> bytes:
    w, h = 100, 100
    buf = bytearray(w * h * 4)
    draw_round_panel(buf, w, 2, 2, 96, 96, 9.0, (12, 18, 34), (9, 13, 25), 242, None, 0.0)
    return encode_png_rgba(w, h, buf)


def build_tooltip_frame() -> bytes:
    w, h = 100, 100
    buf = bytearray(w * h * 4)
    for y in range(h):
        gy = y / (h - 1)
        r = clamp_u8(62 * (1 - gy) + 150 * gy)
        g = clamp_u8(196 * (1 - gy) + 112 * gy)
        b = clamp_u8(252 * (1 - gy) + 250 * gy)
        for x in range(w):
            d = rounded_sdf(x + 0.5, y + 0.5, w, h, 9.5)
            if -2.4 <= d <= 0.4:
                cov = max(0.0, min(1.0, 0.5 - d))
                blend_px(buf, w, x, y, (r, g, b, clamp_u8(cov * 245)))
    return encode_png_rgba(w, h, buf)


def build_popup_bg() -> bytes:
    w, h = 236, 34
    buf = bytearray(w * h * 4)
    draw_round_panel(buf, w, 0, 0, w, h, 7.0, (14, 21, 38), (10, 15, 28), 244, (64, 190, 248), 1.4)
    return encode_png_rgba(w, h, buf)


def build_scroller(bar: bool) -> bytes:
    w, h = 6, 32
    buf = bytearray(w * h * 4)
    if bar:
        draw_round_panel(buf, w, 0, 0, w, h, 2.8, (64, 192, 248), (40, 134, 214), 248, (180, 236, 255), 0.8)
    else:
        draw_round_panel(buf, w, 0, 0, w, h, 2.8, (10, 14, 24), (10, 14, 24), 210, (42, 58, 92), 0.8)
    return encode_png_rgba(w, h, buf)


def build_inventory_container() -> bytes:
    w, h = 256, 256
    buf = bytearray(w * h * 4)
    # Exact vanilla 176x166 container bounds with sleek rounded obsidian-glass frame!
    draw_round_panel(buf, w, 0, 0, 176, 166, 9.0, (15, 22, 39), (10, 15, 28), 246, (62, 186, 248), 1.5)
    # Armor slots (x=7, y=7..61) + Offhand (x=76, y=61)
    for r in range(4):
        draw_slot_recess(buf, w, 7, 7 + r * 18)
    draw_slot_recess(buf, w, 76, 61)
    # Player 3D preview box (25, 7, 50, 72)
    draw_round_panel(buf, w, 26, 7, 49, 72, 6.0, (7, 10, 20), (12, 18, 34), 250, (48, 72, 114), 1.1)
    # 2x2 Crafting grid (x=97, y=17) + output (x=153, y=27) + clean golden arrow (135..149, 32..39)
    for r in range(2):
        for c in range(2):
            draw_slot_recess(buf, w, 97 + c * 18, 17 + r * 18)
    draw_round_panel(buf, w, 152, 26, 20, 20, 4.0, (16, 22, 38), (11, 15, 26), 248, (250, 204, 52), 1.2)
    for x in range(136, 148):
        for y in range(34, 38):
            blend_px(buf, w, x, y, (250, 204, 52, 235))
    for k in range(5):
        for y in range(36 - k, 36 + k + 1):
            blend_px(buf, w, 149 - k, y, (250, 204, 52, 245))
    # Main 9x3 Inventory (x=7, y=83) + Hotbar (x=7, y=141)
    for r in range(3):
        for c in range(9):
            draw_slot_recess(buf, w, 7 + c * 18, 83 + r * 18)
    for c in range(9):
        draw_slot_recess(buf, w, 7 + c * 18, 141)
    return encode_png_rgba(w, h, buf)


def build_crafting_table_container() -> bytes:
    w, h = 256, 256
    buf = bytearray(w * h * 4)
    draw_round_panel(buf, w, 0, 0, 176, 166, 9.0, (15, 22, 39), (10, 15, 28), 246, (250, 204, 52), 1.5)
    # 3x3 Crafting grid (x=29, y=16)
    for r in range(3):
        for c in range(3):
            draw_slot_recess(buf, w, 29 + c * 18, 16 + r * 18)
    # Golden arrow (x=90..110, y=35..49)
    for x in range(90, 106):
        for y in range(40, 45):
            blend_px(buf, w, x, y, (250, 204, 52, 235))
    for k in range(7):
        for y in range(42 - k, 42 + k + 1):
            blend_px(buf, w, 110 - k, y, (250, 204, 52, 248))
    # Result slot (x=119, y=30, 26x26)
    draw_round_panel(buf, w, 119, 30, 26, 26, 5.5, (16, 22, 38), (11, 15, 26), 248, (250, 204, 52), 1.4)
    # Main 9x3 Inventory (x=7, y=83) + Hotbar (x=7, y=141)
    for r in range(3):
        for c in range(9):
            draw_slot_recess(buf, w, 7 + c * 18, 83 + r * 18)
    for c in range(9):
        draw_slot_recess(buf, w, 7 + c * 18, 141)
    return encode_png_rgba(w, h, buf)


def build_hud_icons():
    # Crisp glossy modern 9x9 Hearts, Hunger & Armor icons
    heart_pal = {
        ".": (0, 0, 0, 0),
        "K": (16, 20, 32, 235),
        "D": (24, 30, 48, 195),
        "R": (255, 58, 82, 255),
        "M": (214, 28, 56, 255),
        "H": (255, 178, 192, 255),
        "G": (252, 204, 48, 255),
        "Y": (255, 242, 160, 255),
    }
    heart_cont = make_grid_png([
        ".KK...KK.",
        "KDDK.KDDK",
        "KDDDKDDDK",
        "KDDDDDDDK",
        "KDDDDDDDK",
        ".KDDDDDK.",
        "..KDDDK..",
        "...KDK...",
        "....K....",
    ], heart_pal)
    heart_full = make_grid_png([
        ".KK...KK.",
        "KHHK.KRRK",
        "KHRRKRRRK",
        "KRRRRRRRK",
        "KRRMRMRMK",
        ".KMRMRMK.",
        "..KMMMK..",
        "...KMK...",
        "....K....",
    ], heart_pal)
    heart_half = make_grid_png([
        ".KK......",
        "KHHK.....",
        "KHRRK....",
        "KRRRR....",
        "KRRMR....",
        ".KMRM....",
        "..KMM....",
        "...KM....",
        "....K....",
    ], heart_pal)
    heart_abs = make_grid_png([
        ".KK...KK.",
        "KYYK.KGGK",
        "KYGGKGGGK",
        "KGGGGGGGK",
        "KGGGGGGGK",
        ".KGGGGGK.",
        "..KGGGK..",
        "...KGK...",
        "....K....",
    ], heart_pal)

    food_pal = {
        ".": (0, 0, 0, 0),
        "K": (16, 20, 32, 235),
        "D": (26, 32, 48, 190),
        "B": (236, 152, 54, 255),
        "H": (255, 212, 118, 255),
        "M": (184, 96, 28, 255),
        "W": (244, 240, 232, 255),
    }
    food_empty = make_grid_png([
        "....KKKK.",
        "...KDDDDK",
        "..KDDDDDK",
        "..KDDDDDK",
        "..KDDDDK.",
        ".KKDDDK..",
        "KDDKKK...",
        "KDDK.....",
        ".KK......",
    ], food_pal)
    food_full = make_grid_png([
        "....KKKK.",
        "...KHHBBK",
        "..KHBBBBK",
        "..KBBBMMK",
        "..KBBMMK.",
        ".KKBMMK..",
        "KWWKKK...",
        "KWWK.....",
        ".KK......",
    ], food_pal)
    food_half = make_grid_png([
        "....KKKK.",
        "...KHHBDK",
        "..KHBBDDK",
        "..KBBDDDK",
        "..KBBDDK.",
        ".KKBDDK..",
        "KWWKKK...",
        "KWWK.....",
        ".KK......",
    ], food_pal)

    arm_pal = {
        ".": (0, 0, 0, 0),
        "K": (16, 20, 32, 235),
        "D": (24, 34, 54, 195),
        "C": (62, 196, 252, 255),
        "H": (180, 240, 255, 255),
        "B": (30, 126, 208, 255),
    }
    arm_empty = make_grid_png([
        ".KKKKKKK.",
        "KDDDDDDDK",
        "KDDDDDDDK",
        "KDDDDDDDK",
        "KDDDDDDDK",
        ".KDDDDDK.",
        "..KDDDK..",
        "...KDK...",
        "....K....",
    ], arm_pal)
    arm_full = make_grid_png([
        ".KKKKKKK.",
        "KHHCCCCCK",
        "KHCCCCBBK",
        "KCCCCBBBK",
        "KCCCBBBBK",
        ".KCCBBBK.",
        "..KCBBK..",
        "...KBK...",
        "....K....",
    ], arm_pal)
    arm_half = make_grid_png([
        ".KKKKKKK.",
        "KHHCCDDDK",
        "KHCCDDDDK",
        "KCCCDDDDK",
        "KCCDDDDDK",
        ".KCDDDDK.",
        "..KCDDK..",
        "...KDK...",
        "....K....",
    ], arm_pal)

    return {
        "hud/heart/container.png": heart_cont,
        "hud/heart/container_blinking.png": heart_cont,
        "hud/heart/full.png": heart_full,
        "hud/heart/full_blinking.png": heart_full,
        "hud/heart/half.png": heart_half,
        "hud/heart/half_blinking.png": heart_half,
        "hud/heart/absorbing_full.png": heart_abs,
        "hud/heart/absorbing_half.png": heart_abs,
        "hud/food_empty.png": food_empty,
        "hud/food_full.png": food_full,
        "hud/food_half.png": food_half,
        "hud/armor_empty.png": arm_empty,
        "hud/armor_full.png": arm_full,
        "hud/armor_half.png": arm_half,
    }


def build_pack(out_zip: str, desc: str):
    os.makedirs(os.path.dirname(out_zip), exist_ok=True)
    mcmeta = {
        "pack": {
            "description": desc,
            "min_format": 64,
            "max_format": 999,
        }
    }
    btn_meta = json.dumps({"gui": {"scaling": {"type": "nine_slice", "width": 200, "height": 20, "border": 6}}}, indent=2)
    slider_meta = json.dumps({"gui": {"scaling": {"type": "nine_slice", "width": 200, "height": 20, "border": 6}}}, indent=2)
    handle_meta = json.dumps({"gui": {"scaling": {"type": "nine_slice", "width": 8, "height": 20, "border": 3}}}, indent=2)
    tt_bg_meta = json.dumps({"gui": {"scaling": {"type": "nine_slice", "width": 100, "height": 100, "border": 12}}}, indent=2)
    tt_fr_meta = json.dumps({"gui": {"scaling": {"type": "nine_slice", "width": 100, "height": 100, "border": 12, "stretch_inner": True}}}, indent=2)
    pop_meta = json.dumps({"gui": {"scaling": {"type": "nine_slice", "width": 236, "height": 34, "border": 8}}}, indent=2)
    scr_meta = json.dumps({"gui": {"scaling": {"type": "nine_slice", "width": 6, "height": 32, "border": 2}}}, indent=2)

    base = "assets/minecraft/textures/gui/sprites"
    with zipfile.ZipFile(out_zip, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("pack.mcmeta", json.dumps(mcmeta, indent=2, ensure_ascii=False) + "\n")

        zf.writestr(f"{base}/hud/hotbar.png", build_hotbar())
        zf.writestr(f"{base}/hud/hotbar_selection.png", build_hotbar_selection())
        zf.writestr(f"{base}/hud/hotbar_offhand_left.png", build_offhand(True))
        zf.writestr(f"{base}/hud/hotbar_offhand_right.png", build_offhand(False))
        zf.writestr(f"{base}/hud/experience_bar_background.png", build_xp_bar(False))
        zf.writestr(f"{base}/hud/experience_bar_progress.png", build_xp_bar(True))

        for rel, data in build_hud_icons().items():
            zf.writestr(f"{base}/{rel}", data)

        for st in ("button", "button_highlighted", "button_disabled"):
            key = "normal" if st == "button" else st.replace("button_", "")
            zf.writestr(f"{base}/widget/{st}.png", build_button(key))
            zf.writestr(f"{base}/widget/{st}.png.mcmeta", btn_meta)

        zf.writestr(f"{base}/widget/slider.png", build_slider(False))
        zf.writestr(f"{base}/widget/slider.png.mcmeta", slider_meta)
        zf.writestr(f"{base}/widget/slider_highlighted.png", build_slider(True))
        zf.writestr(f"{base}/widget/slider_highlighted.png.mcmeta", slider_meta)
        zf.writestr(f"{base}/widget/slider_handle.png", build_slider_handle(False))
        zf.writestr(f"{base}/widget/slider_handle.png.mcmeta", handle_meta)
        zf.writestr(f"{base}/widget/slider_handle_highlighted.png", build_slider_handle(True))
        zf.writestr(f"{base}/widget/slider_handle_highlighted.png.mcmeta", handle_meta)
        zf.writestr(f"{base}/widget/scroller.png", build_scroller(True))
        zf.writestr(f"{base}/widget/scroller.png.mcmeta", scr_meta)
        zf.writestr(f"{base}/widget/scroller_background.png", build_scroller(False))
        zf.writestr(f"{base}/widget/scroller_background.png.mcmeta", scr_meta)

        zf.writestr(f"{base}/tooltip/background.png", build_tooltip_bg())
        zf.writestr(f"{base}/tooltip/background.png.mcmeta", tt_bg_meta)
        zf.writestr(f"{base}/tooltip/frame.png", build_tooltip_frame())
        zf.writestr(f"{base}/tooltip/frame.png.mcmeta", tt_fr_meta)

        zf.writestr(f"{base}/popup/background.png", build_popup_bg())
        zf.writestr(f"{base}/popup/background.png.mcmeta", pop_meta)

        zf.writestr("assets/minecraft/textures/gui/container/inventory.png", build_inventory_container())
        zf.writestr("assets/minecraft/textures/gui/container/crafting_table.png", build_crafting_table_container())

    print(f"Built {out_zip} ({os.path.getsize(out_zip)} bytes)")


def main():
    global CUR
    for tname, tcfg in THEMES.items():
        CUR = tcfg
        out_path = os.path.join(ROOT, "target", f"PokeBeasts_UI_{tname}.zip")
        build_pack(out_path, tcfg["desc"])
        if tname == "Cyber":
            build_pack(OUT_ZIP, tcfg["desc"])


if __name__ == "__main__":
    main()
