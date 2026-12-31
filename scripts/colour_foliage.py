#!/usr/bin/env python3
# Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
"""Moves the turquoise leaves of the CC0 scenery palettes to natural greens.

Run once on fresh copies of the kit textures; pixels already moved are left
alone, so running it again changes nothing.
"""
import colorsys
import sys

from PIL import Image

FILES = [
    "assets/models/props/nature/hexagons_medieval.png",
    "assets/models/props/city/citybits_texture.png",
]


def leaf(r, g, b):
    h, s, v = colorsys.rgb_to_hsv(r / 255, g / 255, b / 255)
    deg = h * 360
    if not 105 < deg < 178 or s < 0.22:
        return r, g, b
    # Bluer leaves become the deeper pine greens.
    cool = (deg - 105) / 73
    out = colorsys.hsv_to_rgb((86 + 14 * cool) / 360, min(0.52, s * 0.8), v * 0.70)
    return tuple(round(c * 255) for c in out)


for f in sys.argv[1:] or FILES:
    im = Image.open(f)
    rgba = im.convert("RGBA")
    px = rgba.load()
    n = 0
    for y in range(rgba.height):
        for x in range(rgba.width):
            r, g, b, a = px[x, y]
            new = leaf(r, g, b)
            if new != (r, g, b):
                px[x, y] = (*new, a)
                n += 1
    rgba.convert(im.mode if im.mode in ("RGB", "RGBA") else "RGB").save(f, optimize=True)
    print(f, n, "pixels")
