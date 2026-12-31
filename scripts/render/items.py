# Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
"""Headless Blender item-icon renderer for Antediluvia.

Run:  blender --background --python scripts/render/items.py [-- only=a,b out=DIR]
Outputs 96x96 transparent PNGs to assets/sprites/items/<kind>.png

One picture per *kind* of item. The client tints the pale ones (ore, ingots,
gems, cloth, herbs, essences) by the land they come from, so 70-odd pictures
dress every item in the game. Gear comes in three grades: plain, fine
(bronze trim) and masterwork (gold trim and a lit stone).
"""
import bpy
import bmesh
import math
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.normpath(os.path.join(HERE, "..", "..", "assets", "sprites", "items"))
SIZE = 96


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.render.resolution_x = sc.render.resolution_y = SIZE
    sc.render.film_transparent = True
    sc.render.image_settings.file_format = "PNG"
    sc.render.image_settings.color_mode = "RGBA"
    sc.render.image_settings.compression = 100
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = 96
    sc.cycles.use_denoising = False
    sc.view_settings.view_transform = "Standard"
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (0.34, 0.36, 0.42, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = 0.55
    sc.world = w
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = 2.35
    cam.location = (0, -6, 1.6)
    cam.rotation_euler = (math.radians(75), 0, 0)
    sc.collection.objects.link(cam)
    sc.camera = cam
    for loc, rot, e, size, col in [
        ((2.6, -3.4, 3.4), (48, 0, 38), 330, 2.0, (1.0, 0.94, 0.84)),
        ((-3.0, -2.0, 1.2), (72, 0, -56), 70, 3.0, (0.75, 0.84, 1.0)),
        ((-1.6, 3.0, 2.6), (-50, 0, -150), 260, 1.6, (0.80, 0.88, 1.0)),
    ]:
        L = bpy.data.lights.new("l", type="AREA")
        L.energy, L.size, L.color = e, size, col
        o = bpy.data.objects.new("l", L)
        o.location = loc
        o.rotation_euler = [math.radians(a) for a in rot]
        sc.collection.objects.link(o)


def mat(base, metal=0.0, rough=0.5, emit=0.0, alpha=1.0):
    m = bpy.data.materials.new("m")
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*base, 1)
    b.inputs["Metallic"].default_value = metal
    b.inputs["Roughness"].default_value = rough
    if emit:
        b.inputs["Emission Color"].default_value = (*base, 1)
        b.inputs["Emission Strength"].default_value = emit
    if alpha < 1:
        b.inputs["Alpha"].default_value = alpha
        m.blend_method = "BLEND"
    return m


STEEL = lambda: mat((0.62, 0.64, 0.68), 0.75, 0.30)
IRON = lambda: mat((0.34, 0.35, 0.38), 0.7, 0.45)
BRONZE = lambda: mat((0.62, 0.36, 0.14), 0.75, 0.35)
GOLD = lambda: mat((0.92, 0.62, 0.13), 0.75, 0.25)
WOOD = lambda: mat((0.30, 0.16, 0.07), 0, 0.75)
LEATHER = lambda: mat((0.36, 0.19, 0.09), 0, 0.7)
PALE = lambda: mat((0.78, 0.76, 0.72), 0, 0.65)
BONE = lambda: mat((0.82, 0.76, 0.60), 0, 0.55)
GLASS = lambda: mat((0.75, 0.88, 0.95), 0.1, 0.08, alpha=0.20)
CORK = lambda: mat((0.50, 0.32, 0.17), 0, 0.9)
GLOW = lambda: mat((0.35, 0.75, 1.0), 0, 0.2, 1.6)

# (body, trim, stone) for plain, fine and masterwork gear.
GRADES = {1: (IRON, LEATHER, None), 2: (STEEL, BRONZE, BRONZE), 3: (STEEL, GOLD, GLOW)}
SOFT = {1: (0.42, 0.33, 0.24), 2: (0.26, 0.34, 0.48), 3: (0.42, 0.14, 0.18)}


def link(bm, m, smooth=True, bevel=0.0):
    me = bpy.data.meshes.new("x")
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new("x", me)
    bpy.context.scene.collection.objects.link(o)
    me.materials.append(m)
    for p in me.polygons:
        p.use_smooth = smooth
    if bevel:
        b = o.modifiers.new("b", "BEVEL")
        b.width, b.segments, b.limit_method = bevel, 3, "ANGLE"
    return o


def lathe(profile, m, seg=40, loc=(0, 0, 0), rot=(0, 0, 0), scale=(1, 1, 1)):
    """Turn a (radius, height) profile about the upright axis."""
    bm = bmesh.new()
    rings = []
    for r, z in profile:
        rings.append([bm.verts.new((max(r, 1e-4) * math.cos(a), max(r, 1e-4) * math.sin(a), z))
                      for a in (math.tau * i / seg for i in range(seg))])
    for a, b in zip(rings, rings[1:]):
        for i in range(seg):
            bm.faces.new((a[i], a[(i + 1) % seg], b[(i + 1) % seg], b[i]))
    for ring in (rings[0], rings[-1]):
        bm.faces.new(ring)
    return place(link(bm, m), loc, rot, scale)


def plate(pts, depth, m, loc=(0, 0, 0), rot=(0, 0, 0), scale=(1, 1, 1), bevel=0.03):
    """A flat outline in the picture plane given thickness and a soft edge."""
    bm = bmesh.new()
    f = [bm.verts.new((x, -depth / 2, z)) for x, z in pts]
    k = [bm.verts.new((x, depth / 2, z)) for x, z in pts]
    n = len(pts)
    bm.faces.new(f)
    bm.faces.new(k[::-1])
    for i in range(n):
        bm.faces.new((f[i], k[i], k[(i + 1) % n], f[(i + 1) % n]))
    return place(link(bm, m, False, bevel), loc, rot, scale)


def place(o, loc, rot, scale=(1, 1, 1)):
    o.location, o.scale = loc, scale
    o.rotation_euler = [math.radians(a) for a in rot]
    return o


def ball(m, loc, r=0.2, scale=(1, 1, 1), rot=(0, 0, 0)):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=32, v_segments=16, radius=r)
    return place(link(bm, m), loc, rot, scale)


