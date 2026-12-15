"""Headless Blender ability-icon renderer for Antediluvia.

Run:  blender --background --python scripts/render/icons.py
Outputs 128x128 PNGs to assets/sprites/icons/<ability>.png

Each icon is a small procedural 3D scene (primitives + emission/PBR
materials) lit consistently and rendered with Cycles-free EEVEE so the
whole set takes seconds and reads as one visual family: dark vignette
background, rim-lit subject, class-colored glow.
"""
import bpy
import math
import os
import sys

OUT_DIR = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "assets", "sprites", "icons"))
SIZE = 128


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.render.resolution_x = SIZE
    sc.render.resolution_y = SIZE
    sc.render.film_transparent = False
    # EEVEE (Blender 4.2+: EEVEE Next id is BLENDER_EEVEE_NEXT)
    try:
        sc.render.engine = "BLENDER_EEVEE_NEXT"
    except TypeError:
        sc.render.engine = "BLENDER_EEVEE"
    # World: near-black with a faint warm tint so icons match the HUD panel.
    world = bpy.data.worlds.new("w")
    world.use_nodes = True
    bg = world.node_tree.nodes["Background"]
    bg.inputs[0].default_value = (0.010, 0.010, 0.016, 1.0)
    bg.inputs[1].default_value = 1.0
    sc.world = world
    # Camera: straight-on, slight tilt for depth.
    cam_data = bpy.data.cameras.new("cam")
    cam = bpy.data.objects.new("cam", cam_data)
    sc.collection.objects.link(cam)
    cam.location = (0.0, -4.2, 0.9)
    cam.rotation_euler = (math.radians(78), 0, 0)
    sc.camera = cam
    # Key + rim lights shared by every icon.
    key = bpy.data.lights.new("key", type="AREA")
    key.energy = 400
    key.size = 3
    ko = bpy.data.objects.new("key", key)
    ko.location = (2.2, -2.5, 2.5)
    ko.rotation_euler = (math.radians(50), 0, math.radians(35))
    sc.collection.objects.link(ko)
    rim = bpy.data.lights.new("rim", type="AREA")
    rim.energy = 250
    rim.size = 2
    rim.color = (0.7, 0.8, 1.0)
    ro = bpy.data.objects.new("rim", rim)
    ro.location = (-2.0, 2.0, 1.5)
    ro.rotation_euler = (math.radians(-60), 0, math.radians(-140))
    sc.collection.objects.link(ro)


def mat(name, base, metal=0.0, rough=0.4, emit=None, emit_str=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*base, 1.0)
    bsdf.inputs["Metallic"].default_value = metal
    bsdf.inputs["Roughness"].default_value = rough
    if emit is not None:
        bsdf.inputs["Emission Color"].default_value = (*emit, 1.0)
        bsdf.inputs["Emission Strength"].default_value = emit_str
    return m


def add(mesh_op, m, loc=(0, 0, 0), rot=(0, 0, 0), scale=(1, 1, 1), **kw):
    mesh_op(location=loc, rotation=(math.radians(rot[0]), math.radians(rot[1]), math.radians(rot[2])), **kw)
    ob = bpy.context.active_object
    ob.scale = scale
    ob.data.materials.append(m)
    return ob


STEEL = lambda: mat("steel", (0.55, 0.55, 0.60), metal=1.0, rough=0.25)
GOLD = lambda: mat("gold", (0.85, 0.62, 0.15), metal=1.0, rough=0.35)
WOOD = lambda: mat("wood", (0.28, 0.16, 0.07), rough=0.8)
FIRE = lambda: mat("fire", (1.0, 0.25, 0.02), emit=(1.0, 0.30, 0.02), emit_str=2.2)
FROST = lambda: mat("frost", (0.35, 0.65, 1.0), emit=(0.25, 0.55, 1.0), emit_str=1.8)
HOLY = lambda: mat("holy", (1.0, 0.9, 0.45), emit=(1.0, 0.85, 0.35), emit_str=2.0)
SHADOW = lambda: mat("shadow", (0.4, 0.2, 0.6), emit=(0.5, 0.2, 0.8), emit_str=1.5)
BLOOD = lambda: mat("blood", (0.6, 0.05, 0.05), rough=0.5, emit=(0.8, 0.1, 0.1), emit_str=1.0)
LEAF = lambda: mat("leaf", (0.15, 0.5, 0.15), emit=(0.2, 0.8, 0.2), emit_str=1.2)


def rotate_objects(objs, rot, pivot=(0, 0, 0.3)):
    """Rotate the given objects as one group about `pivot` (matrix math —
    bpy.ops.transform is unreliable in --background)."""
    from mathutils import Matrix, Vector
    # matrix_world is stale until the depsgraph updates: reading it right
    # after setting ob.scale returns the UNSCALED matrix, and writing it back
    # threw the scale away (every rotated part rendered at full primitive
    # size). Update first.
    bpy.context.view_layer.update()
    piv = Vector(pivot)
    m = (Matrix.Translation(piv)
         @ Matrix.Rotation(math.radians(rot[0]), 4, "X")
         @ Matrix.Rotation(math.radians(rot[1]), 4, "Y")
         @ Matrix.Rotation(math.radians(rot[2]), 4, "Z")
         @ Matrix.Translation(-piv))
    for ob in objs:
        ob.matrix_world = m @ ob.matrix_world


def group_rotate_all(rot):
    rotate_objects([ob for ob in bpy.context.scene.collection.objects if ob.type == "MESH"], rot)


def sword(m_blade, m_hilt, tilt=18.0):
    # Composed vertically around z=0.3, then tilted as one group in the
    # camera plane so all parts stay attached.
    add(bpy.ops.mesh.primitive_cube_add, m_blade, loc=(0, 0, 0.55), scale=(0.14, 0.05, 0.95))
    add(bpy.ops.mesh.primitive_cone_add, m_blade, loc=(0, 0, 1.62), scale=(0.14, 0.05, 0.22))
    add(bpy.ops.mesh.primitive_cube_add, m_hilt, loc=(0, 0, -0.48), scale=(0.42, 0.08, 0.08))
    add(bpy.ops.mesh.primitive_cylinder_add, m_hilt, loc=(0, 0, -0.82), scale=(0.07, 0.07, 0.28))
    add(bpy.ops.mesh.primitive_uv_sphere_add, m_hilt, loc=(0, 0, -1.14), scale=(0.12, 0.12, 0.12))
    group_rotate_all((0, tilt, 0))


