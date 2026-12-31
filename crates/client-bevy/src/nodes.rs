// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! What gathering spots look like: ore seams, herbs, fibre plants and
//! fishing springs, built in code like the props, one shape per plant and
//! one metal per land. `spawn_visual` drops a [`NodePending`] and `build`
//! gives it a mesh, shared by every node of the same kind and variant.

use std::collections::HashMap;
use std::f32::consts::TAU;

use antediluvia_protocol::Act;
use antediluvia_sim::crafts;
use bevy::prelude::*;

use crate::propgen::{rng, Builder, Rgba};

/// Shapes per kind of node.
pub const VARIANTS: u64 = 3;

/// A node waiting for its mesh.
#[derive(Component)]
pub struct NodePending {
    pub tag: String,
    pub variant: u64,
}

#[derive(Resource, Default)]
pub struct NodeCache {
    meshes: HashMap<(String, u64), Handle<Mesh>>,
    material: Option<Handle<StandardMaterial>>,
}

/// The item a node tag yields, if it is one of ours ("tree" and "rock" are
/// drawn as scenery).
pub fn yields(tag: &str) -> Option<&'static crafts::Item> {
    let id = tag.strip_prefix("ore_").or_else(|| tag.strip_prefix("herb_"))?;
    crafts::item(id)
}

/// Common ores found in every land are plain tags, not catalogue items.
fn is_ore(tag: &str) -> bool {
    tag.starts_with("ore_")
}

pub fn is_node(tag: &str) -> bool {
    tag == "pool_spring" || is_ore(tag) || yields(tag).is_some()
}

/// Name shown over a node close by.
pub fn label(tag: &str) -> String {
    if let Some(o) = tag.strip_prefix("ore_") {
        let o = o.trim_start_matches("mithril_like_");
        return crate::win::pretty(o.trim_end_matches("_ore").trim_end_matches("_scraps").trim_end_matches("_fragments").trim_end_matches("_deposits")) + " Seam";
    }
    match yields(tag) {
        Some(i) => crate::win::pretty(i.id),
        None => "Fishing Spring".into(),
    }
}

/// Minimap dot colour of a node.
pub fn dot(tag: &str) -> Option<[f32; 3]> {
    if is_ore(tag) {
        return Some([0.95, 0.62, 0.30]);
    }
    Some(match yields(tag) {
        Some(i) if i.kind == "fibre" => [0.86, 0.90, 0.66],
        Some(_) => [0.45, 0.95, 0.55],
        None if tag == "pool_spring" => [0.40, 0.75, 1.0],
        None => return None,
    })
}

/// What glints in the rock.
fn metal(ore: &str, act: Act) -> Rgba {
    match ore {
        "abyssal_coal" => return [0.05, 0.05, 0.08, 1.0],
        "blood_iron" => return [0.62, 0.08, 0.08, 1.0],
        "celestial_copper" => return [0.30, 0.80, 0.66, 1.0],
        "luminous_quartz" => return [0.94, 0.90, 1.0, 1.0],
        "mithril_like_edenium" => return [0.68, 0.86, 0.94, 1.0],
        "nephilim_bone_fragments" => return [0.90, 0.84, 0.68, 1.0],
        "orichalcum_ore" => return [0.96, 0.66, 0.26, 1.0],
        "petrified_wood" => return [0.60, 0.38, 0.20, 1.0],
        "sulfur_deposits" => return [0.96, 0.88, 0.22, 1.0],
        "watcher_steel_scraps" => return [0.46, 0.56, 0.72, 1.0],
        _ => {}
    }
    match act {
        Act::Eden => [0.86, 0.42, 0.18, 1.0],
        Act::Hermon => [0.62, 0.72, 0.86, 1.0],
        Act::Nephilim => [0.78, 0.20, 0.14, 1.0],
        Act::Enoch => [0.92, 0.50, 0.10, 1.0],
        Act::Flood => [0.60, 0.92, 0.96, 1.0],
    }
}

fn rock(act: Act) -> Rgba {
    match act {
        Act::Eden => [0.36, 0.31, 0.27, 1.0],
        Act::Hermon => [0.34, 0.37, 0.42, 1.0],
        Act::Nephilim => [0.38, 0.25, 0.20, 1.0],
        Act::Enoch => [0.20, 0.19, 0.21, 1.0],
        Act::Flood => [0.24, 0.31, 0.33, 1.0],
    }
}

