// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
// PolyForm Noncommercial License 1.0.0 (10% commercial revenue share).
// https://batesai.org | help@batesai.org
//! B2-7: 3D visual markers for the Relic of Seth battleground arena.
//!
//! Reads `WinState.bg` (`BgInfo` carrying `slot`, `phase`, `relic`, `relic_x`,
//! `relic_y`) and spawns the central Relic Altar, the Sethite (west) and
//! Cainite (east) team banners + capture rings, perimeter boundary pylons, and
//! a dynamic glowing Relic beacon that sits on the altar, rests on the ground
//! when dropped, or hovers overhead when carried. Despawns cleanly when the
//! match ends or the player leaves the arena act.

use std::f32::consts::FRAC_PI_2;

use antediluvia_protocol::BgInfo;
use antediluvia_sim::battleground::{self, ARENA_ACT, FIELD_HALF_X, FIELD_HALF_Y, TOUCH};
use bevy::prelude::*;

use crate::terrain::terrain_height;
use crate::win::WinState;
use crate::Session;

/// Root marker for the spawned battleground arena geometry for `slot`.
#[derive(Component)]
struct BgArenaRoot {
    slot: u32,
}

/// Dynamic marker for the Relic orb + light pillar.
#[derive(Component)]
struct BgRelicMarker;

/// World-space `(x, y)` coordinates of perimeter pylons around `altar(slot)`.
pub fn field_pylons(slot: u32) -> Vec<(f32, f32)> {
    let c = battleground::altar(slot);
    let xs = [-FIELD_HALF_X, -FIELD_HALF_X * 0.5, 0.0, FIELD_HALF_X * 0.5, FIELD_HALF_X];
    let mut out = Vec::with_capacity(12);
    for x in xs {
        out.push((c.x + x, c.y - FIELD_HALF_Y));
        out.push((c.x + x, c.y + FIELD_HALF_Y));
    }
    out.push((c.x - FIELD_HALF_X, c.y));
    out.push((c.x + FIELD_HALF_X, c.y));
    out
}

/// Four perimeter stone curb wall segments `(center, width_x, depth_z)` matching
/// the server-enforced arena boundaries (`FIELD_HALF_X` × `FIELD_HALF_Y`).
pub fn field_wall_segments(slot: u32) -> [(Vec2, f32, f32); 4] {
    let c = battleground::altar(slot);
    let wall_t = 8.0;
    [
        (Vec2::new(c.x, c.y - FIELD_HALF_Y), FIELD_HALF_X * 2.0, wall_t),
        (Vec2::new(c.x, c.y + FIELD_HALF_Y), FIELD_HALF_X * 2.0, wall_t),
        (Vec2::new(c.x - FIELD_HALF_X, c.y), wall_t, FIELD_HALF_Y * 2.0),
        (Vec2::new(c.x + FIELD_HALF_X, c.y), wall_t, FIELD_HALF_Y * 2.0),
    ]
}

/// 3D world position for the Relic orb given `info`, terrain height at
/// `(relic_x, relic_y)`, and elapsed clock seconds for gentle bobbing.
pub fn relic_world_pos(info: &BgInfo, ground_y: f32, elapsed: f32) -> Vec3 {
    let bob = (elapsed * 2.8).sin() * 5.0;
    let lift = match info.relic.as_str() {
        "carried" => 92.0 + bob * 0.5,
        "dropped" => 18.0 + bob,
        _ => 38.0 + bob,
    };
    Vec3::new(info.relic_x, ground_y + lift, info.relic_y)
}

/// True when the client should display the 3D battleground arena markers.
pub fn arena_active(bg: Option<&BgInfo>, act: antediluvia_protocol::Act) -> Option<u32> {
    let info = bg?;
    if act == ARENA_ACT && matches!(info.phase.as_str(), "live" | "ended") {
        Some(info.slot)
    } else {
        None
    }
}

pub struct BgFieldPlugin;

impl Plugin for BgFieldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, sync_bg_field);
    }
}

