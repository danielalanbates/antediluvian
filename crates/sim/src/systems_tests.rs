// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! v0.13 systems, end to end through `World`: gathering, crafting,
//! consumables, rares, deeds, Omens and party loot rolls.
use super::*;
use crate::crafts;

fn hero(w: &mut World, owner: u64, at: Vec2, act: Act, level: u32) -> EntityId {
    let mut s = new_character(&format!("Hero{owner}"));
    s.act = act;
    (s.x, s.y) = (at.x, at.y);
    let id = w.spawn_player(owner, s);
    w.dev_set_level(act, id, level);
    id
}

fn sheet(w: &World, act: Act, id: EntityId) -> CharacterSheet {
    w.player_sheet(act, id).unwrap()
}

fn give(w: &mut World, act: Act, id: EntityId, item: &str, n: usize) {
    let s = w.sheet_mut(act, id).unwrap();
    s.inventory.extend(std::iter::repeat_n(item.to_string(), n));
}

/// Clear everything hostile around a spot, so a test meets only its own.
fn quiet(w: &mut World, act: Act, at: Vec2) {
    let z = w.zones.get_mut(&act).unwrap();
    let ids: Vec<_> = z.entities.values().filter(|e| e.kind == EntityKind::Enemy && e.pos.distance(at) < 900.0).map(|e| e.id).collect();
    for id in ids {
        z.remove_entity(&id);
    }
}

#[test]
fn every_node_kind_yields_its_material_and_teaches_its_skill() {
    for (tag, item, skill) in [("ore_", "ore", "mining"), ("herb_", "herb", "herbalism"), ("pool_", "fish", "fishing")] {
        let mut w = World::new(9);
        let (at, t) = w.zones[&Act::Eden]
            .entities
            .values()
            .find(|e| e.tag.as_deref().is_some_and(|t| t.starts_with(tag) && (tag == "pool_" || crafts::item(&t[tag.len()..]).is_some_and(|i| i.kind == item))))
            .map(|e| (e.pos, e.tag.clone().unwrap()))
            .unwrap_or_else(|| panic!("Eden has no {tag} node"));
        quiet(&mut w, Act::Eden, at);
        let p = hero(&mut w, 1, at + Vec2::new(-30.0, 0.0), Act::Eden, 5);
        for _ in 0..200 {
            w.set_intent(Act::Eden, p, Vec2::X * 0.01);
            w.queue_attack(Act::Eden, p);
            w.step();
            if sheet(&w, Act::Eden, p).inventory.len() > 1 {
                break;
            }
        }
        let s = sheet(&w, Act::Eden, p);
        assert!(s.inventory.iter().any(|i| crafts::item(i).is_some_and(|x| x.kind == item)), "{t} gave {:?}", s.inventory);
        assert!(s.professions.get(skill).is_some_and(|n| *n >= 1));
        assert!(s.tally.get("harvests").is_some_and(|n| *n >= 1));
    }
}

#[test]
fn a_smith_can_go_from_ore_to_a_worn_blade() {
    let mut w = World::new(3);
    let p = hero(&mut w, 1, Vec2::ZERO, Act::Eden, 12);
    let blade = crafts::recipes().iter().find(|r| r.skill == "smithing" && crafts::item(r.id).is_some_and(|i| i.gear.as_ref().is_some_and(|g| g.slot == "weapon") && i.tier == 1)).unwrap();
    assert!(w.craft(Act::Eden, p, blade.id).unwrap_err().starts_with("Requires"));
    for (i, n) in &blade.inputs {
        give(&mut w, Act::Eden, p, i, *n);
    }
    w.sheet_mut(Act::Eden, p).unwrap().professions.insert("smithing".into(), blade.level);
    let before = sheet(&w, Act::Eden, p).inventory.len();
    let said = w.craft(Act::Eden, p, blade.id).unwrap();
    assert!(said.starts_with("Made "), "{said}");
    let used: usize = blade.inputs.iter().map(|x| x.1).sum();
    let s = sheet(&w, Act::Eden, p);
    assert_eq!(s.inventory.len(), before - used + 1);
    assert!(s.professions["smithing"] > blade.level);
    w.equip(Act::Eden, p, blade.id).unwrap();
    assert_eq!(sheet(&w, Act::Eden, p).equipment["weapon"], blade.id);
    assert_eq!(gear_bonus(&sheet(&w, Act::Eden, p)).0, item_def(blade.id).unwrap().melee);
}

