// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! The score (`scripts/gen_music.py`). One piece plays at a time: the title
//! tune in the character builder, a hearth tune in inns and capitals, one
//! theme for each land, one for the halls under it, and a battle piece once a
//! fight has gone on for a few seconds (a single wolf does not earn one).
//!
//! A land's theme plays through a couple of times and then rests, so the
//! wind and the birds get their turn. Files are fetched only when a piece is
//! first needed, which keeps them out of the web client's loading screen.

use antediluvia_protocol::{Act, EventKind};
use bevy::audio::{AudioSink, AudioSinkPlayback, PlaybackSettings, Volume};
use bevy::prelude::*;

use crate::audio::AudioAssets;
use crate::win::WinState;
use crate::{CombatEvt, Session};

/// Next to the ambient bed (0.4) and combat sounds (0.9). The pieces are
/// mastered near -17 LUFS, so at the default volume this lands around -31.
const LEVEL: f32 = 2.0;
/// Blows must have been traded for this long before the battle piece starts.
const FIGHT_IN: f32 = 5.0;
/// ... and it ends this long after the last one.
const FIGHT_OUT: f32 = 8.0;
/// A new place must hold for this long before the music changes, so walking
/// along a border does not flick between two tunes.
const SETTLE: f32 = 2.5;
/// Seconds of music, then of quiet, for the pieces that rest.
const PLAY: f32 = 180.0;
const REST: f32 = 75.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    Title,
    Land(Act),
    Town,
    Dungeon,
    Battle,
}

impl Piece {
    pub fn file(self) -> &'static str {
        match self {
            Piece::Title => "audio/music/title.ogg",
            Piece::Land(Act::Eden) => "audio/music/eden.ogg",
            Piece::Land(Act::Hermon) => "audio/music/hermon.ogg",
            Piece::Land(Act::Nephilim) => "audio/music/nephilim.ogg",
            Piece::Land(Act::Enoch) => "audio/music/enoch.ogg",
            Piece::Land(Act::Flood) => "audio/music/flood.ogg",
            Piece::Town => "audio/music/town.ogg",
            Piece::Dungeon => "audio/music/dungeon.ogg",
            Piece::Battle => "audio/music/battle.ogg",
        }
    }

    fn rests(self) -> bool {
        matches!(self, Piece::Land(_) | Piece::Town | Piece::Dungeon)
    }

    /// Seconds to fade in and out.
    fn fade(self) -> f32 {
        if self == Piece::Battle { 1.0 } else { 3.5 }
    }
}

/// What should be playing, decided from plain facts so it can be tested.
#[derive(Resource, Default)]
pub struct Conductor {
    now: Option<Piece>,
    /// A different piece asked for, and since when.
    next: Option<(Piece, f32)>,
    /// When the current piece started.
    since: f32,
    /// First and last blow of the present fight.
    fight: Option<(f32, f32)>,
}

impl Conductor {
    pub fn blow(&mut self, t: f32) {
        match &mut self.fight {
            Some((_, last)) if t - *last < FIGHT_OUT => *last = t,
            f => *f = Some((t, t)),
        }
    }

    /// The piece that should sound at `t`, or None while one is resting.
    pub fn pick(&mut self, t: f32, place: Piece) -> Option<Piece> {
        let fighting = place != Piece::Title
            && self.fight.is_some_and(|(first, last)| last - first >= FIGHT_IN && t - last < FIGHT_OUT);
        let want = if fighting { Piece::Battle } else { place };
        if self.now != Some(want) {
            let hurried = want == Piece::Battle || self.now.is_none();
            let asked = match self.next {
                Some((p, at)) if p == want => at,
                _ => {
                    self.next = Some((want, t));
                    t
                }
            };
            if hurried || t - asked >= SETTLE {
                self.now = Some(want);
                self.since = t;
                self.next = None;
            }
        } else {
            self.next = None;
        }
        self.now.filter(|p| !p.rests() || (t - self.since) % (PLAY + REST) < PLAY)
    }
}

