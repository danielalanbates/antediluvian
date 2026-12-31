// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! World map (M): a top-down picture of the current act's terrain with the
//! inn, points of interest (named once discovered), caves, graveyards,
//! flight masters, enemy capitals, quest pins and the player's arrow.
//! North (server -y, the default camera's "forward") is up.

use std::sync::atomic::{AtomicU32, Ordering};

use antediluvia_protocol::{Act, CharacterSheet, WORLD_BOUNDS};
use antediluvia_sim::dungeons::{self, Dungeon};
use antediluvia_sim::quests::{self, Objective};
use antediluvia_sim::{caves, pois, questgen, travel, world as simw};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::{questlog, text, Blocks, Ctx, Tip, GOLD, TEXT_DIM};
use crate::terrain::{terrain_height, water_level};

/// Side of the square map picture, in pixels.
pub const MAP_PX: f32 = 580.0;
/// The side it is drawn at just now (smaller on a short screen).
static SIDE: AtomicU32 = AtomicU32::new(MAP_PX as u32);

fn side() -> f32 {
    SIDE.load(Ordering::Relaxed) as f32
}

/// Draw the map to fit a screen this tall.
pub(crate) fn fit(screen_h: f32) {
    SIDE.store(super::layout::map_side(screen_h) as u32, Ordering::Relaxed);
}
/// Resolution of the terrain picture.
const TEX: u32 = 96;

/// World position -> map pixel (origin top-left). Positions outside the
/// playable square are clamped onto its edge.
pub fn project(x: f32, y: f32, size: f32) -> (f32, f32) {
    let f = |v: f32| ((v + WORLD_BOUNDS) / (2.0 * WORLD_BOUNDS)).clamp(0.0, 1.0) * size;
    (f(x), f(y))
}

/// Middle and pixels per world unit of a dungeon's plan on a square map.
pub fn plan_fit(d: &Dungeon, size: f32) -> (glam::Vec2, f32) {
    let (mut lo, mut hi) = (glam::Vec2::MAX, glam::Vec2::MIN);
    for f in d.floors {
        lo = lo.min(f.at - f.half);
        hi = hi.max(f.at + f.half);
    }
    ((lo + hi) * 0.5, size * 0.92 / (hi - lo).max_element())
}

/// Position on a dungeon's plan, in map pixels.
pub fn plan_project(d: &Dungeon, x: f32, y: f32, size: f32) -> (f32, f32) {
    let (mid, k) = plan_fit(d, size);
    (size * 0.5 + (x - mid.x) * k, size * 0.5 + (y - mid.y) * k)
}

/// Where a position is on whichever map is showing: the dungeon's plan
/// inside one, else the act's.
fn place(x: f32, y: f32) -> (f32, f32) {
    match crate::dungeon::here() {
        Some((d, _)) => plan_project(d, x, y, side()),
        None => project(x, y, side()),
    }
}

/// Inverse of [`project`] (centre of the pixel grid cell).
pub fn unproject(px: f32, py: f32, size: f32) -> (f32, f32) {
    let f = |p: f32| (p / size) * 2.0 * WORLD_BOUNDS - WORLD_BOUNDS;
    (f(px), f(py))
}

/// Offset of the arrow's nose from its centre for a facing angle (the sim's
/// `rot` is `atan2(dy, dx)` in world space, which maps straight onto the map).
pub fn nose_offset(rot: f32, len: f32) -> (f32, f32) {
    (rot.cos() * len, rot.sin() * len)
}

