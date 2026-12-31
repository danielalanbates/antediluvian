// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Omens: a great beast walks each act every so often.
//!
//! One rises somewhere in an act every forty minutes (the five acts take
//! turns, so there is one in the world about every eight), is announced to
//! everyone, and leaves after fifteen if nobody can bring it down. It grows
//! with the crowd that fights it: a handful can win, and so can hundreds.
//! Everyone who took part is rewarded, party or not.

use crate::world::{Entity, SimEvent, Zone, TICK_HZ};
use antediluvia_protocol::{Act, EntityId, EntityKind};
use glam::Vec2;

/// Seconds between two Omens of the same act.
pub const PERIOD_SECS: u64 = 40 * 60;
/// Seconds an Omen stays.
pub const STAY_SECS: u64 = 15 * 60;
/// Fighters one share of health is meant for.
pub const SHARE: usize = 3;

/// Name, model tag, and where it rises in its act.
pub fn omen(act: Act) -> (&'static str, &'static str, Vec2) {
    match act {
        Act::Eden => ("Ashkelu, the Smouldering Serpent", "serpent_omen", Vec2::new(-1500.0, 1450.0)),
        Act::Hermon => ("Armaros the Unforgiven", "watcher_omen", Vec2::new(1700.0, 1250.0)),
        Act::Nephilim => ("Ohyah, Who Dreamed the End", "giant_omen", Vec2::new(-1650.0, -1350.0)),
        Act::Enoch => ("The Shadow Over the Forges", "shade_omen", Vec2::new(1450.0, -1600.0)),
        Act::Flood => ("Tannin, First of the Deep", "leviathan_omen", Vec2::new(-1300.0, 1750.0)),
    }
}

/// An Omen now walking a zone.
#[derive(Clone, Copy)]
pub struct Rising {
    pub id: EntityId,
    pub leaves: u64,
    pub share: i32,
}

/// Is a new Omen due in `act` at this tick? The first of an act comes four
/// minutes in at the earliest, and the acts are eight minutes apart.
fn due(act: Act, tick: u64) -> bool {
    let k = Act::ALL.iter().position(|a| *a == act).unwrap_or(0) as u64;
    let first = 4 * 60 + k * PERIOD_SECS / 5;
    let period = PERIOD_SECS * TICK_HZ;
    tick >= first * TICK_HZ && (tick - first * TICK_HZ) % period == 0
}

pub fn make(id: EntityId, act: Act) -> Entity {
    let (name, tag, at) = omen(act);
    let pos = crate::buildings::free_spot(act, crate::world::out_of_sanctuary(act, at), 30.0);
    let (_, hi) = crate::mobs::act_band(act);
    let l = hi as i32;
    let mut e = crate::world::st_make_enemy(id, pos, tag, act);
    e.tag = Some(tag.into());
    e.name = Some(name.into());
    e.level = hi;
    e.max_health = (30 + l * 8) * 14;
    e.health = e.max_health;
    e.damage = ((4 + l) as f32 * 1.6).round() as i32;
    e.xp_value = (10 + hi * 3) * 12;
    e.aggro_range = 320.0;
    e.patrol_radius = 160.0;
    e
}

/// Hook in `World::step`, after the zone has stepped.
pub fn tick(zone: &mut Zone, next_id: &mut EntityId, events: &mut Vec<SimEvent>) {
    let act = zone.act;
    if let Some(r) = zone.omen {
        let Some(e) = zone.entities.get_mut(&r.id) else {
            zone.omen = None; // it fell; `reward` has already spoken
            return;
        };
        if zone.tick >= r.leaves {
            let name = e.name.clone().unwrap_or_default();
            zone.remove(&r.id);
            zone.omen = None;
            events.push(SimEvent::Announce { act: Some(act), text: format!("{name} sinks back into the dark, unbeaten.") });
            return;
        }
        // Grow with the crowd (never shrink), keeping the wound it has.
        if zone.tick % TICK_HZ == 0 {
            let shares = e.cx.threat.len().div_ceil(SHARE).max(1) as i32;
            let want = r.share.saturating_mul(shares);
            if want > e.max_health {
                let more = want - e.max_health;
                e.max_health = want;
                e.health += more;
            }
        }
        return;
    }
    if due(act, zone.tick) {
        rise(zone, next_id, events);
    }
}

