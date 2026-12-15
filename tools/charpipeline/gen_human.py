"""Antediluvia realistic-human generator (Blender + MPFB2, headless).

Run through tools/charpipeline/run.sh, which points Blender at an ISOLATED
user profile (BLENDER_USER_RESOURCES) with MPFB2 and the CC0
makehuman_system_assets pack installed, so Daniel's own Blender setup is
never touched.

    blender --background --factory-startup --python gen_human.py -- \
        --spec spec.json --out out.glb [--preview preview.png]

spec.json: {"gender": 0..1, "age": 0..1, "muscle": 0..1, "weight": 0..1,
            "height": 0..1, "proportions": 0..1,
            "race": {"african": .., "asian": .., "caucasian": ..},
            "skin": "young_caucasian_male", "hair": "short02" | null,
            "eyebrows": "eyebrow001", "garment": [r, g, b]}

MPFB-generated meshes are CC0 (see MPFB LICENSE.ASSETS.md); the system asset
pack is CC0. MPFB's own code is GPL and is NOT shipped with the game — only
this script's output is.
"""
import argparse, importlib, json, math, os, sys

import bpy
from mathutils import Matrix, Quaternion, Vector


def dynamic_import(pkg, key):
    for amod in list(sys.modules):
        if amod.endswith(pkg):
            return getattr(importlib.import_module(amod), key)
    raise ValueError(pkg)


HumanService = dynamic_import("mpfb.services.humanservice", "HumanService")
AssetService = dynamic_import("mpfb.services.assetservice", "AssetService")
ExportService = dynamic_import("mpfb.services.exportservice", "ExportService")
ObjectService = dynamic_import("mpfb.services.objectservice", "ObjectService")

argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
ap = argparse.ArgumentParser()
ap.add_argument("--spec", required=True)
ap.add_argument("--out", required=True)
ap.add_argument("--preview")
ap.add_argument("--anim-source", help="KayKit GLB whose clips are retargeted")
ap.add_argument("--clips", default="Idle,Running_A,Walking_A,1H_Melee_Attack_Chop,Death_A,Spellcast_Shoot,Hit_A")
args = ap.parse_args(argv)
spec = json.load(open(args.spec))

# ── Clean scene ─────────────────────────────────────────────────────────────
bpy.ops.wm.read_factory_settings(use_empty=True)

# ── Body ────────────────────────────────────────────────────────────────────
macro = {
    "gender": spec.get("gender", 1.0),
    "age": spec.get("age", 0.5),
    "muscle": spec.get("muscle", 0.5),
    "weight": spec.get("weight", 0.5),
    "proportions": spec.get("proportions", 0.5),
    "height": spec.get("height", 0.5),
    "cupsize": spec.get("cupsize", 0.5),
    "firmness": spec.get("firmness", 0.5),
    "race": spec.get("race", {"african": 0.33, "asian": 0.33, "caucasian": 0.34}),
}
basemesh = HumanService.create_human(macro_detail_dict=macro)

skin = AssetService.find_asset_absolute_path(spec.get("skin", "young_caucasian_male") + ".mhmat", asset_subdir="skins")
if skin:
    HumanService.set_character_skin(skin, basemesh, skin_type="GAMEENGINE")

HumanService.add_builtin_rig(basemesh, "game_engine")

for subdir, fname, atype in [
    ("eyes", "low-poly.mhclo", "Eyes"),
    ("eyebrows", spec.get("eyebrows", "eyebrow001") + ".mhclo", "Eyebrows"),
    ("eyelashes", "eyelashes01.mhclo", "Eyelashes"),
    ("hair", (spec.get("hair") or "") + ".mhclo", "Hair"),
]:
    if subdir == "hair" and not spec.get("hair"):
        continue
    path = AssetService.find_asset_absolute_path(fname, asset_subdir=subdir)
    if path:
        HumanService.add_mhclo_asset(path, basemesh, asset_type=atype, material_type="GAMEENGINE")
    else:
        print("missing asset", subdir, fname)

armature = basemesh.parent if basemesh.parent and basemesh.parent.type == "ARMATURE" else None
if armature is None:
    armature = next(o for o in bpy.data.objects if o.type == "ARMATURE")

# ── Garment: "clothed in skins" ─────────────────────────────────────────────
# Faces whose vertices are dominated by torso/hip/thigh bones are copied into a
# separate mesh pushed slightly outward. The copy keeps the vertex groups and
# the armature modifier, so it deforms exactly with the body.
GARMENT_BONES = {"pelvis", "spine_01", "spine_02", "spine_03", "thigh_l", "thigh_r", "clavicle_l", "clavicle_r"}


BONES = {b.name for b in armature.data.bones}


def dominant_bone(v, names):
    # Only deform-bone groups count: MPFB also stamps helper/"Mid"/"Left"
    # groups at weight 1.0, which would otherwise win every vertex.
    best, bw = None, 0.0
    for g in v.groups:
        n = names.get(g.group)
        if n in BONES and g.weight > bw:
            best, bw = n, g.weight
    return best


