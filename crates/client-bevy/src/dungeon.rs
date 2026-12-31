// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! The inside of a dungeon, drawn. The server says which hall we are in and
//! which bosses are down (`ServerMsg::Instance`); everything here follows
//! from the floor plan in `antediluvia_sim::dungeons`: flagstones, walls that
//! only show from the inside (so the camera can look in from anywhere),
//! torches, gates, and the circles a boss draws before it strikes.
//!
//! `here()` is a plain global, because the ground height, the map, the sky,
//! the grass and a dozen other places ask the same question.

use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicU32, Ordering};

use antediluvia_protocol::Act;
use antediluvia_sim::dungeons::{Dungeon, Floor, DUNGEONS, RING_BURN, RING_SAFE};
use bevy::prelude::*;

use crate::nodes::done;
use crate::propgen::{prop_mesh_family, rng, Builder, Rgba};
use crate::{SceneryQueue, Terrain};

/// 0 outside; otherwise dungeon index + 1, with the fallen bosses above bit 8.
static HERE: AtomicU32 = AtomicU32::new(0);

/// The hall we stand in and which of its bosses are down.
pub fn here() -> Option<(&'static Dungeon, u8)> {
    let v = HERE.load(Ordering::Relaxed);
    (v != 0).then(|| (&DUNGEONS[(v & 0xff) as usize - 1], (v >> 8) as u8))
}

pub fn inside() -> bool {
    HERE.load(Ordering::Relaxed) != 0
}

/// Take the server's word for where we are.
pub fn set(id: Option<&str>, down: u8) {
    let v = id
        .and_then(|id| DUNGEONS.iter().position(|d| d.id == id))
        .map_or(0, |i| i as u32 + 1 + ((down as u32) << 8));
    HERE.store(v, Ordering::Relaxed);
}

/// A circle on the floor, waiting to be drawn.
#[derive(Clone, Copy, Debug)]
pub struct Tele {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub secs: f32,
    pub kind: u8,
}

// ─── Looks ───────────────────────────────────────────────────────────────────

struct Style {
    flag: Rgba,
    wall: Rgba,
    seam: Rgba,
    trim: Rgba,
    flame: Rgba,
    light: Color,
    /// Nothing at all: the dark past the walls.
    void: Color,
    fill: Color,
    /// Prop families stood along the walls.
    props: &'static [u32],
}

fn style(act: Act) -> Style {
    match act {
        Act::Eden => Style {
            flag: [0.62, 0.58, 0.46, 1.0],
            wall: [0.66, 0.61, 0.48, 1.0],
            seam: [0.22, 0.27, 0.15, 1.0],
            trim: [0.42, 0.46, 0.31, 1.0],
            flame: [1.0, 0.86, 0.36, 1.0],
            light: Color::srgb(1.0, 0.82, 0.52),
            void: Color::srgb(0.030, 0.045, 0.032),
            fill: Color::srgb(0.70, 0.88, 0.78),
            props: &[1, 3, 4, 6, 11],
        },
        Act::Hermon => Style {
            flag: [0.50, 0.54, 0.62, 1.0],
            wall: [0.54, 0.58, 0.67, 1.0],
            seam: [0.17, 0.19, 0.26, 1.0],
            trim: [0.74, 0.62, 0.32, 1.0],
            flame: [0.62, 0.86, 1.0, 1.0],
            light: Color::srgb(0.62, 0.82, 1.0),
            void: Color::srgb(0.022, 0.030, 0.050),
            fill: Color::srgb(0.70, 0.80, 1.0),
            props: &[1, 4, 5, 16, 18],
        },
        Act::Nephilim => Style {
            flag: [0.52, 0.42, 0.33, 1.0],
            wall: [0.50, 0.38, 0.29, 1.0],
            seam: [0.18, 0.11, 0.08, 1.0],
            trim: [0.82, 0.77, 0.64, 1.0],
            flame: [1.0, 0.56, 0.20, 1.0],
            light: Color::srgb(1.0, 0.64, 0.34),
            void: Color::srgb(0.045, 0.026, 0.018),
            fill: Color::srgb(1.0, 0.80, 0.66),
            props: &[0, 13, 13, 17, 7],
        },
        Act::Enoch => Style {
            flag: [0.36, 0.34, 0.35, 1.0],
            wall: [0.40, 0.36, 0.35, 1.0],
            seam: [0.10, 0.07, 0.07, 1.0],
            trim: [0.72, 0.46, 0.20, 1.0],
            flame: [1.0, 0.42, 0.10, 1.0],
            light: Color::srgb(1.0, 0.50, 0.22),
            void: Color::srgb(0.050, 0.016, 0.008),
            fill: Color::srgb(1.0, 0.72, 0.58),
            props: &[10, 18, 16, 14, 18],
        },
        Act::Flood => Style {
            flag: [0.36, 0.46, 0.47, 1.0],
            wall: [0.38, 0.48, 0.50, 1.0],
            seam: [0.09, 0.15, 0.17, 1.0],
            trim: [0.58, 0.50, 0.32, 1.0],
            flame: [0.42, 1.0, 0.80, 1.0],
            light: Color::srgb(0.46, 1.0, 0.86),
            void: Color::srgb(0.012, 0.032, 0.038),
            fill: Color::srgb(0.64, 0.90, 0.94),
            props: &[1, 4, 17, 5, 2],
        },
    }
}

// ─── Building it ─────────────────────────────────────────────────────────────

/// Wall height; a person is about 70.
const WALL: f32 = 150.0;
const COURSE: f32 = 25.0;
const TILE: f32 = 46.0;