fn spawn_banner(
    parent: &mut ChildBuilder,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    pos: Vec2,
    pole_mat: Handle<StandardMaterial>,
    flag_color: Color,
    ring_color: Color,
) {
    let y = terrain_height(ARENA_ACT, pos.x, pos.y);
    let flag_mat = mats.add(StandardMaterial {
        base_color: flag_color,
        emissive: LinearRgba::from(flag_color) * 0.45,
        perceptual_roughness: 0.5,
        ..default()
    });
    let ring_mat = mats.add(StandardMaterial {
        base_color: ring_color,
        emissive: LinearRgba::from(ring_color) * 0.9,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let base_mat = mats.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.30, 0.28),
        perceptual_roughness: 0.85,
        ..default()
    });

    parent
        .spawn((
            Transform::from_xyz(pos.x, y, pos.y),
            Visibility::default(),
        ))
        .with_children(|b| {
            // Stone base pedestal.
            b.spawn((
                Mesh3d(meshes.add(Cylinder::new(22.0, 10.0))),
                MeshMaterial3d(base_mat),
                Transform::from_xyz(0.0, 5.0, 0.0),
            ));
            // Tall standard pole.
            b.spawn((
                Mesh3d(meshes.add(Cylinder::new(3.2, 120.0))),
                MeshMaterial3d(pole_mat),
                Transform::from_xyz(0.0, 65.0, 0.0),
            ));
            // Pennant banner.
            b.spawn((
                Mesh3d(meshes.add(Cuboid::new(42.0, 26.0, 2.5))),
                MeshMaterial3d(flag_mat.clone()),
                Transform::from_xyz(22.0, 104.0, 0.0),
            ));
            // Finial orb atop the standard.
            b.spawn((
                Mesh3d(meshes.add(Sphere::new(7.5))),
                MeshMaterial3d(flag_mat),
                Transform::from_xyz(0.0, 128.0, 0.0),
            ));
            // Capture-zone ground ring (exact TOUCH radius).
            b.spawn((
                Mesh3d(meshes.add(Torus::new(TOUCH - 2.0, TOUCH + 2.0))),
                MeshMaterial3d(ring_mat),
                Transform::from_xyz(0.0, 2.5, 0.0),
            ));
            // Twin glowing team braziers flanking the capture standard.
            let brazier_stone = meshes.add(Cylinder::new(6.0, 18.0));
            let flame_orb = meshes.add(Sphere::new(6.5));
            let flame_mat = mats.add(StandardMaterial {
                base_color: flag_color,
                emissive: LinearRgba::from(flag_color) * 1.8,
                unlit: true,
                ..default()
            });
            for dz in [-34.0, 34.0] {
                b.spawn((
                    Mesh3d(brazier_stone.clone()),
                    MeshMaterial3d(mats.add(StandardMaterial {
                        base_color: Color::srgb(0.32, 0.30, 0.28),
                        perceptual_roughness: 0.85,
                        ..default()
                    })),
                    Transform::from_xyz(0.0, 9.0, dz),
                ));
                b.spawn((
                    Mesh3d(flame_orb.clone()),
                    MeshMaterial3d(flame_mat.clone()),
                    Transform::from_xyz(0.0, 22.0, dz),
                ));
            }
        });
}

