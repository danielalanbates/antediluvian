// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Content and progression tests (beta 0.8 content batch): bags, story
//! chains, gear, respawns, health, pacing. Kept out of world.rs so the
//! combat work there stays easy to merge.

use super::*;

/// A sturdy level-`level` character at `pos` in `act` who has seen every
/// place already (no discovery XP muddies the numbers).
pub(crate) fn hero(w: &mut World, owner: u64, act: Act, pos: Vec2, level: u32) -> EntityId {
    let mut s = new_character("Hero");
    s.act = act;
    s.x = pos.x;
    s.y = pos.y;
    s.level = level;
    s.max_xp = crate::progression::xp_to_next(level);
    s.max_health = 1_000_000;
    s.health = 1_000_000;
    s.discovered = crate::pois::all_pois()
        .iter()
        .map(|p| p.name.clone())
        .chain(crate::caves::all_caves().iter().map(|c| c.name.clone()))
        .collect();
    w.spawn_player(owner, s)
}

pub(crate) fn sheet_mut(w: &mut World, act: Act, id: EntityId) -> &mut CharacterSheet {
    w.zones.get_mut(&act).unwrap().entities.get_mut(&id).unwrap().sheet.as_mut().unwrap()
}

/// Kill the nearest live enemy whose tag starts with `tag` (weakened to 1 HP
/// first), standing beside it. Returns every event of the fight.
pub(crate) fn kill_one(w: &mut World, act: Act, pid: EntityId, tag: &str) -> Vec<SimEvent> {
    let me = w.player_pos(act, pid).unwrap();
    let (tid, _) = w.zones[&act]
        .entities
        .values()
        .filter(|e| e.kind == EntityKind::Enemy && e.health > 0)
        .filter(|e| e.tag.as_deref().is_some_and(|t| t.starts_with(tag)))
        .map(|e| (e.id, e.pos))
        .min_by(|a, b| a.1.distance(me).total_cmp(&b.1.distance(me)).then(a.0.cmp(&b.0)))
        .unwrap_or_else(|| panic!("no live {tag} in {act:?}"));
    w.zones.get_mut(&act).unwrap().entities.get_mut(&tid).unwrap().health = 1;
    let mut out = Vec::new();
    for _ in 0..200 {
        let Some(tpos) = w.zones[&act].entities.get(&tid).map(|e| e.pos) else { break };
        {
            let p = w.zones.get_mut(&act).unwrap().entities.get_mut(&pid).unwrap();
            p.pos = tpos - Vec2::new(12.0, 0.0);
            p.rot = 0.0;
            p.attack_cooldown = 0.0;
        }
        w.zones.get_mut(&act).unwrap().refile_entity(pid);
        w.queue_attack(act, pid);
        out.extend(w.step());
    }
    assert!(!w.zones[&act].entities.contains_key(&tid), "{tag} would not die");
    out
}

fn infos(events: &[SimEvent], owner: u64) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            SimEvent::Info { owner: o, text } if *o == owner => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn loots(events: &[SimEvent], owner: u64) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            SimEvent::Loot { owner: o, item } if *o == owner => Some(item.clone()),
            _ => None,
        })
        .collect()
}

fn fill_bags(w: &mut World, act: Act, pid: EntityId) {
    let s = sheet_mut(w, act, pid);
    let cap = inv_cap(s);
    while s.inventory.len() < cap {
        s.inventory.push("stone".into());
    }
}

