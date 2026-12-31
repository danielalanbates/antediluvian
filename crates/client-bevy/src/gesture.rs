// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! What a body does besides walking and fighting: emotes, sitting to rest,
//! and lying where it fell. Clips are added to a rig's graph the first time
//! it needs them, so a crowd that stands still pays nothing. Also here: the
//! small jobs a chat line or a player card asks of the client itself.

use std::collections::HashMap;
use std::time::Duration;

use bevy::prelude::*;

use crate::win::{player, WinState};
use crate::{chatcmd, net::NetTx, EntityMap, Mover, RigAnim, RigClips, ServerEnt, Session};

/// A job for the client from a chat line.
#[derive(Clone, Debug, PartialEq)]
pub enum Aside {
    Follow(Option<String>),
    Inspect(String),
    Played,
    /// Put a mark (0: none) over the target.
    Mark(u8),
}

/// Clips of the player rigs, by glTF animation index, with their length.
const SIT_DOWN: (usize, f32) = (56, 1.0);
const SIT_IDLE: usize = 57;

/// The movement an emote makes (the text prints either way).
pub fn clip_of(emote: &str) -> Option<(usize, f32)> {
    Some(match emote {
        "cheer" | "wave" | "salute" | "greet" | "roar" => (22, 1.67),
        "dance" => (11, 0.67),
        "laugh" => (22, 1.67),
        "point" | "shrug" | "thank" => (37, 1.3),
        "bow" | "kneel" | "cry" | "mourn" => (47, 1.3),
        "pray" => (61, 2.1),
        "yawn" => (71, 1.6),
        "dice" => (65, 1.2),
        _ => return None,
    })
}

/// How many times the clip runs for one emote.
fn turns(emote: &str) -> u32 {
    if emote == "dance" { 5 } else { 1 }
}

type Extra = HashMap<(Entity, usize), AnimationNodeIndex>;

/// Play emotes and rests as they are announced, and keep the fallen down.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn act(
    time: Res<Time>,
    mut wins: ResMut<WinState>,
    session: Res<Session>,
    map: Res<EntityMap>,
    server: Res<AssetServer>,
    mut movers: Query<(&ServerEnt, &mut Mover)>,
    rigs: Query<(&RigAnim, &RigClips)>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions, &AnimationGraphHandle)>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut extra: Local<Extra>,
) {
    let now = time.elapsed_secs();
    if extra.len() > 2000 {
        extra.clear(); // bodies long gone
    }
    // A clip outside the usual six, joined to this rig's graph on first use.
    let mut node = |rig: Entity, clips: &RigClips, graph: &AnimationGraphHandle, index: usize| -> Option<AnimationNodeIndex> {
        if let Some(n) = extra.get(&(rig, index)) {
            return Some(*n);
        }
        let file = clips.idle.path()?.path().to_string_lossy().to_string();
        if !file.contains("models/characters/") {
            return None;
        }
        let g = graphs.get_mut(&graph.0)?;
        let n = g.add_clip(server.load(GltfAssetLabel::Animation(index).from_asset(file)), 1.0, g.root);
        extra.insert((rig, index), n);
        Some(n)
    };

    if !wins.acts.is_empty() {
        for (from, emote) in std::mem::take(&mut wins.acts) {
            let id = if from == session.name { session.my_id } else { wins.blips.iter().find(|b| b.name.as_deref() == Some(from.as_str())).map(|b| b.id) };
            let Some(m) = id.and_then(|id| map.0.get(&id)) else { continue };
            let Ok((_, mut mv)) = movers.get_mut(m.root) else { continue };
            if mv.down || mv.moving || (now < mv.attack_until && !mv.emoting) {
                continue;
            }
            let Ok((rig, clips)) = rigs.get(mv.rig) else { continue };
            let Ok((mut player, mut trans, graph)) = players.get_mut(rig.player) else { continue };
            if emote == "sit" {
                let Some(n) = node(mv.rig, clips, graph, SIT_DOWN.0) else { continue };
                trans.play(&mut player, n, Duration::from_millis(150));
                mv.sit = Some(now + SIT_DOWN.1);
                continue;
            }
            let Some((index, secs)) = clip_of(&emote) else { continue };
            let Some(n) = node(mv.rig, clips, graph, index) else { continue };
            let n_turns = turns(&emote);
            let a = trans.play(&mut player, n, Duration::from_millis(150));
            if n_turns > 1 {
                a.set_repeat(bevy::animation::RepeatAnimation::Count(n_turns));
            }
            mv.sit = None;
            mv.emoting = true;
            mv.attack_until = now + secs * n_turns as f32;
        }
    }

    for (ent, mut mv) in &mut movers {
        // Down on the ground, the seated pose holds.
        if mv.sit.is_some_and(|t| t.is_finite() && now >= t) {
            if let Ok((rig, clips)) = rigs.get(mv.rig) {
                if let Ok((mut player, mut trans, graph)) = players.get_mut(rig.player) {
                    if let Some(n) = node(mv.rig, clips, graph, SIT_IDLE) {
                        trans.play(&mut player, n, Duration::from_millis(200)).repeat();
                    }
                }
            }
            mv.sit = Some(f32::INFINITY);
        }
        let fallen = wins.fallen.contains(&ent.0);
        if fallen == mv.down {
            continue;
        }
        mv.down = fallen;
        mv.sit = None;
        if !fallen {
            // Up again: `animate_movement` takes the rig back.
            mv.attack_until = 0.0;
            mv.was_attacking = true;
        } else if let Ok((rig, _)) = rigs.get(mv.rig) {
            if let Ok((mut player, mut trans, _)) = players.get_mut(rig.player) {
                if !player.is_playing_animation(rig.death) {
                    trans.play(&mut player, rig.death, Duration::from_millis(80));
                }
            }
        }
    }
}