/// Map colour for a terrain sample: water, then low green to high rock.
pub fn terrain_rgb(height: f32, lo: f32, hi: f32, water: Option<f32>) -> [u8; 3] {
    if water.is_some_and(|w| height < w) {
        return [38, 70, 110];
    }
    let t = if hi > lo { ((height - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.5 };
    let lerp = |a: f32, b: f32, t: f32| (a + (b - a) * t) as u8;
    if t < 0.6 {
        let k = t / 0.6;
        [lerp(52.0, 112.0, k), lerp(78.0, 104.0, k), lerp(44.0, 62.0, k)]
    } else {
        let k = (t - 0.6) / 0.4;
        [lerp(112.0, 190.0, k), lerp(104.0, 184.0, k), lerp(62.0, 176.0, k)]
    }
}

/// Render the act's heightfield to a small image.
pub fn terrain_image(act: Act) -> Image {
    let n = TEX as usize;
    let mut heights = vec![0.0f32; n * n];
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for j in 0..n {
        for i in 0..n {
            let (x, y) = unproject(i as f32 + 0.5, j as f32 + 0.5, TEX as f32);
            let h = terrain_height(act, x, y);
            heights[j * n + i] = h;
            lo = lo.min(h);
            hi = hi.max(h);
        }
    }
    let water = water_level(act);
    let mut data = Vec::with_capacity(n * n * 4);
    for h in heights {
        let [r, g, b] = terrain_rgb(h, lo, hi, water);
        data.extend_from_slice(&[r, g, b, 255]);
    }
    Image::new(
        Extent3d { width: TEX, height: TEX, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// What a quest pin says.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub x: f32,
    pub y: f32,
    /// True: ready to hand in here ("?"). False: objective here ("!").
    pub ready: bool,
    pub label: String,
}

/// Where the authored quest givers stand, relative to the act's inn.
pub fn giver_pos(giver: &str) -> (f32, f32) {
    match giver {
        "elder" => (90.0, 0.0),
        "wanderer" => (-70.0, 110.0),
        "seer" => (260.0, -170.0),
        "jabal" => (0.0, -220.0),
        "sentinel" => (simw::GATE_OF_EDEN.x + 60.0, simw::GATE_OF_EDEN.y - 40.0),
        _ => (0.0, 0.0),
    }
}

/// Pins for the active quests that point somewhere in `act`.
pub fn quest_pins(sheet: &CharacterSheet, act: Act) -> Vec<Pin> {
    let mut out = Vec::new();
    for id in sheet.quests.keys() {
        let Some(def) = quests::quest(id) else { continue };
        let ready = questlog::complete(def, sheet);
        let title = questgen::title(id);
        let anchor_pin = |key: &str, ready: bool| -> Option<Pin> {
            if key == "inn" {
                return (def.act == act).then(|| Pin { x: 0.0, y: 0.0, ready, label: title.clone() });
            }
            questgen::anchor_by_key(key).filter(|a| a.act == act).map(|a| Pin { x: a.pos.x, y: a.pos.y, ready, label: title.clone() })
        };
        match (questgen::gen_quest(id), def.objective) {
            (Some(_), Objective::Deliver { to, .. }) => out.extend(anchor_pin(to, true)),
            (Some(_), Objective::Explore { place }) if !ready => out.extend(anchor_pin(place, false)),
            (Some(g), _) => out.extend(anchor_pin(questgen::anchors()[g.anchor].key, ready)),
            (None, _) if def.act == act => {
                if ready {
                    let (x, y) = giver_pos(def.giver);
                    out.push(Pin { x, y, ready: true, label: title.clone() });
                } else {
                    // Single-spawn authored objectives have a fixed POI home
                    // (`questgen::quest_home`, CONTENT_0.8); pin it so players
                    // can locate targets on the world map.
                    let tag = match def.objective {
                        Objective::Kill { target, .. } => Some(target),
                        Objective::Collect { source, .. } => Some(source),
                        _ => None,
                    };
                    if let Some((place, pos)) = tag.and_then(|t| questgen::quest_home(act, t)) {
                        out.push(Pin {
                            x: pos.x,
                            y: pos.y,
                            ready: false,
                            label: format!("{title} (near {place})"),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[derive(Component)]
pub(crate) enum MapMark {
    Player,
    Nose,
}

fn act_title(act: Act) -> &'static str {
    match act {
        Act::Eden => "Eden and Nod",
        Act::Hermon => "The Hermon Range",
        Act::Nephilim => "The Nephilim Wastes",
        Act::Enoch => "The Sprawl of Enoch",
        Act::Flood => "The Abyssal Basins",
    }
}

/// A square marker centred on a world position, with a hover name.
fn dot(m: &mut ChildBuilder, x: f32, y: f32, size: f32, color: Color, round: bool, tip: String) {
    let (px, py) = place(x, y);
    let mut e = m.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(px - size / 2.0),
            top: Val::Px(py - size / 2.0),
            width: Val::Px(size),
            height: Val::Px(size),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(color),
        BorderColor(Color::srgba(0.0, 0.0, 0.0, 0.8)),
        Interaction::default(),
        Blocks,
        Tip(tip),
    ));
    if round {
        e.insert(BorderRadius::MAX);
    }
}

/// A text glyph centred on a world position.
fn glyph(m: &mut ChildBuilder, x: f32, y: f32, s: &str, size: f32, color: Color, tip: String) {
    let (px, py) = project(x, y, side());
    m.spawn((
        Text::new(s),
        TextFont { font_size: size, ..default() },
        TextColor(color),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(px - size * 0.3),
            top: Val::Px(py - size * 0.55),
            ..default()
        },
        Interaction::default(),
        Blocks,
        Tip(tip),
    ));
}

/// A cartoon quest badge (round gold bubble, brown ink outline and glyph),
/// matching the "!"/"?" markers floating over givers in the world.
fn quest_badge(m: &mut ChildBuilder, x: f32, y: f32, s: &str, ready: bool, tip: String) {
    let (px, py) = project(x, y, side());
    let size = 20.0;
    let fill = if ready { Color::srgb(1.0, 0.90, 0.25) } else { Color::srgb(1.0, 0.78, 0.10) };
    let ink = Color::srgb(0.32, 0.15, 0.03);
    m.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(px - size / 2.0),
            top: Val::Px(py - size / 2.0),
            width: Val::Px(size),
            height: Val::Px(size),
            border: UiRect::all(Val::Px(2.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(fill),
        BorderColor(ink),
        BorderRadius::MAX,
        Interaction::default(),
        Blocks,
        Tip(tip),
    ))
    .with_children(|b| {
        b.spawn((Text::new(s), TextFont { font_size: 14.0, ..default() }, TextColor(ink)));
    });
}

fn label(m: &mut ChildBuilder, x: f32, y: f32, s: &str, color: Color) {
    let (px, py) = place(x, y);
    m.spawn((
        Text::new(s),
        TextFont { font_size: 10.0, ..default() },
        TextColor(color),
        TextLayout::new_with_no_wrap(),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px((px + 7.0).min(side() - 6.0 * s.len() as f32).max(0.0)),
            top: Val::Px(py - 6.0),
            ..default()
        },
    ));
}

/// The player: a dot and a nose showing the facing.
fn player_marks(m: &mut ChildBuilder, x: f32, y: f32, rot: f32) {
    let (px, py) = place(x, y);
    let (nx, ny) = nose_offset(rot, 8.0);
    for (cx, cy, size, kind) in [(px + nx, py + ny, 6.0, MapMark::Nose), (px, py, 11.0, MapMark::Player)] {
        m.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(cx - size / 2.0),
                top: Val::Px(cy - size / 2.0),
                width: Val::Px(size),
                height: Val::Px(size),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.25, 1.0, 0.35)),
            BorderColor(Color::BLACK),
            BorderRadius::MAX,
            kind,
        ));
    }
}

/// The plan of the dungeon you are standing in.
fn build_plan(p: &mut ChildBuilder, ctx: &Ctx, d: &Dungeon, down: u8) {
    let (lo, hi) = d.levels;
    text(p, format!("{} - levels {lo}-{hi}, 1 to 5 players", d.name), 12.0, TEXT_DIM);
    p.spawn((
        Node { width: Val::Px(side()), height: Val::Px(side()), overflow: Overflow::clip(), ..default() },
        BackgroundColor(Color::srgb(0.075, 0.07, 0.065)),
    ))
    .with_children(|m| {
        let (_, k) = plan_fit(d, side());
        // Outlines first, then floors, so rooms that meet read as one space.
        for (grow, wall) in [(3.0, true), (0.0, false)] {
            for f in d.floors {
                let shut = f.gate & !down != 0;
                let (px, py) = plan_project(d, f.at.x, f.at.y, side());
                let (w, h) = (f.half.x * 2.0 * k + grow * 2.0, f.half.y * 2.0 * k + grow * 2.0);
                let c = match (wall, shut) {
                    (true, _) => Color::srgb(0.46, 0.38, 0.25),
                    (false, true) => Color::srgb(0.34, 0.13, 0.10),
                    (false, false) => Color::srgb(0.27, 0.25, 0.22),
                };
                let mut e = m.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(px - w * 0.5),
                        top: Val::Px(py - h * 0.5),
                        width: Val::Px(w),
                        height: Val::Px(h),
                        ..default()
                    },
                    BackgroundColor(c),
                ));
                if shut && !wall {
                    let holders: Vec<&str> =
                        d.bosses.iter().enumerate().filter(|(i, _)| f.gate & !down & (1 << i) != 0).map(|(_, b)| b.name).collect();
                    e.insert((Interaction::default(), Blocks, Tip(format!("Sealed until you defeat {}", holders.join(" and ")))));
                }
            }
        }
        let t = d.threshold();
        dot(m, t.x, t.y, 13.0, GOLD, false, "Threshold - the way out".into());
        label(m, t.x, t.y, "Way out", GOLD);
        for (i, b) in d.bosses.iter().enumerate() {
            let at = d.floors[b.room].at;
            let dead = down & (1 << i) != 0;
            let c = if dead { Color::srgb(0.45, 0.45, 0.45) } else { Color::srgb(0.95, 0.28, 0.20) };
            let line = if dead { format!("{} (defeated)", b.name) } else { b.name.to_string() };
            dot(m, at.x, at.y, 15.0, c, true, line.clone());
            // Under the marker, centred, so long names stay on the map.
            let (px, py) = place(at.x, at.y);
            m.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px((px - 100.0).clamp(0.0, side() - 200.0)),
                    top: Val::Px(py + 10.0),
                    width: Val::Px(200.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
            ))
            .with_children(|n| {
                n.spawn((
                    Text::new(line),
                    TextFont { font_size: 11.0, ..default() },
                    TextColor(c.mix(&Color::WHITE, 0.45)),
                    TextLayout::new_with_justify(JustifyText::Center),
                ));
            });
        }
        let (x, y, rot) = ctx.st.me.unwrap_or((t.x, t.y, 0.0));
        player_marks(m, x, y, rot);
    });
    text(p, "Green you | Gold way out | Red boss | Dark red sealed door\nF at the threshold leaves. The dungeon keeps your progress for 10 minutes.", 10.0, TEXT_DIM);
}

