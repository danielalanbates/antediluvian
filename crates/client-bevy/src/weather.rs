// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Weather: rain, snow, falling ash, blown dust and mist, in spells.
//!
//! Which spell a land is in is worked out from the clock alone, so everybody
//! standing together is rained on together and the server is not asked. Every
//! drop is part of one mesh that repeats with a fixed period; moving that
//! mesh by whole periods as the camera walks cannot be seen, so the drops
//! hang in the world rather than on the camera, for a single draw call.

use std::sync::RwLock;

use antediluvia_protocol::Act;
use bevy::pbr::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::view::NoFrustumCulling;

use crate::propgen::h01;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sky {
    Fair,
    Rain,
    Snow,
    Ash,
    Dust,
    Mist,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weather {
    pub sky: Sky,
    /// 0 none .. 1 all it has.
    pub strength: f32,
}

/// Length of a spell in seconds, and how long one takes to come and go.
const SPELL: f64 = 600.0;
const EASE: f64 = 50.0;

/// Chance of each spell per land; what is left over is fair.
fn climate(act: Act) -> &'static [(Sky, f32)] {
    match act {
        Act::Eden => &[(Sky::Rain, 0.24), (Sky::Mist, 0.12)],
        Act::Hermon => &[(Sky::Snow, 0.42), (Sky::Mist, 0.14)],
        Act::Nephilim => &[(Sky::Ash, 0.36), (Sky::Dust, 0.20)],
        Act::Enoch => &[(Sky::Dust, 0.24), (Sky::Rain, 0.20)],
        Act::Flood => &[(Sky::Rain, 1.0)],
    }
}

