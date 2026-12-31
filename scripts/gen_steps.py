#!/usr/bin/env python3
# Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
"""Synthesize footsteps on five kinds of ground, three takes each, and the
rain and wind loops the weather uses. No external samples; fixed seed.

    python3 scripts/gen_steps.py
"""
import os
import subprocess

import numpy as np

SR = 22050
rng = np.random.default_rng(11)
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def band(n, lo, hi):
    """Noise between two frequencies."""
    spec = np.fft.rfft(rng.standard_normal(n))
    f = np.fft.rfftfreq(n, 1 / SR)
    spec *= 1 / (1 + (lo / np.maximum(f, 1)) ** 6) / (1 + (f / hi) ** 6)
    x = np.fft.irfft(spec, n)
    return x / (np.abs(x).max() + 1e-9)


def hit(n, at, attack, decay):
    t = np.arange(n) / SR - at
    return np.where(t < 0, 0, np.minimum(t / attack, 1) * np.exp(-np.maximum(t - attack, 0) / decay))


def thud(n, at, hz, decay):
    t = np.maximum(np.arange(n) / SR - at, 0)
    return np.sin(2 * np.pi * hz * t * np.exp(-t * 4)) * hit(n, at, 0.004, decay)


def grit(n, lo, hi, grains, spread):
    """Many tiny clicks: gravel, snow, leaves."""
    x = np.zeros(n)
    for _ in range(grains):
        at = 0.01 + spread * rng.random() ** 1.6
        x += rng.uniform(0.3, 1) * band(n, lo, hi) * hit(n, at, 0.001, rng.uniform(0.004, 0.014))
    return x


def step(kind):
    n = int(SR * 0.30)
    heel, toe = 0.005, rng.uniform(0.055, 0.075)
    if kind == "grass":
        x = 0.5 * thud(n, heel, 82, 0.035) + 0.5 * band(n, 900, 5200) * hit(n, 0.01, 0.02, 0.045) + 0.25 * grit(n, 2000, 7000, 7, 0.10)
    elif kind == "earth":
        x = 0.8 * thud(n, heel, 95, 0.040) + 0.3 * band(n, 300, 2400) * hit(n, toe, 0.004, 0.03) + 0.3 * grit(n, 1500, 5200, 9, 0.11)
    elif kind == "stone":
        x = 0.6 * thud(n, heel, 150, 0.022) + 0.5 * band(n, 700, 3600) * hit(n, heel, 0.001, 0.014) + 0.35 * band(n, 900, 4200) * hit(n, toe, 0.001, 0.012)
    elif kind == "water":
        x = 0.4 * thud(n, heel, 120, 0.05) + 0.7 * band(n, 350, 3000) * hit(n, 0.01, 0.018, 0.07)
        for _ in range(4):
            at, hz = rng.uniform(0.04, 0.16), rng.uniform(420, 980)
            t = np.maximum(np.arange(n) / SR - at, 0)
            x += 0.22 * np.sin(2 * np.pi * hz * (t + 3 * t * t)) * hit(n, at, 0.003, 0.018)
    else:  # snow
        x = 0.35 * thud(n, heel, 70, 0.04) + 0.9 * grit(n, 1200, 4600, 16, 0.13)
    fade = np.minimum((n - np.arange(n)) / (0.03 * SR), 1)
    return x * fade


def loop(kind):
    n, f = int(SR * 14), int(SR * 2)
    t = np.arange(n) / SR
    if kind == "rain":
        x = 0.6 * band(n, 900, 7000) + 0.25 * band(n, 200, 900)
        for _ in range(900):  # single drops on leaves
            s = rng.integers(0, n - 400)
            tt = np.arange(400) / SR
            x[s:s + 400] += rng.uniform(0.05, 0.3) * np.sin(2 * np.pi * rng.uniform(1500, 4200) * tt) * np.exp(-tt * 320)
    else:
        gust = 0.55 + 0.3 * np.sin(2 * np.pi * t / 7) + 0.15 * np.sin(2 * np.pi * t / 2.8 + 1)
        x = band(n, 90, 620) * gust + 0.25 * band(n, 500, 1500) * gust**2
    w = np.linspace(0, 1, f)
    x[:f] = x[:f] * np.sqrt(w) + x[-f:] * np.sqrt(1 - w)
    return x[: n - f]


def save(path, x, level):
    x = x / (np.abs(x).max() + 1e-9) * level
    p = subprocess.run(
        ["ffmpeg", "-y", "-f", "s16le", "-ar", str(SR), "-ac", "1", "-i", "-", "-map_metadata", "-1",
         "-c:a", "vorbis", "-strict", "-2", "-sample_fmt", "fltp", "-ac", "2", path],
        input=(x * 32767).astype(np.int16).tobytes(), capture_output=True)
    assert p.returncode == 0, p.stderr[-300:]
    print(os.path.relpath(path, ROOT), os.path.getsize(path) // 1024, "KB")


if __name__ == "__main__":
    os.makedirs(f"{ROOT}/assets/audio/steps", exist_ok=True)
    for kind in ["grass", "earth", "stone", "water", "snow"]:
        for take in range(3):
            save(f"{ROOT}/assets/audio/steps/{kind}_{take}.ogg", step(kind), 0.7)
    for kind in ["rain", "wind"]:
        save(f"{ROOT}/assets/audio/ambient/{kind}.ogg", loop(kind), 0.4)
