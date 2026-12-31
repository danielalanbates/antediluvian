// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Gathering, crafting, consumables, crafted gear and named rares (v0.13).
//!
//! Everything here is data: `assets/data/crafting.json` and `rares.json`,
//! written by `scripts/gen_content.py`. This module gives the ids meaning
//! and the world a few small hooks:
//!
//! * `item(id)`        what a material, draught, dish or crafted piece is;
//! * `recipe(id)`      how it is made, and `craft` makes it;
//! * `use_consumable`  what drinking or eating it does;
//! * `seed_nodes`      ore veins, herbs, fibre plants and fishing pools;
//! * `seed_rares`      forty named beasts, each with a relic of its own;
//! * `side_drops`      hides, cloth, meat and essences from ordinary foes;
//! * `set_bonus`       what two, four and six pieces of a suit add.
//!
//! Skills rise as you work and never gate a gathering node, so a new
//! character can pick up anything they see. Recipes ask for skill.

use crate::abilities::AuraKind;
use crate::world::{inv_cap, Aura, Entity, ItemDef, Rng, Zone, PROFESSION_CAP};
use antediluvia_protocol::{Act, CharacterSheet, EntityId, EntityKind, WORLD_BOUNDS};
use glam::Vec2;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Skills that make things, in the order the crafting window lists them.
pub const CRAFTS: [&str; 7] = ["smithing", "carving", "leatherworking", "tailoring", "jewelry", "alchemy", "cooking"];
/// Skills that gather them.
pub const GATHERING: [&str; 5] = ["mining", "woodcutting", "herbalism", "fishing", "skinning"];
/// Skill points between one act's recipes and the next.
pub const TIER_SKILL: u32 = 60;
/// Seconds between two draughts.
pub const DRAUGHT_COOLDOWN: f32 = 45.0;

#[derive(serde::Deserialize)]
struct ItemRow {
    id: String,
    kind: String,
    icon: String,
    price: u32,
    act: Option<String>,
    #[serde(default)]
    level: u32,
    #[serde(default)]
    tier: u8,
    #[serde(default)]
    gear: Option<String>,
    #[serde(default)]
    set: Option<String>,
    #[serde(default)]
    heal: i32,
    #[serde(default)]
    mana: i32,
    #[serde(default)]
    stamina: i32,
    #[serde(default)]
    wake: f32,
    #[serde(default)]
    aura: Option<String>,
    #[serde(default)]
    mag: f32,
    #[serde(default)]
    secs: f32,
}

#[derive(serde::Deserialize)]
struct RecipeRow {
    id: String,
    skill: String,
    level: u32,
    inputs: Vec<(String, usize)>,
    count: usize,
}

#[derive(serde::Deserialize)]
struct SetRow {
    id: String,
    name: String,
    act: String,
}

#[derive(serde::Deserialize)]
struct File {
    items: Vec<ItemRow>,
    recipes: Vec<RecipeRow>,
    sets: Vec<SetRow>,
}

/// A material, consumable or crafted piece.
pub struct Item {
    pub id: &'static str,
    /// reagent, ore, hide, fibre, gem, meat, essence, ingot, leather, cloth,
    /// herb, fish, potion, elixir, food or gear.
    pub kind: &'static str,
    /// Icon family (the client tints it by act).
    pub icon: &'static str,
    pub price: u32,
    pub act: Option<Act>,
    pub level: u32,
    /// Gear: 1 fine work, 3 masterwork or relic.
    pub tier: u8,
    pub gear: Option<ItemDef>,
    pub set: Option<&'static str>,
    pub heal: i32,
    pub mana: i32,
    pub stamina: i32,
    pub wake: f32,
    pub aura: Option<AuraKind>,
    pub mag: f32,
    pub secs: f32,
}

impl Item {
    pub fn consumable(&self) -> bool {
        matches!(self.kind, "potion" | "elixir" | "food")
    }
}

