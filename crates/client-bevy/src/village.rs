// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
// https://batesai.org · help@batesai.org
//! Villages, towns and capital cities (v0.12).
//!
//! Until this module the world had one tavern at each zone entry and no
//! other buildings at all. This generates every settlement procedurally:
//!
//! - a village ringed around each act's inn (a walled town for Enoch),
//! - a hamlet at every "Outpost" landmark and a field of ruins at every
//!   "Ruin" landmark,
//! - a camp at the Gate of Eden where new characters arrive,
//! - and the two faction capitals of every act (Sethite at (-2400,-2400),
//!   Cainite at (2400,2400), the same circles `pvp_zones.json` flags):
//!   curtain wall, towers, a gatehouse that faces the inn, a keep or temple,
//!   a market plaza and streets of houses.
//!
//! Every building is ONE merged mesh in local space with its colour in vertex
//! attributes (the shared prop material), so a building costs one draw like a
//! landmark prop. A seed drives footprint, storeys, roof form, chimneys,
//! windows, timbering and palette, so no two houses in the world match.
//!
//! The server knows nothing about buildings (it never has about scenery):
//! `colliders` gives the client discs to stop the player walking through
//! walls, the same way trees and rocks already block.

use antediluvia_protocol::Act;
use bevy::prelude::*;

use crate::propgen::{h01, rng, Builder, Rgba};
use crate::terrain::{road_dist, terrain_height, water_level};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    House,
    Longhouse,
    Tower,
    Temple,
    Keep,
    Well,
    Stall,
    Ruin,
    WallSeg,
    WallTower,
    Gatehouse,
}

/// Material look of a settlement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Style {
    /// Whitewash and dark timber under thatch (Eden).
    Timber,
    /// Grey fieldstone under slate (Hermon).
    Fieldstone,
    /// Mud brick with flat roofs and parapets (the Nephilim wastes).
    Mudbrick,
    /// Dressed ashlar under red tile (Enoch, the city act).
    Ashlar,
    /// Tarred planks on stone footings under moss-dark shingle (the Flood).
    Plank,
    /// Sethite capitals: pale limestone, blue and gold.
    Sethite,
    /// Cainite capitals: dark basalt, iron and red.
    Cainite,
}

#[derive(Clone, Debug)]
pub struct Building {
    pub kind: Kind,
    pub style: Style,
    pub seed: u64,
    pub x: f32,
    pub z: f32,
    /// Floor height (world y of the local origin).
    pub y: f32,
    /// How far the stone footing reaches below the floor, to meet the
    /// ground on a slope instead of floating over it.
    pub plinth: f32,
    pub yaw: f32,
    /// Footprint: full width (local x) and depth (local z).
    pub w: f32,
    pub d: f32,
}

impl Building {
    /// Bounding-circle radius on the ground plane.
    pub fn radius(&self) -> f32 {
        (self.w * self.w + self.d * self.d).sqrt() * 0.5
    }
}

pub const SETHITE_CAPITAL: Vec2 = Vec2::new(-2400.0, -2400.0);
pub const CAINITE_CAPITAL: Vec2 = Vec2::new(2400.0, 2400.0);
/// Curtain-wall radius of a capital.
pub const CAPITAL_WALL: f32 = 520.0;
const EDEN_GATE: Vec2 = Vec2::new(2950.0, 0.0);
/// NPC offsets around the zone entry (sim `world.rs`): keep houses off them.
const HUB_NPCS: [(f32, f32); 7] =
    [(90.0, 0.0), (-70.0, 110.0), (260.0, -170.0), (40.0, -120.0), (-160.0, -60.0), (-250.0, 150.0), (0.0, -220.0)];

fn base_style(act: Act) -> Style {
    match act {
        Act::Eden => Style::Timber,
        Act::Hermon => Style::Fieldstone,
        Act::Nephilim => Style::Mudbrick,
        Act::Enoch => Style::Ashlar,
        Act::Flood => Style::Plank,
    }
}

fn act_index(act: Act) -> u64 {
    Act::ALL.iter().position(|a| *a == act).unwrap_or(0) as u64
}

/// Hub village radius around the zone entry, per act.
fn hub_radius(act: Act) -> f32 {
    if act == Act::Enoch {
        860.0
    } else {
        640.0
    }
}

/// Ground the procedural scatter (rocks, landforms, props) must keep clear,
/// so towns read as towns. POI hamlets sit inside the POI clearance already.
pub fn is_settled(act: Act, x: f32, z: f32) -> bool {
    let p = Vec2::new(x, z);
    p.length() < hub_radius(act) + 40.0
        || p.distance(SETHITE_CAPITAL) < CAPITAL_WALL + 90.0
        || p.distance(CAINITE_CAPITAL) < CAPITAL_WALL + 90.0
        || (act == Act::Eden && p.distance(EDEN_GATE) < 420.0)
}

/// Same as `is_settled`, by act index (what `formations::act_sites` has).
pub fn is_settled_idx(act_idx: u64, x: f32, z: f32) -> bool {
    is_settled(Act::ALL[(act_idx as usize) % Act::ALL.len()], x, z)
}

// ---------------------------------------------------------------------------
// Placement
// ---------------------------------------------------------------------------

struct Planner {
    act: Act,
    out: Vec<Building>,
    /// Steepest footing `ring` accepts (capitals allow more).
    drop_limit: f32,
}