/// Where we are, as far as the music cares.
pub fn place(session: &Session, at: Option<glam::Vec2>) -> Piece {
    let Some(at) = at.filter(|_| session.sheet.is_some() && session.builder.is_none()) else { return Piece::Title };
    if crate::dungeon::inside() {
        return Piece::Dungeon;
    }
    let faction = session.sheet.as_ref().and_then(|s| s.faction.as_deref());
    let key = antediluvia_sim::travel::region_at(session.act, at, faction).key;
    if key.starts_with("inn:") || key.starts_with("pvp:") {
        Piece::Town
    } else {
        Piece::Land(session.act)
    }
}

#[derive(Component)]
pub struct Playing(Piece);

pub fn conduct(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<AssetServer>,
    audio: Res<AudioAssets>,
    session: Res<Session>,
    mut blows: EventReader<CombatEvt>,
    wins: Res<WinState>,
    mut conductor: ResMut<Conductor>,
    playing: Query<(Entity, &Playing, Option<&AudioSink>)>,
) {
    let t = time.elapsed_secs();
    for b in blows.read() {
        if b.kind == EventKind::Hit && (session.my_id == Some(b.src) || (session.my_id.is_some() && session.my_id == b.dst)) {
            conductor.blow(t);
        }
    }
    let at = wins.me.map(|(x, y, _)| glam::Vec2::new(x, y));
    let want = conductor.pick(t, place(&session, at));
    let gain = if audio.music { audio.effective_gain() * LEVEL } else { 0.0 };

    let mut have = false;
    for (e, p, sink) in &playing {
        let goal = if want == Some(p.0) { gain } else { 0.0 };
        have |= want == Some(p.0);
        let Some(sink) = sink else { continue };
        let step = time.delta_secs() / p.0.fade() * (gain.max(sink.volume())).max(0.01);
        let v = sink.volume();
        let v = if v < goal { (v + step).min(goal) } else { (v - step).max(goal) };
        sink.set_volume(v);
        if want != Some(p.0) && v <= 0.0005 {
            commands.entity(e).despawn();
        }
    }
    if let (Some(p), false, true) = (want, have, gain > 0.0) {
        commands.spawn((
            AudioPlayer::new(assets.load::<AudioSource>(p.file())),
            PlaybackSettings::LOOP.with_volume(Volume::new(0.0)),
            Playing(p),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_has_a_file() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let mut all = vec![Piece::Title, Piece::Town, Piece::Dungeon, Piece::Battle];
        all.extend(Act::ALL.iter().map(|a| Piece::Land(*a)));
        for p in all {
            assert!(root.join(p.file()).is_file(), "{p:?} is missing {}", p.file());
        }
    }

    #[test]
    fn a_short_scuffle_stays_quiet_and_a_real_fight_does_not() {
        let mut c = Conductor::default();
        let eden = Piece::Land(Act::Eden);
        assert_eq!(c.pick(0.0, eden), Some(eden));
        c.blow(1.0);
        c.blow(3.0);
        assert_eq!(c.pick(3.1, eden), Some(eden), "two blows are a scuffle");
        c.blow(6.5);
        assert_eq!(c.pick(6.6, eden), Some(Piece::Battle));
        assert_eq!(c.pick(12.0, eden), Some(Piece::Battle), "a pause in the fight");
        c.pick(15.0, eden);
        assert_eq!(c.pick(18.0, eden), Some(eden), "over");
    }

    #[test]
    fn borders_do_not_flicker_and_themes_take_a_rest() {
        let mut c = Conductor::default();
        let eden = Piece::Land(Act::Eden);
        c.pick(0.0, eden);
        for i in 0..20 {
            let at = 10.0 + i as f32;
            let p = if i % 2 == 0 { Piece::Town } else { eden };
            assert_eq!(c.pick(at, p), Some(eden));
        }
        c.pick(40.0, Piece::Town);
        assert_eq!(c.pick(43.0, Piece::Town), Some(Piece::Town));
        assert_eq!(c.pick(43.0 + PLAY + 1.0, Piece::Town), None, "resting");
        assert_eq!(c.pick(43.0 + PLAY + REST + 1.0, Piece::Town), Some(Piece::Town));
    }
}