pub(crate) fn build(p: &mut ChildBuilder, ctx: &Ctx) {
    if let Some((d, down)) = crate::dungeon::here() {
        return build_plan(p, ctx, d, down);
    }
    let s = ctx.sheet;
    let act = ctx.act;
    let (lo, hi) = antediluvia_sim::mobs::act_band(act);
    text(p, format!("{} - levels {lo}-{hi}", act_title(act)), 12.0, TEXT_DIM);
    let mut map = p.spawn((
        Node { width: Val::Px(side()), height: Val::Px(side()), overflow: Overflow::clip(), ..default() },
        BackgroundColor(Color::srgb(0.20, 0.26, 0.18)),
    ));
    map.with_children(|m| {
        if let Some(bg) = ctx.map_bg.clone() {
            m.spawn((
                ImageNode::new(bg),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(side()),
                    height: Val::Px(side()),
                    ..default()
                },
            ));
        }
        // Enemy capitals: a translucent disc the size of the PvP ground.
        for z in simw::pvp_zones(act) {
            let (px, py) = project(z.x, z.y, side());
            let r = z.radius / (2.0 * WORLD_BOUNDS) * side();
            let own = s.faction.as_deref() == Some(z.faction.as_str());
            let c = if own { Color::srgba(0.3, 0.7, 0.3, 0.28) } else { Color::srgba(0.85, 0.2, 0.15, 0.30) };
            m.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(px - r),
                    top: Val::Px(py - r),
                    width: Val::Px(r * 2.0),
                    height: Val::Px(r * 2.0),
                    ..default()
                },
                BackgroundColor(c),
                BorderRadius::MAX,
                Interaction::default(),
                Tip(format!("{} - {} capital{}", z.name, super::pretty(&z.faction), if own { "" } else { " (flags you for PvP)" })),
            ));
        }
        // Caves and points of interest.
        for c in caves::caves_for_act(act) {
            let known = s.discovered.iter().any(|d| *d == c.name);
            let tip = if known { format!("{} (cave)", c.name) } else { "Unexplored cave".to_string() };
            dot(m, c.x, c.y, 8.0, if known { Color::srgb(0.55, 0.40, 0.28) } else { Color::srgb(0.25, 0.20, 0.16) }, false, tip);
        }
        for poi in pois::pois_for_act(act) {
            let known = s.discovered.iter().any(|d| *d == poi.name);
            let tip = if known { poi.name.clone() } else { "Undiscovered place".to_string() };
            dot(m, poi.x, poi.y, 7.0, if known { Color::srgb(0.90, 0.82, 0.60) } else { Color::srgb(0.30, 0.30, 0.30) }, true, tip);
        }
        // Graveyards.
        for (name, pos) in travel::graveyards(act) {
            glyph(m, pos.x, pos.y, "+", 16.0, Color::srgb(0.88, 0.88, 0.95), format!("Graveyard: {name}"));
        }
        // Flight masters (the inn's is drawn as the inn).
        for n in travel::flight_nodes().iter().filter(|n| n.act == act && !n.inn) {
            let known = travel::node_known(s, n);
            let c = if known { Color::srgb(0.45, 0.85, 1.0) } else { Color::srgb(0.30, 0.42, 0.50) };
            dot(m, n.pos.x, n.pos.y, 11.0, c, false, format!("Flight master: {}{}", n.name, if known { "" } else { " (not yet discovered)" }));
            if known {
                label(m, n.pos.x, n.pos.y, n.name, c);
            }
        }
        for d in dungeons::DUNGEONS.iter().filter(|d| d.act == act) {
            let (lo, hi) = d.levels;
            let c = Color::srgb(0.80, 0.50, 0.95);
            dot(m, d.at.x, d.at.y, 13.0, c, false, format!("Dungeon: {} (levels {lo}-{hi}, 1 to 5 players)", d.name));
            label(m, d.at.x, d.at.y, d.name, c);
        }
        dot(m, 0.0, 0.0, 13.0, GOLD, false, format!("{} - vendor, bank, flight master", travel::inn_name(act)));
        // Label below the marker so the player's arrow (usually near the
        // inn early on) does not sit on the text.
        label(m, -60.0, 190.0, travel::inn_name(act), GOLD);
        // Quest pins.
        for pin in quest_pins(s, act) {
            let g = if pin.ready { "?" } else { "!" };
            // Lifted off the spot (like a pin) so the player's arrow or a
            // place marker underneath stays visible.
            let lift = 14.0 / side() * 2.0 * WORLD_BOUNDS;
            quest_badge(m, pin.x, pin.y - lift, g, pin.ready, format!("{}{}", pin.label, if pin.ready { " - hand in here" } else { "" }));
        }
        let (x, y, rot) = ctx.st.me.unwrap_or((s.x, s.y, 0.0));
        player_marks(m, x, y, rot);
    });
    text(
        p,
        format!(
            "Green you | Gold inn | Tan place ({} found) | Brown cave | Blue flight master | Violet dungeon\n+ graveyard | ! and ? quests | Red disc enemy capital | hover for names",
            s.discovered.len()
        ),
        10.0,
        TEXT_DIM,
    );
}

