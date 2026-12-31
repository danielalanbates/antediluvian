// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Floating combat text (B2-2): numbers that rise and fade over whoever a
//! blow or heal landed on, from `ServerMsg::CombatText` (protocol 18).
//!
//! * White: damage you dealt. Red: damage you took. Green "+N": heals.
//! * Critical strikes are bigger, with "!" (yellow when you dealt them).
//! * "Miss" and "Absorb" for blows that did nothing; damage-over-time
//!   ticks are smaller.
//! * At most [`MAX_LABELS`] at once (the oldest go first); labels on the
//!   same target fan out so a burst of hits stays readable.

use antediluvia_protocol::fct::{ABSORB, CRIT, DOT, HEAL, MISS};
use bevy::prelude::*;

use crate::{EntityMap, MainCamera, Session};

/// Most labels alive at once.
pub const MAX_LABELS: usize = 40;
/// Seconds a label lives.
pub const LIFE: f32 = 1.3;
/// Pixels a label rises over its life.
pub const RISE: f32 = 64.0;
/// Height above the entity's feet where labels start.
const HEAD: f32 = 72.0;

/// One `CombatText` waiting to be shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pending {
    pub src: u64,
    pub dst: u64,
    pub amount: i32,
    pub flags: u8,
}

/// Queue filled by the network drain, emptied by [`spawn_labels`].
#[derive(Resource, Default)]
pub struct FctQueue(pub Vec<Pending>);

/// What a label says and how it looks.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub text: String,
    pub color: [f32; 3],
    pub size: f32,
}

const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
const RED: [f32; 3] = [1.0, 0.28, 0.22];
const GREEN: [f32; 3] = [0.35, 1.0, 0.40];
const YELLOW: [f32; 3] = [1.0, 0.86, 0.20];
const GREY: [f32; 3] = [0.78, 0.78, 0.80];
const PALE_BLUE: [f32; 3] = [0.65, 0.80, 1.0];

/// The label for one combat text. `took` is true when the blow landed on
/// the local player (otherwise it is one the player dealt).
pub fn style(amount: i32, flags: u8, took: bool) -> Style {
    let crit = flags & CRIT != 0;
    let dot = flags & DOT != 0;
    let size = if crit {
        28.0
    } else if dot {
        14.0
    } else {
        19.0
    };
    let bang = if crit { "!" } else { "" };
    if flags & MISS != 0 {
        return Style { text: "Miss".into(), color: GREY, size: 17.0 };
    }
    if flags & ABSORB != 0 {
        return Style { text: "Absorb".into(), color: PALE_BLUE, size: 17.0 };
    }
    if flags & HEAL != 0 {
        return Style { text: format!("+{}{bang}", amount.max(0)), color: GREEN, size };
    }
    let color = match (took, crit) {
        (true, _) => RED,
        (false, true) => YELLOW,
        (false, false) => WHITE,
    };
    Style { text: format!("{}{bang}", amount.max(0)), color, size }
}

/// Offset of the n-th label alive on one target: they fan out sideways and
/// stack upward so simultaneous hits do not sit on top of each other.
pub fn stack_offset(n: usize) -> Vec2 {
    let slot = n % 6;
    let side = if slot % 2 == 0 { 1.0 } else { -1.0 };
    Vec2::new(side * ((slot + 1) / 2) as f32 * 26.0, -(slot as f32) * 14.0)
}

/// Rise (pixels, upward is negative y) and alpha `age` seconds in.
pub fn motion(age: f32) -> (f32, f32) {
    let t = (age / LIFE).clamp(0.0, 1.0);
    let alpha = if t < 0.55 { 1.0 } else { 1.0 - (t - 0.55) / 0.45 };
    (-RISE * t, alpha.clamp(0.0, 1.0))
}

/// A label in the world.
#[derive(Component)]
pub struct FctLabel {
    /// Server id of the entity it floats over.
    target: u64,
    /// Last known world point (kept if the entity despawns: a killing blow).
    at: Vec3,
    born: f32,
    offset: Vec2,
    color: [f32; 3],
}

