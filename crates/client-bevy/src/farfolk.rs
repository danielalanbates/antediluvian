// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! The far crowd: people beyond the rig budget. Each is one small mesh that
//! keeps the player's skin, hair and outfit and walks by changing between
//! three modelled poses, so a thousand of them stay cheap and still read as
//! a crowd of people.

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::utils::HashMap;

use antediluvia_protocol::Look;

use crate::look::{Rgb, DYE, HAIR_COLOR, SKIN};

/// Colours are rounded to these, so the crowd shares a few hundred meshes.
const SKINS: [usize; 6] = [1, 5, 8, 11, 14, 31];
const HAIRS: [usize; 6] = [0, 3, 5, 11, 15, 19];
const OUTFITS: usize = 4;
/// The bodies are modelled 53 units tall; the rigs stand 69.
pub const SCALE: f32 = 1.3;
/// Ground covered by one full stride, in world units.
const STRIDE: f32 = 58.0;

/// Which of the shared bodies a player gets.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Kind {
    skin: u8,
    hair: u8,
    outfit: u8,
}

fn nearest(from: Rgb, table: &[(&str, Rgb)], picks: &[usize]) -> u8 {
    let d = |i: usize| {
        let c = table[i % table.len()].1;
        (0..3).map(|k| (c[k] - from[k]).powi(2)).sum::<f32>()
    };
    (0..picks.len()).min_by(|a, b| d(picks[*a]).total_cmp(&d(picks[*b]))).unwrap_or(0) as u8
}

pub fn kind_of(look: Look, outfit: u32) -> Kind {
    Kind {
        skin: nearest(SKIN[look.skin as usize % SKIN.len()].1, &SKIN, &SKINS),
        hair: nearest(HAIR_COLOR[look.hair_color as usize % HAIR_COLOR.len()].1, &HAIR_COLOR, &HAIRS),
        outfit: (outfit as usize % OUTFITS) as u8,
    }
}

/// On the model entity of a far player.
#[derive(Component)]
pub struct FarBody {
    kind: Kind,
    /// Pose on show; 255 before the first.
    pose: u8,
    /// Distance walked, in strides.
    gait: f32,
    last: Option<Vec3>,
    lift: f32,
}

impl FarBody {
    pub fn new(kind: Kind, id: u64) -> Self {
        // Nobody marches in step.
        FarBody { kind, pose: 255, gait: (id % 17) as f32 / 17.0, last: None, lift: 0.0 }
    }
}

/// 0 standing, 1 and 2 the two halves of a stride.
fn pose_at(gait: f32) -> u8 {
    match (gait.rem_euclid(1.0) * 4.0) as u8 {
        0 => 1,
        2 => 2,
        _ => 0,
    }
}

/// One white material; every colour is in the meshes.
#[derive(Default)]
pub struct Shared {
    mat: Option<Handle<StandardMaterial>>,
    meshes: HashMap<(Kind, u8), Handle<Mesh>>,
}

pub fn walk_far(
    mut commands: Commands,
    time: Res<Time>,
    mut shared: Local<Shared>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    roots: Query<&Transform, (With<crate::ServerEnt>, Without<FarBody>)>,
    mut bodies: Query<(Entity, &Parent, &mut FarBody, &mut Transform)>,
) {
    let dt = time.delta_secs().max(1e-4);
    for (ent, parent, mut b, mut t) in &mut bodies {
        let Ok(root) = roots.get(parent.get()) else { continue };
        let at = root.translation;
        let step = b.last.map_or(0.0, |l| (at - l).xz().length());
        b.last = Some(at);
        // A jump across the map is not a stride.
        let walking = step / dt > 12.0 && step < 120.0;
        if walking {
            b.gait += step / STRIDE;
        }
        let pose = if walking { pose_at(b.gait) } else { 0 };
        let lift = if walking && pose == 0 { 1.6 } else { 0.0 };
        if lift != b.lift {
            b.lift = lift;
            t.translation.y = lift;
        }
        if pose != b.pose {
            let key = (b.kind, pose);
            let first = b.pose == 255;
            b.pose = pose;
            let mesh = shared.meshes.entry(key).or_insert_with(|| meshes.add(body(key.0, pose))).clone();
            let Some(mut e) = commands.get_entity(ent) else { continue };
            e.try_insert(Mesh3d(mesh));
            if first {
                let mat = shared.mat.get_or_insert_with(|| {
                    materials.add(StandardMaterial { perceptual_roughness: 0.85, reflectance: 0.25, ..default() })
                });
                e.try_insert(MeshMaterial3d(mat.clone()));
            }
        }
    }
}

