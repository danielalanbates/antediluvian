// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Floating names over NPCs and nearby players (UI-09).
//!
//! * Drawn under the HUD and the windows (`GlobalZIndex(-1)`, as the quest
//!   markers): a name is part of the world, never on top of a window.
//! * Centred: each name sits in a fixed-width box with centred text, so no
//!   per-glyph width guess shifts it.
//! * Range is measured from the player, not the camera, so zooming out does
//!   not hide the names around you.
//! * Names that would overlap are nudged up, nearest the camera first (the
//!   nearest keeps its place).
//! * Hidden when the point is behind the camera.

use bevy::prelude::*;

use crate::{MainCamera, PlayerTag};

/// Width of the box a name is centred in.
pub const PLATE_W: f32 = 240.0;
/// One name line, for de-overlap.
pub const PLATE_H: f32 = 20.0;
/// Past this distance from the player, names are hidden, as in WoW.
pub const NAME_RANGE: f32 = 900.0;
/// At most this many nudges up when names collide.
const MAX_NUDGE: usize = 4;

/// Screen-space name pinned above a world entity.
#[derive(Component)]
pub struct NameLabel {
    pub root: Entity,
    pub chars: f32,
    /// Height above the root where the name floats.
    pub height: f32,
    /// Distance from the player past which it is hidden.
    pub range: f32,
}

/// Spawn the name plate for `root`.
pub fn spawn_plate(commands: &mut Commands, root: Entity, name: &str, colour: Color, height: f32) {
    spawn_plate_within(commands, root, name, colour, height, NAME_RANGE);
}

/// A name plate that shows only within `range` of the player.
pub fn spawn_plate_within(commands: &mut Commands, root: Entity, name: &str, colour: Color, height: f32, range: f32) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(PLATE_W),
                justify_content: JustifyContent::Center,
                ..default()
            },
            // Under the HUD and windows: a name is part of the world.
            GlobalZIndex(-1),
            Visibility::Hidden,
            NameLabel { root, chars: name.chars().count() as f32, height, range },
        ))
        .with_children(|p| {
            // A soft dark ground keeps a name readable over sky and plaster.
            p.spawn((
                Node { padding: UiRect::axes(Val::Px(6.0), Val::Px(0.0)), ..default() },
                BackgroundColor(Color::srgba(0.03, 0.03, 0.05, 0.42)),
                BorderRadius::all(Val::Px(5.0)),
            ))
            .with_children(|p| {
                p.spawn((
                    Text::new(name),
                    TextFont { font_size: 14.0, ..default() },
                    TextColor(colour),
                    TextLayout::new_with_no_wrap(),
                ));
            });
        });
}

/// Rough pixel width of a name at 15 px (for overlap tests only).
pub fn text_w(chars: f32) -> f32 {
    chars * 8.0 + 4.0
}

/// Greedy de-overlap. `items` are in priority order (nearest the camera
/// first), each (centre x, top y, width). Returns the top each should use:
/// one that would overlap an already placed name moves up to sit just above
/// it, at most `MAX_NUDGE` times.
pub fn deoverlap(items: &[(f32, f32, f32)]) -> Vec<f32> {
    let mut placed: Vec<(f32, f32, f32)> = Vec::with_capacity(items.len());
    let mut out = Vec::with_capacity(items.len());
    for &(x, y0, w) in items {
        let mut y = y0;
        for _ in 0..MAX_NUDGE {
            // Sit just above the highest name it collides with.
            let hit = placed
                .iter()
                .filter(|&&(px, py, pw)| (px - x).abs() < (pw + w) / 2.0 && (py - y).abs() < PLATE_H)
                .map(|&(_, py, _)| py)
                .reduce(f32::min);
            match hit {
                Some(py) => y = py - PLATE_H,
                None => break,
            }
        }
        placed.push((x, y, w));
        out.push(y);
    }
    out
}

/// Is `world` in front of a camera at `cam` looking along `fwd`?
pub fn in_front(cam: Vec3, fwd: Vec3, world: Vec3) -> bool {
    (world - cam).dot(fwd) > 0.0
}