/// Colour of a plant's flower or leaf, per land and picture.
fn bloom(act: Act, icon: &str) -> Rgba {
    let c = match (act, icon) {
        (Act::Eden, "herb1") => [0.52, 0.42, 0.95],
        (Act::Eden, "herb2") => [0.98, 0.62, 0.80],
        (Act::Eden, _) => [1.0, 0.78, 0.18],
        (Act::Hermon, "herb1") => [0.72, 0.95, 1.0],
        (Act::Hermon, "herb2") => [0.40, 0.72, 0.36],
        (Act::Hermon, _) => [0.72, 0.36, 0.88],
        (Act::Nephilim, "herb1") => [0.92, 0.24, 0.20],
        (Act::Nephilim, "herb2") => [0.80, 0.84, 0.44],
        (Act::Nephilim, _) => [0.96, 0.60, 0.30],
        (Act::Enoch, "herb1") => [0.62, 0.56, 0.86],
        (Act::Enoch, "herb2") => [0.98, 0.30, 0.16],
        (Act::Enoch, _) => [0.94, 0.72, 0.26],
        (Act::Flood, "herb1") => [0.92, 0.96, 1.0],
        (Act::Flood, "herb2") => [0.36, 0.52, 1.0],
        (Act::Flood, _) => [0.16, 0.42, 0.34],
    };
    [c[0], c[1], c[2], 1.0]
}

const LEAF: Rgba = [0.24, 0.50, 0.20, 1.0];

/// A stem of `h` from `at`, bent by `lean`; returns its top.
fn stem(b: &mut Builder, at: Vec3, h: f32, r: f32, lean: Vec3, seed: u64, c: Rgba) -> Vec3 {
    b.prism(at, 5, r, r * 0.6, h, 0.0, lean, 0.1, seed, c);
    at + lean + Vec3::Y * h
}

