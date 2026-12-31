// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! What the keepers of a live world need: see who is on, stand beside them,
//! speak to everyone, read reports, and quieten or shut out someone who is
//! spoiling it for the rest. Only allowlisted developer accounts get here
//! (main.rs checks), and every use is in the log.

use std::collections::HashMap;

use antediluvia_protocol::{ClientMsg, DevCmd, ServerMsg};
use antediluvia_sim::social::clean_chat;
use antediluvia_sim::world::World;
use glam::Vec2;

use crate::accounts::unix_now;
use crate::db::Db;
use crate::Conn;

/// The longest mute or bar: a year.
const LONGEST: u32 = 60 * 24 * 365;
/// Lines of an online list or of the reports.
const LINES: usize = 20;

fn find(conns: &HashMap<u64, Conn>, name: &str) -> Option<u64> {
    let named = |c: &Conn| c.logged_in && c.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(name.trim()));
    conns.iter().find(|(_, c)| named(c)).map(|(id, _)| *id)
}

/// "3 days", "2 hours", "1 minute": rounded up, so it is never too short.
pub(crate) fn length(secs: u64) -> String {
    let (n, unit) = match secs.div_ceil(60) {
        m if m >= 2 * 1440 => (m.div_ceil(1440), "day"),
        m if m >= 120 => (m.div_ceil(60), "hour"),
        m => (m.max(1), "minute"),
    };
    format!("{n} {unit}{}", if n == 1 { "" } else { "s" })
}

/// What a barred player reads at the door.
pub(crate) fn barred(left: u64, why: &str) -> String {
    let why = if why.is_empty() { String::new() } else { format!(" Reason: {why}.") };
    format!("You cannot enter the world for another {}.{why}", length(left))
}

/// The answer to a keeper's command, or `None` when it is another kind.
pub(crate) fn handle(id: u64, me: &str, cmd: &DevCmd, world: &mut World, conns: &mut HashMap<u64, Conn>, db: &Db) -> Option<String> {
    let name_of = |conns: &HashMap<u64, Conn>, id: u64| conns.get(&id).and_then(|c| c.name.clone()).unwrap_or_default();
    let place = |world: &World, conns: &HashMap<u64, Conn>, id: u64| {
        let (act, ent) = crate::conn_entity(conns, id)?;
        world.player_pos(act, ent).map(|p| (act, p))
    };
    // Mutes and bars also reach characters who are not online.
    let known = |player: &str| {
        if player.trim().eq_ignore_ascii_case(me) {
            return Err("That is you.".to_string());
        }
        match db.character_exists(player) {
            Ok(true) => Ok(player.trim().to_string()),
            _ => Err("No character by that name.".to_string()),
        }
    };
    let set = |player: &str, kind: &str, minutes: u32, why: &str| {
        let until = if minutes == 0 { 0 } else { unix_now() + minutes.min(LONGEST) as u64 * 60 };
        db.penalty_set(player, kind, until, why, me).map_err(|e| {
            tracing::error!("penalty: {e}");
            "Server error.".to_string()
        })
    };
    let out = match cmd {
        DevCmd::Online => {
            let mut on: Vec<String> = conns
                .iter()
                .filter(|(_, c)| c.logged_in)
                .filter_map(|(cid, c)| {
                    let (act, p) = place(world, conns, *cid)?;
                    let level = world.player_sheet(act, c.entity?).map(|s| s.level).unwrap_or(0);
                    Some(format!("{} ({level}) {} {:.0} {:.0}", c.name.clone().unwrap_or_default(), act.as_str(), p.x, p.y))
                })
                .collect();
            on.sort();
            let all = on.len();
            on.truncate(LINES);
            let more = if all > LINES { format!(" and {} more", all - LINES) } else { String::new() };
            Ok(format!("{all} online: {}{more}", on.join(", ")))
        }
        DevCmd::Goto { player } | DevCmd::Bring { player } => {
            let going = matches!(cmd, DevCmd::Goto { .. });
            match find(conns, player) {
                None => Err(format!("{} is not online.", player.trim())),
                Some(other) if other == id => Err("That is you.".into()),
                Some(other) => {
                    let name = name_of(conns, other);
                    let (mover, to) = if going { (id, other) } else { (other, id) };
                    match place(world, conns, to) {
                        Some((act, at)) if crate::bg::relocate(world, conns, mover, act, at + Vec2::new(14.0, 0.0)) => {
                            if !going {
                                crate::notice(conns, other, format!("{me}, a keeper of this world, has brought you here."));
                            }
                            Ok(if going { format!("You stand beside {name}.") } else { format!("{name} stands beside you.") })
                        }
                        _ => Err(format!("{name} cannot be reached just now.")),
                    }
                }
            }
        }
        DevCmd::Tell { text } => match clean_chat(text) {
            None => Err("Say something: announce TEXT".into()),
            Some(text) => {
                for c in conns.values().filter(|c| c.logged_in) {
                    c.send(ServerMsg::Announce { text: text.clone() });
                }
                Ok("Everyone has been told.".into())
            }
        },
        DevCmd::Reports => match db.reports(LINES as u32) {
            Ok(all) if all.is_empty() => Ok("No reports.".into()),
            Ok(all) => Ok(all.join("\n")),
            Err(_) => Err("Server error.".into()),
        },
        DevCmd::Mute { player, minutes } => known(player).and_then(|p| {
            set(&p, "mute", *minutes, "")?;
            let (told, said) = match minutes {
                0 => ("You may speak again.".to_string(), format!("{p} may speak again.")),
                m => {
                    let t = length((*m).min(LONGEST) as u64 * 60);
                    (format!("A keeper of this world has muted you for {t}."), format!("{p} is muted for {t}."))
                }
            };
            if let Some(other) = find(conns, &p) {
                crate::notice(conns, other, told);
            }
            Ok(said)
        }),
        DevCmd::Bar { player, minutes, why } => known(player).and_then(|p| {
            set(&p, "bar", *minutes, &clean_chat(why).unwrap_or_default())?;
            Ok(match minutes {
                0 => format!("{p} may come back."),
                m => format!("{p} is out for {}.", length((*m).min(LONGEST) as u64 * 60)),
            })
        }),
        _ => return None,
    };
    Some(out.unwrap_or_else(|e| e))
}