/// How something is made. The id is the id of what comes out.
pub struct Craft {
    pub id: &'static str,
    pub skill: &'static str,
    pub level: u32,
    pub inputs: Vec<(&'static str, usize)>,
    pub count: usize,
}

/// A suit whose pieces add up.
pub struct Set {
    pub id: &'static str,
    pub name: &'static str,
    pub act: Act,
    pub level: u32,
}

struct Book {
    items: Vec<Item>,
    by_id: HashMap<&'static str, usize>,
    recipes: Vec<Craft>,
    recipe_by_id: HashMap<&'static str, usize>,
    sets: Vec<Set>,
}

fn keep(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn act_named(s: &str) -> Act {
    Act::ALL.iter().copied().find(|a| a.as_str() == s).expect("crafting data: unknown act")
}

fn aura_named(s: &str) -> AuraKind {
    match s {
        "hot" => AuraKind::Hot,
        "might" => AuraKind::Might,
        "guard" => AuraKind::Guard,
        "haste" => AuraKind::Haste,
        "shield" => AuraKind::Shield,
        other => panic!("crafting data: unknown aura {other}"),
    }
}

fn book() -> &'static Book {
    static B: OnceLock<Book> = OnceLock::new();
    B.get_or_init(|| {
        let f: File = serde_json::from_str(include_str!("../../../assets/data/crafting.json")).expect("crafting.json parses");
        let items: Vec<Item> = f
            .items
            .into_iter()
            .map(|r| {
                let id = keep(r.id);
                let gear = r.gear.map(|k| {
                    let (slot, melee, spell, hp) = crate::gear::budget(&k, r.level, r.tier);
                    ItemDef { id, slot, melee, spell, hp, level: r.level }
                });
                Item {
                    id,
                    kind: keep(r.kind),
                    icon: keep(r.icon),
                    price: r.price,
                    act: r.act.as_deref().map(act_named),
                    level: r.level,
                    tier: r.tier,
                    gear,
                    set: r.set.map(keep),
                    heal: r.heal,
                    mana: r.mana,
                    stamina: r.stamina,
                    wake: r.wake,
                    aura: r.aura.as_deref().map(aura_named),
                    mag: r.mag,
                    secs: r.secs,
                }
            })
            .collect();
        let by_id = items.iter().enumerate().map(|(i, x)| (x.id, i)).collect();
        let recipes: Vec<Craft> = f
            .recipes
            .into_iter()
            .map(|r| Craft {
                id: keep(r.id),
                skill: CRAFTS.iter().copied().find(|c| *c == r.skill).expect("crafting data: unknown skill"),
                level: r.level,
                inputs: r.inputs.into_iter().map(|(i, n)| (keep(i), n)).collect(),
                count: r.count,
            })
            .collect();
        let recipe_by_id = recipes.iter().enumerate().map(|(i, x)| (x.id, i)).collect();
        let sets = f
            .sets
            .into_iter()
            .map(|s| {
                let id = keep(s.id);
                let level = items.iter().filter(|i| i.set == Some(id)).map(|i| i.level).max().unwrap_or(1);
                Set { id, name: keep(s.name), act: act_named(&s.act), level }
            })
            .collect();
        Book { items, by_id, recipes, recipe_by_id, sets }
    })
}

pub fn items() -> &'static [Item] {
    &book().items
}

pub fn item(id: &str) -> Option<&'static Item> {
    let b = book();
    b.by_id.get(id).map(|i| &b.items[*i])
}

pub fn recipes() -> &'static [Craft] {
    &book().recipes
}

pub fn recipe(id: &str) -> Option<&'static Craft> {
    let b = book();
    b.recipe_by_id.get(id).map(|i| &b.recipes[*i])
}

pub fn sets() -> &'static [Set] {
    &book().sets
}

/// Can `item` be used from the bags?
pub fn is_consumable(id: &str) -> bool {
    crate::world::CONSUMABLES.contains(&id) || item(id).is_some_and(Item::consumable)
}