fn spawn_arena(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    slot: u32,
    info: &BgInfo,
    elapsed: f32,
) {
    let altar_pos = battleground::altar(slot);
    let altar_y = terrain_height(ARENA_ACT, altar_pos.x, altar_pos.y);

    let stone_mat = mats.add(StandardMaterial {
        base_color: Color::srgb(0.46, 0.43, 0.38),
        perceptual_roughness: 0.85,
        ..default()
    });
    let pole_mat = mats.add(StandardMaterial {
        base_color: Color::srgb(0.62, 0.54, 0.36),
        metallic: 0.4,
        perceptual_roughness: 0.5,
        ..default()
    });
    let gold_ring_mat = mats.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.84, 0.25, 0.72),
        emissive: LinearRgba::new(1.2, 0.9, 0.2, 1.0),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let pylon_cap_mat = mats.add(StandardMaterial {
        base_color: Color::srgb(0.85, 0.75, 0.42),
        emissive: LinearRgba::new(0.65, 0.52, 0.18, 1.0),
        ..default()
    });
    let relic_mat = mats.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.90, 0.35),
        emissive: LinearRgba::new(2.2, 1.6, 0.3, 1.0),
        metallic: 0.6,
        perceptual_roughness: 0.2,
        ..default()
    });
    let beam_mat = mats.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.88, 0.35, 0.24),
        emissive: LinearRgba::new(1.1, 0.85, 0.2, 1.0),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });

    let pylon_mesh = meshes.add(Cylinder::new(7.0, 56.0));
    let pylon_cap_mesh = meshes.add(Sphere::new(8.0));

    commands
        .spawn((
            Transform::default(),
            Visibility::default(),
            BgArenaRoot { slot },
        ))
        .with_children(|root| {
            // Central Altar of Seth (three stepped sanctuary tiers + capture ring).
            root.spawn((
                Transform::from_xyz(altar_pos.x, altar_y, altar_pos.y),
                Visibility::default(),
            ))
            .with_children(|a| {
                a.spawn((
                    Mesh3d(meshes.add(Cylinder::new(48.0, 6.0))),
                    MeshMaterial3d(stone_mat.clone()),
                    Transform::from_xyz(0.0, 3.0, 0.0),
                ));
                a.spawn((
                    Mesh3d(meshes.add(Cylinder::new(34.0, 10.0))),
                    MeshMaterial3d(stone_mat.clone()),
                    Transform::from_xyz(0.0, 8.0, 0.0),
                ));
                a.spawn((
                    Mesh3d(meshes.add(Cylinder::new(20.0, 16.0))),
                    MeshMaterial3d(stone_mat.clone()),
                    Transform::from_xyz(0.0, 19.0, 0.0),
                ));
                a.spawn((
                    Mesh3d(meshes.add(Torus::new(TOUCH - 2.0, TOUCH + 2.0))),
                    MeshMaterial3d(gold_ring_mat),
                    Transform::from_xyz(0.0, 2.5, 0.0),
                ));
            });

            // Sethite (team 0, west) and Cainite (team 1, east) banners.
            spawn_banner(
                root,
                meshes,
                mats,
                battleground::banner(slot, 0),
                pole_mat.clone(),
                Color::srgb(0.22, 0.58, 0.96),
                Color::srgba(0.25, 0.62, 1.0, 0.68),
            );
            spawn_banner(
                root,
                meshes,
                mats,
                battleground::banner(slot, 1),
                pole_mat,
                Color::srgb(0.92, 0.22, 0.18),
                Color::srgba(0.96, 0.24, 0.18, 0.68),
            );

            // Perimeter boundary pylons + low stone curb walls matching server bounds.
            for (px, py) in field_pylons(slot) {
                let h = terrain_height(ARENA_ACT, px, py);
                root.spawn((
                    Mesh3d(pylon_mesh.clone()),
                    MeshMaterial3d(stone_mat.clone()),
                    Transform::from_xyz(px, h + 26.0, py),
                ));
                root.spawn((
                    Mesh3d(pylon_cap_mesh.clone()),
                    MeshMaterial3d(pylon_cap_mat.clone()),
                    Transform::from_xyz(px, h + 58.0, py),
                ));
            }
            for (wc, wx, wz) in field_wall_segments(slot) {
                let h = terrain_height(ARENA_ACT, wc.x, wc.y);
                root.spawn((
                    Mesh3d(meshes.add(Cuboid::new(wx, 12.0, wz))),
                    MeshMaterial3d(stone_mat.clone()),
                    Transform::from_xyz(wc.x, h + 4.0, wc.y),
                ));
            }

            // Dynamic Relic orb + vertical beacon beam.
            let ry = terrain_height(ARENA_ACT, info.relic_x, info.relic_y);
            let rpos = relic_world_pos(info, ry, elapsed);
            root.spawn((
                Transform::from_translation(rpos),
                Visibility::default(),
                BgRelicMarker,
            ))
            .with_children(|r| {
                r.spawn((
                    Mesh3d(meshes.add(Sphere::new(11.0))),
                    MeshMaterial3d(relic_mat.clone()),
                ));
                r.spawn((
                    Mesh3d(meshes.add(Torus::new(15.0, 17.5))),
                    MeshMaterial3d(relic_mat),
                    Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                ));
                r.spawn((
                    Mesh3d(meshes.add(Cylinder::new(3.5, 160.0))),
                    MeshMaterial3d(beam_mat),
                    Transform::from_xyz(0.0, 80.0, 0.0),
                ));
            });
        });
}