/// Pin each name over its entity; despawn names whose entity is gone.
pub fn update_name_labels(
    mut commands: Commands,
    mut labels: Query<(Entity, &NameLabel, &mut Node, &mut Visibility)>,
    roots: Query<&GlobalTransform>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    player: Query<&GlobalTransform, With<PlayerTag>>,
    opts: Res<crate::options::Options>,
) {
    let ui = crate::options::ui();
    let Ok((camera, cam_xf)) = cam.get_single() else { return };
    let cam_pos = cam_xf.translation();
    let fwd = cam_xf.forward().as_vec3();
    // Before our own rig exists, measure from the camera.
    let me = player.get_single().map(|t| t.translation()).unwrap_or(cam_pos);
    // (label, distance to camera, centre x, top y, width)
    let mut shown: Vec<(Entity, f32, f32, f32, f32)> = Vec::new();
    let mut hidden: Vec<Entity> = Vec::new();
    for (ent, label, _, _) in labels.iter() {
        let Ok(root) = roots.get(label.root) else {
            commands.entity(ent).despawn_recursive();
            continue;
        };
        let world = root.translation() + Vec3::Y * label.height;
        let near = root.translation().distance(me) < label.range;
        let p = (opts.names && near && in_front(cam_pos, fwd, world)).then(|| camera.world_to_viewport(cam_xf, world).ok()).flatten();
        match p {
            Some(p) => shown.push((ent, world.distance(cam_pos), p.x / ui, p.y / ui - 10.0, text_w(label.chars))),
            None => hidden.push(ent),
        }
    }
    shown.sort_by(|a, b| a.1.total_cmp(&b.1));
    let tops = deoverlap(&shown.iter().map(|s| (s.2, s.3, s.4)).collect::<Vec<_>>());
    for ((ent, _, x, _, _), y) in shown.iter().zip(tops) {
        let Ok((_, _, mut node, mut vis)) = labels.get_mut(*ent) else { continue };
        let (l, t) = (Val::Px((x - PLATE_W / 2.0).round()), Val::Px(y.round()));
        if node.left != l || node.top != t {
            node.left = l;
            node.top = t;
        }
        if *vis != Visibility::Inherited {
            *vis = Visibility::Inherited;
        }
    }
    for ent in hidden {
        if let Ok((_, _, _, mut vis)) = labels.get_mut(ent) {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_names_stack_nearest_first() {
        // Two names at the same spot: the first (nearest) stays, the second
        // moves up one line. A name well to the side is left alone.
        let tops = deoverlap(&[(100.0, 200.0, 60.0), (110.0, 205.0, 60.0), (400.0, 200.0, 60.0)]);
        assert_eq!(tops[0], 200.0);
        assert_eq!(tops[1], 200.0 - PLATE_H, "just above the nearer name");
        assert_eq!(tops[2], 200.0);
        // A pile of five: each lands on its own line, bounded by MAX_NUDGE.
        let pile = deoverlap(&[(0.0, 100.0, 50.0); 6]);
        for (i, a) in pile.iter().enumerate().take(5) {
            for b in &pile[i + 1..5] {
                assert!((a - b).abs() >= PLATE_H, "{pile:?}");
            }
        }
        assert!(pile[5] >= 100.0 - MAX_NUDGE as f32 * PLATE_H);
    }

    #[test]
    fn names_behind_the_camera_are_not_drawn() {
        let cam = Vec3::ZERO;
        let fwd = Vec3::NEG_Z;
        assert!(in_front(cam, fwd, Vec3::new(5.0, 0.0, -10.0)));
        assert!(!in_front(cam, fwd, Vec3::new(5.0, 0.0, 10.0)));
    }

    #[test]
    fn plates_draw_under_the_hud() {
        let mut world = World::new();
        let root = world.spawn_empty().id();
        let mut q = bevy::ecs::system::SystemState::<Commands>::new(&mut world);
        spawn_plate(&mut q.get_mut(&mut world), root, "Elder", Color::WHITE, 80.0);
        q.apply(&mut world);
        let mut z = world.query::<(&GlobalZIndex, &NameLabel, &Node)>();
        let (gz, label, node) = z.single(&world);
        assert!(gz.0 < 0, "names under the HUD and windows");
        assert_eq!(label.chars, 5.0);
        assert_eq!(node.justify_content, JustifyContent::Center);
    }
}