/// Quality of anything in this book.
pub fn rarity(it: &Item) -> antediluvia_protocol::Rarity {
    use antediluvia_protocol::Rarity::*;
    match (it.kind, it.tier) {
        ("gear", 3) => Epic,
        ("gear", _) => Uncommon,
        ("essence", _) => Rare,
        ("gem", _) | ("elixir", _) => Uncommon,
        _ => Common,
    }
}

// ─── Skills ──────────────────────────────────────────────────────────────────

/// A character's skill; nobody starts below 1, so first recipes are open.
pub fn skill_of(s: &CharacterSheet, skill: &str) -> u32 {
    s.professions.get(skill).copied().unwrap_or(0).max(1)
}

/// Points a craft teaches at this skill: more for harder work, half (every
/// other piece) once it is easy, nothing once it is trivial.
pub fn lesson(r: &Craft, skill: u32) -> u32 {
    let full = match item(r.id) {
        Some(i) if i.kind == "gear" && i.tier >= 3 => 6,
        Some(i) if i.kind == "gear" => 3,
        Some(i) if i.consumable() => 2,
        _ => 1,
    };
    match skill.saturating_sub(r.level) {
        0..=29 => full,
        30..=69 => (full / 2).max((skill % 2 == 0) as u32),
        _ => 0,
    }
}

fn learn(s: &mut CharacterSheet, skill: &str, pts: u32) {
    if pts == 0 {
        return;
    }
    let v = s.professions.entry(skill.to_string()).or_insert(0);
    *v = (*v + pts).min(PROFESSION_CAP);
}

/// How many of `r` the bags could make right now.
pub fn can_make(s: &CharacterSheet, r: &Craft) -> usize {
    r.inputs
        .iter()
        .map(|(i, n)| s.inventory.iter().filter(|x| x.as_str() == *i).count() / n)
        .min()
        .unwrap_or(0)
}

/// Make one batch of `r`.
pub fn craft(s: &mut CharacterSheet, r: &Craft) -> Result<String, String> {
    use crate::questgen::pretty;
    let have = skill_of(s, r.skill);
    if have < r.level {
        return Err(format!("Requires {} {} (you have {have}).", r.skill, r.level));
    }
    for (i, n) in &r.inputs {
        let got = s.inventory.iter().filter(|x| x.as_str() == *i).count();
        if got < *n {
            return Err(format!("Requires {n} {} (you have {got}).", pretty(i)));
        }
    }
    let used: usize = r.inputs.iter().map(|(_, n)| n).sum();
    if s.inventory.len() - used + r.count > inv_cap(s) {
        return Err("Your bags are full.".into());
    }
    for (i, n) in &r.inputs {
        for _ in 0..*n {
            if let Some(k) = s.inventory.iter().position(|x| x == i) {
                s.inventory.remove(k);
            }
        }
    }
    for _ in 0..r.count {
        s.inventory.push(r.id.to_string());
    }
    learn(s, r.skill, lesson(r, have));
    *s.tally.entry("crafted".into()).or_insert(0) += 1;
    let made = if r.count > 1 { format!("{} {}", r.count, pretty(r.id)) } else { pretty(r.id) };
    let now = skill_of(s, r.skill);
    Ok(if now > have { format!("Made {made}. {} is now {now}.", pretty(r.skill)) } else { format!("Made {made}.") })
}

// ─── Consumables ─────────────────────────────────────────────────────────────

