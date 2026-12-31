// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Footsteps of the player's own character, by what is underfoot.

use antediluvia_protocol::Act;
use bevy::audio::{PlaybackSettings, Volume};
use bevy::prelude::*;

use crate::audio::AudioAssets;
use crate::terrain::{road_dist, square_dist, water_level};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Grass,
    Earth,
    Stone,
    Water,
    Snow,
}

impl Ground {
    const ALL: [Ground; 5] = [Ground::Grass, Ground::Earth, Ground::Stone, Ground::Water, Ground::Snow];

    fn file(self, n: usize) -> String {
        let name = match self {
            Ground::Grass => "grass",
            Ground::Earth => "earth",
            Ground::Stone => "stone",
            Ground::Water => "water",
            Ground::Snow => "snow",
        };
        format!("audio/steps/{name}_{n}.ogg")
    }
}

/// Sounds per ground, so no two steps running are the same.
const TAKES: usize = 3;
/// Ground covered between two footfalls, walking and riding.
const STRIDE: (f32, f32) = (62.0, 74.0);

/// What a foot at `p` comes down on.
pub fn underfoot(act: Act, p: Vec3) -> Ground {
    if crate::dungeon::inside() {
        return Ground::Stone;
    }
    if water_level(act).is_some_and(|w| p.y < w - 1.0) {
        return Ground::Water;
    }
    if square_dist(p.x, p.z) < 0.0 || road_dist(p.x, p.z) < 34.0 {
        return Ground::Earth;
    }
    match act {
        Act::Eden => Ground::Grass,
        Act::Hermon => Ground::Snow,
        Act::Nephilim | Act::Flood => Ground::Earth,
        Act::Enoch => Ground::Stone,
    }
}

#[derive(Resource)]
pub struct Steps(Vec<Handle<AudioSource>>);

pub fn load(mut commands: Commands, assets: Res<AssetServer>) {
    let all = Ground::ALL.iter().flat_map(|g| (0..TAKES).map(|n| assets.load(g.file(n)))).collect();
    commands.insert_resource(Steps(all));
}

pub fn walk(
    mut commands: Commands,
    session: Res<crate::Session>,
    map: Res<crate::EntityMap>,
    steps: Option<Res<Steps>>,
    audio: Res<AudioAssets>,
    roots: Query<&Transform>,
    mut last: Local<Option<Vec3>>,
    mut gone: Local<f32>,
    mut n: Local<usize>,
) {
    let (Some(steps), Some(me)) = (steps, session.my_id.and_then(|id| map.0.get(&id))) else { return };
    let Ok(at) = roots.get(me.root).map(|t| t.translation) else { return };
    let moved = last.replace(at).map_or(0.0, |l| Vec2::new(at.x - l.x, at.z - l.z).length());
    // A step of the world's own (travel, a correction) is not a footstep.
    if moved > 60.0 {
        *gone = 0.0;
        return;
    }
    *gone += moved;
    let riding = me.mount_model.is_some();
    let stride = if riding { STRIDE.1 } else { STRIDE.0 };
    if *gone < stride {
        return;
    }
    *gone %= stride;
    *n += 1;
    let gain = audio.effective_gain();
    if gain <= 0.0 {
        return;
    }
    let g = underfoot(session.act, at);
    let i = Ground::ALL.iter().position(|x| *x == g).unwrap_or(0);
    let wobble = 0.94 + 0.12 * crate::propgen::h01(*n as u64);
    commands.spawn((
        AudioPlayer::new(steps.0[i * TAKES + *n % TAKES].clone()),
        PlaybackSettings::DESPAWN
            .with_speed(if riding { wobble * 0.8 } else { wobble })
            .with_volume(Volume::new(gain * if riding { 0.5 } else { 0.35 })),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_ground_has_its_sound_on_disk() {
        for g in Ground::ALL {
            for n in 0..TAKES {
                let p = format!("{}/../../assets/{}", env!("CARGO_MANIFEST_DIR"), g.file(n));
                assert!(std::path::Path::new(&p).exists(), "{p}");
            }
        }
    }

    #[test]
    fn the_road_the_field_and_the_river_sound_different() {
        assert_eq!(underfoot(Act::Eden, Vec3::new(400.0, 0.0, 0.0)), Ground::Earth);
        assert_eq!(underfoot(Act::Eden, Vec3::new(400.0, 5.0, 900.0)), Ground::Grass);
        assert_eq!(underfoot(Act::Eden, Vec3::new(400.0, -30.0, 900.0)), Ground::Water);
        assert_eq!(underfoot(Act::Hermon, Vec3::new(400.0, 5.0, 900.0)), Ground::Snow);
    }
}