/// CP-07: a full bag announces the loss instead of a loot it never gave.
#[test]
fn full_bags_say_so_and_never_announce_lost_loot() {
    let mut w = World::new(41);
    let pid = hero(&mut w, 5, Act::Eden, Vec2::new(600.0, 0.0), 3);
    let ev = kill_one(&mut w, Act::Eden, pid, "serpent");
    assert!(!loots(&ev, 5).is_empty(), "room in the bags: loot is announced");
    fill_bags(&mut w, Act::Eden, pid);
    let before = w.player_sheet(Act::Eden, pid).unwrap().inventory.clone();
    let ev = kill_one(&mut w, Act::Eden, pid, "serpent");
    assert!(loots(&ev, 5).is_empty(), "nothing reached the bags, nothing announced");
    assert!(infos(&ev, 5).iter().any(|t| t.contains("Your bags are full") && t.contains("left behind")), "{:?}", infos(&ev, 5));
    assert_eq!(w.player_sheet(Act::Eden, pid).unwrap().inventory, before);
}

/// CL-01: quest items still drop into full bags, so a Collect never stalls.
#[test]
fn collect_quests_progress_with_full_bags() {
    let mut w = World::new(42);
    let pid = hero(&mut w, 6, Act::Eden, Vec2::new(600.0, 0.0), 3);
    sheet_mut(&mut w, Act::Eden, pid).quests.insert("the_first_forges".into(), 0);
    fill_bags(&mut w, Act::Eden, pid);
    kill_one(&mut w, Act::Eden, pid, "cainite");
    let s = w.player_sheet(Act::Eden, pid).unwrap();
    assert!(s.inventory.iter().any(|i| i == "bronze_ingot"), "quest item collected despite full bags");
    assert!(s.quests["the_first_forges"] >= 1);
}

/// CL-01: an item reward that cannot fit refuses the turn-in BEFORE the
/// quest is consumed; consumed quest items count as freed room.
#[test]
fn turn_in_waits_for_room_for_the_reward() {
    let mut w = World::new(43);
    // The Elder stands at entry + (90, 0); serpents pays a bronze sword.
    let pid = hero(&mut w, 7, Act::Eden, Vec2::new(60.0, 0.0), 2);
    sheet_mut(&mut w, Act::Eden, pid).quests.insert("serpents_in_the_garden".into(), 5);
    fill_bags(&mut w, Act::Eden, pid);
    let gold0 = w.player_sheet(Act::Eden, pid).unwrap().gold;
    let line = w.talk(Act::Eden, pid).unwrap();
    assert!(line.contains("Make room in your bags first"), "{line}");
    let s = w.player_sheet(Act::Eden, pid).unwrap();
    assert_eq!(s.quests.get("serpents_in_the_garden"), Some(&5), "quest kept");
    assert!(!s.quests_done.iter().any(|d| d == "serpents_in_the_garden"));
    assert_eq!(s.gold, gold0, "nothing paid");
    sheet_mut(&mut w, Act::Eden, pid).inventory.pop();
    let line = w.talk(Act::Eden, pid).unwrap();
    assert!(line.contains("It is done"), "{line}");
    assert!(w.player_sheet(Act::Eden, pid).unwrap().inventory.iter().any(|i| i == "bronze_sword"));

    // A Collect turn-in frees the room its own items took.
    let mut w = World::new(44);
    let pid = hero(&mut w, 8, Act::Eden, Vec2::new(260.0, -170.0), 2);
    {
        let s = sheet_mut(&mut w, Act::Eden, pid);
        s.quests.insert("the_first_forges".into(), 6);
        s.inventory = vec!["bronze_ingot".to_string(); 6];
    }
    fill_bags(&mut w, Act::Eden, pid);
    let line = w.talk(Act::Eden, pid).unwrap();
    assert!(line.contains("It is done"), "{line}");
    let s = w.player_sheet(Act::Eden, pid).unwrap();
    assert!(s.inventory.iter().any(|i| i == "bronze_bracers"));
    assert!(!s.inventory.iter().any(|i| i == "bronze_ingot"));
}