/// One flat face, seen from the side `n` points to.
fn quad(b: &mut Builder, p: [Vec3; 4], n: Vec3, c: Rgba) {
    let at = b.pos.len() as u32;
    for v in p {
        b.pos.push(v.to_array());
        b.col.push(c);
    }
    if (p[1] - p[0]).cross(p[2] - p[0]).dot(n) > 0.0 {
        b.idx.extend_from_slice(&[at, at + 1, at + 2, at, at + 2, at + 3]);
    } else {
        b.idx.extend_from_slice(&[at, at + 2, at + 1, at, at + 3, at + 2]);
    }
}

/// A dressed stone: a face standing `out` of the plane with sloped edges.
/// `o` is its corner, `u` and `v` its sides, `n` the way it faces.
fn stone(b: &mut Builder, o: Vec3, u: Vec3, v: Vec3, n: Vec3, out: f32, c: Rgba) {
    let (du, dv) = (u.normalize_or_zero() * 2.2, v.normalize_or_zero() * 2.2);
    let (gu, gv) = (du * 0.4, dv * 0.4);
    let low = [o + gu + gv, o + u - gu + gv, o + u + v - gu - gv, o + v + gu - gv];
    let top = [o + du + dv + n * out, o + u - du + dv + n * out, o + u + v - du - dv + n * out, o + v + du - dv + n * out];
    quad(b, top, n, c);
    let edge = [c[0] * 0.72, c[1] * 0.72, c[2] * 0.72, 1.0];
    let mid = o + (u + v) * 0.5;
    for i in 0..4 {
        let j = (i + 1) % 4;
        let away = (low[i] + low[j]) * 0.5 - mid;
        quad(b, [low[i], low[j], top[j], top[i]], n + away.normalize_or_zero(), edge);
    }
}

fn shade(c: Rgba, k: f32) -> Rgba {
    [c[0] * k, c[1] * k, c[2] * k, 1.0]
}

/// A run of wall: from `a` to `b` on the ground, facing `n`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub a: Vec2,
    pub b: Vec2,
    pub n: Vec2,
}

/// The outline of the floors taken together. Coordinates are few, so a grid
/// over every edge splits the plan into cells that are wholly in or out.
pub fn outline(floors: &[Floor]) -> (Vec<Run>, Vec<(Vec2, Vec2)>) {
    let mut xs: Vec<f32> = floors.iter().flat_map(|f| [f.at.x - f.half.x, f.at.x + f.half.x]).collect();
    let mut ys: Vec<f32> = floors.iter().flat_map(|f| [f.at.y - f.half.y, f.at.y + f.half.y]).collect();
    for v in [&mut xs, &mut ys] {
        v.sort_by(f32::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    }
    let within = |i: isize, j: isize| -> bool {
        if i < 0 || j < 0 || i as usize + 1 >= xs.len() || j as usize + 1 >= ys.len() {
            return false;
        }
        let (i, j) = (i as usize, j as usize);
        let mid = Vec2::new((xs[i] + xs[i + 1]) * 0.5, (ys[j] + ys[j + 1]) * 0.5);
        floors.iter().any(|f| f.has(mid))
    };
    let (mut runs, mut cells): (Vec<Run>, Vec<(Vec2, Vec2)>) = (Vec::new(), Vec::new());
    for j in 0..ys.len() as isize - 1 {
        for i in 0..xs.len() as isize - 1 {
            if !within(i, j) {
                continue;
            }
            let (lo, hi) = (Vec2::new(xs[i as usize], ys[j as usize]), Vec2::new(xs[i as usize + 1], ys[j as usize + 1]));
            cells.push((lo, hi));
            for (di, dj, a, b, n) in [
                (-1, 0, Vec2::new(lo.x, lo.y), Vec2::new(lo.x, hi.y), Vec2::X),
                (1, 0, Vec2::new(hi.x, lo.y), Vec2::new(hi.x, hi.y), Vec2::NEG_X),
                (0, -1, Vec2::new(lo.x, lo.y), Vec2::new(hi.x, lo.y), Vec2::Y),
                (0, 1, Vec2::new(lo.x, hi.y), Vec2::new(hi.x, hi.y), Vec2::NEG_Y),
            ] {
                if !within(i + di, j + dj) {
                    runs.push(Run { a, b, n });
                }
            }
        }
    }
    // Join what continues.
    let mut merged: Vec<Run> = Vec::new();
    'next: for r in runs {
        for m in merged.iter_mut() {
            if m.n == r.n && m.b.distance(r.a) < 0.5 {
                m.b = r.b;
                continue 'next;
            }
            if m.n == r.n && m.a.distance(r.b) < 0.5 {
                m.a = r.a;
                continue 'next;
            }
        }
        merged.push(r);
    }
    (merged, cells)
}

/// Where the two gates of a door stand: at each end of its passage.
pub fn gates(d: &Dungeon, door: &Floor) -> Vec<(Vec2, bool, f32)> {
    // `along_x`: you walk through it east to west.
    let near = |p: Vec2| d.floors.iter().any(|f| f.gate == 0 && f.has(p));
    let meets = |dir: Vec2, len: f32| (near(door.at + dir * (len - 1.0))) as u8 + near(door.at - dir * (len - 1.0)) as u8;
    let along_x = meets(Vec2::X, door.half.x) > meets(Vec2::Y, door.half.y);
    let (dir, len, wide) = if along_x { (Vec2::X, door.half.x, door.half.y * 2.0) } else { (Vec2::Y, door.half.y, door.half.x * 2.0) };
    let mut out = Vec::new();
    for s in [-1.0f32, 1.0] {
        let mut t = 0.0;
        while t < len && !near(door.at + dir * s * t) {
            t += 2.0;
        }
        out.push((door.at + dir * s * (t - 6.0), along_x, wide));
    }
    out
}