/// Keep the player's arrow current while the map is open.
pub(crate) fn update_player(st: Res<super::WinState>, mut q: Query<(&MapMark, &mut Node)>) {
    let Some((x, y, rot)) = st.me else { return };
    let (px, py) = place(x, y);
    let (nx, ny) = nose_offset(rot, 8.0);
    for (mark, mut node) in &mut q {
        let (cx, cy, size) = match mark {
            MapMark::Player => (px, py, 11.0),
            MapMark::Nose => (px + nx, py + ny, 6.0),
        };
        let (l, t) = (Val::Px(cx - size / 2.0), Val::Px(cy - size / 2.0));
        if node.left != l || node.top != t {
            node.left = l;
            node.top = t;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_maps_the_world_square_onto_the_picture() {
        assert_eq!(project(0.0, 0.0, 600.0), (300.0, 300.0));
        assert_eq!(project(-WORLD_BOUNDS, -WORLD_BOUNDS, 600.0), (0.0, 0.0));
        assert_eq!(project(WORLD_BOUNDS, WORLD_BOUNDS, 600.0), (600.0, 600.0));
        // North (-y) is up, east (+x) is right.
        assert!(project(0.0, -1000.0, 600.0).1 < 300.0);
        assert!(project(1000.0, 0.0, 600.0).0 > 300.0);
        // Out-of-bounds positions clamp to the edge.
        assert_eq!(project(99_999.0, -99_999.0, 600.0), (600.0, 0.0));
    }

    #[test]
    fn every_dungeon_plan_fits_its_map() {
        for d in &dungeons::DUNGEONS {
            for f in d.floors {
                for c in [f.at - f.half, f.at + f.half] {
                    let (x, y) = plan_project(d, c.x, c.y, MAP_PX);
                    assert!((0.0..=MAP_PX).contains(&x) && (0.0..=MAP_PX).contains(&y), "{}: {x},{y}", d.id);
                }
            }
        }
    }

    #[test]
    fn unproject_inverts_project() {
        for (x, y) in [(0.0, 0.0), (1234.0, -2500.0), (-3000.0, 3599.0)] {
            let (px, py) = project(x, y, MAP_PX);
            let (bx, by) = unproject(px, py, MAP_PX);
            assert!((bx - x).abs() < 0.01 && (by - y).abs() < 0.01, "{x},{y} -> {bx},{by}");
        }
    }

    #[test]
    fn nose_points_along_the_facing() {
        let (x, y) = nose_offset(0.0, 8.0);
        assert!((x - 8.0).abs() < 1e-4 && y.abs() < 1e-4, "rot 0 faces +x (east)");
        let (x, y) = nose_offset(-std::f32::consts::FRAC_PI_2, 8.0);
        assert!(x.abs() < 1e-4 && (y + 8.0).abs() < 1e-4, "rot -90deg faces -y (north, up)");
    }

    #[test]
    fn terrain_colours() {
        assert_eq!(terrain_rgb(-30.0, -40.0, 100.0, Some(-16.0)), [38, 70, 110], "below the water table is water");
        let low = terrain_rgb(-10.0, -40.0, 100.0, Some(-16.0));
        let high = terrain_rgb(100.0, -40.0, 100.0, None);
        assert!(low[1] > low[0] && low[1] > low[2], "lowland is green: {low:?}");
        assert!(high.iter().all(|c| *c > 150), "peaks are pale: {high:?}");
        assert_eq!(terrain_rgb(5.0, 5.0, 5.0, None).len(), 3); // flat map does not divide by zero
    }

    #[test]
    fn terrain_picture_has_the_right_size() {
        let img = terrain_image(Act::Eden);
        assert_eq!(img.data.len(), (TEX * TEX * 4) as usize);
    }

    #[test]
    fn pins_point_at_board_quests_in_this_act_only() {
        let mut s = antediluvia_sim::world::new_character("Tester");
        let g = questgen::generated().iter().find(|g| matches!(g.def.objective, Objective::Kill { .. })).unwrap();
        let a = &questgen::anchors()[g.anchor];
        s.quests.insert(g.def.id.into(), 0);
        let pins = quest_pins(&s, a.act);
        assert_eq!(pins.len(), 1);
        assert!(!pins[0].ready);
        assert_eq!((pins[0].x, pins[0].y), (a.pos.x, a.pos.y));
        let other = Act::ALL.into_iter().find(|x| *x != a.act).unwrap();
        assert!(quest_pins(&s, other).is_empty());
        // Finished: the same pin turns into a hand-in.
        s.quests.insert(g.def.id.into(), g.def.objective.count());
        assert!(quest_pins(&s, a.act)[0].ready);
    }

    #[test]
    fn pins_point_at_single_spawn_authored_quest_homes() {
        let mut s = antediluvia_sim::world::new_character("Tester");
        let (def, home_name, home_pos) = quests::QUESTS
            .iter()
            .find_map(|q| {
                let tag = match q.objective {
                    Objective::Kill { target, .. } => target,
                    Objective::Collect { source, .. } => source,
                    _ => return None,
                };
                questgen::quest_home(q.act, tag).map(|(name, pos)| (q, name, pos))
            })
            .expect("at least one authored quest has a fixed quest_home");
        s.quests.insert(def.id.into(), 0);
        let pins = quest_pins(&s, def.act);
        assert_eq!(pins.len(), 1);
        assert!(!pins[0].ready);
        assert_eq!((pins[0].x, pins[0].y), (home_pos.x, home_pos.y));
        assert!(pins[0].label.contains(home_name), "label should name home POI: {:?}", pins[0].label);
        // Once complete, the pin switches to the giver hand-in.
        match def.objective {
            Objective::Collect { item, count, .. } => {
                for _ in 0..count {
                    s.inventory.push(item.to_string());
                }
            }
            _ => {
                s.quests.insert(def.id.into(), def.objective.count());
            }
        }
        let done_pins = quest_pins(&s, def.act);
        assert_eq!(done_pins.len(), 1);
        assert!(done_pins[0].ready);
        assert_eq!((done_pins[0].x, done_pins[0].y), giver_pos(def.giver));
    }
}
