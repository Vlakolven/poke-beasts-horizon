#!/usr/bin/env python3
"""Generate PokeBeasts Horizon content assets (Pokéballs, Whistle, recipes, 16x16 PNGs, ES/EN lang)."""

from __future__ import annotations

import json
import struct
import zlib
from pathlib import Path

MOD_ID = "poke_beasts"
ROOT = Path(__file__).resolve().parent.parent


def _chunk(tag: bytes, data: bytes) -> bytes:
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)


def write_png(path: Path, rows: list[str], palette: dict[str, tuple[int, int, int, int]]) -> None:
    assert len(rows) == 16 and all(len(r) == 16 for r in rows)
    raw = bytearray()
    for row in rows:
        raw.append(0)
        for ch in row:
            raw.extend(palette[ch])
    ihdr = struct.pack(">IIBBBBB", 16, 16, 8, 6, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + _chunk(b"IHDR", ihdr) + _chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + _chunk(b"IEND", b"")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(png)


def write_json(path: Path, obj: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def rgba(h: str) -> tuple[int, int, int, int]:
    h = h.lstrip("#")
    return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), 255)


BALL_SPRITE = [
    "................",
    ".....kkkkkk.....",
    "...kkttttttkk...",
    "..kttTWWTTTTtk..",
    ".kttTWWTTTTTTtk.",
    ".kttTTTTTTTTTtk.",
    ".kttTTTTTTTTTtk.",
    ".kkkkkkWWkkkkkk.",
    ".kkkkkWCCWkkkkk.",
    ".kbbkkkWWkkkbbk.",
    ".kbbBBBBBBBBbbk.",
    ".kbbBBBBBBBBbbk.",
    "..kbbBBBBBBbbk..",
    "...kkbbbbbbkk...",
    ".....kkkkkk.....",
    "................",
]

WHISTLE_SPRITE = [
    "................",
    "................",
    "......gggggg....",
    ".....gGGGGGGg...",
    "....gGGWWWWGGg..",
    "...gGGGGGGGGGGg.",
    "..gGGGGgkkGGGGg.",
    "..gGGGGgkkGGGGg.",
    "..gGGGGGGGGGGGg.",
    "...gGGGGGGGGgg..",
    "....gggggggg....",
    "......gGGg......",
    ".....gG..Gg.....",
    "......gggg......",
    "................",
    "................",
]

BASE = {
    ".": (0, 0, 0, 0),
    "k": rgba("#1c1a24"),
    "W": rgba("#ffffff"),
    "C": rgba("#c7f3ff"),
    "b": rgba("#c4ccd9"),
    "B": rgba("#f5f8ff"),
    "g": rgba("#b8860b"),
    "G": rgba("#ffd700"),
}


def pal(**kw: str) -> dict[str, tuple[int, int, int, int]]:
    out = dict(BASE)
    for k, v in kw.items():
        out[k] = rgba(v)
    return out


ITEMS = [
    {
        "id": "capture_ball",
        "en": "Capture Ball",
        "es": "Esfera de Captura",
        "template": "minecraft:iron_nugget",
        "max_stack_size": 16,
        "rarity": "uncommon",
        "sprite": BALL_SPRITE,
        "palette": pal(t="#a81628", T="#f03248"),
        "recipe": {
            "type": "minecraft:crafting_shaped",
            "pattern": [" R ", "IAI", " I "],
            "key": {"R": "minecraft:red_dye", "I": "minecraft:iron_ingot", "A": "minecraft:amethyst_shard"},
            "result": {"id": f"{MOD_ID}:capture_ball", "count": 4},
        },
    },
    {
        "id": "great_ball",
        "en": "Super Capture Ball",
        "es": "Superesfera de Captura",
        "template": "minecraft:iron_nugget",
        "max_stack_size": 16,
        "rarity": "rare",
        "sprite": BALL_SPRITE,
        "palette": pal(t="#1847a8", T="#3b8cff"),
        "recipe": {
            "type": "minecraft:crafting_shaped",
            "pattern": [" L ", "GBG", " G "],
            "key": {"L": "minecraft:lapis_lazuli", "G": "minecraft:gold_ingot", "B": f"{MOD_ID}:capture_ball"},
            "result": {"id": f"{MOD_ID}:great_ball", "count": 2},
        },
    },
    {
        "id": "master_ball",
        "en": "Master Capture Ball",
        "es": "Esfera Maestra",
        "template": "minecraft:iron_nugget",
        "max_stack_size": 16,
        "rarity": "epic",
        "sprite": BALL_SPRITE,
        "palette": pal(t="#5a189a", T="#b95cff", C="#ff6ee7"),
        "recipe": {
            "type": "minecraft:crafting_shaped",
            "pattern": [" D ", "ABA", " D "],
            "key": {"D": "minecraft:diamond", "A": "minecraft:amethyst_shard", "B": f"{MOD_ID}:great_ball"},
            "result": {"id": f"{MOD_ID}:master_ball", "count": 2},
        },
    },
    {
        "id": "beast_whistle",
        "en": "PokeBeasts Command Whistle",
        "es": "Silbato de Órdenes PokeBeasts",
        "template": "minecraft:iron_nugget",
        "max_stack_size": 1,
        "rarity": "rare",
        "sprite": WHISTLE_SPRITE,
        "palette": pal(),
        "recipe": {
            "type": "minecraft:crafting_shaped",
            "pattern": [" G ", "GAG", " S "],
            "key": {"G": "minecraft:gold_ingot", "A": "minecraft:amethyst_shard", "S": "minecraft:string"},
            "result": {"id": f"{MOD_ID}:beast_whistle", "count": 1},
        },
    },
]


def main() -> None:
    en = {
        f"itemGroup.{MOD_ID}": "PokeBeasts",
        f"key.{MOD_ID}.open_ui": "Abrir Equipo PokeBeasts (Interfaz)",
        f"key.{MOD_ID}.toggle_beast": "Sacar / Guardar Animal Activo",
        f"key.{MOD_ID}.attack_cmd": "Ordenar ¡Atacar! al objetivo",
    }
    es = dict(en)
    for it in ITEMS:
        iid = it["id"]
        write_json(
            ROOT / f"data/{MOD_ID}/horizon/item/{iid}.json",
            {"template": it["template"], "max_stack_size": it["max_stack_size"], "rarity": it["rarity"]},
        )
        write_json(ROOT / f"data/{MOD_ID}/recipe/{iid}.json", it["recipe"])
        write_json(
            ROOT / f"assets/{MOD_ID}/items/{iid}.json",
            {"model": {"type": "minecraft:model", "model": f"{MOD_ID}:item/{iid}"}},
        )
        write_json(
            ROOT / f"assets/{MOD_ID}/models/item/{iid}.json",
            {"parent": "minecraft:item/generated", "textures": {"layer0": f"{MOD_ID}:item/{iid}"}},
        )
        write_png(ROOT / f"assets/{MOD_ID}/textures/item/{iid}.png", it["sprite"], it["palette"])
        en[f"item.{MOD_ID}.{iid}"] = it["en"]
        es[f"item.{MOD_ID}.{iid}"] = it["es"]

    write_json(ROOT / f"assets/{MOD_ID}/lang/en_us.json", en)
    write_json(ROOT / f"assets/{MOD_ID}/lang/es_es.json", es)
    write_json(ROOT / f"assets/{MOD_ID}/lang/es_mx.json", es)
    write_png(ROOT / "icon.png", BALL_SPRITE, pal(t="#a81628", T="#f03248"))
    print(f"Generated {len(ITEMS)} items and textures for {MOD_ID}.")


if __name__ == "__main__":
    main()