/// Bring this act's Omen up now.
pub fn rise(zone: &mut Zone, next_id: &mut EntityId, events: &mut Vec<SimEvent>) {
    if zone.omen.is_some() {
        return;
    }
    let id = *next_id;
    *next_id += 1;
    let e = make(id, zone.act);
    zone.omen = Some(Rising { id, leaves: zone.tick + STAY_SECS * TICK_HZ, share: e.max_health });
    let name = e.name.clone().unwrap_or_default();
    let at = e.pos;
    zone.insert(id, e);
    let text = format!("An Omen rises in {}: {name}, {}. All are welcome to the fight.", crate::deeds::place(zone.act), bearing(at));
    events.push(SimEvent::Announce { act: None, text });
}

/// "far to the north-east of the inn"
fn bearing(p: Vec2) -> String {
    // The map's north is -y.
    let ns = if p.y < -500.0 { "north" } else if p.y > 500.0 { "south" } else { "" };
    let ew = if p.x < -500.0 { "west" } else if p.x > 500.0 { "east" } else { "" };
    let sep = if ns.is_empty() || ew.is_empty() { "" } else { "-" };
    format!("{ns}{sep}{ew} of the inn")
}

/// The Omen `gone` was slain: pay everyone who fought it and still stands
/// in the zone. Returns how many were paid.
pub fn reward(zone: &mut Zone, gone: &Entity, roll: f32, events: &mut Vec<SimEvent>) -> usize {
    let act = zone.act;
    let tier = Act::ALL.iter().position(|a| *a == act).unwrap_or(0) as u32;
    let essence = crate::crafts::items().iter().find(|i| i.act == Some(act) && i.kind == "essence").map(|i| i.id);
    let mut paid = 0;
    let fought: Vec<EntityId> = gone.cx.threat.iter().map(|(p, _)| *p).collect();
    for (k, pid) in fought.iter().enumerate() {
        let Some(p) = zone.entities.get_mut(pid) else { continue };
        if p.kind != EntityKind::Player {
            continue;
        }
        let Some(o) = p.owner else { continue };
        let lvl = p.sheet.as_ref().map_or(1, |s| s.level);
        let xp = crate::progression::outlevel_xp(gone.xp_value, lvl, gone.level);
        if crate::world::award_xp(p, xp) {
            let level = p.sheet.as_ref().map_or(1, |s| s.level);
            events.push(SimEvent::LevelUp { owner: o, level });
        }
        let Some(s) = p.sheet.as_mut() else { continue };
        s.gold += 20 + tier * 15;
        *s.tally.entry("omens".into()).or_insert(0) += 1;
        let mut prizes: Vec<&'static str> = essence.into_iter().collect();
        // One fighter in five also carries off a rare piece of the act.
        let n = (roll * 1000.0) as usize + k * 7;
        if n % 5 == 0 {
            prizes.push(crate::gear::pick(act, 2, n / 5));
        }
        for item in prizes {
            if s.inventory.len() < crate::world::inv_cap(s) {
                s.inventory.push(item.to_string());
                events.push(SimEvent::Loot { owner: o, item: item.to_string() });
            }
        }
        events.push(SimEvent::Info { owner: o, text: format!("{} is broken. You stood among {}.", gone.name.as_deref().unwrap_or("The Omen"), fought.len()) });
        paid += 1;
    }
    let text = format!("{} has fallen to {} fighter{}.", gone.name.as_deref().unwrap_or("The Omen"), fought.len(), if fought.len() == 1 { "" } else { "s" });
    events.push(SimEvent::Announce { act: None, text });
    paid
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_acts_take_turns() {
        let mut times: Vec<u64> = Vec::new();
        for t in 0..PERIOD_SECS * TICK_HZ * 2 {
            for a in Act::ALL {
                if due(a, t) {
                    times.push(t / TICK_HZ);
                }
            }
        }
        assert_eq!(times.len(), 10);
        assert!(times.windows(2).all(|w| w[1] - w[0] == PERIOD_SECS / 5), "{times:?}");
    }

    #[test]
    fn bearings_read_well() {
        assert_eq!(bearing(Vec2::new(-1500.0, 1450.0)), "south-west of the inn");
        assert_eq!(bearing(Vec2::new(0.0, -900.0)), "north of the inn");
    }
}