def arrow(m_shaft, m_head, loc=(0, 0, 0.3), tilt=30.0):
    # Vertical arrow parts offset by loc, tilted in the camera (x-z) plane.
    add(bpy.ops.mesh.primitive_cylinder_add, m_shaft, loc=(loc[0], loc[1], loc[2]), scale=(0.05, 0.05, 1.05))
    add(bpy.ops.mesh.primitive_cone_add, m_head, loc=(loc[0], loc[1], loc[2] + 1.2), scale=(0.15, 0.15, 0.28))
    add(bpy.ops.mesh.primitive_cube_add, m_head, loc=(loc[0] - 0.09, loc[1], loc[2] - 0.95), rot=(0, 35, 0), scale=(0.03, 0.02, 0.22))
    add(bpy.ops.mesh.primitive_cube_add, m_head, loc=(loc[0] + 0.09, loc[1], loc[2] - 0.95), rot=(0, -35, 0), scale=(0.03, 0.02, 0.22))
    group_rotate_all((0, tilt, 0))


def orb(m, loc=(0, 0, 0.4), r=0.8):
    bpy.ops.mesh.primitive_uv_sphere_add(location=loc, radius=r, segments=48, ring_count=24)
    ob = bpy.context.active_object
    bpy.ops.object.shade_smooth()
    ob.data.materials.append(m)
    return ob


def swirl(m, n=8, r=1.15, z=0.3):
    # Radial dashes in the camera (x-z) plane so the ring reads face-on.
    for i in range(n):
        a = 2 * math.pi * i / n
        add(bpy.ops.mesh.primitive_cube_add, m,
            loc=(r * math.cos(a), 0.3, z + r * math.sin(a)),
            rot=(0, -math.degrees(a), 0), scale=(0.30, 0.06, 0.06))


# ─── Icon scene builders ─────────────────────────────────────────────────────

def icon_attack():
    sword(STEEL(), WOOD(), tilt=18)

def icon_heroic_strike():
    sword(STEEL(), GOLD(), tilt=-24)
    orb(BLOOD(), loc=(0.85, -0.3, 1.15), r=0.26)

def icon_whirlwind():
    sword(STEEL(), WOOD(), tilt=55)
    swirl(mat("wind", (0.75, 0.85, 0.9), emit=(0.7, 0.85, 1.0), emit_str=1.2))

def icon_aimed_shot():
    m = mat("ring", (0.9, 0.2, 0.15), emit=(1.0, 0.2, 0.1), emit_str=1.5)
    bpy.ops.mesh.primitive_torus_add(location=(0, 0.5, 0.3), rotation=(math.radians(90), 0, 0), major_radius=0.95, minor_radius=0.05)
    bpy.context.active_object.data.materials.append(m)
    bpy.ops.mesh.primitive_torus_add(location=(0, 0.5, 0.3), rotation=(math.radians(90), 0, 0), major_radius=0.45, minor_radius=0.05)
    bpy.context.active_object.data.materials.append(m)
    arrow(WOOD(), STEEL(), tilt=32)

def icon_multi_shot():
    # Fan of three arrows; each is rotated only over the objects it added
    # (group_rotate_all would drag earlier arrows along with it).
    for ang in (-22, 0, 22):
        before = {ob.name for ob in bpy.context.scene.collection.objects}
        arrow(WOOD(), STEEL(), loc=(0, 0, 0.3), tilt=0)
        fresh = [ob for ob in bpy.context.scene.collection.objects
                 if ob.type == "MESH" and ob.name not in before]
        rotate_objects(fresh, (0, ang, 0), pivot=(0, 0, -0.8))

def icon_smite():
    m = HOLY()
    add(bpy.ops.mesh.primitive_cube_add, m, loc=(0, 0, 0.35), scale=(0.16, 0.16, 1.05))
    add(bpy.ops.mesh.primitive_cube_add, m, loc=(0, 0, 0.75), scale=(0.58, 0.16, 0.16))
    orb(mat("glow", (0.9, 0.75, 0.3), emit=(1, 0.8, 0.3), emit_str=0.5), loc=(0, 0.9, 0.35), r=1.15)

def icon_heal():
    m = mat("healcross", (0.15, 0.7, 0.3), emit=(0.15, 0.8, 0.25), emit_str=1.8)
    add(bpy.ops.mesh.primitive_cube_add, m, loc=(0, 0, 0.35), scale=(0.22, 0.22, 0.8))
    add(bpy.ops.mesh.primitive_cube_add, m, loc=(0, 0, 0.35), scale=(0.8, 0.22, 0.22))

def icon_firebolt():
    orb(FIRE(), loc=(-0.35, 0, 0.15), r=0.7)
    m = mat("trail", (1.0, 0.45, 0.05), emit=(1.0, 0.4, 0.03), emit_str=1.6)
    for i, s in enumerate((0.42, 0.28, 0.17)):
        orb(m, loc=(0.55 + i * 0.5, 0.15, 0.75 + i * 0.42), r=s)

def icon_frost_nova():
    orb(FROST(), loc=(0, 0, 0.3), r=0.5)
    m = FROST()
    for i in range(8):
        a = 2 * math.pi * i / 8
        add(bpy.ops.mesh.primitive_cone_add, m,
            loc=(1.0 * math.cos(a), 0, 0.3 + 1.0 * math.sin(a)),
            rot=(0, 90 - math.degrees(a), 0), scale=(0.13, 0.13, 0.45))


# ─── Class-kit icons (B03 follow-up, 2026-11-29) ─────────────────────────────
# One motif library, coloured by school, so all 64 abilities read as a set.