#[test]
fn full_bags_never_swallow_a_craft() {
    let mut w = World::new(3);
    let p = hero(&mut w, 1, Vec2::ZERO, Act::Eden, 12);
    let many = crafts::recipes().iter().find(|r| r.count > r.inputs.iter().map(|x| x.1).sum::<usize>());
    if let Some(r) = many {
        for (i, n) in &r.inputs {
            give(&mut w, Act::Eden, p, i, *n);
        }
        w.sheet_mut(Act::Eden, p).unwrap().professions.insert(r.skill.into(), r.level);
        while sheet(&w, Act::Eden, p).inventory.len() < inv_cap(&sheet(&w, Act::Eden, p)) {
            give(&mut w, Act::Eden, p, "bread", 1);
        }
        let before = sheet(&w, Act::Eden, p).inventory;
        assert!(w.craft(Act::Eden, p, r.id).is_err());
        assert_eq!(sheet(&w, Act::Eden, p).inventory, before);
    }
}

#[test]
fn draughts_share_a_cooldown_and_meals_wait_for_peace() {
    let mut w = World::new(4);
    let p = hero(&mut w, 1, Vec2::ZERO, Act::Eden, 12);
    let find = |k: &str| crafts::items().iter().find(|i| i.kind == k && i.act == Some(Act::Eden) && (k != "potion" || i.heal > 0)).unwrap().id;
    let (potion, elixir, food) = (find("potion"), find("elixir"), find("food"));
    for i in [potion, potion, elixir, elixir, food] {
        give(&mut w, Act::Eden, p, i, 1);
    }
    w.entity_mut(Act::Eden, p).unwrap().health = 20;
    w.use_item(Act::Eden, p, potion).unwrap();
    assert!(w.entity_mut(Act::Eden, p).unwrap().health > 20);
    assert!(w.use_item(Act::Eden, p, potion).unwrap_err().contains("cannot drink again"));
    // Two elixirs of a kind refresh, never stack, and the client hears.
    w.use_item(Act::Eden, p, elixir).unwrap();
    w.use_item(Act::Eden, p, elixir).unwrap();
    assert_eq!(w.auras_of(Act::Eden, p).len(), 1);
    assert!(w.step().iter().any(|e| matches!(e, SimEvent::AurasChanged { entity, .. } if *entity == p)));
    w.entity_mut(Act::Eden, p).unwrap().combat_timer = 5.0;
    assert!(w.use_item(Act::Eden, p, food).unwrap_err().contains("fight"));
    w.entity_mut(Act::Eden, p).unwrap().combat_timer = 0.0;
    w.use_item(Act::Eden, p, food).unwrap();
    assert!(!sheet(&w, Act::Eden, p).inventory.iter().any(|i| i == food));
}

#[test]
fn a_suit_adds_up_and_comes_off_clean() {
    let mut w = World::new(4);
    let p = hero(&mut w, 1, Vec2::ZERO, Act::Eden, 12);
    w.sheet_mut(Act::Eden, p).unwrap().equipment.clear();
    let bare = base_max_health(&sheet(&w, Act::Eden, p));
    let set = &crafts::sets()[0];
    let mut worn = 0;
    let mut plain = 0;
    let mut slots = std::collections::HashSet::new();
    for i in crafts::items().iter().filter(|i| i.set == Some(set.id)) {
        let g = i.gear.as_ref().unwrap();
        if !slots.insert(g.slot) {
            continue;
        }
        give(&mut w, Act::Eden, p, i.id, 1);
        w.equip(Act::Eden, p, i.id).unwrap();
        worn += 1;
        plain += g.hp;
        let want = bare + plain + crafts::set_step(set.level, worn).2;
        assert_eq!(sheet(&w, Act::Eden, p).max_health, want, "{worn} pieces");
    }
    assert_eq!(worn, 10, "one piece for every slot");
}

