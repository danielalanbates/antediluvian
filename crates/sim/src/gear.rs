// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Act gear pools (CP-08 + CL-15).
//!
//! Before this, the only gear came from a handful of quests and crafts, the
//! best weapon needed level 10, and no mob ever dropped anything wearable.
//! Each act now has a pool of 16 pieces (`assets/data/gear.json`): eight
//! kinds (blade, staff, chest, legs, head, wrist, back, neck) in two tiers -
//! tier 1 at the act's band low + 1 (Uncommon), tier 2 at band low + 7
//! (Rare). Names are authored; stats come from one budget per kind that
//! grows with the item's level, so a piece is always worth its level.
//!
//! Where they come from:
//! * any living foe: about 6% (mostly tier 1, sometimes tier 2);
//! * act alphas and cave Dwellers: a tier-2 piece, always;
//! * notice boards: every cave's Dweller bounty and some POI bounties;
//! * the story: each act's explore step and finale.
//!
//! Wearing one needs its level (`World::equip`).

use crate::world::ItemDef;
use antediluvia_protocol::Act;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The eight kinds, in pool order.
pub const KINDS: [&str; 8] = ["blade", "staff", "chest", "legs", "head", "wrist", "back", "neck"];

#[derive(serde::Deserialize)]
struct Row {
    id: String,
    act: String,
    kind: String,
    tier: u8,
    level: u32,
}

pub struct GearPiece {
    pub def: ItemDef,
    pub act: Act,
    pub kind: &'static str,
    /// 1 (Uncommon) or 2 (Rare).
    pub tier: u8,
}

/// Stats of a `kind` piece of `level` and `tier`: (slot, melee, spell, hp).
pub fn budget(kind: &str, level: u32, tier: u8) -> (&'static str, i32, i32, i32) {
    let l = level as f32;
    let m = match tier {
        0 | 1 => 1.0,
        2 => 1.15,
        3 => 1.3, // masterwork and relics (v0.13)
        _ => 1.45, // what dungeon bosses leave
    };
    let r = |x: f32| (x * m).round() as i32;
    match kind {
        "blade" => ("weapon", r(6.0 + 0.6 * l), 0, 0),
        "staff" => ("weapon", 0, r(6.0 + 0.6 * l), 0),
        "chest" => ("chest", 0, 0, r(15.0 + 2.5 * l)),
        "legs" => ("legs", 0, 0, r(10.0 + 2.0 * l)),
        "head" => ("head", 0, 0, r(8.0 + 1.5 * l)),
        "wrist" => ("wrist", r(1.0 + 0.15 * l), 0, r(4.0 + 0.8 * l)),
        "back" => ("back", 0, r(1.0 + 0.15 * l), r(4.0 + 0.8 * l)),
        "neck" => ("neck", r(1.0 + 0.1 * l), r(2.0 + 0.2 * l), 0),
        "finger" => ("finger", r(1.0 + 0.1 * l), r(1.0 + 0.1 * l), 0),
        "hands" => ("hands", r(0.5 + 0.1 * l), 0, r(3.0 + 0.6 * l)),
        "feet" => ("feet", 0, 0, r(5.0 + l)),
        _ => ("neck", 0, 0, 0),
    }
}

struct Pools {
    all: Vec<GearPiece>,
    by_id: HashMap<&'static str, usize>,
}

fn pools() -> &'static Pools {
    static P: OnceLock<Pools> = OnceLock::new();
    P.get_or_init(|| {
        let rows: Vec<Row> = serde_json::from_str(include_str!("../../../assets/data/gear.json")).expect("gear.json parses");
        let all: Vec<GearPiece> = rows
            .into_iter()
            .map(|r| {
                let act = Act::ALL.iter().copied().find(|a| a.as_str() == r.act).expect("gear.json: unknown act");
                let kind = KINDS.iter().copied().find(|k| *k == r.kind).expect("gear.json: unknown kind");
                let (slot, melee, spell, hp) = budget(kind, r.level, r.tier);
                let id: &'static str = Box::leak(r.id.into_boxed_str());
                GearPiece { def: ItemDef { id, slot, melee, spell, hp, level: r.level }, act, kind, tier: r.tier }
            })
            .collect();
        let by_id = all.iter().enumerate().map(|(i, g)| (g.def.id, i)).collect();
        Pools { all, by_id }
    })
}

/// Every pool piece.
pub fn pool() -> &'static [GearPiece] {
    &pools().all
}

pub fn piece(id: &str) -> Option<&'static GearPiece> {
    let p = pools();
    p.by_id.get(id).map(|i| &p.all[*i])
}

