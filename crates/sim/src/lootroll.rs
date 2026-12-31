// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Need, Greed or Pass: how a party shares a piece of gear.
//!
//! When a kill credited to two or more players drops a piece, everyone who
//! was credited is asked. Need beats Greed, each side rolls 1-100, and the
//! highest roll takes it. The piece is settled as soon as all have answered,
//! or after half a minute; silence is a pass. If nobody wants it (or nobody
//! is there to answer, as with an older client) one of them gets it anyway,
//! which is how drops were shared before.

use crate::questgen::pretty;
use crate::world::{inv_cap, item_def, Rng, SimEvent, World, Zone, TICK_HZ};
use antediluvia_protocol::{Act, EntityId};

/// Seconds to answer.
pub const ROLL_SECS: u32 = 30;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    Pass,
    Greed,
    Need,
}

impl Choice {
    pub fn from_wire(n: u8) -> Self {
        match n {
            2 => Choice::Need,
            1 => Choice::Greed,
            _ => Choice::Pass,
        }
    }
}

/// A piece waiting to be settled.
pub struct Open {
    pub id: u32,
    pub item: &'static str,
    pub ends: u64,
    /// (player entity, their connection, what they said)
    pub asked: Vec<(EntityId, u64, Option<Choice>)>,
}

/// Ask `who` about `item`.
pub fn open(zone: &mut Zone, item: &'static str, who: &[EntityId], events: &mut Vec<SimEvent>) {
    let asked: Vec<_> = who.iter().filter_map(|p| Some((*p, zone.entities.get(p)?.owner?, None))).collect();
    // Unique within the zone for as long as any roll can stay open.
    let mut id = (zone.tick as u32).wrapping_mul(8);
    while zone.rolls.iter().any(|r| r.id == id) {
        id = id.wrapping_add(1);
    }
    for (_, owner, _) in &asked {
        events.push(SimEvent::LootRoll { owner: *owner, id, item: item.into(), secs: ROLL_SECS });
    }
    zone.rolls.push(Open { id, item, ends: zone.tick + ROLL_SECS as u64 * TICK_HZ, asked });
}

/// Hook in `World::step`.
pub fn tick(zone: &mut Zone, rng: &mut Rng, events: &mut Vec<SimEvent>) {
    let mut i = 0;
    while i < zone.rolls.len() {
        let r = &zone.rolls[i];
        if zone.tick >= r.ends || r.asked.iter().all(|(_, _, c)| c.is_some()) {
            let r = zone.rolls.swap_remove(i);
            settle(zone, r, rng, events);
        } else {
            i += 1;
        }
    }
}

fn settle(zone: &mut Zone, r: Open, rng: &mut Rng, events: &mut Vec<SimEvent>) {
    // Only those still here with room in their bags can take it home.
    let here: Vec<(EntityId, u64, Choice)> = r
        .asked
        .iter()
        .filter(|(p, o, _)| {
            zone.entities.get(p).is_some_and(|e| e.owner == Some(*o) && e.sheet.as_ref().is_some_and(|s| s.inventory.len() < inv_cap(s)))
        })
        .map(|(p, o, c)| (*p, *o, c.unwrap_or(Choice::Pass)))
        .collect();
    let best = here.iter().map(|h| h.2 as u8).max().unwrap_or(0);
    let mut lines = Vec::new();
    let mut winner: Option<(EntityId, u64, u32)> = None;
    for (p, o, c) in here.iter().filter(|h| h.2 as u8 == best) {
        let n = (rng.range(1.0, 101.0) as u32).min(100);
        if best > 0 {
            let who = zone.entities.get(p).and_then(|e| e.name.clone()).unwrap_or_default();
            lines.push(format!("{who} rolls {n} ({})", if *c == Choice::Need { "need" } else { "greed" }));
        }
        if winner.is_none_or(|w| n > w.2) {
            winner = Some((*p, *o, n));
        }
    }
    let who = winner.and_then(|w| zone.entities.get(&w.0)).and_then(|e| e.name.clone());
    let text = match &who {
        Some(n) if best > 0 => format!("{n} wins {}. {}", pretty(r.item), lines.join(", ")),
        Some(n) => format!("Nobody rolled, so {} goes to {n}.", pretty(r.item)),
        None => format!("{} was left behind.", pretty(r.item)),
    };
    for (_, o, _) in &r.asked {
        events.push(SimEvent::LootRoll { owner: *o, id: r.id, item: r.item.into(), secs: 0 });
        events.push(SimEvent::Info { owner: *o, text: text.clone() });
    }
    if let Some((p, o, _)) = winner {
        if let Some(s) = zone.entities.get_mut(&p).and_then(|e| e.sheet.as_mut()) {
            s.inventory.push(r.item.to_string());
            events.push(SimEvent::Loot { owner: o, item: r.item.into() });
        }
    }
}

impl World {
    /// `ClientMsg::LootChoice`.
    pub fn loot_choice(&mut self, act: Act, id: EntityId, roll: u32, choice: Choice) -> Result<String, String> {
        let z = self.zones.get_mut(&act).ok_or("no such zone")?;
        let level = z.entities.get(&id).and_then(|e| e.sheet.as_ref()).map_or(1, |s| s.level);
        let r = z.rolls.iter_mut().find(|r| r.id == roll).ok_or("That roll is over.")?;
        let a = r.asked.iter_mut().find(|a| a.0 == id).ok_or("That roll is not yours.")?;
        if a.2.is_some() {
            return Err("You have already answered.".into());
        }
        // Need is for a piece you could put on now or soon.
        if choice == Choice::Need && item_def(r.item).is_some_and(|d| d.level > level + 5) {
            return Err("You could not use that for a long while. Greed or pass.".into());
        }
        a.2 = Some(choice);
        Ok(match choice {
            Choice::Need => format!("You need {}.", pretty(r.item)),
            Choice::Greed => format!("You would like {}.", pretty(r.item)),
            Choice::Pass => format!("You pass on {}.", pretty(r.item)),
        })
    }
}