fn v3(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

/// Torch spots: along the walls, never too close together.
pub fn torches(runs: &[Run]) -> Vec<(Vec2, Vec2)> {
    let mut out: Vec<(Vec2, Vec2)> = Vec::new();
    for r in runs {
        let len = r.a.distance(r.b);
        if len < 130.0 {
            continue;
        }
        let n = (len / 300.0).ceil().max(1.0) as usize;
        for k in 0..n {
            let p = r.a.lerp(r.b, (k as f32 + 0.5) / n as f32);
            if out.iter().all(|(q, _)| q.distance(p) > 175.0) {
                out.push((p, r.n));
            }
        }
    }
    out
}

struct Built {
    stone: Mesh,
    glow: Mesh,
    lights: Vec<Vec3>,
    props: Vec<(Mesh, Transform)>,
}

fn build_hall(d: &Dungeon) -> Built {
    let st = style(d.act);
    let seed = crate::creaturegen::species_seed(d.id);
    let (mut b, mut g) = (Builder::default(), Builder::default());
    let (runs, cells) = outline(d.floors);

    // Flagstones, on a dark bed. Boss rooms carry an inlaid ring.
    let rooms: Vec<(Vec2, f32)> = d
        .bosses
        .iter()
        .map(|x| (d.floors[x.room].at, d.floors[x.room].half.min_element() * 0.62))
        .collect();
    for (lo, hi) in &cells {
        quad(&mut b, [v3(*lo, -1.0), v3(Vec2::new(hi.x, lo.y), -1.0), v3(*hi, -1.0), v3(Vec2::new(lo.x, hi.y), -1.0)], Vec3::Y, st.seam);
        let size = *hi - *lo;
        let (nx, ny) = ((size.x / TILE).round().max(1.0), (size.y / TILE).round().max(1.0));
        let step = Vec2::new(size.x / nx, size.y / ny);
        for j in 0..ny as u32 {
            for i in 0..nx as u32 {
                let o = *lo + Vec2::new(i as f32, j as f32) * step;
                let mid = o + step * 0.5;
                let k = seed ^ ((mid.x as i64 as u64) << 20) ^ (mid.y as i64 as u64);
                let mut c = shade(st.flag, rng(k, 1, 0.80, 1.10));
                for (at, r) in &rooms {
                    let q = at.distance(mid);
                    if (q - r).abs() < TILE * 0.55 || q < TILE * 0.8 {
                        c = shade(st.trim, rng(k, 2, 0.85, 1.05));
                    }
                }
                stone(&mut b, v3(o, -1.0), v3(Vec2::new(step.x, 0.0), 0.0), v3(Vec2::new(0.0, step.y), 0.0), Vec3::Y, rng(k, 3, 0.6, 2.0), c);
            }
        }
    }

    // Walls in courses, and a coping you can see from outside.
    for r in &runs {
        let (dir, len) = ((r.b - r.a).normalize(), r.a.distance(r.b));
        let n = v3(r.n, 0.0);
        let u = v3(dir, 0.0);
        let back = r.a - r.n * 4.0;
        quad(&mut b, [v3(back, -2.0), v3(back, -2.0) + u * len, v3(back, WALL) + u * len, v3(back, WALL)], n, st.seam);
        for row in 0..(WALL / COURSE) as u32 {
            let mut at = -(row as f32 % 2.0) * 29.0;
            let mut k = 0u64;
            while at < len {
                let w = 58.0;
                let (from, to) = (at.max(0.0), (at + w).min(len));
                at += w;
                k += 1;
                if to - from < 6.0 {
                    continue;
                }
                let s = seed ^ (row as u64 * 977 + k * 31) ^ ((r.a.x as i64 as u64) << 24) ^ ((r.a.y as i64 as u64) << 8);
                // Damp at the foot, soot at the top.
                let high = (row as f32 + 0.5) * COURSE / WALL;
                let c = if row == 4 { shade(st.trim, rng(s, 5, 0.62, 0.78)) } else { shade(st.wall, rng(s, 4, 0.80, 1.08) * (0.80 + 0.24 * high)) };
                stone(&mut b, v3(back, row as f32 * COURSE) + u * from, u * (to - from), Vec3::Y * COURSE, n, rng(s, 6, 2.0, 5.0), c);
            }
        }
        let (i0, i1) = (v3(r.a, WALL), v3(r.b, WALL));
        let o = v3(-r.n * 16.0, 0.0);
        quad(&mut b, [i0, i1, i1 + o, i0 + o], Vec3::Y, shade(st.wall, 0.62));
        quad(&mut b, [i0, i1, i1 - Vec3::Y * 7.0, i0 - Vec3::Y * 7.0], n, shade(st.wall, 0.86));
        for p in [r.a, r.b] {
            let c = shade(st.wall, 0.94);
            b.prism(v3(p, 0.0), 8, 21.0, 19.0, 12.0, PI / 8.0, Vec3::ZERO, 0.0, seed, c);
            b.prism(v3(p, 12.0), 8, 14.0, 12.5, WALL - 18.0, PI / 8.0, Vec3::ZERO, 0.0, seed, c);
            b.prism(v3(p, WALL - 6.0), 8, 14.0, 21.0, 14.0, PI / 8.0, Vec3::ZERO, 0.0, seed, shade(st.trim, 0.9));
        }
    }

    // Torches: an iron arm, a bowl and a flame.
    let mut lights = Vec::new();
    for (i, (p, n)) in torches(&runs).into_iter().enumerate() {
        let at = v3(p + n * 13.0, 92.0);
        let iron = [0.16, 0.15, 0.16, 1.0];
        b.prism(at + Vec3::Y * -14.0, 6, 2.2, 6.5, 12.0, 0.0, Vec3::ZERO, 0.0, seed, iron);
        b.boxy(v3(p + n * 6.0, 80.0), 5.0, 5.0, 5.0, 0.0, seed, iron);
        for k in 0..3u64 {
            let s = seed ^ (i as u64 * 7 + k);
            let lean = Vec3::new(rng(s, 1, -2.0, 2.0), 0.0, rng(s, 2, -2.0, 2.0));
            let c = if k == 0 { [1.0, 0.97, 0.80, 1.0] } else { st.flame };
            g.prism(at + lean * 0.8, 5, if k == 0 { 2.8 } else { 4.6 }, 0.3, rng(s, 3, 12.0, 20.0), k as f32, lean, 0.1, s, c);
        }
        lights.push(at + v3(n * 14.0, 10.0));
    }

    // The way out: a doorway of daylight at the back of the first room.
    let first = d.floors[0];
    let away = (first.at - d.floors[1].at).normalize_or_zero();
    let away = if away.x.abs() > away.y.abs() { Vec2::new(away.x.signum(), 0.0) } else { Vec2::new(0.0, away.y.signum()) };
    let door = first.at + away * (if away.x != 0.0 { first.half.x } else { first.half.y });
    let side = Vec2::new(away.y, away.x).abs();
    for s in [-1.0, 1.0] {
        b.boxy(v3(door + side * s * 42.0 - away * 6.0, 0.0), 20.0, 116.0, 20.0, 0.0, seed, shade(st.trim, 0.95));
    }
    let (lw, ld) = if side.x > 0.5 { (118.0, 24.0) } else { (24.0, 118.0) };
    b.boxy(v3(door - away * 6.0, 116.0), lw, 18.0, ld, 0.0, seed, shade(st.trim, 1.05));
    let (p0, p1) = (v3(door - side * 33.0 - away * 7.0, 0.0), v3(door + side * 33.0 - away * 7.0, 0.0));
    quad(&mut g, [p0, p1, p1 + Vec3::Y * 116.0, p0 + Vec3::Y * 116.0], v3(-away, 0.0), [0.86, 0.95, 1.0, 1.0]);

    // Things left along the walls, each its own mesh from the prop builder.
    let mut props = Vec::new();
    let taken = torches(&runs);
    for (i, r) in runs.iter().enumerate() {
        let len = r.a.distance(r.b);
        let n = (len / 210.0) as usize;
        for k in 0..n {
            let s = seed ^ ((i as u64) << 12) ^ k as u64;
            let p = r.a.lerp(r.b, (k as f32 + 0.5) / n as f32 + rng(s, 1, -0.1, 0.1)) + r.n * 27.0;
            // Not under a torch, in a doorway or on the way in.
            if taken.iter().any(|(q, _)| q.distance(p) < 62.0) || p.distance(door) < 120.0 || rng(s, 2, 0.0, 1.0) < 0.25 {
                continue;
            }
            let room = d.floors.iter().filter(|f| f.has(p)).map(|f| f.half.min_element()).fold(0.0, f32::max);
            if room < 90.0 {
                continue;
            }
            let fam = st.props[(rng(s, 3, 0.0, 1.0) * st.props.len() as f32) as usize % st.props.len()];
            let turn = r.n.x.atan2(r.n.y) + PI;
            props.push((
                prop_mesh_family(s, fam),
                Transform::from_translation(v3(p, 0.0)).with_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::splat(rng(s, 4, 1.7, 2.3))),
            ));
        }
    }
    Built { stone: done(b), glow: done(g), lights, props }
}