def rock(m, loc, r, seed, scale=(1, 1, 1), flat=True, rough=0.35, sub=2):
    rnd = random.Random(seed)
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=sub, radius=r)
    for v in bm.verts:
        v.co *= 1 + rnd.uniform(-rough, rough) * 0.6
    return place(link(bm, m, not flat), loc, (rnd.uniform(0, 90), 0, rnd.uniform(0, 90)), scale)


def torus(m, R, r, loc=(0, 0, 0), rot=(90, 0, 0), scale=(1, 1, 1), arc=math.tau):
    bm = bmesh.new()
    n, k = 48, 14
    full = arc >= math.tau - 1e-3
    rings = []
    for i in range(n if full else n + 1):
        a = arc * i / n
        rings.append([bm.verts.new(((R + r * math.cos(b)) * math.cos(a), (R + r * math.cos(b)) * math.sin(a), r * math.sin(b)))
                      for b in (math.tau * j / k for j in range(k))])
    for i in range(n):
        a, b = rings[i], rings[(i + 1) % len(rings)]
        for j in range(k):
            bm.faces.new((a[j], b[j], b[(j + 1) % k], a[(j + 1) % k]))
    return place(link(bm, m), loc, rot, scale)


def tube(pts, r, m, taper=1.0):
    """A round rod through a list of points."""
    from mathutils import Vector
    pts = [Vector(p) for p in pts]
    bm = bmesh.new()
    rings = []
    for i, p in enumerate(pts):
        d = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized()
        u = d.cross(Vector((0, 1, 0.01))).normalized()
        w = d.cross(u)
        rr = r * (1 + (taper - 1) * i / max(1, len(pts) - 1))
        rings.append([bm.verts.new(p + (u * math.cos(a) + w * math.sin(a)) * rr) for a in (math.tau * j / 14 for j in range(14))])
    for a, b in zip(rings, rings[1:]):
        for j in range(14):
            bm.faces.new((a[j], a[(j + 1) % 14], b[(j + 1) % 14], b[j]))
    bm.faces.new(rings[0])
    bm.faces.new(rings[-1])
    return link(bm, m)


def arcpts(cx, cz, rx, rz, a0, a1, n=12, y=0.0):
    return [(cx + rx * math.cos(math.radians(a0 + (a1 - a0) * i / n)), y, cz + rz * math.sin(math.radians(a0 + (a1 - a0) * i / n))) for i in range(n + 1)]


def turn(angle):
    """Tilt the whole picture in its own plane."""
    from mathutils import Matrix
    bpy.context.view_layer.update()
    m = Matrix.Rotation(math.radians(angle), 4, "Y")
    for o in bpy.context.scene.collection.objects:
        if o.type == "MESH":
            o.matrix_world = m @ o.matrix_world


def mirror(pts):
    return pts + [(-x, z) for x, z in reversed(pts) if abs(x) > 1e-6]


# ── Gear ─────────────────────────────────────────────────────────────────────

def g(grade):
    body, trim, stone = GRADES[grade]
    return body(), trim(), (stone or LEATHER)()


def soft(grade):
    return mat(SOFT[grade], 0, 0.75)


def sword(grade):
    b, t, s = g(grade)
    w = 0.13 + 0.02 * grade
    plate(mirror([(0, 1.05), (w * 0.75, 0.82), (w, -0.25)]), 0.07, b, bevel=0.03)
    plate(mirror([(0, 0.75), (0.03, 0.7), (0.03, -0.25)]), 0.09, t, bevel=0.01)
    plate([(-0.34, -0.36), (-0.38, -0.24), (0, -0.28), (0.38, -0.24), (0.34, -0.36), (0, -0.42)], 0.13, t, bevel=0.03)
    lathe([(0.055, -0.85), (0.075, -0.6), (0.06, -0.38)], LEATHER())
    ball(t, (0, 0, -0.92), 0.10)
    if grade > 1:
        ball(s, (0, -0.10, -0.33), 0.075)
    turn(40)


def dagger(grade):
    b, t, s = g(grade)
    plate([(0.0, 0.85), (0.16, 0.45), (0.15, -0.15), (-0.13, -0.15), (-0.10, 0.4)], 0.07, b)
    plate([(-0.27, -0.28), (-0.27, -0.16), (0.27, -0.16), (0.27, -0.28)], 0.14, t)
    lathe([(0.07, -0.78), (0.085, -0.5), (0.06, -0.26)], LEATHER())
    ball(t, (0, 0, -0.82), 0.11)
    turn(40)


def axe(grade):
    b, t, s = g(grade)
    lathe([(0.055, -1.0), (0.065, 0.2), (0.055, 0.95)], WOOD())
    plate([(0.0, 0.78), (0.32, 0.85), (0.62, 1.0), (0.70, 0.55), (0.62, 0.08), (0.32, 0.30), (0.0, 0.36)], 0.13, b, bevel=0.05)
    plate([(-0.02, 0.72), (-0.30, 0.60), (-0.02, 0.42)], 0.11, b)
    lathe([(0.10, 0.34), (0.10, 0.80)], t)
    turn(30)


def sickle(grade):
    b, t, s = g(grade)
    pts = [(x, z) for x, _, z in arcpts(0.05, 0.25, 0.72, 0.72, -50, 170, 16)]
    inn = [(x, z) for x, _, z in arcpts(0.02, 0.18, 0.52, 0.55, 165, -45, 16)]
    plate(pts + inn, 0.07, b, bevel=0.02)
    lathe([(0.06, -1.0), (0.08, -0.7), (0.06, -0.3)], WOOD(), loc=(0.45, 0, 0))
    turn(20)


def glaive(grade):
    b, t, s = g(grade)
    lathe([(0.045, -1.35), (0.05, 0.3)], WOOD())
    plate([(-0.06, 0.25), (-0.12, 0.7), (0.0, 1.25), (0.25, 0.85), (0.24, 0.45), (0.10, 0.25)], 0.08, b)
    lathe([(0.09, 0.14), (0.09, 0.32)], t)
    turn(40)