/// Eat or drink `it` (already known to be in the bags at `idx`).
pub fn use_consumable(e: &mut Entity, idx: usize, it: &'static Item) -> Result<String, String> {
    use crate::questgen::pretty;
    let id = e.id;
    let Some(s) = e.sheet.as_mut() else { return Err("no sheet".into()) };
    if e.health <= 0 {
        return Err("The dead have no appetite.".into());
    }
    if s.level < it.level {
        return Err(format!("You must be level {} to use the {}.", it.level, pretty(it.id)));
    }
    match it.kind {
        "food" if e.combat_timer > 0.0 => return Err("You cannot eat in the middle of a fight.".into()),
        "potion" => {
            let cd = e.cooldowns.get("draught").copied().unwrap_or(0.0);
            if cd > 0.0 {
                return Err(format!("You cannot drink again for {cd:.0}s."));
            }
            e.cooldowns.insert("draught".into(), DRAUGHT_COOLDOWN);
        }
        _ => {}
    }
    s.inventory.remove(idx);
    let mut did: Vec<String> = Vec::new();
    if it.heal > 0 {
        let was = e.health;
        e.health = (e.health + it.heal).min(e.max_health);
        s.health = e.health;
        did.push(format!("{} health", e.health - was));
    }
    if it.mana > 0 && s.max_mana > 0 {
        let was = s.mana;
        s.mana = (s.mana + it.mana).min(s.max_mana);
        if s.mana > was {
            did.push(format!("{} mana", s.mana - was));
        }
    }
    if it.stamina > 0 {
        let was = s.stamina;
        s.stamina = (s.stamina + it.stamina).min(s.max_stamina);
        if s.stamina > was {
            did.push(format!("{} stamina", s.stamina - was));
        }
    }
    if it.wake > 0.0 {
        s.wakefulness = (s.wakefulness + it.wake).min(100.0);
        did.push("a clear head".into());
    }
    *s.tally.entry("consumed".into()).or_insert(0) += 1;
    let verb = if it.kind == "food" { "eat" } else if it.id.ends_with("_oil") { "rub on" } else { "drink" };
    let mut text = format!("You {verb} the {}", pretty(it.id));
    if !did.is_empty() {
        text += &format!(" and gain {}", did.join(", "));
    }
    if let Some(kind) = it.aura {
        // One meal at a time, and one elixir of each kind.
        e.auras.retain(|a| !(a.kind == kind && item(a.ability).is_some()));
        e.auras.push(Aura { kind, left: it.secs, mag: it.mag, src: id, ability: it.id, tick: 0.0 });
        text += &format!(". {}", effect_line(it).unwrap_or_default());
        return Ok(text);
    }
    Ok(text + ".")
}

/// What an elixir or dish does, in a sentence.
pub fn effect_line(it: &Item) -> Option<String> {
    let kind = it.aura?;
    let time = if it.secs >= 120.0 { format!("{:.0} minutes", it.secs / 60.0) } else { format!("{:.0} seconds", it.secs) };
    let pct = (it.mag * 100.0).round();
    Some(match kind {
        AuraKind::Hot => format!("Mends {:.0} health a second for {time}.", it.mag),
        AuraKind::Might => format!("You deal {pct:.0}% more damage for {time}."),
        AuraKind::Guard => format!("You take {pct:.0}% less damage for {time}."),
        AuraKind::Haste => format!("You move {pct:.0}% faster for {time}."),
        AuraKind::Shield => format!("Absorbs {:.0} damage within {time}.", it.mag),
        _ => return None,
    })
}

// ─── Sets ────────────────────────────────────────────────────────────────────

/// (melee, spell, health) that `n` worn pieces of a set of `level` add.
pub fn set_step(level: u32, n: usize) -> (i32, i32, i32) {
    let l = level as i32;
    let mut b = (0, 0, 0);
    if n >= 2 {
        b.2 += 10 + l;
    }
    if n >= 4 {
        b.0 += 2 + l / 8;
        b.1 += 2 + l / 8;
    }
    if n >= 6 {
        b.0 += 3 + l / 6;
        b.1 += 3 + l / 6;
        b.2 += 20 + 2 * l;
    }
    b
}

/// Worn, unbroken pieces of each set.
pub fn worn_sets(s: &CharacterSheet) -> [usize; 5] {
    let mut n = [0usize; 5];
    for id in s.equipment.values() {
        if let Some(set) = item(id).and_then(|i| i.set) {
            if !crate::durability::is_broken(s, id) {
                if let Some(k) = sets().iter().position(|x| x.id == set) {
                    n[k] += 1;
                }
            }
        }
    }
    n
}

