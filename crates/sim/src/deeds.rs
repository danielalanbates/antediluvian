// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Deeds: things worth having done, and the titles some of them earn.
//!
//! A deed watches one number on the character sheet, either something the
//! sheet already knows (level, quests, places found, skills) or a tally kept
//! by the hooks in `world.rs` and `crafts.rs` (kills, harvests, rares ...).
//! A sweep every two seconds files newly finished deeds, so no hook has to
//! know which deeds exist.

use crate::world::{Entity, SimEvent, Zone};
use antediluvia_protocol::{Act, CharacterSheet, EntityKind};
use std::collections::HashMap;
use std::sync::OnceLock;

/// What a deed counts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Count {
    Level,
    Quests,
    Places,
    /// Best of the named skill.
    Skill(&'static str),
    /// Skills at 150 or more.
    Trades,
    /// A `tally` entry.
    Tally(&'static str),
    /// Different rares of an act (or of all acts) that have fallen to you.
    Rares(Option<Act>),
    /// Worn pieces of one set.
    SetWorn(Act),
    /// Mounts owned.
    Mounts,
    /// Best standing with either lineage.
    Standing,
}

pub struct Deed {
    pub id: &'static str,
    pub name: &'static str,
    /// What to do, in one line.
    pub text: String,
    /// The page it sits on in the Deeds window.
    pub page: &'static str,
    pub count: Count,
    pub need: u32,
    pub points: u32,
    /// The title it grants.
    pub title: Option<&'static str>,
}

/// Pages of the Deeds window, in order.
pub const PAGES: [&str; 7] = ["Journey", "Battle", "Dungeons", "Rare hunts", "Crafts", "Gathering", "Fellowship"];

pub fn deeds() -> &'static [Deed] {
    static D: OnceLock<Vec<Deed>> = OnceLock::new();
    D.get_or_init(build)
}

pub fn deed(id: &str) -> Option<&'static Deed> {
    static M: OnceLock<HashMap<&'static str, usize>> = OnceLock::new();
    let m = M.get_or_init(|| deeds().iter().enumerate().map(|(i, d)| (d.id, i)).collect());
    m.get(id).map(|i| &deeds()[*i])
}

