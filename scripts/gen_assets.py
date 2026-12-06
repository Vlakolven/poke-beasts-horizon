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


def clamp_u8(v: float) -> int:
    return 0 if v < 0 else (255 if v > 255 else int(v))


def solid_tex(base, accent=None, pattern="noise", eye=None, mouth=None):
    """Create a rich 32x32 artist-shaded organic creature texture (2x crispness on Horizon 64px atlas!)."""
    r0, g0, b0 = base
    ar, ag, ab = accent if accent else (max(0, r0 - 34), max(0, g0 - 34), max(0, b0 - 34))
    sz = 32
    grid = []
    for y in range(sz):
        row = []
        # Soft vertical ambient occlusion + top-light shading
        vy = y / (sz - 1)
        shade = 1.10 - 0.24 * vy
        for x in range(sz):
            vx = abs(x - 15.5) / 15.5
            edge_ao = 1.0 - 0.14 * (vx * vx)
            s = shade * edge_ao
            # Multi-frequency organic fur/skin grain
            h1 = (((x * 37 + y * 73 + x * y * 13) ^ (x * 11)) % 17) - 8
            h2 = (((x // 2) * 29 + (y // 2) * 53) % 13) - 6
            grain = (h1 * 0.45 + h2 * 0.55)
            r, g, b = r0 * s + grain, g0 * s + grain, b0 * s + grain

            if pattern == "spots":
                # Organic rounded giraffe rosettes with darker core!
                for cx, cy, rad in ((6, 6, 3.3), (18, 5, 3.6), (27, 8, 3.1), (11, 15, 3.8), (23, 17, 3.5), (5, 24, 3.4), (16, 26, 3.7), (27, 26, 3.0)):
                    d = ((x - cx) ** 2 + (y - cy) ** 2) ** 0.5
                    if d < rad:
                        k = 0.85 if d < rad * 0.65 else 0.55
                        r = r * (1 - k) + (ar * s + grain * 0.4) * k
                        g = g * (1 - k) + (ag * s + grain * 0.4) * k
                        b = b * (1 - k) + (ab * s + grain * 0.4) * k
            elif pattern == "stripes":
                # Bold tapered tiger stripes with soft fur edge
                wave = (x + int(2.6 * ((y % 8) - 3.5) * 0.35) + (y // 5)) % 8
                if wave in (0, 1) and (y % 11) not in (5, 6):
                    k = 0.92 if wave == 0 else 0.52
                    r = r * (1 - k) + (ar + grain * 0.3) * k
                    g = g * (1 - k) + (ag + grain * 0.3) * k
                    b = b * (1 - k) + (ab + grain * 0.3) * k
            elif pattern == "scales":
                # Overlapping beveled armor scales / hide plates
                sx = (x + (y // 4) * 3) % 6
                sy = y % 5
                if sx == 0 or sy == 0:
                    r, g, b = ar * s * 0.88, ag * s * 0.88, ab * s * 0.88
                elif sx == 2 and sy == 2:
                    r += 16; g += 16; b += 16
            elif pattern == "crystal":
                # Faceted glowing crystalline planes
                diag1 = (x - y) % 9
                diag2 = (x + y) % 11
                if diag1 in (0, 1):
                    r, g, b = min(255, ar + 42), min(255, ag + 42), min(255, ab + 48)
                elif diag2 in (0, 1):
                    r, g, b = r0 * 0.72, g0 * 0.72, b0 * 0.78
                elif diag1 == 4:
                    r += 14; g += 18; b += 24
            elif pattern == "magma":
                # Glowing molten lava veins through dark basalt armor
                v1 = abs(((x * 3 + y * 5) % 17) - 8)
                v2 = abs(((x * 5 - y * 3) % 19) - 9)
                if v1 <= 1 or v2 == 0:
                    glow = 1.0 if (v1 == 0 or v2 == 0) else 0.65
                    r = r * (1 - glow) + ar * glow
                    g = g * (1 - glow) + ag * glow
                    b = b * (1 - glow) + ab * glow
            elif pattern == "feathers":
                # Layered overlapping scalloped feathers
                fx = (x + (y // 5) * 4) % 8
                fy = y % 6
                if fy == 5 or (fy == 4 and fx in (0, 7)):
                    r, g, b = ar * s, ag * s, ab * s
                elif fy == 1 and 2 <= fx <= 5:
                    r += 18; g += 16; b += 12
            elif pattern == "mane":
                # Shaggy tufted royal mane streaks
                streak = ((x * 5 + (y // 3) * 7) % 5)
                if streak in (0, 1):
                    r, g, b = ar * s + grain, ag * s + grain, ab * s + grain
                elif streak == 3:
                    r += 18; g += 12; b += 6
            elif pattern == "belly":
                # Smooth dark top fading cleanly into pale ocean belly
                if y >= 19:
                    k = min(1.0, (y - 18) / 3.0)
                    r = r * (1 - k) + (ar * (1.04 - 0.10 * vy) + grain * 0.3) * k
                    g = g * (1 - k) + (ag * (1.04 - 0.10 * vy) + grain * 0.3) * k
                    b = b * (1 - k) + (ab * (1.04 - 0.10 * vy) + grain * 0.3) * k
            elif pattern == "penguin":
                # Crisp tuxedo white oval belly framed by sleek slate-black feathers
                dx = (x - 15.5) / 8.5
                dy = (y - 19.0) / 12.5
                if dx * dx + dy * dy < 1.0:
                    r, g, b = ar * (1.04 - 0.08 * vy), ag * (1.04 - 0.08 * vy), ab * (1.04 - 0.08 * vy)

            row.append((clamp_u8(r), clamp_u8(g), clamp_u8(b), 255))
        grid.append(row)

    # Expressive 32x32 shaded face details (brows, multi-tone irises, pupils, double sparkle, snout/nostrils!)
    if eye:
        er, eg, eb = eye
        dark_rim = (max(0, r0 // 4), max(0, g0 // 4), max(0, b0 // 4), 255)
        pupil = (max(0, er // 5), max(0, eg // 5), max(0, eb // 5), 255)
        bright_eye = (min(255, er + 45), min(255, eg + 45), min(255, eb + 45), 255)
        # Subtle brow shadow above both eyes
        for bx in list(range(5, 12)) + list(range(20, 27)):
            cr, cg, cb, _ = grid[8][bx]
            grid[8][bx] = (clamp_u8(cr * 0.72), clamp_u8(cg * 0.72), clamp_u8(cb * 0.72), 255)
        for ox in (6, 21):
            # 5x5 expressive eye socket with dark top lash, colored iris, pupil & white highlights
            for dy in range(5):
                for dx in range(5):
                    px, py = ox + dx, 9 + dy
                    if dy == 0:
                        grid[py][px] = dark_rim
                    elif (dx in (1, 2, 3)) and (dy in (1, 2, 3)):
                        grid[py][px] = (er, eg, eb, 255) if dy < 3 else bright_eye
                    else:
                        grid[py][px] = (238, 242, 248, 255) if dy < 4 else dark_rim
            # Dark pupil core + twin crisp highlights
            grid[11][ox + 2] = pupil
            grid[12][ox + 2] = pupil
            grid[10][ox + 3] = (255, 255, 255, 255)
            grid[12][ox + 1] = (240, 248, 255, 255)
    if mouth:
        mr, mg, mb = mouth
        # Sculpted nose/muzzle bridge + nostrils + mouth line
        for py in range(18, 25):
            for px in range(10, 22):
                edge = (px in (10, 21) or py in (18, 24))
                if edge and (px in (10, 21) and py in (18, 24)):
                    continue
                k = 0.84 if edge else 1.04 - (py - 18) * 0.03
                grid[py][px] = (clamp_u8(mr * k), clamp_u8(mg * k), clamp_u8(mb * k), 255)
        # Crisp nostrils + subtle smile/fang line
        nostril = (max(0, mr // 3), max(0, mg // 3), max(0, mb // 3), 255)
        for (nx, ny) in ((12, 20), (13, 20), (18, 20), (19, 20)):
            grid[ny][nx] = nostril
        for mx in range(12, 20):
            grid[23][mx] = nostril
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


def rounded_sdf(x: float, y: float, w: float, h: float, rad: float) -> float:
    """Signed distance to a rounded rectangle centered in [0,w] x [0,h] (negative inside)."""
    qx = abs(x - w * 0.5) - (w * 0.5 - rad)
    qy = abs(y - h * 0.5) - (h * 0.5 - rad)
    ox = max(qx, 0.0)
    oy = max(qy, 0.0)
    return (ox * ox + oy * oy) ** 0.5 + min(max(qx, qy), 0.0) - rad


def build_smash_gui_textures():
    """Generate supersampled anti-aliased ROUNDED 9-slice GUI textures for modern Nintendo/Smash styling."""
    # 1) rbox_fill.png (48x48, r=12) — Pure white glossy rounded 9-slice fill (tintable to ANY color!)
    w, h, rad = 48, 48, 12.0
    buf = bytearray(w * h * 4)
    for y in range(h):
        gy = y / (h - 1)
        lum = int(255 - gy * 24)
        for x in range(w):
            # 3x3 supersampled smooth anti-aliased rounded corners
            hits = 0
            for sy in (0.17, 0.5, 0.83):
                for sx in (0.17, 0.5, 0.83):
                    if rounded_sdf(x + sx, y + sy, w, h, rad) <= 0.0:
                        hits += 1
            a = int(hits * 255 / 9)
            idx = (y * w + x) * 4
            buf[idx:idx + 4] = bytes((lum, lum, lum, a))
    write_rgba_buf(f"assets/{MOD}/textures/gui/rbox_fill.png", w, h, buf)

    # 2) rbox_ring.png (48x48, r=12, 2.2px crisp outline) — Pure white anti-aliased rounded 9-slice border!
    buf = bytearray(w * h * 4)
    for y in range(h):
        for x in range(w):
            hits = 0
            for sy in (0.17, 0.5, 0.83):
                for sx in (0.17, 0.5, 0.83):
                    d = rounded_sdf(x + sx, y + sy, w, h, rad)
                    if -2.2 <= d <= 0.0:
                        hits += 1
            a = int(hits * 255 / 9)
            idx = (y * w + x) * 4
            buf[idx:idx + 4] = bytes((255, 255, 255, a))
    write_rgba_buf(f"assets/{MOD}/textures/gui/rbox_ring.png", w, h, buf)

    # 3) rcapsule.png (32x16, r=8) — Glossy full-pill capsule for rounded HP / XP / Ability / Stat bars!
    w, h, rad = 32, 16, 7.6
    buf = bytearray(w * h * 4)
    for y in range(h):
        gy = y / (h - 1)
        # Subtle glossy candy highlight on top third of bar!
        lum = 255 if gy < 0.38 else int(248 - (gy - 0.38) * 48)
        for x in range(w):
            hits = 0
            for sy in (0.17, 0.5, 0.83):
                for sx in (0.17, 0.5, 0.83):
                    if rounded_sdf(x + sx, y + sy, w, h, rad) <= 0.0:
                        hits += 1
            a = int(hits * 255 / 9)
            idx = (y * w + x) * 4
            buf[idx:idx + 4] = bytes((lum, lum, lum, a))
    write_rgba_buf(f"assets/{MOD}/textures/gui/rcapsule.png", w, h, buf)

    # 4) smash_bg.png (256x144, r=12) — Sleek rounded obsidian-sapphire arena panel with soft radial glow
    w, h, rad = 256, 144, 12.0
    buf = bytearray(w * h * 4)
    for y in range(h):
        gy = y / (h - 1)
        for x in range(w):
            d = rounded_sdf(x + 0.5, y + 0.5, w, h, rad)
            if d > 0.7:
                a = 0
                r = g = b = 0
            else:
                a = int(min(1.0, max(0.0, 0.7 - d)) * 246)
                r = int(12 + gy * 8)
                g = int(17 + gy * 11)
                b = int(31 + gy * 18)
                # Soft Smash radial ambient spotlight (top-left crimson-indigo + bottom-right cyan)
                d1 = ((x - 54) ** 2 + (y - 36) ** 2) ** 0.5
                if d1 < 110:
                    f = (1.0 - d1 / 110.0) ** 2
                    r = min(255, r + int(f * 26))
                    g = min(255, g + int(f * 14))
                    b = min(255, b + int(f * 40))
                d2 = ((x - 208) ** 2 + (y - 110) ** 2) ** 0.5
                if d2 < 120:
                    f = (1.0 - d2 / 120.0) ** 2
                    g = min(255, g + int(f * 20))
                    b = min(255, b + int(f * 36))
                # Subtle micro-dot matrix texture
                if (x % 8 == 0) and (y % 8 == 0):
                    r = min(255, r + 6); g = min(255, g + 9); b = min(255, b + 14)
                # Smooth anti-aliased glowing rounded outer border (NO stray corners!)
                if -2.0 <= d <= 0.2:
                    r, g, b = 72, 186, 250
                    a = int(min(1.0, max(0.0, 0.7 - d)) * 255)
            idx = (y * w + x) * 4
            buf[idx:idx + 4] = bytes((r, g, b, a))
    write_rgba_buf(f"assets/{MOD}/textures/gui/smash_bg.png", w, h, buf)

    # 5) heal_bg.png (256x144, r=12) — Rounded PokéCenter biotech emerald-teal rounded glass panel!
    buf = bytearray(w * h * 4)
    for y in range(h):
        for x in range(w):
            d = rounded_sdf(x + 0.5, y + 0.5, w, h, rad)
            if d > 0.7:
                a = 0; r = g = b = 0
            else:
                a = int(min(1.0, max(0.0, 0.7 - d)) * 246)
                r, g, b = 10, 22, 34
                dist = ((x - 128) ** 2 + (y - 72) ** 2) ** 0.5
                # Subtle glowing Pokéball ring watermark in center!
                if 42 <= dist <= 46 or 12 <= dist <= 15 or (abs(y - 72) <= 1 and 15 <= dist <= 42):
                    r += 10; g += 28; b += 34
                if dist < 110:
                    f = (1.0 - dist / 110.0) ** 1.6
                    g = min(255, g + int(f * 32))
                    b = min(255, b + int(f * 38))
                if -2.0 <= d <= 0.2:
                    r, g, b = 74, 226, 168
                    a = int(min(1.0, max(0.0, 0.7 - d)) * 255)
            idx = (y * w + x) * 4
            buf[idx:idx + 4] = bytes((r, g, b, a))
    write_rgba_buf(f"assets/{MOD}/textures/gui/heal_bg.png", w, h, buf)

    # 6) craft_grid.png (96x96, r=8) — Rounded 3x3 crafting table with 9 individually rounded dark slots!
    w, h = 96, 96
    buf = bytearray(w * h * 4)
    for y in range(h):
        for x in range(w):
            d_outer = rounded_sdf(x + 0.5, y + 0.5, w, h, 8.0)
            if d_outer > 0.7:
                a = 0; r = g = b = 0
            else:
                a = int(min(1.0, max(0.0, 0.7 - d_outer)) * 246)
                r, g, b = 18, 25, 40
                cx, cy = x % 32, y % 32
                d_cell = rounded_sdf(cx + 0.5, cy + 0.5, 32.0, 32.0, 5.5)
                if d_cell < -2.2:
                    r, g, b = 10, 14, 24
                elif d_cell < -1.0:
                    r, g, b = 46, 66, 102
                if -1.6 <= d_outer <= 0.2:
                    r, g, b = 250, 204, 52
            idx = (y * w + x) * 4
            buf[idx:idx + 4] = bytes((r, g, b, a))
    write_rgba_buf(f"assets/{MOD}/textures/gui/craft_grid.png", w, h, buf)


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
        # Accent textures (ivory tusk, gold flame, obsidian hoof/claw, snow belly)
        "mob_ivory": ((246, 240, 224), (214, 204, 180), "noise", None, None),
        "mob_gold_flame": ((255, 210, 48), (255, 118, 22), "feathers", None, None),
        "mob_dark_hoof": ((36, 32, 34), (20, 18, 22), "noise", None, None),
        "mob_white_belly": ((242, 246, 252), (214, 222, 234), "noise", None, None),
    }
    for name, (base, accent, pat, eye, mouth) in specs.items():
        write_png(f"assets/{MOD}/textures/block/{name}.png", 32, 32, solid_tex(base, accent, pat, eye, mouth))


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

    # Simplified, fun, early-game accessible survival recipes!
    recipes = {
        "capture_ball": ([" R ", "PIP", " P "], {"R": "minecraft:red_dye", "I": "minecraft:iron_ingot", "P": "minecraft:cobblestone"}, f"{MOD}:capture_ball", 4),
        "great_ball": ([" C ", "IBI", " I "], {"C": "minecraft:coal", "I": "minecraft:iron_ingot", "B": f"{MOD}:capture_ball"}, f"{MOD}:great_ball", 4),
        "dark_ball": ([" C ", "CBC", " C "], {"C": "minecraft:coal", "B": f"{MOD}:capture_ball"}, f"{MOD}:dark_ball", 4),
        "master_ball": ([" D ", "GBG", " G "], {"D": "minecraft:diamond", "G": "minecraft:gold_ingot", "B": f"{MOD}:great_ball"}, f"{MOD}:master_ball", 2),
        "beast_whistle": ([" I ", "ISI", " S "], {"I": "minecraft:iron_ingot", "S": "minecraft:string"}, f"{MOD}:beast_whistle", 1),
        "recipe_book": ([" R ", "PBP", " P "], {"R": "minecraft:redstone", "P": "minecraft:paper", "B": "minecraft:book"}, f"{MOD}:recipe_book", 1),
        "beast_saddle": (["LLL", "SIS"], {"L": "minecraft:leather", "S": "minecraft:string", "I": "minecraft:iron_ingot"}, f"{MOD}:beast_saddle", 1),
        "xp_candy": ([" S ", "SWS", " S "], {"S": "minecraft:sugar", "W": "minecraft:wheat"}, f"{MOD}:xp_candy", 4),
        "healing_machine": (["IGI", "IRI", "III"], {"I": "minecraft:iron_ingot", "G": "minecraft:glass", "R": "minecraft:redstone"}, f"{MOD}:healing_machine", 1),
        "beast_blade": ([" I ", " D ", " P "], {"I": "minecraft:iron_ingot", "D": "minecraft:diamond", "P": "minecraft:stick"}, f"{MOD}:beast_blade", 1),
        "tamer_whip": (["  S", " PS", "P  "], {"S": "minecraft:string", "P": "minecraft:stick"}, f"{MOD}:tamer_whip", 1),
        "astral_staff": ([" G ", " L ", " P "], {"G": "minecraft:gold_ingot", "L": "minecraft:lapis_lazuli", "P": "minecraft:stick"}, f"{MOD}:astral_staff", 1),
        # Trainer Outfit: SUPER EASY wool crafts (accessible in first 5 minutes!)
        "trainer_cap": (["RRR", "R R"], {"R": "minecraft:red_wool"}, f"{MOD}:trainer_cap", 1),
        "trainer_jacket": (["B B", "BBB", "BWB"], {"B": "minecraft:blue_wool", "W": "minecraft:white_wool"}, f"{MOD}:trainer_jacket", 1),
        "trainer_pants": (["BBB", "B B", "W W"], {"B": "minecraft:blue_wool", "W": "minecraft:white_wool"}, f"{MOD}:trainer_pants", 1),
        "trainer_boots": (["R R", "W W"], {"R": "minecraft:red_wool", "W": "minecraft:white_wool"}, f"{MOD}:trainer_boots", 1),
        # Alpha Champion Set: reachable mid-game (Iron + Gold + 1 Diamond, zero Amethyst!)
        "alpha_crown": (["GDG", "I I"], {"G": "minecraft:gold_ingot", "D": "minecraft:diamond", "I": "minecraft:iron_ingot"}, f"{MOD}:alpha_crown", 1),
        "alpha_chestplate": (["I I", "GDG", "III"], {"I": "minecraft:iron_ingot", "G": "minecraft:gold_ingot", "D": "minecraft:diamond"}, f"{MOD}:alpha_chestplate", 1),
        "alpha_leggings": (["GGG", "I I", "I I"], {"G": "minecraft:gold_ingot", "I": "minecraft:iron_ingot"}, f"{MOD}:alpha_leggings", 1),
        "alpha_boots": (["G G", "I I"], {"G": "minecraft:gold_ingot", "I": "minecraft:iron_ingot"}, f"{MOD}:alpha_boots", 1),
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