BONE = lambda: mat("bone", (0.85, 0.80, 0.68), rough=0.6)
DARK = lambda: mat("dark", (0.02, 0.02, 0.03), rough=0.9)
VENOM = lambda: mat("venom", (0.25, 0.85, 0.15), emit=(0.3, 0.9, 0.1), emit_str=1.8)
BARK = lambda: mat("bark", (0.22, 0.13, 0.06), rough=0.95)
CLOTH_RED = lambda: mat("redcloth", (0.65, 0.06, 0.05), rough=0.7)
CLOTH_WHITE = lambda: mat("whitecloth", (0.9, 0.88, 0.82), rough=0.8)
STONE = lambda: mat("stone", (0.35, 0.32, 0.30), rough=0.9)
FEL = lambda: mat("fel", (0.45, 1.0, 0.25), emit=(0.4, 1.0, 0.2), emit_str=2.0)
GLYPH = lambda: mat("glyph", (0.5, 0.4, 1.0), emit=(0.45, 0.35, 1.0), emit_str=2.0)
WATER = lambda: mat("water", (0.2, 0.45, 0.9), emit=(0.15, 0.4, 0.9), emit_str=1.0)
SKIN = lambda: mat("skin", (0.75, 0.55, 0.40), rough=0.6)


def new_objs(before):
    return [ob for ob in bpy.context.scene.collection.objects if ob.type == "MESH" and ob.name not in before]


def snapshot():
    return {ob.name for ob in bpy.context.scene.collection.objects}


def dagger(m_blade, m_hilt, loc=(0, 0, 0.3), tilt=-30.0):
    before = snapshot()
    x, y, z = loc
    add(bpy.ops.mesh.primitive_cube_add, m_blade, loc=(x, y, z + 0.35), scale=(0.12, 0.04, 0.6))
    add(bpy.ops.mesh.primitive_cone_add, m_blade, loc=(x, y, z + 1.08), scale=(0.12, 0.04, 0.16))
    add(bpy.ops.mesh.primitive_cube_add, m_hilt, loc=(x, y, z - 0.3), scale=(0.3, 0.07, 0.06))
    add(bpy.ops.mesh.primitive_cylinder_add, m_hilt, loc=(x, y, z - 0.55), scale=(0.06, 0.06, 0.22))
    rotate_objects(new_objs(before), (0, tilt, 0), pivot=(x, y, z))


def shield(m_face, m_rim, m_boss=None, loc=(0, 0, 0.3), r=1.0):
    bpy.ops.mesh.primitive_cylinder_add(location=loc, rotation=(math.radians(90), 0, 0), radius=r, depth=0.12, vertices=48)
    bpy.context.active_object.data.materials.append(m_face)
    bpy.ops.mesh.primitive_torus_add(location=(loc[0], loc[1] - 0.07, loc[2]), rotation=(math.radians(90), 0, 0), major_radius=r, minor_radius=0.08)
    bpy.context.active_object.data.materials.append(m_rim)
    if m_boss is not None:
        orb(m_boss, loc=(loc[0], loc[1] - 0.15, loc[2]), r=0.3 * r)


def ring(m, loc=(0, 0.4, 0.3), r=0.95, t=0.06):
    bpy.ops.mesh.primitive_torus_add(location=loc, rotation=(math.radians(90), 0, 0), major_radius=r, minor_radius=t)
    bpy.context.active_object.data.materials.append(m)


def drop(m, loc=(0, 0, 0.3), s=0.3):
    x, y, z = loc
    orb(m, loc=(x, y, z), r=s)
    add(bpy.ops.mesh.primitive_cone_add, m, loc=(x, y, z + s * 1.15), scale=(s * 0.72, s * 0.72, s * 0.9))


def flame(m_outer, m_inner=None, loc=(0, 0, 0.0), s=1.0):
    x, y, z = loc
    orb(m_outer, loc=(x, y, z + 0.1 * s), r=0.55 * s)
    add(bpy.ops.mesh.primitive_cone_add, m_outer, loc=(x, y, z + 0.85 * s), scale=(0.5 * s, 0.5 * s, 0.75 * s))
    add(bpy.ops.mesh.primitive_cone_add, m_outer, loc=(x - 0.38 * s, y, z + 0.55 * s), rot=(0, -20, 0), scale=(0.22 * s, 0.22 * s, 0.45 * s))
    add(bpy.ops.mesh.primitive_cone_add, m_outer, loc=(x + 0.36 * s, y, z + 0.5 * s), rot=(0, 25, 0), scale=(0.2 * s, 0.2 * s, 0.4 * s))
    if m_inner is not None:
        orb(m_inner, loc=(x, y - 0.35 * s, z + 0.15 * s), r=0.3 * s)


def burst(m, n=10, r=1.0, loc=(0, 0, 0.3), length=0.45, width=0.11):
    for i in range(n):
        a = 2 * math.pi * i / n
        add(bpy.ops.mesh.primitive_cone_add, m,
            loc=(loc[0] + r * math.cos(a), loc[1], loc[2] + r * math.sin(a)),
            rot=(0, 90 - math.degrees(a), 0), scale=(width, width, length))


def skull(m_bone, m_eye, loc=(0, 0, 0.35), s=1.0, crack=None):
    x, y, z = loc
    orb(m_bone, loc=(x, y, z + 0.15 * s), r=0.8 * s)
    add(bpy.ops.mesh.primitive_cube_add, m_bone, loc=(x, y - 0.1 * s, z - 0.62 * s), scale=(0.45 * s, 0.4 * s, 0.25 * s))
    for dx in (-0.3, 0.3):
        orb(m_eye, loc=(x + dx * s, y - 0.62 * s, z + 0.05 * s), r=0.2 * s)
    add(bpy.ops.mesh.primitive_cone_add, m_eye, loc=(x, y - 0.72 * s, z - 0.25 * s), rot=(0, 180, 0), scale=(0.08 * s, 0.05 * s, 0.12 * s))
    if crack is not None:
        add(bpy.ops.mesh.primitive_cube_add, crack, loc=(x + 0.15 * s, y - 0.55 * s, z + 0.6 * s), rot=(0, 35, 0), scale=(0.05 * s, 0.05 * s, 0.4 * s))
        add(bpy.ops.mesh.primitive_cube_add, crack, loc=(x + 0.32 * s, y - 0.52 * s, z + 0.3 * s), rot=(0, -20, 0), scale=(0.05 * s, 0.05 * s, 0.22 * s))


def eye(m_white, m_iris, loc=(0, 0, 0.3), s=1.0):
    x, y, z = loc
    bpy.ops.mesh.primitive_uv_sphere_add(location=(x, y, z), radius=1.0, segments=48, ring_count=24)
    ob = bpy.context.active_object
    ob.scale = (1.0 * s, 0.35 * s, 0.5 * s)
    bpy.ops.object.shade_smooth()
    ob.data.materials.append(m_white)
    orb(m_iris, loc=(x, y - 0.25 * s, z), r=0.34 * s)
    orb(DARK(), loc=(x, y - 0.5 * s, z), r=0.14 * s)