fn build() -> Vec<Deed> {
    let mut v: Vec<Deed> = Vec::new();
    let mut add = |id: String, name: &str, text: String, page: &'static str, count: Count, need: u32, points: u32, title: Option<&'static str>| {
        v.push(Deed { id: Box::leak(id.into_boxed_str()), name: Box::leak(name.to_string().into_boxed_str()), text, page, count, need, points, title });
    };
    use Count::*;
    // Journey
    for (n, name, title) in [
        (5, "First Steps East", None),
        (10, "No Longer a Stranger", None),
        (20, "Hardened by the Road", Some("the Wayfarer")),
        (30, "Known at Every Fire", None),
        (40, "Older Than the Cities", Some("the Venerable")),
        (50, "A Name the Giants Know", None),
        (60, "Full of Years", Some("the Patriarch's Heir")),
    ] {
        add(format!("level_{n}"), name, format!("Reach level {n}."), "Journey", Level, n, 5 + n / 4, title);
    }
    for (n, name, title) in [
        (1, "An Errand Done", None),
        (25, "Dependable", None),
        (100, "Everyone's Friend", Some("the Helpful")),
        (250, "Keeper of Promises", None),
        (500, "The Board Is Bare", Some("Oathkeeper")),
        (1000, "Nothing Left Undone", Some("the Tireless")),
    ] {
        add(format!("quests_{n}"), name, format!("Finish {n} quests."), "Journey", Quests, n, 5 + n / 25, title);
    }
    for (n, name, title) in [
        (5, "Curious", None),
        (25, "Off the Path", None),
        (75, "Mapmaker's Apprentice", Some("the Pathfinder")),
        (150, "Few Stones Unturned", None),
        (200, "The Whole Earth Before the Rain", Some("Who Walked With the World")),
    ] {
        add(format!("places_{n}"), name, format!("Discover {n} places."), "Journey", Places, n, 5 + n / 10, title);
    }
    for (n, name) in [(1, "Better Than Walking"), (3, "A Small Stable"), (8, "Master of the Paddock")] {
        add(format!("mounts_{n}"), name, format!("Own {n} mounts."), "Journey", Mounts, n, 5 + n * 2, (n == 8).then_some("Beast-Friend"));
    }
    for (n, name) in [(1, "Dust to Dust"), (25, "On First-Name Terms With the Shrine")] {
        add(format!("deaths_{n}"), name, format!("Fall in battle {n} times."), "Journey", Tally("deaths"), n, 5, None);
    }
    // Battle
    for (n, name, title) in [
        (10, "First Blood", None),
        (100, "Trouble Finds You", None),
        (1000, "Scourge of the Wilds", Some("the Slayer")),
        (5000, "A River of Trophies", None),
        (20000, "The Earth Was Filled With Violence", Some("the Relentless")),
    ] {
        add(format!("kills_{n}"), name, format!("Slay {n} foes."), "Battle", Tally("kills"), n, 5 + n / 400, title);
    }
    for (act, name, title) in [
        (Act::Eden, "Clearing the Garden Road", None),
        (Act::Hermon, "The Mountain Remembers", None),
        (Act::Nephilim, "Shorter Than They Look", Some("Giantsbane")),
        (Act::Enoch, "Riot in the First City", None),
        (Act::Flood, "Against the Tide", None),
    ] {
        let key: &'static str = Box::leak(format!("kills_{}", act.as_str()).into_boxed_str());
        add(format!("act_kills_{}", act.as_str()), name, format!("Slay 250 foes in {}.", place(act)), "Battle", Tally(key), 250, 10, title);
    }
    for (n, name, title) in [(1, "Bigger Than You", None), (10, "Dweller-Hunter", None), (50, "Terror of the Deep Places", Some("the Undaunted"))] {
        add(format!("bosses_{n}"), name, format!("Bring down {n} alphas or cave Dwellers."), "Battle", Tally("bosses"), n, 5 + n / 2, title);
    }
    for (n, name, title) in [(1, "Portent Answered", None), (10, "Reader of Omens", Some("Omen-Breaker")), (50, "The Sky Holds No Fear", None)] {
        add(format!("omens_{n}"), name, format!("Help bring down {n} Omens."), "Battle", Tally("omens"), n, 10 + n / 2, title);
    }
    for (n, name, title) in [(1, "Mark of the Rival", None), (25, "Blood Feud", None), (100, "Sevenfold", Some("the Avenger"))] {
        add(format!("honor_{n}"), name, format!("Defeat {n} rival players."), "Battle", Tally("honor_kills"), n, 5 + n / 5, title);
    }
    // Rare hunts
    for (act, name, title) in [
        (Act::Eden, "Beasts of the East Gate", None),
        (Act::Hermon, "Shadows on the Snow", None),
        (Act::Nephilim, "Bones Beneath the Dust", None),
        (Act::Enoch, "Vermin of the First City", None),
        (Act::Flood, "What the Water Hid", None),
    ] {
        add(format!("rares_{}", act.as_str()), name, format!("Bring down all eight named beasts of {}.", place(act)), "Rare hunts", Rares(Some(act)), 8, 20, title);
    }
    for (n, name, title) in [(1, "It Had a Name", None), (20, "Trophy Wall", Some("the Huntmaster")), (40, "The Last of Their Kind", Some("Nimrod's Rival"))] {
        add(format!("rares_all_{n}"), name, format!("Bring down {n} different named beasts."), "Rare hunts", Rares(None), n, 5 + n, title);
    }
    // Crafts and gathering
    let ranks = [(75, "Apprentice", 5), (150, "Journeyman", 10), (225, "Expert", 15), (300, "Master", 25)];
    let trades: [(&'static str, &str, &'static str, &'static str); 12] = [
        ("smithing", "Smith", "Crafts", "Heir of Tubal-Cain"),
        ("carving", "Carver", "Crafts", "the Staffwright"),
        ("leatherworking", "Leatherworker", "Crafts", "the Tanner"),
        ("tailoring", "Tailor", "Crafts", "Heir of Naamah"),
        ("jewelry", "Jeweller", "Crafts", "the Gemcutter"),
        ("alchemy", "Alchemist", "Crafts", "the Apothecary"),
        ("cooking", "Cook", "Crafts", "the Hearthkeeper"),
        ("mining", "Miner", "Gathering", "the Delver"),
        ("woodcutting", "Woodcutter", "Gathering", "the Feller"),
        ("herbalism", "Herbalist", "Gathering", "the Green-Fingered"),
        ("fishing", "Fisher", "Gathering", "the Patient"),
        ("skinning", "Skinner", "Gathering", "the Trapper"),
    ];
    for (skill, person, page, title) in trades {
        for (n, rank, pts) in ranks {
            let art = if rank == "Apprentice" || rank == "Expert" { "an" } else { "a" };
            let low = rank.to_lowercase();
            add(
                format!("{skill}_{n}"),
                &format!("{rank} {person}"),
                format!("Become {art} {low}: {n} {skill}."),
                page,
                Skill(skill),
                n,
                pts,
                (n == 300).then_some(title),
            );
        }
    }
    add("trades_3".into(), "Three Good Trades", "Raise three crafting or gathering skills to 150.".into(), "Crafts", Trades, 3, 15, None);
    add("trades_12".into(), "Jack of Every Trade", "Raise all twelve skills to 150.".into(), "Crafts", Trades, 12, 50, Some("the Many-Handed"));
    for (n, name) in [(1, "Made by Hand"), (100, "Busy Hands"), (1000, "A Workshop on Two Legs")] {
        add(format!("crafted_{n}"), name, format!("Make {n} things."), "Crafts", Tally("crafted"), n, 5 + n / 50, None);
    }
    for act in Act::ALL {
        let s = crate::crafts::sets().iter().find(|s| s.act == act).expect("a suit per act");
        add(format!("suit_{}", act.as_str()), s.name, format!("Wear six pieces of the {}.", s.name), "Crafts", SetWorn(act), 6, 20, None);
    }
    for (n, name) in [(10, "Something for the Pot"), (100, "Full Baskets"), (1000, "The Land Provides"), (5000, "Gleaner of the Whole Earth")] {
        add(format!("harvests_{n}"), name, format!("Work {n} veins, trees, plants or pools."), "Gathering", Tally("harvests"), n, 5 + n / 200, None);
    }
    // Fellowship
    for (n, name, title) in [(3000, "A Friend of the Line", None), (9000, "Honoured Kin", None), (21000, "Voice of the Lineage", Some("the Revered"))] {
        add(format!("standing_{n}"), name, format!("Earn {n} standing with a lineage."), "Fellowship", Standing, n, 5 + n / 1000, title);
    }
    for (n, name, title) in [(10, "Better Together", None), (250, "Sworn Company", Some("the Steadfast")), (2500, "One Heart, Many Hands", None)] {
        add(format!("shared_{n}"), name, format!("Share {n} kills with a party."), "Fellowship", Tally("shared_kills"), n, 5 + n / 100, title);
    }
    for (d, (first, title, often)) in crate::dungeons::DUNGEONS.iter().zip([
        ("The Fountain Runs Right", Some("Serpent-Bane"), "Groundskeeper"),
        ("A Promise Broken", Some("the Unsworn"), "Two Hundred and One"),
        ("Dug Deep Enough", Some("the Barrow-Wight"), "Regular Mourner"),
        ("The Last Shift", Some("Forgebreaker"), "Union Business"),
        ("Overdue", Some("the Well-Read"), "Library Card"),
    ]) {
        let key: &'static str = Box::leak(format!("hall_{}", d.id).into_boxed_str());
        add(format!("hall_{}", d.id), first, format!("Bring down all three bosses of {}.", d.name), "Dungeons", Tally(key), 1, 15, title);
        add(format!("hall_{}_10", d.id), often, format!("Clear {} ten times.", d.name), "Dungeons", Tally(key), 10, 25, None);
    }
    for (n, name, title) in [(1, "Mind the Circle", None), (15, "Every Last Door", None), (60, "Hall After Hall", None), (200, "They Know Your Step", Some("Hallwalker"))] {
        add(format!("hall_bosses_{n}"), name, format!("Bring down {n} dungeon bosses."), "Dungeons", Tally("hall_bosses"), n, 5 + n / 5, title);
    }
    for (n, name, title) in [(1, "Nobody Left Behind", None), (10, "Not a Scratch That Mattered", Some("the Unbroken"))] {
        add(format!("hall_unbroken_{n}"), name, format!("Clear {n} dungeons without anyone falling."), "Dungeons", Tally("halls_unbroken"), n, 15 + n, title);
    }
    for (n, name) in [(1, "Good Medicine"), (100, "The Table Is Set")] {
        add(format!("consumed_{n}"), name, format!("Eat or drink {n} crafted meals and draughts."), "Fellowship", Tally("consumed"), n, 5, None);
    }
    v
}

/// The act's name in a sentence.
pub fn place(act: Act) -> &'static str {
    match act {
        Act::Eden => "the lands of Eden",
        Act::Hermon => "Mount Hermon",
        Act::Nephilim => "the Nephilim wastes",
        Act::Enoch => "the City of Enoch",
        Act::Flood => "the drowning world",
    }
}