#[test]
fn forty_named_rares_are_out_and_come_back_named() {
    let mut w = World::new(12);
    let named = |w: &World| w.zones.values().flat_map(|z| z.entities.values()).filter(|e| e.cx.relic.is_some()).count();
    assert_eq!(named(&w), 40);
    let (id, act, at, name, relic, tag) = {
        let e = w.zones[&Act::Flood].entities.values().find(|e| e.cx.relic.is_some()).unwrap();
        (e.id, Act::Flood, e.pos, e.name.clone(), e.cx.relic.unwrap(), e.tag.clone().unwrap())
    };
    assert!(crate::mobs::mob_in(act, &tag).is_some());
    let p = hero(&mut w, 1, at + Vec2::new(-40.0, 0.0), act, 60);
    w.dev_godmode(act, p);
    w.entity_mut(act, id).unwrap().health = 1;
    w.set_target(act, p, Some(id));
    for _ in 0..200 {
        w.queue_attack(act, p);
        w.step();
        if !w.zones[&act].entities.contains_key(&id) {
            break;
        }
    }
    let s = sheet(&w, act, p);
    assert_eq!(s.tally.get(&crate::deeds::rare_key(relic)), Some(&1), "{:?}", s.tally);
    assert!(s.inventory.iter().any(|i| crafts::item(i).is_some_and(|x| x.kind == "essence")));
    let z = &w.zones[&act];
    let back = z.respawns.iter().find(|(_, e)| e.cx.relic == Some(relic)).expect("it comes back");
    assert_eq!(back.1.name, name);
    assert!(back.0 - z.tick > 500 * TICK_HZ, "no farming it by the minute");
}

#[test]
fn deeds_are_filed_once_and_grant_titles() {
    let mut w = World::new(5);
    let p = hero(&mut w, 1, Vec2::ZERO, Act::Eden, 20);
    let mut said = 0;
    for _ in 0..100 {
        said += w.step().iter().filter(|e| matches!(e, SimEvent::Info { text, .. } if text.starts_with("Deed done"))).count();
    }
    let s = sheet(&w, Act::Eden, p);
    assert!(s.deeds.iter().any(|d| d == "level_20"));
    assert_eq!(said, s.deeds.len());
    assert!(w.set_title(Act::Eden, p, "the Huntmaster").is_err());
    w.set_title(Act::Eden, p, "the Wayfarer").unwrap();
    assert_eq!(sheet(&w, Act::Eden, p).title.as_deref(), Some("the Wayfarer"));
    w.set_title(Act::Eden, p, "").unwrap();
    assert_eq!(sheet(&w, Act::Eden, p).title, None);
}

#[test]
fn an_omen_grows_with_its_crowd_and_pays_everyone() {
    let mut w = World::new(6);
    let act = Act::Eden;
    let mut events = Vec::new();
    crate::omens::rise(w.zones.get_mut(&act).unwrap(), &mut w.next_id, &mut events);
    assert!(matches!(&events[0], SimEvent::Announce { act: None, text } if text.contains("Ashkelu")));
    let r = w.zones[&act].omen.unwrap();
    let at = w.zones[&act].entities[&r.id].pos;
    quiet_except(&mut w, act, at, r.id);
    let ps: Vec<_> = (0..12).map(|k| hero(&mut w, k + 1, at + Vec2::from_angle(k as f32 * 0.52) * 40.0, act, 12)).collect();
    for p in &ps {
        w.dev_godmode(act, *p);
        w.set_target(act, *p, Some(r.id));
    }
    for _ in 0..60 {
        for p in &ps {
            w.queue_attack(act, *p);
        }
        w.step();
    }
    assert_eq!(w.zones[&act].entities[&r.id].max_health, r.share * 4, "12 fighters, one share for every 3");
    w.entity_mut(act, r.id).unwrap().health = 1;
    let mut fallen = false;
    for _ in 0..60 {
        for p in &ps {
            w.queue_attack(act, *p);
        }
        fallen |= w.step().iter().any(|e| matches!(e, SimEvent::Announce { text, .. } if text.contains("has fallen to 12 fighters")));
    }
    assert!(fallen && w.zones[&act].omen.is_none());
    for p in &ps {
        let s = sheet(&w, act, *p);
        assert_eq!(s.tally.get("omens"), Some(&1));
        assert!(s.inventory.iter().any(|i| crafts::item(i).is_some_and(|x| x.kind == "essence")));
    }
    assert!(!w.zones[&act].respawns.iter().any(|(_, e)| e.tag.as_deref() == Some("serpent_omen")));
}

