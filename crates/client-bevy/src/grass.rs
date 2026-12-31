//! Fidelity pass (v0.5.0): dense grass cover that follows the camera.
//!
//! One shared crossed-quad mesh + one material → the whole field renders as
//! a single instanced batch. Tufts sit on a deterministic grid keyed by cell
//! hash, repositioned only when the player crosses into a new cell, so the
//! ground near the camera always reads as vegetated without a world-sized
//! entity count.

use crate::terrain::{road_dist, terrain_height, water_level};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

/// Grid cell edge in world units; tufts per cell.
const CELL: f32 = 16.0;
/// Grass ring radius around the player.
///
/// v0.12 (smooth streaming): 210 → 176 and 6 → 4 tufts per cell. The old
/// field held ~4,400 swaying tufts and re-seated every one of them (an fbm
/// height sample each) whenever the player crossed a 16-unit cell, which is
/// the stutter players felt while running. The ring is now a toroidal grid:
/// a cell crossing only re-seats the one row or column that scrolled in.
const RADIUS: f32 = 176.0;
const TUFTS_PER_CELL: usize = 4;
/// Only tufts this close to the player sway; the rest hold still (the
/// motion is invisible past a few body lengths and each swaying tuft is a
/// transform upload every frame).
const SWAY_RADIUS: f32 = 95.0;

/// Cells per side of the near ring.
fn per_side() -> i64 {
    (RADIUS * 2.0 / CELL) as i64 + 1
}

fn h01(seed: u64) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 33;
    x = x.wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    ((x >> 40) & 0xFFFFFF) as f32 / 16_777_215.0
}

#[derive(Component)]
pub struct GrassTuft(pub usize);

#[derive(Resource)]
pub struct GrassState {
    pub cell: (i64, i64),
    pub act: antediluvia_protocol::Act,
    /// The world cell each ring slot currently shows (None = never seated).
    slot_cell: Vec<Option<(i64, i64)>>,
    /// Tuft entities, `TUFTS_PER_CELL` per slot, slot-major.
    tufts: Vec<Entity>,
}

/// A clump of thin, curved, individually tinted blades (realism pass
/// 2026-09-14). The old tuft was three wide triangles in one saturated green,
/// which read as a carpet of spikes. Real grass is many narrow blades that
/// bend under their own weight, dark and dense at the root, varied in hue,
/// with a few dry straw-coloured tips. `detail` = blades per clump.
fn clump_mesh(blades: usize, segments: usize) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for bi in 0..blades {
        let r = |k: u64| h01(bi as u64 * 7919 + k);
        let ang = r(1) * std::f32::consts::TAU;
        let (c, s) = (ang.cos(), ang.sin());
        // Root offset inside the clump, lean direction, height and width.
        let ox = (r(2) - 0.5) * 5.0;
        let oz = (r(3) - 0.5) * 5.0;
        let lean_ang = r(4) * std::f32::consts::TAU;
        let lean = Vec3::new(lean_ang.cos(), 0.0, lean_ang.sin()) * (0.6 + r(5) * 1.8);
        let h = 6.0 + r(6) * 7.0;
        let w = 0.35 + r(7) * 0.3;
        // Per-blade tint: mostly green, some olive, ~12% dry straw.
        let dry = r(8) < 0.12;
        let root = [0.16, 0.19, 0.08, 1.0];
        let tip = if dry {
            [0.62, 0.55, 0.30, 1.0]
        } else {
            let g = 0.50 + r(9) * 0.2;
            [0.30 + r(10) * 0.14, g, 0.14 + r(11) * 0.06, 1.0]
        };
        let side = Vec3::new(c, 0.0, s);
        let face = Vec3::new(-s, 0.0, c);
        let base = positions.len() as u32;
        for k in 0..=segments {
            let t = k as f32 / segments as f32;
            // Quadratic bend: tips droop outward along `lean`.
            let p = Vec3::new(ox, t * h, oz) + lean * 1.8 * t * t;
            let half = w * (1.0 - t * 0.92);
            let a = p - side * half;
            let b = p + side * half;
            positions.push(a.to_array());
            positions.push(b.to_array());
            // Normal: mostly up (grass is lit like the ground it covers) with
            // a little of the blade face for soft shading variation.
            let n = (Vec3::Y * 0.8 + face * 0.2 + lean.normalize_or_zero() * 0.15 * t).normalize();
            normals.push(n.to_array());
            normals.push(n.to_array());
            let col = [
                root[0] + (tip[0] - root[0]) * t.powf(0.6),
                root[1] + (tip[1] - root[1]) * t.powf(0.6),
                root[2] + (tip[2] - root[2]) * t.powf(0.6),
                1.0,
            ];
            colors.push(col);
            colors.push(col);
            uvs.push([0.0, 1.0 - t]);
            uvs.push([1.0, 1.0 - t]);
            if k < segments {
                let i = base + k as u32 * 2;
                indices.extend_from_slice(&[i, i + 1, i + 3, i, i + 3, i + 2]);
            }
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// Near clump: 14 blades, 3 segments each (visible bend up close).
fn tuft_mesh() -> Mesh {
    clump_mesh(18, 3)
}

/// Far clump: fewer, straighter blades — the silhouette is all that reads.
fn far_tuft_mesh() -> Mesh {
    clump_mesh(8, 1)
}

/// Shared grass material: vertex colours carry the real hue, so the base is
/// white; slightly glossy blades catch the sky IBL.
fn grass_material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgb(1.0, 1.0, 1.0),
        perceptual_roughness: 0.78,
        reflectance: 0.25,
        diffuse_transmission: 0.0,
        cull_mode: None,
        double_sided: true,
        ..default()
    }
}