def hand(m, loc=(0, 0, 0.0), s=1.0):
    x, y, z = loc
    add(bpy.ops.mesh.primitive_cube_add, m, loc=(x, y, z), scale=(0.45 * s, 0.14 * s, 0.5 * s))
    for i, dx in enumerate((-0.33, -0.11, 0.11, 0.33)):
        h = (0.42, 0.5, 0.48, 0.38)[i] * s
        add(bpy.ops.mesh.primitive_cylinder_add, m, loc=(x + dx * s, y, z + 0.5 * s + h), scale=(0.1 * s, 0.1 * s, h))
    add(bpy.ops.mesh.primitive_cylinder_add, m, loc=(x - 0.6 * s, y, z + 0.2 * s), rot=(0, -50, 0), scale=(0.11 * s, 0.11 * s, 0.32 * s))


def leaf(m, loc=(0, 0, 0.3), rot=0.0, s=1.0):
    before = snapshot()
    bpy.ops.mesh.primitive_uv_sphere_add(location=loc, radius=1.0, segments=32, ring_count=16)
    ob = bpy.context.active_object
    ob.scale = (0.38 * s, 0.06 * s, 0.85 * s)
    bpy.ops.object.shade_smooth()
    ob.data.materials.append(m)
    add(bpy.ops.mesh.primitive_cube_add, mat("vein", (0.6, 0.85, 0.35)), loc=(loc[0], loc[1] - 0.07 * s, loc[2]), scale=(0.02 * s, 0.01 * s, 0.75 * s))
    rotate_objects(new_objs(before), (0, rot, 0), pivot=loc)


def staff(m_wood, m_top, tilt=20.0, top_r=0.3):
    before = snapshot()
    add(bpy.ops.mesh.primitive_cylinder_add, m_wood, loc=(0, 0, 0.0), scale=(0.07, 0.07, 1.5))
    orb(m_top, loc=(0, 0, 1.55), r=top_r)
    ring(m_wood, loc=(0, 0, 1.55), r=top_r + 0.08, t=0.04)
    rotate_objects(new_objs(before), (0, tilt, 0), pivot=(0, 0, 0.3))


def wing(m, side, loc=(0, 0, 0.3)):
    for i in range(4):
        bpy.ops.mesh.primitive_uv_sphere_add(radius=1.0, segments=24, ring_count=12)
        ob = bpy.context.active_object
        ob.scale = (0.75 - i * 0.12, 0.05, 0.17)
        ob.location = (loc[0] + side * (0.6 + i * 0.12), loc[1], loc[2] + 0.45 - i * 0.28)
        ob.rotation_euler = (0, math.radians(side * (25 + i * 12)), 0)
        bpy.ops.object.shade_smooth()
        ob.data.materials.append(m)


def slab(m, loc=(0, 0.2, -0.75), w=1.6, d=1.2, h=0.18):
    add(bpy.ops.mesh.primitive_cube_add, m, loc=loc, scale=(w, d, h))


def cracks(m, loc=(0, -0.2, -0.55)):
    x, y, z = loc
    for (dx, a, l) in ((0.0, 0, 0.9), (-0.45, 40, 0.45), (0.5, -35, 0.5), (0.25, 70, 0.3)):
        add(bpy.ops.mesh.primitive_cube_add, m, loc=(x + dx, y, z), rot=(0, 0, a), scale=(0.06, l, 0.03))


def bolt_trail(m_core, m_trail):
    orb(m_core, loc=(-0.35, 0, 0.15), r=0.66)
    for i, s in enumerate((0.42, 0.28, 0.17)):
        orb(m_trail, loc=(0.55 + i * 0.5, 0.15, 0.75 + i * 0.42), r=s)


def shards(m, n=5, spread=70.0, length=0.8, pivot=(0, 0, -0.7)):
    for i in range(n):
        ang = -spread / 2 + spread * i / max(1, n - 1)
        before = snapshot()
        add(bpy.ops.mesh.primitive_cone_add, m, loc=(0, 0, pivot[2] + 1.0), scale=(0.14, 0.05, length))
        rotate_objects(new_objs(before), (0, ang, 0), pivot=pivot)


def raindrops(m, n=9, top=1.25):
    pts = [(-0.9, 0.9), (-0.35, 1.2), (0.25, 0.95), (0.8, 1.15), (-0.65, 0.25), (0.05, 0.4), (0.6, 0.3), (-0.2, -0.3), (0.45, -0.4)]
    for (x, z) in pts[:n]:
        drop(m, loc=(x, 0, z - 0.2), s=0.14)


def thorny_ring(m_vine, m_thorn, r=0.95):
    ring(m_vine, loc=(0, 0.2, 0.3), r=r, t=0.09)
    burst(m_thorn, n=12, r=r + 0.12, loc=(0, 0.2, 0.3), length=0.2, width=0.07)


def roots(m, n=5):
    for i in range(n):
        x = -0.9 + 1.8 * i / (n - 1)
        before = snapshot()
        bpy.ops.mesh.primitive_torus_add(location=(x, 0, -0.4), rotation=(math.radians(90), math.radians(90), 0), major_radius=0.6, minor_radius=0.08)
        bpy.context.active_object.data.materials.append(m)
        rotate_objects(new_objs(before), (0, (-1) ** i * 25, 0), pivot=(x, 0, -0.4))


def swarm(m, n=22, seed=7):
    import random
    rnd = random.Random(seed)
    for _ in range(n):
        bpy.ops.mesh.primitive_uv_sphere_add(radius=1.0, segments=12, ring_count=8)
        ob = bpy.context.active_object
        ob.scale = (0.13, 0.06, 0.07)
        ob.location = (rnd.uniform(-1.1, 1.1), rnd.uniform(-0.2, 0.4), rnd.uniform(-0.6, 1.2))
        ob.rotation_euler = (0, rnd.uniform(-0.8, 0.8), rnd.uniform(-0.6, 0.6))
        ob.data.materials.append(m)