/// A portcullis across `wide` units.
fn gate_mesh(wide: f32, along_x: bool, act: Act) -> Mesh {
    let mut b = Builder::default();
    let st = style(act);
    let iron = [0.24, 0.23, 0.25, 1.0];
    let n = (wide / 17.0).round() as i32;
    let put = |t: f32, y: f32| if along_x { Vec3::new(0.0, y, t) } else { Vec3::new(t, y, 0.0) };
    for i in 0..=n {
        let t = (i as f32 / n as f32 - 0.5) * (wide - 12.0);
        b.prism(put(t, 0.0), 4, 1.0, 3.6, 10.0, 0.0, Vec3::ZERO, 0.0, 3, iron);
        b.prism(put(t, 10.0), 6, 3.6, 3.6, 124.0, 0.0, Vec3::ZERO, 0.0, 3, iron);
    }
    for y in [28.0, 62.0, 96.0] {
        let (w, d) = if along_x { (6.0, wide) } else { (wide, 6.0) };
        b.boxy(put(0.0, y), w, 6.0, d, 0.0, 5, shade(iron, 1.25));
    }
    let (w, d) = if along_x { (20.0, wide + 14.0) } else { (wide + 14.0, 20.0) };
    b.boxy(put(0.0, 130.0), w, 20.0, d, 0.0, 5, shade(st.trim, 0.9));
    done(b)
}