fn sync_bg_field(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<Session>,
    wins: Res<WinState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    roots: Query<(Entity, &BgArenaRoot)>,
    mut relic_q: Query<&mut Transform, With<BgRelicMarker>>,
) {
    let want_slot = arena_active(wins.bg.as_ref(), session.act);
    let existing = roots.get_single().ok();

    match (want_slot, existing) {
        (None, Some((e, _))) => {
            commands.entity(e).despawn_recursive();
            return;
        }
        (Some(slot), Some((e, cur))) if cur.slot != slot => {
            commands.entity(e).despawn_recursive();
            if let Some(info) = wins.bg.as_ref() {
                spawn_arena(&mut commands, &mut meshes, &mut mats, slot, info, time.elapsed_secs());
            }
            return;
        }
        (Some(slot), None) => {
            if let Some(info) = wins.bg.as_ref() {
                spawn_arena(&mut commands, &mut meshes, &mut mats, slot, info, time.elapsed_secs());
            }
            return;
        }
        (None, None) => return,
        (Some(_), Some(_)) => {}
    }

    if let (Some(info), Ok(mut tf)) = (wins.bg.as_ref(), relic_q.get_single_mut()) {
        let elapsed = time.elapsed_secs();
        let gy = terrain_height(ARENA_ACT, info.relic_x, info.relic_y);
        tf.translation = relic_world_pos(info, gy, elapsed);
        tf.rotation = Quat::from_rotation_y(elapsed * 1.6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antediluvia_protocol::Act;

    fn sample_bg(phase: &str, relic: &str, slot: u32) -> BgInfo {
        let a = battleground::altar(slot);
        BgInfo {
            phase: phase.into(),
            queued: 0,
            score: [1, 0],
            my_team: 0,
            relic: relic.into(),
            carrier: (relic == "carried").then(|| "Abel".into()),
            relic_x: a.x,
            relic_y: a.y,
            secs_left: 300,
            winner: None,
            rows: vec![],
            honor: 0,
            honor_earned: 0,
            rank: "Unranked".into(),
            slot,
        }
    }

    #[test]
    fn arena_activates_only_in_nephilim_during_live_or_ended_match() {
        let live = sample_bg("live", "altar", 2);
        let ended = sample_bg("ended", "altar", 2);
        let queued = sample_bg("queued", "altar", 2);
        assert_eq!(arena_active(Some(&live), ARENA_ACT), Some(2));
        assert_eq!(arena_active(Some(&ended), ARENA_ACT), Some(2));
        assert_eq!(arena_active(Some(&queued), ARENA_ACT), None);
        assert_eq!(arena_active(Some(&live), Act::Eden), None);
        assert_eq!(arena_active(None, ARENA_ACT), None);
    }

    #[test]
    fn pylons_enclose_altar_and_both_team_banners() {
        let slot = 3;
        let a = battleground::altar(slot);
        let seth = battleground::banner(slot, 0);
        let cain = battleground::banner(slot, 1);
        let ps = field_pylons(slot);
        assert_eq!(ps.len(), 12);
        let min_x = ps.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
        let max_x = ps.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max);
        let min_y = ps.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
        let max_y = ps.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
        assert!(min_x < seth.x && seth.x < a.x && a.x < cain.x && cain.x < max_x);
        assert!(min_y < a.y && a.y < max_y);
    }

    #[test]
    fn carried_relic_rises_above_altar_and_dropped_positions() {
        let on_altar = relic_world_pos(&sample_bg("live", "altar", 0), 10.0, 0.0);
        let dropped = relic_world_pos(&sample_bg("live", "dropped", 0), 10.0, 0.0);
        let carried = relic_world_pos(&sample_bg("live", "carried", 0), 10.0, 0.0);
        assert!(dropped.y < on_altar.y && on_altar.y < carried.y);
    }

    #[test]
    fn perimeter_walls_match_server_arena_extents() {
        let segs = field_wall_segments(1);
        let a = battleground::altar(1);
        assert_eq!(segs.len(), 4);
        assert!((segs[0].0.y - (a.y - FIELD_HALF_Y)).abs() < 1e-3);
        assert!((segs[1].0.y - (a.y + FIELD_HALF_Y)).abs() < 1e-3);
        assert!((segs[2].0.x - (a.x - FIELD_HALF_X)).abs() < 1e-3);
        assert!((segs[3].0.x - (a.x + FIELD_HALF_X)).abs() < 1e-3);
    }
}