/// CL-01 on the notice boards: same rule, nothing consumed on refusal.
#[test]
fn board_turn_in_waits_for_room_too() {
    use crate::questgen::{anchors, generated, GenKind};
    let mut w = World::new(45);
    let g = generated()
        .iter()
        .find(|g| g.def.act == Act::Eden && g.kind == GenKind::Kill && g.def.item.is_some())
        .expect("an Eden board quest with an item reward");
    let an = &anchors()[g.anchor];
    let pid = hero(&mut w, 9, Act::Eden, an.pos, 12);
    {
        let s = sheet_mut(&mut w, Act::Eden, pid);
        s.quests_done.push(g.def.requires.unwrap().to_string());
        s.quests.insert(g.def.id.to_string(), g.def.objective.count());
    }
    fill_bags(&mut w, Act::Eden, pid);
    let err = w.board_turn_in(Act::Eden, pid, g.def.id).unwrap_err();
    assert!(err.contains("Make room"), "{err}");
    assert!(w.player_sheet(Act::Eden, pid).unwrap().quests.contains_key(g.def.id));
    sheet_mut(&mut w, Act::Eden, pid).inventory.pop();
    w.board_turn_in(Act::Eden, pid, g.def.id).unwrap();
    assert!(w.player_sheet(Act::Eden, pid).unwrap().inventory.iter().any(|i| Some(i.as_str()) == g.def.item));
}

/// CP-06: after the opening chain the Wanderer offers the next story step
/// before his side quests; the turn-in names him; the explore step works
/// through talk() like any other authored quest.
#[test]
fn the_story_continues_past_the_opening_chain() {
    let mut w = World::new(46);
    // Wanderer at entry + (-70, 110).
    let pid = hero(&mut w, 10, Act::Eden, Vec2::new(-70.0, 140.0), 4);
    {
        let s = sheet_mut(&mut w, Act::Eden, pid);
        for d in ["serpents_in_the_garden", "altar_of_the_firstborn", "the_flaming_sword", "fruit_of_the_thorns", "fa_first_blade"] {
            s.quests_done.push(d.into());
        }
    }
    let line = w.talk(Act::Eden, pid).unwrap();
    assert!(line.contains("land of Nod"), "story before side quests: {line}");
    assert!(w.player_sheet(Act::Eden, pid).unwrap().quests.contains_key("eden_sons_of_nod"));
    sheet_mut(&mut w, Act::Eden, pid).quests.insert("eden_sons_of_nod".into(), 10);
    let line = w.talk(Act::Eden, pid).unwrap();
    assert!(line.contains("It is done") && line.contains("Next: the Seer at the Inn of Eden"), "{line}");
    // The Seer (entry + (260, -170)) sends us to a place; arriving counts.
    teleport_to(&mut w, pid, Vec2::new(260.0, -140.0));
    let line = w.talk(Act::Eden, pid).unwrap();
    assert!(line.contains("Corrupted Lone Baobab"), "{line}");
    let place = crate::questgen::anchor_by_key("poi:252").unwrap().pos;
    teleport_to(&mut w, pid, place);
    let mut told = false;
    for _ in 0..25 {
        told |= infos(&w.step(), 10).iter().any(|t| t.contains("The Voice of the Blood") && t.contains("return to the Seer"));
    }
    assert!(told, "the arrival is announced with the quest title");
    assert_eq!(w.player_sheet(Act::Eden, pid).unwrap().quests["eden_the_voice_of_the_blood"], 1);
    teleport_to(&mut w, pid, Vec2::new(260.0, -140.0));
    let line = w.talk(Act::Eden, pid).unwrap();
    assert!(line.contains("It is done"), "{line}");
}

/// CP-04: a story step that waits on level says so instead of "peace".
#[test]
fn givers_say_when_to_come_back() {
    let mut w = World::new(47);
    let pid = hero(&mut w, 11, Act::Eden, Vec2::new(-70.0, 140.0), 3);
    {
        let s = sheet_mut(&mut w, Act::Eden, pid);
        for d in ["serpents_in_the_garden", "altar_of_the_firstborn", "the_flaming_sword", "fruit_of_the_thorns", "fa_first_blade", "zealots_at_the_gate"] {
            s.quests_done.push(d.into());
        }
    }
    let line = w.talk(Act::Eden, pid).unwrap();
    assert!(line.contains("Come back at level 4"), "{line}");
    assert!(w.player_sheet(Act::Eden, pid).unwrap().quests.is_empty());
}