/// Everything worn sets add: (melee, spell, health).
pub fn set_bonus(s: &CharacterSheet) -> (i32, i32, i32) {
    let mut b = (0, 0, 0);
    for (k, n) in worn_sets(s).into_iter().enumerate() {
        if n >= 2 {
            let x = set_step(sets()[k].level, n);
            b = (b.0 + x.0, b.1 + x.1, b.2 + x.2);
        }
    }
    b
}

// ─── Nodes ───────────────────────────────────────────────────────────────────

fn of_kind(act: Act, kind: &str) -> Vec<&'static str> {
    items().iter().filter(|i| i.act == Some(act) && i.kind == kind).map(|i| i.id).collect()
}

/// The skill that works a node, from its tag.
pub fn node_skill(tag: &str) -> &'static str {
    match tag.split('_').next() {
        Some("herb") => "herbalism",
        Some("pool") => "fishing",
        Some("ore") | Some("rock") => "mining",
        _ => "woodcutting",
    }
}

/// What a node of this module's own (`herb_`, `pool_`, and `ore_` of this
/// book) yields to a gatherer of `skill`: (item, count, bonus find).
pub fn harvest(act: Act, tag: &str, skill: u32, r1: f32, r2: f32) -> Option<(&'static str, usize, Option<&'static str>)> {
    let tier = Act::ALL.iter().position(|a| *a == act).unwrap_or(0) as u32;
    // A practised hand (the act's tier and then some) brings back more.
    let practised = skill >= tier * TIER_SKILL + 40;
    let extra = (practised && r1 < 0.5) as usize;
    if let Some(id) = tag.strip_prefix("herb_") {
        return item(id).map(|i| (i.id, 1 + extra + (r2 < 0.35) as usize, None));
    }
    if tag.starts_with("pool_") {
        let fish = of_kind(act, "fish");
        let f = fish[(r2 >= 0.6) as usize % fish.len()];
        // Now and then the net comes up with something that glitters.
        let gem = (r1 > 0.94).then(|| of_kind(act, "gem")[0]);
        return Some((f, 1 + extra, gem));
    }
    if let Some(id) = tag.strip_prefix("ore_") {
        let it = item(id)?;
        let gem = (r2 < 0.18).then(|| of_kind(act, "gem")[0]);
        return Some((it.id, 2 + extra, gem));
    }
    None
}

/// How many of each node an act gets.
pub const NODES: [(&str, usize); 4] = [("ore", 36), ("fibre", 26), ("herb", 45), ("pool", 22)];