/// Turn queued combat text into labels.
pub fn spawn_labels(
    mut commands: Commands,
    mut queue: ResMut<FctQueue>,
    session: Res<Session>,
    map: Res<EntityMap>,
    roots: Query<&GlobalTransform>,
    time: Res<Time>,
    labels: Query<(Entity, &FctLabel)>,
    opts: Res<crate::options::Options>,
) {
    if !opts.numbers {
        queue.0.clear();
    }
    if queue.0.is_empty() {
        return;
    }
    let now = time.elapsed_secs();
    let mut alive: Vec<(Entity, u64, f32)> = labels.iter().map(|(e, l)| (e, l.target, l.born)).collect();
    alive.sort_by(|a, b| a.2.total_cmp(&b.2));
    for p in std::mem::take(&mut queue.0) {
        let Some(at) = map.0.get(&p.dst).and_then(|m| roots.get(m.root).ok()).map(|t| t.translation() + Vec3::Y * HEAD) else {
            continue; // not in view
        };
        // Over the cap: the oldest goes.
        while alive.len() >= MAX_LABELS {
            let (e, _, _) = alive.remove(0);
            commands.entity(e).despawn_recursive();
        }
        let took = session.my_id == Some(p.dst) && session.my_id != Some(p.src);
        let st = style(p.amount, p.flags, took);
        let n = alive.iter().filter(|a| a.1 == p.dst).count();
        let e = commands
            .spawn((
                Node { position_type: PositionType::Absolute, ..default() },
                Text::new(st.text),
                TextFont { font_size: st.size, ..default() },
                TextColor(Color::srgb(st.color[0], st.color[1], st.color[2])),
                TextLayout::new_with_no_wrap(),
                // With the name plates: under the HUD and the windows.
                GlobalZIndex(-1),
                Visibility::Hidden,
                FctLabel { target: p.dst, at, born: now, offset: stack_offset(n), color: st.color },
            ))
            .id();
        alive.push((e, p.dst, now));
    }
}

/// Float, fade and retire the labels.
#[allow(clippy::type_complexity)]
pub fn update_labels(
    mut commands: Commands,
    time: Res<Time>,
    map: Res<EntityMap>,
    roots: Query<&GlobalTransform, Without<FctLabel>>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut labels: Query<(Entity, &mut FctLabel, &mut Node, &mut TextColor, &mut Visibility, &ComputedNode)>,
) {
    let Ok((camera, cam_xf)) = cam.get_single() else { return };
    let now = time.elapsed_secs();
    let fwd = cam_xf.forward().as_vec3();
    let ui = crate::options::ui();
    for (e, mut l, mut node, mut color, mut vis, computed) in &mut labels {
        let age = now - l.born;
        if age >= LIFE {
            commands.entity(e).despawn_recursive();
            continue;
        }
        // Follow the target while it is there.
        if let Some(t) = map.0.get(&l.target).and_then(|m| roots.get(m.root).ok()) {
            l.at = t.translation() + Vec3::Y * HEAD;
        }
        let in_front = crate::nameplates::in_front(cam_xf.translation(), fwd, l.at);
        let Some(p) = in_front.then(|| camera.world_to_viewport(cam_xf, l.at).ok()).flatten() else {
            *vis = Visibility::Hidden;
            continue;
        };
        let (rise, alpha) = motion(age);
        let half_w = computed.size().x * computed.inverse_scale_factor() / 2.0;
        node.left = Val::Px((p.x / ui + l.offset.x - half_w).round());
        node.top = Val::Px((p.y / ui + l.offset.y + rise).round());
        color.0 = Color::srgba(l.color[0], l.color[1], l.color[2], alpha);
        *vis = Visibility::Inherited;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_colour_and_size_follow_the_flags() {
        let hit = style(42, 0, false);
        assert_eq!((hit.text.as_str(), hit.color), ("42", WHITE));
        let taken = style(42, 0, true);
        assert_eq!(taken.color, RED);
        let crit = style(63, CRIT, false);
        assert_eq!((crit.text.as_str(), crit.color), ("63!", YELLOW));
        assert!(crit.size > hit.size);
        let crit_taken = style(63, CRIT, true);
        assert_eq!((crit_taken.text.as_str(), crit_taken.color), ("63!", RED));
        let heal = style(30, HEAL, false);
        assert_eq!((heal.text.as_str(), heal.color), ("+30", GREEN));
        assert_eq!(style(30, HEAL | CRIT, true).text, "+30!");
        assert_eq!(style(0, MISS, false).text, "Miss");
        assert_eq!(style(0, ABSORB, true).text, "Absorb");
        let dot = style(5, DOT, false);
        assert!(dot.size < hit.size);
        assert_eq!(style(-3, 0, false).text, "0", "never a negative number");
    }

    #[test]
    fn labels_on_one_target_fan_out_and_fade() {
        let offs: Vec<Vec2> = (0..6).map(stack_offset).collect();
        for (i, a) in offs.iter().enumerate() {
            for b in &offs[i + 1..] {
                assert!(a.distance(*b) >= 14.0, "{offs:?}");
            }
        }
        assert_eq!(stack_offset(0), Vec2::ZERO);
        assert_eq!(motion(0.0), (0.0, 1.0));
        let (rise, alpha) = motion(LIFE);
        assert_eq!((rise, alpha), (-RISE, 0.0));
        assert!(motion(LIFE * 0.8).1 > 0.0 && motion(LIFE * 0.8).1 < 1.0);
    }
}
