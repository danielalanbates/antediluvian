// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Marks a party or raid puts over its targets: eight small signs, drawn
//! here from plain shapes, floating above whoever carries one.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::nameplates::{in_front, NameLabel};
use crate::win::WinState;
use crate::{EntityMap, MainCamera};

/// Names of the marks, 1 to 8.
pub const NAMES: [&str; 8] = ["star", "moon", "sun", "flame", "leaf", "drop", "eye", "skull"];
const PX: u32 = 48;
/// Drawn size on screen.
const SIDE: f32 = 30.0;

/// The pictures, made once.
#[derive(Resource, Default)]
pub struct MarkArt(pub Vec<Handle<Image>>);

/// A mark on screen, over the entity with this id.
#[derive(Component)]
pub(crate) struct Floating(u64, u8);

/// A node that shows mark 1 to 8; `attach` fills in the picture.
#[derive(Component)]
pub struct MarkIcon(pub u8);

/// "star" or "3" as the mark's number; "off" is 0.
pub fn parse(s: &str) -> Option<u8> {
    let s = s.trim().to_lowercase();
    if matches!(s.as_str(), "off" | "none" | "0") {
        return Some(0);
    }
    if let Some(i) = NAMES.iter().position(|n| *n == s) {
        return Some(i as u8 + 1);
    }
    s.parse::<u8>().ok().filter(|n| (1..=8).contains(n))
}

/// What the mark key does to `target`: take its mark off, else put on the
/// first one nobody carries.
pub fn next_mark(marks: &[(u64, u8)], target: u64) -> u8 {
    if marks.iter().any(|(e, _)| *e == target) {
        return 0;
    }
    (1..=8).find(|m| marks.iter().all(|(_, n)| n != m)).unwrap_or(1)
}

fn disc(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> bool {
    (x - cx).powi(2) + (y - cy).powi(2) < r * r
}

/// Is (x, y), y up and both in -1..1, on the sign? 2 marks its dark details.
fn shape(mark: u8, x: f32, y: f32) -> u8 {
    let r = (x * x + y * y).sqrt();
    let a = x.atan2(y);
    let on = |b: bool| b as u8;
    match mark {
        1 => {
            let step = std::f32::consts::TAU / 5.0;
            let t = (a.rem_euclid(step) - step / 2.0).abs() / (step / 2.0); // 1 at a point
            // Straight edges between the inner and outer corners.
            let (inner, outer) = (Vec2::from_angle(0.0) * 0.36, Vec2::from_angle(step / 2.0) * 0.86);
            let p = Vec2::from_angle(t * step / 2.0) * r;
            on((outer - inner).perp_dot(p - inner) > 0.0)
        }
        2 => on(disc(x, y, -0.05, 0.0, 0.8) && !disc(x, y, 0.32, 0.18, 0.66)),
        3 => {
            let ray = (a * 8.0).cos() > 0.15 + (r - 0.6) * 2.2 && r < 0.92 && r > 0.6;
            on(r < 0.48 || ray)
        }
        4 => {
            // A round belly drawn up to a leaning tip.
            let k = ((y + 0.35) / 1.2).clamp(0.0, 1.0);
            let lean = 0.28 * (k * 3.4).sin() * k;
            let body = disc(x, y, 0.0, -0.32, 0.54) || (y > -0.32 && y < 0.86 && (x - lean).abs() < 0.54 * (1.0 - k).powf(0.8));
            if body && disc(x, y * 0.72, 0.02, -0.34, 0.24) { 2 } else { on(body) }
        }
        5 => {
            let (u, v) = ((x + y) * 0.7071, (y - x) * 0.7071);
            let blade = disc(u, v, 0.0, -0.52, 0.96) && disc(u, v, 0.0, 0.52, 0.96);
            let rib = v.abs() < 0.05 && u < 0.6;
            if blade && rib { 2 } else { on(blade || (rib && u > -0.95 && u < 0.0)) }
        }
        6 => {
            let k = ((y + 0.25) / 1.1).clamp(0.0, 1.0);
            on(disc(x, y, 0.0, -0.28, 0.56) || (y > -0.25 && y < 0.85 && x.abs() < 0.56 * (1.0 - k)))
        }
        7 => {
            let lid = disc(x, y, 0.0, -0.55, 1.04) && disc(x, y, 0.0, 0.55, 1.04);
            if lid && r < 0.27 && !disc(x, y, 0.09, 0.1, 0.09) { 2 } else { on(lid) }
        }
        8 => {
            let head = disc(x, y, 0.0, 0.18, 0.62);
            let jaw = x.abs() < 0.36 && y > -0.74 && y < 0.0;
            let holes = disc(x.abs(), y, 0.25, 0.12, 0.17) || (y < -0.12 && y > -0.3 && x.abs() < (y + 0.3) * 0.6);
            let teeth = y < -0.46 && (x.abs() - 0.13).abs() < 0.035;
            if (head || jaw) && (holes || teeth) { 2 } else { on(head || jaw) }
        }
        _ => 0,
    }
}

pub fn colour(mark: u8) -> [f32; 3] {
    match mark {
        1 => [1.0, 0.82, 0.22],
        2 => [0.66, 0.80, 0.98],
        3 => [1.0, 0.58, 0.18],
        4 => [0.95, 0.30, 0.20],
        5 => [0.42, 0.82, 0.32],
        6 => [0.28, 0.58, 0.98],
        7 => [0.76, 0.48, 0.95],
        _ => [0.94, 0.92, 0.86],
    }
}

/// One mark as pixels: lit from above, with a dark rim that reads on any
/// ground.
pub fn pixels(mark: u8) -> Vec<u8> {
    const S: u32 = 3;
    let mut out = Vec::with_capacity((PX * PX * 4) as usize);
    let ink = [0.10, 0.07, 0.06];
    let base = colour(mark);
    for py in 0..PX {
        for px in 0..PX {
            let (mut rgb, mut cover) = ([0.0f32; 3], 0.0f32);
            for s in 0..S * S {
                let at = |p: u32, k: u32| (p as f32 + (k as f32 + 0.5) / S as f32) / PX as f32 * 2.2 - 1.1;
                let (x, y) = (at(px, s % S), -at(py, s / S));
                let c = match shape(mark, x, y) {
                    1 => {
                        let light = 0.86 + 0.22 * y;
                        base.map(|v| (v * light).min(1.0))
                    }
                    2 => ink,
                    _ if (0..12).any(|k| {
                        let d = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 12.0) * 0.15;
                        shape(mark, x + d.x, y + d.y) > 0
                    }) => ink,
                    _ => continue,
                };
                cover += 1.0;
                for i in 0..3 {
                    rgb[i] += c[i];
                }
            }
            let n = cover.max(1.0);
            out.extend(rgb.map(|v| (v / n * 255.0) as u8));
            out.push((cover / (S * S) as f32 * 255.0) as u8);
        }
    }
    out
}