pub fn init_grass(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mesh = meshes.add(tuft_mesh());
    let mat = materials.add(grass_material());
    let n = per_side() as usize;
    let count = n * n * TUFTS_PER_CELL;
    let mut tufts = Vec::with_capacity(count);
    for i in 0..count {
        tufts.push(
            commands
                .spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(0.0, -10_000.0, 0.0),
                    GrassTuft(i),
                ))
                .id(),
        );
    }
    commands.insert_resource(GrassState {
        cell: (i64::MIN, i64::MIN),
        act: antediluvia_protocol::Act::Eden,
        slot_cell: vec![None; n * n],
        tufts,
    });
}

/// Where tuft `k` of world cell (cx, cz) stands, or None if that spot is a
/// road, water or a deliberate gap. Pure, so it is shared with the tests.
pub fn tuft_placement(act: antediluvia_protocol::Act, cx: i64, cz: i64, k: u64) -> Option<Transform> {
    let seed = (cx as u64)
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add((cz as u64).wrapping_mul(0x85EB_CA6B))
        .wrapping_add(k);
    if h01(seed ^ 3) < 0.22 {
        return None;
    }
    let x = cx as f32 * CELL + h01(seed ^ 1) * CELL;
    let z = cz as f32 * CELL + h01(seed ^ 2) * CELL;
    if road_dist(x, z) <= 34.0 || crate::dungeon::inside() {
        return None;
    }
    let y = terrain_height(act, x, z);
    if water_level(act).map(|w| y < w + 1.0).unwrap_or(false) {
        return None;
    }
    let scale = 0.7 + h01(seed ^ 4) * 0.9;
    Some(
        Transform::from_xyz(x, y - 0.2, z)
            .with_rotation(Quat::from_rotation_y(h01(seed ^ 5) * std::f32::consts::TAU))
            .with_scale(Vec3::new(scale, scale * (0.8 + h01(seed ^ 6) * 0.6), scale)),
    )
}

/// Ring slot that shows world cell (cx, cz): the ring wraps around, so a
/// cell keeps its slot for as long as it stays in range.
fn slot_of(cx: i64, cz: i64) -> usize {
    let n = per_side();
    (cz.rem_euclid(n) * n + cx.rem_euclid(n)) as usize
}

