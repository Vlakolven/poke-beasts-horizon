#!/usr/bin/env python3
"""Generate all PokeBeasts v2.0.0 assets, content JSONs, recipes, custom entities,
custom Healing Machine block, weapons, trainer armor sets, and crisp 16x16 pixel-art PNGs."""

import json
import math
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


def _blend_px(grid, x: int, y: int, rgba, alpha: float = 1.0):
    sz = len(grid)
    if 0 <= x < sz and 0 <= y < sz:
        sr, sg, sb = rgba[0], rgba[1], rgba[2]
        if alpha >= 0.99:
            grid[y][x] = (clamp_u8(sr), clamp_u8(sg), clamp_u8(sb), 255)
        else:
            dr, dg, db, _ = grid[y][x]
            grid[y][x] = (
                clamp_u8(dr * (1.0 - alpha) + sr * alpha),
                clamp_u8(dg * (1.0 - alpha) + sg * alpha),
                clamp_u8(db * (1.0 - alpha) + sb * alpha),
                255,
            )


def _draw_ellipse(grid, cx: float, cy: float, rx: float, ry: float, col, alpha: float = 1.0):
    sz = len(grid)
    x0, x1 = max(0, int(cx - rx - 1)), min(sz, int(cx + rx + 2))
    y0, y1 = max(0, int(cy - ry - 1)), min(sz, int(cy + ry + 2))
    for y in range(y0, y1):
        for x in range(x0, x1):
            d = ((x - cx) / max(rx, 0.1)) ** 2 + ((y - cy) / max(ry, 0.1)) ** 2
            if d <= 1.0:
                cov = min(1.0, (1.0 - d) * 3.5) * alpha
                _blend_px(grid, x, y, col, cov)