fn teleport_to(w: &mut World, pid: EntityId, pos: Vec2) {
    let act = Act::Eden;
    w.zones.get_mut(&act).unwrap().entities.get_mut(&pid).unwrap().pos = pos;
    w.zones.get_mut(&act).unwrap().refile_entity(pid);
}

/// CP-05: every single-spawn quest target (and each act's alpha) lives at a
/// fixed, named POI outside the starting shelter, whatever the seed, and
/// the quest text says where.
#[test]
fn single_spawn_targets_have_fixed_named_homes() {
    use crate::questgen::{quest_home, sheltered, single_spawn_tags};
    let worlds = [World::new(1), World::new(0xA17E_D17E)];
    for act in Act::ALL {
        let tags = single_spawn_tags(act);
        assert!(tags.iter().any(|t| t.ends_with("_alpha")));
        let mut names = Vec::new();
        for tag in &tags {
            let (name, home) = quest_home(act, tag).unwrap_or_else(|| panic!("{act:?} {tag}: no home"));
            assert!(!sheltered(act, home), "{tag} lives in the starting shelter");
            assert!(!in_sanctuary(act, home));
            assert!(pvp_zones(act).all(|z| Vec2::new(z.x, z.y).distance(home) > z.radius), "{tag} in a capital");
            assert_eq!(crate::pois::pois_for_act(act).filter(|p| p.name == name).count(), 1, "{name} is ambiguous");
            assert!(!names.contains(&name), "{act:?}: two targets share {name}");
            names.push(name);
            for w in &worlds {
                let e = w.zones[&act].entities.values().find(|e| e.tag.as_deref() == Some(tag.as_str())).unwrap_or_else(|| panic!("{tag} missing"));
                assert!(e.pos.distance(home) < 120.0, "{act:?} {tag} at {:?}, home {:?}", e.pos, home);
            }
        }
    }
    // The quest text names the place.
    let mut w = World::new(48);
    let pid = hero(&mut w, 12, Act::Hermon, Vec2::new(260.0, -140.0), 14);
    {
        let s = sheet_mut(&mut w, Act::Hermon, pid);
        s.quests_done.push("oath_of_imprecation".into());
    }
    let line = w.talk(Act::Hermon, pid).unwrap();
    let (name, _) = quest_home(Act::Hermon, "stargazer").unwrap();
    assert!(line.contains("Stargazer") && line.contains(&format!("Look near {name}.")), "{line}");
    // (The Seer's unchained side quest would be offered first otherwise.)
    sheet_mut(&mut w, Act::Hermon, pid).quests_done.push("visions_of_the_gateway".into());
    let line = w.talk(Act::Hermon, pid).unwrap();
    assert!(line.contains("Not done yet") && line.contains(name), "{line}");
}

/// CP-12: only the mount questline hands out the Horn of the Dire-Wolf.
#[test]
fn only_the_mount_chain_rewards_the_horn() {
    let horn: Vec<&str> = crate::quests::all_quests().iter().filter(|q| q.item == Some("dire_wolf_horn")).map(|q| q.id).collect();
    assert_eq!(horn, vec!["mount_alphas_den"]);
    assert!(crate::quests::quest("mount_alphas_den").unwrap().min_level >= 40);
    assert!(crate::questgen::generated().iter().all(|g| g.def.item != Some("dire_wolf_horn")));
}