/// Re-seat only the ring slots whose world cell changed since last frame.
pub fn update_grass(
    session: Res<crate::Session>,
    q_player: Query<&Transform, (With<crate::PlayerTag>, Without<GrassTuft>)>,
    mut state: ResMut<GrassState>,
    mut tufts: Query<&mut Transform, (With<GrassTuft>, Without<crate::PlayerTag>)>,
    mut was_indoors: Local<bool>,
) {
    let Ok(pt) = q_player.get_single() else { return };
    let act = session.act;
    let cell = (
        (pt.translation.x / CELL).floor() as i64,
        (pt.translation.z / CELL).floor() as i64,
    );
    // Nothing grows indoors; coming or going replants the whole ring.
    let indoors = crate::dungeon::inside();
    if cell == state.cell && act == state.act && indoors == *was_indoors {
        return;
    }
    if act != state.act || indoors != *was_indoors {
        *was_indoors = indoors;
        state.slot_cell.iter_mut().for_each(|s| *s = None);
    }
    state.cell = cell;
    state.act = act;
    let n = per_side();
    let half = n / 2;
    let state = &mut *state;
    for dz in 0..n {
        for dx in 0..n {
            let (cx, cz) = (cell.0 - half + dx, cell.1 - half + dz);
            let slot = slot_of(cx, cz);
            if state.slot_cell[slot] == Some((cx, cz)) {
                continue;
            }
            state.slot_cell[slot] = Some((cx, cz));
            for k in 0..TUFTS_PER_CELL {
                let Ok(mut t) = tufts.get_mut(state.tufts[slot * TUFTS_PER_CELL + k]) else { continue };
                *t = tuft_placement(act, cx, cz, k as u64)
                    .unwrap_or_else(|| Transform::from_xyz(0.0, -10_000.0, 0.0));
            }
        }
    }
}

/// Wind: sway the tufts near the player with a travelling sine wave, so the
/// meadow ripples instead of standing rigid. Far tufts keep their seated pose.
pub fn sway_grass(
    time: Res<Time>,
    q_player: Query<&Transform, (With<crate::PlayerTag>, Without<GrassTuft>)>,
    mut tufts: Query<(&GrassTuft, &mut Transform), Without<crate::PlayerTag>>,
) {
    let Ok(pt) = q_player.get_single() else { return };
    let me = pt.translation;
    let t = time.elapsed_secs();
    for (tuft, mut tf) in &mut tufts {
        if tf.translation.y < -1000.0 {
            continue; // hidden tuft
        }
        let (dx, dz) = (tf.translation.x - me.x, tf.translation.z - me.z);
        if dx * dx + dz * dz > SWAY_RADIUS * SWAY_RADIUS {
            continue;
        }
        let phase = (tf.translation.x + tf.translation.z) * 0.05;
        // Two octaves: a slow roll plus a faster shimmer.
        let sway = (t * 1.3 + phase).sin() * 0.14 + (t * 3.1 + phase * 1.7).sin() * 0.05;
        let yaw = h01(tuft.0 as u64 ^ 0x5EED) * std::f32::consts::TAU;
        tf.rotation = Quat::from_rotation_y(yaw)
            * Quat::from_rotation_x(sway)
            * Quat::from_rotation_z(sway * 0.6);
    }
}

// ─── Far grass ───────────────────────────────────────────────────────────────
//
// The swaying tuft field above only reaches RADIUS (~3 character heights), so
// the meadow visibly ended just past the player. Beyond it, grass comes from
// static merged meshes: one per FAR_CHUNK square, sparser, no per-tuft
// entities or sway (invisible at range). A chunk's mesh depends only on its
// coordinates and act, so it is built once and reused as the player moves.

const FAR_CHUNK: f32 = 120.0;
/// v0.12: 14 → 18 (≈40% fewer far tufts) and radius 1000 → 820. Far grass
/// was ~500k vertices on screen; at range the fog and the ground texture
/// carry the meadow, so the saving costs almost nothing visible.
const FAR_CELL: f32 = 18.0;
const FAR_RADIUS: f32 = 820.0;
/// Chunk meshes built per frame. Crossing a chunk edge used to build a whole
/// new row (~15 chunks, ~1,000 height samples) in one frame, the visible
/// hitch on the move; now they stream in nearest-first over a few frames.
const FAR_BUILDS_PER_FRAME: usize = 2;

#[derive(Resource, Default)]
pub struct FarGrass {
    centre: Option<(i64, i64, antediluvia_protocol::Act)>,
    spawned: std::collections::HashMap<(i64, i64), Entity>,
    cache: std::collections::HashMap<(antediluvia_protocol::Act, i64, i64), Handle<Mesh>>,
    /// Chunks in range that still need a mesh, nearest first.
    pending: std::collections::VecDeque<(i64, i64)>,
    material: Option<Handle<StandardMaterial>>,
}

#[derive(Component)]
pub struct FarGrassChunk;