#[derive(Default)]
struct Clay {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Clay {
    /// Part of an ellipsoid from polar angle `from` to `to` (0 the top, 1 the
    /// bottom), `sides` around.
    fn egg(&mut self, c: Vec3, r: Vec3, from: f32, to: f32, rows: u32, sides: u32, rgb: Rgb) {
        let col = lin(rgb);
        let base = self.pos.len() as u32;
        for i in 0..=rows {
            let th = (from + (to - from) * i as f32 / rows as f32) * std::f32::consts::PI;
            for j in 0..=sides {
                let ph = j as f32 / sides as f32 * std::f32::consts::TAU;
                let n = Vec3::new(th.sin() * ph.cos(), th.cos(), th.sin() * ph.sin());
                self.pos.push((c + n * r).to_array());
                self.nor.push((n / r).normalize_or(Vec3::Y).to_array());
                self.col.push(col);
            }
        }
        self.sew(base, rows, sides);
    }

    /// A tapering limb from `a` to `b`.
    fn limb(&mut self, a: Vec3, b: Vec3, ra: Vec2, rb: Vec2, sides: u32, rgb: Rgb) {
        let col = lin(rgb);
        let base = self.pos.len() as u32;
        for (p, r) in [(a, ra), (b, rb)] {
            for j in 0..=sides {
                let ph = j as f32 / sides as f32 * std::f32::consts::TAU;
                let n = Vec3::new(ph.cos(), 0.0, ph.sin());
                self.pos.push((p + n * Vec3::new(r.x, 0.0, r.y)).to_array());
                self.nor.push(n.to_array());
                self.col.push(col);
            }
        }
        self.sew(base, 1, sides);
    }