/// Lay out an act's veins, plants and pools: half of them in the country
/// around the inn, the rest across the land, in twos and threes.
pub fn seed_nodes(zone: &mut Zone, next_id: &mut EntityId) {
    let act = zone.act;
    let k = Act::ALL.iter().position(|a| *a == act).unwrap_or(0) as u64;
    let mut rng = Rng::new(0x5EED_0F0E ^ (k + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let lim = WORLD_BOUNDS * 0.93;
    let mut place = |zone: &mut Zone, tag: String, at: Vec2| {
        let pos = crate::buildings::free_spot(act, at.clamp(Vec2::splat(-lim), Vec2::splat(lim)), 12.0);
        let id = *next_id;
        *next_id += 1;
        zone.entities.insert(id, crate::world::st_make_resource(id, pos, &tag));
    };
    for (kind, n) in NODES {
        let names = if kind == "pool" { vec!["spring"] } else { of_kind(act, kind) };
        let prefix = if kind == "fibre" { "herb" } else { kind };
        let mut left = n;
        let mut patch = 0;
        while left > 0 {
            let a = rng.range(0.0, std::f32::consts::TAU);
            let near = patch % 2 == 0;
            let r = if near { rng.range(300.0, 1500.0) } else { rng.range(1500.0, 3300.0) };
            // Half of Eden's near patches sit on the Gate road, where new
            // characters start.
            let hub = if act == Act::Eden && patch % 4 == 0 { crate::world::GATE_OF_EDEN * 0.6 } else { zone.entry };
            let c = hub + Vec2::new(a.cos(), a.sin()) * r;
            let group = left.min(if kind == "pool" { 2 } else { 3 });
            for g in 0..group {
                let name = names[(patch + g / 2) % names.len()];
                let off = Vec2::new(rng.range(-90.0, 90.0), rng.range(-90.0, 90.0));
                place(zone, format!("{prefix}_{name}"), c + off);
            }
            left -= group;
            patch += 1;
        }
    }
    // Timber within a walk of the inn: staves and stew both want wood.
    for _ in 0..6 {
        let a = rng.range(0.0, std::f32::consts::TAU);
        let c = zone.entry + Vec2::new(a.cos(), a.sin()) * rng.range(350.0, 1300.0);
        for _ in 0..3 {
            let off = Vec2::new(rng.range(-80.0, 80.0), rng.range(-80.0, 80.0));
            place(zone, "tree".into(), c + off);
        }
    }
}

// ─── Side drops ──────────────────────────────────────────────────────────────

/// Legacy foes that walk on two legs carry cloth; the rest are skinned.
fn wears_cloth(tag: &str) -> bool {
    const PEOPLE: &[&str] = &[
        "cainite", "cultist", "zealot", "watcher", "giant", "drinker", "herald", "hahyah", "guard", "smith", "sorcerer",
        "raider", "stargazer", "shade",
    ];
    PEOPLE.iter().any(|w| tag.contains(w))
}

/// What a living foe leaves besides its trophy: (item, skill it teaches).
/// `boss` foes always leave the act's essence.
pub fn side_drops(act: Act, tag: &str, boss: bool, r: [f32; 3]) -> Vec<(&'static str, Option<&'static str>)> {
    let mut out = Vec::new();
    if tag.contains("elemental") || tag.contains("wisp") {
        // Nothing to skin; now and then the ember outlives the body.
        if r[0] < 0.03 {
            out.push((of_kind(act, "essence")[0], None));
        }
    } else if crate::mobs::mob_in(act, tag).is_none() && wears_cloth(tag) {
        if r[0] < 0.35 {
            out.push((of_kind(act, "fibre")[0], None));
        }
    } else {
        if r[0] < 0.40 {
            out.push((of_kind(act, "hide")[0], Some("skinning")));
        }
        if r[1] < 0.22 {
            out.push((of_kind(act, "meat")[0], None));
        }
    }
    if boss || r[2] < 0.006 {
        out.push((of_kind(act, "essence")[0], None));
    }
    out
}

// ─── Named rares ─────────────────────────────────────────────────────────────

#[derive(serde::Deserialize)]
pub struct Rare {
    pub name: String,
    pub act: Act,
    pub tag: String,
    pub level: u32,
    pub x: f32,
    pub y: f32,
    pub relic: String,
}

/// Chance that a named rare gives up its relic.
pub const RELIC_CHANCE: f32 = 0.35;

pub fn rares() -> &'static [Rare] {
    static R: OnceLock<Vec<Rare>> = OnceLock::new();
    R.get_or_init(|| serde_json::from_str(include_str!("../../../assets/data/rares.json")).expect("rares.json parses"))
}

/// The rare that carries this relic.
pub fn rare_of(relic: &str) -> Option<&'static Rare> {
    rares().iter().find(|r| r.relic == relic)
}

pub fn make_rare(id: EntityId, r: &'static Rare) -> Entity {
    let pos = crate::buildings::free_spot(r.act, crate::world::out_of_sanctuary(r.act, Vec2::new(r.x, r.y)), 12.0);
    let mut e = crate::world::st_make_enemy(id, pos, &r.tag, r.act);
    let l = r.level as i32;
    e.name = Some(r.name.clone());
    e.level = r.level;
    e.max_health = (30 + l * 8) * 5;
    e.health = e.max_health;
    e.damage = ((4 + l) as f32 * 1.5).round() as i32;
    e.xp_value = (10 + l * 3) as u32 * 6;
    e.aggro_range = 260.0;
    e.patrol_radius = 420.0;
    e.kind = EntityKind::Enemy;
    e.cx.relic = Some(r.relic.as_str());
    e
}