/// The door out in the open country: a gabled stone porch over a dark way
/// down. Front faces -Z.
fn porch(act: Act) -> (Mesh, Mesh) {
    let st = style(act);
    let (mut b, mut g) = (Builder::default(), Builder::default());
    let s = 77 + act as u64;
    for i in 0..4 {
        let w = 190.0 - i as f32 * 14.0;
        b.boxy(Vec3::new(0.0, i as f32 * 5.0 - 14.0, 30.0 + i as f32 * 4.0), w, 19.0, 150.0 - i as f32 * 14.0, 0.0, s + i as u64, shade(st.flag, 0.9 + 0.05 * i as f32));
    }
    let y = 20.0;
    for x in [-66.0, 66.0] {
        for z in [-22.0, 74.0] {
            b.boxy(Vec3::new(x, y, z), 34.0, 12.0, 34.0, 0.0, s, shade(st.wall, 0.85));
            b.prism(Vec3::new(x, y + 12.0, z), 10, 13.0, 11.0, 104.0, 0.0, Vec3::ZERO, 0.03, s, st.wall);
            b.prism(Vec3::new(x, y + 116.0, z), 10, 11.0, 19.0, 12.0, 0.0, Vec3::ZERO, 0.0, s, st.trim);
        }
        // Side walls behind the pillars, and a fire bowl in front.
        b.boxy(Vec3::new(x, y, 34.0), 16.0, 122.0, 92.0, 0.0, s, shade(st.wall, 0.9));
        b.prism(Vec3::new(x * 1.42, -6.0, -58.0), 6, 7.0, 4.0, 42.0, 0.0, Vec3::ZERO, 0.0, s, [0.2, 0.19, 0.2, 1.0]);
        b.prism(Vec3::new(x * 1.42, 36.0, -58.0), 8, 6.0, 15.0, 10.0, 0.0, Vec3::ZERO, 0.0, s, [0.24, 0.22, 0.22, 1.0]);
        for k in 0..5u64 {
            let a = TAU * k as f32 / 5.0;
            let o = Vec3::new(a.cos(), 0.0, a.sin()) * if k == 0 { 0.0 } else { 5.0 };
            g.prism(Vec3::new(x * 1.42, 45.0, -58.0) + o, 5, 5.0, 0.4, rng(s, k, 14.0, 26.0), a, -o * 0.6, 0.1, s ^ k, if k == 0 { [1.0, 0.97, 0.8, 1.0] } else { st.flame });
        }
    }
    b.boxy(Vec3::new(0.0, y + 128.0, 26.0), 176.0, 20.0, 138.0, 0.0, s, st.wall);
    b.boxy(Vec3::new(0.0, y + 148.0, 26.0), 190.0, 7.0, 150.0, 0.0, s, st.trim);
    // The gable, solid from front to back.
    let (top, eave) = (y + 212.0, y + 155.0);
    let (f, k) = (-46.0, 98.0);
    let (l, r, t) = (-94.0, 94.0, 0.0);
    let c = shade(st.wall, 0.95);
    for (z, n) in [(f, Vec3::NEG_Z), (k, Vec3::Z)] {
        quad(&mut b, [Vec3::new(l, eave, z), Vec3::new(r, eave, z), Vec3::new(t, top, z), Vec3::new(t, top, z)], n, c);
    }
    for (x, nx) in [(l, -0.52f32), (r, 0.52)] {
        // Courses of slate rather than one sheet.
        for i in 0..5 {
            let (a, e) = (i as f32 / 5.0, (i as f32 + 1.0) / 5.0);
            let p = |q: f32| Vec2::new(x + (t - x) * q, eave + (top - eave) * q);
            let lift = Vec3::new(nx, 0.85, 0.0) * 3.0;
            let (p0, p1) = (p(a), p(e));
            quad(
                &mut b,
                [
                    Vec3::new(p0.x, p0.y, f - 6.0) + lift,
                    Vec3::new(p0.x, p0.y, k + 6.0) + lift,
                    Vec3::new(p1.x, p1.y, k + 6.0) + lift * 0.3,
                    Vec3::new(p1.x, p1.y, f - 6.0) + lift * 0.3,
                ],
                Vec3::new(nx, 0.85, 0.0),
                shade(st.seam, 1.5 + 0.12 * (i % 2) as f32),
            );
        }
    }
    // The dark inside, with a light a long way down.
    quad(&mut b, [Vec3::new(-58.0, y, 60.0), Vec3::new(58.0, y, 60.0), Vec3::new(58.0, y + 128.0, 60.0), Vec3::new(-58.0, y + 128.0, 60.0)], Vec3::NEG_Z, [0.02, 0.02, 0.025, 1.0]);
    for i in 0..4 {
        let q = i as f32;
        let (w, h) = (30.0 - q * 6.0, 84.0 - q * 18.0);
        let e = 0.16 + 0.22 * q;
        quad(&mut g, [Vec3::new(-w, y, 58.0 - q), Vec3::new(w, y, 58.0 - q), Vec3::new(w, y + h, 58.0 - q), Vec3::new(-w, y + h, 58.0 - q)], Vec3::NEG_Z, shade(st.flame, e));
    }
    (done(b), done(g))
}

/// A gate across a passage; opens when these bosses are down.
#[derive(Component)]
pub struct Gate(pub u8);
#[derive(Component)]
pub struct Torch(f32);

/// Torchlight as a daylight-exposed camera has to see it.
const LUMENS: f32 = 3.4e9;

/// Entrances on the map, spawned with the rest of an act's scenery.
pub fn spawn_doors(c: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, act: Act) {
    for d in DUNGEONS.iter().filter(|d| d.act == act) {
        let (stone, glow) = porch(act);
        let y = crate::terrain_height(act, d.at.x, d.at.y);
        // Facing the inn, where people come from.
        let turn = d.at.x.atan2(d.at.y);
        let tf = Transform::from_xyz(d.at.x, y, d.at.y).with_rotation(Quat::from_rotation_y(turn));
        c.spawn((
            Mesh3d(meshes.add(stone)),
            MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.9, ..default() })),
            tf,
            Terrain,
        ))
        .with_children(|p| {
            for x in [-66.0f32, 66.0] {
                p.spawn((Transform::from_xyz(x, 0.0, 30.0), Visibility::Hidden, crate::SolidProp { radius: 34.0 }));
            }
        });
        c.spawn((Mesh3d(meshes.add(glow)), MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, ..default() })), tf, Terrain));
    }
}