def hourglass(m_frame, m_sand):
    add(bpy.ops.mesh.primitive_cone_add, m_sand, loc=(0, 0, 0.75), rot=(180, 0, 0), scale=(0.55, 0.55, 0.45))
    add(bpy.ops.mesh.primitive_cone_add, m_sand, loc=(0, 0, -0.15), scale=(0.55, 0.55, 0.45))
    for z in (1.22, -0.62):
        add(bpy.ops.mesh.primitive_cylinder_add, m_frame, loc=(0, 0, z), scale=(0.72, 0.72, 0.06))
    for dx in (-0.62, 0.62):
        add(bpy.ops.mesh.primitive_cylinder_add, m_frame, loc=(dx, -0.1, 0.3), scale=(0.05, 0.05, 0.9))


def horn(m, tilt=30.0):
    before = snapshot()
    for i in range(6):
        add(bpy.ops.mesh.primitive_cylinder_add, m, loc=(-0.9 + i * 0.34, 0, -0.35 + (i * 0.11) ** 1.6), rot=(0, 90 - i * 8, 0), scale=(0.08 + i * 0.045, 0.08 + i * 0.045, 0.2))
    rotate_objects(new_objs(before), (0, -tilt, 0), pivot=(0, 0, 0.3))


def banner(m_cloth, m_pole, m_mark=None):
    add(bpy.ops.mesh.primitive_cylinder_add, m_pole, loc=(-0.75, 0, 0.2), scale=(0.06, 0.06, 1.45))
    orb(GOLD(), loc=(-0.75, 0, 1.68), r=0.12)
    add(bpy.ops.mesh.primitive_cube_add, m_cloth, loc=(0.0, 0, 0.75), scale=(0.72, 0.04, 0.72))
    add(bpy.ops.mesh.primitive_cone_add, m_cloth, loc=(0.0, 0, -0.18), rot=(180, 0, 0), scale=(0.72, 0.04, 0.3))
    if m_mark is not None:
        orb(m_mark, loc=(0.0, -0.12, 0.75), r=0.26)


def mace(m_head, m_shaft, tilt=-25.0):
    before = snapshot()
    add(bpy.ops.mesh.primitive_cylinder_add, m_shaft, loc=(0, 0, -0.25), scale=(0.07, 0.07, 0.95))
    orb(m_head, loc=(0, 0, 0.9), r=0.38)
    for i in range(6):
        a = 2 * math.pi * i / 6
        add(bpy.ops.mesh.primitive_cone_add, m_head, loc=(0.4 * math.cos(a), 0.4 * math.sin(a), 0.9), rot=(0, 90, math.degrees(a)), scale=(0.1, 0.1, 0.18))
    rotate_objects(new_objs(before), (0, tilt, 0), pivot=(0, 0, 0.3))


def scales(m):
    add(bpy.ops.mesh.primitive_cylinder_add, m, loc=(0, 0, 0.1), scale=(0.06, 0.06, 1.0))
    add(bpy.ops.mesh.primitive_cube_add, m, loc=(0, 0, 1.05), scale=(1.05, 0.05, 0.05))
    for dx, dz in ((-0.95, 0.2), (0.95, 0.35)):
        add(bpy.ops.mesh.primitive_cone_add, m, loc=(dx, 0, dz), rot=(180, 0, 0), scale=(0.38, 0.38, 0.14))
        add(bpy.ops.mesh.primitive_cube_add, m, loc=(dx, 0, (dz + 1.05) / 2), scale=(0.015, 0.015, (1.05 - dz) / 2))
    add(bpy.ops.mesh.primitive_cube_add, m, loc=(0, 0, -0.9), scale=(0.5, 0.25, 0.08))


def book(m_cover, m_page):
    for side in (-1, 1):
        add(bpy.ops.mesh.primitive_cube_add, m_cover, loc=(side * 0.55, 0.05, 0.25), rot=(0, side * -12, 0), scale=(0.55, 0.04, 0.75))
        add(bpy.ops.mesh.primitive_cube_add, m_page, loc=(side * 0.52, -0.02, 0.27), rot=(0, side * -12, 0), scale=(0.5, 0.03, 0.7))


def claw_marks(m):
    for dx in (-0.45, 0.0, 0.45):
        add(bpy.ops.mesh.primitive_cube_add, m, loc=(dx, 0, 0.3), rot=(0, 28, 0), scale=(0.08, 0.04, 1.05))


def snare_loop(m_rope, m_stake):
    ring(m_rope, loc=(0, 0.2, 0.15), r=0.75, t=0.07)
    add(bpy.ops.mesh.primitive_cylinder_add, m_rope, loc=(0.4, 0.1, 1.0), rot=(0, 35, 0), scale=(0.05, 0.05, 0.6))
    add(bpy.ops.mesh.primitive_cone_add, m_stake, loc=(0.8, 0.1, 1.5), rot=(0, 180, 0), scale=(0.1, 0.1, 0.35))


def cloud(m):
    for (x, z, r) in ((-0.55, 0.9, 0.42), (0.0, 1.1, 0.55), (0.55, 0.92, 0.42), (-0.25, 0.75, 0.38), (0.3, 0.75, 0.38)):
        orb(m, loc=(x, 0.1, z), r=r)


# Warrior
def icon_rend():
    dagger(STEEL(), WOOD(), loc=(-0.2, 0, 0.3), tilt=-35)
    for i, z in enumerate((0.55, 0.1, -0.4)):
        drop(BLOOD(), loc=(0.75, -0.2, z), s=0.16 - 0.02 * i)

def icon_challenging_roar():
    horn(GOLD())
    m = mat("roar", (1.0, 0.55, 0.2), emit=(1.0, 0.5, 0.15), emit_str=1.4)
    for r in (0.55, 0.85):
        swirl(m, n=6, r=r, z=0.9)

def icon_brace():
    shield(STEEL(), GOLD(), GOLD())

def icon_hamstring():
    sword(STEEL(), WOOD(), tilt=70)
    add(bpy.ops.mesh.primitive_cube_add, BLOOD(), loc=(0.1, -0.3, -0.5), rot=(0, -20, 0), scale=(0.9, 0.04, 0.06))

def icon_skull_crack():
    skull(BONE(), DARK(), crack=DARK())
    mace(STEEL(), WOOD(), tilt=-55)

def icon_war_cry():
    banner(CLOTH_RED(), WOOD(), GOLD())

