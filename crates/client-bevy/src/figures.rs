// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! The story's own foes and quest objects. Each names the body it should
//! have, so a serpent is a serpent and a wagon is a wagon, and the ones no
//! rig fits (wisps, elementals, the things you are sent to break) are built
//! here in code.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::creaturegen::species_seed;
use crate::propgen::{rng, Builder, Rgba};

/// The body a story foe wears.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Body {
    /// A humanoid rig (file stem) and its size against a player.
    Folk(&'static str, f32),
    /// An animal rig by keyword and its size.
    Beast(&'static str, f32),
    /// A generated creature: body plan and size.
    Grown(u32, f32),
    /// A figure from this file.
    Built,
}

/// Story foes by tag; bosses (`_alpha`) wear the same body, larger.
pub fn body(tag: &str) -> Option<Body> {
    let tag = tag.strip_suffix("_alpha").unwrap_or(tag);
    Some(match tag {
        "serpent" => Body::Grown(2, 0.9),
        "leviathan" => Body::Grown(2, 1.9),
        "drowned_beast" => Body::Grown(6, 1.2),
        "chasm_fiend" => Body::Grown(9, 1.5),
        "dire_wolf" => Body::Beast("wolf", 1.25),
        "swift_claw" => Body::Beast("panther", 1.7),
        "cainite" => Body::Folk("Pirate_Male", 1.0),
        "azazel_cultist" | "cultist" => Body::Folk("Witch", 1.0),
        "sethite_zealot" => Body::Folk("Worker_Male", 1.0),
        "watcher" => Body::Folk("Knight_Golden_Male", 1.35),
        "stargazer" => Body::Folk("Wizard", 1.1),
        "giant" => Body::Folk("Viking_Male", 1.75),
        "forge_giant" => Body::Folk("Worker_Male", 2.1),
        "hahyah" => Body::Folk("Viking_Male", 2.3),
        "blood_drinker" => Body::Folk("Zombie_Male", 1.1),
        "azazel_herald" => Body::Folk("Wizard", 1.35),
        "shade" => Body::Folk("Ninja_Male", 1.05),
        "citadel_guard" => Body::Folk("Soldier_Male", 1.15),
        "enchanter_smith" => Body::Folk("Worker_Female", 1.0),
        "blood_smith" => Body::Folk("Goblin_Male", 1.15),
        "sorcerer" => Body::Folk("Wizard", 1.0),
        "nephilim_raider" => Body::Folk("Viking_Female", 1.55),
        // Dungeon bosses.
        "hall_shemvet" => Body::Folk("Worker_Female", 1.9),
        "hall_choir" => Body::Grown(2, 2.2),
        "hall_nachal" => Body::Grown(2, 3.2),
        "hall_baraq" => Body::Folk("Soldier_Male", 2.2),
        "hall_vaultstone" => Body::Grown(0, 2.6),
        "hall_shadow" => Body::Folk("Ninja_Male", 2.5),
        "hall_gibbor" => Body::Folk("Zombie_Male", 2.4),
        "hall_matron" => Body::Grown(5, 2.6),
        "hall_ognasur" => Body::Folk("Viking_Male", 3.2),
        "hall_irad" => Body::Folk("Knight_Golden_Male", 2.1),
        "hall_bellows" => Body::Grown(7, 2.6),
        "hall_masterwork" => Body::Grown(8, 3.0),
        "hall_methuel" => Body::Folk("Wizard", 2.0),
        "hall_inktide" => Body::Grown(6, 2.8),
        "hall_rahav" => Body::Grown(2, 3.6),
        t if is_built(t) => Body::Built,
        _ => return None,
    })
}

const BUILT: [&str; 10] = [
    "ember_wisp", "elemental", "oathstone", "caravan_wagon", "weapon_cache", "furnace_regulator", "geyser", "scroll_crate",
    "enchanted_bellows", "crystal_lens",
];

fn is_built(tag: &str) -> bool {
    BUILT.contains(&tag)
}

/// A figure waiting for its mesh.
#[derive(Component)]
pub struct FigurePending(pub String);

/// Bob of a figure on the move, in world units.
pub fn bob(tag: &str) -> f32 {
    if tag.starts_with("ember_wisp") { 5.0 } else { 2.5 }
}

const TIMBER: Rgba = [0.42, 0.28, 0.17, 1.0];
const DARK: Rgba = [0.20, 0.14, 0.10, 1.0];
const BRASS: Rgba = [0.78, 0.56, 0.24, 1.0];
const IRON: Rgba = [0.34, 0.35, 0.38, 1.0];
const STONE: Rgba = [0.46, 0.45, 0.42, 1.0];
const RUNE: Rgba = [0.45, 0.90, 1.0, 1.0];

/// A spoked wheel standing in the xy plane.
fn wheel(b: &mut Builder, c: Vec3, r: f32, s: u64) {
    for k in 0..12 {
        let a = TAU * k as f32 / 12.0;
        b.blob(c + Vec3::new(a.cos(), a.sin(), 0.0) * r, Vec3::new(r * 0.19, r * 0.19, 2.4), 3, 6, 0.0, s, DARK);
    }
    for k in 0..6 {
        let a = PI * k as f32 / 3.0;
        for t in [0.3, 0.55, 0.8] {
            b.blob(c + Vec3::new(a.cos(), a.sin(), 0.0) * r * t, Vec3::splat(r * 0.12), 3, 4, 0.0, s, TIMBER);
        }
    }
    b.blob(c, Vec3::new(r * 0.2, r * 0.2, 4.0), 3, 6, 0.0, s, IRON);
}

/// Builds a figure; front faces -Z. The flag asks for the glowing material.
pub fn mesh(tag: &str) -> (Mesh, bool) {
    let mut b = Builder::default();
    let s = species_seed(tag);
    let up = Vec3::Y;
    let mut glow = false;
    match tag.strip_suffix("_alpha").unwrap_or(tag) {
        "ember_wisp" => {
            glow = true;
            b.blob(up * 34.0, Vec3::new(6.0, 8.0, 6.0), 5, 8, 0.08, s, [1.0, 0.95, 0.66, 1.0]);
            for k in 0..9u64 {
                let a = TAU * k as f32 / 9.0;
                let d = if k % 2 == 0 { 6.5 } else { 4.5 };
                let c = if k % 2 == 0 { [1.0, 0.44, 0.08, 1.0] } else { [1.0, 0.70, 0.18, 1.0] };
                let at = Vec3::new(a.cos() * d, 24.0, a.sin() * d);
                let lean = Vec3::new(-a.cos(), 0.0, -a.sin()) * d * 0.8 + Vec3::new(rng(s, k, -3.0, 3.0), 0.0, rng(s, k + 9, -3.0, 3.0));
                b.prism(at, 5, 4.6, 0.3, rng(s, k + 20, 22.0, 36.0), a, lean, 0.12, s ^ k, c);
                b.blob(at + up * 1.0, Vec3::new(4.8, 5.4, 4.8), 3, 5, 0.1, s ^ k, c);
            }
            for k in 0..6u64 {
                let a = TAU * rng(s, k + 50, 0.0, 1.0);
                let p = Vec3::new(a.cos() * 13.0, rng(s, k + 60, 18.0, 58.0), a.sin() * 13.0);
                b.blob(p, Vec3::splat(1.3), 3, 4, 0.1, s, [1.0, 0.60, 0.15, 1.0]);
            }
            for x in [-2.6, 2.6] {
                b.blob(Vec3::new(x, 36.0, -5.4), Vec3::new(1.3, 2.0, 1.0), 3, 5, 0.0, s, [0.24, 0.05, 0.02, 1.0]);
            }
        }
        "elemental" => {
            let clay: Rgba = [0.52, 0.33, 0.22, 1.0];
            let rock: Rgba = [0.40, 0.36, 0.32, 1.0];
            let moss: Rgba = [0.34, 0.48, 0.20, 1.0];
            b.blob(up * 40.0, Vec3::new(17.0, 16.0, 13.0), 5, 7, 0.16, s, clay);
            b.blob(up * 27.0, Vec3::new(12.0, 10.0, 10.0), 4, 6, 0.18, s ^ 1, rock);
            b.blob(Vec3::new(0.0, 58.0, -4.0), Vec3::new(8.0, 8.0, 7.5), 4, 6, 0.14, s ^ 2, rock);
            for (i, x) in [-1.0f32, 1.0].into_iter().enumerate() {
                let q = s ^ (i as u64 * 7 + 3);
                b.blob(Vec3::new(x * 20.0, 48.0, 0.0), Vec3::new(9.0, 9.0, 8.5), 4, 6, 0.18, q, rock);
                b.blob(Vec3::new(x * 25.0, 34.0, -3.0), Vec3::new(6.0, 9.0, 6.0), 4, 6, 0.16, q ^ 5, clay);
                b.blob(Vec3::new(x * 26.0, 19.0, -7.0), Vec3::new(8.0, 9.0, 8.0), 4, 6, 0.2, q ^ 9, rock);
                b.blob(Vec3::new(x * 9.0, 11.0, 0.0), Vec3::new(7.0, 12.0, 7.5), 4, 6, 0.16, q ^ 11, clay);
                b.blob(Vec3::new(x * 18.0, 56.0, 1.0), Vec3::new(7.0, 3.0, 7.0), 3, 7, 0.2, q, moss);
                b.blob(Vec3::new(x * 3.2, 59.0, -11.0), Vec3::new(1.7, 1.4, 1.2), 3, 5, 0.0, s, [1.0, 0.78, 0.30, 1.0]);
            }
            b.blob(Vec3::new(0.0, 65.0, -2.0), Vec3::new(6.5, 2.4, 6.0), 3, 7, 0.2, s, moss);
        }
        "oathstone" => {
            b.prism(up * -4.0, 6, 19.0, 11.0, 100.0, 0.3, Vec3::new(4.0, 0.0, 2.0), 0.12, s, STONE);
            for k in 0..5 {
                b.prism(up * (14.0 + k as f32 * 16.0) + Vec3::new(0.7, 0.0, 0.3) * k as f32, 6, 18.4 - k as f32 * 1.4, 18.0 - k as f32 * 1.4, 2.4, 0.3, Vec3::ZERO, 0.0, s, RUNE);
            }
            for k in 0..9u64 {
                let a = TAU * k as f32 / 9.0;
                b.prism(Vec3::new(a.cos() * 40.0, -3.0, a.sin() * 40.0), 5, 6.0, 3.6, rng(s, k, 12.0, 24.0), a, Vec3::new(a.cos(), 0.0, a.sin()) * 2.0, 0.2, s ^ k, STONE);
            }
        }
        "caravan_wagon" => {
            let cloth: Rgba = [0.80, 0.70, 0.52, 1.0];
            for x in [-20.0, 20.0] {
                for z in [-19.0, 19.0] {
                    wheel(&mut b, Vec3::new(x, 13.0, z), 12.5, s);
                }
            }
            b.boxy(up * 16.0, 66.0, 3.0, 32.0, 0.0, s, TIMBER);
            for z in [-15.0, 15.0] {
                b.boxy(Vec3::new(0.0, 19.0, z), 66.0, 10.0, 2.0, 0.0, s, DARK);
            }
            b.boxy(Vec3::new(32.0, 19.0, 0.0), 2.0, 10.0, 30.0, 0.0, s, DARK);
            // Canopy: hoops of cloth over the bed.
            for k in 0..11 {
                let a = PI * k as f32 / 10.0;
                let c = if k % 2 == 0 { cloth } else { [0.70, 0.36, 0.22, 1.0] };
                b.boxy(Vec3::new(2.0, 28.0 + a.sin() * 26.0, a.cos() * 17.0), 56.0, 5.0, 6.0, 0.0, s, c);
            }
            for z in [-7.0, 7.0] {
                b.boxy(Vec3::new(-50.0, 13.0, z), 38.0, 2.4, 2.4, 0.0, s, TIMBER);
            }
            for (k, z) in [-8.0, 2.0, 9.0].into_iter().enumerate() {
                b.blob(Vec3::new(-24.0, 24.0, z), Vec3::new(6.0, 7.0, 5.0), 4, 6, 0.1, s ^ k as u64, [0.62, 0.50, 0.32, 1.0]);
            }
        }
        "weapon_cache" => {
            b.boxy(up * 0.0, 46.0, 22.0, 28.0, 0.1, s, TIMBER);
            for y in [2.0, 17.0] {
                b.boxy(up * y, 47.6, 3.0, 29.6, 0.1, s, IRON);
            }
            for k in 0..7u64 {
                let x = -18.0 + k as f32 * 6.0;
                let lean = Vec3::new(rng(s, k, -5.0, 5.0), 0.0, rng(s, k + 8, -4.0, 4.0));
                let h = rng(s, k + 16, 34.0, 52.0);
                let at = Vec3::new(x, 18.0, rng(s, k + 24, -6.0, 6.0));
                b.prism(at, 5, 1.1, 1.0, h, 0.0, lean, 0.0, s, TIMBER);
                b.prism(at + lean + up * h, 4, 3.0, 0.2, 10.0, 0.0, Vec3::ZERO, 0.0, s, [0.70, 0.72, 0.76, 1.0]);
            }
            b.blob(Vec3::new(-4.0, 15.0, -17.0), Vec3::new(12.0, 12.0, 3.0), 5, 10, 0.0, s, [0.56, 0.16, 0.12, 1.0]);
            b.blob(Vec3::new(-4.0, 15.0, -19.4), Vec3::new(4.0, 4.0, 2.2), 4, 8, 0.0, s, BRASS);
        }
        "furnace_regulator" => {
            b.prism(Vec3::ZERO, 8, 20.0, 18.0, 7.0, 0.0, Vec3::ZERO, 0.0, s, IRON);
            b.prism(up * 7.0, 12, 12.0, 12.0, 46.0, 0.0, Vec3::ZERO, 0.0, s, BRASS);
            for y in [12.0, 30.0, 46.0] {
                b.prism(up * y, 12, 13.6, 13.6, 3.0, 0.0, Vec3::ZERO, 0.0, s, IRON);
            }
            b.blob(up * 53.0, Vec3::new(12.0, 9.0, 12.0), 5, 12, 0.0, s, BRASS);
            b.blob(Vec3::new(0.0, 38.0, -12.0), Vec3::new(6.4, 6.4, 1.6), 4, 12, 0.0, s, [0.92, 0.90, 0.82, 1.0]);
            b.boxy(Vec3::new(1.2, 37.0, -14.0), 1.0, 5.4, 0.8, 0.0, s, [0.78, 0.12, 0.08, 1.0]);
            for x in [-1.0, 1.0] {
                b.prism(Vec3::new(x * 17.0, 0.0, 3.0), 8, 3.4, 3.4, 40.0, 0.0, Vec3::ZERO, 0.0, s, [0.62, 0.34, 0.20, 1.0]);
                b.blob(Vec3::new(x * 14.0, 40.0, 3.0), Vec3::new(5.0, 3.6, 3.6), 4, 8, 0.0, s, [0.62, 0.34, 0.20, 1.0]);
                b.blob(Vec3::new(x * 17.0, 24.0, -2.0), Vec3::new(5.0, 5.0, 1.4), 3, 8, 0.0, s, [0.70, 0.16, 0.10, 1.0]);
            }
            b.prism(up * 60.0, 8, 3.4, 5.4, 12.0, 0.0, Vec3::ZERO, 0.0, s, IRON);
        }
        "geyser" => {
            for k in 0..9u64 {
                let a = TAU * k as f32 / 9.0;
                b.prism(Vec3::new(a.cos() * 17.0, -4.0, a.sin() * 17.0), 5, 9.0, 4.0, rng(s, k, 12.0, 20.0), a, Vec3::new(-a.cos(), 0.0, -a.sin()) * 6.0, 0.2, s ^ k, [0.52, 0.50, 0.44, 1.0]);
            }
            b.prism(up * 4.0, 9, 9.0, 5.0, 52.0, 0.0, Vec3::ZERO, 0.12, s, [0.60, 0.82, 0.92, 1.0]);
            for k in 0..11u64 {
                let a = TAU * k as f32 / 11.0;
                let d = rng(s, k + 30, 4.0, 15.0);
                b.blob(Vec3::new(a.cos() * d, rng(s, k + 40, 50.0, 68.0), a.sin() * d), Vec3::splat(rng(s, k + 50, 4.0, 8.0)), 4, 6, 0.15, s ^ k, [0.88, 0.95, 0.98, 1.0]);
            }
        }
        "scroll_crate" => {
            b.boxy(Vec3::ZERO, 40.0, 24.0, 28.0, 0.15, s, TIMBER);
            for y in [3.0, 18.0] {
                b.boxy(up * y, 41.4, 3.0, 29.4, 0.15, s, DARK);
            }
            for k in 0..9u64 {
                let at = Vec3::new(-14.0 + (k % 5) as f32 * 7.0, 18.0, if k < 5 { -5.0 } else { 5.0 });
                let lean = Vec3::new(rng(s, k, -4.0, 4.0), 0.0, rng(s, k + 9, -3.0, 3.0));
                let h = rng(s, k + 20, 14.0, 22.0);
                b.prism(at, 8, 2.8, 2.8, h, 0.0, lean, 0.0, s, [0.90, 0.82, 0.62, 1.0]);
                b.prism(at + lean * 0.5 + up * h * 0.5, 8, 3.2, 3.2, 2.4, 0.0, Vec3::ZERO, 0.0, s, [0.62, 0.14, 0.12, 1.0]);
            }
        }
        "enchanted_bellows" => {
            b.boxy(Vec3::ZERO, 50.0, 4.0, 24.0, 0.0, s, DARK);
            for k in 0..6 {
                let t = k as f32 / 5.0;
                let c = if k % 2 == 0 { [0.50, 0.24, 0.16, 1.0] } else { [0.38, 0.18, 0.12, 1.0] };
                b.prism(Vec3::new(6.0 - t * 3.0, 6.0 + t * 26.0, 0.0), 10, 17.0 - (k % 2) as f32 * 3.0, 17.0 - ((k + 1) % 2) as f32 * 3.0, 5.4, 0.0, Vec3::ZERO, 0.0, s, c);
            }
            b.prism(Vec3::new(3.0, 38.0, 0.0), 10, 18.0, 18.0, 3.0, 0.0, Vec3::ZERO, 0.0, s, TIMBER);
            b.boxy(Vec3::new(24.0, 39.0, 0.0), 30.0, 3.0, 4.0, 0.0, s, TIMBER);
            for k in 0..4 {
                let r = 6.0 - k as f32 * 1.1;
                b.blob(Vec3::new(-14.0 - k as f32 * 5.0, 12.0, 0.0), Vec3::new(4.4, r, r), 4, 8, 0.0, s, BRASS);
            }
            for k in 0..8 {
                let a = TAU * k as f32 / 8.0;
                b.blob(Vec3::new(3.0 + a.cos() * 13.0, 41.2, a.sin() * 13.0), Vec3::new(1.6, 0.9, 1.6), 3, 5, 0.0, s, [1.0, 0.56, 0.20, 1.0]);
            }
        }
        "crystal_lens" => {
            for k in 0..3 {
                let a = TAU * k as f32 / 3.0;
                let foot = Vec3::new(a.cos(), 0.0, a.sin()) * 22.0;
                b.prism(foot, 5, 2.2, 1.6, 36.0, 0.0, foot * -0.85, 0.0, s, BRASS);
            }
            b.blob(up * 37.0, Vec3::splat(4.4), 4, 8, 0.0, s, IRON);
            let c = up * 60.0;
            for k in 0..18 {
                let a = TAU * k as f32 / 18.0;
                b.blob(c + Vec3::new(a.cos(), a.sin(), 0.0) * 19.0, Vec3::new(3.8, 3.8, 2.8), 3, 6, 0.0, s, BRASS);
            }
            b.blob(c, Vec3::new(18.0, 18.0, 4.0), 5, 14, 0.0, s, [0.66, 0.92, 1.0, 1.0]);
        }
        _ => b.blob(up * 20.0, Vec3::splat(16.0), 4, 7, 0.1, s, STONE),
    }
    (crate::nodes::done(b), glow)
}

#[derive(Resource, Default)]
pub struct FigureCache {
    meshes: std::collections::HashMap<String, (Handle<Mesh>, bool)>,
    plain: Option<Handle<StandardMaterial>>,
    glow: Option<Handle<StandardMaterial>>,
}

pub fn build(
    mut commands: Commands,
    mut cache: ResMut<FigureCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    pending: Query<(Entity, &FigurePending)>,
) {
    for (ent, FigurePending(tag)) in &pending {
        let (m, glow) = cache
            .meshes
            .entry(tag.clone())
            .or_insert_with(|| {
                let (m, glow) = mesh(tag);
                (meshes.add(m), glow)
            })
            .clone();
        let slot = if glow { &mut cache.glow } else { &mut cache.plain };
        let mat = slot
            .get_or_insert_with(|| {
                materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.8, unlit: glow, ..default() })
            })
            .clone();
        commands.entity(ent).remove::<FigurePending>().try_insert((Mesh3d(m), MeshMaterial3d(mat)));
    }
}