/// The weather over `act` at `unix` seconds.
pub fn weather_at(act: Act, unix: f64) -> Weather {
    let n = (unix / SPELL).floor();
    let roll = |salt: u64| h01((n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ ((act as u8 as u64) << 40) ^ salt);
    let mut left = roll(0xA1);
    let mut sky = Sky::Fair;
    for (s, chance) in climate(act) {
        if left < *chance {
            sky = *s;
            break;
        }
        left -= chance;
    }
    if sky == Sky::Fair {
        return Weather { sky, strength: 0.0 };
    }
    let at = unix - n * SPELL;
    let ease = (at.min(SPELL - at) / EASE).clamp(0.0, 1.0) as f32;
    let peak = 0.55 + 0.45 * roll(0xB2);
    // The flood never stops; it only slackens.
    let floor = if act == Act::Flood { 0.5 } else { 0.0 };
    Weather { sky, strength: floor + (peak - floor) * ease * ease * (3.0 - 2.0 * ease) }
}

static FORCED: RwLock<Option<Weather>> = RwLock::new(None);

/// The developer console's `weather rain 0.8` / `weather auto`.
pub fn force(words: &[&str]) -> bool {
    let sky = match words.first().copied() {
        Some("auto") => {
            *FORCED.write().unwrap() = None;
            return true;
        }
        Some("fair") => Sky::Fair,
        Some("rain") => Sky::Rain,
        Some("snow") => Sky::Snow,
        Some("ash") => Sky::Ash,
        Some("dust") => Sky::Dust,
        Some("mist") => Sky::Mist,
        _ => return false,
    };
    let strength = words.get(1).and_then(|w| w.parse::<f32>().ok()).unwrap_or(1.0).clamp(0.0, 1.0);
    *FORCED.write().unwrap() = Some(Weather { sky, strength: if sky == Sky::Fair { 0.0 } else { strength } });
    true
}

fn unix_now() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::now() / 1000.0;
    #[cfg(not(target_arch = "wasm32"))]
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

/// The weather here and now; none of it reaches under the ground.
pub fn now(act: Act) -> Weather {
    if crate::dungeon::inside() {
        return Weather { sky: Sky::Fair, strength: 0.0 };
    }
    FORCED.read().unwrap().unwrap_or_else(|| weather_at(act, unix_now()))
}

impl Weather {
    /// What it does to the colour of sky and far hills alike.
    pub fn cast(&self) -> [f32; 3] {
        let full = match self.sky {
            Sky::Fair => [1.0, 1.0, 1.0],
            Sky::Rain => [0.70, 0.64, 0.58],
            Sky::Snow => [0.92, 0.88, 0.84],
            Sky::Ash => [0.66, 0.60, 0.58],
            Sky::Dust => [0.98, 0.86, 0.68],
            Sky::Mist => [0.94, 0.94, 0.94],
        };
        full.map(|v| 1.0 + (v - 1.0) * self.strength)
    }

    /// How much of the sun or moon gets through.
    pub fn sun(&self) -> f32 {
        let blocked = match self.sky {
            Sky::Fair => 0.0,
            Sky::Rain => 0.68,
            Sky::Snow => 0.48,
            Sky::Ash => 0.55,
            Sky::Dust => 0.40,
            Sky::Mist => 0.35,
        };
        1.0 - blocked * self.strength
    }

    /// How many times thicker the air is.
    pub fn haze(&self) -> f32 {
        let more = match self.sky {
            Sky::Fair => 0.0,
            Sky::Rain => 1.6,
            Sky::Snow => 2.6,
            Sky::Ash => 1.8,
            Sky::Dust => 3.2,
            Sky::Mist => 5.5,
        };
        1.0 + more * self.strength
    }

    /// Whether the discs of sun and moon, and the stars, are hidden.
    pub fn overcast(&self) -> bool {
        self.strength > 0.35 && self.sky != Sky::Fair
    }

    /// Volume of the falling-rain and of the wind loop.
    pub fn sound(&self) -> (f32, f32) {
        match self.sky {
            Sky::Rain => (self.strength, 0.0),
            Sky::Snow => (0.0, 0.5 * self.strength),
            Sky::Dust => (0.0, 0.8 * self.strength),
            _ => (0.0, 0.0),
        }
    }
}

// ─── What falls ──────────────────────────────────────────────────────────────

/// The drops repeat this often along the ground and upwards.
const WIDE: f32 = 180.0;
const TALL: f32 = 150.0;

struct Fall {
    /// Drops in one repeat.
    n: usize,
    /// Half length and half width of one, in the direction it falls.
    size: (f32, f32),
    /// Units a second; y is down.
    speed: Vec3,
    colour: [f32; 4],
}

fn fall(sky: Sky) -> Option<Fall> {
    Some(match sky {
        Sky::Rain => Fall { n: 150, size: (8.0, 0.13), speed: Vec3::new(46.0, -430.0, 14.0), colour: [0.72, 0.80, 0.88, 0.42] },
        Sky::Snow => Fall { n: 120, size: (0.55, 0.55), speed: Vec3::new(16.0, -34.0, 9.0), colour: [0.97, 0.98, 1.0, 0.92] },
        Sky::Ash => Fall { n: 60, size: (0.70, 0.42), speed: Vec3::new(12.0, -20.0, -7.0), colour: [0.24, 0.22, 0.21, 0.85] },
        Sky::Dust => Fall { n: 60, size: (6.0, 0.16), speed: Vec3::new(260.0, -14.0, 60.0), colour: [0.86, 0.73, 0.54, 0.34] },
        Sky::Fair | Sky::Mist => return None,
    })
}

/// 3 x 3 x 3 repeats of one block of drops, each two crossed blades.
fn drops(f: &Fall) -> Mesh {
    let along = f.speed.normalize();
    let side = along.any_orthonormal_vector();
    let other = along.cross(side);
    let (mut pos, mut nor, mut idx) = (Vec::new(), Vec::new(), Vec::<u32>::new());
    for i in 0..f.n as u64 {
        let h = |k: u64| h01(i.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ k);
        let at = Vec3::new(h(1) * WIDE, h(2) * TALL, h(3) * WIDE);
        let grow = 0.7 + 0.6 * h(4);
        for cell in 0..27 {
            let shift = Vec3::new((cell % 3) as f32 - 1.0, (cell / 9) as f32 - 1.0, (cell / 3 % 3) as f32 - 1.0);
            let c = at + shift * Vec3::new(WIDE, TALL, WIDE);
            for s in [side, other] {
                let (l, w) = (along * f.size.0 * grow, s * f.size.1 * grow);
                let b = pos.len() as u32;
                pos.extend([(c - l).to_array(), (c + w).to_array(), (c + l).to_array(), (c - w).to_array()]);
                nor.extend([[0.0, 1.0, 0.0]; 4]);
                idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_indices(Indices::U32(idx))
}

/// Where the block goes: scrolled by the fall, then moved by whole repeats
/// so that the camera is in its middle cell.
fn place(cam: Vec3, speed: Vec3, t: f64) -> Vec3 {
    let one = |cam: f32, v: f32, period: f32| {
        let off = ((v as f64 * t).rem_euclid(period as f64)) as f32;
        ((cam - off) / period).floor() * period + off
    };
    Vec3::new(one(cam.x, speed.x, WIDE), one(cam.y, speed.y, TALL), one(cam.z, speed.z, WIDE))
}

#[derive(Component)]
pub struct Falling(Sky);

#[allow(clippy::type_complexity)]
pub fn fall_system(
    mut commands: Commands,
    session: Res<crate::Session>,
    opts: Res<crate::options::Options>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cam: Query<&Transform, (With<crate::MainCamera>, Without<Falling>)>,
    mut on: Query<(Entity, &Falling, &mut Transform, &MeshMaterial3d<StandardMaterial>)>,
    mut shown: Local<f32>,
) {
    let w = now(session.act);
    // Plain pictures keep the light of the weather and leave out the drops.
    let want = fall(w.sky).filter(|_| w.strength > 0.03 && opts.detail > 0);
    let Ok(cam) = cam.get_single() else { return };
    let mut there = false;
    for (e, f, mut tf, mat) in &mut on {
        match &want {
            Some(k) if f.0 == w.sky => {
                there = true;
                tf.translation = place(cam.translation, k.speed, time.elapsed_secs_f64());
                if (w.strength - *shown).abs() > 0.02 {
                    *shown = w.strength;
                    if let Some(m) = materials.get_mut(&mat.0) {
                        m.base_color.set_alpha(k.colour[3] * w.strength);
                    }
                }
            }
            _ => commands.entity(e).despawn(),
        }
    }
    if let (Some(k), false) = (want, there) {
        *shown = w.strength;
        let [r, g, b, a] = k.colour;
        commands.spawn((
            Mesh3d(meshes.add(drops(&k))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgba(r, g, b, a * w.strength),
                unlit: true,
                cull_mode: None,
                alpha_mode: AlphaMode::Blend,
                ..default()
            })),
            Transform::from_translation(place(cam.translation, k.speed, time.elapsed_secs_f64())),
            (NotShadowCaster, NotShadowReceiver, NoFrustumCulling),
            Falling(w.sky),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_land_has_its_own_weather_and_fair_days_too() {
        for act in Act::ALL {
            let mut seen = std::collections::HashSet::new();
            let (mut fair, days) = (0, 400);
            for i in 0..days {
                let w = weather_at(act, i as f64 * SPELL + SPELL / 2.0);
                assert!((0.0..=1.0).contains(&w.strength));
                fair += (w.sky == Sky::Fair) as i32;
                seen.insert(w.sky);
            }
            if act == Act::Flood {
                assert_eq!(seen.len(), 1, "it rained and did not stop");
            } else {
                assert_eq!(seen.len(), 3, "{act:?}");
                assert!(fair * 100 / days > 35, "{act:?} is fair {fair} in {days}");
            }
        }
    }

    #[test]
    fn weather_comes_and_goes_without_a_jump() {
        for act in Act::ALL {
            let mut last = weather_at(act, 0.0).strength;
            for s in 1..20_000 {
                let v = weather_at(act, s as f64).strength;
                assert!((v - last).abs() < 0.04, "{act:?} jumps at {s}");
                last = v;
            }
        }
    }

    #[test]
    fn walking_never_moves_a_drop() {
        // The same instant seen from two places differs by whole repeats.
        let v = Vec3::new(46.0, -430.0, 14.0);
        for (a, b) in [(0.0, 900.0), (-3300.0, 17.0), (178.0, 182.0)] {
            let d = place(Vec3::splat(a), v, 1234.5) - place(Vec3::splat(b), v, 1234.5);
            for (d, p) in [(d.x, WIDE), (d.y, TALL), (d.z, WIDE)] {
                assert!((d / p - (d / p).round()).abs() < 1e-2, "{d} is not a whole {p}");
            }
            let at = place(Vec3::splat(a), v, 1234.5);
            assert!(at.x <= a + 0.1 && a < at.x + WIDE + 0.1, "the camera is in the middle cell");
        }
    }

    #[test]
    fn weather_only_ever_dims() {
        for sky in [Sky::Fair, Sky::Rain, Sky::Snow, Sky::Ash, Sky::Dust, Sky::Mist] {
            let w = Weather { sky, strength: 1.0 };
            assert!(w.cast().iter().all(|c| (0.5..=1.0).contains(c)));
            assert!((0.3..=1.0).contains(&w.sun()) && w.haze() >= 1.0);
            assert_eq!(Weather { sky, strength: 0.0 }.cast(), [1.0; 3]);
        }
        assert!(!force(&["hail"]));
    }
}