fn spawn_hall(c: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, d: &'static Dungeon) {
    let st = style(d.act);
    let built = build_hall(d);
    let plain = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.86, reflectance: 0.3, ..default() });
    let glow = materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, ..default() });
    c.spawn((Mesh3d(meshes.add(built.stone)), MeshMaterial3d(plain.clone()), Transform::default(), Terrain));
    c.spawn((Mesh3d(meshes.add(built.glow)), MeshMaterial3d(glow), Transform::default(), Terrain));
    for (m, t) in built.props {
        c.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(plain.clone()), t, Terrain));
    }
    for (i, at) in built.lights.into_iter().enumerate() {
        c.spawn((
            PointLight { intensity: LUMENS, range: 620.0, radius: 6.0, color: st.light, shadows_enabled: false, ..default() },
            Transform::from_translation(at),
            Torch(i as f32 * 2.4),
            Terrain,
        ));
    }
    for f in d.floors.iter().filter(|f| f.gate != 0) {
        for (p, along_x, wide) in gates(d, f) {
            c.spawn((Mesh3d(meshes.add(gate_mesh(wide, along_x, d.act))), MeshMaterial3d(plain.clone()), Transform::from_translation(v3(p, 0.0)), Gate(f.gate), Terrain));
        }
    }
    // What lies past the walls: a lake of fire, black water, or a garden
    // nobody has been able to reach for some time.
    let lake = |c: &mut Commands, meshes: &mut Assets<Mesh>, m: Handle<StandardMaterial>, y: f32| {
        c.spawn((Mesh3d(meshes.add(Plane3d::default().mesh().size(7000.0, 7000.0))), MeshMaterial3d(m), Transform::from_xyz(0.0, y, 0.0), Terrain));
    };
    match d.id {
        "underforge" => {
            let m = materials.add(StandardMaterial { base_color: Color::srgb(0.42, 0.09, 0.015), unlit: true, ..default() });
            lake(c, meshes, m, -70.0);
        }
        "archive" => {
            let m = materials.add(StandardMaterial { base_color: Color::srgb(0.01, 0.05, 0.06), perceptual_roughness: 0.12, reflectance: 0.7, ..default() });
            lake(c, meshes, m, -40.0);
        }
        "cloister" => {
            c.spawn((Mesh3d(meshes.add(garden())), MeshMaterial3d(plain), Transform::from_xyz(0.0, 0.0, 170.0), Terrain));
            c.spawn((
                PointLight { intensity: LUMENS * 2.0, range: 700.0, color: Color::srgb(0.70, 0.95, 1.0), ..default() },
                Transform::from_xyz(0.0, 150.0, 170.0),
                Terrain,
            ));
        }
        _ => {}
    }
}

/// The court in the middle of the cloister, and its fountain.
fn garden() -> Mesh {
    let mut b = Builder::default();
    let (w, d) = (302.0, 272.0);
    quad(&mut b, [Vec3::new(-w, -1.0, -d), Vec3::new(w, -1.0, -d), Vec3::new(w, -1.0, d), Vec3::new(-w, -1.0, d)], Vec3::Y, [0.20, 0.34, 0.14, 1.0]);
    let pale = [0.72, 0.70, 0.60, 1.0];
    let water = [0.30, 0.62, 0.70, 1.0];
    b.prism(Vec3::ZERO, 16, 78.0, 74.0, 16.0, 0.0, Vec3::ZERO, 0.0, 1, pale);
    b.prism(Vec3::Y * 12.0, 16, 66.0, 66.0, 5.0, 0.0, Vec3::ZERO, 0.0, 2, water);
    b.prism(Vec3::Y * 14.0, 8, 12.0, 8.0, 46.0, 0.0, Vec3::ZERO, 0.0, 3, pale);
    b.prism(Vec3::Y * 58.0, 14, 8.0, 36.0, 12.0, 0.0, Vec3::ZERO, 0.0, 4, pale);
    b.prism(Vec3::Y * 66.0, 14, 30.0, 30.0, 5.0, 0.0, Vec3::ZERO, 0.0, 5, water);
    // The water climbs.
    for k in 0..9u64 {
        let a = TAU * k as f32 / 9.0;
        let o = Vec3::new(a.cos(), 0.0, a.sin());
        b.prism(o * 58.0 + Vec3::Y * 17.0, 4, 2.4, 1.2, 54.0, a, -o * 30.0, 0.0, k, water);
    }
    for k in 0..46u64 {
        let p = Vec3::new(rng(k, 1, -w + 24.0, w - 24.0), 0.0, rng(k, 2, -d + 24.0, d - 24.0));
        if p.length() < 100.0 {
            continue;
        }
        let r = rng(k, 3, 13.0, 30.0);
        let green = [rng(k, 4, 0.14, 0.30), rng(k, 5, 0.32, 0.50), rng(k, 6, 0.10, 0.20), 1.0];
        b.blob(p + Vec3::Y * r * 0.6, Vec3::new(r, r * 0.8, r), 5, 8, 0.12, k, green);
        for j in 0..4u64 {
            let q = p + Vec3::new(rng(k, 10 + j, -r, r) * 0.7, r * 1.25, rng(k, 20 + j, -r, r) * 0.7);
            b.blob(q, Vec3::splat(3.2), 3, 5, 0.0, k, if k % 2 == 0 { [0.92, 0.36, 0.44, 1.0] } else { [0.96, 0.88, 0.50, 1.0] });
        }
    }
    done(b)
}

// ─── Systems ─────────────────────────────────────────────────────────────────