# Hunter
def icon_viper_sting():
    arrow(WOOD(), VENOM(), tilt=32)
    drop(VENOM(), loc=(-0.7, -0.2, 1.0), s=0.2)

def icon_snare():
    snare_loop(mat("rope", (0.6, 0.45, 0.25), rough=0.9), WOOD())

def icon_staggering_shot():
    arrow(WOOD(), STEEL(), tilt=32)
    burst(mat("daze", (1.0, 0.9, 0.3), emit=(1.0, 0.85, 0.2), emit_str=1.8), n=7, r=0.5, loc=(-0.55, -0.2, 1.05), length=0.18, width=0.07)

def icon_field_dressing():
    add(bpy.ops.mesh.primitive_cylinder_add, CLOTH_WHITE(), loc=(-0.2, 0, 0.1), rot=(90, 0, 0), scale=(0.65, 0.65, 0.35))
    add(bpy.ops.mesh.primitive_cube_add, CLOTH_WHITE(), loc=(0.75, 0, -0.35), rot=(0, -25, 0), scale=(0.45, 0.03, 0.22))
    m = mat("healcross", (0.15, 0.7, 0.3), emit=(0.15, 0.8, 0.25), emit_str=1.8)
    add(bpy.ops.mesh.primitive_cube_add, m, loc=(-0.2, -0.4, 0.1), scale=(0.1, 0.05, 0.36))
    add(bpy.ops.mesh.primitive_cube_add, m, loc=(-0.2, -0.4, 0.1), scale=(0.36, 0.05, 0.1))

def icon_hunters_mark():
    m = mat("ring", (0.9, 0.2, 0.15), emit=(1.0, 0.2, 0.1), emit_str=1.5)
    ring(m, r=0.95)
    ring(m, r=0.55)
    orb(m, loc=(0, 0.4, 0.3), r=0.16)
    for a in (0, 90, 180, 270):
        add(bpy.ops.mesh.primitive_cube_add, m, loc=(1.15 * math.cos(math.radians(a)), 0.4, 0.3 + 1.15 * math.sin(math.radians(a))), rot=(0, -a, 0), scale=(0.22, 0.04, 0.04))

def icon_volley():
    for i, x in enumerate((-0.8, -0.25, 0.3, 0.85)):
        before = snapshot()
        arrow(WOOD(), STEEL(), loc=(x, 0, 0.5 - (i % 2) * 0.35), tilt=0)
        rotate_objects(new_objs(before), (0, 180 + 15, 0), pivot=(x, 0, 0.5 - (i % 2) * 0.35))
        for ob in new_objs(before):
            ob.scale = tuple(v * 0.6 for v in ob.scale)

# Priest
def icon_word_of_reproof():
    book(mat("cover", (0.45, 0.25, 0.1), rough=0.6), CLOTH_WHITE())
    burst(HOLY(), n=9, r=0.9, loc=(0, -0.1, 1.15), length=0.2, width=0.06)

def icon_renewal():
    leaf(LEAF(), loc=(-0.35, 0, 0.3), rot=-25)
    leaf(LEAF(), loc=(0.4, 0, 0.2), rot=30, s=0.8)
    for i in range(5):
        orb(HOLY(), loc=(-0.9 + i * 0.45, -0.25, -0.6 + i * 0.35), r=0.09)

def icon_covering():
    wing(HOLY(), -1)
    wing(HOLY(), 1)
    orb(mat("glow", (0.9, 0.75, 0.3), emit=(1, 0.8, 0.3), emit_str=0.9), loc=(0, 0, 0.35), r=0.3)

def icon_intercession():
    hand(SKIN(), loc=(0, 0, -0.55), s=0.9)
    burst(HOLY(), n=10, r=0.55, loc=(0, -0.1, 1.15), length=0.18, width=0.06)
    orb(HOLY(), loc=(0, -0.1, 1.15), r=0.2)

def icon_rebuke():
    hand(SKIN(), loc=(0, 0, -0.5), s=0.9)
    m = mat("rebuke", (1.0, 0.95, 0.6), emit=(1.0, 0.9, 0.5), emit_str=1.6)
    ring(m, loc=(0, -0.35, 0.2), r=1.05, t=0.05)
    ring(m, loc=(0, -0.35, 0.2), r=1.3, t=0.035)

def icon_benediction():
    burst(HOLY(), n=12, r=0.85, length=0.42, width=0.1)
    orb(HOLY(), loc=(0, 0, 0.3), r=0.45)

# Mage
def icon_frost_shard():
    shards(FROST(), n=3, spread=40, length=0.95)

def icon_ward_of_glyphs():
    ring(GLYPH(), r=1.05, t=0.05)
    for i in range(8):
        a = 2 * math.pi * i / 8
        add(bpy.ops.mesh.primitive_cube_add, GLYPH(), loc=(0.78 * math.cos(a), 0.35, 0.3 + 0.78 * math.sin(a)), rot=(0, 45 + i * 20, 0), scale=(0.12, 0.03, 0.05))
    orb(mat("ward", (0.5, 0.45, 1.0), emit=(0.4, 0.35, 1.0), emit_str=0.5), loc=(0, 0.6, 0.3), r=0.55)

def icon_kindle():
    for a in (-20, 20):
        add(bpy.ops.mesh.primitive_cylinder_add, WOOD(), loc=(0, 0, -0.75), rot=(0, 90 + a, 0), scale=(0.15, 0.15, 0.8))
    flame(FIRE(), mat("core", (1.0, 0.9, 0.4), emit=(1.0, 0.85, 0.3), emit_str=3.0), loc=(0, 0, -0.35), s=0.85)

def icon_quicken():
    hourglass(GOLD(), mat("sand", (0.95, 0.7, 0.3), emit=(1.0, 0.6, 0.2), emit_str=1.4))

def icon_pyre_blast():
    flame(FIRE(), mat("core", (1.0, 0.9, 0.4), emit=(1.0, 0.85, 0.3), emit_str=3.0), loc=(0, 0, -0.3), s=1.1)
    burst(FIRE(), n=8, r=1.15, loc=(0, 0.1, 0.3), length=0.25, width=0.08)

def icon_rain_of_brimstone():
    cloud(mat("smoke", (0.18, 0.12, 0.1), rough=0.9))
    raindrops(FIRE(), n=7, top=0.5)