/// A pool piece of `act` and `tier`, chosen by `n` (any number; wraps).
pub fn pick(act: Act, tier: u8, n: usize) -> &'static str {
    let list: Vec<&GearPiece> = pool().iter().filter(|g| g.act == act && g.tier == tier).collect();
    list[n % list.len()].def.id
}

/// CP-08: what a kill drops besides its usual loot. `r1`, `r2` are rolls in
/// [0, 1). Alphas and Dwellers always give a tier-2 piece; any other living
/// foe gives a piece 6% of the time (one in seven of those tier 2).
/// Stationary quest objects never drop gear.
pub fn kill_drop(act: Act, tag: &str, living: bool, r1: f32, r2: f32) -> Option<&'static str> {
    let n = (r2.clamp(0.0, 0.999) * KINDS.len() as f32) as usize;
    if tag.ends_with("_alpha") || tag.ends_with("_dweller") {
        return Some(pick(act, 2, n));
    }
    if !living || r1 >= DROP_CHANCE {
        return None;
    }
    Some(pick(act, if r1 < DROP_CHANCE / 7.0 { 2 } else { 1 }, n))
}

/// Chance that an ordinary living foe drops a pool piece.
pub const DROP_CHANCE: f32 = 0.06;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::item_def;

    #[test]
    fn every_act_has_a_full_priced_pool_inside_its_band() {
        assert_eq!(pool().len(), 80);
        for act in Act::ALL {
            let (lo, hi) = crate::mobs::act_band(act);
            for tier in [1u8, 2] {
                let here: Vec<_> = pool().iter().filter(|g| g.act == act && g.tier == tier).collect();
                assert_eq!(here.len(), 8, "{act:?} tier {tier}");
                for k in KINDS {
                    assert!(here.iter().any(|g| g.kind == k), "{act:?} tier {tier} lacks a {k}");
                }
                for g in here {
                    assert!((lo..=hi).contains(&g.def.level), "{}: level {}", g.def.id, g.def.level);
                    assert!(item_def(g.def.id).is_some(), "{} does not resolve", g.def.id);
                    assert!(crate::economy::vendor_price(g.def.id).is_some(), "{} has no price", g.def.id);
                    let r = crate::durability::rarity_of(g.def.id);
                    let want = if tier == 1 { antediluvia_protocol::Rarity::Uncommon } else { antediluvia_protocol::Rarity::Rare };
                    assert_eq!(r, want, "{}", g.def.id);
                    assert!(!g.def.id.contains(char::is_uppercase) && !g.def.id.contains(' '));
                }
            }
        }
        // Ids never collide with the hand-made items.
        for g in pool() {
            assert!(crate::world::ITEMS.iter().all(|i| i.id != g.def.id), "{}", g.def.id);
        }
    }

    #[test]
    fn budgets_grow_with_level_and_tier() {
        for k in KINDS {
            let total = |l: u32, t: u8| {
                let (_, m, s, h) = budget(k, l, t);
                m + s + h
            };
            for l in 1..60 {
                assert!(total(l + 1, 1) >= total(l, 1), "{k} shrinks at {l}");
                assert!(total(l, 2) >= total(l, 1), "{k} tier 2 below tier 1 at {l}");
            }
            assert!(total(56, 2) > total(2, 1) * 3, "{k}: late gear must matter");
        }
        // Each act's blades beat the previous act's of the same tier.
        let blade = |act: Act, tier: u8| pool().iter().find(|g| g.act == act && g.kind == "blade" && g.tier == tier).unwrap().def.melee;
        for w in Act::ALL.windows(2) {
            for t in [1, 2] {
                assert!(blade(w[1], t) > blade(w[0], t), "{:?} -> {:?} tier {t}", w[0], w[1]);
            }
        }
    }

    #[test]
    fn drops_are_rare_from_the_rank_and_file_and_certain_from_bosses() {
        let mut got = 0;
        let mut t2 = 0;
        let n = 10_000;
        for i in 0..n {
            let r1 = (i as f32 + 0.5) / n as f32;
            if let Some(id) = kill_drop(Act::Hermon, "watcher", true, r1, 0.3) {
                got += 1;
                assert_eq!(piece(id).unwrap().act, Act::Hermon);
                t2 += (piece(id).unwrap().tier == 2) as u32;
            }
            assert!(kill_drop(Act::Hermon, "oathstone", false, r1, 0.3).is_none(), "objects drop no gear");
        }
        assert_eq!(got, 600, "6%");
        assert!((70..=100).contains(&t2), "about one in seven is tier 2 ({t2})");
        for tag in ["giant_alpha", "blood_iron_dweller"] {
            let id = kill_drop(Act::Nephilim, tag, true, 0.99, 0.5).expect("bosses always drop");
            assert_eq!(piece(id).unwrap().tier, 2);
        }
    }
}