bpy.context.view_layer.objects.active = basemesh
names = {g.index: g.name for g in basemesh.vertex_groups}
gidx = {g.name: g.index for g in basemesh.vertex_groups}
mesh = basemesh.data


def in_group(v, name):
    gi = gidx.get(name)
    return gi is not None and any(g.group == gi and g.weight > 0.5 for g in v.groups)


def group_center_z(name):
    zs = [v.co.z for v in mesh.vertices if in_group(v, name)]
    return sum(zs) / len(zs) if zs else None


# MakeHuman's basemesh carries a fitted, rig-weighted SKIRT helper that hangs
# from the waist to the knee — exactly a tunic's lower half. The upper half is
# the torso skin between the waist and the shoulder joints (arms excluded),
# pushed out a little.
skirt_top = max((v.co.z for v in mesh.vertices if in_group(v, "helper-skirt")), default=0.0)
shoulder = group_center_z("joint-l-shoulder") or skirt_top + 0.4
ARM = {"lowerarm_l", "lowerarm_r", "hand_l", "hand_r", "neck_01", "head"}
keep = []
torso = []
for v in mesh.vertices:
    if in_group(v, "helper-skirt"):
        keep.append(True)
        torso.append(False)
        continue
    body = in_group(v, "body") and not in_group(v, "JointCubes") and not in_group(v, "HelperGeometry")
    t = body and skirt_top - 0.03 <= v.co.z <= shoulder + 0.03 and dominant_bone(v, names) not in ARM
    keep.append(t)
    torso.append(t)
garment = basemesh.copy()
garment.data = basemesh.data.copy()
garment.name = "Garment"
bpy.context.collection.objects.link(garment)
import bmesh
bm = bmesh.new()
bm.from_mesh(garment.data)
bm.verts.ensure_lookup_table()
# Offset BEFORE deleting: indices still match the source mesh then.
bm.normal_update()
for v in bm.verts:
    if torso[v.index]:
        v.co += v.normal * 0.012
drop = [f for f in bm.faces if not all(keep[v.index] for v in f.verts)]
bmesh.ops.delete(bm, geom=drop, context="FACES_ONLY")
bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context="VERTS")
bm.to_mesh(garment.data)
bm.free()
for m in list(garment.modifiers):
    if m.type not in {"ARMATURE"}:
        garment.modifiers.remove(m)
garment.data.shape_keys and garment.shape_key_clear()
gmat = bpy.data.materials.new("Hide")
gmat.use_nodes = True
bsdf = gmat.node_tree.nodes.get("Principled BSDF")
col = spec.get("garment", [0.32, 0.22, 0.13])
bsdf.inputs["Base Color"].default_value = (col[0], col[1], col[2], 1.0)
bsdf.inputs["Roughness"].default_value = 0.8
garment.data.materials.clear()
garment.data.materials.append(gmat)
garment.parent = armature

# ── Animation retarget (KayKit clips → game_engine rig) ─────────────────────
BONE_MAP = {
    "hips": "pelvis", "spine": "spine_01", "chest": "spine_03", "head": "head",
    "upperarm.l": "upperarm_l", "lowerarm.l": "lowerarm_l", "hand.l": "hand_l",
    "upperarm.r": "upperarm_r", "lowerarm.r": "lowerarm_r", "hand.r": "hand_r",
    "upperleg.l": "thigh_l", "lowerleg.l": "calf_l", "foot.l": "foot_l", "toes.l": "ball_l",
    "upperleg.r": "thigh_r", "lowerleg.r": "calf_r", "foot.r": "foot_r", "toes.r": "ball_r",
}