# Wanderer
def icon_shiv():
    dagger(STEEL(), DARK(), tilt=-40)

def icon_lacerate():
    claw_marks(BLOOD())

def icon_blindside():
    orb(SHADOW(), loc=(0.3, 0.6, 0.45), r=0.85)
    dagger(STEEL(), DARK(), loc=(-0.2, 0, 0.2), tilt=40)

def icon_slip_away():
    m = mat("smoke", (0.45, 0.45, 0.5), emit=(0.3, 0.3, 0.4), emit_str=0.4)
    for i, (x, z, r) in enumerate(((-0.6, -0.4, 0.5), (0.0, 0.1, 0.42), (0.5, 0.55, 0.33), (0.85, 0.95, 0.22))):
        orb(m, loc=(x, 0, z), r=r)
    orb(SHADOW(), loc=(-0.65, -0.3, -0.35), r=0.3)

def icon_venom_edge():
    dagger(VENOM(), DARK(), tilt=-30)
    drop(VENOM(), loc=(0.75, -0.2, -0.3), s=0.2)

def icon_fan_of_flint():
    shards(STONE(), n=5, spread=90, length=0.6)

def icon_mark_of_nod():
    # Cain's brand: a dark flame burned inside a shadow ring.
    ring(SHADOW(), r=0.95, t=0.07)
    flame(SHADOW(), mat("ember", (0.9, 0.3, 0.6), emit=(0.9, 0.2, 0.6), emit_str=2.0), loc=(0, 0.3, -0.15), s=0.55)

def icon_kinslayers_strike():
    dagger(BLOOD(), DARK(), tilt=25)
    for i in range(3):
        drop(BLOOD(), loc=(-0.5 + i * 0.12, -0.2, -0.3 - i * 0.35), s=0.13)

# Herald
def icon_righteous_strike():
    mace(GOLD(), WOOD(), tilt=-25)
    orb(mat("glow", (0.9, 0.75, 0.3), emit=(1, 0.8, 0.3), emit_str=0.6), loc=(0.4, 0.8, 1.0), r=0.7)

def icon_mending_touch():
    hand(SKIN(), loc=(0, 0, -0.55), s=0.9)
    orb(mat("mend", (0.5, 0.95, 0.45), emit=(0.6, 1.0, 0.4), emit_str=1.6), loc=(0, -0.2, 0.95), r=0.33)

def icon_judgment():
    scales(GOLD())

def icon_summons():
    horn(mat("brass", (0.9, 0.7, 0.3), metal=0.3, rough=0.4), tilt=15)
    burst(HOLY(), n=6, r=0.35, loc=(0.95, -0.1, 1.0), length=0.16, width=0.05)

def icon_hallowed_ground():
    slab(STONE())
    ring(HOLY(), loc=(0, -0.1, -0.45), r=0.95, t=0.06)
    for i, x in enumerate((-0.6, -0.2, 0.2, 0.6)):
        add(bpy.ops.mesh.primitive_cube_add, HOLY(), loc=(x, 0.1, 0.35 + 0.15 * (i % 2)), scale=(0.035, 0.035, 0.75 - 0.15 * (i % 2)))

def icon_aegis_of_faith():
    shield(HOLY(), GOLD(), GOLD())

def icon_staff_of_reproof():
    staff(WOOD(), HOLY(), tilt=18)

def icon_blessing_of_seth():
    burst(GOLD(), n=8, r=0.85, length=0.5, width=0.12)
    orb(HOLY(), loc=(0, 0, 0.3), r=0.4)
    ring(GOLD(), loc=(0, -0.2, 0.3), r=0.55, t=0.05)

# Warden
def icon_thorn_lash():
    m_vine = mat("vine", (0.2, 0.45, 0.12), rough=0.7)
    for i in range(9):
        a = math.radians(200 - i * 25)
        x, z = 0.9 * math.cos(a), 0.3 + 0.9 * math.sin(a) * (0.6 + i * 0.06)
        orb(m_vine, loc=(x, 0, z), r=0.11)
        add(bpy.ops.mesh.primitive_cone_add, LEAF(), loc=(x * 1.15, 0, z + 0.12), rot=(0, 20, 0), scale=(0.05, 0.05, 0.12))

def icon_regrowth():
    add(bpy.ops.mesh.primitive_cylinder_add, mat("stem", (0.25, 0.55, 0.15)), loc=(0, 0, -0.3), scale=(0.06, 0.06, 0.8))
    leaf(LEAF(), loc=(-0.42, 0, 0.55), rot=-45, s=0.7)
    leaf(LEAF(), loc=(0.42, 0, 0.35), rot=45, s=0.65)
    slab(mat("soil", (0.18, 0.11, 0.06), rough=1.0), loc=(0, 0.2, -1.1), w=1.0, d=0.6, h=0.12)

def icon_entangling_roots():
    roots(BARK())
    # Soil in front hides the lower halves, so the loops read as roots
    # arching out of the ground.
    add(bpy.ops.mesh.primitive_cube_add, mat("soil", (0.18, 0.11, 0.06), rough=1.0), loc=(0, -0.45, -0.85), scale=(1.6, 0.2, 0.45))

def icon_locust_swarm():
    swarm(mat("locust", (0.45, 0.38, 0.12), rough=0.6))

def icon_barkskin():
    shield(BARK(), WOOD(), LEAF())
    for dz in (-0.5, -0.1, 0.3, 0.7):
        add(bpy.ops.mesh.primitive_cube_add, WOOD(), loc=(0, -0.08, dz), scale=(0.75, 0.02, 0.04))

def icon_briar_ring():
    thorny_ring(mat("vine", (0.2, 0.45, 0.12), rough=0.7), LEAF())

def icon_gentle_rain():
    cloud(mat("cloud", (0.75, 0.78, 0.85), rough=0.9))
    raindrops(WATER(), n=7)

def icon_earthshaker():
    slab(STONE())
    cracks(mat("magma", (1.0, 0.4, 0.05), emit=(1.0, 0.35, 0.05), emit_str=2.0))
    for (x, z, r) in ((-0.7, 0.2, 0.22), (0.2, 0.55, 0.18), (0.75, 0.1, 0.25)):
        orb(STONE(), loc=(x, -0.2, z), r=r)