def staff(grade):
    b, t, s = g(grade)
    lathe([(0.05, -1.3), (0.06, -0.2), (0.05, 0.62)], WOOD())
    lathe([(0.075, -0.25), (0.085, -0.05), (0.075, 0.15)], t)
    if grade == 1:
        tube(arcpts(0.0, 0.85, 0.24, 0.26, -90, 170, 14), 0.055, WOOD(), 0.6)
        ball(PALE(), (0.0, 0, 0.86), 0.12)
    else:
        for sgn in (1, -1):
            tube([(0.03 * sgn, 0, 0.55), (0.26 * sgn, 0, 0.72), (0.30 * sgn, 0, 0.98), (0.13 * sgn, 0, 1.22)], 0.05, t, 0.4)
        ball(s if grade == 3 else mat((0.35, 0.75, 0.5), 0, 0.15, 0.4), (0, 0, 0.92), 0.17)
    turn(36)


def head(grade):
    b, t, s = g(grade)
    if grade == 1:
        c = soft(1)
        lathe([(0.62, -0.55), (0.66, -0.1), (0.60, 0.35), (0.38, 0.72), (0.0, 0.84)], c, scale=(1, 0.95, 1))
        lathe([(0.67, -0.62), (0.72, -0.5), (0.68, -0.38)], LEATHER(), scale=(1, 0.95, 1))
        plate([(-0.30, -0.65), (-0.26, 0.15), (0.0, 0.32), (0.26, 0.15), (0.30, -0.65)], 0.10, mat((0.03, 0.03, 0.04)), loc=(0, -0.62, -0.02))
        return
    lathe([(0.60, -0.62), (0.62, -0.1), (0.60, 0.28), (0.42, 0.66), (0.0, 0.80)], b)
    lathe([(0.64, -0.08), (0.67, 0.02), (0.64, 0.12)], t)
    for sgn in (1, -1):
        plate([(0.05 * sgn, -0.06), (0.36 * sgn, -0.02), (0.36 * sgn, -0.18), (0.07 * sgn, -0.24)], 0.12, mat((0.02, 0.02, 0.03)), loc=(0, -0.60, -0.03), bevel=0.01)
    plate([(-0.06, 0.12), (0.06, 0.12), (0.075, -0.52), (0.0, -0.60), (-0.075, -0.52)], 0.12, t, loc=(0, -0.63, 0))
    crest = [(x, z) for x, _, z in arcpts(0, 0.30, 0.10, 0.80, 0, 180, 10)]
    plate(crest, 0.8, t if grade == 3 else mat((0.45, 0.10, 0.10), 0, 0.8), loc=(0, 0.05, 0.0))
    if grade == 3:
        ball(s, (0, -0.70, 0.02), 0.10)


def chest(grade):
    b, t, s = g(grade)
    c = b if grade > 1 else LEATHER()
    body = mirror([(0, 0.52), (0.20, 0.62), (0.34, 0.80), (0.56, 0.74), (0.66, 0.42), (0.50, 0.22), (0.50, -0.35), (0.56, -0.78), (0, -0.86)])
    plate(body, 0.42, c, bevel=0.14)
    plate(mirror([(0, 0.40), (0.16, 0.50), (0.18, 0.42), (0, 0.30)]), 0.46, t, bevel=0.02)
    plate([(-0.53, -0.38), (-0.53, -0.24), (0.53, -0.24), (0.53, -0.38)], 0.50, t if grade > 1 else WOOD(), bevel=0.03)
    if grade > 1:
        for sgn in (1, -1):
            ball(b, (0.60 * sgn, 0, 0.62), 0.24, (1, 1.1, 0.85))
            torus(t, 0.22, 0.03, (0.60 * sgn, 0, 0.52), (0, 0, 0), (1, 1.1, 1))
        ball(s, (0, -0.24, -0.31), 0.10, (1, 0.6, 1))
    else:
        for z in (0.15, -0.02):
            plate([(-0.02, z), (0.02, z + 0.1), (0.05, z + 0.08), (0.02, z - 0.02)], 0.46, PALE(), bevel=0.0)


def legs(grade):
    b, t, s = g(grade)
    c = soft(grade)
    for sgn in (1, -1):
        plate([(0.02 * sgn, 0.52), (0.42 * sgn, 0.55), (0.50 * sgn, -0.1), (0.42 * sgn, -0.9), (0.14 * sgn, -0.9), (0.10 * sgn, -0.05)], 0.30, c, bevel=0.09)
        if grade > 1:
            plate([(0.16 * sgn, -0.12), (0.30 * sgn, 0.02), (0.44 * sgn, -0.12), (0.40 * sgn, -0.80), (0.18 * sgn, -0.80)], 0.10, b, loc=(0, -0.16, 0), bevel=0.04)
            ball(t, (0.30 * sgn, -0.20, -0.08), 0.12, (1, 0.6, 1))
    plate([(-0.45, 0.48), (-0.45, 0.70), (0.45, 0.70), (0.45, 0.48)], 0.34, t if grade > 1 else LEATHER(), bevel=0.04)
    ball(s, (0, -0.20, 0.59), 0.09, (1, 0.6, 1))


def feet(grade):
    b, t, s = g(grade)
    c = soft(grade) if grade > 1 else LEATHER()
    for dx, dy in ((-0.24, 0.35), (0.16, 0.0)):
        pts = [(-0.30, 0.68), (0.14, 0.68), (0.12, -0.12), (0.52, -0.30), (0.62, -0.52), (0.60, -0.62), (-0.32, -0.62), (-0.26, 0.0)]
        plate(pts, 0.34, c, loc=(dx, dy, 0.02), bevel=0.10)
        plate([(-0.34, -0.72), (-0.34, -0.60), (0.64, -0.60), (0.64, -0.72)], 0.38, WOOD(), loc=(dx, dy, 0.02), bevel=0.02)
        plate([(-0.34, 0.54), (-0.34, 0.74), (0.18, 0.74), (0.18, 0.54)], 0.40, t, loc=(dx, dy, 0.02), bevel=0.04)
        if grade > 1:
            plate([(-0.02, 0.42), (0.14, 0.36), (0.14, -0.10), (0.02, -0.06)], 0.38, b, loc=(dx, dy, 0.02), bevel=0.03)


