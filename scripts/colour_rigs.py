#!/usr/bin/env python3
# Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
"""Give the humanoid and herd rigs their colours.

Their materials were converted without a base colour, which glTF draws as pure
white. This writes one per material name, per model. Safe to run again.

    python3 scripts/colour_rigs.py
"""
import glob, json, os, struct, sys

ROOT = os.path.join(os.path.dirname(__file__), "..", "assets", "models")
SKIN = "a9714b"
COMMON = {
    "Face": "2a1d18", "Eyes": "14100e", "Hair": "3b2417", "Gold": "c8963a", "Belt": "4d3220", "Black": "24211f",
    "Red": "8f2d25", "Brown": "5e3f27", "Beige": "c9ae82", "Grey": "77777a", "White": "e9e2d4", "Pink": "cf9189",
    "Teeth": "e6dcc0", "Bones": "d9cfb4", "Guts": "8c2f35", "Brain": "b66f77", "Skin": SKIN,
}
MODELS = {
    "Elf": {"Skin": "c08a63", "Clothes": "3f6b3c", "Hat": "2f5330"},
    "Goblin_Female": {"Skin": "6f8f45", "Pants": "5a4028", "Shirt": "7c5a34", "Hair": "2a2018"},
    "Goblin_Male": {"Skin": "64863f", "Pants": "5a3f26"},
    "Knight_Golden_Male": {"Armor": "c79a3f", "Armor_Dark": "7a5a28", "Detail": "3a2c22"},
    "Ninja_Female": {"Main": "34303f", "Details": "7d2b2f"},
    "Ninja_Male": {"Main": "2c3138", "Details": "8a3a2a"},
    "Pirate_Female": {"Clothes": "3c4f6b", "Hair": "6b2f1c"},
    "Pirate_Male": {"Clothes": "5b2f33", "Skin": "9a6242"},
    "Soldier_Male": {"Main": "6e6a4a", "DarkGreen": "3b4630", "Helmet": "7b6a4c"},
    "Viking_Female": {"Light": "bfa67d", "Main": "6d4a33", "Pants": "4a3b30", "Hair": "9a5a2a", "Skin": "b67d58"},
    "Viking_Male": {"Light": "b59c74", "Main": "59402f", "Pants": "41352d", "Hair": "7a4322", "Skin": "b07650"},
    "Witch": {"Clothes": "4a2f4f", "Hat": "372340", "Hair": "8d8a86", "Skin": "9c7a5c"},
    "Wizard": {"Clothes": "2f4468", "Hat": "263853", "Hair": "d5d0c6"},
    "Worker_Female": {"Shirt": "b08d5b", "Vest": "7a4a2c", "Pants": "4b4338", "Hat": "a88a4e"},
    "Worker_Male": {"Shirt": "a5834f", "Vest": "5d4a2f", "Pants": "46402f", "Hat": "9b8048"},
    "Zombie_Female": {"Skin": "868a74", "Clothes": "6a5a4a", "Pants": "443d38", "DarkClothes": "3a322d", "Hair": "2d2a26"},
    "Zombie_Male": {"Skin": "7f836e", "Clothes": "5f5546", "Pants": "3f3a36", "DarkClothes": "37302b"},
    "Cow": {"White": "e4dac8", "Black": "4a3527"},
    "Horse": {"Material.003": "7a4b2b", "Material.006": "2b1d15"},
    "Llama": {"Brown": "9a7148", "White": "e6dcc8", "Grey": "7a7067"},
    "Pig": {"Material.003": "c98f7e", "Material": "3a2620"},
    "Sheep": {"White": "ddd3bd", "Black": "3a3029"},
    "Skeleton": {"Skeleton": "d8ceb2"},
    "Slime": {"Body": "5f9a56", "Eyes": "12160f"},
}
SHINY = {"Gold", "Armor", "Armor_Dark", "Helmet"}


def linear(hexed):
    out = []
    for i in (0, 2, 4):
        c = int(hexed[i:i + 2], 16) / 255
        out.append(round(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4, 5))
    return out + [1.0]


def paint(path):
    name = os.path.splitext(os.path.basename(path))[0]
    own = MODELS.get(name)
    if own is None:
        return 0
    raw = open(path, "rb").read()
    n = struct.unpack("<I", raw[12:16])[0]
    doc, rest = json.loads(raw[20:20 + n]), raw[20 + n:]
    for m in doc["materials"]:
        colour = own.get(m["name"], COMMON.get(m["name"]))
        if colour is None:
            sys.exit(f"{name}: no colour for {m['name']}")
        shiny = m["name"] in SHINY
        m["pbrMetallicRoughness"] = {
            "baseColorFactor": linear(colour),
            "metallicFactor": 0.35 if shiny else 0.0,
            "roughnessFactor": 0.45 if shiny else 0.9,
        }
    body = json.dumps(doc, separators=(",", ":")).encode()
    body += b" " * (-len(body) % 4)
    out = b"glTF" + struct.pack("<II", 2, 20 + len(body) + len(rest)) + struct.pack("<I", len(body)) + b"JSON" + body + rest
    if out != raw:
        open(path, "wb").write(out)
    return len(doc["materials"])


total = sum(paint(p) for p in sorted(glob.glob(ROOT + "/humanoids/*.glb") + glob.glob(ROOT + "/beasts/*.glb")))
print(f"{total} materials coloured")