/// Put up the hall when we go in, and the land again when we come out.
#[allow(clippy::too_many_arguments)]
pub fn swap_scenery(
    mut c: Commands,
    session: Res<crate::Session>,
    mut was: Local<Option<&'static str>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    ground: Res<crate::GroundDetail>,
    server: Res<AssetServer>,
    old: Query<Entity, With<Terrain>>,
    rings: Query<Entity, With<Ring>>,
    gates: Query<(Entity, &Gate)>,
) {
    let now = here();
    if *was != now.map(|(d, _)| d.id) {
        *was = now.map(|(d, _)| d.id);
        for e in &old {
            c.entity(e).despawn_recursive();
        }
        for e in &rings {
            c.entity(e).despawn_recursive();
        }
        c.remove_resource::<SceneryQueue>();
        match now {
            Some((d, _)) => {
                c.insert_resource(crate::CameraBlockers::default());
                spawn_hall(&mut c, &mut meshes, &mut materials, d);
            }
            None => crate::spawn_act_scenery(&mut c, &mut meshes, ground.clone(), &mut materials, &server, session.act),
        }
        return;
    }
    if let Some((_, down)) = now {
        for (e, g) in &gates {
            if g.0 & !down == 0 {
                c.entity(e).despawn_recursive();
            }
        }
    }
}

/// No sky down here: overrides what the weather systems just set.
#[allow(clippy::type_complexity)]
pub fn gloom(
    session: Res<crate::Session>,
    time: Res<Time>,
    mut was: Local<Option<bool>>,
    mut ambient: ResMut<AmbientLight>,
    mut clear: ResMut<ClearColor>,
    mut sun: Query<(&mut Transform, &mut DirectionalLight), With<crate::atmosphere::Sun>>,
    mut sky: Query<
        &mut Visibility,
        Or<(With<crate::skydome::SkyDome>, With<crate::skydome::SunDisc>, With<crate::skydome::MoonDisc>, With<crate::skydome::StarField>)>,
    >,
    mut cam: Query<(&mut DistanceFog, Option<&mut bevy::pbr::environment_map::EnvironmentMapLight>), With<crate::MainCamera>>,
    mut torches: Query<(&Torch, &mut PointLight)>,
) {
    if !inside() {
        if let Some(shadows) = was.take() {
            for mut v in &mut sky {
                *v = Visibility::Inherited;
            }
            for (_, mut s) in &mut sun {
                s.shadows_enabled = shadows;
            }
            clear.0 = Color::srgb(0.45, 0.62, 0.82);
        }
        return;
    }
    let st = style(session.act);
    if was.is_none() {
        *was = Some(sun.iter().next().map_or(true, |(_, s)| s.shadows_enabled));
        clear.0 = st.void;
    }
    for mut v in &mut sky {
        *v = Visibility::Hidden;
    }
    // A cold light from above keeps shapes readable between the torches.
    for (mut t, mut s) in &mut sun {
        *t = Transform::IDENTITY.looking_to(Vec3::new(0.35, -1.0, -0.55), Vec3::Y);
        s.illuminance = 7_500.0;
        s.color = st.fill;
        s.shadows_enabled = false;
    }
    ambient.brightness = 900.0;
    ambient.color = st.fill;
    for (mut fog, env) in &mut cam {
        fog.color = st.void;
        fog.falloff = FogFalloff::Exponential { density: 0.00042 };
        if let Some(mut env) = env {
            env.intensity = 500.0;
        }
    }
    let t = time.elapsed_secs();
    for (k, mut l) in &mut torches {
        l.intensity = LUMENS * (1.0 + 0.10 * (t * 7.3 + k.0).sin() + 0.07 * (t * 12.7 + k.0 * 1.7).sin());
    }
}

/// A circle on the floor; `fill` is the part that grows.
#[derive(Component)]
pub struct Ring {
    born: f32,
    secs: f32,
    kind: u8,
}
#[derive(Component)]
pub struct RingFill;

#[derive(Default)]
pub struct RingKit(Option<(Handle<Mesh>, Handle<Mesh>, [Handle<StandardMaterial>; 6])>);

/// Unit annulus from `inner` to 1, lying flat and facing up.
fn annulus(inner: f32) -> Mesh {
    let mut b = Builder::default();
    let n = 56;
    for i in 0..n {
        let (a, e) = (TAU * i as f32 / n as f32, TAU * (i + 1) as f32 / n as f32);
        let p = |r: f32, t: f32| Vec3::new(t.cos() * r, 0.0, t.sin() * r);
        quad(&mut b, [p(inner, a), p(1.0, a), p(1.0, e), p(inner, e)], Vec3::Y, [1.0; 4]);
    }
    b.finish()
}