def hands(grade):
    b, t, s = g(grade)
    c = soft(grade) if grade > 1 else LEATHER()
    plate([(-0.34, -0.10), (-0.36, 0.30), (0.34, 0.30), (0.36, -0.10), (0.26, -0.28), (-0.26, -0.28)], 0.30, c, bevel=0.09)
    for i, (x, h) in enumerate([(-0.27, 0.72), (-0.09, 0.86), (0.09, 0.84), (0.27, 0.68)]):
        lathe([(0.0, h + 0.06), (0.075, h), (0.09, 0.45), (0.09, 0.2)], c, loc=(x, 0, 0))
        if grade > 1:
            ball(b, (x, -0.08, 0.36), 0.085)
    tube([(0.30, 0, -0.05), (0.52, 0, 0.12), (0.58, 0, 0.34)], 0.095, c, 0.8)
    lathe([(0.44, -0.86), (0.34, -0.45), (0.28, -0.22)], b if grade > 1 else c, scale=(1, 0.6, 1))
    lathe([(0.47, -0.92), (0.49, -0.84), (0.45, -0.76)], t, scale=(1, 0.62, 1))
    if grade == 3:
        ball(s, (0, -0.20, 0.06), 0.12, (1, 0.6, 1))


def wrist(grade):
    b, t, s = g(grade)
    c = b if grade > 1 else LEATHER()
    lathe([(0.50, -0.70), (0.46, -0.1), (0.62, 0.62), (0.56, 0.62), (0.40, -0.1), (0.44, -0.70)], c, scale=(1, 0.85, 1))
    for z, r in ((-0.60, 0.51), (0.50, 0.61)):
        lathe([(r, z - 0.08), (r + 0.05, z), (r, z + 0.08)], t, scale=(1, 0.85, 1))
    if grade > 1:
        plate([(0, 0.32), (0.16, 0.0), (0, -0.36), (-0.16, 0.0)], 0.08, t, loc=(0, -0.45, 0))
        ball(s, (0, -0.50, 0.0), 0.09, (1, 0.6, 1))
    turn(18)


def back(grade):
    b, t, s = g(grade)
    c = soft(grade)
    bm = bmesh.new()
    nx, nz = 24, 12
    grid = []
    for j in range(nz + 1):
        v = j / nz
        rowv = []
        for i in range(nx + 1):
            u = i / nx * 2 - 1
            w = 0.34 + 0.50 * v
            rowv.append(bm.verts.new((u * w, 0.10 * math.cos(u * 11) * (0.3 + v), 0.80 - 1.65 * v - 0.08 * math.cos(u * 11) * v)))
        grid.append(rowv)
    for j in range(nz):
        for i in range(nx):
            bm.faces.new((grid[j][i], grid[j][i + 1], grid[j + 1][i + 1], grid[j + 1][i]))
    o = link(bm, c)
    m = o.modifiers.new("s", "SOLIDIFY")
    m.thickness = 0.05
    torus(PALE() if grade == 1 else t, 0.30, 0.10, (0, 0, 0.80), (12, 0, 0), (1.15, 0.8, 1))
    ball(s if grade > 1 else BONE(), (0, -0.34, 0.76), 0.11)


def neck(grade):
    b, t, s = g(grade)
    cord = LEATHER() if grade == 1 else t
    tube(arcpts(0, 0.35, 0.58, 0.62, 200, 340 - 360 - 0, 24)[:0] or arcpts(0, 0.42, 0.56, 0.52, 215, -35, 26), 0.035 + 0.01 * (grade > 1), cord)
    tube([(-0.46, 0, 0.12), (-0.2, 0, -0.22), (0, 0, -0.32)], 0.04, cord)
    tube([(0.46, 0, 0.12), (0.2, 0, -0.22), (0, 0, -0.32)], 0.04, cord)
    if grade == 1:
        plate([(0, -0.28), (0.14, -0.40), (0.06, -0.85), (0, -0.98), (-0.08, -0.85), (-0.13, -0.40)], 0.12, BONE(), bevel=0.05)
    else:
        lathe([(0.0, -0.05), (0.30, -0.04), (0.33, 0.0), (0.30, 0.05), (0.0, 0.06)], t, loc=(0, 0, -0.58), rot=(90, 0, 0))
        ball(s if grade == 3 else mat((0.55, 0.08, 0.10), 0.1, 0.12, 0.3), (0, -0.08, -0.58), 0.20, (1, 0.6, 1))


def finger(grade):
    b, t, s = g(grade)
    band = BRONZE() if grade == 1 else t if grade == 3 else STEEL()
    torus(band, 0.52, 0.10, (0, 0, -0.18), (74, 0, 0), (1, 1, 1.3))
    if grade == 1:
        ball(PALE(), (0, 0.0, 0.42), 0.16, (1.2, 1, 0.8))
    else:
        lathe([(0.12, 0.30), (0.26, 0.48), (0.24, 0.52)], band, seg=8)
        rock(s if grade == 3 else mat((0.10, 0.45, 0.22), 0.1, 0.1, 0.35), (0, 0, 0.62), 0.24, 3, (1, 1, 0.9), rough=0.05, sub=1)


# ── Materials ────────────────────────────────────────────────────────────────

def ore():
    stone = mat((0.30, 0.29, 0.29), 0, 0.9)
    vein = mat((0.95, 0.93, 0.90), 0.6, 0.3)
    for i, (x, y, z, r) in enumerate([(-0.32, 0.1, -0.25, 0.48), (0.36, 0.05, -0.32, 0.42), (0.02, -0.1, 0.28, 0.44)]):
        rock(stone, (x, y, z), r, 20 + i)
        for k in range(5):
            a = k * 1.25 + i
            rock(vein, (x + r * 0.72 * math.cos(a), y - r * 0.62, z + r * 0.62 * math.sin(a)), r * 0.26, 50 + i * 9 + k, rough=0.5, sub=1)


def ingot():
    m = mat((0.90, 0.88, 0.86), 0.7, 0.28)
    for x, z, y in ((-0.40, -0.38, 0.0), (0.40, -0.38, 0.0), (0.0, 0.10, 0.0)):
        bm = bmesh.new()
        bot = [bm.verts.new(v) for v in ((-0.40, -0.6, 0), (0.40, -0.6, 0), (0.40, 0.6, 0), (-0.40, 0.6, 0))]
        top = [bm.verts.new(v) for v in ((-0.27, -0.45, 0.40), (0.27, -0.45, 0.40), (0.27, 0.45, 0.40), (-0.27, 0.45, 0.40))]
        bm.faces.new(bot[::-1]); bm.faces.new(top)
        for i in range(4):
            bm.faces.new((bot[i], bot[(i + 1) % 4], top[(i + 1) % 4], top[i]))
        place(link(bm, m, False, 0.04), (x, y, z), (0, 0, 8))