/// CP-08: gear has a level, bosses always drop a piece of their land's
/// pool, and quest rewards never outrun the quest.
#[test]
fn gear_levels_boss_drops_and_reward_levels() {
    let mut w = World::new(49);
    let pid = hero(&mut w, 13, Act::Hermon, Vec2::new(0.0, 0.0), 13);
    let blade = crate::gear::pick(Act::Hermon, 2, 0);
    let need = item_def(blade).unwrap().level;
    sheet_mut(&mut w, Act::Hermon, pid).inventory.push(blade.into());
    let err = w.equip(Act::Hermon, pid, blade).unwrap_err();
    assert!(err.contains(&format!("level {need}")), "{err}");
    assert!(w.player_sheet(Act::Hermon, pid).unwrap().inventory.iter().any(|i| i == blade), "refused gear stays in the bags");
    sheet_mut(&mut w, Act::Hermon, pid).level = need;
    w.equip(Act::Hermon, pid, blade).unwrap();
    assert!(w.player_sheet(Act::Hermon, pid).unwrap().equipment.values().any(|i| i == blade));
    // The act's alpha always drops a tier-2 piece of the act.
    let ev = kill_one(&mut w, Act::Hermon, pid, "watcher_alpha");
    let got: Vec<String> = loots(&ev, 13);
    assert!(
        got.iter().any(|i| crate::gear::piece(i).is_some_and(|g| g.tier == 2 && g.act == Act::Hermon)),
        "alpha loot {got:?}"
    );
    // Authored rewards never ask for more level than the quest.
    for q in crate::quests::all_quests() {
        if let Some(d) = q.item.and_then(item_def) {
            assert!(d.level <= q.min_level, "{}: reward {} needs {} (quest {})", q.id, d.id, d.level, q.min_level);
        }
    }
    // Some boards and every Dweller bounty pay in gear.
    let gear_boards = crate::questgen::generated().iter().filter(|g| g.def.item.is_some_and(|i| crate::gear::piece(i).is_some())).count();
    assert!(gear_boards >= 30 + 30, "{gear_boards}");
}

/// CL-15: the best weapon in the game is no longer a level-10 item.
#[test]
fn the_best_weapons_come_late() {
    let weapons = ITEMS.iter().chain(crate::gear::pool().iter().map(|g| &g.def)).filter(|d| d.slot == "weapon");
    let best = weapons.max_by_key(|d| d.melee + d.spell).unwrap();
    assert!(best.level >= 50, "best weapon {} needs only level {}", best.id, best.level);
    assert_eq!(item_def("warlords_star_blade").unwrap().level, 47);
}

/// CL-18: maximum health is recomputed from level, class, talents and worn
/// unbroken gear; the starting skins count; old saves are made whole.
#[test]
fn max_health_counts_the_skins_and_every_worn_piece() {
    let fresh = new_character("Fresh");
    assert_eq!(fresh.max_health, 115, "100 + the skins' 15");
    assert_eq!(base_max_health(&fresh), 115);
    let mut w = World::new(50);
    // A save from before the fix: skins worn, their 15 never added.
    let mut old = new_character("Old");
    old.max_health = 100;
    old.health = 100;
    old.x = 0.0;
    old.y = 0.0;
    let pid = w.spawn_player(14, old);
    assert_eq!(w.player_sheet(Act::Eden, pid).unwrap().max_health, 115, "migrated on spawn");
    assert_eq!(w.zones[&Act::Eden].entities[&pid].max_health, 115);
    // Swap the skins for a hide vest (+30): exactly +15, both ways round.
    sheet_mut(&mut w, Act::Eden, pid).inventory.push("hide_vest".into());
    w.equip(Act::Eden, pid, "hide_vest").unwrap();
    assert_eq!(w.player_sheet(Act::Eden, pid).unwrap().max_health, 130);
    w.equip(Act::Eden, pid, "animal_skins").unwrap();
    assert_eq!(w.player_sheet(Act::Eden, pid).unwrap().max_health, 115);
    // A broken piece adds nothing until mended.
    {
        let s = sheet_mut(&mut w, Act::Eden, pid);
        s.durability.insert("animal_skins".into(), 0);
        s.inventory.push("hide_vest".into());
    }
    w.equip(Act::Eden, pid, "hide_vest").unwrap();
    w.equip(Act::Eden, pid, "animal_skins").unwrap();
    assert_eq!(w.player_sheet(Act::Eden, pid).unwrap().max_health, 100, "broken skins count for nothing");
    sheet_mut(&mut w, Act::Eden, pid).gold = 1000;
    w.repair(Act::Eden, pid).unwrap();
    assert_eq!(w.player_sheet(Act::Eden, pid).unwrap().max_health, 115, "mended skins count again");
    // Level and class: dev level-set keeps the gear in the sum.
    w.dev_set_level(Act::Eden, pid, 10);
    assert_eq!(w.player_sheet(Act::Eden, pid).unwrap().max_health, 100 + 15 * 9 + 15);
    w.select_class(Act::Eden, pid, Class::Warrior).unwrap();
    let s = w.player_sheet(Act::Eden, pid).unwrap();
    assert_eq!(s.max_health, base_max_health(&s));
    assert_eq!(s.health, s.max_health);
}

