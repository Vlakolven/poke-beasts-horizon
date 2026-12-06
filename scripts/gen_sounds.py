#!/usr/bin/env python3
"""Procedural OGG Vorbis sound synthesizer for PokeBeasts v3.0.0.
Generates distinct custom vocalizations (ambient/hurt/death) for all 20 custom animals & monsters
plus 15 Smash Bros Ultimate UI & gameplay sound effects, and writes assets/poke_beasts/sounds.json.
Requires ffmpeg on PATH (preinstalled on GitHub Actions ubuntu-latest)."""

import json
import math
import os
import random
import shutil
import struct
import subprocess
import tempfile
import wave

MOD = "poke_beasts"
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SR = 22050


def clamp(v, lo=-1.0, hi=1.0):
    return lo if v < lo else (hi if v > hi else v)


def env_ad(t, dur, attack=0.015, decay_pow=1.6):
    if t < attack:
        return t / max(attack, 1e-5)
    rem = max(0.0, 1.0 - (t - attack) / max(dur - attack, 1e-5))
    return rem ** decay_pow


def synth_creature(dur, f0, f1, vib_hz, vib_amt, growl_hz, noise_amt, harmonics, seed):
    rng = random.Random(seed)
    n = int(SR * dur)
    samples = []
    phase = 0.0
    lp = 0.0
    for i in range(n):
        t = i / SR
        u = t / dur
        freq = f0 * ((f1 / max(f0, 1.0)) ** u)
        freq += math.sin(2.0 * math.pi * vib_hz * t) * vib_amt
        phase += 2.0 * math.pi * max(20.0, freq) / SR
        sig = 0.0
        for h_idx, h_amp in enumerate(harmonics, 1):
            sig += math.sin(phase * h_idx) * h_amp
        if growl_hz > 0:
            am = 0.65 + 0.35 * math.sin(2.0 * math.pi * growl_hz * t)
            sig *= am
        if noise_amt > 0:
            raw_n = rng.uniform(-1.0, 1.0)
            lp = lp * 0.72 + raw_n * 0.28
            sig += lp * noise_amt
        sig = math.tanh(sig * 1.15) * env_ad(t, dur, attack=0.02, decay_pow=1.4)
        samples.append(clamp(sig * 0.82))
    return samples


def synth_tones(notes, wave_type="tri", shimmer=0.0):
    """notes: list of (start_s, dur_s, f_start, f_end, amp)"""
    total = max(s + d for s, d, _, _, _ in notes) + 0.04
    n = int(SR * total)
    buf = [0.0] * n
    for start_s, dur_s, f0, f1, amp in notes:
        i0 = int(start_s * SR)
        m = int(dur_s * SR)
        ph = 0.0
        for k in range(m):
            idx = i0 + k
            if idx >= n:
                break
            t = k / SR
            u = k / max(m, 1)
            f = f0 + (f1 - f0) * u
            ph += 2.0 * math.pi * f / SR
            if wave_type == "sin":
                v = math.sin(ph)
            elif wave_type == "saw":
                v = 0.6 * math.sin(ph) + 0.28 * math.sin(2 * ph) + 0.14 * math.sin(3 * ph)
            elif wave_type == "square":
                v = 0.75 * math.sin(ph) + 0.25 * math.sin(3 * ph) + 0.12 * math.sin(5 * ph)
            else:
                # crisp triangle/bell hybrid
                v = 0.72 * math.sin(ph) + 0.22 * math.sin(2.0 * ph) + 0.10 * math.sin(4.0 * ph)
            if shimmer > 0:
                v += shimmer * math.sin(ph * 3.01) * (1.0 - u)
            buf[idx] += v * amp * env_ad(t, dur_s, attack=0.008, decay_pow=1.7)
    return [clamp(math.tanh(x) * 0.85) for x in buf]


def write_ogg(rel_sound_path, samples, ffmpeg_bin):
    out_ogg = os.path.join(ROOT, f"assets/{MOD}/sounds/{rel_sound_path}.ogg")
    os.makedirs(os.path.dirname(out_ogg), exist_ok=True)
    if not ffmpeg_bin:
        return False
    with tempfile.NamedTemporaryFile(suffix=".wav", delete=False) as tf:
        wav_path = tf.name
    try:
        with wave.open(wav_path, "wb") as wf:
            wf.setnchannels(1)
            wf.setsampwidth(2)
            wf.setframerate(SR)
            raw = struct.pack(f"<{len(samples)}h", *[int(clamp(s) * 32000) for s in samples])
            wf.writeframes(raw)
        subprocess.run(
            [ffmpeg_bin, "-y", "-loglevel", "error", "-i", wav_path, "-c:a", "libvorbis", "-q:a", "2", out_ogg],
            check=True,
        )
        return True
    finally:
        if os.path.exists(wav_path):
            os.remove(wav_path)


