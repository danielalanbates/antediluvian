#!/usr/bin/env python3
# Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
"""Compose and render the game's original score.

Every tune here is written out below as scale degrees; the instruments are
synthesised from plain maths, so there is no sampled or licensed material.
Each piece loops without a seam: tails that run past the end are folded back
onto the beginning before the reverb is applied (as a circular convolution).

    python3 scripts/gen_music.py [track ...]     # needs numpy and ffmpeg
"""
import pathlib
import subprocess
import sys

import numpy as np

SR = 32000
OUT = pathlib.Path(__file__).resolve().parent.parent / "assets" / "audio" / "music"

MODES = {
    "ionian": [0, 2, 4, 5, 7, 9, 11],
    "dorian": [0, 2, 3, 5, 7, 9, 10],
    "phrygian_dom": [0, 1, 4, 5, 7, 8, 10],
    "aeolian": [0, 2, 3, 5, 7, 8, 10],
    "mixolydian": [0, 2, 4, 5, 7, 9, 10],
    "harmonic": [0, 2, 3, 5, 7, 8, 11],
}


def hz(m):
    return 440.0 * 2 ** ((m - 69) / 12)


def env(n, a, r, hold=1.0):
    """Attack and release in seconds over n samples."""
    e = np.full(n, hold)
    a, r = min(int(a * SR), n // 2), min(int(r * SR), n // 2)
    if a:
        e[:a] *= np.sin(np.linspace(0, np.pi / 2, a)) ** 2
    if r:
        e[-r:] *= np.cos(np.linspace(0, np.pi / 2, r)) ** 2
    return e


# --- instruments: (midi, seconds, rng) -> mono samples -------------------

def lyre(m, d, rng):
    """Plucked gut string: decaying partials, slightly stretched."""
    f, n = hz(m), int(max(d, 2.4) * SR)
    t = np.arange(n) / SR
    out = np.zeros(n)
    for k in range(1, 13):
        fk = f * k * (1 + 0.00025 * k * k)
        if fk > SR * 0.45:
            break
        amp = abs(np.sin(np.pi * k * 0.19)) / k ** 1.15
        out += amp * np.exp(-t * (0.9 + 0.42 * k + f / 900)) * np.sin(2 * np.pi * fk * t + rng.uniform(0, 0.4))
    pick = rng.normal(0, 1, int(0.012 * SR)) * np.linspace(1, 0, int(0.012 * SR)) ** 2
    out[: len(pick)] += 0.10 * pick
    return out * env(n, 0.002, 0.25)


def flute(m, d, rng):
    f, n = hz(m), int((d + 0.12) * SR)
    t = np.arange(n) / SR
    vib = 0.0045 * np.sin(2 * np.pi * 4.9 * t + rng.uniform(0, 6)) * np.clip((t - 0.22) / 0.5, 0, 1)
    ph = 2 * np.pi * np.cumsum(f * (1 + vib - 0.012 * np.exp(-t * 28))) / SR
    tone = np.sin(ph) + 0.28 * np.sin(2 * ph) + 0.10 * np.sin(3 * ph) + 0.03 * np.sin(4 * ph)
    breath = rng.normal(0, 1, n)
    breath = np.convolve(breath, np.ones(6) / 6, "same") * (0.035 + 0.10 * np.exp(-t * 18))
    return (tone + breath) * env(n, 0.07, 0.16)


def strings(m, d, rng):
    """A small section: five detuned players through a soft low-pass."""
    f, n = hz(m), int((d + 0.5) * SR)
    t = np.arange(n) / SR
    out = np.zeros(n)
    for _ in range(5):
        det = 1 + rng.normal(0, 0.0018)
        ph = 2 * np.pi * f * det * t + rng.uniform(0, 6) + 0.05 * np.sin(2 * np.pi * rng.uniform(4.2, 5.6) * t)
        for k in range(1, 11):
            if f * k > 7000:
                break
            out += np.sin(k * ph) / k * np.exp(-((f * k) / 2300) ** 1.2)
    return out / 5 * env(n, 0.35, 0.6)


def choir(m, d, rng):
    f, n = hz(m), int((d + 0.7) * SR)
    t = np.arange(n) / SR
    out = np.zeros(n)
    for _ in range(4):
        det = 1 + rng.normal(0, 0.0022)
        ph = 2 * np.pi * f * det * t + rng.uniform(0, 6) + 0.09 * np.sin(2 * np.pi * rng.uniform(4.4, 5.4) * t)
        for k in range(1, 24):
            fk = f * k
            if fk > 4200:
                break
            # "ah": three broad formants.
            g = np.exp(-(((fk - 700) / 220) ** 2)) + 0.55 * np.exp(-(((fk - 1150) / 260) ** 2)) + 0.22 * np.exp(-(((fk - 2700) / 420) ** 2))
            out += (g + 0.12 / k) * np.sin(k * ph)
    return out / 6 * env(n, 0.5, 0.7)


def horn(m, d, rng):
    f, n = hz(m), int((d + 0.15) * SR)
    t = np.arange(n) / SR
    e = env(n, 0.09, 0.22)
    ph = 2 * np.pi * f * t + 0.03 * np.sin(2 * np.pi * 4.6 * t)
    out = np.zeros(n)
    for k in range(1, 12):
        if f * k > 6000:
            break
        out += np.sin(k * ph) / k ** 0.9 * e ** (0.7 + 0.32 * k)
    return out * 0.7


def bell(m, d, rng):
    f, n = hz(m), int(4.0 * SR)
    t = np.arange(n) / SR
    out = sum(a * np.exp(-t * q) * np.sin(2 * np.pi * f * r * t)
              for r, a, q in [(0.5, 0.35, 0.7), (1, 1, 1.1), (2.0, 0.5, 1.7), (2.76, 0.32, 2.6), (5.4, 0.12, 4.5)])
    return out * env(n, 0.002, 0.6) * 0.7


def bass(m, d, rng):
    f, n = hz(m), int((d + 0.25) * SR)
    t = np.arange(n) / SR
    out = sum(np.sin(2 * np.pi * f * k * t) / k ** 1.6 for k in range(1, 7))
    return out * np.exp(-t * 0.55) * env(n, 0.015, 0.3)


def frame_drum(_m, _d, rng):
    n = int(0.7 * SR)
    t = np.arange(n) / SR
    ph = 2 * np.pi * np.cumsum(62 + 46 * np.exp(-t * 26)) / SR
    skin = np.convolve(rng.normal(0, 1, n), np.ones(10) / 10, "same") * np.exp(-t * 42)
    return np.sin(ph) * np.exp(-t * 7.5) + 0.9 * skin


def rim(_m, _d, rng):
    n = int(0.12 * SR)
    t = np.arange(n) / SR
    x = rng.normal(0, 1, n)
    return (x - np.convolve(x, np.ones(5) / 5, "same")) * np.exp(-t * 60) * 0.55


def shaker(_m, _d, rng):
    n = int(0.16 * SR)
    t = np.arange(n) / SR
    x = np.diff(rng.normal(0, 1, n + 1))
    return x * np.exp(-((t - 0.03) / 0.035) ** 2) * 0.22


INST = dict(lyre=lyre, flute=flute, strings=strings, choir=choir, horn=horn, bell=bell, bass=bass,
            drum=frame_drum, rim=rim, shaker=shaker)
PAN = dict(lyre=-0.25, flute=0.22, strings=0.0, choir=0.0, horn=0.12, bell=-0.35, bass=0.0, drum=0.05, rim=0.4, shaker=-0.4)


class Score:
    def __init__(self, bpm, root, mode, bars, beats=4, seed=1):
        self.beat = 60 / bpm
        self.root, self.scale = root, MODES[mode]
        self.beats, self.bars = beats, bars
        self.n = int(round(bars * beats * self.beat * SR))
        self.buf = np.zeros((self.n, 2))
        self.rng = np.random.default_rng(seed)

    def midi(self, deg, octave=0):
        o, d = divmod(deg, 7)
        return self.root + 12 * (o + octave) + self.scale[d]

    def note(self, inst, beat, midi, beats, vol, pan=None):
        x = INST[inst](midi, beats * self.beat, self.rng) * vol
        # Real players are never exactly on the grid.
        at = int((beat * self.beat + self.rng.normal(0, 0.006)) * SR)
        p = PAN[inst] if pan is None else pan
        lr = np.stack([x * np.cos((p + 1) * np.pi / 4), x * np.sin((p + 1) * np.pi / 4)], 1)
        np.add.at(self.buf, (at + np.arange(len(x))) % self.n, lr)

    def tune(self, inst, start_bar, notes, vol, octave=1):
        """notes: "degree:beats" separated by spaces, "-" for a rest."""
        b = start_bar * self.beats
        for tok in notes.split():
            d, l = tok.split(":")
            l = float(l)
            if d != "-":
                accent = 1.0 if b % self.beats == 0 else 0.86
                self.note(inst, b, self.midi(int(d), octave), l, vol * accent * self.rng.uniform(0.92, 1.05))
            b += l
        got = b / self.beats - start_bar
        assert abs(got - round(got)) < 1e-6, f"tune at bar {start_bar} is {got} bars long"

    def chords(self, start_bar, degs, fn):
        for i, d in enumerate(degs):
            fn(self, (start_bar + i) * self.beats, d)

    def finish(self, wet, decay, gain):
        n = self.n
        m = min(int(decay * 1.6 * SR), n)
        t = np.arange(m) / SR
        ir = np.zeros((n, 2))
        noise = self.rng.normal(0, 1, (m, 2))
        noise = np.stack([np.convolve(noise[:, c], np.ones(4) / 4, "same") for c in (0, 1)], 1)
        ir[:m] = noise * np.exp(-t * 6.9 / decay)[:, None] * np.clip(t / 0.02, 0, 1)[:, None]
        ir /= np.sqrt((ir ** 2).sum(0))
        rev = np.fft.irfft(np.fft.rfft(self.buf, axis=0) * np.fft.rfft(ir, axis=0), n, axis=0)
        x = self.buf + wet * rev
        # Rumble out, then a gentle limiter.
        X = np.fft.rfft(x, axis=0)
        f = np.fft.rfftfreq(n, 1 / SR)
        X *= (f ** 4 / (f ** 4 + 38.0 ** 4))[:, None]
        x = np.fft.irfft(X, n, axis=0)
        x *= gain / np.sqrt((x ** 2).mean())
        return np.tanh(x * 1.1) / 1.1


# --- accompaniment patterns (score, first beat, chord degree) -------------

def pad(inst, vol, octave=0, voices=(0, 2, 4)):
    def go(s, b, d):
        for v in voices:
            s.note(inst, b, s.midi(d + v, octave), s.beats, vol, pan=(v - 2) * 0.2)
    return go


def arp(inst, vol, order, step, octave=0):
    def go(s, b, d):
        for i, v in enumerate(order):
            s.note(inst, b + i * step, s.midi(d + v, octave), step * 1.5, vol * (1.0 if i == 0 else 0.72))
    return go


def low(vol, hits=((0, 0, 2), (2, 4, 2))):
    def go(s, b, d):
        for at, v, l in hits:
            s.note("bass", b + at, s.midi(d + v, -2 if d + v >= 5 else -1), l, vol)
    return go


def beat(s, bars, pattern, vol, start=0):
    """pattern: {instrument: [beats]} for one bar."""
    for bar in range(start, start + bars):
        for inst, hits in pattern.items():
            for h in hits:
                s.note(inst, bar * s.beats + h, 0, 0, vol * (1.0 if h == 0 else 0.7) * s.rng.uniform(0.85, 1.1))


def eden():
    """The garden road: a walking tune in D, lyre and flute."""
    s = Score(84, 50, "ionian", 32, seed=11)
    A = [0, 3, 0, 4, 5, 3, 4, 0]
    B = [5, 2, 3, 0, 5, 3, 1, 4]
    prog = A + B + A + [3, 4, 5, 2, 3, 4, 0, 0]
    s.chords(0, prog, arp("lyre", 0.20, [0, 4, 7, 9, 7, 4, 9, 4], 0.5))
    s.chords(8, prog[8:], pad("strings", 0.055))
    s.chords(4, prog[4:], low(0.16))
    tA = "4:1.5 5:.5 4:1 2:1 3:1.5 4:.5 5:2 4:1 2:1 0:1 2:1 1:3 -:1 5:1.5 4:.5 5:1 7:1 5:1 3:1 5:2 4:1 3:1 1:1 2:1 0:3 -:1"
    tB = "7:1.5 8:.5 9:2 8:1 7:1 6:2 5:1 7:1 5:1 3:1 4:3 -:1 5:1 7:1 9:1 7:1 8:1.5 7:.5 5:2 3:1 4:1 5:1 3:1 4:3 -:1"
    tC = "5:1 3:1 5:1 7:1 6:1 4:1 8:2 7:1.5 8:.5 9:1 7:1 6:3 -:1 5:1 7:1 5:1 3:1 4:1 6:1 8:1 6:1 7:4 -:4"
    s.tune("lyre", 0, tA, 0.24, 1)
    s.tune("flute", 8, tB, 0.17, 1)
    s.tune("flute", 16, tA, 0.17, 1)
    s.tune("strings", 16, "2:4 3:4 2:4 4:4 5:4 3:4 4:4 2:4", 0.05, 1)
    s.tune("flute", 24, tC, 0.17, 1)
    beat(s, 24, {"drum": [0, 2.5], "shaker": [1, 2, 3, 3.5]}, 0.13, 8)
    return s.finish(0.35, 1.8, 0.12)


def hermon():
    """High snow: open fifths, slow horn over a choir."""
    s = Score(66, 45, "dorian", 24, seed=23)
    prog = [0, 0, 0, 6, 3, 5, 0, 4] + [2, 4, 3, 0, 2, 6, 0, 4] + [0, 3, 4, 2, 3, 6, 0, 0]
    s.chords(0, prog, pad("strings", 0.075, 0, (0, 4, 7)))
    s.chords(8, prog[8:], pad("choir", 0.065, 1))
    s.chords(0, prog, low(0.17, ((0, 0, 4),)))
    s.chords(0, prog, arp("bell", 0.05, [7, 11, 14], 1.0, 1))
    s.tune("horn", 2, "0:2 4:2 3:1 2:1 1:1 2:1 0:6 -:2 4:2 7:2", 0.15, 0)
    s.tune("horn", 8, "4:3 5:1 6:2 4:2 5:2 3:1 1:1 2:4 4:3 5:1 6:2 8:2 7:3 6:1 4:4", 0.15, 0)
    s.tune("flute", 16, "7:3 6:1 5:2 3:2 4:3 3:1 2:4 3:2 5:2 6:1 5:1 4:1 1:1 2:1 1:1 0:6", 0.14, 1)
    beat(s, 16, {"drum": [0], "rim": [2.5]}, 0.15, 8)
    return s.finish(0.55, 3.2, 0.115)


def nephilim():
    """Canyons of the giants: a heavy caravan step."""
    s = Score(92, 50, "phrygian_dom", 32, seed=37)
    prog = [0, 0, 1, 0, 0, 1, 0, 0] + [0, 5, 1, 0, 3, 6, 1, 0] + [0, 1, 0, 0, 0, 0, 1, 0] + [5, 6, 0, 0, 3, 1, 0, 0]
    s.chords(0, prog, pad("strings", 0.06, -1, (0, 4, 7)))
    s.chords(0, prog, low(0.2, ((0, 0, 1.4), (1.5, 0, 1), (3, 4, 1))))
    s.chords(0, prog, arp("lyre", 0.15, [0, 4, 7, 4, 8, 7, 4, 7], 0.5))
    t1 = "4:1.5 5:.5 4:.5 3:.5 2:1 1:1 2:.5 3:.5 2:1 1:1 0:1.5 1:.5 2:1 3:1 4:3 -:1"
    t2 = "7:1.5 8:.5 7:.5 6:.5 5:1 4:1 5:.5 6:.5 5:1 4:1 3:1 4:.5 3:.5 2:1 1:1 0:3 -:1"
    s.tune("flute", 4, t1, 0.16, 1)
    s.tune("horn", 8, "0:2 4:2 5:1 4:1 2:2 1:2 3:2 2:4 3:2 5:2 6:2 5:1 4:1 5:1 4:1 3:1 1:1 0:4", 0.13, 0)
    s.tune("flute", 16, t1, 0.16, 1)
    s.tune("flute", 20, t2, 0.16, 1)
    s.tune("strings", 24, "5:4 6:4 7:4 4:4 3:4 1:4 0:8", 0.09, 1)
    beat(s, 28, {"drum": [0, 1.5, 3], "rim": [1, 2, 2.5, 3.5], "shaker": [0.5, 1.5, 2.5]}, 0.2, 4)
    return s.finish(0.35, 2.0, 0.12)


def enoch():
    """The first city: smithies and stone streets, in five."""
    s = Score(104, 43, "aeolian", 32, beats=5, seed=41)
    prog = ([0, 5, 3, 4] * 2 + [2, 6, 3, 0, 5, 3, 1, 4]) * 2
    s.chords(0, prog, arp("lyre", 0.16, [0, 4, 7, 9, 7, 4, 7, 9, 11, 7], 0.5, 1))
    s.chords(4, prog[4:], low(0.2, ((0, 0, 1.5), (3, 4, 1.5))))
    s.chords(8, prog[8:], pad("strings", 0.06, 0))
    s.tune("horn", 8, "4:3 3:2 6:3 5:2 5:3 3:2 2:5 4:3 5:2 7:3 5:2 3:2 4:1 5:2 6:5", 0.14, 0)
    s.tune("flute", 16, "7:3 6:1 7:1 5:3 7:2 5:3 4:1 3:1 4:5 7:3 8:1 9:1 7:3 5:2 5:3 4:1 3:1 6:5", 0.14, 1)
    s.tune("horn", 24, "4:3 3:2 6:3 5:2 5:3 3:2 2:5 4:3 5:2 7:3 5:2 3:2 4:1 5:2 4:5", 0.14, 0)
    beat(s, 28, {"drum": [0, 3], "bell": []}, 0.2, 4)
    for bar in range(4, 32):
        s.note("bell", bar * 5 + 1.5, 86, 1, 0.022, 0.5)
        s.note("rim", bar * 5 + 4, 0, 0, 0.13)
    return s.finish(0.4, 2.4, 0.12)


def flood():
    """The last days: slow, minor, and the water rising."""
    s = Score(58, 45, "harmonic", 20, seed=53)
    prog = [0, 5, 3, 4, 0, 5, 1, 4] + [3, 0, 5, 4] + [0, 5, 3, 4, 5, 3, 4, 0]
    s.chords(0, prog, pad("strings", 0.09, 0))
    s.chords(4, prog[4:], pad("choir", 0.08, 1, (0, 2, 4)))
    s.chords(0, prog, low(0.2, ((0, 0, 4),)))
    s.chords(0, prog, arp("lyre", 0.12, [0, 4, 7, 9, 11, 9, 7, 4], 0.5))
    s.tune("strings", 4, "4:3 5:1 7:2 5:2 3:3 1:1 4:4", 0.12, 1)
    s.tune("flute", 8, "5:2 3:2 4:2 2:2 3:1 2:1 0:1 2:1 1:2 -:2", 0.13, 1)
    s.tune("strings", 12, "4:3 5:1 7:2 9:2 8:2 5:2 6:4 7:3 5:1 5:2 3:2 4:1 3:1 1:1 -1:1 0:4", 0.13, 1)
    beat(s, 12, {"drum": [0, 0.5]}, 0.2, 8)
    return s.finish(0.6, 3.6, 0.115)


def town():
    """Hearth music for the villages and capitals: a round dance in three."""
    s = Score(116, 55, "mixolydian", 32, beats=3, seed=61)
    prog = [0, 0, 6, 0, 3, 0, 6, 4] + [0, 0, 6, 0, 3, 0, 4, 0] + [3, 0, 6, 0, 3, 0, 1, 4] + [0, 0, 6, 0, 3, 0, 4, 0]
    s.chords(0, prog, arp("lyre", 0.17, [0, 7, 9], 1.0, -1))
    s.chords(8, prog[8:], arp("lyre", 0.08, [4, 7, 9, 11, 9, 7], 0.5))
    s.chords(0, prog, low(0.16, ((0, 0, 2.5),)))
    a = "4:1 2:1 0:1 4:1.5 5:.5 4:1 3:1 1:1 6:1 4:3 5:1 3:1 5:1 7:1 4:1 2:1 "
    s.tune("flute", 0, a + "3:1 1:1 3:1 1:3", 0.15, 1)
    s.tune("flute", 8, a + "3:1 1:1 -1:1 0:3", 0.15, 1)
    s.tune("strings", 16, "5:2 7:1 7:3 6:2 4:1 4:3 5:2 7:1 9:2 7:1 8:1 7:1 5:1 6:3", 0.09, 1)
    s.tune("flute", 24, a + "3:1 1:1 -1:1 0:3", 0.15, 1)
    s.tune("lyre", 24, a + "3:1 1:1 -1:1 0:3", 0.12, 2)
    beat(s, 24, {"drum": [0], "rim": [1, 2], "shaker": [0.5, 1.5, 2.5]}, 0.12, 8)
    return s.finish(0.28, 1.4, 0.11)


def dungeon():
    """Under the hills: a drone, dripping bells, something breathing."""
    s = Score(54, 38, "phrygian_dom", 16, seed=71)
    prog = [0, 0, 1, 0, 0, 5, 1, 0, 3, 0, 1, 0, 0, 6, 1, 0]
    s.chords(0, prog, pad("strings", 0.1, 0, (0, 4)))
    s.chords(0, prog, low(0.2, ((0, 0, 4),)))
    s.chords(4, prog[4:], pad("choir", 0.075, 1, (0, 4)))
    for b in range(0, 64, 2):
        if s.rng.random() < 0.7:
            s.note("bell", b + s.rng.choice([0, 0.5, 1.5]), s.midi(int(s.rng.choice([0, 1, 4, 5, 7])), 3), 1, 0.045, s.rng.uniform(-0.8, 0.8))
    s.tune("horn", 8, "0:3 1:1 0:4 1:2 4:2 0:4 0:3 1:1 2:2 1:2 1:2 -1:2 0:4", 0.10, 1)
    beat(s, 16, {"drum": [0, 3.5]}, 0.2)
    return s.finish(0.7, 4.0, 0.10)


def battle():
    """Fighting: short, driven, and made to be cut in and out."""
    s = Score(138, 50, "aeolian", 24, seed=83)
    prog = [0, 0, 5, 6, 0, 0, 3, 4] + [0, 0, 5, 6, 3, 4, 0, 0] + [5, 5, 6, 6, 3, 3, 4, 4]
    for bar, d in enumerate(prog):
        for i in range(8):
            v = [0, 0, 4, 0, 7, 0, 4, 2][i]
            s.note("bass", bar * 4 + i * 0.5, s.midi(d + v, -1 if d < 4 else -2), 0.4, 0.17 * (1.2 if i % 4 == 0 else 0.8))
    s.chords(0, prog, pad("strings", 0.07, 0))
    s.tune("horn", 0, "0:1.5 0:.5 4:2 2:1 1:1 2:1 4:1 5:3 4:1 6:2 4:2 7:1.5 7:.5 4:2 2:1 1:1 0:2 3:2 5:2 4:2 1:2", 0.16, 0)
    s.tune("strings", 8, "7:3 6:1 4:4 5:2 7:2 8:4 7:2 5:2 6:2 4:2 7:6 -:2", 0.13, 1)
    s.tune("horn", 8, "4:3 4:1 2:4 3:2 5:2 6:4 5:2 3:2 4:2 1:2 4:6 -:2", 0.12, 0)
    s.tune("horn", 16, "5:3 5:1 7:4 6:3 6:1 8:4 7:3 5:1 3:4 4:2 5:1 6:1 4:4", 0.16, 0)
    beat(s, 24, {"drum": [0, 0.75, 1.5, 2, 3, 3.5], "rim": [1, 3], "shaker": [0.5, 1.5, 2.5, 3.5]}, 0.24)
    return s.finish(0.25, 1.3, 0.125)


def title():
    """The first thing a player hears: the Eden tune, slow, with a choir."""
    s = Score(63, 50, "ionian", 16, seed=97)
    prog = [0, 3, 0, 4, 5, 3, 4, 0] + [5, 2, 3, 0, 3, 4, 0, 0]
    s.chords(0, prog, pad("strings", 0.07, 0))
    s.chords(8, prog[8:], pad("choir", 0.07, 1))
    s.chords(0, prog, low(0.17, ((0, 0, 4),)))
    s.chords(0, prog, arp("lyre", 0.15, [0, 4, 7, 9, 11, 9, 7, 4], 0.5))
    s.tune("flute", 0, "4:1.5 5:.5 4:1 2:1 3:1.5 4:.5 5:2 4:1 2:1 0:1 2:1 1:3 -:1 5:1.5 4:.5 5:1 7:1 5:1 3:1 5:2 4:1 3:1 1:1 2:1 0:3 -:1", 0.14, 1)
    s.tune("horn", 8, "7:1.5 8:.5 9:2 8:1 7:1 6:2 5:1 7:1 5:1 3:1 4:3 -:1 3:2 5:2 6:2 8:2 7:6 -:2", 0.14, 0)
    return s.finish(0.5, 2.8, 0.115)


TRACKS = dict(eden=eden, hermon=hermon, nephilim=nephilim, enoch=enoch, flood=flood, town=town,
              dungeon=dungeon, battle=battle, title=title)

if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[1:] or TRACKS:
        x = TRACKS[name]()
        assert np.isfinite(x).all() and np.abs(x).max() <= 1.0
        pcm = (x * 32767).astype("<i2").tobytes()
        path = OUT / f"{name}.ogg"
        subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "s16le", "-ar", str(SR), "-ac", "2", "-i", "-",
                        "-map_metadata", "-1", "-fflags", "+bitexact", "-c:a", "libvorbis", "-q:a", "1", str(path)],
                       input=pcm, check=True)
        seam = np.abs(x[0] - x[-1]).max()
        print(f"{name:9} {len(x)/SR:6.1f}s peak {np.abs(x).max():.2f} rms {np.sqrt((x**2).mean()):.3f} seam {seam:.3f} {path.stat().st_size//1024} KB")