impl Planner {
    /// Settle a footprint on the terrain: floor at the highest corner, a
    /// footing down to the lowest. None if it is too steep or under water.
    fn settle(&self, x: f32, z: f32, yaw: f32, w: f32, d: f32, max_drop: f32) -> Option<(f32, f32)> {
        let (s, c) = yaw.sin_cos();
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        for (lx, lz) in [(0.0, 0.0), (-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            let (lx, lz) = (lx * w, lz * d);
            let wx = x + lx * c + lz * s;
            let wz = z - lx * s + lz * c;
            let h = terrain_height(self.act, wx, wz);
            lo = lo.min(h);
            hi = hi.max(h);
        }
        if hi - lo > max_drop {
            return None;
        }
        if let Some(wl) = water_level(self.act) {
            if lo < wl + 4.0 {
                return None;
            }
        }
        Some((hi - 1.0, hi - lo + 14.0))
    }

    fn clear(&self, x: f32, z: f32, r: f32) -> bool {
        self.out.iter().all(|b| {
            // Bounding circles overstate a rectangle; 0.82 lets streets close
            // up without walls touching (the tests check 0.7).
            let gap = if matches!(b.kind, Kind::WallSeg | Kind::WallTower | Kind::Gatehouse) { 18.0 } else { 14.0 };
            Vec2::new(b.x, b.z).distance(Vec2::new(x, z)) > (b.radius() + r) * 0.82 + gap
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn try_add(&mut self, kind: Kind, style: Style, seed: u64, x: f32, z: f32, yaw: f32, w: f32, d: f32, max_drop: f32) -> bool {
        let r = (w * w + d * d).sqrt() * 0.5;
        if !self.clear(x, z, r) || on_arena(self.act, x, z, r) {
            return false;
        }
        let Some((y, plinth)) = self.settle(x, z, yaw, w, d, max_drop) else { return false };
        self.out.push(Building { kind, style, seed, x, z, y, plinth, yaw, w, d });
        true
    }

    /// Scatter `count` buildings in the ring `r0..r1` around `c`, doors
    /// facing the centre, skipping spots `avoid` rejects.
    #[allow(clippy::too_many_arguments)]
    fn ring(
        &mut self,
        c: Vec2,
        r0: f32,
        r1: f32,
        count: usize,
        seed: u64,
        style: Style,
        pick: &dyn Fn(u64) -> (Kind, f32, f32),
        avoid: &dyn Fn(f32, f32, f32) -> bool,
    ) {
        let mut placed = 0;
        for t in 0..count as u64 * 30 {
            if placed >= count {
                break;
            }
            let s = seed.wrapping_mul(31).wrapping_add(t * 7907);
            let ang = h01(s ^ 0xA1) * std::f32::consts::TAU;
            let rad = r0 + h01(s ^ 0xA2) * (r1 - r0);
            let (x, z) = (c.x + ang.cos() * rad, c.y + ang.sin() * rad);
            let (kind, w, d) = pick(s);
            let r = (w * w + d * d).sqrt() * 0.5;
            if avoid(x, z, r) {
                continue;
            }
            // Door (local +z) toward the centre, with a little irregularity.
            let yaw = (c.x - x).atan2(c.y - z) + (h01(s ^ 0xA3) - 0.5) * 0.35;
            if self.try_add(kind, style, s, x, z, yaw, w, d, self.drop_limit) {
                placed += 1;
            }
        }
    }
}

/// Relic of Seth arena fields (Nephilim) stay open ground.
fn on_arena(act: Act, x: f32, z: f32, r: f32) -> bool {
    use antediluvia_sim::battleground::{altar, ARENA_ACT, FIELD_HALF_X, FIELD_HALF_Y};
    if act != ARENA_ACT {
        return false;
    }
    (0..16).any(|slot| {
        let c = altar(slot);
        (x - c.x).abs() < FIELD_HALF_X + r + 40.0 && (z - c.y).abs() < FIELD_HALF_Y + r + 40.0
    })
}

/// Every building in an act, from the shared POI table (what the zone
/// spawns, and what the server's collision table is built from).
pub fn buildings_for(act: Act) -> Vec<Building> {
    let named: Vec<(f32, f32, &str)> =
        antediluvia_sim::pois::pois_for_act(act).map(|p| (p.x, p.y, p.name.as_str())).collect();
    act_buildings(act, &named)
}

/// World-space collision discs of every building in every act, in the
/// format the server embeds (`sim/data/building_discs.bin`).
pub fn world_discs() -> Vec<antediluvia_sim::buildings::Disc> {
    let mut out = Vec::new();
    for (ai, act) in Act::ALL.iter().enumerate() {
        for b in buildings_for(*act) {
            let (s, c) = b.yaw.sin_cos();
            for (lx, lz, r) in colliders(&b) {
                let pos = Vec2::new(b.x + lx * c + lz * s, b.z - lx * s + lz * c);
                // Round so the file is stable across float noise.
                let q = |v: f32| (v * 16.0).round() / 16.0;
                out.push(antediluvia_sim::buildings::Disc { act: ai as u8, pos: Vec2::new(q(pos.x), q(pos.y)), r: q(r) });
            }
        }
    }
    out
}

/// A seeded house footprint for a style: (kind, width, depth).
fn house_pick(style: Style) -> impl Fn(u64) -> (Kind, f32, f32) {
    move |s: u64| {
        let roll = h01(s ^ 0xB0);
        let big = matches!(style, Style::Ashlar | Style::Sethite | Style::Cainite);
        if roll < 0.14 {
            (Kind::Longhouse, rng(s, 0xB1, 190.0, 250.0), rng(s, 0xB2, 92.0, 118.0))
        } else if roll < 0.2 {
            (Kind::Tower, 74.0, 74.0)
        } else {
            let k = if big { 1.15 } else { 1.0 };
            (Kind::House, rng(s, 0xB3, 104.0, 160.0) * k, rng(s, 0xB4, 90.0, 136.0) * k)
        }
    }
}

/// Every building in an act.
pub fn act_buildings(act: Act, pois: &[(f32, f32, &str)]) -> Vec<Building> {
    let ai = act_index(act);
    let style = base_style(act);
    let mut p = Planner { act, out: Vec::new(), drop_limit: 70.0 };

    // 1. Hub village around the inn. Keep off the NPCs, the road east, the
    //    tavern set and the inn ring (the flat glade is the sanctuary).
    let road_clear = |x: f32, z: f32, r: f32| road_dist(x, z) < crate::terrain::ROAD_HALF_WIDTH + 30.0 + r;
    let npc_clear = |x: f32, z: f32, r: f32| HUB_NPCS.iter().any(|(nx, nz)| Vec2::new(x - nx, z - nz).length() < r + 70.0);
    let hub_r = hub_radius(act);
    // Whoever comes to the inn looks north at it from about z = 505: keep
    // that wedge open, so the first sight of a village is not a roof.
    let in_view = |x: f32, z: f32, r: f32| z > 0.0 && z < 560.0 && x.abs() - r < 0.66 * (540.0 - z);
    let hub_avoid = |x: f32, z: f32, r: f32| road_clear(x, z, r) || npc_clear(x, z, r) || in_view(x, z, r);
    // A well and two stalls on the green first, none of them between the
    // inn and the camera that somebody arriving looks through.
    p.try_add(Kind::Well, style, ai * 11 + 1, 90.0, -215.0, 0.4, 34.0, 34.0, 40.0);
    p.try_add(Kind::Stall, style, ai * 11 + 2, 262.0, 150.0, 2.2, 58.0, 44.0, 40.0);
    p.try_add(Kind::Stall, style, ai * 11 + 3, -210.0, -190.0, 0.9, 58.0, 44.0, 40.0);
    let (n_inner, n_outer) = if act == Act::Enoch { (12, 20) } else { (9, 11) };
    p.ring(Vec2::ZERO, 320.0, 470.0, n_inner, ai * 1_000 + 17, style, &house_pick(style), &hub_avoid);
    p.ring(Vec2::ZERO, 470.0, hub_r - 60.0, n_outer, ai * 1_000 + 29, style, &house_pick(style), &hub_avoid);
    if act == Act::Enoch {
        // The city act gets watchtowers on the edge of town.
        for i in 0..4u64 {
            let a = 0.6 + i as f32 * std::f32::consts::FRAC_PI_2;
            let (x, z) = (a.cos() * (hub_r - 20.0), a.sin() * (hub_r - 20.0));
            if !road_clear(x, z, 40.0) {
                p.try_add(Kind::WallTower, Style::Ashlar, 900 + i, x, z, a, 64.0, 64.0, 120.0);
            }
        }
    }

    // 2. Camp at the Gate of Eden (west side; the Flaming Boundary is east).
    if act == Act::Eden {
        let gate_avoid = |x: f32, z: f32, r: f32| {
            road_clear(x, z, r) || x > EDEN_GATE.x + 120.0 || Vec2::new(x - 3010.0, z + 40.0).length() < r + 80.0
        };
        p.ring(EDEN_GATE, 250.0, 380.0, 6, 4_242, Style::Timber, &house_pick(Style::Timber), &gate_avoid);
    }

    // 3. Hamlets at outposts, ruin fields at ruins.
    for (i, (px, pz, name)) in pois.iter().enumerate() {
        let c = Vec2::new(*px, *pz);
        if is_settled(act, c.x, c.y) {
            continue;
        }
        let lname = name.to_ascii_lowercase();
        let s = ai * 50_000 + i as u64 * 131;
        let none = |_: f32, _: f32, _: f32| false;
        if lname.contains("outpost") || lname.contains("fortified") {
            p.ring(c, 150.0, 250.0, 4, s, style, &house_pick(style), &none);
            let a = h01(s ^ 0x77) * std::f32::consts::TAU;
            p.try_add(Kind::Tower, style, s + 5, c.x + a.cos() * 190.0, c.y + a.sin() * 190.0, a, 74.0, 74.0, 70.0);
        } else if lname.contains("ruin") {
            let pick = |s: u64| (Kind::Ruin, rng(s, 0xC1, 90.0, 150.0), rng(s, 0xC2, 80.0, 130.0));
            p.ring(c, 120.0, 250.0, 5, s, style, &pick, &none);
        }
    }

    // 4. The two capitals.
    for (centre, cap_style, cs) in [(SETHITE_CAPITAL, Style::Sethite, 1u64), (CAINITE_CAPITAL, Style::Cainite, 2u64)] {
        capital(&mut p, centre, cap_style, ai * 10_000_000 + cs * 1_000_003);
    }
    p.out
}

/// Curtain wall, towers, gatehouse, keep/temple, plaza and streets.
fn capital(p: &mut Planner, c: Vec2, style: Style, seed: u64) {
    const SEGMENTS: u32 = 16;
    // The gate faces the inn at the middle of the map.
    let gate_dir = (-c).normalize_or_zero();
    let gate_ang = gate_dir.y.atan2(gate_dir.x);
    let step = std::f32::consts::TAU / SEGMENTS as f32;
    // Rotate the ring so one segment's middle sits exactly on the gate line.
    let a0 = gate_ang - step * 0.5;
    let seg_len = 2.0 * CAPITAL_WALL * (step * 0.5).sin();
    for i in 0..SEGMENTS {
        let a = a0 + step * i as f32;
        let corner = c + Vec2::new(a.cos(), a.sin()) * CAPITAL_WALL;
        let tower = capital_piece(p, Kind::WallTower, style, seed + 100 + i as u64, corner, a, 66.0, 66.0);
        p.out.push(tower);
        let mid_a = a + step * 0.5;
        let mid = c + Vec2::new(mid_a.cos(), mid_a.sin()) * CAPITAL_WALL * (step * 0.5).cos();
        // Wall length along local x, which must run tangent to the circle.
        // yaw = -a - 90° puts local +x along the tangent and local -z outward.
        let yaw = -mid_a - std::f32::consts::FRAC_PI_2;
        let (kind, len) = if i == 0 { (Kind::Gatehouse, seg_len + 40.0) } else { (Kind::WallSeg, seg_len - 40.0) };
        let piece = capital_piece(p, kind, style, seed + 200 + i as u64, mid, yaw, len, 30.0);
        p.out.push(piece);
    }
    // Keep (Cainite) or temple (Sethite) in the centre, door to the gate.
    let face = gate_dir.x.atan2(gate_dir.y);
    let (kind, w, d) = if style == Style::Cainite { (Kind::Keep, 170.0, 170.0) } else { (Kind::Temple, 200.0, 150.0) };
    let keep = capital_piece(p, kind, style, seed + 7, c - gate_dir * 70.0, face, w, d);
    p.out.push(keep);
    // Plaza beside the avenue: a well with market stalls around it.
    let perp = Vec2::new(-gate_dir.y, gate_dir.x);
    for (side, wseed) in [(1.0f32, 8u64), (-1.0, 9)] {
        let plaza = c + gate_dir * 150.0 + perp * side * 110.0;
        let well = capital_piece(p, Kind::Well, style, seed + wseed, plaza, 0.0, 38.0, 38.0);
        p.out.push(well);
        for k in 0..3u64 {
            let a = gate_ang + side * (0.9 + k as f32 * 0.9);
            let at = plaza + Vec2::new(a.cos(), a.sin()) * 70.0;
            let yaw = (plaza.x - at.x).atan2(plaza.y - at.y);
            p.try_add(Kind::Stall, style, seed + 20 + k + wseed * 5, at.x, at.y, yaw, 58.0, 44.0, 60.0);
        }
    }
    // Streets of houses, kept off the avenue from the gate to the keep.
    let avenue = move |x: f32, z: f32, r: f32| {
        let v = Vec2::new(x, z) - c;
        let along = v.dot(gate_dir);
        let across = (v - gate_dir * along).length();
        (along > -40.0 && across < r + 60.0) || v.length() + r > CAPITAL_WALL - 40.0
    };
    // Town houses are narrower than country ones: the walls hold the city in.
    let town = move |s: u64| {
        if h01(s ^ 0xB5) < 0.12 {
            (Kind::Tower, 64.0, 64.0)
        } else {
            (Kind::House, rng(s, 0xB6, 82.0, 116.0), rng(s, 0xB7, 72.0, 100.0))
        }
    };
    p.drop_limit = 110.0;
    p.ring(c, 185.0, 300.0, 12, seed + 31, style, &town, &avenue);
    p.ring(c, 300.0, CAPITAL_WALL - 60.0, 22, seed + 47, style, &town, &avenue);
    p.drop_limit = 70.0;
}

/// A capital piece is placed whatever the slope: walls must close the ring.
#[allow(clippy::too_many_arguments)]
fn capital_piece(p: &Planner, kind: Kind, style: Style, seed: u64, at: Vec2, yaw: f32, w: f32, d: f32) -> Building {
    let (y, plinth) = p
        .settle(at.x, at.y, yaw, w, d, f32::MAX)
        .unwrap_or_else(|| {
            let h = terrain_height(p.act, at.x, at.y);
            (h, 20.0)
        });
    Building { kind, style, seed, x: at.x, z: at.y, y, plinth: plinth.min(260.0), yaw, w, d }
}

// ---------------------------------------------------------------------------
// Palettes
// ---------------------------------------------------------------------------

struct Palette {
    wall: Rgba,
    trim: Rgba,
    roof: Rgba,
    footing: Rgba,
    accent: Rgba,
    window: Rgba,
    door: Rgba,
}

fn shade(c: Rgba, k: f32) -> Rgba {
    [c[0] * k, c[1] * k, c[2] * k, c[3]]
}

fn palette(style: Style, seed: u64) -> Palette {
    let j = |salt: u64| rng(seed, salt, 0.9, 1.08);
    // Lit windows: warm, slightly above the wall tone so they read at dusk.
    let window = [0.72, 0.50, 0.24, 1.0];
    let door = shade([0.24, 0.16, 0.10, 1.0], j(1));
    match style {
        Style::Timber => Palette {
            // Limewash in a few earth tints, so a street isn't one colour.
            wall: shade(
                [[0.80, 0.74, 0.60, 1.0], [0.82, 0.66, 0.52, 1.0], [0.72, 0.70, 0.58, 1.0], [0.84, 0.78, 0.66, 1.0], [0.74, 0.62, 0.44, 1.0]]
                    [(h01(seed ^ 0x3A) * 5.0) as usize % 5],
                j(2),
            ),
            trim: shade([0.22, 0.15, 0.10, 1.0], j(3)),
            roof: shade([0.62, 0.48, 0.22, 1.0], j(4)),
            footing: shade([0.42, 0.40, 0.36, 1.0], j(5)),
            accent: [0.44, 0.16, 0.14, 1.0],
            window,
            door,
        },
        Style::Fieldstone => Palette {
            wall: shade([0.50, 0.50, 0.48, 1.0], j(2)),
            trim: shade([0.26, 0.21, 0.17, 1.0], j(3)),
            roof: shade([0.24, 0.26, 0.30, 1.0], j(4)),
            footing: shade([0.36, 0.35, 0.34, 1.0], j(5)),
            accent: [0.20, 0.30, 0.44, 1.0],
            window,
            door,
        },
        Style::Mudbrick => Palette {
            wall: shade([0.66, 0.52, 0.36, 1.0], j(2)),
            trim: shade([0.40, 0.30, 0.20, 1.0], j(3)),
            roof: shade([0.58, 0.46, 0.32, 1.0], j(4)),
            footing: shade([0.50, 0.40, 0.30, 1.0], j(5)),
            accent: [0.30, 0.42, 0.46, 1.0],
            window: [0.10, 0.08, 0.07, 1.0],
            door,
        },
        Style::Ashlar => Palette {
            wall: shade([0.72, 0.68, 0.60, 1.0], j(2)),
            trim: shade([0.52, 0.48, 0.42, 1.0], j(3)),
            roof: shade([0.56, 0.24, 0.16, 1.0], j(4)),
            footing: shade([0.46, 0.44, 0.40, 1.0], j(5)),
            accent: [0.52, 0.40, 0.14, 1.0],
            window,
            door,
        },
        Style::Plank => Palette {
            wall: shade([0.30, 0.24, 0.19, 1.0], j(2)),
            trim: shade([0.17, 0.13, 0.10, 1.0], j(3)),
            roof: shade([0.22, 0.27, 0.20, 1.0], j(4)),
            footing: shade([0.34, 0.34, 0.33, 1.0], j(5)),
            accent: [0.30, 0.36, 0.40, 1.0],
            window,
            door,
        },
        Style::Sethite => Palette {
            wall: shade([0.84, 0.80, 0.70, 1.0], j(2)),
            trim: shade([0.66, 0.56, 0.30, 1.0], j(3)),
            roof: shade([0.20, 0.32, 0.52, 1.0], j(4)),
            footing: shade([0.60, 0.57, 0.50, 1.0], j(5)),
            accent: [0.18, 0.30, 0.62, 1.0],
            window,
            door,
        },
        Style::Cainite => Palette {
            wall: shade([0.26, 0.24, 0.24, 1.0], j(2)),
            trim: shade([0.18, 0.16, 0.16, 1.0], j(3)),
            roof: shade([0.36, 0.12, 0.10, 1.0], j(4)),
            footing: shade([0.20, 0.19, 0.19, 1.0], j(5)),
            accent: [0.62, 0.14, 0.10, 1.0],
            window: [1.0, 0.46, 0.18, 1.0],
            door: [0.12, 0.10, 0.09, 1.0],
        },
    }
}

// ---------------------------------------------------------------------------
// Geometry helpers (all in building-local space, door on +z)
// ---------------------------------------------------------------------------

fn quad(b: &mut Builder, p: [Vec3; 4], c: Rgba) {
    let base = b.pos.len() as u32;
    for v in p {
        b.pos.push(v.to_array());
        b.col.push(c);
    }
    b.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn tri(b: &mut Builder, p: [Vec3; 3], c: Rgba) {
    let base = b.pos.len() as u32;
    for v in p {
        b.pos.push(v.to_array());
        b.col.push(c);
    }
    b.idx.extend_from_slice(&[base, base + 1, base + 2]);
}

/// Axis-aligned box from its base centre (local, no yaw).
fn abox(b: &mut Builder, base: Vec3, w: f32, h: f32, d: f32, seed: u64, c: Rgba) {
    b.boxy(base, w, h, d, 0.0, seed, c);
}

/// Gable roof over a `w` × `d` block at height `y`, ridge along the longer
/// side, with eaves overhang. Thatch and shingle both read from this.
fn gable_roof(b: &mut Builder, y: f32, w: f32, d: f32, rise: f32, over: f32, c: Rgba, gable_c: Rgba) {
    let along_x = w >= d;
    let (hl, hs) = if along_x { (w * 0.5 + over, d * 0.5 + over) } else { (d * 0.5 + over, w * 0.5 + over) };
    let (gl, gs) = if along_x { (w * 0.5, d * 0.5) } else { (d * 0.5, w * 0.5) };
    // Local frame: L along the ridge, S across it.
    let v = |l: f32, s: f32, yy: f32| if along_x { Vec3::new(l, yy, s) } else { Vec3::new(s, yy, l) };
    let flip = !along_x;
    let ridge = y + rise;
    let eave = y - over * rise / hs.max(1.0);
    let mut q = |pts: [Vec3; 4], cc: Rgba| {
        let pts = if flip { [pts[0], pts[3], pts[2], pts[1]] } else { pts };
        quad(b, pts, cc)
    };
    // Two slopes of overlapping courses, each broken into tiles or bundles a
    // shade apart, so thatch and shingle read as laid rather than as a flat
    // sheet (and their undersides, so the eaves never look hollow).
    let slope = (hs * hs + (ridge - eave).powi(2)).sqrt();
    let courses = (slope / 15.0).round().clamp(3.0, 9.0) as u32;
    let cells = (hl * 2.0 / 26.0).round().clamp(3.0, 12.0) as u32;
    let lift = 2.6;
    for side in [1.0f32, -1.0] {
        for r in 0..courses {
            let (f0, f1) = (r as f32 / courses as f32, (r + 1) as f32 / courses as f32);
            let (s0, y0) = (hs * (1.0 - f0), eave + (ridge - eave) * f0 + lift);
            let (s1, y1) = (hs * (1.0 - f1), eave + (ridge - eave) * f1);
            let stagger = if r % 2 == 0 { 0.0 } else { 0.5 };
            for k in 0..=cells {
                let l = |i: f32| ((i - stagger) / cells as f32 * 2.0 - 1.0).clamp(-1.0, 1.0) * hl;
                let (l0, l1) = (l(k as f32), l(k as f32 + 1.0));
                if l1 - l0 < 0.5 {
                    continue;
                }
                let h = h01(r as u64 * 131 + k as u64 * 17 + (side > 0.0) as u64 * 977 + (w * 8.0) as u64);
                let cc = shade(c, 0.80 + 0.34 * h);
                let (a, z) = if side > 0.0 { (l0, l1) } else { (l1, l0) };
                q([v(a, side * s0, y0), v(z, side * s0, y0), v(z, side * s1, y1), v(a, side * s1, y1)], cc);
                // The butt end of the course, in its own shadow.
                q([v(a, side * s0, y0 - lift), v(z, side * s0, y0 - lift), v(z, side * s0, y0), v(a, side * s0, y0)], shade(cc, 0.5));
            }
        }
    }
    let under = shade(c, 0.55);
    q([v(-hl, hs, eave - 2.0), v(-hl, 0.0, ridge - 2.0), v(hl, 0.0, ridge - 2.0), v(hl, hs, eave - 2.0)], under);
    q([v(hl, -hs, eave - 2.0), v(hl, 0.0, ridge - 2.0), v(-hl, 0.0, ridge - 2.0), v(-hl, -hs, eave - 2.0)], under);
    // Gable ends (wall-coloured triangles at the wall plane).
    let mut t = |pts: [Vec3; 3]| {
        let pts = if flip { [pts[0], pts[2], pts[1]] } else { pts };
        tri(b, pts, gable_c)
    };
    t([v(gl, gs, y), v(gl, -gs, y), v(gl, 0.0, ridge - 1.0)]);
    t([v(-gl, -gs, y), v(-gl, gs, y), v(-gl, 0.0, ridge - 1.0)]);
    // Ridge beam.
    let rb = if along_x { (hl * 2.0, 5.0) } else { (5.0, hl * 2.0) };
    abox(b, Vec3::new(0.0, ridge - 2.0, 0.0), rb.0, 5.0, rb.1, 0x77, shade(c, 0.75));
}

/// Hipped / pyramid roof: a 4-sided cone, turned 45° so its faces align.
fn hip_roof(b: &mut Builder, y: f32, w: f32, d: f32, rise: f32, over: f32, seed: u64, c: Rgba) {
    let before = b.pos.len();
    let r = (w.max(d) * 0.5 + over) * std::f32::consts::SQRT_2;
    b.prism(Vec3::new(0.0, y, 0.0), 4, r, r * 0.08, rise, std::f32::consts::FRAC_PI_4, Vec3::ZERO, 0.0, seed, c);
    // Squash to the footprint's aspect.
    let (sx, sz) = if w >= d { (1.0, (d + over * 2.0) / (w + over * 2.0)) } else { ((w + over * 2.0) / (d + over * 2.0), 1.0) };
    for p in &mut b.pos[before..] {
        p[0] *= sx;
        p[2] *= sz;
    }
}

/// Windows and a door on the walls of a w × d block, storey `level`.
#[allow(clippy::too_many_arguments)]
fn openings(b: &mut Builder, w: f32, d: f32, floor_y: f32, storey_h: f32, level: u32, door: bool, seed: u64, pal: &Palette) {
    let win_h = storey_h * 0.32;
    let win_w = 14.0;
    let wy = floor_y + storey_h * 0.42;
    // Door centred on the front (+z).
    if door {
        let dw = 26.0;
        let dh = (storey_h * 0.74).min(62.0);
        abox(b, Vec3::new(0.0, floor_y, d * 0.5), dw, dh, 4.0, seed ^ 0xD0, pal.door);
        abox(b, Vec3::new(0.0, floor_y + dh, d * 0.5 + 1.0), dw + 8.0, 5.0, 5.0, seed ^ 0xD1, pal.trim);
    }
    // Windows along front/back and sides, spaced to the wall length.
    for (axis_len, other, along_x) in [(w, d, true), (d, w, false)] {
        let n = ((axis_len - 40.0) / 46.0).floor().max(1.0) as i32;
        for side in [-1.0f32, 1.0] {
            for i in 0..n {
                let t = if n == 1 { 0.0 } else { (i as f32 / (n - 1) as f32 - 0.5) * (axis_len - 50.0) };
                if door && along_x && side > 0.0 && t.abs() < 30.0 && level == 0 {
                    continue; // the door is there
                }
                if h01(seed ^ (i as u64 * 31 + level as u64 * 7 + (side > 0.0) as u64 * 3 + along_x as u64)) < 0.18 {
                    continue; // some walls are blank
                }
                let (cx, cz, ww, dd) = if along_x {
                    (t, side * other * 0.5, win_w, 3.0)
                } else {
                    (side * other * 0.5, t, 3.0, win_w)
                };
                abox(b, Vec3::new(cx, wy, cz), ww, win_h, dd, seed ^ 0xE0, pal.window);
                // Sill under the window.
                let (fw, fd) = if along_x { (win_w + 6.0, 5.0) } else { (5.0, win_w + 6.0) };
                abox(b, Vec3::new(cx, wy - 3.0, cz), fw, 3.0, fd, seed ^ 0xE1, pal.trim);
            }
        }
    }
}

/// Dark timber posts at the corners and a beam band (Timber/Plank styles).
fn timbering(b: &mut Builder, w: f32, d: f32, y0: f32, h: f32, seed: u64, c: Rgba) {
    for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        abox(b, Vec3::new(sx * (w * 0.5 - 2.0), y0, sz * (d * 0.5 - 2.0)), 8.0, h, 8.0, seed, c);
    }
    for yy in [y0 + h - 6.0, y0 + h * 0.5] {
        abox(b, Vec3::new(0.0, yy, d * 0.5 - 1.0), w + 2.0, 5.0, 5.0, seed ^ 1, c);
        abox(b, Vec3::new(0.0, yy, -d * 0.5 + 1.0), w + 2.0, 5.0, 5.0, seed ^ 2, c);
        abox(b, Vec3::new(w * 0.5 - 1.0, yy, 0.0), 5.0, 5.0, d + 2.0, seed ^ 3, c);
        abox(b, Vec3::new(-w * 0.5 + 1.0, yy, 0.0), 5.0, 5.0, d + 2.0, seed ^ 4, c);
    }
}

/// Crenellations along the top of a wall run (merlons).
fn merlons(b: &mut Builder, len: f32, thick: f32, y: f32, along_x: bool, seed: u64, c: Rgba) {
    let n = (len / 22.0).floor().max(2.0) as i32;
    for i in 0..n {
        if i % 2 == 1 {
            continue;
        }
        let t = (i as f32 + 0.5) / n as f32 * len - len * 0.5;
        let (x, z, ww, dd) = if along_x { (t, 0.0, len / n as f32, thick + 4.0) } else { (0.0, t, thick + 4.0, len / n as f32) };
        abox(b, Vec3::new(x, y, z), ww, 14.0, dd, seed ^ i as u64, c);
    }
}

fn banner(b: &mut Builder, at: Vec3, h: f32, seed: u64, pole: Rgba, cloth: Rgba) {
    b.prism(at, 6, 2.2, 1.8, h, 0.0, Vec3::ZERO, 0.0, seed, pole);
    abox(b, at + Vec3::new(9.0, h - 46.0, 0.0), 18.0, 40.0, 1.5, seed ^ 9, cloth);
}

// ---------------------------------------------------------------------------
// Buildings
// ---------------------------------------------------------------------------

pub fn building_mesh(bd: &Building) -> Mesh {
    let mut b = Builder::default();
    let pal = palette(bd.style, bd.seed);
    let s = bd.seed;
    let (w, d) = (bd.w, bd.d);
    // Footing: from below the lowest ground up to the floor.
    let foot = |b: &mut Builder, fw: f32, fd: f32| {
        abox(b, Vec3::new(0.0, -bd.plinth, 0.0), fw + 6.0, bd.plinth + 4.0, fd + 6.0, s ^ 0xF0, pal.footing);
    };
    let pitched = !matches!(bd.style, Style::Mudbrick);
    let timbered = matches!(bd.style, Style::Timber | Style::Plank);
    match bd.kind {
        Kind::House | Kind::Longhouse => {
            foot(&mut b, w, d);
            let storeys = if bd.kind == Kind::Longhouse {
                1
            } else if h01(s ^ 0x51) < if matches!(bd.style, Style::Ashlar | Style::Sethite | Style::Cainite) { 0.6 } else { 0.35 } {
                2
            } else {
                1
            };
            let sh = rng(s, 0x52, 68.0, 80.0);
            let mut y = 4.0;
            for lv in 0..storeys {
                // Upper storey jetties out a little on timber houses.
                let j = if lv > 0 && timbered { 8.0 } else { 0.0 };
                let (lw, ld) = (w + j, d + j);
                abox(&mut b, Vec3::new(0.0, y, 0.0), lw, sh, ld, s ^ (0x60 + lv as u64), pal.wall);
                if timbered {
                    timbering(&mut b, lw, ld, y, sh, s ^ 0x61, pal.trim);
                }
                openings(&mut b, lw, ld, y, sh, lv, lv == 0, s ^ (0x62 + lv as u64), &pal);
                y += sh;
            }
            let (rw, rd) = if storeys > 1 && timbered { (w + 8.0, d + 8.0) } else { (w, d) };
            if pitched {
                let rise = rng(s, 0x70, 0.42, 0.62) * rw.min(rd);
                if bd.kind == Kind::Longhouse || h01(s ^ 0x71) < 0.62 {
                    gable_roof(&mut b, y, rw, rd, rise, 12.0, pal.roof, pal.wall);
                } else {
                    hip_roof(&mut b, y - 2.0, rw, rd, rise * 0.9, 12.0, s ^ 0x72, pal.roof);
                }
                // Chimney on one end.
                if h01(s ^ 0x73) < 0.75 {
                    let cx = if h01(s ^ 0x74) < 0.5 { -1.0 } else { 1.0 } * rw * 0.28;
                    abox(&mut b, Vec3::new(cx, y - 10.0, -rd * 0.18), 16.0, rise + 22.0, 16.0, s ^ 0x75, pal.footing);
                    abox(&mut b, Vec3::new(cx, y + rise + 10.0, -rd * 0.18), 20.0, 5.0, 20.0, s ^ 0x76, shade(pal.footing, 0.8));
                }
            } else {
                // Flat roof with a parapet and a rooftop shade awning.
                abox(&mut b, Vec3::new(0.0, y, 0.0), w + 4.0, 6.0, d + 4.0, s ^ 0x77, pal.roof);
                for (sx, sz, ww, dd) in [(0.0, 0.5, w + 4.0, 6.0), (0.0, -0.5, w + 4.0, 6.0), (0.5, 0.0, 6.0, d + 4.0), (-0.5, 0.0, 6.0, d + 4.0)] {
                    abox(&mut b, Vec3::new(sx * w, y + 6.0, sz * d), ww, 10.0, dd, s ^ 0x78, pal.wall);
                }
                if h01(s ^ 0x79) < 0.5 {
                    for (px, pz) in [(-0.3f32, -0.3f32), (0.1, -0.3), (-0.3, 0.05), (0.1, 0.05)] {
                        abox(&mut b, Vec3::new(px * w, y + 6.0, pz * d), 4.0, 34.0, 4.0, s ^ 0x7A, pal.trim);
                    }
                    abox(&mut b, Vec3::new(-0.1 * w, y + 40.0, -0.12 * d), w * 0.48, 3.0, d * 0.42, s ^ 0x7B, pal.accent);
                }
                // Protruding roof beams (vigas) under the parapet.
                for i in 0..4 {
                    let t = (i as f32 / 3.0 - 0.5) * (w - 30.0);
                    abox(&mut b, Vec3::new(t, y - 6.0, d * 0.5 + 4.0), 6.0, 6.0, 10.0, s ^ (0x7C + i), pal.trim);
                }
            }
            // A bench or a stack of crates by the door.
            if h01(s ^ 0x80) < 0.6 {
                abox(&mut b, Vec3::new(w * 0.3, 4.0, d * 0.5 + 12.0), 16.0, 14.0, 16.0, s ^ 0x81, pal.trim);
                abox(&mut b, Vec3::new(w * 0.3 + 4.0, 18.0, d * 0.5 + 12.0), 12.0, 10.0, 12.0, s ^ 0x82, shade(pal.trim, 1.3));
            }
        }
        Kind::Tower | Kind::WallTower => {
            let r = w * 0.5;
            let h = if bd.kind == Kind::WallTower { rng(s, 0x90, 150.0, 175.0) } else { rng(s, 0x90, 150.0, 210.0) };
            let sides = if matches!(bd.style, Style::Timber | Style::Plank) { 6 } else { 8 };
            b.prism(Vec3::new(0.0, -bd.plinth, 0.0), sides, r + 4.0, r + 4.0, bd.plinth + 6.0, 0.0, Vec3::ZERO, 0.02, s ^ 0x91, pal.footing);
            b.prism(Vec3::new(0.0, 4.0, 0.0), sides, r, r * 0.9, h, 0.0, Vec3::ZERO, 0.02, s ^ 0x92, pal.wall);
            // Slit windows up the shaft.
            for k in 0..3 {
                let yy = 40.0 + k as f32 * (h - 60.0) / 3.0;
                let a = k as f32 * 2.1 + h01(s ^ 0x93) * 3.0;
                let rr = r * (1.0 - 0.1 * yy / h);
                abox(&mut b, Vec3::new(a.sin() * rr, yy, a.cos() * rr), 7.0, 18.0, 7.0, s ^ (0x94 + k), pal.window);
            }
            abox(&mut b, Vec3::new(0.0, 4.0, r * 0.9), 22.0, 50.0, 6.0, s ^ 0x98, pal.door);
            // Crown: a corbelled ring, then a cone roof or battlements.
            b.prism(Vec3::new(0.0, h, 0.0), sides, r * 0.95, r * 1.12, 12.0, 0.0, Vec3::ZERO, 0.0, s ^ 0x99, pal.trim);
            if pitched && h01(s ^ 0x9A) < 0.7 {
                b.prism(Vec3::new(0.0, h + 12.0, 0.0), sides, r * 1.18, 1.0, r * 1.6, 0.0, Vec3::ZERO, 0.0, s ^ 0x9B, pal.roof);
                banner(&mut b, Vec3::new(0.0, h + 12.0 + r * 1.5, 0.0), 40.0, s ^ 0x9C, pal.trim, pal.accent);
            } else {
                for k in 0..sides {
                    if k % 2 == 0 {
                        let a = std::f32::consts::TAU * k as f32 / sides as f32;
                        abox(&mut b, Vec3::new(a.cos() * r, h + 12.0, a.sin() * r), 14.0, 16.0, 14.0, s ^ (0xA0 + k as u64), pal.wall);
                    }
                }
                banner(&mut b, Vec3::new(0.0, h + 12.0, 0.0), 60.0, s ^ 0x9D, pal.trim, pal.accent);
            }
        }
        Kind::WallSeg => {
            let h = 110.0;
            abox(&mut b, Vec3::new(0.0, -bd.plinth, 0.0), w, bd.plinth + 4.0, d + 10.0, s ^ 0xB0, pal.footing);
            abox(&mut b, Vec3::new(0.0, 4.0, 0.0), w, h, d, s ^ 0xB1, pal.wall);
            // Walkway lip and merlons.
            abox(&mut b, Vec3::new(0.0, h + 4.0, 0.0), w, 6.0, d + 8.0, s ^ 0xB2, pal.trim);
            merlons(&mut b, w, d * 0.4, h + 10.0, true, s ^ 0xB3, pal.wall);
            // Buttresses on the outer face (local -z faces outward).
            for t in [-0.3f32, 0.0, 0.3] {
                abox(&mut b, Vec3::new(t * w, 4.0, -d * 0.5 - 6.0), 16.0, h * 0.6, 14.0, s ^ 0xB4, pal.footing);
            }
        }
        Kind::Gatehouse => {
            let h = 140.0;
            let tw = (w - 96.0) * 0.5; // each flanking tower's width
            for side in [-1.0f32, 1.0] {
                let cx = side * (w * 0.5 - tw * 0.5);
                abox(&mut b, Vec3::new(cx, -bd.plinth, 0.0), tw, bd.plinth + 4.0, d + 30.0, s ^ 0xC0, pal.footing);
                abox(&mut b, Vec3::new(cx, 4.0, 0.0), tw, h, d + 24.0, s ^ 0xC1, pal.wall);
                merlons(&mut b, tw, d + 24.0, h + 4.0, true, s ^ 0xC2, pal.wall);
                banner(&mut b, Vec3::new(cx, h + 4.0, 0.0), 70.0, s ^ 0xC3, pal.trim, pal.accent);
            }
            // Arch lintel over the 96-wide passage, and a portcullis edge.
            abox(&mut b, Vec3::new(0.0, 96.0, 0.0), 100.0, h - 92.0, d + 12.0, s ^ 0xC4, pal.wall);
            abox(&mut b, Vec3::new(0.0, 90.0, d * 0.5 + 6.0), 100.0, 8.0, 4.0, s ^ 0xC5, pal.trim);
            for i in 0..6 {
                let x = -40.0 + i as f32 * 16.0;
                abox(&mut b, Vec3::new(x, 74.0, d * 0.5 + 4.0), 3.0, 18.0, 3.0, s ^ (0xC6 + i), shade(pal.trim, 0.6));
            }
            // Paved threshold.
            abox(&mut b, Vec3::new(0.0, -3.0, 0.0), 100.0, 5.0, d + 40.0, s ^ 0xCF, pal.footing);
        }
        Kind::Temple => {
            foot(&mut b, w + 40.0, d + 40.0);
            // Stepped podium.
            for k in 0..3 {
                let g = k as f32 * 12.0;
                abox(&mut b, Vec3::new(0.0, 4.0 + k as f32 * 8.0, 0.0), w + 30.0 - g * 2.0, 8.0, d + 30.0 - g * 2.0, s ^ (0xD0 + k), pal.footing);
            }
            let y0 = 28.0;
            let hh = 120.0;
            abox(&mut b, Vec3::new(0.0, y0, -20.0), w - 50.0, hh, d - 60.0, s ^ 0xD4, pal.wall);
            // Colonnade on all sides.
            let cols_x = 7;
            for i in 0..cols_x {
                let x = (i as f32 / (cols_x - 1) as f32 - 0.5) * (w - 16.0);
                for z in [d * 0.5 - 10.0, -d * 0.5 + 10.0] {
                    b.prism(Vec3::new(x, y0, z), 10, 8.0, 7.0, hh, 0.0, Vec3::ZERO, 0.0, s ^ 0xD5, pal.wall);
                }
            }
            for i in 1..4 {
                let z = (i as f32 / 4.0 - 0.5) * (d - 20.0);
                for x in [w * 0.5 - 8.0, -w * 0.5 + 8.0] {
                    b.prism(Vec3::new(x, y0, z), 10, 8.0, 7.0, hh, 0.0, Vec3::ZERO, 0.0, s ^ 0xD6, pal.wall);
                }
            }
            abox(&mut b, Vec3::new(0.0, y0 + hh, 0.0), w, 14.0, d, s ^ 0xD7, pal.trim);
            gable_roof(&mut b, y0 + hh + 14.0, w + 6.0, d + 6.0, 46.0, 6.0, pal.roof, pal.wall);
            abox(&mut b, Vec3::new(0.0, y0, d * 0.5 - 60.0 + 10.0), 40.0, 76.0, 4.0, s ^ 0xD8, pal.door);
            banner(&mut b, Vec3::new(-w * 0.5 - 22.0, 4.0, d * 0.5 + 10.0), 150.0, s ^ 0xD9, pal.trim, pal.accent);
            banner(&mut b, Vec3::new(w * 0.5 + 22.0, 4.0, d * 0.5 + 10.0), 150.0, s ^ 0xDA, pal.trim, pal.accent);
        }
        Kind::Keep => {
            foot(&mut b, w, d);
            // A stepped basalt keep: three receding tiers and corner towers.
            let mut y = 4.0;
            let mut tw = w;
            for k in 0..3 {
                let th = 70.0 - k as f32 * 8.0;
                abox(&mut b, Vec3::new(0.0, y, 0.0), tw, th, tw, s ^ (0xE0 + k), pal.wall);
                abox(&mut b, Vec3::new(0.0, y + th, 0.0), tw + 6.0, 6.0, tw + 6.0, s ^ (0xE4 + k), pal.trim);
                merlons(&mut b, tw, 6.0, y + th + 6.0, true, s ^ (0xE8 + k), pal.wall);
                y += th + 6.0;
                tw *= 0.72;
            }
            for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                b.prism(Vec3::new(sx * w * 0.5, 4.0, sz * w * 0.5), 8, 20.0, 18.0, 130.0, 0.0, Vec3::ZERO, 0.0, s ^ 0xEC, pal.wall);
                b.prism(Vec3::new(sx * w * 0.5, 134.0, sz * w * 0.5), 8, 22.0, 1.0, 40.0, 0.0, Vec3::ZERO, 0.0, s ^ 0xED, pal.roof);
            }
            abox(&mut b, Vec3::new(0.0, 4.0, w * 0.5), 44.0, 64.0, 6.0, s ^ 0xEE, pal.door);
            for k in 0..2 {
                abox(&mut b, Vec3::new(-30.0 + k as f32 * 60.0, 30.0, w * 0.5 + 1.0), 10.0, 16.0, 4.0, s ^ (0xEF + k), pal.window);
            }
            banner(&mut b, Vec3::new(0.0, y, 0.0), 80.0, s ^ 0xF1, pal.trim, pal.accent);
        }
        Kind::Well => {
            foot(&mut b, w, d);
            b.prism(Vec3::new(0.0, 4.0, 0.0), 10, w * 0.5, w * 0.5, 22.0, 0.0, Vec3::ZERO, 0.03, s ^ 0x01, pal.footing);
            b.prism(Vec3::new(0.0, 22.0, 0.0), 10, w * 0.4, w * 0.4, 4.0, 0.0, Vec3::ZERO, 0.0, s ^ 0x02, [0.05, 0.08, 0.10, 1.0]);
            for sx in [-1.0f32, 1.0] {
                abox(&mut b, Vec3::new(sx * w * 0.42, 22.0, 0.0), 5.0, 38.0, 5.0, s ^ 0x03, pal.trim);
            }
            abox(&mut b, Vec3::new(0.0, 58.0, 0.0), w + 4.0, 4.0, 5.0, s ^ 0x04, pal.trim);
            gable_roof(&mut b, 60.0, w + 8.0, w * 0.7, 16.0, 4.0, pal.roof, pal.trim);
        }
        Kind::Stall => {
            for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let hgt = if sz > 0.0 { 50.0 } else { 58.0 };
                abox(&mut b, Vec3::new(sx * w * 0.45, 0.0, sz * d * 0.45), 4.0, hgt, 4.0, s ^ 0x11, pal.trim);
            }
            abox(&mut b, Vec3::new(0.0, 0.0, d * 0.25), w * 0.92, 24.0, d * 0.3, s ^ 0x12, pal.trim);
            // Striped awning.
            let stripes = 5;
            for i in 0..stripes {
                let x = (i as f32 + 0.5) / stripes as f32 * w - w * 0.5;
                let c = if i % 2 == 0 { pal.accent } else { [0.86, 0.82, 0.72, 1.0] };
                let hw = w / stripes as f32 * 0.5;
                let (a0, a1) = (Vec3::new(x - hw, 50.0, d * 0.55), Vec3::new(x + hw, 50.0, d * 0.55));
                let (a2, a3) = (Vec3::new(x + hw, 60.0, -d * 0.5), Vec3::new(x - hw, 60.0, -d * 0.5));
                quad(&mut b, [a0, a1, a2, a3], c);
                quad(&mut b, [a0, a3, a2, a1], shade(c, 0.7));
            }
            // Goods: sacks and jars on the counter.
            for k in 0..4 {
                let x = (k as f32 / 3.0 - 0.5) * w * 0.7;
                let c = [rng(s, k + 40, 0.4, 0.8), rng(s, k + 41, 0.3, 0.6), rng(s, k + 42, 0.2, 0.4), 1.0];
                b.blob(Vec3::new(x, 30.0, d * 0.25), Vec3::splat(5.0 + h01(s ^ k) * 3.0), 3, 6, 0.1, s ^ (0x20 + k), c);
            }
        }
        Kind::Ruin => {
            // Broken walls of a house, roofless, with fallen blocks.
            abox(&mut b, Vec3::new(0.0, -bd.plinth, 0.0), w + 6.0, bd.plinth + 2.0, d + 6.0, s ^ 0x30, pal.footing);
            let stone = shade(pal.footing, 1.1);
            for (k, (cx, cz, ww, dd)) in [
                (0.0, -0.5, w, 10.0),
                (0.0, 0.5, w, 10.0),
                (0.5, 0.0, 10.0, d),
                (-0.5, 0.0, 10.0, d),
            ]
            .into_iter()
            .enumerate()
            {
                // Each wall survives in two or three broken stubs.
                let pieces = 3;
                for pc in 0..pieces {
                    if h01(s ^ (k as u64 * 9 + pc)) < 0.3 {
                        continue;
                    }
                    let f = (pc as f32 + 0.5) / pieces as f32 - 0.5;
                    let (px, pz) = if ww > dd { (f * ww, cz * d) } else { (cx * w, f * dd) };
                    let (pw, pd) = if ww > dd { (ww / pieces as f32 - 6.0, dd) } else { (ww, dd / pieces as f32 - 6.0) };
                    let ph = rng(s, k as u64 * 13 + pc + 1, 16.0, 70.0);
                    abox(&mut b, Vec3::new(px, 2.0, pz), pw, ph, pd, s ^ (0x31 + k as u64 + pc), stone);
                }
            }
            for k in 0..5u64 {
                let (x, z) = (rng(s, k + 60, -0.6, 0.6) * w, rng(s, k + 61, -0.6, 0.6) * d);
                b.boxy(Vec3::new(x, 0.0, z), 14.0, 9.0, 10.0, h01(s ^ k) * 3.0, s ^ (0x40 + k), stone);
            }
            if h01(s ^ 0x45) < 0.5 {
                b.prism(Vec3::new(w * 0.3, 2.0, -d * 0.3), 8, 7.0, 6.0, 80.0, 0.0, Vec3::new(4.0, 0.0, 2.0), 0.05, s ^ 0x46, stone);
            }
        }
    }
    weather(&mut b);
    b.finish()
}

/// Turn the palette's screen colours into the light-linear values the
/// renderer multiplies (they used to go in raw, which washed every building
/// out to pastel), and darken the foot of the walls where damp and dirt sit.
fn weather(b: &mut Builder) {
    for (p, c) in b.pos.iter().zip(b.col.iter_mut()) {
        let foot = 0.62 + 0.38 * (p[1] / 60.0).clamp(0.0, 1.0);
        for v in c.iter_mut().take(3) {
            *v = v.powf(1.7) * foot;
        }
    }
}

/// Ground discs (local x, local z, radius) that block walking.
pub fn colliders(b: &Building) -> Vec<(f32, f32, f32)> {
    let disc_row = |w: f32, d: f32| -> Vec<(f32, f32, f32)> {
        // Discs of radius min/2 spaced along the long axis.
        let (long, short, along_x) = if w >= d { (w, d, true) } else { (d, w, false) };
        let r = short * 0.5;
        let n = ((long - short) / r).ceil().max(0.0) as i32 + 1;
        (0..n)
            .map(|i| {
                let t = if n == 1 { 0.0 } else { (i as f32 / (n - 1) as f32 - 0.5) * (long - short) };
                if along_x { (t, 0.0, r) } else { (0.0, t, r) }
            })
            .collect()
    };
    match b.kind {
        Kind::Stall | Kind::Ruin => Vec::new(), // walk-through
        Kind::Well => vec![(0.0, 0.0, b.w * 0.5)],
        Kind::Tower | Kind::WallTower => vec![(0.0, 0.0, b.w * 0.5 + 2.0)],
        Kind::Gatehouse => {
            let tw = (b.w - 96.0) * 0.5;
            let v = disc_row(tw, b.d + 24.0);
            let mut out = Vec::new();
            for side in [-1.0f32, 1.0] {
                let cx = side * (b.w * 0.5 - tw * 0.5);
                out.extend(v.iter().map(|(x, z, r)| (x + cx, *z, *r)));
            }
            out
        }
        Kind::WallSeg => disc_row(b.w, b.d.max(34.0)),
        Kind::Temple => disc_row(b.w - 40.0, b.d - 50.0),
        _ => disc_row(b.w, b.d),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_acts() -> Vec<(Act, Vec<Building>)> {
        Act::ALL.iter().map(|a| (*a, act_buildings(*a, &[]))).collect()
    }

    #[test]
    fn every_act_has_a_hub_village_and_two_walled_capitals() {
        for (act, bs) in all_acts() {
            let hub = bs.iter().filter(|b| Vec2::new(b.x, b.z).length() < hub_radius(act) && matches!(b.kind, Kind::House | Kind::Longhouse | Kind::Tower)).count();
            assert!(hub >= 10, "{act:?}: only {hub} buildings in the hub village");
            for cap in [SETHITE_CAPITAL, CAINITE_CAPITAL] {
                let walls = bs.iter().filter(|b| Vec2::new(b.x, b.z).distance(cap) < CAPITAL_WALL + 60.0 && matches!(b.kind, Kind::WallSeg | Kind::WallTower)).count();
                let gates = bs.iter().filter(|b| Vec2::new(b.x, b.z).distance(cap) < CAPITAL_WALL + 60.0 && b.kind == Kind::Gatehouse).count();
                let houses = bs.iter().filter(|b| Vec2::new(b.x, b.z).distance(cap) < CAPITAL_WALL && matches!(b.kind, Kind::House | Kind::Longhouse | Kind::Tower)).count();
                assert_eq!(gates, 1, "{act:?} capital needs one gate");
                assert_eq!(walls, 31, "{act:?}: 16 towers + 15 wall runs");
                assert!(houses >= 10, "{act:?}: only {houses} houses in a capital");
            }
        }
    }

    #[test]
    fn no_building_blocks_a_hub_npc_or_the_inn_road() {
        for (act, bs) in all_acts() {
            for b in &bs {
                for c in colliders(b) {
                    let (s, co) = b.yaw.sin_cos();
                    let wx = b.x + c.0 * co + c.1 * s;
                    let wz = b.z - c.0 * s + c.1 * co;
                    for (nx, nz) in HUB_NPCS {
                        assert!(Vec2::new(wx - nx, wz - nz).length() > c.2 + 20.0, "{act:?} {:?} blocks NPC at ({nx},{nz})", b.kind);
                    }
                    assert!(Vec2::new(wx, wz).length() > 200.0, "{act:?}: building inside the inn glade");
                    if Vec2::new(wx, wz).length() < 1500.0 {
                        assert!(road_dist(wx, wz) > c.2, "{act:?}: building on the road at ({wx},{wz})");
                    }
                }
            }
        }
    }

    #[test]
    fn the_capital_gate_passage_is_open() {
        for (_, bs) in all_acts() {
            for cap in [SETHITE_CAPITAL, CAINITE_CAPITAL] {
                let dir = (-cap).normalize();
                // Walk from outside the gate to the plaza: no disc may cover it.
                for k in 0..40 {
                    let p = cap + dir * (CAPITAL_WALL + 80.0 - k as f32 * 12.0);
                    for b in &bs {
                        for c in colliders(b) {
                            let (s, co) = b.yaw.sin_cos();
                            let w = Vec2::new(b.x + c.0 * co + c.1 * s, b.z - c.0 * s + c.1 * co);
                            assert!(w.distance(p) > c.2 + 10.0, "{:?} blocks the gate avenue at {p}", b.kind);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn hundreds_of_distinct_buildings_with_sane_meshes() {
        let mut seeds = std::collections::HashSet::new();
        let mut total = 0;
        for (_, bs) in all_acts() {
            for b in bs.iter().step_by(7) {
                let m = building_mesh(b);
                let pos = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
                assert!(pos.len() > 30 && pos.len() < 60_000, "{:?} has {} verts", b.kind, pos.len());
                assert!(pos.iter().all(|p| p.iter().all(|v| v.is_finite())));
            }
            for b in &bs {
                seeds.insert((b.seed, b.style as u8));
            }
            total += bs.len();
        }
        assert!(total >= 300, "only {total} buildings in the world");
        assert!(seeds.len() == total, "two buildings share a seed");
    }

    #[test]
    fn server_collision_table_matches_the_layout() {
        // Regenerate with ANTEDILUVIA_WRITE_DISCS=1 after changing the layout.
        let bytes = antediluvia_sim::buildings::encode(&world_discs());
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../sim/data/building_discs.bin");
        if std::env::var("ANTEDILUVIA_WRITE_DISCS").is_ok() {
            std::fs::write(path, &bytes).unwrap();
        }
        let on_disk = std::fs::read(path).expect("sim/data/building_discs.bin exists");
        assert!(on_disk == bytes, "building layout changed: rerun this test with ANTEDILUVIA_WRITE_DISCS=1");
    }

    #[test]
    fn no_arena_field_holds_a_building() {
        use antediluvia_sim::battleground::{altar, FIELD_HALF_X, FIELD_HALF_Y};
        for b in buildings_for(Act::Nephilim) {
            for slot in 0..16 {
                let c = altar(slot);
                let inside = (b.x - c.x).abs() < FIELD_HALF_X + b.radius() && (b.z - c.y).abs() < FIELD_HALF_Y + b.radius();
                assert!(!inside, "{:?} at ({}, {}) sits on arena {slot}", b.kind, b.x, b.z);
            }
        }
    }

    #[test]
    fn buildings_do_not_overlap() {
        for (act, bs) in all_acts() {
            for (i, a) in bs.iter().enumerate() {
                for b in &bs[i + 1..] {
                    let walls = |k: Kind| matches!(k, Kind::WallSeg | Kind::WallTower | Kind::Gatehouse);
                    if walls(a.kind) && walls(b.kind) {
                        continue; // the ring's pieces meet on purpose
                    }
                    let d = Vec2::new(a.x - b.x, a.z - b.z).length();
                    assert!(d > (a.radius() + b.radius()) * 0.7, "{act:?}: {:?} overlaps {:?}", a.kind, b.kind);
                }
            }
        }
    }
}