pub fn draw_rings(
    mut c: Commands,
    time: Res<Time>,
    mut session: ResMut<crate::Session>,
    mut kit: Local<RingKit>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut rings: Query<(Entity, &Ring, &Children, &mut Transform), Without<RingFill>>,
    mut fills: Query<&mut Transform, With<RingFill>>,
) {
    let now = time.elapsed_secs();
    if !session.teles.is_empty() {
        let (edge, disc, mats) = kit
            .0
            .get_or_insert_with(|| {
                let mut m = |r: f32, g: f32, b: f32, a: f32| {
                    materials.add(StandardMaterial { base_color: Color::srgba(r, g, b, a), alpha_mode: AlphaMode::Blend, unlit: true, fog_enabled: false, ..default() })
                };
                let mats = [
                    m(1.0, 0.30, 0.12, 0.95),
                    m(1.0, 0.16, 0.06, 0.38),
                    m(0.55, 0.95, 1.0, 0.95),
                    m(0.40, 0.80, 1.0, 0.30),
                    m(1.0, 0.62, 0.10, 0.90),
                    m(1.0, 0.45, 0.05, 0.42),
                ];
                (meshes.add(annulus(0.93)), meshes.add(annulus(0.0)), mats)
            })
            .clone();
        for t in std::mem::take(&mut session.teles) {
            let k = match t.kind {
                RING_SAFE => 2,
                RING_BURN => 4,
                _ => 0,
            };
            // Stacked by kind so overlapping circles do not shimmer.
            let y = crate::terrain_height(session.act, t.x, t.y) + 3.0 + k as f32 * 0.4;
            c.spawn((
                Ring { born: now, secs: t.secs.max(0.1), kind: t.kind },
                Transform::from_xyz(t.x, y, t.y).with_scale(Vec3::new(t.r, 1.0, t.r)),
                Visibility::Inherited,
            ))
            .with_children(|p| {
                p.spawn((Mesh3d(edge.clone()), MeshMaterial3d(mats[k].clone()), Transform::from_xyz(0.0, 0.3, 0.0)));
                p.spawn((Mesh3d(disc.clone()), MeshMaterial3d(mats[k + 1].clone()), Transform::from_scale(Vec3::splat(0.02)), RingFill));
            });
        }
    }
    for (e, r, kids, mut tf) in &mut rings {
        let q = (now - r.born) / r.secs;
        if q >= 1.0 {
            c.entity(e).despawn_recursive();
            continue;
        }
        for k in kids {
            if let Ok(mut f) = fills.get_mut(*k) {
                // A warning fills up; a burning patch or a shelter is all there.
                let s = match r.kind {
                    RING_BURN => 1.0 - 0.04 * (now * 9.0).sin().abs(),
                    RING_SAFE => 1.0,
                    _ => q,
                };
                f.scale = Vec3::new(s.max(0.02), 1.0, s.max(0.02));
            }
        }
        if r.kind == RING_SAFE {
            tf.rotation = Quat::from_rotation_y(now * 0.6);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walls_close_around_every_floor() {
        for d in &DUNGEONS {
            let (runs, cells) = outline(d.floors);
            // A closed outline: as many corners enter as leave, and walking
            // out of the hall anywhere crosses a wall.
            let area: f32 = cells.iter().map(|(l, h)| (h.x - l.x) * (h.y - l.y)).sum();
            // Shoelace over the runs gives the same area when they close.
            let mut twice = 0.0;
            for r in &runs {
                // Outward normal is -n; divergence theorem on (x, y).
                let mid = (r.a + r.b) * 0.5;
                twice += mid.dot(-r.n) * r.a.distance(r.b);
            }
            assert!((twice * 0.5 - area).abs() < area * 1e-3, "{}: outline is open ({} vs {area})", d.id, twice * 0.5);
            for r in &runs {
                let mid = (r.a + r.b) * 0.5;
                assert!(d.floors.iter().any(|f| f.has(mid + r.n * 2.0)), "{}: a wall faces nothing", d.id);
                assert!(!d.floors.iter().any(|f| f.has(mid - r.n * 2.0)), "{}: a wall inside a room", d.id);
            }
        }
    }

    #[test]
    fn gates_stand_in_their_doorways() {
        for d in &DUNGEONS {
            for f in d.floors.iter().filter(|f| f.gate != 0) {
                let g = gates(d, f);
                assert_eq!(g.len(), 2);
                for (p, _, wide) in g {
                    assert!(f.has(p), "{}: gate at {p} is outside its door", d.id);
                    assert!(wide <= 160.0, "{}: gate runs the wrong way", d.id);
                }
            }
        }
    }

    #[test]
    fn halls_are_lit_and_light_enough_to_draw() {
        for d in &DUNGEONS {
            let b = build_hall(d);
            assert!((8..=60).contains(&b.lights.len()), "{}: {} torches", d.id, b.lights.len());
            for f in d.floors.iter().filter(|f| f.gate == 0) {
                let near = b.lights.iter().map(|l| Vec2::new(l.x, l.z).distance(f.at)).fold(f32::MAX, f32::min);
                assert!(near < 420.0, "{}: floor at {} is dark", d.id, f.at);
            }
            let tris = b.stone.indices().map_or(b.stone.count_vertices(), |i| i.len()) / 3;
            assert!(tris < 90_000, "{}: {tris} triangles", d.id);
        }
    }

    #[test]
    fn every_hall_boss_has_a_body() {
        for d in &DUNGEONS {
            for b in &d.bosses {
                assert!(crate::figures::body(b.tag).is_some(), "{} has no body", b.tag);
            }
        }
    }

    /// Height range and least depth above water around a spot.
    fn ground(act: Act, x: f32, y: f32) -> (f32, f32) {
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for i in -4..=4 {
            for j in -4..=4 {
                let h = crate::terrain_height(act, x + i as f32 * 35.0, y + j as f32 * 35.0);
                lo = lo.min(h);
                hi = hi.max(h);
            }
        }
        (hi - lo, crate::terrain::water_level(act).map_or(f32::MAX, |w| lo - w))
    }

    #[test]
    fn every_entrance_stands_on_dry_level_ground() {
        let mut bad = Vec::new();
        for d in &DUNGEONS {
            let (range, dry) = ground(d.act, d.at.x, d.at.y);
            if range > 40.0 || dry < 4.0 {
                let mut near: Vec<(f32, f32, f32, f32)> = Vec::new();
                for i in -12..=12 {
                    for j in -12..=12 {
                        let (x, y) = (d.at.x + i as f32 * 40.0, d.at.y + j as f32 * 40.0);
                        let (r, w) = ground(d.act, x, y);
                        if r <= 30.0 && w >= 6.0 {
                            near.push(((x - d.at.x).hypot(y - d.at.y), x, y, r));
                        }
                    }
                }
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                bad.push(format!("{}: range {range}, above water {dry}; try {:?}", d.id, &near[..near.len().min(8)]));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