fn quiet_except(w: &mut World, act: Act, at: Vec2, keep: EntityId) {
    let e = w.zones.get_mut(&act).unwrap().remove_entity(&keep).unwrap();
    quiet(w, act, at);
    w.zones.get_mut(&act).unwrap().insert_entity(keep, e);
}

#[test]
fn an_omen_leaves_if_nobody_comes() {
    let mut w = World::new(6);
    let act = Act::Hermon;
    let mut ev = Vec::new();
    crate::omens::rise(w.zones.get_mut(&act).unwrap(), &mut w.next_id, &mut ev);
    let z = w.zones.get_mut(&act).unwrap();
    let r = z.omen.unwrap();
    z.tick = r.leaves;
    ev.clear();
    crate::omens::tick(z, &mut w.next_id, &mut ev);
    assert!(z.omen.is_none() && !z.entities.contains_key(&r.id));
    assert!(matches!(&ev[0], SimEvent::Announce { act: Some(Act::Hermon), .. }));
}

#[test]
fn need_beats_greed_and_silence_still_pays_someone() {
    use crate::lootroll::Choice;
    let act = Act::Eden;
    let item = crate::gear::pick(act, 1, 0);
    for (choices, winner) in [
        (vec![Some(Choice::Greed), Some(Choice::Need), Some(Choice::Greed)], Some(1)),
        (vec![Some(Choice::Pass), Some(Choice::Pass), Some(Choice::Greed)], Some(2)),
        (vec![None, None, None], None),
    ] {
        let mut w = World::new(8);
        let ps: Vec<_> = (0..3).map(|k| hero(&mut w, k + 1, Vec2::new(k as f32 * 20.0, 0.0), act, 12)).collect();
        let mut ev = Vec::new();
        crate::lootroll::open(w.zones.get_mut(&act).unwrap(), item, &ps, &mut ev);
        assert_eq!(ev.len(), 3);
        let id = w.zones[&act].rolls[0].id;
        for (p, c) in ps.iter().zip(&choices) {
            if let Some(c) = c {
                w.loot_choice(act, *p, id, *c).unwrap();
                assert!(w.loot_choice(act, *p, id, *c).is_err(), "one answer each");
            }
        }
        let ticks = if winner.is_some() { 1 } else { 31 * TICK_HZ };
        for _ in 0..ticks {
            w.step();
        }
        let has: Vec<usize> = (0..3).filter(|k| sheet(&w, act, ps[*k]).inventory.iter().any(|i| i == item)).collect();
        assert_eq!(has.len(), 1, "exactly one copy");
        if let Some(k) = winner {
            assert_eq!(has[0], k);
        }
        assert!(w.zones[&act].rolls.is_empty());
    }
}

#[test]
fn a_new_character_sees_things_to_gather_near_the_gate_and_the_inn() {
    let w = World::new(1);
    for (at, r, need) in [(GATE_OF_EDEN, 1500.0, 6), (Vec2::ZERO, 1500.0, 25)] {
        let n = w.zones[&Act::Eden]
            .entities
            .values()
            .filter(|e| e.kind == EntityKind::Resource && e.pos.distance(at) < r && e.tag.as_deref().is_some_and(|t| t.contains('_')))
            .count();
        assert!(n >= need, "{n} nodes near {at}");
    }
    let new: usize = w.zones.values().flat_map(|z| z.entities.values()).filter(|e| e.kind == EntityKind::Resource && e.tag.as_deref().is_some_and(|t| t.starts_with("herb_") || t.starts_with("pool_"))).count();
    assert!(new >= 400, "{new}");
}