/// The session a bar closes, with the line its player reads.
pub(crate) fn shut_out(cmd: &DevCmd, conns: &HashMap<u64, Conn>) -> Option<(u64, String)> {
    let DevCmd::Bar { player, minutes, why } = cmd else { return None };
    // A keeper cannot shut another keeper out from inside the game.
    let id = find(conns, player).filter(|id| *minutes > 0 && !conns[id].is_dev)?;
    Some((id, barred((*minutes).min(LONGEST) as u64 * 60, &clean_chat(why).unwrap_or_default())))
}

/// Muted players can play, but not talk. False: the message goes no further.
pub(crate) fn may_speak(id: u64, msg: &ClientMsg, conns: &HashMap<u64, Conn>, db: &Db) -> bool {
    let talk = matches!(
        msg,
        ClientMsg::Chat { .. } | ClientMsg::GuildChat { .. } | ClientMsg::RaidChat { .. } | ClientMsg::ChannelSay { .. } | ClientMsg::Whisper { .. }
    );
    let Some(name) = conns.get(&id).filter(|c| talk && c.logged_in).and_then(|c| c.name.as_deref()) else { return true };
    match db.penalty(name, "mute", unix_now()) {
        Ok(Some((left, _))) => {
            crate::notice(conns, id, format!("You are muted for another {}.", length(left)));
            false
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::tests::{serial, Rig};
    use antediluvia_protocol::Act;

    fn rig() -> Rig {
        let mut r = Rig::new();
        r.login(1, "Enosh", Act::Eden, Vec2::new(5.0, 5.0));
        r.login(2, "Jubal", Act::Hermon, Vec2::new(300.0, 40.0));
        r.conns.get_mut(&1).unwrap().is_dev = true;
        r.tick();
        r.drain(1);
        r.drain(2);
        r
    }

    fn run(r: &mut Rig, cmd: DevCmd) -> String {
        handle(1, "Enosh", &cmd, &mut r.world, &mut r.conns, &r.db).unwrap()
    }

    #[test]
    fn keepers_find_and_fetch_players_across_acts() {
        let _g = serial();
        let mut r = rig();
        let on = run(&mut r, DevCmd::Online);
        assert!(on.starts_with("2 online: Enosh (1) eden") && on.contains("Jubal (1) hermon"), "{on}");
        assert_eq!(run(&mut r, DevCmd::Goto { player: "jubal".into() }), "You stand beside Jubal.");
        assert_eq!(r.sheet(1).act, Act::Hermon);
        let near = |r: &Rig| {
            let (a, b) = (r.sheet(1), r.sheet(2));
            a.act == b.act && Vec2::new(a.x - b.x, a.y - b.y).length() < 60.0
        };
        assert!(near(&r));
        let ent = r.conns[&1].entity.unwrap();
        r.world.dev_teleport(Act::Hermon, ent, -500.0, 0.0);
        assert!(run(&mut r, DevCmd::Bring { player: "Jubal".into() }).contains("beside you"));
        assert!(near(&r) && r.notices(2).iter().any(|n| n.contains("has brought you here")));
        assert!(run(&mut r, DevCmd::Goto { player: "Nobody".into() }).contains("not online"));
        assert!(run(&mut r, DevCmd::Goto { player: "Enosh".into() }).contains("is you"));
    }

    #[test]
    fn everyone_hears_an_announcement() {
        let _g = serial();
        let mut r = rig();
        run(&mut r, DevCmd::Tell { text: "The world rests\nin ten minutes.".into() });
        for id in [1, 2] {
            assert!(r.drain(id).iter().any(|m| matches!(m, ServerMsg::Announce { text } if text == "The world restsin ten minutes.")));
        }
        assert!(run(&mut r, DevCmd::Tell { text: " ".into() }).contains("Say something"));
    }

    #[test]
    fn the_muted_cannot_talk_until_it_is_lifted() {
        let _g = serial();
        let mut r = rig();
        let say = ClientMsg::ChannelSay { channel: "general".into(), text: "hi".into() };
        assert!(may_speak(2, &say, &r.conns, &r.db));
        assert_eq!(run(&mut r, DevCmd::Mute { player: "jubal".into(), minutes: 10 }), "jubal is muted for 10 minutes.");
        assert!(!may_speak(2, &say, &r.conns, &r.db));
        assert!(!may_speak(2, &ClientMsg::Whisper { to: "Enosh".into(), text: "hi".into() }, &r.conns, &r.db));
        assert!(may_speak(2, &ClientMsg::Attack, &r.conns, &r.db), "they can still play");
        assert_eq!(r.notices(2)[1], "You are muted for another 10 minutes.");
        run(&mut r, DevCmd::Mute { player: "Jubal".into(), minutes: 0 });
        assert!(may_speak(2, &say, &r.conns, &r.db));
        assert!(run(&mut r, DevCmd::Mute { player: "Nobody".into(), minutes: 5 }).contains("No character"));
    }

    #[test]
    fn a_bar_closes_the_session_and_the_door() {
        let _g = serial();
        let mut r = rig();
        let bar = |minutes| DevCmd::Bar { player: "Jubal".into(), minutes, why: "spam".into() };
        assert_eq!(run(&mut r, bar(3 * 1440)), "Jubal is out for 3 days.");
        let (id, line) = shut_out(&bar(3 * 1440), &r.conns).unwrap();
        assert_eq!((id, line.as_str()), (2, "You cannot enter the world for another 3 days. Reason: spam."));
        let (left, why) = r.db.penalty("JUBAL", "bar", unix_now()).unwrap().unwrap();
        assert!(left > 3 * 86400 - 5 && why == "spam");
        assert!(r.db.penalty("Jubal", "mute", unix_now()).unwrap().is_none());
        run(&mut r, bar(0));
        assert!(r.db.penalty("Jubal", "bar", unix_now()).unwrap().is_none() && shut_out(&bar(0), &r.conns).is_none());
        // Not yourself, and not another keeper's session.
        assert!(run(&mut r, DevCmd::Bar { player: "Enosh".into(), minutes: 5, why: String::new() }).contains("is you"));
        r.conns.get_mut(&2).unwrap().is_dev = true;
        assert!(shut_out(&bar(5), &r.conns).is_none());
    }

    #[test]
    fn times_read_plainly() {
        for (secs, says) in [(20, "1 minute"), (300, "5 minutes"), (7200, "2 hours"), (86400, "24 hours"), (3 * 86400, "3 days")] {
            assert_eq!(length(secs), says);
        }
    }
}