fn tally(s: &CharacterSheet, k: &str) -> u32 {
    s.tally.get(k).copied().unwrap_or(0)
}

/// How far along a deed is (not clamped to its goal).
pub fn progress(s: &CharacterSheet, d: &Deed) -> u32 {
    match d.count {
        Count::Level => s.level,
        Count::Quests => s.quests_done.len() as u32,
        Count::Places => s.discovered.len() as u32,
        Count::Skill(k) => s.professions.get(k).copied().unwrap_or(0),
        Count::Trades => s.professions.values().filter(|v| **v >= 150).count() as u32,
        Count::Tally(k) => tally(s, k),
        Count::Rares(act) => crate::crafts::rares()
            .iter()
            .filter(|r| act.is_none_or(|a| a == r.act) && s.tally.contains_key(&rare_key(&r.relic)))
            .count() as u32,
        Count::SetWorn(act) => {
            let k = crate::crafts::sets().iter().position(|x| x.act == act).unwrap_or(0);
            crate::crafts::worn_sets(s)[k] as u32
        }
        Count::Mounts => {
            let own = |v: &[String]| v.iter().filter(|i| i.starts_with("mount:") || *i == "dire_wolf_horn").count();
            (own(&s.inventory) + own(&s.bank) + own(&s.stable) + s.equipment.contains_key("mount") as usize) as u32
        }
        Count::Standing => s.reputation.values().copied().max().unwrap_or(0).max(0) as u32,
    }
}