/// CP-14: the opening chain has numbers to share: 12 serpents, 12 cainites
/// and 10 wisps, each tag in two camps by the inn.
#[test]
fn the_opening_camps_are_big_enough_to_share() {
    let w = World::new(0xA17E_D17E);
    for (tag, n) in [("serpent", 12), ("cainite", 12), ("ember_wisp", 10)] {
        assert_eq!(act_spawn_table(Act::Eden).iter().find(|(t, _)| *t == tag).unwrap().1, n);
        let near: Vec<Vec2> = w.zones[&Act::Eden].entities.values()
            .filter(|e| e.tag.as_deref() == Some(tag) && e.origin.length() < SAFE_RING + 600.0)
            .map(|e| e.origin)
            .collect();
        assert_eq!(near.len(), n, "{tag}: all {n} start by the inn");
        // Two camps: some pair of members stands well apart.
        assert!(near.iter().any(|a| near.iter().any(|b| a.distance(*b) > 300.0)), "{tag}: one camp only");
    }
}

/// CP-14: a single-target kill credits every holder within 300 units.
#[test]
fn a_single_target_kill_credits_everyone_nearby_who_holds_it() {
    let mut w = World::new(51);
    let (_, home) = crate::questgen::quest_home(Act::Hermon, "oathstone").unwrap();
    let a = hero(&mut w, 21, Act::Hermon, home - Vec2::new(60.0, 0.0), 14);
    let b = hero(&mut w, 22, Act::Hermon, home + Vec2::new(0.0, 150.0), 14);
    let c = hero(&mut w, 23, Act::Hermon, home + Vec2::new(0.0, 700.0), 14);
    for id in [a, b, c] {
        sheet_mut(&mut w, Act::Hermon, id).quests.insert("oath_of_imprecation".into(), 0);
    }
    let ev = kill_one(&mut w, Act::Hermon, a, "oathstone");
    let got = |w: &World, id| w.player_sheet(Act::Hermon, id).unwrap().quests["oath_of_imprecation"];
    assert_eq!(got(&w, a), 1, "the killer");
    assert_eq!(got(&w, b), 1, "a bystander within 300 units who holds the quest");
    assert_eq!(got(&w, c), 0, "too far away");
    assert!(infos(&ev, 22).iter().any(|t| t.contains("shared")), "{:?}", infos(&ev, 22));
}

