#!/usr/bin/env python3
"""Generate all PokeBeasts v2.0.0 assets, content JSONs, recipes, custom entities,
custom Healing Machine block, weapons, trainer armor sets, and crisp 16x16 pixel-art PNGs."""

import json
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MOD = "poke_beasts"


def write_text(rel: str, text: str) -> None:
    path = os.path.join(ROOT, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def write_json(rel: str, obj) -> None:
    write_text(rel, json.dumps(obj, indent=2, ensure_ascii=False) + "\n")


def write_png(rel: str, width: int, height: int, pixels) -> None:
    """Write an RGBA PNG from a list of height rows of width (r,g,b,a) tuples."""
    path = os.path.join(ROOT, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    raw = bytearray()
    for row in pixels:
        raw.append(0)
        for r, g, b, a in row:
            raw.extend((r & 255, g & 255, b & 255, a & 255))

    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )
    with open(path, "wb") as f:
        f.write(png)


def make_grid(rows, palette):
    out = []
    for line in rows:
        row = []
        for ch in line:
            row.append(palette.get(ch, (0, 0, 0, 0)))
        out.append(row)
    return out


def solid_tex(base, accent=None, pattern="noise", eye=None, mouth=None):
    """Create a rich 16x16 Minecraft-style shaded pixel texture."""
    r0, g0, b0 = base
    ar, ag, ab = accent if accent else (max(0, r0 - 30), max(0, g0 - 30), max(0, b0 - 30))
    grid = []
    for y in range(16):
        row = []
        for x in range(16):
            h = ((x * 37 + y * 73 + x * y * 13) % 19) - 9
            r, g, b = r0 + h, g0 + h, b0 + h
            if pattern == "spots":
                if ((x % 6) in (1, 2) and (y % 6) in (1, 2)) or ((x + 3) % 6 in (1, 2) and (y + 3) % 6 in (1, 2)):
                    r, g, b = ar + h // 2, ag + h // 2, ab + h // 2
            elif pattern == "stripes":
                if (x + (y // 2)) % 4 == 0:
                    r, g, b = ar, ag, ab
            elif pattern == "scales":
                if (x + y) % 3 == 0 or y % 4 == 0:
                    r, g, b = ar + h // 2, ag + h // 2, ab + h // 2
            elif pattern == "crystal":
                if (x - y) % 5 == 0:
                    r, g, b = min(255, ar + 35), min(255, ag + 35), min(255, ab + 35)
                elif (x + y) % 6 == 0:
                    r, g, b = max(0, r0 - 35), max(0, g0 - 35), max(0, b0 - 35)
            elif pattern == "magma":
                if (x * 3 + y * 5) % 11 in (0, 1):
                    r, g, b = ar, ag, ab
            elif pattern == "feathers":
                if y % 3 == 0 and (x + y) % 2 == 0:
                    r, g, b = ar, ag, ab
            elif pattern == "mane":
                if (x + y) % 2 == 0:
                    r, g, b = ar + h, ag + h, ab + h
            elif pattern == "belly":
                if y >= 10:
                    r, g, b = ar + h // 2, ag + h // 2, ab + h // 2
            elif pattern == "penguin":
                if 4 <= x <= 11 and y >= 4:
                    r, g, b = ar + h // 3, ag + h // 3, ab + h // 3
            row.append((max(0, min(255, r)), max(0, min(255, g)), max(0, min(255, b)), 255))
        grid.append(row)

    if eye:
        er, eg, eb = eye
        for (ex, ey) in ((3, 5), (4, 5), (3, 6), (4, 6), (11, 5), (12, 5), (11, 6), (12, 6)):
            grid[ey][ex] = (er, eg, eb, 255)
        # Bright glint
        grid[5][4] = (255, 255, 255, 255)
        grid[5][12] = (255, 255, 255, 255)
    if mouth:
        mr, mg, mb = mouth
        for x in range(5, 11):
            grid[10][x] = (mr, mg, mb, 255)
            grid[11][x] = (max(0, mr - 20), max(0, mg - 20), max(0, mb - 20), 255)
    return grid


def ball_icon(top_col, hi_col, band_col=(24, 28, 38), bot_col=(236, 240, 248), btn_col=(90, 235, 255)):
    pal = {
        ".": (0, 0, 0, 0),
        "K": (18, 20, 28, 255),
        "T": (*top_col, 255),
        "H": (*hi_col, 255),
        "B": (*band_col, 255),
        "W": (*bot_col, 255),
        "S": (192, 200, 214, 255),
        "C": (*btn_col, 255),
    }
    art = [
        ".....KKKKKK.....",
        "...KKTTTTTTKK...",
        "..KTTHTTTTTTTK..",
        ".KTTHHTTTTTTTTK.",
        ".KTTTTTTTTTTTTK.",
        "KTTTTTTTTTTTTTTK",
        "KBBBBBBKKBBBBBBK",
        "KBBBBBKCCKBBBBBK",
        "KBBBBBKCCKBBBBBK",
        "KBBBBBBKKBBBBBBK",
        "KWWWWWWWWWWWWWWK",
        ".KWWWWWWWWWWWWK.",
        ".KWWWWWWWWWWSSK.",
        "..KWWWWWWWWSSK..",
        "...KKWWWWSSKK...",
        ".....KKKKKK.....",
    ]
    return make_grid(art, pal)


def build_item_textures():
    # 4 Capture Balls
    write_png(f"assets/{MOD}/textures/item/capture_ball.png", 16, 16,
              ball_icon((225, 48, 60), (255, 128, 134), btn_col=(105, 240, 255)))
    write_png(f"assets/{MOD}/textures/item/great_ball.png", 16, 16,
              ball_icon((36, 120, 238), (118, 192, 255), btn_col=(255, 215, 70)))
    write_png(f"assets/{MOD}/textures/item/master_ball.png", 16, 16,
              ball_icon((142, 46, 218), (225, 128, 255), band_col=(36, 20, 56), btn_col=(255, 224, 96)))
    write_png(f"assets/{MOD}/textures/item/dark_ball.png", 16, 16,
              ball_icon((42, 32, 68), (110, 74, 178), band_col=(18, 12, 28), bot_col=(56, 48, 72), btn_col=(255, 68, 120)))

    # Mod icon = crisp Master Ball
    write_png("icon.png", 16, 16,
              ball_icon((142, 46, 218), (225, 128, 255), band_col=(36, 20, 56), btn_col=(255, 224, 96)))

    # Whistle
    write_png(f"assets/{MOD}/textures/item/beast_whistle.png", 16, 16, make_grid([
        "................",
        ".........KKKK...",
        "........KGGGGK..",
        ".......KGYYGGK..",
        "......KGGGGGKK..",
        "....KKGGGGGGK...",
        "...KGGCCGGGGK...",
        "..KGGCCCCGGK....",
        "..KGGCCCCGGK....",
        "..KGGGGGGGGK....",
        "...KGGGGGGK.....",
        "....KKKKKK......",
        "................",
        "................",
        "................",
        "................",
    ], {"K": (24, 20, 14, 255), "G": (240, 185, 42, 255), "Y": (255, 238, 130, 255), "C": (60, 235, 255, 255)}))

    # Beast Saddle
    write_png(f"assets/{MOD}/textures/item/beast_saddle.png", 16, 16, make_grid([
        "................",
        "................",
        "....KKKKKKKK....",
        "...KLLLLLLLLK...",
        "..KLLGGGGGGLLK..",
        "..KLGGGGGGGGLK..",
        ".KLLLLLLLLLLLLK.",
        ".KLLCCCCCCCCLLK.",
        ".KLLLLLLLLLLLLK.",
        "..KLLKKKKKKLLK..",
        "..KLLK....KLLK..",
        "..KGGK....KGGK..",
        "..KKKK....KKKK..",
        "................",
        "................",
        "................",
    ], {"K": (28, 18, 12, 255), "L": (150, 78, 38, 255), "G": (245, 198, 66, 255), "C": (56, 218, 245, 255)}))

    # XP Candy
    write_png(f"assets/{MOD}/textures/item/xp_candy.png", 16, 16, make_grid([
        "................",
        "..........KKK...",
        ".........KCCCK..",
        "........KCCCCK..",
        "......KKCCCCCCK.",
        ".....KCCWWCCCCK.",
        "....KCCWWCCCCK..",
        "...KCCCCCCCCK...",
        "..KCCCCCCCCK....",
        "..KCCCCGGCK.....",
        ".KCCKKCCCK......",
        ".KCCK.KKK.......",
        "..KK............",
        "................",
        "................",
        "................",
    ], {"K": (18, 34, 48, 255), "C": (64, 224, 255, 255), "W": (230, 255, 255, 255), "G": (92, 255, 168, 255)}))

    # Weapon 1: Alpha Blade (Espada Alfa)
    write_png(f"assets/{MOD}/textures/item/beast_blade.png", 16, 16, make_grid([
        ".............KKK",
        "............KCCK",
        "...........KCCWK",
        "..........KCCWCK",
        ".........KCCWCK.",
        "........KCCWCK..",
        ".......KCCWCK...",
        "......KCCWCK....",
        "..KK.KCCWCK.....",
        "..KGGKCCWK......",
        "...KGGCCK.......",
        "...KGGGK........",
        "..KRRGGGK.......",
        ".KRRK.KGGK......",
        "KGGK...KK.......",
        "KKK.............",
    ], {"K": (18, 16, 28, 255), "C": (72, 226, 255, 255), "W": (225, 252, 255, 255), "G": (248, 196, 52, 255), "R": (228, 56, 86, 255)}))

    # Weapon 2: Tamer Whip (Látigo de Domador — Falsotortazo)
    write_png(f"assets/{MOD}/textures/item/tamer_whip.png", 16, 16, make_grid([
        "................",
        ".....KKKKKK.....",
        "...KKLLLLLLKK...",
        "..KLLKKKKKKLLK..",
        "..KLLK....KLLK..",
        "..KGGK.....KLLK.",
        "...KK......KLLK.",
        "..........KLLK..",
        "........KKLLK...",
        ".......KLLKK....",
        "......KLLK......",
        ".....KGGK.......",
        "....KRRK........",
        "...KRRK.........",
        "..KGGK..........",
        "..KKK...........",
    ], {"K": (26, 18, 14, 255), "L": (184, 118, 56, 255), "G": (246, 204, 72, 255), "R": (214, 52, 66, 255)}))

    # Weapon 3: Astral Staff (Báculo Astral)
    write_png(f"assets/{MOD}/textures/item/astral_staff.png", 16, 16, make_grid([
        "..........KKKK..",
        ".........KPPPPK.",
        "........KPPWWPPK",
        "........KPWCCWPK",
        "........KPPCCPPK",
        ".........KGGGGK.",
        "........KGGPPK..",
        ".......KGGKK....",
        "......KDDK......",
        ".....KDDK.......",
        "....KDDK........",
        "...KDDK.........",
        "..KDDK..........",
        ".KGGK...........",
        "KGGK............",
        "KKK.............",
    ], {"K": (20, 14, 34, 255), "P": (176, 78, 255, 255), "C": (96, 240, 255, 255), "W": (248, 245, 255, 255), "G": (246, 200, 62, 255), "D": (64, 52, 92, 255)}))

    # Trainer Elite Armor Icons (Red/Blue/Gold modern Trainer style)
    write_png(f"assets/{MOD}/textures/item/trainer_cap.png", 16, 16, make_grid([
        "................",
        "................",
        "....KKKKKKKK....",
        "...KRRRRRRRRK...",
        "..KRRWWWWWWWRK..",
        "..KRRWWGGWWWRK..",
        ".KRRRRRRRRRRRRK.",
        ".KRRRRRRRRRRRRK.",
        ".KKKKKKKKKKKKKK.",
        ".KBBBBBBBBBBBBKK",
        "..KKKKKKKKKKKKKK",
        "................",
        "................",
        "................",
        "................",
        "................",
    ], {"K": (20, 20, 28, 255), "R": (226, 44, 58, 255), "W": (245, 248, 255, 255), "G": (250, 204, 54, 255), "B": (34, 42, 64, 255)}))

    write_png(f"assets/{MOD}/textures/item/trainer_jacket.png", 16, 16, make_grid([
        "................",
        "..KKKK....KKKK..",
        ".KBBBBK..KBBBBK.",
        ".KBBBBKKKKBBBBK.",
        "KBBBBBWWWWBBBBBK",
        "KBBBBBWRRWBBBBBK",
        "KBBKBBWGGWBBKBBK",
        "KBBKBBWWWWBBKBBK",
        ".KKKBBBBBBBBKKK.",
        "...KBBBBBBBBK...",
        "...KBBGGGGGBK...",
        "...KBBBBBBBBK...",
        "...KRRRRRRRRK...",
        "...KKKKKKKKKK...",
        "................",
        "................",
    ], {"K": (18, 22, 34, 255), "B": (38, 108, 228, 255), "W": (240, 246, 255, 255), "R": (226, 48, 62, 255), "G": (250, 206, 60, 255)}))

    write_png(f"assets/{MOD}/textures/item/trainer_pants.png", 16, 16, make_grid([
        "................",
        "...KKKKKKKKKK...",
        "...KGGGGGGGGK...",
        "...KDDDDDDDDK...",
        "...KDDKDDKDDK...",
        "...KDDDDDDDDK...",
        "...KDDDK.KDDK...",
        "...KDDK..KDDK...",
        "...KDDK..KDDK...",
        "...KCCK..KCCK...",
        "...KDDK..KDDK...",
        "...KDDK..KDDK...",
        "...KDDK..KDDK...",
        "...KKKK..KKKK...",
        "................",
        "................",
    ], {"K": (16, 18, 26, 255), "D": (42, 52, 74, 255), "G": (248, 198, 56, 255), "C": (62, 218, 255, 255)}))

    write_png(f"assets/{MOD}/textures/item/trainer_boots.png", 16, 16, make_grid([
        "................",
        "................",
        "................",
        "................",
        "..KKKK....KKKK..",
        "..KRRK....KRRK..",
        "..KGGK....KGGK..",
        "..KRRK....KRRK..",
        ".KRRRK....KRRRK.",
        ".KRRRK....KRRRK.",
        "KWWWWK....KWWWWK",
        "KKKKKK....KKKKKK",
        "................",
        "................",
        "................",
        "................",
    ], {"K": (20, 20, 28, 255), "R": (222, 48, 60, 255), "G": (250, 204, 58, 255), "W": (238, 244, 252, 255)}))

    # Alpha Champion Armor Icons (Obsidian + Gold + Neon Cyan)
    write_png(f"assets/{MOD}/textures/item/alpha_crown.png", 16, 16, make_grid([
        "................",
        "................",
        "..KK...KK...KK..",
        ".KGGK.KGGK.KGGK.",
        ".KGGKKGCCKKGGGK.",
        ".KGGGGCCCCGGGGK.",
        ".KGGGGGGGGGGGGK.",
        ".KDDGGCCCCGGDDK.",
        ".KDDDDDDDDDDDDK.",
        "..KKKKKKKKKKKK..",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
    ], {"K": (14, 14, 22, 255), "G": (252, 204, 54, 255), "C": (66, 240, 255, 255), "D": (42, 34, 68, 255)}))

    write_png(f"assets/{MOD}/textures/item/alpha_chestplate.png", 16, 16, make_grid([
        "................",
        ".KKKKK....KKKKK.",
        "KGGGGGK..KGGGGGK",
        "KGDDDGKKKKGDDDGK",
        "KGDDDDGDDGDDDDGK",
        "KDDKDDGCCGDDKDDK",
        "KDDKDDCCCCDDKDDK",
        ".KKKDDGCCGDDKKK.",
        "...KDDDDDDDDK...",
        "...KDDGGGGDDK...",
        "...KDDDDDDDDK...",
        "...KGGDDDDGGK...",
        "...KGGGGGGGGK...",
        "...KKKKKKKKKK...",
        "................",
        "................",
    ], {"K": (14, 14, 22, 255), "D": (42, 34, 68, 255), "G": (252, 204, 54, 255), "C": (66, 240, 255, 255)}))

    write_png(f"assets/{MOD}/textures/item/alpha_leggings.png", 16, 16, make_grid([
        "................",
        "...KKKKKKKKKK...",
        "...KGGGGGGGGK...",
        "...KDDCCCCDDK...",
        "...KDDDDDDDDK...",
        "...KDDG..GDDK...",
        "...KDDK..KDDK...",
        "...KCCK..KCCK...",
        "...KDDK..KDDK...",
        "...KDDK..KDDK...",
        "...KGGK..KGGK...",
        "...KDDK..KDDK...",
        "...KDDK..KDDK...",
        "...KKKK..KKKK...",
        "................",
        "................",
    ], {"K": (14, 14, 22, 255), "D": (42, 34, 68, 255), "G": (252, 204, 54, 255), "C": (66, 240, 255, 255)}))

    write_png(f"assets/{MOD}/textures/item/alpha_boots.png", 16, 16, make_grid([
        "................",
        "................",
        "................",
        "................",
        "..KKKK....KKKK..",
        "..KGGK....KGGK..",
        "..KCCK....KCCK..",
        "..KDDK....KDDK..",
        ".KDDDK....KDDDK.",
        ".KGGDK....KGGDK.",
        "KDDDDK....KDDDDK",
        "KKKKKK....KKKKKK",
        "................",
        "................",
        "................",
        "................",
    ], {"K": (14, 14, 22, 255), "D": (42, 34, 68, 255), "G": (252, 204, 54, 255), "C": (66, 240, 255, 255)}))

    # Recipe Book (Gold-bound Smash/PokeTech Crafting Encyclopedia!)
    write_png(f"assets/{MOD}/textures/item/recipe_book.png", 16, 16, make_grid([
        "................",
        "...KKKKKKKKKK...",
        "..KGGGGGGGGGGK..",
        "..KGRRRRRRRRGK..",
        "..KGRCCCCCCRGK..",
        "..KGRCWWWWCRGK..",
        "..KGRCWWWWCRGK..",
        "..KGRCCCCCCRGK..",
        "..KGRRRRRRRRGK..",
        "..KGRRGGGGRRGK..",
        "..KGRRRRRRRRGK..",
        "..KGGGGGGGGGGK..",
        "..KWWWWWWWWWWK..",
        "...KKKKKKKKKK...",
        "................",
        "................",
    ], {
        "K": (16, 18, 28, 255),
        "G": (250, 204, 48, 255),
        "R": (208, 38, 56, 255),
        "C": (56, 208, 255, 255),
        "W": (244, 246, 252, 255),
    }))


def write_rgba_buf(rel, w, h, buf):
    rows = [
        [tuple(buf[(y * w + x) * 4:(y * w + x) * 4 + 4]) for x in range(w)]
        for y in range(h)
    ]
    write_png(rel, w, h, rows)


def build_smash_gui_textures():
    """Generate crisp Smash Bros Ultimate themed metallic/carbon PNG textures for DrawContext::sprite."""
    # 1) smash_bg.png (256x144) — Carbon-weave obsidian arena with diagonal Smash emblem light beam!
    w, h = 256, 144
    buf = bytearray(w * h * 4)
    for y in range(h):
        for x in range(w):
            # Subtle vertical metallic gradient
            gy = y / (h - 1)
            r = int(12 + gy * 10)
            g = int(16 + gy * 12)
            b = int(28 + gy * 20)
            # Diagonal carbon-fiber weave pattern
            if ((x + y) % 6 == 0) or ((x - y) % 12 == 0):
                r += 5
                g += 7
                b += 11
            # Subtle Smash cross light flare behind left/center
            dx = abs(x - 68)
            dy = abs(y - 84)
            if dx < 14:
                boost = int((14 - dx) * 1.1)
                r = min(255, r + boost)
                g = min(255, g + boost + 3)
                b = min(255, b + boost + 8)
            if dy < 8:
                boost = int((8 - dy) * 1.4)
                r = min(255, r + boost)
                g = min(255, g + boost + 4)
                b = min(255, b + boost + 10)
            # Crisp metallic top/bottom rails & border
            if y < 3 or y >= h - 3 or x < 2 or x >= w - 2:
                r, g, b = 46, 74, 118
            if y == 0 or y == h - 1:
                r, g, b = 88, 178, 245
            idx = (y * w + x) * 4
            buf[idx:idx + 4] = bytes((r, g, b, 244))
    write_rgba_buf(f"assets/{MOD}/textures/gui/smash_bg.png", w, h, buf)

    # 2) card_metal.png (128x64) — Brushed titanium fighter card plate with diagonal energy sheen
    w, h = 128, 64
    buf = bytearray(w * h * 4)
    for y in range(h):
        for x in range(w):
            gy = y / (h - 1)
            r = int(22 + (1.0 - gy) * 16)
            g = int(30 + (1.0 - gy) * 20)
            b = int(48 + (1.0 - gy) * 28)
            # Brushed horizontal metal grain + diagonal glossy sheen band
            if y % 3 == 0:
                r += 4; g += 5; b += 7
            diag = abs((x - y * 1.6) - 24.0)
            if diag < 10.0:
                glow = int((10.0 - diag) * 2.2)
                r = min(255, r + glow)
                g = min(255, g + glow + 3)
                b = min(255, b + glow + 7)
            if x == 0 or x == w - 1 or y == 0 or y == h - 1:
                r, g, b = 74, 108, 158
            idx = (y * w + x) * 4
            buf[idx:idx + 4] = bytes((r, g, b, 236))
    write_rgba_buf(f"assets/{MOD}/textures/gui/card_metal.png", w, h, buf)

    # 3) heal_bg.png (256x144) — Pokémon Center biotech healing bay glass & glowing circuit grid
    w, h = 256, 144
    buf = bytearray(w * h * 4)
    for y in range(h):
        for x in range(w):
            r, g, b = 10, 22, 34
            if x % 16 == 0 or y % 16 == 0:
                r, g, b = 18, 44, 64
            # Soft emerald-cyan center halo
            dist = ((x - 128) ** 2 + (y - 72) ** 2) ** 0.5
            if dist < 96:
                f = (96.0 - dist) / 96.0
                g = min(255, g + int(f * 36))
                b = min(255, b + int(f * 42))
            if y < 3 or y >= h - 3 or x < 2 or x >= w - 2:
                r, g, b = 62, 212, 168
            idx = (y * w + x) * 4
            buf[idx:idx + 4] = bytes((r, g, b, 246))
    write_rgba_buf(f"assets/{MOD}/textures/gui/heal_bg.png", w, h, buf)

    # 4) craft_grid.png (96x96) — Recessed metallic 3x3 crafting table texture
    w, h = 96, 96
    buf = bytearray(w * h * 4)
    for y in range(h):
        for x in range(w):
            r, g, b = 18, 24, 38
            cx, cy = x % 32, y % 32
            if 3 <= cx <= 28 and 3 <= cy <= 28:
                r, g, b = 11, 15, 25
                if cx == 3 or cy == 3:
                    r, g, b = 6, 8, 15
                elif cx == 28 or cy == 28:
                    r, g, b = 52, 74, 112
            if x == 0 or y == 0 or x == w - 1 or y == h - 1:
                r, g, b = 250, 204, 48
            idx = (y * w + x) * 4
            buf[idx:idx + 4] = bytes((r, g, b, 245))
    write_rgba_buf(f"assets/{MOD}/textures/gui/craft_grid.png", w, h, buf)

    # 5) hud_plate.png (160x48) — Smash Ultimate dark metallic HUD combat plate
    w, h = 160, 48
    buf = bytearray(w * h * 4)
    for y in range(h):
        for x in range(w):
            r, g, b, a = 14, 20, 34, 232
            # Angled Smash cut on top-right & bottom-left corners!
            if x + (h - 1 - y) * 0.35 > w - 2 or x < y * 0.25:
                a = 0
            else:
                if (x + y) % 5 == 0:
                    r += 5; g += 7; b += 11
                if y <= 1 or y >= h - 2:
                    r, g, b = 56, 189, 248
            idx = (y * w + x) * 4
            buf[idx:idx + 4] = bytes((r, g, b, a))
    write_rgba_buf(f"assets/{MOD}/textures/gui/hud_plate.png", w, h, buf)


def build_healing_machine_block():
    # Crisp PokéCenter-style Healing Machine block textures
    top = make_grid([
        "SSSSSSSSSSSSSSSS",
        "SBBBBBBBBBBBBBBS",
        "SBWWKKWWWWKKWWBS",
        "SBWKRRKWWKRRKWBS",
        "SBWKRWKWWKRWKWBS",
        "SBWWKKWWWWKKWWBS",
        "SBWWWWCCCCWWWWBS",
        "SBWWWCCCCCCWWWBS",
        "SBWWWCCCCCCWWWBS",
        "SBWWWWCCCCWWWWBS",
        "SBWWKKWWWWKKWWBS",
        "SBWKRRKWWKRRKWBS",
        "SBWKRWKWWKRWKWBS",
        "SBWWKKWWWWKKWWBS",
        "SBBBBBBBBBBBBBBS",
        "SSSSSSSSSSSSSSSS",
    ], {"S": (205, 214, 228, 255), "B": (32, 38, 54, 255), "W": (244, 248, 255, 255), "K": (20, 24, 34, 255), "R": (235, 52, 70, 255), "C": (66, 236, 255, 255)})

    front = make_grid([
        "SSSSSSSSSSSSSSSS",
        "SRRRRRRRRRRRRRRS",
        "SBBBBBBBBBBBBBBS",
        "SBCCCCCCCCCCCCBS",
        "SBCWWWWCCWWWWCBS",
        "SBCWWCCWWCCWWCBS",
        "SBCCCGGCCGGCCCBS",
        "SBCCCCCCCCCCCCBS",
        "SBBBBBBBBBBBBBBS",
        "SWWWWWWWWWWWWWWS",
        "SWWWRRWWWWGGWWWS",
        "SWWWRRWWWWGGWWWS",
        "SWWWWWWWWWWWWWWS",
        "SBBBBBBBBBBBBBBS",
        "SDDDDDDDDDDDDDDS",
        "SSSSSSSSSSSSSSSS",
    ], {"S": (195, 204, 220, 255), "R": (228, 48, 66, 255), "B": (24, 30, 46, 255), "C": (42, 212, 248, 255), "W": (244, 248, 255, 255), "G": (72, 242, 148, 255), "D": (46, 54, 74, 255)})

    side = make_grid([
        "SSSSSSSSSSSSSSSS",
        "SRRRRRRRRRRRRRRS",
        "SBBBBBBBBBBBBBBS",
        "SWWWWWWWWWWWWWWS",
        "SWWWWWWWWWWWWWWS",
        "SWWCCCCCCCCCCWWS",
        "SWWCCCCCCCCCCWWS",
        "SWWWWWWWWWWWWWWS",
        "SWWWWWWWWWWWWWWS",
        "SWWWWWWWWWWWWWWS",
        "SWWWWWWWWWWWWWWS",
        "SWWWWWWWWWWWWWWS",
        "SBBBBBBBBBBBBBBS",
        "SDDDDDDDDDDDDDDS",
        "SDDDDDDDDDDDDDDS",
        "SSSSSSSSSSSSSSSS",
    ], {"S": (195, 204, 220, 255), "R": (228, 48, 66, 255), "B": (24, 30, 46, 255), "C": (42, 212, 248, 255), "W": (236, 242, 250, 255), "D": (46, 54, 74, 255)})

    write_png(f"assets/{MOD}/textures/block/healing_machine_top.png", 16, 16, top)
    write_png(f"assets/{MOD}/textures/block/healing_machine_front.png", 16, 16, front)
    write_png(f"assets/{MOD}/textures/block/healing_machine_side.png", 16, 16, side)

    # Horizon block declaration
    write_json(f"data/{MOD}/horizon/block/healing_machine.json", {
        "template": "minecraft:iron_block",
        "properties": {
            "hardness": 3.0,
            "explosion_resistance": 8.0,
            "light": 7,
            "sounds": "minecraft:iron_block",
            "requires_tool": False,
        },
        "item": True,
    })

    write_json(f"assets/{MOD}/blockstates/healing_machine.json", {
        "variants": {"": {"model": f"{MOD}:block/healing_machine"}}
    })
    write_json(f"assets/{MOD}/models/block/healing_machine.json", {
        "parent": "minecraft:block/cube",
        "textures": {
            "particle": f"{MOD}:block/healing_machine_side",
            "up": f"{MOD}:block/healing_machine_top",
            "down": f"{MOD}:block/healing_machine_side",
            "north": f"{MOD}:block/healing_machine_front",
            "south": f"{MOD}:block/healing_machine_front",
            "east": f"{MOD}:block/healing_machine_side",
            "west": f"{MOD}:block/healing_machine_side",
        },
    })
    write_json(f"assets/{MOD}/models/item/healing_machine.json", {
        "parent": f"{MOD}:block/healing_machine"
    })
    write_json(f"assets/{MOD}/items/healing_machine.json", {
        "model": {"type": "minecraft:model", "model": f"{MOD}:item/healing_machine"}
    })
    # Loot table so breaking drops itself!
    write_json(f"data/{MOD}/loot_table/blocks/healing_machine.json", {
        "type": "minecraft:block",
        "pools": [{
            "rolls": 1,
            "entries": [{"type": "minecraft:item", "name": f"{MOD}:healing_machine"}],
        }],
    })


def build_mob_textures():
    """Generate crisp 16x16 textures in textures/block/mob_*.png so CubeFace resolves them natively."""
    specs = {
        # 10 New Animals
        "mob_giraffe_fur": ((236, 192, 86), (138, 80, 32), "spots", None, None),
        "mob_giraffe_face": ((238, 198, 96), (138, 80, 32), "noise", (24, 18, 14), (168, 118, 72)),
        "mob_bear_fur": ((110, 68, 38), (74, 44, 22), "noise", None, None),
        "mob_bear_face": ((118, 76, 44), (74, 44, 22), "noise", (20, 14, 10), (186, 148, 112)),
        "mob_lion_fur": ((228, 174, 72), (186, 128, 44), "noise", None, None),
        "mob_lion_mane": ((132, 66, 22), (96, 44, 14), "mane", None, None),
        "mob_lion_face": ((232, 180, 82), (180, 122, 40), "noise", (218, 142, 22), (76, 38, 22)),
        "mob_tiger_fur": ((242, 134, 34), (24, 20, 18), "stripes", None, None),
        "mob_tiger_face": ((244, 144, 46), (24, 20, 18), "noise", (92, 228, 96), (240, 232, 222)),
        "mob_croc_scales": ((54, 112, 54), (34, 76, 36), "scales", None, None),
        "mob_croc_face": ((60, 120, 58), (34, 76, 36), "scales", (244, 212, 42), (226, 230, 218)),
        "mob_shark_skin": ((104, 124, 148), (222, 232, 242), "belly", None, None),
        "mob_shark_face": ((108, 128, 152), (222, 232, 242), "belly", (16, 18, 24), (242, 244, 248)),
        "mob_eagle_feathers": ((96, 62, 34), (62, 38, 20), "feathers", None, None),
        "mob_eagle_face": ((244, 244, 246), (210, 210, 216), "noise", (242, 188, 32), (246, 196, 44)),
        "mob_capy_fur": ((156, 110, 68), (118, 78, 44), "noise", None, None),
        "mob_capy_face": ((162, 116, 74), (118, 78, 44), "noise", (22, 18, 16), (92, 62, 40)),
        "mob_elephant_skin": ((132, 136, 144), (104, 108, 116), "noise", None, None),
        "mob_elephant_face": ((138, 142, 150), (104, 108, 116), "noise", (24, 24, 30), (240, 236, 222)),
        "mob_penguin_body": ((28, 34, 48), (242, 246, 252), "penguin", None, None),
        "mob_penguin_face": ((28, 34, 48), (242, 246, 252), "noise", (250, 250, 255), (246, 156, 36)),
        # 5 More New Animals (Gorilla, Rhino, Orca, Arctic Fox, Phoenix)
        "mob_gorilla_fur": ((34, 34, 40), (54, 54, 64), "noise", None, None),
        "mob_gorilla_silver": ((166, 174, 186), (126, 134, 146), "noise", None, None),
        "mob_gorilla_face": ((46, 44, 50), (80, 74, 82), "noise", (245, 210, 62), (24, 22, 26)),
        "mob_rhino_hide": ((108, 114, 124), (78, 84, 94), "scales", None, None),
        "mob_rhino_face": ((114, 120, 130), (84, 90, 100), "scales", (24, 24, 28), (64, 68, 76)),
        "mob_orca_skin": ((18, 22, 32), (242, 246, 252), "belly", None, None),
        "mob_orca_face": ((18, 22, 32), (242, 246, 252), "belly", (246, 248, 255), (240, 244, 250)),
        "mob_arctic_fox_fur": ((238, 246, 255), (194, 222, 245), "noise", None, None),
        "mob_arctic_fox_face": ((244, 250, 255), (186, 218, 246), "noise", (42, 168, 248), (26, 32, 46)),
        "mob_phoenix_feathers": ((236, 72, 24), (255, 212, 48), "feathers", None, None),
        "mob_phoenix_face": ((248, 92, 28), (255, 224, 66), "feathers", (255, 246, 120), (255, 198, 42)),
        # 5 New Custom Monsters (+ Crystal Dragon!)
        "mob_shadow_body": ((32, 22, 54), (96, 42, 178), "crystal", None, None),
        "mob_shadow_face": ((26, 18, 46), (140, 56, 245), "noise", (212, 86, 255), (120, 42, 210)),
        "mob_magma_scales": ((68, 24, 20), (255, 118, 24), "magma", None, None),
        "mob_magma_face": ((78, 26, 22), (255, 148, 32), "magma", (255, 224, 62), (255, 96, 20)),
        "mob_frost_crystal": ((118, 204, 248), (192, 242, 255), "crystal", None, None),
        "mob_frost_face": ((98, 188, 240), (210, 248, 255), "crystal", (220, 255, 255), (56, 136, 206)),
        "mob_storm_feathers": ((52, 68, 116), (250, 218, 66), "feathers", None, None),
        "mob_storm_face": ((64, 82, 136), (250, 218, 66), "noise", (255, 238, 74), (245, 198, 42)),
        "mob_crystal_scales": ((124, 96, 234), (118, 238, 255), "crystal", None, None),
        "mob_crystal_face": ((142, 108, 248), (148, 246, 255), "crystal", (172, 255, 255), (216, 168, 255)),
        # Accent textures (ivory tusk, gold beak, crimson claw)
        "mob_ivory": ((244, 238, 220), (218, 210, 188), "noise", None, None),
    }
    for name, (base, accent, pat, eye, mouth) in specs.items():
        write_png(f"assets/{MOD}/textures/block/{name}.png", 16, 16, solid_tex(base, accent, pat, eye, mouth))


def build_items_and_recipes():
    # Item definitions in data/poke_beasts/horizon/item/*.json
    items = {
        "capture_ball": {"template": "minecraft:paper", "max_stack_size": 16, "rarity": "uncommon"},
        "great_ball": {"template": "minecraft:paper", "max_stack_size": 16, "rarity": "rare"},
        "master_ball": {"template": "minecraft:paper", "max_stack_size": 16, "rarity": "epic"},
        "dark_ball": {"template": "minecraft:paper", "max_stack_size": 16, "rarity": "rare"},
        "beast_whistle": {"template": "minecraft:paper", "max_stack_size": 1, "rarity": "rare"},
        "recipe_book": {"template": "minecraft:book", "max_stack_size": 1, "rarity": "uncommon"},
        "beast_saddle": {"template": "minecraft:saddle", "max_stack_size": 1, "rarity": "rare"},
        "xp_candy": {"template": "minecraft:amethyst_shard", "max_stack_size": 64, "rarity": "uncommon"},
        # 3 Weapons
        "beast_blade": {
            "template": "minecraft:diamond_sword",
            "max_stack_size": 1,
            "rarity": "epic",
            "components": {"minecraft:max_damage": 2200},
        },
        "tamer_whip": {
            "template": "minecraft:wooden_sword",
            "max_stack_size": 1,
            "rarity": "rare",
            "components": {"minecraft:max_damage": 650},
        },
        "astral_staff": {
            "template": "minecraft:blaze_rod",
            "max_stack_size": 1,
            "rarity": "epic",
        },
        # Trainer Elite Clothing Set (leather armor templates -> light trainer gear + beast buffs!)
        "trainer_cap": {
            "template": "minecraft:leather_helmet",
            "max_stack_size": 1,
            "rarity": "uncommon",
            "components": {"minecraft:max_damage": 380},
        },
        "trainer_jacket": {
            "template": "minecraft:leather_chestplate",
            "max_stack_size": 1,
            "rarity": "uncommon",
            "components": {"minecraft:max_damage": 480},
        },
        "trainer_pants": {
            "template": "minecraft:leather_leggings",
            "max_stack_size": 1,
            "rarity": "uncommon",
            "components": {"minecraft:max_damage": 440},
        },
        "trainer_boots": {
            "template": "minecraft:leather_boots",
            "max_stack_size": 1,
            "rarity": "uncommon",
            "components": {"minecraft:max_damage": 360},
        },
        # Alpha Champion Armor Set (diamond/netherite armor templates -> endgame defense + huge beast buffs!)
        "alpha_crown": {
            "template": "minecraft:diamond_helmet",
            "max_stack_size": 1,
            "rarity": "epic",
            "components": {"minecraft:max_damage": 650},
        },
        "alpha_chestplate": {
            "template": "minecraft:netherite_chestplate",
            "max_stack_size": 1,
            "rarity": "epic",
            "components": {"minecraft:max_damage": 900},
        },
        "alpha_leggings": {
            "template": "minecraft:netherite_leggings",
            "max_stack_size": 1,
            "rarity": "epic",
            "components": {"minecraft:max_damage": 840},
        },
        "alpha_boots": {
            "template": "minecraft:diamond_boots",
            "max_stack_size": 1,
            "rarity": "epic",
            "components": {"minecraft:max_damage": 620},
        },
    }

    handheld = {"beast_blade", "tamer_whip", "astral_staff"}
    for item_id, spec in items.items():
        write_json(f"data/{MOD}/horizon/item/{item_id}.json", spec)
        parent = "minecraft:item/handheld" if item_id in handheld else "minecraft:item/generated"
        write_json(f"assets/{MOD}/models/item/{item_id}.json", {
            "parent": parent,
            "textures": {"layer0": f"{MOD}:item/{item_id}"},
        })
        write_json(f"assets/{MOD}/items/{item_id}.json", {
            "model": {"type": "minecraft:model", "model": f"{MOD}:item/{item_id}"},
        })

    # Creative tab with ALL PokeBeasts items + Healing Machine!
    write_json(f"data/{MOD}/horizon/creative_tab/poke_beasts.json", {
        "title": "itemGroup.poke_beasts.poke_beasts",
        "icon": f"{MOD}:master_ball",
        "items": [
            f"{MOD}:capture_ball",
            f"{MOD}:great_ball",
            f"{MOD}:dark_ball",
            f"{MOD}:master_ball",
            f"{MOD}:beast_whistle",
            f"{MOD}:recipe_book",
            f"{MOD}:beast_saddle",
            f"{MOD}:xp_candy",
            f"{MOD}:healing_machine",
            f"{MOD}:beast_blade",
            f"{MOD}:tamer_whip",
            f"{MOD}:astral_staff",
            f"{MOD}:trainer_cap",
            f"{MOD}:trainer_jacket",
            f"{MOD}:trainer_pants",
            f"{MOD}:trainer_boots",
            f"{MOD}:alpha_crown",
            f"{MOD}:alpha_chestplate",
            f"{MOD}:alpha_leggings",
            f"{MOD}:alpha_boots",
        ],
    })

    # Recipes
    recipes = {
        "capture_ball": ([" R ", "IAI", " I "], {"R": "minecraft:red_dye", "I": "minecraft:iron_ingot", "A": "minecraft:redstone"}, f"{MOD}:capture_ball", 4),
        "great_ball": ([" L ", "GBG", " G "], {"L": "minecraft:lapis_lazuli", "G": "minecraft:gold_ingot", "B": f"{MOD}:capture_ball"}, f"{MOD}:great_ball", 2),
        "dark_ball": ([" O ", "EBE", " O "], {"O": "minecraft:obsidian", "E": "minecraft:ender_pearl", "B": f"{MOD}:great_ball"}, f"{MOD}:dark_ball", 2),
        "master_ball": ([" D ", "ABA", " D "], {"D": "minecraft:diamond", "A": "minecraft:amethyst_shard", "B": f"{MOD}:great_ball"}, f"{MOD}:master_ball", 2),
        "beast_whistle": ([" G ", "GAG", " S "], {"G": "minecraft:gold_ingot", "A": "minecraft:amethyst_shard", "S": "minecraft:string"}, f"{MOD}:beast_whistle", 1),
        "recipe_book": ([" R ", "PBP", " P "], {"R": "minecraft:redstone", "P": "minecraft:paper", "B": "minecraft:book"}, f"{MOD}:recipe_book", 1),
        "beast_saddle": (["LLL", "GAG", "I I"], {"L": "minecraft:leather", "G": "minecraft:gold_ingot", "A": "minecraft:amethyst_shard", "I": "minecraft:iron_ingot"}, f"{MOD}:beast_saddle", 1),
        "xp_candy": ([" S ", "SLS", " S "], {"S": "minecraft:sugar", "L": "minecraft:lapis_lazuli"}, f"{MOD}:xp_candy", 4),
        "healing_machine": (["IGI", "RDR", "III"], {"I": "minecraft:iron_ingot", "G": "minecraft:glass", "R": "minecraft:redstone_block", "D": "minecraft:diamond"}, f"{MOD}:healing_machine", 1),
        "beast_blade": ([" A ", " D ", " G "], {"A": "minecraft:amethyst_shard", "D": "minecraft:diamond", "G": "minecraft:gold_ingot"}, f"{MOD}:beast_blade", 1),
        "tamer_whip": (["  S", " LS", "L  "], {"S": "minecraft:string", "L": "minecraft:leather"}, f"{MOD}:tamer_whip", 1),
        "astral_staff": ([" AA", " BA", "B  "], {"A": "minecraft:amethyst_shard", "B": "minecraft:blaze_rod"}, f"{MOD}:astral_staff", 1),
        "trainer_cap": (["RRR", "L L"], {"R": "minecraft:red_wool", "L": "minecraft:leather"}, f"{MOD}:trainer_cap", 1),
        "trainer_jacket": (["B B", "LLL", "LGL"], {"B": "minecraft:blue_wool", "L": "minecraft:leather", "G": "minecraft:gold_ingot"}, f"{MOD}:trainer_jacket", 1),
        "trainer_pants": (["LLL", "L L", "I I"], {"L": "minecraft:leather", "I": "minecraft:iron_ingot"}, f"{MOD}:trainer_pants", 1),
        "trainer_boots": (["R R", "L L"], {"R": "minecraft:red_wool", "L": "minecraft:leather"}, f"{MOD}:trainer_boots", 1),
        "alpha_crown": (["GAG", "DDD"], {"G": "minecraft:gold_ingot", "A": "minecraft:amethyst_shard", "D": "minecraft:diamond"}, f"{MOD}:alpha_crown", 1),
        "alpha_chestplate": (["D D", "DAD", "GDG"], {"D": "minecraft:diamond", "A": "minecraft:amethyst_shard", "G": "minecraft:gold_ingot"}, f"{MOD}:alpha_chestplate", 1),
        "alpha_leggings": (["DDD", "G G", "D D"], {"D": "minecraft:diamond", "G": "minecraft:gold_ingot"}, f"{MOD}:alpha_leggings", 1),
        "alpha_boots": (["G G", "D D"], {"G": "minecraft:gold_ingot", "D": "minecraft:diamond"}, f"{MOD}:alpha_boots", 1),
    }
    for rname, (pattern, key, res_id, count) in recipes.items():
        write_json(f"data/{MOD}/recipe/{rname}.json", {
            "type": "minecraft:crafting_shaped",
            "pattern": pattern,
            "key": key,
            "result": {"id": res_id, "count": count},
        })


def build_entity_types():
    # 4 Throwable Capture Ball projectiles (snowball template -> real 3D arc & projectile_impact!)
    for ball in ("capture_ball", "great_ball", "master_ball", "dark_ball"):
        write_json(f"data/{MOD}/horizon/entity_type/thrown_{ball}.json", {
            "template": "minecraft:snowball",
            "item": f"{MOD}:{ball}",
            "damage": 0.0,
        })

    # 15 Brand-New 3D Custom Animals + 5 Brand-New 3D Custom Monsters!
    # Every single creature uses its own custom synthesized poke_beasts:mob.<id>.* sound events!
    living = {
        # 15 New Animals
        "giraffe":      ("minecraft:wolf",   38.0, 0.34, 0.75, [0.0, 2.05, 0.0]),
        "forest_bear":  ("minecraft:wolf",   46.0, 0.28, 0.85, [0.0, 1.35, 0.0]),
        "lion":         ("minecraft:wolf",   36.0, 0.36, 0.70, [0.0, 1.15, 0.0]),
        "tiger":        ("minecraft:wolf",   34.0, 0.38, 0.70, [0.0, 1.10, 0.0]),
        "crocodile":    ("minecraft:wolf",   40.0, 0.28, 0.85, [0.0, 0.82, 0.0]),
        "shark":        ("minecraft:wolf",   42.0, 0.34, 0.85, [0.0, 0.95, 0.0]),
        "eagle":        ("minecraft:parrot", 26.0, 0.34, 0.55, [0.0, 0.95, 0.0]),
        "capybara":     ("minecraft:wolf",   30.0, 0.27, 0.60, [0.0, 0.90, 0.0]),
        "elephant":     ("minecraft:wolf",   64.0, 0.26, 1.20, [0.0, 2.15, 0.0]),
        "penguin":      ("minecraft:wolf",   24.0, 0.30, 0.45, [0.0, 0.92, 0.0]),
        "gorilla":      ("minecraft:wolf",   52.0, 0.31, 0.85, [0.0, 1.48, 0.0]),
        "rhino":        ("minecraft:wolf",   58.0, 0.35, 1.00, [0.0, 1.62, 0.0]),
        "orca":         ("minecraft:wolf",   50.0, 0.36, 1.05, [0.0, 1.12, 0.0]),
        "arctic_fox":   ("minecraft:wolf",   26.0, 0.39, 0.50, [0.0, 0.88, 0.0]),
        "phoenix":      ("minecraft:parrot", 48.0, 0.38, 0.75, [0.0, 1.15, 0.0]),
        # 5 New Custom Monsters
        "shadow_stalker": ("minecraft:zombie", 46.0, 0.33, 0.65, [0.0, 2.05, 0.0]),
        "magma_drake":    ("minecraft:zombie", 56.0, 0.32, 0.95, [0.0, 1.55, 0.0]),
        "frost_golem":    ("minecraft:zombie", 68.0, 0.24, 1.05, [0.0, 2.20, 0.0]),
        "storm_griffin":  ("minecraft:zombie", 52.0, 0.35, 0.90, [0.0, 1.55, 0.0]),
        "crystal_dragon": ("minecraft:zombie", 74.0, 0.34, 1.15, [0.0, 1.72, 0.0]),
    }

    for eid, (tpl, hp, spd, shadow, seat) in living.items():
        write_json(f"data/{MOD}/horizon/entity_type/{eid}.json", {
            "template": tpl,
            "shadow_radius": shadow,
            "attributes": {
                "minecraft:max_health": hp,
                "minecraft:movement_speed": spd,
            },
            "passenger_attachments": seat,
            "sounds": {
                "ambient": f"{MOD}:mob.{eid}.ambient",
                "hurt": f"{MOD}:mob.{eid}.hurt",
                "death": f"{MOD}:mob.{eid}.death",
            },
        })


def build_lang():
    es = {
        f"itemGroup.{MOD}.{MOD}": "PokeBeasts",
        f"item.{MOD}.capture_ball": "Esfera de Captura",
        f"item.{MOD}.great_ball": "Super Esfera",
        f"item.{MOD}.master_ball": "Master Esfera",
        f"item.{MOD}.dark_ball": "Esfera Oscura",
        f"item.{MOD}.beast_whistle": "Silbato de Bestias",
        f"item.{MOD}.recipe_book": "Libro de Recetas PokeBeasts",
        f"item.{MOD}.beast_saddle": "Montura de Bestias",
        f"item.{MOD}.xp_candy": "Caramelo de XP",
        f"block.{MOD}.healing_machine": "Máquina de Curación",
        f"item.{MOD}.healing_machine": "Máquina de Curación",
        f"item.{MOD}.beast_blade": "Espada Alfa",
        f"item.{MOD}.tamer_whip": "Látigo de Domador",
        f"item.{MOD}.astral_staff": "Báculo Astral",
        f"item.{MOD}.trainer_cap": "Gorra de Entrenador",
        f"item.{MOD}.trainer_jacket": "Chaqueta de Entrenador",
        f"item.{MOD}.trainer_pants": "Pantalones de Entrenador",
        f"item.{MOD}.trainer_boots": "Botas de Entrenador",
        f"item.{MOD}.alpha_crown": "Corona Alfa",
        f"item.{MOD}.alpha_chestplate": "Peto de Campeón Alfa",
        f"item.{MOD}.alpha_leggings": "Grebas de Campeón Alfa",
        f"item.{MOD}.alpha_boots": "Botas de Campeón Alfa",
        f"entity.{MOD}.giraffe": "Jirafa",
        f"entity.{MOD}.forest_bear": "Oso de Bosque",
        f"entity.{MOD}.lion": "León",
        f"entity.{MOD}.tiger": "Tigre",
        f"entity.{MOD}.crocodile": "Cocodrilo",
        f"entity.{MOD}.shark": "Tiburón",
        f"entity.{MOD}.eagle": "Águila Real",
        f"entity.{MOD}.capybara": "Capibara",
        f"entity.{MOD}.elephant": "Elefante",
        f"entity.{MOD}.penguin": "Pingüino",
        f"entity.{MOD}.gorilla": "Gorila",
        f"entity.{MOD}.rhino": "Rinoceronte",
        f"entity.{MOD}.orca": "Orca",
        f"entity.{MOD}.arctic_fox": "Zorro Ártico",
        f"entity.{MOD}.phoenix": "Fénix",
        f"entity.{MOD}.shadow_stalker": "Acechador Sombrío",
        f"entity.{MOD}.magma_drake": "Draco de Magma",
        f"entity.{MOD}.frost_golem": "Coloso Helado",
        f"entity.{MOD}.storm_griffin": "Grifo de Tormenta",
        f"entity.{MOD}.crystal_dragon": "Dragón de Cristal",
        f"entity.{MOD}.thrown_capture_ball": "Esfera de Captura",
        f"entity.{MOD}.thrown_great_ball": "Super Esfera",
        f"entity.{MOD}.thrown_master_ball": "Master Esfera",
        f"entity.{MOD}.thrown_dark_ball": "Esfera Oscura",
        "key.categories.poke_beasts": "PokeBeasts",
        f"key.{MOD}.open_ui": "Abrir Menú PokeTech",
        f"key.{MOD}.toggle_beast": "Sacar / Guardar Compañero",
        f"key.{MOD}.attack_cmd": "Ordenar ¡Atacar!",
        f"key.{MOD}.special_ability": "Habilidad Especial",
        f"key.{MOD}.mount_beast": "Montar / Bajar de Compañero",
        f"key.{MOD}.quick_swap": "Cambiar Compañero Rápido",
    }
    en = {
        f"itemGroup.{MOD}.{MOD}": "PokeBeasts",
        f"item.{MOD}.capture_ball": "Capture Ball",
        f"item.{MOD}.great_ball": "Great Ball",
        f"item.{MOD}.master_ball": "Master Ball",
        f"item.{MOD}.dark_ball": "Dark Ball",
        f"item.{MOD}.beast_whistle": "Beast Whistle",
        f"item.{MOD}.recipe_book": "PokeBeasts Recipe Book",
        f"item.{MOD}.beast_saddle": "Beast Saddle",
        f"item.{MOD}.xp_candy": "XP Candy",
        f"block.{MOD}.healing_machine": "Healing Machine",
        f"item.{MOD}.healing_machine": "Healing Machine",
        f"item.{MOD}.beast_blade": "Alpha Blade",
        f"item.{MOD}.tamer_whip": "Tamer Whip",
        f"item.{MOD}.astral_staff": "Astral Staff",
        f"item.{MOD}.trainer_cap": "Trainer Cap",
        f"item.{MOD}.trainer_jacket": "Trainer Jacket",
        f"item.{MOD}.trainer_pants": "Trainer Pants",
        f"item.{MOD}.trainer_boots": "Trainer Boots",
        f"item.{MOD}.alpha_crown": "Alpha Crown",
        f"item.{MOD}.alpha_chestplate": "Alpha Champion Chestplate",
        f"item.{MOD}.alpha_leggings": "Alpha Champion Leggings",
        f"item.{MOD}.alpha_boots": "Alpha Champion Boots",
        f"entity.{MOD}.giraffe": "Giraffe",
        f"entity.{MOD}.forest_bear": "Forest Bear",
        f"entity.{MOD}.lion": "Lion",
        f"entity.{MOD}.tiger": "Tiger",
        f"entity.{MOD}.crocodile": "Crocodile",
        f"entity.{MOD}.shark": "Shark",
        f"entity.{MOD}.eagle": "Golden Eagle",
        f"entity.{MOD}.capybara": "Capybara",
        f"entity.{MOD}.elephant": "Elephant",
        f"entity.{MOD}.penguin": "Penguin",
        f"entity.{MOD}.gorilla": "Gorilla",
        f"entity.{MOD}.rhino": "Rhino",
        f"entity.{MOD}.orca": "Orca",
        f"entity.{MOD}.arctic_fox": "Arctic Fox",
        f"entity.{MOD}.phoenix": "Phoenix",
        f"entity.{MOD}.shadow_stalker": "Shadow Stalker",
        f"entity.{MOD}.magma_drake": "Magma Drake",
        f"entity.{MOD}.frost_golem": "Frost Colossus",
        f"entity.{MOD}.storm_griffin": "Storm Griffin",
        f"entity.{MOD}.crystal_dragon": "Crystal Dragon",
        f"entity.{MOD}.thrown_capture_ball": "Capture Ball",
        f"entity.{MOD}.thrown_great_ball": "Great Ball",
        f"entity.{MOD}.thrown_master_ball": "Master Ball",
        f"entity.{MOD}.thrown_dark_ball": "Dark Ball",
        "key.categories.poke_beasts": "PokeBeasts",
        f"key.{MOD}.open_ui": "Open PokeTech Menu",
        f"key.{MOD}.toggle_beast": "Deploy / Recall Companion",
        f"key.{MOD}.attack_cmd": "Command Attack!",
        f"key.{MOD}.special_ability": "Special Ability",
        f"key.{MOD}.mount_beast": "Mount / Dismount Companion",
        f"key.{MOD}.quick_swap": "Quick Swap Companion",
    }
    write_json(f"assets/{MOD}/lang/es_es.json", es)
    write_json(f"assets/{MOD}/lang/es_mx.json", es)
    write_json(f"assets/{MOD}/lang/en_us.json", en)


if __name__ == "__main__":
    build_item_textures()
    build_smash_gui_textures()
    build_healing_machine_block()
    build_mob_textures()
    build_items_and_recipes()
    build_entity_types()
    build_lang()
    print("Generated PokeBeasts v3.0.0 assets: 19 items, 1 block, 24 entity types, 42 mob textures, 5 Smash GUI textures, 20 recipes.")