def solid_tex(base, accent=None, pattern="noise", eye=None, face_style=None):
    """Create a rich 64x64 artist-shaded organic creature texture (1:1 native Horizon 64px atlas!)."""
    r0, g0, b0 = base
    ar, ag, ab = accent if accent else (max(0, r0 - 36), max(0, g0 - 36), max(0, b0 - 36))
    sz = 64
    # Precomputed organic Voronoi cell centers for realistic reticulated giraffe patches
    giraffe_pts = (
        (10, 9), (28, 7), (47, 10), (59, 18),
        (18, 24), (38, 22), (8, 36), (27, 40),
        (48, 36), (14, 54), (35, 56), (55, 53),
    )
    grid = []
    for y in range(sz):
        row = []
        vy = y / (sz - 1)
        # Soft directional top-lighting + warm ambient occlusion near bottom
        shade = 1.12 - 0.25 * vy
        for x in range(sz):
            vx = abs(x - 31.5) / 31.5
            edge_ao = 1.0 - 0.13 * (vx * vx)
            s = shade * edge_ao

            # Multi-scale brush / fur stroke grain (elongated vertically for realistic fur/feather flow)
            h1 = (((x * 37 + (y // 2) * 73 + x * y * 7) ^ (x * 13)) % 15) - 7
            h2 = (((x // 3) * 29 + (y // 4) * 53) % 13) - 6
            grain = h1 * 0.42 + h2 * 0.58
            r, g, b = r0 * s + grain, g0 * s + grain, b0 * s + grain

            if pattern == "fur":
                # Silky directional fur strands with gentle sheen
                strand = math.sin(x * 0.72 + math.sin(y * 0.18) * 1.4) * 7.0 + math.sin(y * 0.35 + x * 0.22) * 4.0
                r += strand; g += strand * 0.96; b += strand * 0.90
            elif pattern == "spots":
                # True Voronoi reticulated giraffe patches separated by crisp cream veins!
                d1, d2 = 999.0, 999.0
                for px, py in giraffe_pts:
                    # Wrap across 64px tile edges seamlessly
                    dx = min(abs(x - px), sz - abs(x - px))
                    dy = min(abs(y - py), sz - abs(y - py))
                    d = math.hypot(dx, dy)
                    if d < d1:
                        d2 = d1; d1 = d
                    elif d < d2:
                        d2 = d
                gap = d2 - d1
                if gap > 2.3:
                    k = min(0.92, (gap - 2.3) * 0.36)
                    core_dark = 0.88 if gap > 5.0 else 1.0
                    r = r * (1 - k) + (ar * s * core_dark + grain * 0.35) * k
                    g = g * (1 - k) + (ag * s * core_dark + grain * 0.35) * k
                    b = b * (1 - k) + (ab * s * core_dark + grain * 0.35) * k
            elif pattern == "stripes":
                # Organic flowing curved tiger stripes with fur-fringed edges
                sw = math.sin(y * 0.18) * 4.2 + math.sin(y * 0.08 + x * 0.05) * 2.2
                band = ((x + sw) % 14.0)
                taper = 1.0 - 0.45 * abs(math.sin(y * 0.11 + (x // 14) * 1.7))
                if band < 3.8 * taper:
                    k = min(0.95, (3.8 * taper - band) * 0.75)
                    r = r * (1 - k) + (ar + grain * 0.25) * k
                    g = g * (1 - k) + (ag + grain * 0.25) * k
                    b = b * (1 - k) + (ab + grain * 0.25) * k
            elif pattern == "scales":
                # Beveled overlapping reptilian osteoderm scales / riveted hide plates
                row_i = y // 8
                sx = (x + (row_i % 2) * 5) % 10
                sy = y % 8
                dx = (sx - 5.0) / 5.0
                dy = (sy - 4.0) / 4.0
                dist = math.hypot(dx, dy)
                if dist > 0.92 or sy == 0:
                    r, g, b = ar * s * 0.76, ag * s * 0.76, ab * s * 0.76
                elif dist < 0.55:
                    hi = (0.55 - dist) * 34.0
                    r += hi; g += hi * 1.05; b += hi * 0.85
            elif pattern == "wrinkles":
                # Realistic elephant / rhino weathered leather creases
                w1 = math.sin(y * 0.52 + math.sin(x * 0.16) * 2.6)
                w2 = math.sin(x * 0.28 + y * 0.14)
                if w1 < -0.72:
                    r, g, b = ar * s * 0.84, ag * s * 0.84, ab * s * 0.86
                elif w1 > 0.65 and w2 > 0.0:
                    r += 12; g += 12; b += 13
            elif pattern == "crystal":
                # Sharp multi-faceted translucent-look crystal planes with specular edge glints
                f1 = (x * 2 - y) % 18
                f2 = (x + y * 2) % 22
                if f1 in (0, 1):
                    r, g, b = min(255, ar + 55), min(255, ag + 55), min(255, ab + 60)
                elif f2 in (0, 1):
                    r, g, b = r0 * 0.68, g0 * 0.70, b0 * 0.78
                elif 3 <= f1 <= 8 and 4 <= f2 <= 11:
                    r += 22; g += 26; b += 34
            elif pattern == "magma":
                # Cracked obsidian basalt plates with incandescent flowing lava veins!
                v1 = abs(math.sin(x * 0.19 + math.cos(y * 0.17) * 2.4))
                v2 = abs(math.sin(y * 0.21 - math.cos(x * 0.16) * 2.1))
                crack = min(v1, v2)
                if crack < 0.16:
                    heat = 1.0 - crack / 0.16
                    cr = ar + heat * 40
                    cg = ag + heat * 115
                    cb = ab + heat * 50
                    r = r * (1 - heat) + cr * heat
                    g = g * (1 - heat) + cg * heat
                    b = b * (1 - heat) + cb * heat
            elif pattern == "feathers":
                # Layered overlapping scalloped feathers with crisp central rachis quills!
                row_i = y // 10
                fx = (x + (row_i % 2) * 6) % 12
                fy = y % 10
                arch = ((fx - 5.5) / 5.5) ** 2 * 3.0
                if fy >= 8.5 - arch:
                    r, g, b = ar * s * 0.86, ag * s * 0.86, ab * s * 0.86
                elif abs(fx - 5.5) < 0.7 and fy < 7:
                    r += 20; g += 18; b += 14
                elif fy < 3:
                    r += 14; g += 12; b += 9
            elif pattern == "mane":
                # Thick shaggy multi-tone royal mane tufts
                tuft = math.sin(x * 0.65 + math.sin(y * 0.22) * 2.0)
                if tuft < -0.35:
                    r, g, b = ar * s * 0.82 + grain * 0.5, ag * s * 0.82 + grain * 0.5, ab * s * 0.82 + grain * 0.5
                elif tuft > 0.55:
                    r += 24; g += 16; b += 8
            elif pattern == "belly":
                # Smooth ocean countershading (glossy dark dorsal -> creamy white ventral)
                if y >= 38:
                    k = min(1.0, (y - 37) / 6.0)
                    r = r * (1 - k) + (ar * (1.04 - 0.08 * vy) + grain * 0.25) * k
                    g = g * (1 - k) + (ag * (1.04 - 0.08 * vy) + grain * 0.25) * k
                    b = b * (1 - k) + (ab * (1.04 - 0.08 * vy) + grain * 0.25) * k
            elif pattern == "penguin":
                # Sleek navy-black tuxedo with crisp glossy sheen
                dx = (x - 31.5) / 17.0
                dy = (y - 38.0) / 25.0
                if dx * dx + dy * dy < 1.0:
                    r, g, b = ar * (1.04 - 0.08 * vy), ag * (1.04 - 0.08 * vy), ab * (1.04 - 0.08 * vy)
            elif pattern == "glow":
                # Pulsing luminous core with crisp crystalline facets
                dist = math.hypot(x - 31.5, y - 31.5) / 44.0
                core = max(0.0, 1.0 - dist)
                r = r0 * (0.72 + 0.35 * core) + ar * core * 0.40
                g = g0 * (0.72 + 0.35 * core) + ag * core * 0.40
                b = b0 * (0.72 + 0.35 * core) + ab * core * 0.40

            row.append((clamp_u8(r), clamp_u8(g), clamp_u8(b), 255))
        grid.append(row)

    # =========================================================================
    # PER-SPECIES 64x64 HAND-CRAFTED FACE ARCHETYPES (expressive, zero flat box mouths!)
    # =========================================================================
    if eye and face_style:
        er, eg, eb = eye
        dark_rim = (max(0, r0 // 5), max(0, g0 // 5), max(0, b0 // 5))
        pupil = (max(0, er // 6), max(0, eg // 6), max(0, eb // 6))
        bright_eye = (min(255, er + 55), min(255, eg + 55), min(255, eb + 55))
        white = (246, 250, 255)

        if face_style == "feline":
            # Fierce almond cat eyes with vertical slit pupils, pale brow spots & subtle forehead markings
            for cx in (17.0, 46.0):
                _draw_ellipse(grid, cx, 24.0, 7.2, 5.2, dark_rim, 0.92)
                _draw_ellipse(grid, cx, 24.2, 5.8, 4.0, (er, eg, eb), 1.0)
                _draw_ellipse(grid, cx, 25.0, 4.4, 2.5, bright_eye, 0.72)
                # Vertical slit pupil
                _draw_ellipse(grid, cx, 24.2, 1.4, 3.6, pupil, 1.0)
                # Twin glossy anime eye highlights
                _draw_ellipse(grid, cx + 2.2, 22.4, 1.4, 1.4, white, 1.0)
                _draw_ellipse(grid, cx - 2.0, 25.6, 0.9, 0.9, white, 0.85)
                # Soft pale eyebrow spot
                _draw_ellipse(grid, cx, 15.5, 4.5, 2.0, (min(255, r0 + 48), min(255, g0 + 46), min(255, b0 + 44)), 0.65)
            # Forehead M/W feline marking
            for y_m in range(8, 17):
                _blend_px(grid, 31, y_m, dark_rim, 0.65)
                _blend_px(grid, 32, y_m, dark_rim, 0.65)
                _blend_px(grid, 25, y_m + 1, dark_rim, 0.55)
                _blend_px(grid, 38, y_m + 1, dark_rim, 0.55)

        elif face_style == "primate":
            # Heavy furrowed gorilla brow ridge, deep-set intense amber eyes & sculpted cheeks
            _draw_ellipse(grid, 31.5, 20.0, 24.0, 5.5, (20, 18, 24), 0.72)
            for cx in (18.5, 44.5):
                _draw_ellipse(grid, cx, 25.0, 6.2, 4.2, (16, 14, 18), 1.0)
                _draw_ellipse(grid, cx, 25.2, 4.6, 3.0, (er, eg, eb), 1.0)
                _draw_ellipse(grid, cx, 25.2, 2.0, 2.2, pupil, 1.0)
                _draw_ellipse(grid, cx + 1.8, 24.0, 1.2, 1.2, white, 1.0)
            # Sculpted dark nostril bridge
            _draw_ellipse(grid, 26.5, 40.0, 3.0, 2.2, (14, 12, 16), 0.9)
            _draw_ellipse(grid, 36.5, 40.0, 3.0, 2.2, (14, 12, 16), 0.9)

        elif face_style == "herbivore":
            # Warm expressive side-set eyes with upper lash arc & gentle depth (3D snout sits below!)
            for cx in (15.5, 47.5):
                _draw_ellipse(grid, cx, 25.5, 6.6, 6.2, dark_rim, 0.85)
                _draw_ellipse(grid, cx, 26.0, 5.4, 5.0, white, 0.95)
                _draw_ellipse(grid, cx, 26.2, 4.0, 4.2, (er, eg, eb), 1.0)
                _draw_ellipse(grid, cx, 26.5, 2.2, 2.4, pupil, 1.0)
                _draw_ellipse(grid, cx + 1.8, 24.2, 1.4, 1.4, white, 1.0)
                _draw_ellipse(grid, cx - 1.5, 28.0, 0.9, 0.9, white, 0.75)

        elif face_style == "capybara":
            # Iconic chill zen half-closed capybara eyes + peaceful cheeks!
            for cx in (16.0, 47.0):
                _draw_ellipse(grid, cx, 23.0, 6.8, 3.2, (62, 42, 26), 0.70)
                _draw_ellipse(grid, cx, 24.6, 5.4, 2.2, (18, 14, 12), 1.0)
                _draw_ellipse(grid, cx + 1.8, 24.0, 1.1, 0.9, white, 0.90)
                # Rosy chill cheek blush
                _draw_ellipse(grid, cx - 1.0 if cx < 32 else cx + 1.0, 33.0, 5.0, 2.8, (214, 132, 118), 0.30)

        elif face_style == "predator_jaw":
            # Fierce reptilian / shark eyes with vertical slit & dark orbital recess
            for cx in (15.5, 47.5):
                _draw_ellipse(grid, cx, 23.0, 7.4, 5.0, (14, 18, 16), 0.95)
                _draw_ellipse(grid, cx, 23.2, 5.8, 3.8, (er, eg, eb), 1.0)
                _draw_ellipse(grid, cx, 23.2, 1.5, 3.5, (10, 10, 12), 1.0)
                _draw_ellipse(grid, cx + 2.0, 21.8, 1.2, 1.2, white, 0.95)

        elif face_style == "orca":
            # Glossy marine orca front with crisp brow shine & sharp eyes
            for cx in (14.0, 49.0):
                _draw_ellipse(grid, cx, 26.0, 5.0, 4.2, (8, 10, 16), 1.0)
                _draw_ellipse(grid, cx, 26.0, 3.2, 2.8, (30, 44, 68), 1.0)
                _draw_ellipse(grid, cx + 1.4, 24.8, 1.3, 1.3, white, 1.0)

        elif face_style == "raptor":
            # Sharp angled bird-of-prey eyes under fierce V-shaped feathered brow!
            for side, cx in ((-1, 17.0), (1, 46.0)):
                _draw_ellipse(grid, cx, 24.5, 6.8, 5.2, dark_rim, 0.95)
                _draw_ellipse(grid, cx, 24.8, 5.4, 4.0, (er, eg, eb), 1.0)
                _draw_ellipse(grid, cx, 24.8, 2.3, 2.6, pupil, 1.0)
                _draw_ellipse(grid, cx + 1.8, 23.2, 1.4, 1.4, white, 1.0)
                # Angled fierce brow shadow sloping down toward the beak!
                for step in range(12):
                    bx = int(cx - side * 5 + side * step)
                    by = int(17 + step * 0.45)
                    for dy in range(3):
                        _blend_px(grid, bx, by + dy, (max(0, r0 - 65), max(0, g0 - 65), max(0, b0 - 60)), 0.85)

        elif face_style == "penguin":
            # Adorable glossy Emperor penguin eyes + warm golden-amber ear-cheek patches + snowy chin!
            _draw_ellipse(grid, 11.0, 36.0, 8.5, 11.5, (250, 186, 48), 0.92)
            _draw_ellipse(grid, 52.0, 36.0, 8.5, 11.5, (250, 186, 48), 0.92)
            _draw_ellipse(grid, 31.5, 48.0, 18.0, 14.0, (244, 248, 255), 0.96)
            for cx in (18.5, 44.5):
                _draw_ellipse(grid, cx, 24.5, 5.8, 5.8, (12, 14, 22), 1.0)
                _draw_ellipse(grid, cx + 1.8, 22.6, 1.8, 1.8, white, 1.0)
                _draw_ellipse(grid, cx - 1.6, 26.2, 1.0, 1.0, white, 0.85)

        elif face_style == "dragon":
            # Blazing angular draconic slit eyes with glowing aura & armored forehead plates!
            for side, cx in ((-1, 17.5), (1, 45.5)):
                _draw_ellipse(grid, cx, 25.0, 9.0, 6.2, (er, eg, eb), 0.35)
                _draw_ellipse(grid, cx, 25.0, 7.2, 4.8, (18, 12, 18), 0.95)
                _draw_ellipse(grid, cx, 25.0, 5.8, 3.6, (er, eg, eb), 1.0)
                _draw_ellipse(grid, cx, 25.0, 1.4, 3.4, white, 0.95)
                for step in range(13):
                    bx = int(cx - side * 6 + side * step)
                    by = int(17 + step * 0.42)
                    for dy in range(3):
                        _blend_px(grid, bx, by + dy, (max(0, r0 - 50), max(0, g0 - 50), max(0, b0 - 50)), 0.90)
            # Glowing central forehead gem / crest scale
            _draw_ellipse(grid, 31.5, 14.0, 3.5, 5.5, bright_eye, 0.90)

        elif face_style == "golem":
            # Ancient glowing cyan rune visor etched into glacial crystal!
            for y_v in range(21, 31):
                for x_v in range(10, 54):
                    if 27 <= x_v <= 36:
                        continue
                    edge = (y_v in (21, 30) or x_v in (10, 26, 37, 53))
                    _blend_px(grid, x_v, y_v, (26, 78, 128) if edge else (er, eg, eb), 0.96)
            _draw_ellipse(grid, 18.5, 25.5, 5.0, 2.6, white, 0.85)
            _draw_ellipse(grid, 45.0, 25.5, 5.0, 2.6, white, 0.85)
            # Carved forehead rune glyph
            for yr in range(9, 18):
                _blend_px(grid, 31, yr, (er, eg, eb), 0.85)
                _blend_px(grid, 32, yr, (er, eg, eb), 0.85)

        elif face_style == "phantom":
            # Haunting hooded void mask with glowing crescent violet-magenta spectral eyes!
            _draw_ellipse(grid, 31.5, 32.0, 24.0, 26.0, (12, 8, 22), 0.88)
            for cx in (19.0, 44.0):
                _draw_ellipse(grid, cx, 27.0, 8.8, 6.0, (er, eg, eb), 0.42)
                _draw_ellipse(grid, cx, 27.0, 6.4, 4.2, (er, eg, eb), 1.0)
                _draw_ellipse(grid, cx, 26.8, 3.4, 2.2, white, 0.96)
            # Faint spectral crack veins below eyes
            for yv in range(36, 52):
                _blend_px(grid, 31 + ((yv // 3) % 2), yv, (er, eg, eb), 0.45)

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
    """Generate crisp 64x64 species-specific hand-shaded textures in textures/block/mob_*.png."""
    specs = {
        # 15 Custom 3D Animals
        "mob_giraffe_fur": ((240, 202, 108), (136, 74, 28), "spots", None, None),
        "mob_giraffe_face": ((240, 202, 108), (136, 74, 28), "fur", (44, 28, 18), "herbivore"),
        "mob_bear_fur": ((114, 70, 40), (72, 42, 22), "fur", None, None),
        "mob_bear_face": ((120, 76, 44), (72, 42, 22), "fur", (32, 20, 14), "herbivore"),
        "mob_lion_fur": ((232, 178, 76), (186, 126, 42), "fur", None, None),
        "mob_lion_mane": ((136, 66, 22), (86, 36, 12), "mane", None, None),
        "mob_lion_face": ((234, 182, 84), (176, 118, 38), "fur", (236, 162, 26), "feline"),
        "mob_tiger_fur": ((244, 136, 34), (24, 18, 16), "stripes", None, None),
        "mob_tiger_face": ((244, 142, 42), (24, 18, 16), "fur", (86, 232, 98), "feline"),
        "mob_croc_scales": ((54, 114, 54), (30, 70, 32), "scales", None, None),
        "mob_croc_face": ((58, 120, 56), (30, 70, 32), "scales", (246, 216, 46), "predator_jaw"),
        "mob_shark_skin": ((98, 120, 146), (228, 236, 246), "belly", None, None),
        "mob_shark_face": ((102, 124, 150), (228, 236, 246), "belly", (22, 26, 36), "predator_jaw"),
        "mob_eagle_feathers": ((96, 60, 32), (56, 34, 18), "feathers", None, None),
        "mob_eagle_face": ((246, 248, 252), (212, 216, 224), "feathers", (246, 194, 34), "raptor"),
        "mob_capy_fur": ((160, 114, 72), (118, 78, 44), "fur", None, None),
        "mob_capy_face": ((164, 118, 76), (118, 78, 44), "fur", (24, 18, 16), "capybara"),
        "mob_elephant_skin": ((134, 138, 148), (96, 100, 110), "wrinkles", None, None),
        "mob_elephant_face": ((138, 142, 152), (96, 100, 110), "wrinkles", (30, 28, 36), "herbivore"),
        "mob_penguin_body": ((24, 30, 46), (244, 248, 254), "penguin", None, None),
        "mob_penguin_face": ((24, 30, 46), (244, 248, 254), "fur", (250, 252, 255), "penguin"),
        "mob_gorilla_fur": ((34, 34, 42), (54, 54, 66), "fur", None, None),
        "mob_gorilla_silver": ((176, 184, 198), (128, 136, 150), "fur", None, None),
        "mob_gorilla_face": ((48, 44, 52), (26, 24, 30), "wrinkles", (246, 196, 52), "primate"),
        "mob_rhino_hide": ((108, 114, 126), (72, 78, 88), "wrinkles", None, None),
        "mob_rhino_face": ((114, 120, 132), (76, 82, 92), "wrinkles", (34, 30, 36), "herbivore"),
        "mob_orca_skin": ((16, 20, 30), (244, 248, 254), "belly", None, None),
        "mob_orca_face": ((16, 20, 30), (244, 248, 254), "belly", (246, 248, 255), "orca"),
        "mob_arctic_fox_fur": ((240, 248, 255), (192, 220, 246), "fur", None, None),
        "mob_arctic_fox_face": ((244, 250, 255), (188, 218, 246), "fur", (44, 178, 252), "feline"),
        "mob_phoenix_feathers": ((236, 70, 22), (255, 214, 48), "feathers", None, None),
        "mob_phoenix_face": ((246, 88, 26), (255, 224, 64), "feathers", (255, 248, 136), "raptor"),
        # 5 Custom 3D Monsters
        "mob_shadow_body": ((28, 18, 48), (94, 40, 176), "crystal", None, None),
        "mob_shadow_face": ((24, 16, 42), (146, 58, 248), "noise", (218, 86, 255), "phantom"),
        "mob_magma_scales": ((58, 22, 18), (255, 116, 22), "magma", None, None),
        "mob_magma_face": ((64, 24, 20), (255, 146, 30), "magma", (255, 226, 62), "dragon"),
        "mob_frost_crystal": ((112, 200, 248), (196, 244, 255), "crystal", None, None),
        "mob_frost_face": ((96, 184, 238), (212, 248, 255), "crystal", (196, 255, 255), "golem"),
        "mob_storm_feathers": ((48, 66, 118), (252, 220, 68), "feathers", None, None),
        "mob_storm_face": ((58, 78, 136), (252, 220, 68), "feathers", (255, 242, 84), "raptor"),
        "mob_crystal_scales": ((120, 92, 234), (118, 240, 255), "crystal", None, None),
        "mob_crystal_face": ((136, 102, 246), (148, 248, 255), "crystal", (166, 255, 255), "dragon"),
        # Dedicated clean detail textures (ZERO stray eyes on wings, claws, horns, tails or cores!)
        "mob_ivory": ((248, 242, 226), (212, 200, 176), "fur", None, None),
        "mob_gold_flame": ((255, 210, 48), (255, 120, 22), "feathers", None, None),
        "mob_dark_hoof": ((34, 30, 34), (18, 16, 20), "wrinkles", None, None),
        "mob_white_belly": ((244, 248, 254), (214, 222, 236), "fur", None, None),
        "mob_white_feather": ((246, 248, 252), (212, 218, 228), "feathers", None, None),
        "mob_pink_ear": ((236, 166, 170), (196, 124, 132), "fur", None, None),
        "mob_void_glow": ((166, 62, 248), (236, 152, 255), "glow", None, None),
        "mob_ice_glow": ((124, 234, 255), (236, 255, 255), "glow", None, None),
        "mob_lava_core": ((255, 124, 24), (255, 236, 92), "glow", None, None),
        "mob_yuzu_orange": ((252, 164, 28), (222, 118, 12), "glow", None, None),
    }
    for name, (base, accent, pat, eye, face_style) in specs.items():
        write_png(f"assets/{MOD}/textures/block/{name}.png", 64, 64, solid_tex(base, accent, pat, eye, face_style))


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
        f"key.{MOD}.special_ability": "Rueda de Acciones y Habilidades [H]",
        f"key.{MOD}.mount_beast": "Montar / Bajar de Compañero",
        f"key.{MOD}.quick_swap": "Cambiar Compañero Rápido",
        f"key.{MOD}.world_map": "Abrir Mapa Global [N]",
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
        f"key.{MOD}.special_ability": "Quick Action & Ability Wheel [H]",
        f"key.{MOD}.mount_beast": "Mount / Dismount Companion",
        f"key.{MOD}.quick_swap": "Quick Swap Companion",
        f"key.{MOD}.world_map": "Open Global World Map [N]",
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