/// CP-15 + CP-16: outleveled kills and quests pay less; progress lines
/// name the quest, not its id.
#[test]
fn outleveled_xp_and_readable_progress() {
    let mut w = World::new(52);
    let low = hero(&mut w, 24, Act::Eden, Vec2::new(600.0, 0.0), 2);
    let high = hero(&mut w, 25, Act::Eden, Vec2::new(600.0, 0.0), 30);
    sheet_mut(&mut w, Act::Eden, low).quests.insert("serpents_in_the_garden".into(), 0);
    let ev = kill_one(&mut w, Act::Eden, low, "serpent");
    assert!(infos(&ev, 24).iter().any(|t| t.starts_with("Quest: Serpents In The Garden - 1/5")), "{:?}", infos(&ev, 24));
    assert!(!infos(&ev, 24).iter().any(|t| t.contains("serpents_in_the_garden")));
    let xp_low = w.player_sheet(Act::Eden, low).unwrap().xp;
    let x0 = w.player_sheet(Act::Eden, high).unwrap().xp;
    let ev = kill_one(&mut w, Act::Eden, high, "serpent");
    let _ = ev;
    let xp_high = w.player_sheet(Act::Eden, high).unwrap().xp - x0;
    assert!(xp_high >= 1 && xp_high * 5 <= xp_low, "level 30 earns a tenth ({xp_high} vs {xp_low})");
    // Quest XP: a level-30 turning in a level-1 quest gets the floor.
    let line = w.dev_quest_complete(Act::Eden, high, "serpents_in_the_garden");
    assert!(line.contains("+12 xp"), "{line}");
    let line = w.dev_quest_complete(Act::Eden, low, "serpents_in_the_garden");
    assert!(line.contains("+120 xp"), "{line}");
    // Collect lines name the item too.
    sheet_mut(&mut w, Act::Eden, low).quests.insert("the_first_forges".into(), 0);
    let ev = kill_one(&mut w, Act::Eden, low, "cainite");
    assert!(infos(&ev, 24).iter().any(|t| t.contains("The First Forges - 1/6 Bronze Ingot")), "{:?}", infos(&ev, 24));
}

/// CP-16 doc counts: 72 table quests + 30 story quests + 10 hall quests + 950 board quests.
#[test]
fn quest_totals_match_the_docs() {
    assert_eq!(crate::quests::QUESTS.len(), 72);
    assert_eq!(crate::quests::all_quests().len(), 112);
    assert_eq!(crate::questgen::total_quests(), 1062);
}

/// v0.12: villages and capitals are solid on the server. No NPC, gathering
/// node or quest camp may sit inside a building, and a hero walking into a
/// house is stopped at its wall.
#[test]
fn buildings_leave_npcs_nodes_and_camps_reachable() {
    let w = World::new(77);
    let mut bad = Vec::new();
    for act in Act::ALL {
        let Some(z) = w.zones.get(&act) else { continue };
        for e in z.entities.values() {
            let check = matches!(e.kind, EntityKind::Npc | EntityKind::Resource);
            if check && crate::buildings::blocked(act, e.pos, 2.0) {
                bad.push(format!("{act:?} {:?} {:?} at {:?}", e.kind, e.tag.as_deref().or(e.name.as_deref()), e.pos));
            }
        }
    }
    assert!(bad.is_empty(), "{} entities inside buildings: {:#?}", bad.len(), &bad[..bad.len().min(20)]);
}

#[test]
fn a_hero_cannot_walk_through_a_house() {
    let all = crate::buildings::parse(crate::buildings::DISC_DATA).unwrap();
    // A hub-village house disc in Eden, approached from open ground.
    let d = all
        .iter()
        .find(|d| d.act == 0 && d.pos.length() > 320.0 && d.pos.length() < 470.0 && d.r > 20.0)
        .expect("an Eden hub house");
    let dir = d.pos.normalize();
    let mut start = d.pos + dir * (d.r + 80.0);
    while crate::buildings::blocked(Act::Eden, start, 10.0) {
        start += dir * 20.0;
    }
    let mut w = World::new(78);
    let pid = hero(&mut w, 9, Act::Eden, start, 3);
    w.set_intent(Act::Eden, pid, -dir);
    for _ in 0..(TICK_HZ as usize * 6) {
        w.step();
    }
    let p = w.zones[&Act::Eden].entities[&pid].pos;
    assert!(!crate::buildings::blocked(Act::Eden, p, 8.0), "hero ended inside a building at {p:?}");
    assert!(p.distance(start) > 20.0, "hero should still have moved toward the house");
}