def gem():
    m = mat((0.92, 0.92, 0.95), 0.15, 0.08, 0.25)
    lathe([(0.0, -0.78), (0.62, 0.18), (0.62, 0.26), (0.40, 0.52), (0.0, 0.53)], m, seg=8, rot=(0, 0, 14))
    for o in bpy.context.scene.collection.objects:
        if o.type == "MESH":
            for p in o.data.polygons:
                p.use_smooth = False
    turn(14)


def essence():
    ball(mat((0.95, 0.95, 1.0), 0, 0.2, 0.9), (0, 0, 0), 0.32)
    ball(mat((0.80, 0.82, 0.90), 0, 0.1, 0.55, 0.22), (0, 0, 0), 0.60)
    for k in range(3):
        torus(mat((0.95, 0.95, 1.0), 0, 0.3, 0.9), 0.80, 0.025, (0, 0, 0), (70, k * 60, 0))


def hide():
    out = mirror([(0, 0.70), (0.20, 0.82), (0.30, 0.55), (0.78, 0.72), (0.70, 0.36), (0.48, 0.10), (0.52, -0.25), (0.82, -0.52), (0.62, -0.72), (0.34, -0.55), (0.12, -0.70), (0.0, -0.98)])
    plate(out, 0.10, mat((0.72, 0.56, 0.40), 0, 0.9), bevel=0.05)
    plate([(x * 0.62, z * 0.62) for x, z in out], 0.14, mat((0.86, 0.72, 0.56), 0, 0.9), bevel=0.05)


def leather():
    m = mat((0.72, 0.48, 0.30), 0, 0.6)
    for i in range(3):
        plate([(-0.75, -0.13), (-0.75, 0.13), (0.75, 0.13), (0.75, -0.13)], 0.95, m, loc=(0, 0, -0.42 + 0.31 * i), rot=(0, 0, 4 * i - 4), bevel=0.11)
    for x in (-0.32, 0.32):
        torus(mat((0.85, 0.78, 0.62), 0, 0.8), 0.55, 0.035, (x, 0, -0.1), (0, 90, 0), (1.0, 1.05, 1))


def cloth():
    m = mat((0.86, 0.84, 0.82), 0, 0.85)
    lathe([(0.0, -0.8), (0.36, -0.8), (0.38, -0.74), (0.38, 0.74), (0.36, 0.8), (0.0, 0.8)], m, rot=(0, 90, 12), loc=(0, 0, 0.12))
    lathe([(0.0, 0.0), (0.10, 0.0), (0.10, 0.04), (0.0, 0.04)], WOOD(), rot=(0, 90, 12), loc=(0.79, 0.16, 0.12))
    plate([(-0.70, -0.62), (-0.66, 0.10), (0.62, 0.10), (0.66, -0.62), (0.3, -0.56), (-0.2, -0.66)], 0.06, m, loc=(0, -0.36, 0), bevel=0.02)


def fibre():
    m = mat((0.86, 0.80, 0.62), 0, 0.9)
    for i in range(11):
        x = -0.32 + 0.064 * i
        tube([(x * 1.7, 0.04 * (i % 3), 0.92 - 0.02 * (i % 4)), (x * 0.6, 0, 0.05), (x * 1.6, 0.03 * (i % 2), -0.92)], 0.05, m, 0.7)
    torus(LEATHER(), 0.23, 0.07, (0, 0, 0.05), (0, 0, 0), (1, 0.7, 1.4))


def thread():
    lathe([(0.45, -0.72), (0.45, -0.58), (0.16, -0.56), (0.16, 0.56), (0.45, 0.58), (0.45, 0.72)], WOOD())
    m = mat((0.85, 0.80, 0.70), 0, 0.8)
    for i in range(12):
        torus(m, 0.30 + 0.02 * (i % 2), 0.055, (0, 0, -0.48 + 0.087 * i), (4 * (-1) ** i, 0, 0))


def meat():
    ball(mat((0.62, 0.16, 0.11), 0, 0.55), (0.12, 0, 0.10), 0.58, (1.05, 0.7, 0.85), (0, 25, 0))
    ball(mat((0.85, 0.62, 0.50), 0, 0.6), (0.20, -0.30, 0.18), 0.30, (1.0, 0.45, 0.8), (0, 25, 0))
    tube([(-0.25, 0, -0.12), (-0.78, 0, -0.52)], 0.09, BONE())
    ball(BONE(), (-0.84, 0, -0.48), 0.12)
    ball(BONE(), (-0.76, 0, -0.62), 0.12)


def leaf(m, x, z, ang, ln, w):
    pts = mirror([(0, ln), (w * 0.7, ln * 0.66), (w, ln * 0.36), (w * 0.4, 0.05), (0, 0)])
    plate(pts, 0.05, m, loc=(x, 0, z), rot=(0, ang, 0), bevel=0.02)


def herb1():
    green = mat((0.20, 0.42, 0.16), 0, 0.7)
    tube([(0, 0, -0.95), (0.03, 0, 0.0), (0, 0, 0.45)], 0.045, green)
    for z, a, l in ((-0.6, 62, 0.6), (-0.6, -58, 0.62), (-0.2, 50, 0.55), (-0.15, -52, 0.5)):
        leaf(green, 0, z, a, l, 0.15)
    pet = mat((0.95, 0.94, 0.96), 0, 0.6)
    for i in range(6):
        leaf(pet, 0, 0.52, i * 60, 0.42, 0.16)
    ball(mat((0.95, 0.75, 0.25), 0, 0.5), (0, -0.08, 0.52), 0.12)


def herb2():
    green = mat((0.17, 0.36, 0.18), 0, 0.7)
    for a in (-38, -14, 12, 36):
        leaf(green, 0, -0.85, a, 1.45, 0.15)
    b = mat((0.95, 0.93, 0.95), 0.05, 0.25)
    for i, (x, z) in enumerate([(-0.55, 0.32), (-0.42, 0.10), (-0.1, 0.55), (0.12, 0.36), (0.48, 0.42), (0.62, 0.18), (0.30, 0.10), (-0.18, 0.12)]):
        ball(b, (x, -0.10, z), 0.13)


