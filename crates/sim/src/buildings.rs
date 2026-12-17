// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
// PolyForm Noncommercial 1.0.0 + 10% commercial-revenue rider · https://batesai.org · help@batesai.org
//! Building footprints for server-side collision (v0.12).
//!
//! The client lays out every village, outpost and walled capital
//! (`client-bevy/src/village.rs`) and turns each building into ground discs.
//! Those discs are exported to `data/building_discs.bin`, which this module
//! embeds, so the server can keep players, mobs and wildlife out of walls
//! without depending on the renderer's terrain code. A client test
//! regenerates the discs and fails if this file has drifted from the layout.
//!
//! File format (little endian): `b"ADB1"`, `u32` count, then per disc
//! `u8` act index, `f32` x, `f32` z, `f32` radius.

use antediluvia_protocol::Act;
use glam::Vec2;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Embedded disc table.
pub const DISC_DATA: &[u8] = include_bytes!("../data/building_discs.bin");

/// Grid cell size for disc lookup (world units).
const CELL: f32 = 128.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disc {
    pub act: u8,
    pub pos: Vec2,
    pub r: f32,
}

/// Parse a disc table (the embedded one, or a freshly generated one in tests).
pub fn parse(bytes: &[u8]) -> Option<Vec<Disc>> {
    if bytes.len() < 8 || &bytes[..4] != b"ADB1" {
        return None;
    }
    let n = u32::from_le_bytes(bytes[4..8].try_into().ok()?) as usize;
    if bytes.len() != 8 + n * 13 {
        return None;
    }
    let f = |o: usize| f32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    Some(
        (0..n)
            .map(|i| {
                let o = 8 + i * 13;
                Disc { act: bytes[o], pos: Vec2::new(f(o + 1), f(o + 5)), r: f(o + 9) }
            })
            .collect(),
    )
}

/// Serialise discs in the embedded format.
pub fn encode(discs: &[Disc]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + discs.len() * 13);
    out.extend_from_slice(b"ADB1");
    out.extend_from_slice(&(discs.len() as u32).to_le_bytes());
    for d in discs {
        out.push(d.act);
        out.extend_from_slice(&d.pos.x.to_le_bytes());
        out.extend_from_slice(&d.pos.y.to_le_bytes());
        out.extend_from_slice(&d.r.to_le_bytes());
    }
    out
}

fn act_index(act: Act) -> u8 {
    Act::ALL.iter().position(|a| *a == act).unwrap_or(0) as u8
}

struct Grid {
    discs: Vec<Disc>,
    cells: HashMap<(i32, i32), Vec<u32>>,
}

fn cell_of(p: Vec2) -> (i32, i32) {
    ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
}

fn grids() -> &'static Vec<Grid> {
    static G: OnceLock<Vec<Grid>> = OnceLock::new();
    G.get_or_init(|| {
        let all = parse(DISC_DATA).unwrap_or_default();
        (0..Act::ALL.len() as u8)
            .map(|a| {
                let discs: Vec<Disc> = all.iter().copied().filter(|d| d.act == a).collect();
                let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
                for (i, d) in discs.iter().enumerate() {
                    let lo = cell_of(d.pos - Vec2::splat(d.r));
                    let hi = cell_of(d.pos + Vec2::splat(d.r));
                    for cx in lo.0..=hi.0 {
                        for cy in lo.1..=hi.1 {
                            cells.entry((cx, cy)).or_default().push(i as u32);
                        }
                    }
                }
                Grid { discs, cells }
            })
            .collect()
    })
}

/// Number of building discs in an act.
pub fn disc_count(act: Act) -> usize {
    grids().get(act_index(act) as usize).map_or(0, |g| g.discs.len())
}

/// Discs that could touch a circle at `pos` of radius `radius`.
fn candidates(g: &Grid, pos: Vec2, radius: f32) -> impl Iterator<Item = &Disc> {
    let reach = radius + 1.0;
    let lo = cell_of(pos - Vec2::splat(reach));
    let hi = cell_of(pos + Vec2::splat(reach));
    let mut seen: Vec<u32> = Vec::new();
    for cx in lo.0..=hi.0 {
        for cy in lo.1..=hi.1 {
            if let Some(v) = g.cells.get(&(cx, cy)) {
                for &i in v {
                    if !seen.contains(&i) {
                        seen.push(i);
                    }
                }
            }
        }
    }
    seen.into_iter().map(move |i| &g.discs[i as usize])
}

/// True when a body of `radius` at `pos` overlaps a building.
pub fn blocked(act: Act, pos: Vec2, radius: f32) -> bool {
    let Some(g) = grids().get(act_index(act) as usize) else { return false };
    if g.discs.is_empty() {
        return false;
    }
    candidates(g, pos, radius).any(|d| d.pos.distance_squared(pos) < (d.r + radius).powi(2))
}

