// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Second thoughts and fair deals: buying back what was just sold, starting
//! over with talents, and a trade in which both sides change hands at once
//! or not at all.

use std::collections::HashMap;

use antediluvia_protocol::{Act, CharacterSheet, EntityId, EntityKind, Offer};

use crate::world::{inv_cap, sync_max_health, Entity, SimEvent, World, DT};

/// How many sales the innkeeper remembers.
pub const SOLD_KEPT: usize = 8;
/// Below this level a fresh start costs nothing.
pub const RESPEC_FREE_BELOW: u32 = 10;
/// Gold per level for a fresh start from then on.
pub const RESPEC_GOLD: u32 = 3;
/// How close two people must stand to trade.
pub const SWAP_RANGE: f32 = 160.0;
/// Items one side can put into a trade.
pub const SWAP_SLOTS: usize = 6;

/// Seconds two duellists get to face each other.
pub const DUEL_WAIT: f32 = 3.0;
/// Walking this far from the other one gives the duel up.
pub const DUEL_RANGE: f32 = 900.0;

/// Count agreed duels down, and end those one side has left.
pub(crate) fn mind_duels(all: &mut HashMap<EntityId, Entity>, events: &mut Vec<SimEvent>) {
    let on: Vec<(EntityId, EntityId)> = all.values().filter_map(|e| Some((e.id, e.duel_with?))).collect();
    for (me, them) in on {
        let there = all.get(&them).filter(|o| o.duel_with == Some(me)).map(|o| o.pos);
        let Some(e) = all.get_mut(&me) else { continue };
        let mut say = |text: String| {
            if let Some(owner) = e.owner {
                events.push(SimEvent::Info { owner, text });
            }
        };
        if !there.is_some_and(|p| p.distance(e.pos) <= DUEL_RANGE) {
            e.duel_with = None;
            e.cx.duel_wait = 0.0;
            e.auras.retain(|a| a.src != them);
            say("The duel is over: one of you walked away.".into());
            continue;
        }
        if e.cx.duel_wait > 0.0 {
            let before = e.cx.duel_wait.ceil();
            e.cx.duel_wait -= DT;
            if e.cx.duel_wait <= 0.0 {
                e.cx.duel_wait = 0.0;
                say("Fight!".into());
            } else if e.cx.duel_wait.ceil() < before {
                say(format!("{}...", e.cx.duel_wait.ceil()));
            }
        }
    }
}

pub(crate) fn remember_sale(s: &mut CharacterSheet, item: &str, price: u32) {
    s.sold.push((item.to_string(), price));
    if s.sold.len() > SOLD_KEPT {
        s.sold.remove(0);
    }
}

/// What it costs to unlearn everything.
pub fn respec_cost(s: &CharacterSheet) -> u32 {
    if s.level < RESPEC_FREE_BELOW { 0 } else { s.level * RESPEC_GOLD }
}

/// Is every item of `offer` in the bags, counting doubles, and the gold too?
pub fn can_offer(s: &CharacterSheet, items: &[String], gold: u32) -> bool {
    let mut left: Vec<&String> = s.inventory.iter().collect();
    s.gold >= gold
        && items.iter().all(|i| match left.iter().position(|l| *l == i) {
            Some(at) => {
                left.swap_remove(at);
                true
            }
            None => false,
        })
}

impl World {
    /// Buy back the latest sale of `item` for what the innkeeper paid.
    pub fn buy_back(&mut self, act: Act, id: EntityId, item: &str) -> Result<String, String> {
        if !self.at_inn(act, id) {
            return Err("The Innkeeper trades only at the inn.".into());
        }
        let s = self.sheet_mut(act, id).ok_or("no sheet")?;
        let at = s.sold.iter().rposition(|(i, _)| i == item).ok_or("The Innkeeper no longer has that.")?;
        let price = s.sold[at].1;
        if s.gold < price {
            return Err(format!("You need {price} gold."));
        }
        if s.inventory.len() >= inv_cap(s) {
            return Err("Your bags are full.".into());
        }
        s.gold -= price;
        s.sold.remove(at);
        s.inventory.push(item.to_string());
        self.gold_sunk += price as u64;
        Ok(format!("Bought back {item} for {price}g."))
    }

    /// Unlearn every talent and hand the points back.
    pub fn respec(&mut self, act: Act, id: EntityId) -> Result<String, String> {
        if !self.at_inn(act, id) {
            return Err("Rest at an inn to rethink your talents.".into());
        }
        let e = self.entity_mut(act, id).ok_or("no player")?;
        let s = e.sheet.as_mut().ok_or("no sheet")?;
        let points: u32 = s.talents.values().sum();
        if points == 0 {
            return Err("You have no talents to unlearn.".into());
        }
        let cost = respec_cost(s);
        if s.gold < cost {
            return Err(format!("You need {cost} gold."));
        }
        s.gold -= cost;
        s.talents.clear();
        s.talent_points += points;
        sync_max_health(e);
        self.gold_sunk += cost as u64;
        Ok(format!("Your talents are unlearned. {points} points to spend."))
    }