def retarget(src_path, clips):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=src_path)
    imported = [o for o in bpy.data.objects if o not in before]
    src = next(o for o in imported if o.type == "ARMATURE")
    tgt = armature
    # Rest-pose world rotations.
    def rest_world(arm, bone):
        return (arm.matrix_world @ arm.data.bones[bone].matrix_local).to_quaternion()
    src_rest = {s: rest_world(src, s) for s in BONE_MAP if s in src.data.bones}
    tgt_rest = {t: rest_world(tgt, t) for t in BONE_MAP.values() if t in tgt.data.bones}
    def rest_dir(arm, bone):
        b = arm.data.bones[bone]
        return (arm.matrix_world.to_3x3() @ (b.tail_local - b.head_local)).normalized()
    align = {
        s: rest_dir(tgt, t).rotation_difference(rest_dir(src, s))
        for s, t in BONE_MAP.items()
        if s in src.data.bones and t in tgt.data.bones
    }
    # Hip height ratio for root motion (KayKit is chibi-short).
    s_hip = (src.matrix_world @ src.data.bones["hips"].head_local).z
    t_hip = (tgt.matrix_world @ tgt.data.bones["pelvis"].head_local).z
    ratio = t_hip / max(s_hip, 1e-4)
    t_hip_rest = tgt.matrix_world @ tgt.data.bones["pelvis"].head_local
    s_hip_rest = src.matrix_world @ src.data.bones["hips"].head_local
    scene = bpy.context.scene
    made = []
    for clip in clips:
        act = bpy.data.actions.get(clip)
        if act is None:
            print("no clip", clip)
            continue
        src.animation_data_create()
        src.animation_data.action = act
        f0, f1 = [int(round(x)) for x in act.frame_range]
        new = bpy.data.actions.new(clip)
        tgt.animation_data_create()
        tgt.animation_data.action = new
        for pb in tgt.pose.bones:
            pb.rotation_mode = "QUATERNION"
        for f in range(f0, f1 + 1):
            scene.frame_set(f)
            bpy.context.view_layer.update()
            for s, t in BONE_MAP.items():
                if s not in src.pose.bones or t not in tgt.pose.bones:
                    continue
                sp = src.pose.bones[s]
                # World-space delta from the source rest pose, re-applied on
                # the target rest pose.
                s_world = (src.matrix_world @ sp.matrix).to_quaternion()
                delta = s_world @ src_rest[s].inverted()
                # The rigs rest differently (KayKit T-pose, MakeHuman A-pose):
                # first swing the target's rest bone onto the source's rest
                # direction, then apply the source's world delta.
                t_world = delta @ align[s] @ tgt_rest[t]
                tp = tgt.pose.bones[t]
                # Armature-space target rotation; the pose_bone.matrix setter
                # solves the local basis through the parent chain for us.
                r_arm = tgt.matrix_world.to_quaternion().inverted() @ t_world
                m = r_arm.to_matrix().to_4x4()
                m.translation = tp.matrix.translation
                tp.matrix = m
                tp.keyframe_insert("rotation_quaternion", frame=f)
                bpy.context.view_layer.update()
            # Root bob/translation on the pelvis.
            s_now = src.matrix_world @ src.pose.bones["hips"].head
            d = (s_now - s_hip_rest) * ratio
            pel = tgt.pose.bones["pelvis"]
            pel.location = (tgt.matrix_world @ pel.bone.matrix_local).to_3x3().inverted() @ d
            pel.keyframe_insert("location", frame=f)
        made.append(new)
    for o in imported:
        bpy.data.objects.remove(o, do_unlink=True)
    # Push every action onto its own NLA track so the glTF exporter writes all.
    tgt.animation_data.action = None
    for a in made:
        tr = tgt.animation_data.nla_tracks.new()
        tr.name = a.name
        tr.strips.new(a.name, int(a.frame_range[0]), a)
    return made


if args.anim_source:
    retarget(args.anim_source, [c for c in args.clips.split(",") if c])

# ── Export ──────────────────────────────────────────────────────────────────
bpy.ops.object.select_all(action="DESELECT")
for o in bpy.data.objects:
    if o.type in {"MESH", "ARMATURE"}:
        o.select_set(True)
bpy.context.view_layer.objects.active = armature
os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
bpy.ops.export_scene.gltf(
    filepath=args.out,
    export_format="GLB",
    use_selection=True,
    export_apply=True,
    export_animations=bool(args.anim_source),
    export_animation_mode="NLA_TRACKS",
    export_image_format="JPEG",
    export_jpeg_quality=85,
)
print("WROTE", args.out, os.path.getsize(args.out))

# ── Preview render ──────────────────────────────────────────────────────────
if args.preview:
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE_NEXT" if "BLENDER_EEVEE_NEXT" in [e.identifier for e in bpy.types.RenderSettings.bl_rna.properties["engine"].enum_items] else "BLENDER_EEVEE"
    scene.render.resolution_x, scene.render.resolution_y = 768, 1024
    if armature.animation_data and armature.animation_data.nla_tracks:
        solo = os.environ.get("PREVIEW_CLIP", "Running_A")
        for tr in armature.animation_data.nla_tracks:
            tr.mute = tr.name != solo
        scene.frame_set(int(os.environ.get("PREVIEW_FRAME", "6")))
    zs = [(o.matrix_world @ Vector(c)).z for o in bpy.data.objects if o.type == "MESH" for c in o.bound_box]
    h = max(zs) - min(zs)
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    scene.collection.objects.link(cam)
    cam.location = Vector((h * 0.9, -h * 2.3, min(zs) + h * 0.62))
    cam.rotation_euler = (math.radians(86), 0, math.radians(21))
    cam.data.lens = 50
    scene.camera = cam
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 4.0
    sun.rotation_euler = (math.radians(50), math.radians(10), math.radians(35))
    scene.collection.objects.link(sun)
    world = bpy.data.worlds.new("w")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.55, 0.62, 0.72, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.8
    scene.world = world
    scene.render.filepath = args.preview
    bpy.ops.render.render(write_still=True)
    print("PREVIEW", args.preview)