/// The tally key that remembers a rare, by its relic.
pub fn rare_key(relic: &str) -> String {
    format!("rare:{relic}")
}

/// Points earned so far.
pub fn points(s: &CharacterSheet) -> u32 {
    s.deeds.iter().filter_map(|d| deed(d)).map(|d| d.points).sum()
}

/// Titles this character may wear.
pub fn titles(s: &CharacterSheet) -> Vec<&'static str> {
    s.deeds.iter().filter_map(|d| deed(d)?.title).collect()
}

/// Wear a title (empty: none).
pub fn set_title(s: &mut CharacterSheet, title: &str) -> Result<String, String> {
    if title.trim().is_empty() {
        s.title = None;
        return Ok("You go by your name alone.".into());
    }
    let t = titles(s).into_iter().find(|t| t.eq_ignore_ascii_case(title.trim())).ok_or("You have not earned that title.")?;
    s.title = Some(t.to_string());
    Ok(format!("You are now {} {t}.", s.name))
}

/// File newly finished deeds. Runs for each player every two seconds.
pub fn sweep(e: &mut Entity, events: &mut Vec<SimEvent>) {
    let (Some(o), Some(s)) = (e.owner, e.sheet.as_mut()) else { return };
    let mut done: Vec<&'static Deed> = Vec::new();
    for d in deeds() {
        if progress(s, d) >= d.need && !s.deeds.iter().any(|x| x == d.id) {
            done.push(d);
        }
    }
    // An old character arriving with years of history gets one line, not forty.
    let many = done.len() > 4;
    for d in &done {
        s.deeds.push(d.id.to_string());
        if !many {
            let title = d.title.map(|t| format!(" You may now be called \"{t}\".")).unwrap_or_default();
            events.push(SimEvent::Info { owner: o, text: format!("Deed done: {} (+{}).{title}", d.name, d.points) });
        }
    }
    if many {
        events.push(SimEvent::Info { owner: o, text: format!("{} deeds entered in your record.", done.len()) });
    }
    if !done.is_empty() {
        events.push(SimEvent::Vitals { owner: o }); // push the new sheet
    }
}

/// Hook in `step_zone`: a twentieth-of-a-second's share of the sweep.
pub fn tick(zone: &mut Zone, events: &mut Vec<SimEvent>) {
    const EVERY: u64 = 40;
    let slot = zone.tick % EVERY;
    for e in zone.entities.values_mut() {
        if e.kind == EntityKind::Player && e.id as u64 % EVERY == slot {
            sweep(e, events);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deeds_are_distinct_and_reachable() {
        let mut ids: Vec<_> = deeds().iter().map(|d| d.id).collect();
        ids.sort();
        let n = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), n);
        assert!(n >= 110, "{n} deeds");
        let mut titles: Vec<_> = deeds().iter().filter_map(|d| d.title).collect();
        titles.sort();
        let t = titles.len();
        titles.dedup();
        assert_eq!(titles.len(), t, "titles are unique");
        assert!(t >= 30, "{t} titles");
        for d in deeds() {
            assert!(PAGES.contains(&d.page) && d.need > 0 && d.points > 0);
            if d.count == Count::Places {
                assert!(d.need as usize <= crate::pois::all_pois().len());
            }
            if d.count == Count::Quests {
                assert!(d.need as usize <= crate::questgen::total_quests(), "{} quests exist", crate::questgen::total_quests());
            }
        }
    }
}