/// Review sheet: the built figures, a node of every kind and the folk rigs.
pub fn spawn_sheet(c: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, server: &AssetServer) {
    let plain = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.8, ..default() });
    let glow = materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, ..default() });
    let ground = materials.add(StandardMaterial { base_color: Color::srgb(0.42, 0.46, 0.30), ..default() });
    c.spawn((Mesh3d(meshes.add(Plane3d::default().mesh().size(4000.0, 4000.0))), MeshMaterial3d(ground)));
    let spot = |i: usize, row: usize, n: usize| Vec3::new((i as f32 - (n as f32 - 1.0) / 2.0) * 98.0, 0.0, row as f32 * 125.0);
    for (i, t) in BUILT.iter().enumerate() {
        let (m, g) = mesh(t);
        let turn = Quat::from_rotation_y(PI + 0.4);
        c.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(if g { glow.clone() } else { plain.clone() }), Transform::from_translation(spot(i, 0, 10)).with_rotation(turn)));
    }
    let nodes = [
        "ore_havilah_copper_ore", "ore_summit_iron_ore", "ore_luminous_quartz", "ore_deep_silver_ore", "herb_healers_hyssop",
        "herb_gihon_lotus", "herb_sunroot", "herb_pishon_flax", "herb_frostmint", "pool_spring",
    ];
    for (i, t) in nodes.iter().enumerate() {
        c.spawn((Mesh3d(meshes.add(crate::nodes::mesh(t, 0))), MeshMaterial3d(plain.clone()), Transform::from_translation(spot(i, 1, 10))));
    }
    let folk = [
        "cainite", "azazel_cultist", "sethite_zealot", "watcher", "stargazer", "shade", "blood_drinker", "citadel_guard",
        "enchanter_smith", "blood_smith",
    ];
    for (i, t) in folk.iter().enumerate() {
        if let Some(Body::Folk(f, k)) = body(t) {
            c.spawn((
                SceneRoot(server.load(GltfAssetLabel::Scene(0).from_asset(format!("models/humanoids/{f}.glb")))),
                Transform::from_translation(spot(i, 2, 10)).with_scale(Vec3::splat(23.0 * k)),
            ));
        }
    }
    c.spawn((
        DirectionalLight { illuminance: 9_000.0, shadows_enabled: true, ..default() },
        Transform::from_xyz(300.0, 700.0, 500.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    c.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: 0.62, far: 6000.0, ..default() }),
        Transform::from_xyz(0.0, 560.0, 930.0).looking_at(Vec3::new(0.0, 0.0, 110.0), Vec3::Y),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use antediluvia_protocol::Act;

    #[test]
    fn every_story_foe_has_a_body_of_its_own() {
        for act in Act::ALL {
            for (tag, _) in antediluvia_sim::world::act_spawn_table(act) {
                assert!(body(tag).is_some(), "{tag} has no body");
                assert_eq!(body(&format!("{tag}_alpha")), body(tag));
            }
        }
        for b in antediluvia_sim::dungeons::DUNGEONS.iter().flat_map(|d| &d.bosses) {
            assert!(body(b.tag).is_some(), "{} has no body", b.tag);
        }
        for t in BUILT {
            assert_eq!(body(t), Some(Body::Built));
            assert!(mesh(t).0.count_vertices() > 200, "{t}");
        }
    }

    #[test]
    fn every_rig_named_here_is_shipped() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/models/humanoids/");
        for act in Act::ALL {
            for (tag, _) in antediluvia_sim::world::act_spawn_table(act) {
                if let Some(Body::Folk(f, _)) = body(tag) {
                    assert!(std::path::Path::new(&format!("{root}{f}.glb")).exists(), "{f}");
                }
            }
        }
    }
}