/// "3 days, 4 hours" from minutes.
pub fn played(minutes: u32) -> String {
    let unit = |n: u32, one: &str| (n > 0).then(|| format!("{n} {one}{}", if n == 1 { "" } else { "s" }));
    let parts: Vec<String> = [unit(minutes / 1440, "day"), unit(minutes / 60 % 24, "hour"), unit(minutes % 60, "minute")].into_iter().flatten().collect();
    if parts.is_empty() { "less than a minute".into() } else { parts.join(", ") }
}

/// Do what chat lines asked of the client itself.
pub(crate) fn asides(mut session: ResMut<Session>, mut wins: ResMut<WinState>, tx: Res<NetTx>) {
    if let Some(line) = wins.prefill.take() {
        session.chat_input = line;
        session.chat_active = true;
    }
    if session.asides.is_empty() {
        return;
    }
    for a in std::mem::take(&mut session.asides) {
        match a {
            Aside::Follow(who) => {
                let line = match (&who, &wins.follow) {
                    (Some(n), _) => format!("Following {n}. Any step of your own ends it."),
                    (None, Some(n)) => format!("You stop following {n}."),
                    (None, None) => "You are following nobody. /follow NAME".to_string(),
                };
                crate::push_chat(&mut session, format!("{}{line}", chatcmd::LOCAL));
                wins.follow = who;
                wins.dirty = true;
            }
            Aside::Inspect(name) => tx.send(player::look_at(&mut wins, &name)),
            Aside::Mark(mark) => match session.target_id {
                Some(id) => tx.send(antediluvia_protocol::ClientMsg::Mark { id, mark }),
                None => crate::push_chat(&mut session, format!("{}Turn to someone first, then mark them.", chatcmd::LOCAL)),
            },
            Aside::Played => {
                let line = session.sheet.as_ref().map(|s| format!("Time played as {}: {}.", s.name, played(s.tally.get("minutes").copied().unwrap_or(0))));
                if let Some(line) = line {
                    crate::push_chat(&mut session, format!("{}{line}", chatcmd::LOCAL));
                }
            }
        }
    }
}

/// How near a follower walks up.
pub const FOLLOW_NEAR: f32 = 55.0;

/// Which way to walk after someone at `them` from `me`: `None` when they
/// are out of sight, zero when near enough.
pub fn follow_step(me: Vec2, them: Option<Vec2>) -> Option<Vec2> {
    let d = them? - me;
    Some(if d.length() <= FOLLOW_NEAR { Vec2::ZERO } else { d.normalize() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_emote_has_a_movement_or_a_reason() {
        for e in antediluvia_sim::social::EMOTES {
            assert!(e.0 == "sit" || clip_of(e.0).is_some(), "{} moves nothing", e.0);
        }
    }

    #[test]
    fn time_played_reads_like_a_sentence() {
        assert_eq!(played(0), "less than a minute");
        assert_eq!(played(61), "1 hour, 1 minute");
        assert_eq!(played(1440 * 2 + 180), "2 days, 3 hours");
    }

    #[test]
    fn a_follower_stops_short_and_gives_up_out_of_sight() {
        assert_eq!(follow_step(Vec2::ZERO, Some(Vec2::new(40.0, 0.0))), Some(Vec2::ZERO));
        assert_eq!(follow_step(Vec2::ZERO, Some(Vec2::new(400.0, 0.0))), Some(Vec2::X));
        assert_eq!(follow_step(Vec2::ZERO, None), None);
    }
}