pub fn seed_rares(zone: &mut Zone, next_id: &mut EntityId) {
    for r in rares().iter().filter(|r| r.act == zone.act) {
        let id = *next_id;
        *next_id += 1;
        let e = make_rare(id, r);
        zone.entities.insert(id, e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::{sell_price, staple_price, vendor_price};
    use crate::world::item_def;

    #[test]
    fn the_book_is_whole() {
        assert_eq!(items().len(), 304);
        assert_eq!(recipes().len(), 175);
        assert_eq!(rares().len(), 40);
        for i in items() {
            assert!(vendor_price(i.id).is_some(), "{} has no price", i.id);
            assert!(crate::world::ITEMS.iter().all(|x| x.id != i.id) && crate::gear::piece(i.id).is_none(), "{} is taken", i.id);
            if i.kind == "gear" {
                let d = item_def(i.id).expect("gear resolves");
                assert!(d.melee + d.spell + d.hp > 0);
                let (lo, hi) = crate::mobs::act_band(i.act.unwrap());
                // What a dungeon leaves is a little beyond its act.
                let over = if crate::dungeons::DUNGEONS.iter().any(|d| d.bosses.iter().any(|b| b.relics.contains(&i.id))) { 2 } else { 0 };
                assert!((lo..=hi + over).contains(&d.level), "{}", i.id);
            }
        }
        for r in recipes() {
            assert!(item(r.id).is_some());
            assert!(r.level <= PROFESSION_CAP);
            for (i, n) in &r.inputs {
                assert!(*n > 0);
                assert!(vendor_price(i).is_some() || ["wood", "stone"].contains(i) || crate::caves::all_caves().iter().any(|c| c.resources.iter().any(|x| x == i)), "{i} comes from nowhere");
            }
        }
    }

    /// Every skill can be raised from nothing to the cap on its own recipes.
    #[test]
    fn no_skill_ever_gets_stuck() {
        for skill in CRAFTS {
            let mut have = 1;
            let mut made = 0;
            while have < PROFESSION_CAP {
                let best = recipes()
                    .iter()
                    .filter(|r| r.skill == skill && r.level <= have && item(r.id).unwrap().tier < 3)
                    .map(|r| lesson(r, have))
                    .max()
                    .unwrap_or(0);
                if best == 0 {
                    // A half lesson lands on every other piece.
                    have += 1;
                    made += 1;
                    let still = recipes().iter().any(|r| r.skill == skill && r.level <= have && have - r.level < 70);
                    assert!(still, "{skill} is stuck at {have}");
                    continue;
                }
                have += best;
                made += 1;
            }
            assert!((60..=300).contains(&made), "{skill}: {made} crafts to the cap");
        }
    }

    /// Nothing bought from the innkeeper can be crafted back into profit.
    #[test]
    fn no_recipe_prints_gold() {
        for r in recipes() {
            let bought: Option<u32> = r.inputs.iter().map(|(i, n)| staple_price(i).map(|p| p * *n as u32)).sum();
            if let Some(cost) = bought {
                assert!(sell_price(r.id).unwrap() * r.count as u32 <= cost, "{}", r.id);
            }
        }
    }

    #[test]
    fn suits_reward_two_four_and_six() {
        for s in sets() {
            let n = items().iter().filter(|i| i.set == Some(s.id)).count();
            assert_eq!(n, 11, "{}", s.id);
            let steps: Vec<i32> = [1, 2, 4, 6].iter().map(|n| set_step(s.level, *n)).map(|(a, b, c)| a + b + c).collect();
            assert!(steps.windows(2).all(|w| w[1] > w[0]), "{steps:?}");
        }
    }
}