def herb3():
    stem = mat((0.82, 0.78, 0.66), 0, 0.8)
    cap = mat((0.94, 0.92, 0.94), 0, 0.5)
    for x, z, s in ((-0.36, -0.30, 0.75), (0.30, -0.05, 1.05), (0.62, -0.55, 0.5)):
        lathe([(0.13, -0.6), (0.09, -0.2), (0.10, 0.2)], stem, loc=(x, 0, z), scale=(s, s, s))
        lathe([(0.10, 0.12), (0.44, 0.10), (0.42, 0.24), (0.24, 0.44), (0.0, 0.52)], cap, loc=(x, 0, z), scale=(s, s, s))


def fish(kind):
    m = mat((0.80, 0.84, 0.88), 0.35, 0.3)
    fin = mat((0.62, 0.66, 0.72), 0.2, 0.4)
    if kind == 1:
        ball(m, (0, 0, 0), 0.62, (1.1, 0.42, 0.52))
        plate([(0.55, 0.0), (1.02, 0.38), (0.92, 0.0), (1.02, -0.38)], 0.07, fin)
        plate([(-0.15, 0.28), (0.12, 0.58), (0.30, 0.24)], 0.05, fin)
        ball(mat((0.02, 0.02, 0.02), 0, 0.2), (-0.44, -0.20, 0.08), 0.06)
    else:
        wave = [(-0.85 + 1.8 * i / 24, 0, 0.26 * math.sin(i / 24 * 5.6)) for i in range(25)]
        tube(wave, 0.21, m, 0.18)
        ball(m, (-0.88, 0, -0.01), 0.22, (1.25, 0.9, 0.9))
        ball(mat((0.02, 0.02, 0.02), 0, 0.2), (-1.0, -0.19, 0.05), 0.05)
        crest = wave[4:15]
        plate([(x, z + 0.10) for x, _, z in crest] + [(x, z + 0.34) for x, _, z in reversed(crest)], 0.05, fin)
    turn(-18)


def vial():
    flask(None, 0.36)


def flask(liquid, r, tall=False):
    prof = [(0.0, -0.80), (r * 1.25, -0.80), (r * 1.6, -0.55), (r * 1.6, -0.20), (r * 0.6, 0.30), (r * 0.5, 0.62), (r * 0.68, 0.68), (r * 0.66, 0.74)]
    if tall:
        prof = [(0.0, -0.85), (r, -0.85), (r * 1.1, -0.7), (r * 1.1, 0.25), (r * 0.5, 0.46), (r * 0.5, 0.66), (r * 0.7, 0.72)]
    if liquid:
        inner = [(a * 0.90, max(z, -0.76)) for a, z in prof if z < 0.32]
        lathe(inner, mat(liquid, 0, 0.15, 0.25))
    lathe(prof, GLASS())
    lathe([(0.0, 0.58), (r * 0.46, 0.58), (r * 0.55, 0.92), (0.0, 0.94)], CORK())
    torus(LEATHER(), r * 0.56, 0.04, (0, 0, 0.52), (0, 0, 0))


def bowl(food, lumps):
    lathe([(0.0, -0.62), (0.34, -0.62), (0.40, -0.52), (0.78, 0.02), (0.82, 0.08), (0.74, 0.08), (0.0, 0.02)], WOOD())
    lathe([(0.0, 0.03), (0.70, 0.03), (0.70, 0.07), (0.0, 0.12)], mat(food, 0, 0.4))
    rnd = random.Random(7)
    for c in lumps:
        for _ in range(4):
            a, d = rnd.uniform(0, 6.28), rnd.uniform(0.1, 0.5)
            rock(mat(c, 0, 0.6), (d * math.cos(a), d * math.sin(a), 0.12), 0.13, rnd.randint(0, 99), sub=2, flat=False)


def dish(draw):
    lathe([(0.0, -0.55), (0.5, -0.55), (0.92, -0.40), (0.95, -0.36), (0.5, -0.46), (0.0, -0.46)], mat((0.60, 0.42, 0.28), 0, 0.6))
    draw()


def dish_fish():
    def d():
        ball(mat((0.78, 0.48, 0.24), 0.1, 0.45), (-0.05, 0, -0.18), 0.52, (1.15, 0.6, 0.48))
        plate([(0.45, -0.18), (0.88, 0.14), (0.78, -0.18), (0.88, -0.42)], 0.08, mat((0.62, 0.34, 0.16), 0, 0.5))
        for x in (-0.3, -0.05, 0.2):
            plate([(x, 0.10), (x + 0.05, 0.10), (x + 0.13, -0.34), (x + 0.08, -0.34)], 0.60, mat((0.30, 0.14, 0.06)), bevel=0)
        leaf(mat((0.2, 0.5, 0.18), 0, 0.6), -0.5, -0.45, -40, 0.5, 0.12)
    dish(d)


def dish_soup():
    bowl((0.70, 0.36, 0.12), [(0.85, 0.45, 0.12), (0.25, 0.50, 0.18)])
    for x in (-0.25, 0.05, 0.3):
        tube([(x, 0, 0.35), (x + 0.08, 0, 0.55), (x - 0.04, 0, 0.78), (x + 0.05, 0, 0.98)], 0.03, mat((0.9, 0.9, 0.95), 0, 1, 0.3, 0.45), 0.4)


def dish_roast():
    def d():
        ball(mat((0.50, 0.22, 0.09), 0, 0.35), (0, 0, -0.08), 0.52, (1.15, 0.85, 0.78))
        for x in (-0.55, -0.72):
            tube([(x + 0.2, -0.2, -0.05), (x - 0.12, -0.25, 0.28)], 0.06, BONE())
        for x in (0.45, 0.62):
            ball(mat((0.75, 0.42, 0.10), 0, 0.5), (x, -0.3, -0.36), 0.13)
    dish(d)


def dish_bread():
    ball(mat((0.72, 0.42, 0.17), 0, 0.65), (0, 0, -0.10), 0.72, (1.15, 0.8, 0.70))
    for x in (-0.4, 0.0, 0.4):
        plate([(x - 0.12, 0.42), (x, 0.46), (x + 0.16, 0.02), (x + 0.04, -0.02)], 0.10, mat((0.92, 0.74, 0.46), 0, 0.8), loc=(0, -0.42, -0.02), rot=(-20, 0, 0))