fn picture(mark: u8) -> Image {
    Image::new(
        Extent3d { width: PX, height: PX, depth_or_array_layers: 1 },
        TextureDimension::D2,
        pixels(mark),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Fill in the pictures of icons spawned since the last frame.
pub(crate) fn attach(mut commands: Commands, new: Query<(Entity, &MarkIcon), Added<MarkIcon>>, mut art: ResMut<MarkArt>, mut images: ResMut<Assets<Image>>) {
    for (e, icon) in &new {
        if art.0.is_empty() {
            art.0 = (1..=8).map(|m| images.add(picture(m))).collect();
        }
        let Some(image) = art.0.get(icon.0.wrapping_sub(1) as usize).cloned() else { continue };
        if let Some(mut ec) = commands.get_entity(e) {
            ec.try_insert(ImageNode { image, ..default() });
        }
    }
}

/// A square picture of a mark.
pub(crate) fn icon(p: &mut ChildBuilder, mark: u8, size: f32) {
    p.spawn((Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() }, MarkIcon(mark)));
}

/// Keep one floating sign per mark over whoever carries it.
#[allow(clippy::type_complexity)]
pub(crate) fn float(
    mut commands: Commands,
    st: Res<WinState>,
    map: Res<EntityMap>,
    mut shown: Query<(Entity, &Floating, &mut Node, &mut Visibility)>,
    names: Query<&NameLabel>,
    roots: Query<&GlobalTransform>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
) {
    if st.marks.is_empty() && shown.is_empty() {
        return;
    }
    let Ok((camera, eye)) = cam.get_single() else { return };
    let ui = crate::options::ui();
    let mut have = Vec::new();
    for (e, f, mut node, mut vis) in &mut shown {
        if !st.marks.contains(&(f.0, f.1)) {
            commands.entity(e).despawn_recursive();
            continue;
        }
        have.push((f.0, f.1));
        let at = map.0.get(&f.0).and_then(|m| {
            // Above the name, where there is one.
            let height = names.iter().filter(|n| n.root == m.root).map(|n| n.height + 4.0).fold(66.0, f32::max);
            let world = roots.get(m.root).ok()?.translation() + Vec3::Y * height;
            in_front(eye.translation(), eye.forward().as_vec3(), world).then(|| camera.world_to_viewport(eye, world).ok()).flatten()
        });
        *vis = if at.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if let Some(p) = at {
            node.left = Val::Px(p.x / ui - SIDE / 2.0);
            node.top = Val::Px(p.y / ui - SIDE - 8.0);
        }
    }
    for (id, mark) in st.marks.iter().filter(|m| !have.contains(m)) {
        commands.spawn((
            Node { position_type: PositionType::Absolute, width: Val::Px(SIDE), height: Val::Px(SIDE), ..default() },
            GlobalZIndex(-1),
            Visibility::Hidden,
            MarkIcon(*mark),
            Floating(*id, *mark),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_go_by_name_number_and_off() {
        assert_eq!(parse("Star"), Some(1));
        assert_eq!(parse(" skull "), Some(8));
        assert_eq!(parse("3"), Some(3));
        assert_eq!(parse("off"), Some(0));
        assert_eq!((parse("9"), parse("cat")), (None, None));
    }

    #[test]
    fn the_key_puts_the_next_free_mark_on_and_off_again() {
        assert_eq!(next_mark(&[], 7), 1);
        assert_eq!(next_mark(&[(3, 1), (4, 3)], 7), 2);
        assert_eq!(next_mark(&[(7, 2)], 7), 0);
    }

    #[test]
    fn every_sign_is_a_shape_of_its_own() {
        let all: Vec<Vec<u8>> = (1..=8).map(pixels).collect();
        for (i, p) in all.iter().enumerate() {
            assert_eq!(p.len(), (PX * PX * 4) as usize);
            let solid = p.chunks(4).filter(|c| c[3] > 200).count() as f32 / (PX * PX) as f32;
            assert!((0.18..0.85).contains(&solid), "{} covers {solid}", NAMES[i]);
            assert!(p[3] == 0, "the corner stays clear");
            assert!(all[..i].iter().all(|q| q != p));
        }
        if let Ok(dir) = std::env::var("ANTEDILUVIA_WRITE_MARKS") {
            for (i, p) in all.iter().enumerate() {
                std::fs::write(format!("{dir}/{}.rgba", NAMES[i]), p).unwrap();
            }
        }
    }
}