pub fn mesh(tag: &str, variant: u64) -> Mesh {
    let mut b = Builder::default();
    let s = crate::creaturegen::species_seed(tag) ^ variant.wrapping_mul(0x9E37_79B9);
    if let Some(ore) = tag.strip_prefix("ore_") {
        {
            let act = yields(tag).and_then(|i| i.act).unwrap_or(Act::Hermon);
            // An outcrop of leaning slabs with veins and nuggets of metal.
            for k in 0..5u64 {
                let a = TAU * k as f32 / 5.0 + rng(s, k + 1, -0.4, 0.4);
                let d = if k == 0 { 0.0 } else { rng(s, k + 9, 9.0, 16.0) };
                let at = Vec3::new(a.cos() * d, -8.0, a.sin() * d);
                let h = if k == 0 { rng(s, 30, 38.0, 48.0) } else { rng(s, k + 17, 18.0, 32.0) };
                let r = rng(s, k + 25, 9.0, 13.0);
                let lean = Vec3::new(a.cos(), 0.0, a.sin()) * rng(s, k + 33, 1.0, 7.0);
                b.prism(at, 6, r, r * 0.55, h, a, lean, 0.18, s ^ k, rock(act));
                for v in 0..3u64 {
                    let t = rng(s, k * 7 + v + 41, 0.45, 0.9);
                    let va = a + rng(s, k * 5 + v + 61, -1.3, 1.3);
                    let rr = r * (1.0 - 0.42 * t);
                    let p = at + lean * t + Vec3::new(va.cos() * rr, h * t, va.sin() * rr);
                    b.blob(p, Vec3::new(3.6, 4.6, 3.6) * rng(s, v + k + 71, 0.7, 1.25), 3, 5, 0.25, s ^ (k * 31 + v), metal(ore, act));
                }
            }
        }
        return done(b);
    }
    match yields(tag) {
        Some(i) if i.kind == "fibre" => {
            // A stand of tall stalks with pale heads.
            let act = i.act.unwrap_or(Act::Eden);
            let head = match act {
                Act::Eden => [0.55, 0.66, 0.98, 1.0],
                Act::Hermon => [0.60, 0.78, 0.42, 1.0],
                Act::Nephilim => [0.98, 0.96, 0.90, 1.0],
                Act::Enoch => [0.80, 0.76, 0.86, 1.0],
                Act::Flood => [0.42, 0.74, 0.66, 1.0],
            };
            for k in 0..11u64 {
                let a = TAU * h(s, k);
                let d = rng(s, k + 3, 1.0, 13.0);
                let lean = Vec3::new(a.cos(), 0.0, a.sin()) * rng(s, k + 5, 2.0, 8.0);
                let top = stem(&mut b, Vec3::new(a.cos() * d, -3.0, a.sin() * d), rng(s, k + 7, 34.0, 50.0), 1.0, lean, s ^ k, [0.46, 0.56, 0.28, 1.0]);
                b.blob(top, Vec3::new(3.0, 5.0, 3.0), 4, 5, 0.15, s ^ (k + 90), head);
            }
        }
        Some(i) => {
            let act = i.act.unwrap_or(Act::Eden);
            let c = bloom(act, i.icon);
            match i.icon {
                // Upright flower spikes.
                "herb1" => {
                    for k in 0..6u64 {
                        let a = TAU * k as f32 / 6.0 + h(s, k);
                        let d = if k == 0 { 0.0 } else { rng(s, k + 3, 5.0, 10.0) };
                        let lean = Vec3::new(a.cos(), 0.0, a.sin()) * rng(s, k + 5, 1.0, 6.0);
                        let top = stem(&mut b, Vec3::new(a.cos() * d, -3.0, a.sin() * d), rng(s, k + 7, 24.0, 36.0), 1.1, lean, s ^ k, LEAF);
                        for n in 0..5u64 {
                            let r = 4.4 - n as f32 * 0.65;
                            b.blob(top + Vec3::Y * (n as f32 * 3.6 - 6.0), Vec3::new(r, 2.9, r), 3, 6, 0.2, s ^ (k * 9 + n), c);
                        }
                    }
                }
                // Open cups on broad leaves.
                "herb2" => {
                    for k in 0..3u64 {
                        let a = TAU * k as f32 / 3.0 + h(s, k) * 0.8;
                        let lean = Vec3::new(a.cos(), 0.0, a.sin()) * 8.0;
                        let top = stem(&mut b, Vec3::new(a.cos() * 4.0, -3.0, a.sin() * 4.0), rng(s, k + 7, 24.0, 36.0), 1.3, lean, s ^ k, LEAF);
                        for ring in 0..2u64 {
                            let n = 7 - ring * 2;
                            for q in 0..n {
                                let pa = TAU * q as f32 / n as f32 + ring as f32 * 0.4;
                                let out = Vec3::new(pa.cos(), 0.0, pa.sin()) * (5.6 - ring as f32 * 2.4);
                                b.blob(top + out * 0.7 + Vec3::Y * (ring as f32 * 2.0 + 1.0), Vec3::new(3.6, 1.6 + ring as f32, 3.6), 3, 5, 0.1, s ^ (q + 40 * ring), c);
                            }
                        }
                        b.blob(top + Vec3::Y * 3.0, Vec3::splat(2.2), 3, 5, 0.1, s, [0.98, 0.88, 0.40, 1.0]);
                    }
                    for k in 0..6u64 {
                        let a = TAU * k as f32 / 6.0;
                        b.blob(Vec3::new(a.cos() * 13.0, 5.0, a.sin() * 13.0), Vec3::new(7.0, 1.6, 7.0), 3, 7, 0.2, s ^ (k + 200), LEAF);
                    }
                }
                // Low star of thick leaves around a bright head.
                _ => {
                    for k in 0..9u64 {
                        let a = TAU * k as f32 / 9.0 + rng(s, k, -0.15, 0.15);
                        let lean = Vec3::new(a.cos(), 0.0, a.sin()) * rng(s, k + 5, 14.0, 20.0);
                        b.prism(Vec3::Y * -2.0, 4, 3.4, 0.5, rng(s, k + 7, 14.0, 24.0), a, lean, 0.1, s ^ k, LEAF);
                    }
                    let top = stem(&mut b, Vec3::Y * -2.0, 30.0, 1.6, Vec3::new(1.0, 0.0, 1.0), s, LEAF);
                    b.blob(top, Vec3::splat(6.4), 5, 8, 0.22, s ^ 5, c);
                    for k in 0..8u64 {
                        let a = TAU * k as f32 / 8.0;
                        b.prism(top, 3, 1.5, 0.2, 5.5, a, Vec3::new(a.cos(), 0.0, a.sin()) * 9.5, 0.0, s ^ (k + 60), c);
                    }
                }
            }
        }
        None if tag == "islet" => {
            b.prism(Vec3::Y * -26.0, 11, 40.0, 22.0, 26.5, 0.3, Vec3::ZERO, 0.22, s, [0.52, 0.42, 0.28, 1.0]);
            b.prism(Vec3::Y * 0.2, 11, 21.0, 16.0, 2.0, 0.3, Vec3::ZERO, 0.2, s, [0.34, 0.52, 0.22, 1.0]);
        }
        None => {
            // A stone-ringed spring with fish turning in it.
            for k in 0..16u64 {
                let a = TAU * k as f32 / 16.0;
                let r = rng(s, k, 7.0, 10.5);
                b.blob(Vec3::new(a.cos() * 38.0, -1.0, a.sin() * 38.0), Vec3::new(r, r * 1.05, r), 4, 6, 0.2, s ^ k, [0.44, 0.45, 0.44, 1.0]);
            }
            b.prism(Vec3::Y * -14.0, 20, 36.0, 36.0, 17.5, 0.0, Vec3::ZERO, 0.0, s, [0.14, 0.42, 0.58, 1.0]);
            for k in 0..3u64 {
                let a = TAU * k as f32 / 3.0 + h(s, k);
                let p = Vec3::new(a.cos() * 17.0, 3.8, a.sin() * 17.0);
                b.prism(p, 12, 8.0, 8.4, 0.5, 0.0, Vec3::ZERO, 0.0, s, [0.62, 0.82, 0.92, 1.0]);
                b.prism(p, 12, 6.4, 6.4, 0.7, 0.0, Vec3::ZERO, 0.0, s, [0.16, 0.46, 0.62, 1.0]);
                // A fin breaking the water.
                b.prism(p, 3, 2.6, 0.3, 6.5, a, Vec3::new(a.sin(), 0.0, -a.cos()) * 3.0, 0.0, s, [0.86, 0.52, 0.28, 1.0]);
            }
            for k in 0..5u64 {
                let a = TAU * h(s, k + 80);
                b.prism(Vec3::new(a.cos() * 32.0, 0.0, a.sin() * 32.0), 4, 0.9, 0.5, rng(s, k, 20.0, 34.0), 0.0, Vec3::new(2.0, 0.0, 1.0), 0.0, s, LEAF);
            }
        }
    }
    done(b)
}