def main():
    ffmpeg_bin = shutil.which("ffmpeg")
    sounds_json = {}

    # 20 Custom Animals & Monsters: (f0, f1, dur, vib_hz, vib_amt, growl_hz, noise_amt, harmonics)
    creatures = {
        "giraffe":        (260, 210, 0.55, 6, 12, 16, 0.12, [1.0, 0.45, 0.20]),
        "forest_bear":    (105,  72, 0.65, 5,  8, 28, 0.28, [1.0, 0.65, 0.40, 0.20]),
        "lion":           (145,  82, 0.72, 7, 15, 34, 0.34, [1.0, 0.75, 0.45, 0.25]),
        "tiger":          (175,  96, 0.60, 8, 18, 42, 0.36, [1.0, 0.70, 0.50, 0.25]),
        "crocodile":      ( 88,  64, 0.52, 4,  5, 24, 0.38, [1.0, 0.55, 0.35, 0.25]),
        "shark":          (130,  78, 0.48, 3,  6, 18, 0.52, [0.8, 0.40, 0.20]),
        "eagle":          (1420, 980, 0.55, 14, 70, 0, 0.14, [1.0, 0.50, 0.25]),
        "capybara":       (420, 360, 0.36, 12, 22, 10, 0.08, [1.0, 0.35, 0.15]),
        "elephant":       (280, 520, 0.78, 9, 28, 32, 0.22, [1.0, 0.85, 0.65, 0.45, 0.25]),
        "penguin":        (560, 460, 0.34, 18, 35, 22, 0.10, [1.0, 0.55, 0.25]),
        "gorilla":        (118,  76, 0.62, 6, 14, 38, 0.30, [1.0, 0.80, 0.45, 0.25]),
        "rhino":          ( 92,  58, 0.64, 4,  7, 30, 0.40, [1.0, 0.70, 0.45, 0.30]),
        "orca":           (680, 420, 0.72, 7, 38, 0, 0.16, [1.0, 0.35, 0.18]),
        "arctic_fox":     (780, 540, 0.38, 15, 40, 12, 0.10, [1.0, 0.45, 0.20]),
        "phoenix":        (920, 1380, 0.68, 11, 55, 0, 0.22, [1.0, 0.60, 0.40, 0.22]),
        "shadow_stalker": (210, 115, 0.68, 13, 35, 46, 0.35, [0.9, 0.50, 0.65, 0.30]),
        "magma_drake":    (125,  68, 0.78, 6, 16, 40, 0.45, [1.0, 0.80, 0.55, 0.35]),
        "frost_golem":    ( 76,  52, 0.66, 3,  6, 22, 0.32, [1.0, 0.30, 0.65, 0.45]),
        "storm_griffin":  (880, 520, 0.62, 16, 65, 36, 0.36, [1.0, 0.65, 0.45, 0.30]),
        "crystal_dragon": (340, 620, 0.80, 9, 32, 24, 0.18, [1.0, 0.45, 0.70, 0.50, 0.30]),
    }

    written = 0
    for idx, (cid, (f0, f1, dur, vib_hz, vib_amt, growl, noise, harm)) in enumerate(creatures.items()):
        # Ambient
        amb_path = f"mob/{cid}_ambient"
        sounds_json[f"mob.{cid}.ambient"] = {"sounds": [f"{MOD}:{amb_path}"]}
        if write_ogg(amb_path, synth_creature(dur, f0, f1, vib_hz, vib_amt, growl, noise, harm, idx * 17 + 1), ffmpeg_bin):
            written += 1

        # Hurt (sharper, shorter, higher pitch snap)
        hurt_path = f"mob/{cid}_hurt"
        sounds_json[f"mob.{cid}.hurt"] = {"sounds": [f"{MOD}:{hurt_path}"]}
        if write_ogg(hurt_path, synth_creature(0.28, f0 * 1.45, f1 * 0.85, vib_hz * 1.5, vib_amt * 1.3, growl + 15, noise + 0.15, harm, idx * 17 + 2), ffmpeg_bin):
            written += 1

        # Death (descending dramatic fade)
        death_path = f"mob/{cid}_death"
        sounds_json[f"mob.{cid}.death"] = {"sounds": [f"{MOD}:{death_path}"]}
        if write_ogg(death_path, synth_creature(0.70, f0 * 1.1, max(35.0, f1 * 0.42), vib_hz * 0.7, vib_amt, growl, noise + 0.12, harm, idx * 17 + 3), ffmpeg_bin):
            written += 1

    # 15 Smash Bros Ultimate UI & Gameplay Sound Effects!
    ui_fx = {
        "ui.hover": synth_tones([(0.0, 0.055, 1180, 1480, 0.35)], "tri"),
        "ui.click": synth_tones([(0.0, 0.07, 520, 980, 0.55), (0.04, 0.09, 1040, 1320, 0.45)], "saw"),
        "ui.tab": synth_tones([(0.0, 0.10, 420, 880, 0.42), (0.03, 0.11, 660, 1180, 0.36)], "tri", shimmer=0.15),
        "ui.open": synth_tones([(0.0, 0.09, 523.25, 523.25, 0.45), (0.06, 0.10, 659.25, 659.25, 0.48), (0.12, 0.18, 783.99, 1046.5, 0.52)], "tri", shimmer=0.18),
        "ui.close": synth_tones([(0.0, 0.08, 740, 520, 0.42), (0.06, 0.10, 480, 320, 0.36)], "tri"),
        "fx.smash_deploy": synth_tones([(0.0, 0.12, 220, 440, 0.65), (0.05, 0.22, 440, 880, 0.55), (0.10, 0.28, 659.25, 1318.5, 0.45)], "saw", shimmer=0.22),
        "fx.smash_vs": synth_tones([(0.0, 0.30, 110, 72, 0.78), (0.04, 0.25, 330, 660, 0.55), (0.14, 0.40, 440, 880, 0.62)], "saw"),
        "fx.smash_ko": synth_tones([(0.0, 0.28, 180, 48, 0.85), (0.03, 0.22, 620, 140, 0.55)], "square"),
        "fx.capture_shake": synth_tones([(0.0, 0.09, 340, 460, 0.52), (0.10, 0.09, 460, 320, 0.48)], "tri"),
        "fx.capture_success": synth_tones([(0.0, 0.10, 523.25, 523.25, 0.55), (0.10, 0.10, 659.25, 659.25, 0.58), (0.20, 0.11, 783.99, 783.99, 0.62), (0.32, 0.36, 1046.5, 1046.5, 0.68)], "tri", shimmer=0.25),
        "fx.capture_pc": synth_tones([(0.0, 0.08, 660, 990, 0.45), (0.08, 0.08, 990, 1320, 0.50), (0.16, 0.22, 1320, 1760, 0.55)], "sin", shimmer=0.20),
        "fx.super_effective": synth_tones([(0.0, 0.07, 880, 1320, 0.60), (0.06, 0.14, 1320, 1760, 0.62)], "saw", shimmer=0.20),
        "fx.not_effective": synth_tones([(0.0, 0.14, 210, 135, 0.55)], "tri"),
        "fx.boss_appear": synth_tones([(0.0, 0.45, 98, 92, 0.78), (0.12, 0.45, 146.8, 138.6, 0.65), (0.26, 0.55, 196, 185, 0.60)], "saw"),
        "fx.nightfall_scared": synth_tones([(0.0, 0.11, 78, 52, 0.75), (0.18, 0.13, 86, 54, 0.80), (0.42, 0.11, 78, 52, 0.70), (0.60, 0.15, 86, 50, 0.76)], "sin"),
    }

    for key, samples in ui_fx.items():
        rel = key.replace(".", "/")
        sounds_json[key] = {"sounds": [f"{MOD}:{rel}"]}
        if write_ogg(rel, samples, ffmpeg_bin):
            written += 1

    out_json = os.path.join(ROOT, f"assets/{MOD}/sounds.json")
    os.makedirs(os.path.dirname(out_json), exist_ok=True)
    with open(out_json, "w", encoding="utf-8", newline="\n") as f:
        json.dump(sounds_json, f, indent=2, ensure_ascii=False)

    if ffmpeg_bin:
        print(f"Generated {written} custom .ogg sound files + sounds.json ({len(sounds_json)} events).")
    else:
        print(f"Wrote sounds.json ({len(sounds_json)} events). ffmpeg not found locally — CI will encode .ogg files.")


if __name__ == "__main__":
    main()