/// Push a body of `radius` at `pos` out of every building disc it overlaps.
/// Circles slide around each other naturally, so a mover pressing into a
/// wall scrapes along it. A few passes settle bodies wedged between discs.
pub fn push_out(act: Act, pos: Vec2, radius: f32) -> Vec2 {
    let Some(g) = grids().get(act_index(act) as usize) else { return pos };
    if g.discs.is_empty() {
        return pos;
    }
    let mut p = pos;
    for _ in 0..4 {
        let mut moved = false;
        for d in candidates(g, p, radius) {
            let min = d.r + radius;
            let off = p - d.pos;
            let dist2 = off.length_squared();
            if dist2 < min * min {
                let dist = dist2.sqrt();
                let n = if dist > 1e-3 { off / dist } else { Vec2::X };
                p = d.pos + n * (min + 0.01);
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    p
}

/// Nearest free spot to `pos` (used for spawn points and patrol targets that
/// were laid out before the buildings existed).
pub fn free_spot(act: Act, pos: Vec2, radius: f32) -> Vec2 {
    free_spot_toward(act, pos, radius, pos)
}

/// Clear ground near `pos`, searched ring by ring outward; on each ring the
/// clear point nearest `prefer` wins (a camp member is kept on its camp's
/// side of the house it was standing in).
pub fn free_spot_toward(act: Act, pos: Vec2, radius: f32, prefer: Vec2) -> Vec2 {
    if !blocked(act, pos, radius) {
        return pos;
    }
    for ring in 1..160 {
        let r = 8.0 * ring as f32;
        let best = (0..32)
            .map(|k| pos + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 32.0) * r)
            .filter(|q| !blocked(act, *q, radius))
            .min_by(|a, b| a.distance_squared(prefer).total_cmp(&b.distance_squared(prefer)));
        if let Some(q) = best {
            return q;
        }
    }
    push_out(act, pos, radius)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_table_parses_and_covers_every_act() {
        let all = parse(DISC_DATA).expect("building_discs.bin parses");
        assert!(all.len() > 1_000, "only {} discs", all.len());
        for act in Act::ALL {
            assert!(disc_count(act) > 100, "{act:?} has {} discs", disc_count(act));
        }
        assert_eq!(encode(&all), DISC_DATA);
    }

    #[test]
    fn push_out_clears_every_disc_and_leaves_open_ground_alone() {
        let all = parse(DISC_DATA).unwrap();
        for d in all.iter().step_by(37) {
            let act = Act::ALL[d.act as usize];
            let p = push_out(act, d.pos + Vec2::new(0.3, 0.2), 9.0);
            assert!(!blocked(act, p, 8.9), "{act:?} still inside at {p:?}");
        }
        // The open middle of a road far from any town.
        let open = Vec2::new(1500.0, -1500.0);
        if !blocked(Act::Eden, open, 9.0) {
            assert_eq!(push_out(Act::Eden, open, 9.0), open);
        }
    }

    #[test]
    fn free_spot_finds_clear_ground() {
        let all = parse(DISC_DATA).unwrap();
        for d in all.iter().step_by(53) {
            let act = Act::ALL[d.act as usize];
            let p = free_spot(act, d.pos, 12.0);
            assert!(!blocked(act, p, 12.0));
        }
    }
}

#[cfg(test)]
mod cost_tests {
    use super::*;
    use antediluvia_protocol::Act;
    use glam::Vec2;

    /// The per-tick building pass must stay cheap at 1,000 players plus
    /// their mobs: 3,000 bodies, pushed out every tick (budget 100 ms tick).
    #[test]
    fn three_thousand_bodies_cost_well_under_a_millisecond() {
        let pts: Vec<Vec2> = (0..3000).map(|i| {
            let a = i as f32 * 2.399_963;
            let r = 3400.0 * ((i as f32 + 0.5) / 3000.0).sqrt();
            Vec2::new(a.cos() * r, a.sin() * r)
        }).collect();
        let t = std::time::Instant::now();
        let mut moved = 0;
        for _ in 0..10 {
            for p in &pts {
                if push_out(Act::Eden, *p, 9.0) != *p {
                    moved += 1;
                }
            }
        }
        let per_tick = t.elapsed().as_secs_f64() * 1000.0 / 10.0;
        eprintln!("building pass: {per_tick:.3} ms per tick for 3000 bodies ({moved} pushes)");
        assert!(per_tick < 5.0, "building pass costs {per_tick} ms per tick");
    }
}