/// The far clump's geometry, built once (it never changes).
fn far_template() -> &'static (Vec<[f32; 3]>, Vec<[f32; 4]>, Vec<u32>) {
    static T: std::sync::OnceLock<(Vec<[f32; 3]>, Vec<[f32; 4]>, Vec<u32>)> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let tuft = far_tuft_mesh();
        let tp = tuft
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|a| a.as_float3())
            .map(|v| v.to_vec())
            .unwrap_or_default();
        let tc = match tuft.attribute(Mesh::ATTRIBUTE_COLOR) {
            Some(bevy::render::mesh::VertexAttributeValues::Float32x4(v)) => v.clone(),
            _ => Vec::new(),
        };
        let ti: Vec<u32> = match tuft.indices() {
            Some(Indices::U32(v)) => v.clone(),
            Some(Indices::U16(v)) => v.iter().map(|&i| i as u32).collect(),
            None => Vec::new(),
        };
        (tp, tc, ti)
    })
}

/// Bake every tuft of one chunk into a single mesh, in chunk-local space.
/// Placement rules (roads, water, gaps) match `update_grass`.
pub fn far_chunk_mesh(act: antediluvia_protocol::Act, cx: i64, cz: i64) -> Option<Mesh> {
    let (tp, tc, ti) = far_template();
    if tp.is_empty() || tc.len() != tp.len() {
        return None;
    }
    let origin = Vec3::new(cx as f32 * FAR_CHUNK, 0.0, cz as f32 * FAR_CHUNK);
    let cells = (FAR_CHUNK / FAR_CELL).ceil() as i64;
    let (mut pos, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for gz in 0..cells {
        for gx in 0..cells {
            let seed = ((cx * cells + gx) as u64)
                .wrapping_mul(0x9E37_79B9)
                .wrapping_add(((cz * cells + gz) as u64).wrapping_mul(0x85EB_CA6B))
                ^ 0xFA12;
            if h01(seed ^ 3) < 0.18 {
                continue;
            }
            let lx = (gx as f32 + h01(seed ^ 1)) * FAR_CELL;
            let lz = (gz as f32 + h01(seed ^ 2)) * FAR_CELL;
            if lx >= FAR_CHUNK || lz >= FAR_CHUNK {
                continue; // the last partial cell would overlap the next chunk
            }
            let (x, z) = (origin.x + lx, origin.z + lz);
            if road_dist(x, z) <= 34.0 {
                continue;
            }
            let y = terrain_height(act, x, z);
            if water_level(act).map(|w| y < w + 1.0).unwrap_or(false) {
                continue;
            }
            // Slightly larger than near tufts so the sparser field still reads.
            let s = 1.1 + h01(seed ^ 4) * 0.9;
            let xf = Transform::from_translation(Vec3::new(lx, y - 0.2, lz))
                .with_rotation(Quat::from_rotation_y(h01(seed ^ 5) * std::f32::consts::TAU))
                .with_scale(Vec3::new(s, s * (0.8 + h01(seed ^ 6) * 0.6), s));
            let base = pos.len() as u32;
            pos.extend(tp.iter().map(|p| xf.transform_point(Vec3::from(*p)).to_array()));
            col.extend(tc.iter().copied());
            idx.extend(ti.iter().map(|i| base + i));
        }
    }
    if pos.is_empty() {
        return None;
    }
    let normals = vec![[0.0, 1.0, 0.0]; pos.len()];
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_indices(Indices::U32(idx));
    Some(mesh)
}

/// The chunks within reach of `pc`, nearest first.
fn chunks_in_reach(pc: (i64, i64)) -> Vec<(i64, i64)> {
    let reach = (FAR_RADIUS / FAR_CHUNK).ceil() as i64;
    let mut out = Vec::new();
    for dz in -reach..=reach {
        for dx in -reach..=reach {
            if ((dx * dx + dz * dz) as f32).sqrt() * FAR_CHUNK <= FAR_RADIUS + FAR_CHUNK * 0.5 {
                out.push((dx * dx + dz * dz, (pc.0 + dx, pc.1 + dz)));
            }
        }
    }
    out.sort_by_key(|(d, _)| *d);
    out.into_iter().map(|(_, c)| c).collect()
}

pub fn update_far_grass(
    mut commands: Commands,
    session: Res<crate::Session>,
    q_player: Query<&Transform, (With<crate::PlayerTag>, Without<GrassTuft>)>,
    mut far: ResMut<FarGrass>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Ok(pt) = q_player.get_single() else { return };
    let act = session.act;
    let pc = ((pt.translation.x / FAR_CHUNK).floor() as i64, (pt.translation.z / FAR_CHUNK).floor() as i64);
    let far = &mut *far;
    if crate::dungeon::inside() {
        for (_, e) in far.spawned.drain() {
            commands.entity(e).despawn();
        }
        far.centre = None;
        return;
    }
    if far.centre != Some((pc.0, pc.1, act)) {
        let act_changed = far.centre.map_or(true, |c| c.2 != act);
        far.centre = Some((pc.0, pc.1, act));
        let want_list = chunks_in_reach(pc);
        let want: std::collections::HashSet<(i64, i64)> = want_list.iter().copied().collect();
        let stale: Vec<(i64, i64)> = far
            .spawned
            .keys()
            .filter(|k| act_changed || !want.contains(k))
            .copied()
            .collect();
        for k in stale {
            if let Some(e) = far.spawned.remove(&k) {
                commands.entity(e).despawn();
            }
        }
        // Bound the cache: keep only this act's chunks a little past reach,
        // so a long run across the map doesn't hold every chunk ever seen.
        let keep = (FAR_RADIUS / FAR_CHUNK).ceil() as i64 + 4;
        far.cache.retain(|(a, cx, cz), _| {
            *a == act && (cx - pc.0).abs() <= keep && (cz - pc.1).abs() <= keep
        });
        let spawned = &far.spawned;
        far.pending = want_list.into_iter().filter(|c| !spawned.contains_key(c)).collect();
    }
    if far.pending.is_empty() {
        return;
    }
    let mat = far.material.get_or_insert_with(|| materials.add(grass_material())).clone();
    let mut built = 0;
    while let Some((cx, cz)) = far.pending.pop_front() {
        if far.spawned.contains_key(&(cx, cz)) {
            continue;
        }
        let handle = match far.cache.get(&(act, cx, cz)) {
            Some(h) => h.clone(),
            None => {
                if built >= FAR_BUILDS_PER_FRAME {
                    far.pending.push_front((cx, cz));
                    break;
                }
                built += 1;
                let Some(m) = far_chunk_mesh(act, cx, cz) else { continue };
                let h = meshes.add(m);
                far.cache.insert((act, cx, cz), h.clone());
                h
            }
        };
        let e = commands
            .spawn((
                Mesh3d(handle),
                MeshMaterial3d(mat.clone()),
                Transform::from_xyz(cx as f32 * FAR_CHUNK, 0.0, cz as f32 * FAR_CHUNK),
                FarGrassChunk,
            ))
            .id();
        far.spawned.insert((cx, cz), e);
    }
}

#[cfg(test)]
mod far_tests {
    use super::*;

    #[test]
    fn far_chunks_are_deterministic_and_nonempty_on_open_ground() {
        let act = antediluvia_protocol::Act::Eden;
        let mut any = 0;
        for (cx, cz) in [(3, 3), (-4, 2), (5, -6), (8, 8)] {
            let a = far_chunk_mesh(act, cx, cz);
            let b = far_chunk_mesh(act, cx, cz);
            assert_eq!(a.is_some(), b.is_some());
            if let (Some(a), Some(b)) = (a, b) {
                assert_eq!(a.count_vertices(), b.count_vertices());
                any += 1;
            }
        }
        assert!(any > 0, "no grass anywhere in open Eden meadow");
    }

    #[test]
    fn near_ring_slots_are_unique_over_the_window() {
        let n = per_side();
        for (ox, oz) in [(0i64, 0i64), (-37, 12), (400, -900)] {
            let mut seen = std::collections::HashSet::new();
            for dz in 0..n {
                for dx in 0..n {
                    assert!(seen.insert(slot_of(ox + dx, oz + dz)), "slot collision");
                }
            }
            assert_eq!(seen.len() as i64, n * n);
        }
    }

    #[test]
    fn far_chunks_stream_nearest_first() {
        let list = chunks_in_reach((0, 0));
        assert_eq!(list[0], (0, 0));
        let d = |c: &(i64, i64)| c.0 * c.0 + c.1 * c.1;
        assert!(list.windows(2).all(|w| d(&w[0]) <= d(&w[1])));
    }
}