    fn sew(&mut self, base: u32, rows: u32, sides: u32) {
        for i in 0..rows {
            for j in 0..sides {
                let a = base + i * (sides + 1) + j;
                let b = a + sides + 1;
                self.idx.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

fn lin(c: Rgb) -> [f32; 4] {
    let l = Color::srgb(c[0], c[1], c[2]).to_linear();
    [l.red, l.green, l.blue, 1.0]
}

fn shade(c: Rgb, k: f32) -> Rgb {
    c.map(|v| (v * k).min(1.0))
}

/// Feet on the ground, facing +X, rig-high once scaled by `SCALE`.
fn clay(k: Kind, pose: u8) -> Clay {
    let mut m = Clay::default();
    let skin = SKIN[SKINS[k.skin as usize]].1;
    let hair = HAIR_COLOR[HAIRS[k.hair as usize] % HAIR_COLOR.len()].1;
    // Cloth and cut follow from the other choices, so equals share a mesh.
    let mix = k.skin as usize * 7 + k.hair as usize * 3 + k.outfit as usize * 5;
    let dye = DYE[1 + (mix * 11) % (DYE.len() - 1)].1;
    let (cloth, trim) = match k.outfit {
        0 => ([0.60, 0.62, 0.66], dye),
        1 => ([0.46, 0.33, 0.22], shade(dye, 0.9)),
        2 => ([0.34, 0.26, 0.20], dye),
        _ => (dye, shade(dye, 0.6)),
    };
    let dark = shade(cloth, 0.55);
    let s = match pose {
        1 => 1.0,
        2 => -1.0,
        _ => 0.0,
    };
    let v = Vec3::new;
    for side in [-1.0f32, 1.0] {
        let fwd = s * side * 6.5;
        if k.outfit != 3 || pose != 0 {
            let foot = v(fwd, 1.5 + (-fwd).max(0.0) * 0.35, side * 4.4);
            m.limb(v(0.0, 15.0, side * 4.0), foot, Vec2::splat(4.0), Vec2::splat(3.3), 6, dark);
            m.egg(foot + v(1.4, 0.4, 0.0), v(4.6, 2.4, 3.2), 0.0, 1.0, 3, 6, shade(trim, 0.45));
        }
        let hand = v(-fwd * 0.9 + 1.5, 14.5, side * 12.6);
        m.limb(v(0.0, 25.5, side * 7.6), hand, Vec2::splat(3.5), Vec2::splat(2.7), 6, if k.outfit == 0 { trim } else { cloth });
        m.egg(hand, Vec3::splat(3.1), 0.0, 1.0, 3, 6, skin);
        // Pauldrons for plate, fur for hide.
        if k.outfit < 2 {
            m.egg(v(0.0, 26.0, side * 8.2), v(4.6, 3.6, 4.6), 0.0, 0.62, 3, 7, if k.outfit == 0 { cloth } else { trim });
        }
    }
    let hem = if k.outfit == 3 { (2.5, Vec2::new(10.2, 11.2)) } else { (12.0, Vec2::new(6.6, 8.0)) };
    m.limb(v(0.0, 28.0, 0.0), v(0.0, 17.0, 0.0), Vec2::new(5.6, 7.4), Vec2::new(6.2, 7.6), 8, cloth);
    m.limb(v(0.0, 17.0, 0.0), v(0.0, hem.0, 0.0), Vec2::new(6.5, 7.9), hem.1, 8, if k.outfit == 3 { cloth } else { trim });
    m.egg(v(0.0, 28.0, 0.0), v(5.6, 2.6, 7.4), 0.0, 0.5, 2, 8, trim);

    let head = v(0.6, 40.5, 0.0);
    m.egg(head, v(12.2, 12.0, 12.6), 0.0, 1.0, 6, 10, skin);
    for side in [-1.0f32, 1.0] {
        m.egg(head + v(11.2, -0.6, side * 4.6), v(1.2, 2.1, 1.3), 0.0, 1.0, 3, 5, [0.09, 0.07, 0.07]);
    }
    let cap = head + v(-1.3, 1.4, 0.0);
    match (mix / 2) % 6 {
        // Close-cropped.
        0 => m.egg(cap, v(12.7, 12.4, 13.2), 0.0, 0.42, 3, 10, hair),
        // To the shoulders.
        1 => {
            m.egg(cap, v(13.0, 13.0, 13.6), 0.0, 0.45, 3, 10, hair);
            m.egg(head + v(-6.0, -4.5, 0.0), v(8.6, 13.6, 12.6), 0.1, 1.0, 4, 8, hair);
        }
        // A knot on top.
        2 => {
            m.egg(cap, v(12.7, 12.6, 13.2), 0.0, 0.45, 3, 10, hair);
            m.egg(head + v(-3.5, 14.0, 0.0), Vec3::splat(4.8), 0.0, 1.0, 4, 7, shade(hair, 0.85));
        }
        // A hood.
        3 => {
            m.egg(head + v(-2.4, 0.6, 0.0), v(13.4, 14.2, 14.2), 0.0, 0.5, 3, 10, trim);
            m.egg(head + v(-5.6, -3.4, 0.0), v(9.6, 12.0, 13.2), 0.1, 1.0, 4, 8, trim);
        }
        // Buns.
        4 => {
            m.egg(cap, v(12.8, 12.6, 13.3), 0.0, 0.46, 3, 10, hair);
            for side in [-1.0f32, 1.0] {
                m.egg(head + v(-2.0, 6.5, side * 12.5), Vec3::splat(4.6), 0.0, 1.0, 4, 6, hair);
            }
        }
        // Swept back, with a headband.
        _ => {
            m.egg(cap + v(-1.0, 0.8, 0.0), v(13.4, 13.4, 13.4), 0.0, 0.44, 3, 10, hair);
            m.limb(head + v(-0.4, 5.6, 0.0), head + v(-0.4, 2.8, 0.0), Vec2::new(12.0, 12.4), Vec2::new(12.7, 13.1), 10, trim);
        }
    }
    m
}

fn body(k: Kind, pose: u8) -> Mesh {
    clay(k, pose).mesh()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> impl Iterator<Item = Kind> {
        (0..6u8).flat_map(|skin| (0..6u8).flat_map(move |hair| (0..4u8).map(move |outfit| Kind { skin, hair, outfit })))
    }

    #[test]
    fn every_far_body_stands_on_the_ground_at_rig_height_and_is_light() {
        for k in all() {
            for pose in 0..3 {
                let m = clay(k, pose);
                let ys = m.pos.iter().map(|p| p[1]);
                let (lo, hi) = (ys.clone().fold(f32::MAX, f32::min), ys.fold(f32::MIN, f32::max));
                assert!((-1.5..3.0).contains(&lo), "{k:?} {pose}: feet at {lo}");
                assert!((50.0..62.0).contains(&hi), "{k:?} {pose}: top at {hi}");
                assert!(m.idx.len() / 3 < 760, "{k:?} {pose}: {} triangles", m.idx.len() / 3);
                assert!(m.idx.iter().all(|i| (*i as usize) < m.pos.len()));
            }
        }
    }

    #[test]
    fn faces_point_outward() {
        let mut m = Clay::default();
        m.egg(Vec3::ZERO, Vec3::splat(3.0), 0.0, 1.0, 6, 10, [1.0; 3]);
        m.limb(Vec3::Y * 9.0, Vec3::Y * 5.0, Vec2::splat(2.0), Vec2::splat(2.0), 6, [1.0; 3]);
        let p = |i: u32| Vec3::from(m.pos[i as usize]);
        for t in m.idx.chunks(3) {
            let n = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]));
            if n.length() > 1e-3 {
                let want: Vec3 = t.iter().map(|i| Vec3::from(m.nor[*i as usize])).sum();
                assert!(n.dot(want) > 0.0, "inside out");
            }
        }
    }

    #[test]
    fn a_far_player_keeps_their_colours() {
        let k = |skin, hair_color, o| kind_of(Look { skin, hair_color, ..Look::default() }, o);
        assert_ne!(k(0, 0, 0), k(15, 0, 0), "pale and dark skin differ");
        assert_ne!(k(0, 0, 0), k(0, 0, 1), "outfits differ");
        assert_eq!(k(14, 0, 2).skin, k(15, 0, 2).skin, "near tones share a body");
        for s in 0..=255u8 {
            let _ = k(s, s, s as u32);
        }
    }

    #[test]
    fn a_stride_uses_both_legs() {
        let seen: Vec<u8> = (0..8).map(|i| pose_at(i as f32 / 8.0)).collect();
        assert_eq!(seen, [1, 1, 0, 0, 2, 2, 0, 0]);
    }
}