    /// The player called `name` within trading reach of `id`: (entity, owner).
    pub fn swap_partner(&self, act: Act, id: EntityId, name: &str) -> Result<(EntityId, u64), String> {
        let z = self.zones.get(&act).ok_or("no zone")?;
        let me = z.entities.get(&id).ok_or("no player")?;
        let them = z
            .entities
            .values()
            .find(|e| {
                e.id != id && e.kind == EntityKind::Player && e.sheet.as_ref().is_some_and(|s| s.name.eq_ignore_ascii_case(name))
            })
            .ok_or("No such player nearby.")?;
        if me.pos.distance(them.pos) > SWAP_RANGE {
            return Err("They are too far away to trade.".into());
        }
        Ok((them.id, them.owner.ok_or("No such player nearby.")?))
    }

    /// Is `id` in the world with health left?
    pub fn is_alive(&self, id: EntityId) -> bool {
        self.zones.values().any(|z| z.entities.get(&id).is_some_and(|e| e.health > 0))
    }

    /// Carry a trade out: both offers change hands, or nothing does.
    pub fn swap(&mut self, act: Act, a: (EntityId, &Offer), b: (EntityId, &Offer)) -> Result<(), String> {
        let sheet = |id| self.zones.get(&act).and_then(|z| z.entities.get(&id)).and_then(|e| e.sheet.as_ref()).ok_or("no sheet");
        let (sa, sb) = (sheet(a.0)?, sheet(b.0)?);
        if a.0 == b.0 {
            return Err("That is you.".into());
        }
        for (s, give, get) in [(sa, a.1, b.1), (sb, b.1, a.1)] {
            if !can_offer(s, &give.items, give.gold) {
                return Err(format!("{} no longer has what was offered.", s.name));
            }
            if s.inventory.len() - give.items.len() + get.items.len() > inv_cap(s) {
                return Err(format!("{}'s bags are too full.", s.name));
            }
            if s.gold.checked_add(get.gold).is_none() {
                return Err(format!("{} cannot carry that much gold.", s.name));
            }
        }
        for (id, give, get) in [(a.0, a.1, b.1), (b.0, b.1, a.1)] {
            let Some(s) = self.sheet_mut(act, id) else { continue };
            for i in &give.items {
                if let Some(at) = s.inventory.iter().position(|x| x == i) {
                    s.inventory.remove(at);
                }
            }
            s.gold -= give.gold;
            s.inventory.extend(get.items.iter().cloned());
            s.gold += get.gold;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::new_character;
    use antediluvia_protocol::Class;

    fn two() -> (World, EntityId, EntityId) {
        let mut w = World::new(5);
        let at = w.zones[&Act::Eden].entry;
        let mut spawn = |owner, name: &str, dx: f32| {
            let mut c = new_character(name);
            (c.x, c.y, c.gold) = (at.x + dx, at.y, 50);
            w.spawn_player(owner, c)
        };
        let (a, b) = (spawn(1, "Adah", 0.0), spawn(2, "Jubal", 20.0));
        (w, a, b)
    }

    fn sheet(w: &World, id: EntityId) -> CharacterSheet {
        w.player_sheet(Act::Eden, id).unwrap()
    }

    #[test]
    fn a_sale_can_be_taken_back_at_the_same_price() {
        let (mut w, a, _) = two();
        w.give_item(Act::Eden, a, "bronze_sword".into());
        let before = sheet(&w, a);
        w.sell(Act::Eden, a, "bronze_sword").unwrap();
        assert_eq!(sheet(&w, a).sold.len(), 1);
        w.buy_back(Act::Eden, a, "bronze_sword").unwrap();
        let after = sheet(&w, a);
        assert_eq!((after.gold, after.inventory.len(), after.sold.len()), (before.gold, before.inventory.len(), 0));
        assert!(w.buy_back(Act::Eden, a, "bronze_sword").is_err(), "only once");
        for _ in 0..SOLD_KEPT + 3 {
            w.give_item(Act::Eden, a, "bread".into());
            w.sell(Act::Eden, a, "bread").unwrap();
        }
        assert_eq!(sheet(&w, a).sold.len(), SOLD_KEPT);
        w.sheet_mut(Act::Eden, a).unwrap().gold = 0;
        assert!(w.buy_back(Act::Eden, a, "bread").is_err());
    }

    #[test]
    fn talents_come_back_as_points_and_take_their_health_with_them() {
        let (mut w, a, _) = two();
        assert!(w.respec(Act::Eden, a).is_err(), "nothing to unlearn");
        w.select_class(Act::Eden, a, Class::Warrior).unwrap();
        w.sheet_mut(Act::Eden, a).unwrap().talent_points = 3;
        let hp = sheet(&w, a).max_health;
        for t in ["warrior_toughness", "warrior_toughness", "warrior_power"] {
            w.learn_talent(Act::Eden, a, t).unwrap();
        }
        assert!(sheet(&w, a).max_health > hp);
        w.sheet_mut(Act::Eden, a).unwrap().level = 20;
        let cost = respec_cost(&sheet(&w, a));
        assert_eq!(cost, 60);
        assert!(w.respec(Act::Eden, a).is_err(), "50 gold is not enough");
        w.sheet_mut(Act::Eden, a).unwrap().gold = 61;
        w.sheet_mut(Act::Eden, a).unwrap().level = 1;
        w.respec(Act::Eden, a).unwrap();
        let s = sheet(&w, a);
        assert_eq!((s.talent_points, s.talents.len(), s.max_health, s.gold), (3, 0, hp, 61), "free at level 1");
    }

    #[test]
    fn a_trade_moves_both_sides_or_neither() {
        let (mut w, a, b) = two();
        w.give_item(Act::Eden, a, "bread".into());
        w.give_item(Act::Eden, b, "iron_sword".into());
        let (na, nb) = (sheet(&w, a).inventory.len(), sheet(&w, b).inventory.len());
        let offer = |items: &[&str], gold| Offer { items: items.iter().map(|i| i.to_string()).collect(), gold, agreed: true };
        // One bread offered twice: refused, and nothing has moved.
        assert!(w.swap(Act::Eden, (a, &offer(&["bread", "bread"], 0)), (b, &offer(&["iron_sword"], 0))).is_err());
        assert!(w.swap(Act::Eden, (a, &offer(&["bread"], 51)), (b, &offer(&["iron_sword"], 0))).is_err());
        assert_eq!((sheet(&w, a).inventory.len(), sheet(&w, b).inventory.len()), (na, nb));
        w.swap(Act::Eden, (a, &offer(&["bread"], 30)), (b, &offer(&["iron_sword"], 5))).unwrap();
        let (sa, sb) = (sheet(&w, a), sheet(&w, b));
        assert!(sa.inventory.contains(&"iron_sword".into()) && !sb.inventory.contains(&"iron_sword".into()));
        assert_eq!((sa.gold, sb.gold), (25, 75));
        assert_eq!(sa.gold + sb.gold, 100, "no gold made or lost");
    }

    #[test]
    fn full_bags_trade_like_for_like_only() {
        let (mut w, a, b) = two();
        while w.give_item(Act::Eden, b, "bread".into()) {}
        w.give_item(Act::Eden, a, "iron_sword".into());
        let sword = Offer { items: vec!["iron_sword".into()], ..Default::default() };
        let bread = Offer { items: vec!["bread".into()], ..Default::default() };
        assert!(w.swap(Act::Eden, (a, &sword), (b, &Offer::default())).unwrap_err().contains("bags"));
        w.swap(Act::Eden, (a, &sword), (b, &bread)).unwrap();
    }

    #[test]
    fn a_partner_has_to_stand_near() {
        let (mut w, a, b) = two();
        assert_eq!(w.swap_partner(Act::Eden, a, "jubal"), Ok((b, 2)));
        assert!(w.swap_partner(Act::Eden, a, "Adah").is_err(), "not with yourself");
        w.entity_mut(Act::Eden, b).unwrap().pos.x += 500.0;
        assert!(w.swap_partner(Act::Eden, a, "jubal").is_err());
    }

    #[test]
    fn a_duel_is_counted_in_and_ends_when_one_walks_off() {
        let (mut w, a, b) = two();
        assert!(!w.start_duel(Act::Eden, a, a));
        assert!(w.start_duel(Act::Eden, a, b));
        assert!(!w.start_duel(Act::Eden, a, b), "already at it");
        let mut said = Vec::new();
        for _ in 0..(DUEL_WAIT / DT) as usize + 2 {
            for e in w.step() {
                if let SimEvent::Info { owner: 1, text } = e {
                    said.push(text);
                }
            }
        }
        assert_eq!(said, ["2...", "1...", "Fight!"]);
        w.entity_mut(Act::Eden, b).unwrap().pos.x += DUEL_RANGE + 200.0;
        let over = w.step().into_iter().filter(|e| matches!(e, SimEvent::Info { text, .. } if text.contains("walked away"))).count();
        assert_eq!(over, 2, "both are told");
        assert!([a, b].iter().all(|i| w.entity_mut(Act::Eden, *i).unwrap().duel_with.is_none()));
    }

    #[test]
    fn practised_riders_are_faster() {
        let (mut w, a, _) = two();
        let mut s = sheet(&w, a).clone();
        s.level = 20;
        let slow = crate::world::travel_speed(&s, true);
        s.level = 60;
        assert!((crate::world::travel_speed(&s, true) / slow - 1.2).abs() < 1e-3);
        assert_eq!(crate::world::travel_speed(&s, false), 180.0, "on foot nothing changes");
        w.step();
    }
}