# Occultist
def icon_umbral_bolt():
    bolt_trail(SHADOW(), mat("strail", (0.35, 0.15, 0.55), emit=(0.45, 0.15, 0.7), emit_str=1.4))

def icon_wasting_curse():
    skull(mat("ghostbone", (0.6, 0.55, 0.7), emit=(0.4, 0.2, 0.6), emit_str=0.6), SHADOW())

def icon_siphon_life():
    drop(BLOOD(), loc=(0, -0.1, 0.0), s=0.45)
    swirl(SHADOW(), n=10, r=1.1, z=0.3)

def icon_dread():
    eye(mat("dreadeye", (0.2, 0.05, 0.25), emit=(0.3, 0.05, 0.4), emit_str=0.8), mat("iris", (0.9, 0.1, 0.1), emit=(1.0, 0.1, 0.05), emit_str=2.0))

def icon_curse_of_frailty():
    m = mat("ghostbone", (0.6, 0.55, 0.7), emit=(0.4, 0.2, 0.6), emit_str=0.6)
    add(bpy.ops.mesh.primitive_cylinder_add, m, loc=(-0.45, 0, 0.55), rot=(0, 40, 0), scale=(0.13, 0.13, 0.55))
    add(bpy.ops.mesh.primitive_cylinder_add, m, loc=(0.45, 0, -0.15), rot=(0, 40, 0), scale=(0.13, 0.13, 0.55))
    for (x, z) in ((-0.85, 0.95), (0.85, -0.55)):
        orb(m, loc=(x, 0, z), r=0.22)
    orb(SHADOW(), loc=(0, -0.1, 0.2), r=0.2)

def icon_watchers_whisper():
    eye(mat("watcher", (0.85, 0.8, 0.6), emit=(0.6, 0.5, 0.3), emit_str=0.5), SHADOW(), loc=(0, 0, 0.45), s=0.85)
    for r in (1.05, 1.3):
        swirl(SHADOW(), n=8, r=r, z=0.45)

def icon_hex_of_unmaking():
    # A ward ring breaking apart: arc segments drifting outward.
    for i in range(8):
        a = 2 * math.pi * i / 8
        out = 0.12 * (i % 3)
        r = 0.9 + out
        add(bpy.ops.mesh.primitive_cube_add, SHADOW(), loc=(r * math.cos(a), 0.35, 0.3 + r * math.sin(a)), rot=(0, -math.degrees(a) + 90, 0), scale=(0.07, 0.04, 0.3))
    orb(SHADOW(), loc=(0, 0.4, 0.3), r=0.28)
    cracks(DARK(), loc=(0, 0.0, 0.3))

def icon_fires_of_hermon():
    add(bpy.ops.mesh.primitive_cone_add, STONE(), loc=(0, 0.4, -0.55), scale=(1.4, 0.8, 0.9), vertices=7)
    flame(FEL(), mat("felcore", (0.85, 1.0, 0.6), emit=(0.8, 1.0, 0.5), emit_str=3.0), loc=(0, -0.2, 0.25), s=0.8)


KIT_ICONS = {
    "rend": icon_rend, "challenging_roar": icon_challenging_roar, "brace": icon_brace,
    "hamstring": icon_hamstring, "skull_crack": icon_skull_crack, "war_cry": icon_war_cry,
    "viper_sting": icon_viper_sting, "snare": icon_snare, "staggering_shot": icon_staggering_shot,
    "field_dressing": icon_field_dressing, "hunters_mark": icon_hunters_mark, "volley": icon_volley,
    "word_of_reproof": icon_word_of_reproof, "renewal": icon_renewal, "covering": icon_covering,
    "intercession": icon_intercession, "rebuke": icon_rebuke, "benediction": icon_benediction,
    "frost_shard": icon_frost_shard, "ward_of_glyphs": icon_ward_of_glyphs, "kindle": icon_kindle,
    "quicken": icon_quicken, "pyre_blast": icon_pyre_blast, "rain_of_brimstone": icon_rain_of_brimstone,
    "shiv": icon_shiv, "lacerate": icon_lacerate, "blindside": icon_blindside, "slip_away": icon_slip_away,
    "venom_edge": icon_venom_edge, "fan_of_flint": icon_fan_of_flint, "mark_of_nod": icon_mark_of_nod,
    "kinslayers_strike": icon_kinslayers_strike,
    "righteous_strike": icon_righteous_strike, "mending_touch": icon_mending_touch, "judgment": icon_judgment,
    "summons": icon_summons, "hallowed_ground": icon_hallowed_ground, "aegis_of_faith": icon_aegis_of_faith,
    "staff_of_reproof": icon_staff_of_reproof, "blessing_of_seth": icon_blessing_of_seth,
    "thorn_lash": icon_thorn_lash, "regrowth": icon_regrowth, "entangling_roots": icon_entangling_roots,
    "locust_swarm": icon_locust_swarm, "barkskin": icon_barkskin, "briar_ring": icon_briar_ring,
    "gentle_rain": icon_gentle_rain, "earthshaker": icon_earthshaker,
    "umbral_bolt": icon_umbral_bolt, "wasting_curse": icon_wasting_curse, "siphon_life": icon_siphon_life,
    "dread": icon_dread, "curse_of_frailty": icon_curse_of_frailty, "watchers_whisper": icon_watchers_whisper,
    "hex_of_unmaking": icon_hex_of_unmaking, "fires_of_hermon": icon_fires_of_hermon,
}


ICONS = {
    "attack": icon_attack,
    "heroic_strike": icon_heroic_strike,
    "whirlwind": icon_whirlwind,
    "aimed_shot": icon_aimed_shot,
    "multi_shot": icon_multi_shot,
    "smite": icon_smite,
    "heal": icon_heal,
    "firebolt": icon_firebolt,
    "frost_nova": icon_frost_nova,
    **KIT_ICONS,
}


def main():
    os.makedirs(OUT_DIR, exist_ok=True)
    # `-- only=a,b` renders a subset (after Blender's own `--` separator).
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    only = next((a[5:].split(",") for a in argv if a.startswith("only=")), None)
    for name, build in ICONS.items():
        if only and name not in only:
            continue
        reset_scene()
        build()
        path = os.path.join(OUT_DIR, f"{name}.png")
        bpy.context.scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        print(f"ICON OK {path}")
    print(f"DONE {len(ICONS)} icons -> {OUT_DIR}")


main()