/// Colours above are written as they should look; the mesh wants them linear.
pub fn done(mut b: Builder) -> Mesh {
    for c in &mut b.col {
        *c = Color::srgba(c[0].min(1.0), c[1].min(1.0), c[2].min(1.0), c[3]).to_linear().to_f32_array();
    }
    b.finish()
}

fn h(seed: u64, k: u64) -> f32 {
    rng(seed, k + 101, 0.0, 1.0)
}

pub fn build(
    mut commands: Commands,
    mut cache: ResMut<NodeCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    pending: Query<(Entity, &NodePending)>,
) {
    for (ent, p) in &pending {
        let mat = cache
            .material
            .get_or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: Color::WHITE,
                    perceptual_roughness: 0.7,
                    // Wares worth finding should not vanish into the grass.
                    emissive: LinearRgba::rgb(0.02, 0.02, 0.02),
                    ..default()
                })
            })
            .clone();
        let key = (p.tag.clone(), p.variant % VARIANTS);
        let m = cache.meshes.entry(key).or_insert_with_key(|k| meshes.add(mesh(&k.0, k.1))).clone();
        commands.entity(ent).remove::<NodePending>().try_insert((Mesh3d(m), MeshMaterial3d(mat)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_node_has_a_shape_and_a_name() {
        let mut seen = std::collections::HashSet::new();
        let mut tags = vec!["pool_spring".to_string()];
        for i in crafts::items() {
            match i.kind {
                "ore" => tags.push(format!("ore_{}", i.id)),
                "herb" | "fibre" => tags.push(format!("herb_{}", i.id)),
                _ => {}
            }
        }
        assert_eq!(tags.len(), 26);
        for t in &tags {
            assert!(is_node(t) && dot(t).is_some(), "{t}");
            assert!(seen.insert(label(t)), "{t} shares its name");
            for v in 0..VARIANTS {
                let n = mesh(t, v).count_vertices();
                assert!((60..9000).contains(&n), "{t} has {n} vertices");
            }
        }
        assert!(is_node("ore_blood_iron") && mesh("ore_blood_iron", 0).count_vertices() > 60);
        assert_eq!(label("ore_sulfur_deposits"), "Sulfur Seam");
        assert!(!is_node("tree") && !is_node("rock"));
        assert_eq!(label("ore_havilah_copper_ore"), "Havilah Copper Seam");
        assert_eq!(label("herb_healers_hyssop"), "Healer's Hyssop");
    }
}