def salt():
    sack((0.82, 0.76, 0.66), (0.98, 0.98, 1.0))


def sand():
    sack((0.55, 0.42, 0.28), (0.92, 0.80, 0.52))


def sack(c, fill):
    lathe([(0.0, -0.85), (0.45, -0.85), (0.68, -0.60), (0.70, -0.25), (0.48, 0.15), (0.50, 0.30), (0.56, 0.36)], mat(c, 0, 0.9))
    torus(LEATHER(), 0.49, 0.05, (0, 0, 0.14), (0, 0, 0))
    lathe([(0.50, 0.30), (0.36, 0.46), (0.0, 0.62)], mat(fill, 0, 0.8))


# ── Everything else ──────────────────────────────────────────────────────────

def pelt():
    m = mat((0.46, 0.42, 0.38), 0, 0.95)
    hide()
    for o in bpy.context.scene.collection.objects:
        if o.type == "MESH":
            o.data.materials.clear()
            o.data.materials.append(m)
            o.scale = (o.scale[0], 1, o.scale[2])
    ball(mat((0.62, 0.58, 0.52), 0, 0.95), (0, -0.06, -0.05), 0.42, (0.8, 0.3, 1.4))


def tusk():
    tube(arcpts(0.35, 0.55, 1.0, 1.25, 180, 268, 14), 0.23, BONE(), 0.12)
    torus(BRONZE(), 0.23, 0.05, (-0.65, 0, 0.55), (0, 0, 0))


def fang():
    for x, s in ((-0.28, 1.0), (0.30, 0.82)):
        lathe([(0.0, 0.62), (0.22, 0.55), (0.20, 0.1), (0.10, -0.45), (0.0, -0.85)], BONE(), loc=(x, 0, 0), scale=(s, s, s))
        lathe([(0.24, 0.40), (0.26, 0.55), (0.0, 0.70)], mat((0.55, 0.16, 0.13), 0, 0.6), loc=(x, 0, 0), scale=(s, s, s))


def bone():
    tube([(-0.5, 0, -0.5), (0.5, 0, 0.5)], 0.14, BONE())
    for x, z in ((-0.62, -0.46), (-0.46, -0.64), (0.62, 0.46), (0.46, 0.64)):
        ball(BONE(), (x, 0, z), 0.20)


def gland():
    ball(mat((0.35, 0.72, 0.16), 0, 0.2, 0.5), (0, 0, -0.15), 0.60, (0.9, 0.7, 1.0))
    tube([(0, 0, 0.38), (0.12, 0, 0.62), (0.02, 0, 0.90)], 0.12, mat((0.30, 0.45, 0.16), 0, 0.4), 0.5)


def scales():
    m = mat((0.62, 0.66, 0.72), 0.7, 0.35)
    for r in range(4):
        for i in range(4 - (r % 2)):
            x = -0.6 + 0.4 * i + 0.2 * (r % 2)
            plate(mirror([(0, 0.26), (0.20, 0.20), (0.20, -0.06), (0, -0.28)]), 0.07, m, loc=(x, -0.05 * r, -0.55 + 0.36 * r), rot=(-14, 0, 0))


def core():
    rock(mat((0.42, 0.16, 0.52), 0.2, 0.2, 0.8), (0, 0, 0), 0.60, 4, rough=0.25, sub=1)
    for k in range(5):
        rock(mat((0.75, 0.45, 0.95), 0.2, 0.2, 0.9), (0.72 * math.cos(k * 1.26), 0, 0.72 * math.sin(k * 1.26)), 0.15, k, sub=1)


def slime():
    lathe([(0.0, -0.55), (0.78, -0.55), (0.80, -0.42), (0.55, -0.05), (0.42, 0.30), (0.2, 0.52), (0.0, 0.58)], mat((0.24, 0.55, 0.48), 0, 0.1, 0.25))
    ball(mat((0.6, 0.9, 0.85), 0, 0.1, 0.6), (-0.15, -0.35, 0.18), 0.10)


def trophy():
    plate(mirror([(0, 0.85), (0.62, 0.62), (0.58, -0.25), (0, -0.90)]), 0.12, WOOD(), bevel=0.05)
    ball(BONE(), (0, -0.16, 0.20), 0.36, (1, 0.6, 1))
    plate(mirror([(0, -0.02), (0.20, 0.0), (0.16, -0.36), (0, -0.42)]), 0.20, BONE(), loc=(0, -0.20, 0))
    for sgn in (1, -1):
        ball(mat((0.02, 0.02, 0.02)), (0.14 * sgn, -0.38, 0.20), 0.09)


def horn():
    tube(arcpts(-0.15, -0.25, 0.80, 0.85, -20, 150, 18), 0.25, BONE(), 0.25)
    torus(BRONZE(), 0.25, 0.05, (0.60, 0, -0.52), (15, 10, 0))
    torus(BRONZE(), 0.14, 0.035, (-0.20, 0, 0.60), (90, 90, 0))


def lasso():
    m = mat((0.72, 0.55, 0.32), 0, 0.9)
    for i in range(4):
        torus(m, 0.62 - 0.03 * i, 0.06, (0.02 * i, -0.05 * i, 0.10 - 0.05 * i), (78, 6 * i, 0))
    tube([(0.45, -0.1, -0.35), (0.60, -0.1, -0.65), (0.45, -0.1, -0.95)], 0.055, m)


def saddle():
    plate([(-0.82, 0.42), (-0.62, 0.62), (-0.42, 0.28), (0.25, 0.20), (0.55, 0.66), (0.74, 0.60), (0.66, 0.05), (0.42, -0.30), (0.32, -0.62), (-0.10, -0.62), (-0.18, -0.25), (-0.62, -0.10)], 0.55, LEATHER(), bevel=0.12)
    plate([(-0.70, 0.02), (-0.70, 0.10), (0.58, 0.10), (0.58, 0.02)], 0.62, mat((0.55, 0.12, 0.10), 0, 0.8), bevel=0.02)
    torus(BRONZE(), 0.16, 0.035, (0.10, -0.30, -0.80), (90, 0, 0))


def hearthstone():
    lathe([(0.0, -0.20), (0.66, -0.16), (0.74, 0.0), (0.66, 0.16), (0.0, 0.20)], mat((0.36, 0.35, 0.38), 0, 0.8), rot=(90, 0, 0))
    for k in range(3):
        leaf(mat((1.0, 0.55, 0.12), 0, 0.3, 1.8), -0.22 + 0.22 * k, -0.35, (k - 1) * 14, 0.62 + 0.18 * (k == 1), 0.14)
    for o in list(bpy.context.scene.collection.objects)[-3:]:
        if o.type == "MESH":
            o.location.y = -0.24


def token():
    lathe([(0.0, -0.07), (0.70, -0.07), (0.76, 0.0), (0.70, 0.07), (0.0, 0.07)], GOLD(), rot=(90, 0, 0))
    for sgn in (1, -1):
        plate([(0.16 * sgn, 0.36), (0.32 * sgn, 0.30), (0.32 * sgn, -0.40), (0.16 * sgn, -0.40)], 0.10, BRONZE(), loc=(0, -0.09, 0))
    tube(arcpts(0, 0.28, 0.24, 0.20, 0, 180, 10, -0.1), 0.07, BRONZE())


def apple():
    m = mat((0.92, 0.64, 0.12), 0.45, 0.25, 0.15)
    lathe([(0.0, -0.66), (0.22, -0.74), (0.52, -0.55), (0.70, -0.08), (0.62, 0.34), (0.36, 0.50), (0.12, 0.42), (0.0, 0.34)], m)
    tube([(0, 0, 0.34), (0.04, 0, 0.72)], 0.045, WOOD())
    leaf(mat((0.2, 0.48, 0.16), 0, 0.6), 0.03, 0.55, 62, 0.48, 0.14)


def fruit():
    red = mat((0.62, 0.10, 0.12), 0, 0.35)
    for x, z, r in ((-0.36, -0.30, 0.42), (0.38, -0.34, 0.40), (0.02, 0.18, 0.42)):
        ball(red, (x, 0, z), r)
        ball(mat((0.30, 0.18, 0.08)), (x, -0.05, z + r * 0.97), 0.05)
    leaf(mat((0.2, 0.48, 0.16), 0, 0.6), 0.05, 0.55, 40, 0.5, 0.16)


def scroll():
    m = mat((0.86, 0.76, 0.55), 0, 0.85)
    plate([(-0.5, -0.62), (-0.5, 0.62), (0.5, 0.62), (0.5, -0.62)], 0.05, m, bevel=0.01)
    for z in (0.66, -0.66):
        lathe([(0.0, -0.62), (0.15, -0.62), (0.15, 0.62), (0.0, 0.62)], m, rot=(0, 90, 0), loc=(0, 0, z))
        lathe([(0.0, -0.78), (0.06, -0.78), (0.06, 0.78), (0.0, 0.78)], WOOD(), rot=(0, 90, 0), loc=(0, 0, z))
    for i in range(4):
        plate([(-0.34, 0.0), (-0.34, 0.05), (0.34 - 0.1 * (i % 2), 0.05), (0.34 - 0.1 * (i % 2), 0.0)], 0.07, mat((0.25, 0.14, 0.08)), loc=(0, -0.01, 0.30 - 0.22 * i), bevel=0)


def pouch():
    sack((0.45, 0.28, 0.15), (0.45, 0.28, 0.15))


def dust():
    lathe([(0.0, -0.55), (0.85, -0.55), (0.55, -0.15), (0.2, 0.28), (0.0, 0.36)], mat((0.75, 0.80, 0.95), 0.4, 0.4, 0.3))
    rnd = random.Random(2)
    for _ in range(12):
        ball(mat((0.95, 0.97, 1.0), 0, 0.2, 1.5), (rnd.uniform(-0.6, 0.6), -0.5, rnd.uniform(-0.4, 0.7)), 0.035)


KINDS = {
    "ore": ore, "ingot": ingot, "gem": gem, "essence": essence, "hide": hide, "leather": leather, "cloth": cloth,
    "fibre": fibre, "thread": thread, "meat": meat, "herb1": herb1, "herb2": herb2, "herb3": herb3,
    "fish1": lambda: fish(1), "fish2": lambda: fish(2), "vial": vial, "salt": salt, "sand": sand,
    "potion_heal": lambda: flask((0.75, 0.05, 0.06), 0.36), "potion_mana": lambda: flask((0.08, 0.22, 0.85), 0.36),
    "elixir_might": lambda: flask((0.90, 0.36, 0.04), 0.34, True), "elixir_guard": lambda: flask((0.40, 0.45, 0.50), 0.34, True),
    "elixir_haste": lambda: flask((0.85, 0.80, 0.10), 0.34, True), "elixir_shield": lambda: flask((0.50, 0.20, 0.80), 0.34, True),
    "dish_fish": dish_fish, "dish_soup": dish_soup, "dish_roast": dish_roast, "dish_bread": dish_bread,
    "pelt": pelt, "tusk": tusk, "fang": fang, "bone": bone, "gland": gland, "scales": scales, "core": core,
    "slime": slime, "trophy": trophy, "horn": horn, "lasso": lasso, "saddle": saddle, "hearthstone": hearthstone,
    "token": token, "apple": apple, "fruit": fruit, "scroll": scroll, "pouch": pouch, "dust": dust,
}
for _name, _f in [("blade", sword), ("dagger", dagger), ("axe", axe), ("sickle", sickle), ("glaive", glaive), ("staff", staff),
                  ("head", head), ("chest", chest), ("legs", legs), ("feet", feet), ("hands", hands), ("wrist", wrist),
                  ("back", back), ("neck", neck), ("finger", finger)]:
    for _g in (1, 2, 3):
        KINDS[f"{_name}_{_g}"] = (lambda f, k: lambda: f(k))(_f, _g)


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    opt = dict(a.split("=", 1) for a in argv if "=" in a)
    only = opt["only"].split(",") if "only" in opt else None
    out = opt.get("out", OUT)
    part, parts = (int(x) for x in opt.get("part", "0/1").split("/"))
    os.makedirs(out, exist_ok=True)
    for i, (name, build) in enumerate(KINDS.items()):
        if (only and name not in only) or i % parts != part:
            continue
        reset()
        build()
        bpy.context.scene.render.filepath = os.path.join(out, f"{name}.png")
        bpy.ops.render.render(write_still=True)
        print("ITEM OK", name)


main()
