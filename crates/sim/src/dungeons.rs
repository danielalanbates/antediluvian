// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Dungeons: private halls for a party of up to five, three bosses each.
//!
//! A hall is a pocket of its act's zone, far outside the map, one pocket
//! ("slot") per party. Everything else therefore works inside unchanged:
//! party credit, loot rolls, threat, quests, snapshots. What this file adds
//! is the shape of the halls (walls, doors, a way around corners), who
//! stands in them, and what the bosses do.
//!
//! * A hall belongs to whoever is in it. Enter while a party mate is inside
//!   and you join them; come back within ten minutes and it is as you left
//!   it, bosses down and all. A finished hall opens fresh next time.
//! * Foes grow with the number of people inside (one to five), so a lone
//!   traveller and a full party both get a fight.
//! * A boss that has nobody left to fight, or is pulled out of its room,
//!   goes home and mends. The fallen wake at the threshold.
//! * Everything heavy a boss does is drawn on the floor first. Its damage
//!   is a share of the victim's own health, never all of it.

use crate::world::{Entity, Rng, SimEvent, World, Zone, TICK_HZ};
use antediluvia_protocol::{Act, EntityId, EntityKind};
use glam::Vec2;
use std::collections::HashMap;

/// Halls open at once in one act.
pub const SLOTS: usize = 64;
/// Everything east of this is a hall, not the map.
const FAR: f32 = 10_000.0;
const FIRST: f32 = 20_000.0;
const STEP: f32 = 8_000.0;
/// Most people in one hall.
pub const PARTY: usize = 5;
/// How close to the door you have to stand.
pub const DOOR_RANGE: f32 = 160.0;
/// An empty hall is kept this long.
pub const KEEP_SECS: u32 = 600;
/// Within this of the threshold, F leads out.
pub const EXIT_RANGE: f32 = 90.0;

/// Which slot a position belongs to (`None` on the map).
pub fn slot_of(p: Vec2) -> Option<usize> {
    slot_of_x(p.x)
}

pub fn slot_of_x(x: f32) -> Option<usize> {
    if x < FAR {
        return None;
    }
    Some((((x - FIRST) / STEP).round().max(0.0) as usize).min(SLOTS - 1))
}

fn centre(slot: usize) -> Vec2 {
    Vec2::new(FIRST + slot as f32 * STEP, 0.0)
}

/// Position as the client sees it: inside a hall, relative to its middle.
pub fn local(p: Vec2) -> Vec2 {
    slot_of(p).map_or(p, |s| p - centre(s))
}

// ─── The five halls ──────────────────────────────────────────────────────────

/// A stretch of floor: (centre x, centre y, width, depth) and the bosses that
/// must be down (as bits) before its door opens.
#[derive(Clone, Copy, Debug)]
pub struct Floor {
    pub at: Vec2,
    pub half: Vec2,
    pub gate: u8,
}

const fn fl(x: f32, y: f32, w: f32, d: f32) -> Floor {
    Floor { at: Vec2::new(x, y), half: Vec2::new(w * 0.5, d * 0.5), gate: 0 }
}
const fn door(x: f32, y: f32, w: f32, d: f32, gate: u8) -> Floor {
    Floor { at: Vec2::new(x, y), half: Vec2::new(w * 0.5, d * 0.5), gate }
}

impl Floor {
    pub fn has(&self, p: Vec2) -> bool {
        (p.x - self.at.x).abs() <= self.half.x && (p.y - self.at.y).abs() <= self.half.y
    }
    fn clamp(&self, p: Vec2) -> Vec2 {
        p.clamp(self.at - self.half, self.at + self.half)
    }
    fn meets(&self, o: &Floor) -> Option<Vec2> {
        let lo = (self.at - self.half).max(o.at - o.half);
        let hi = (self.at + self.half).min(o.at + o.half);
        (hi.x - lo.x > 1.0 && hi.y - lo.y > 1.0).then(|| (lo + hi) * 0.5)
    }
}

/// What a boss can do. Damage is a percentage of the victim's health.
#[derive(Clone, Copy, Debug)]
pub enum Move {
    /// A blow around the boss itself.
    Slam { r: f32, pct: u32, every: f32, warn: f32 },
    /// Circles under up to `n` people.
    Mark { n: usize, r: f32, pct: u32, every: f32, warn: f32 },
    /// Circles anywhere in the room.
    Rain { n: usize, r: f32, pct: u32, every: f32, warn: f32 },
    /// A patch that keeps burning under someone.
    Pool { r: f32, pct: u32, every: f32, lasts: f32 },
    /// Only the one bright circle is safe.
    Shelter { r: f32, pct: u32, every: f32, warn: f32 },
    /// The boss mends unless it is stunned while it does.
    Mend { pct: u32, every: f32, warn: f32 },
    /// Help arrives at these health percentages.
    Call { at: &'static [u32], tag: &'static str, n: usize },
    /// Below this health it hits half again as hard.
    Frenzy { below: u32 },
}

pub struct Boss {
    pub tag: &'static str,
    pub name: &'static str,
    pub room: usize,
    pub moves: &'static [Move],
    /// Spoken as the fight begins.
    pub cry: &'static str,
    pub relics: [&'static str; 2],
}

pub struct Dungeon {
    pub id: &'static str,
    pub name: &'static str,
    pub act: Act,
    pub levels: (u32, u32),
    /// The door out on the map.
    pub at: Vec2,
    /// Read as you go in.
    pub intro: &'static str,
    /// The first floor is where you arrive.
    pub floors: &'static [Floor],
    /// (where, who) in a loose ring.
    pub packs: &'static [(f32, f32, &'static [&'static str])],
    pub bosses: [Boss; 3],
}

use Move::*;

pub static DUNGEONS: [Dungeon; 5] = [
    Dungeon {
        id: "cloister",
        name: "The Serpent's Cloister",
        act: Act::Eden,
        levels: (10, 14),
        at: Vec2::new(-1250.0, -1650.0),
        intro: "Someone has been keeping the old garden's walks swept. The fountain in the middle runs the wrong way.",
        floors: &[
            fl(0.0, 900.0, 320.0, 260.0),
            fl(0.0, 690.0, 110.0, 220.0),
            fl(0.0, 520.0, 900.0, 140.0),
            fl(-380.0, 170.0, 140.0, 840.0),
            fl(380.0, 170.0, 140.0, 840.0),
            fl(0.0, -180.0, 900.0, 140.0),
            fl(-540.0, 170.0, 240.0, 100.0),
            fl(-840.0, 170.0, 400.0, 440.0),
            fl(540.0, 170.0, 240.0, 100.0),
            fl(840.0, 170.0, 400.0, 440.0),
            door(0.0, -340.0, 120.0, 240.0, 0b011),
            fl(0.0, -700.0, 640.0, 540.0),
        ],
        packs: &[
            (0.0, 520.0, &["azazel_cultist", "serpent", "serpent"]),
            (-380.0, 380.0, &["serpent", "serpent", "serpent"]),
            (380.0, 380.0, &["azazel_cultist", "azazel_cultist", "ember_wisp"]),
            (-380.0, -60.0, &["azazel_cultist", "ember_wisp", "ember_wisp"]),
            (380.0, -60.0, &["serpent", "azazel_cultist", "serpent"]),
            (0.0, -180.0, &["elemental", "azazel_cultist", "serpent"]),
        ],
        bosses: [
            Boss {
                tag: "hall_shemvet",
                name: "Shemvet, Keeper of the Skins",
                room: 7,
                moves: &[Mark { n: 2, r: 70.0, pct: 24, every: 9.0, warn: 2.2 }, Call { at: &[60, 25], tag: "serpent", n: 2 }],
                cry: "\"You are still wearing yours. Let me help you with that.\"",
                relics: ["shemvets_flensing_hook", "cloak_of_many_skins"],
            },
            Boss {
                tag: "hall_choir",
                name: "The Coiled Choir",
                room: 9,
                moves: &[Pool { r: 80.0, pct: 7, every: 7.0, lasts: 9.0 }, Slam { r: 130.0, pct: 30, every: 13.0, warn: 2.0 }],
                cry: "A hundred small voices begin the same word and do not finish it.",
                relics: ["choir_scale_leggings", "band_of_the_hundredth_voice"],
            },
            Boss {
                tag: "hall_nachal",
                name: "Nachal-Ur, the First Whisper",
                room: 11,
                moves: &[
                    Slam { r: 150.0, pct: 32, every: 11.0, warn: 2.2 },
                    Shelter { r: 95.0, pct: 55, every: 26.0, warn: 4.5 },
                    Call { at: &[50], tag: "ember_wisp", n: 3 },
                    Frenzy { below: 25 },
                ],
                cry: "\"Did He truly say you could not come in here?\"",
                relics: ["whisperwood_crook", "crown_of_the_first_whisper"],
            },
        ],
    },
    Dungeon {
        id: "vaults",
        name: "The Oath Vaults",
        act: Act::Hermon,
        levels: (22, 26),
        at: Vec2::new(-1150.0, 1750.0),
        intro: "Two hundred swore on the summit. What they swore on is kept down here.",
        floors: &[
            fl(0.0, 1040.0, 340.0, 260.0),
            fl(0.0, 810.0, 110.0, 260.0),
            fl(0.0, 540.0, 660.0, 340.0),
            fl(-440.0, 540.0, 280.0, 100.0),
            fl(-770.0, 540.0, 420.0, 440.0),
            fl(0.0, 260.0, 110.0, 260.0),
            fl(0.0, 10.0, 1000.0, 280.0),
            fl(610.0, 10.0, 260.0, 100.0),
            fl(940.0, 10.0, 440.0, 460.0),
            door(0.0, -240.0, 120.0, 260.0, 0b011),
            fl(0.0, -640.0, 700.0, 580.0),
        ],
        packs: &[
            (0.0, 760.0, &["cultist", "cultist"]),
            (150.0, 560.0, &["watcher", "cultist", "cultist"]),
            (-150.0, 520.0, &["watcher", "chasm_fiend"]),
            (-330.0, 10.0, &["chasm_fiend", "chasm_fiend", "chasm_fiend"]),
            (0.0, 10.0, &["watcher", "watcher"]),
            (330.0, 10.0, &["cultist", "watcher", "cultist"]),
        ],
        bosses: [
            Boss {
                tag: "hall_baraq",
                name: "Baraq the Chainwarden",
                room: 4,
                moves: &[Slam { r: 140.0, pct: 32, every: 10.0, warn: 2.0 }, Mark { n: 1, r: 80.0, pct: 28, every: 8.0, warn: 2.0 }],
                cry: "\"Every link I forge is somebody's word. Give me yours.\"",
                relics: ["chainwardens_grips", "baraqs_broken_link"],
            },
            Boss {
                tag: "hall_vaultstone",
                name: "The Vault That Walks",
                room: 8,
                moves: &[Rain { n: 5, r: 75.0, pct: 26, every: 8.0, warn: 2.4 }, Mend { pct: 12, every: 24.0, warn: 4.0 }],
                cry: "The far wall stands up.",
                relics: ["vaultstone_cuirass", "keystone_pendant"],
            },
            Boss {
                tag: "hall_shadow",
                name: "The Shadow of Shemyaza",
                room: 10,
                moves: &[
                    Mark { n: 3, r: 75.0, pct: 26, every: 9.0, warn: 2.2 },
                    Shelter { r: 100.0, pct: 60, every: 28.0, warn: 4.5 },
                    Call { at: &[66, 33], tag: "cultist", n: 3 },
                    Frenzy { below: 20 },
                ],
                cry: "\"I said I feared I alone would pay for this. I was right to fear.\"",
                relics: ["oathbreakers_edge", "mantle_of_two_hundred"],
            },
        ],
    },
    Dungeon {
        id: "barrow",
        name: "Barrow of the First Giants",
        act: Act::Nephilim,
        levels: (34, 38),
        at: Vec2::new(1650.0, -1150.0),
        intro: "The doorway is thirty feet tall and was made to keep something in.",
        floors: &[
            fl(-900.0, 760.0, 320.0, 320.0),
            fl(-620.0, 760.0, 300.0, 110.0),
            fl(-270.0, 760.0, 440.0, 400.0),
            fl(90.0, 760.0, 320.0, 110.0),
            fl(480.0, 760.0, 500.0, 480.0),
            door(480.0, 390.0, 120.0, 300.0, 0b001),
            fl(480.0, 60.0, 540.0, 400.0),
            fl(60.0, 60.0, 340.0, 110.0),
            fl(-370.0, 60.0, 560.0, 500.0),
            door(-370.0, -330.0, 120.0, 320.0, 0b010),
            fl(-370.0, -580.0, 420.0, 260.0),
            fl(-40.0, -580.0, 280.0, 120.0),
            fl(420.0, -620.0, 700.0, 620.0),
        ],
        packs: &[
            (-330.0, 700.0, &["blood_drinker", "blood_drinker", "blood_drinker"]),
            (-190.0, 860.0, &["giant", "blood_drinker"]),
            (380.0, 60.0, &["giant", "giant"]),
            (600.0, 60.0, &["blood_drinker", "blood_drinker", "azazel_cultist"]),
            (-370.0, -580.0, &["giant", "blood_drinker", "giant"]),
        ],
        bosses: [
            Boss {
                tag: "hall_gibbor",
                name: "Gibbor the Unburied",
                room: 4,
                moves: &[Slam { r: 160.0, pct: 34, every: 9.0, warn: 2.2 }, Pool { r: 85.0, pct: 7, every: 9.0, lasts: 10.0 }],
                cry: "\"They dug it too short.\"",
                relics: ["gibbors_grave_boots", "shroudpin_of_the_unburied"],
            },
            Boss {
                tag: "hall_matron",
                name: "The Marrow Matron",
                room: 8,
                moves: &[
                    Mend { pct: 14, every: 20.0, warn: 4.0 },
                    Mark { n: 2, r: 75.0, pct: 27, every: 8.0, warn: 2.1 },
                    Call { at: &[70, 40], tag: "blood_drinker", n: 2 },
                ],
                cry: "\"Sit. Eat. You are nothing but bones, and I can use those.\"",
                relics: ["matrons_marrow_ladle", "apron_of_cured_hide"],
            },
            Boss {
                tag: "hall_ognasur",
                name: "Og-Nasur, First of the Slain",
                room: 12,
                moves: &[
                    Slam { r: 190.0, pct: 36, every: 10.0, warn: 2.4 },
                    Rain { n: 6, r: 80.0, pct: 27, every: 13.0, warn: 2.4 },
                    Shelter { r: 105.0, pct: 60, every: 30.0, warn: 4.5 },
                    Frenzy { below: 30 },
                ],
                cry: "\"My father was a star. What was yours?\"",
                relics: ["star_begotten_axe", "helm_of_the_first_slain"],
            },
        ],
    },
    Dungeon {
        id: "underforge",
        name: "The Underforge",
        act: Act::Enoch,
        levels: (46, 50),
        at: Vec2::new(-1500.0, 1300.0),
        intro: "The city above never asks where its blades come from. The heat is an answer.",
        floors: &[
            fl(0.0, 1060.0, 320.0, 260.0),
            fl(0.0, 850.0, 110.0, 200.0),
            fl(0.0, 700.0, 1100.0, 150.0),
            fl(-480.0, 190.0, 150.0, 1150.0),
            fl(480.0, 190.0, 150.0, 1150.0),
            fl(0.0, 230.0, 900.0, 110.0),
            fl(-480.0, -580.0, 480.0, 460.0),
            fl(480.0, -580.0, 480.0, 460.0),
            door(0.0, -580.0, 520.0, 120.0, 0b011),
            fl(0.0, -780.0, 130.0, 420.0),
            fl(0.0, -1240.0, 740.0, 580.0),
        ],
        packs: &[
            (-250.0, 700.0, &["blood_smith", "blood_smith", "enchanter_smith"]),
            (250.0, 700.0, &["shade", "shade", "sorcerer"]),
            (-480.0, 420.0, &["blood_smith", "sorcerer", "blood_smith"]),
            (480.0, 420.0, &["enchanter_smith", "enchanter_smith", "shade"]),
            (0.0, 230.0, &["citadel_guard", "citadel_guard", "sorcerer"]),
            (-480.0, -120.0, &["shade", "shade", "shade"]),
            (480.0, -120.0, &["citadel_guard", "blood_smith", "sorcerer"]),
        ],
        bosses: [
            Boss {
                tag: "hall_irad",
                name: "Overseer Irad",
                room: 6,
                moves: &[Mark { n: 2, r: 80.0, pct: 28, every: 8.0, warn: 2.0 }, Call { at: &[75, 50, 25], tag: "blood_smith", n: 2 }],
                cry: "\"Break's over.\"",
                relics: ["overseers_tally_ring", "irads_iron_gauntlets"],
            },
            Boss {
                tag: "hall_bellows",
                name: "The Bellows-Beast",
                room: 7,
                moves: &[
                    Pool { r: 90.0, pct: 8, every: 6.0, lasts: 10.0 },
                    Rain { n: 5, r: 75.0, pct: 26, every: 11.0, warn: 2.2 },
                    Frenzy { below: 20 },
                ],
                cry: "It breathes in, and every torch in the room leans toward it.",
                relics: ["bellowhide_treads", "breath_of_the_furnace"],
            },
            Boss {
                tag: "hall_masterwork",
                name: "Tubal's Masterwork",
                room: 10,
                moves: &[
                    Slam { r: 170.0, pct: 36, every: 9.0, warn: 2.0 },
                    Mend { pct: 10, every: 27.0, warn: 4.0 },
                    Shelter { r: 100.0, pct: 62, every: 31.0, warn: 4.5 },
                    Call { at: &[50], tag: "shade", n: 4 },
                    Frenzy { below: 25 },
                ],
                cry: "\"I am the last thing he made. Nothing after me was necessary.\"",
                relics: ["the_necessary_blade", "masterwork_heartplate"],
            },
        ],
    },
    Dungeon {
        id: "archive",
        name: "The Drowned Archive",
        act: Act::Flood,
        levels: (58, 60),
        at: Vec2::new(-1350.0, -1150.0),
        intro: "Every name before the rain is written here. The ink has started to run.",
        floors: &[
            fl(-1050.0, 800.0, 320.0, 300.0),
            fl(-232.0, 800.0, 1435.0, 170.0),
            fl(400.0, 250.0, 170.0, 1260.0),
            fl(400.0, -560.0, 520.0, 460.0),
            door(-200.0, -560.0, 760.0, 150.0, 0b001),
            fl(-900.0, -560.0, 700.0, 500.0),
            door(-900.0, -150.0, 130.0, 360.0, 0b010),
            fl(-600.0, 90.0, 800.0, 150.0),
            fl(0.0, 150.0, 460.0, 640.0),
        ],
        packs: &[
            (-650.0, 800.0, &["nephilim_raider", "nephilim_raider"]),
            (-250.0, 800.0, &["drowned_beast", "drowned_beast", "drowned_beast"]),
            (150.0, 800.0, &["nephilim_raider", "leviathan"]),
            (400.0, 450.0, &["drowned_beast", "leviathan", "drowned_beast"]),
            (400.0, 80.0, &["nephilim_raider", "nephilim_raider", "nephilim_raider"]),
            (-200.0, -560.0, &["leviathan", "leviathan"]),
            (-700.0, 90.0, &["drowned_beast", "nephilim_raider", "drowned_beast"]),
        ],
        bosses: [
            Boss {
                tag: "hall_methuel",
                name: "Archivist Methuel",
                room: 3,
                moves: &[
                    Mark { n: 3, r: 75.0, pct: 28, every: 8.0, warn: 2.0 },
                    Mend { pct: 10, every: 22.0, warn: 4.0 },
                    Call { at: &[50], tag: "drowned_beast", n: 3 },
                ],
                cry: "\"Quiet. Someone is still reading.\"",
                relics: ["archivists_long_sleeves", "methuels_last_index"],
            },
            Boss {
                tag: "hall_inktide",
                name: "The Ink-Black Tide",
                room: 5,
                moves: &[Pool { r: 100.0, pct: 8, every: 5.5, lasts: 12.0 }, Rain { n: 6, r: 80.0, pct: 27, every: 10.0, warn: 2.2 }],
                cry: "The names on the walls come loose and swim.",
                relics: ["inktide_greaves", "a_name_written_twice"],
            },
            Boss {
                tag: "hall_rahav",
                name: "Rahav, Who Swallowed the Library",
                room: 8,
                moves: &[
                    Slam { r: 180.0, pct: 36, every: 10.0, warn: 2.2 },
                    Shelter { r: 100.0, pct: 65, every: 25.0, warn: 4.2 },
                    Mark { n: 3, r: 75.0, pct: 28, every: 12.0, warn: 2.0 },
                    Call { at: &[66, 33], tag: "drowned_beast", n: 3 },
                    Frenzy { below: 25 },
                ],
                cry: "\"I have read how you end.\"",
                relics: ["rahavs_swallowed_verse", "robe_of_running_ink"],
            },
        ],
    },
];

pub fn dungeon(id: &str) -> Option<&'static Dungeon> {
    DUNGEONS.iter().find(|d| d.id == id)
}

pub fn boss(tag: &str) -> Option<&'static Boss> {
    DUNGEONS.iter().flat_map(|d| d.bosses.iter()).find(|b| b.tag == tag)
}

/// The dungeon door within reach of a spot on the map.
pub fn door_near(act: Act, p: Vec2) -> Option<&'static Dungeon> {
    DUNGEONS.iter().find(|d| d.act == act && d.at.distance(p) <= DOOR_RANGE)
}

impl Dungeon {
    fn open<'a>(&'a self, down: u8) -> impl Iterator<Item = &'a Floor> + 'a {
        self.floors.iter().filter(move |f| f.gate & !down == 0)
    }

    /// Can someone stand here (local position)?
    pub fn stands(&self, down: u8, p: Vec2) -> bool {
        self.open(down).any(|f| f.has(p))
    }

    /// Where a step from `from` to `to` really ends: along the walls, never
    /// through them. The game client predicts with this too.
    pub fn walk(&self, down: u8, from: Vec2, to: Vec2) -> Vec2 {
        if self.stands(down, to) {
            return to;
        }
        if !self.stands(down, from) {
            return self.nearest(down, to);
        }
        for p in [Vec2::new(to.x, from.y), Vec2::new(from.x, to.y)] {
            if self.stands(down, p) {
                return p;
            }
        }
        from
    }

    /// The closest standing place.
    fn nearest(&self, down: u8, p: Vec2) -> Vec2 {
        self.open(down)
            .map(|f| f.clamp(p))
            .min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
            .unwrap_or(p)
    }

    /// Nothing but floor between the two.
    pub fn sees(&self, down: u8, a: Vec2, b: Vec2) -> bool {
        let n = (a.distance(b) / 22.0).ceil().max(1.0) as u32;
        (0..=n).all(|k| self.stands(down, a.lerp(b, k as f32 / n as f32)))
    }

    /// Where to head from `a` to end up at `b`, around corners.
    fn toward(&self, down: u8, a: Vec2, b: Vec2) -> Vec2 {
        if self.sees(down, a, b) {
            return b;
        }
        let fs: Vec<&Floor> = self.open(down).collect();
        let Some(goal) = fs.iter().position(|f| f.has(b)) else { return b };
        // Breadth first from the goal, so each floor knows its way out.
        let mut next = vec![usize::MAX; fs.len()];
        next[goal] = goal;
        let mut q = std::collections::VecDeque::from([goal]);
        while let Some(i) = q.pop_front() {
            for (j, f) in fs.iter().enumerate() {
                if next[j] == usize::MAX && f.meets(fs[i]).is_some() {
                    next[j] = i;
                    q.push_back(j);
                }
            }
        }
        let Some(mut here) = fs.iter().position(|f| f.has(a)) else { return b };
        // Walk to the furthest crossing that can be seen from here.
        let mut best = b;
        let mut first = true;
        while next[here] != usize::MAX && next[here] != here {
            let n = next[here];
            let Some(c) = fs[here].meets(fs[n]) else { break };
            if first || self.sees(down, a, c) {
                best = c;
                first = false;
            } else {
                break;
            }
            here = n;
        }
        best
    }

    /// Where people arrive.
    pub fn threshold(&self) -> Vec2 {
        self.floors[0].at
    }
}

// ─── An open hall ────────────────────────────────────────────────────────────

/// What a circle on the floor means (wire value).
pub const RING_HARM: u8 = 0;
pub const RING_SAFE: u8 = 1;
pub const RING_BURN: u8 = 2;

struct Ring {
    at: Vec2,
    r: f32,
    left: f32,
    pct: u32,
    kind: u8,
    src: EntityId,
    room: usize,
}

#[derive(Default)]
struct Fight {
    id: EntityId,
    on: bool,
    /// Seconds until each move.
    wait: Vec<f32>,
    /// `Call`s already made.
    called: usize,
    frenzied: bool,
    /// Seconds left of a `Mend`, and how much of its health it gives.
    mend: Option<(f32, u32)>,
    adds: Vec<EntityId>,
}

pub struct Live {
    pub def: &'static Dungeon,
    pub slot: usize,
    /// Bosses down, as bits.
    pub down: u8,
    /// Everyone who has been in.
    pub members: Vec<String>,
    /// Someone fell in here.
    pub blood: bool,
    empty: u32,
    crowd: usize,
    /// Health of each foe before the crowd is counted.
    base: HashMap<EntityId, i32>,
    fights: [Fight; 3],
    rings: Vec<Ring>,
}

/// The state of a hall as its visitors are told.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Visit {
    pub id: &'static str,
    pub down: u8,
}

pub fn instance_msg(v: Option<Visit>) -> antediluvia_protocol::ServerMsg {
    antediluvia_protocol::ServerMsg::Instance { dungeon: v.map(|v| v.id.into()), bosses: v.map_or(0, |v| v.down) }
}

fn live(halls: &[Live], p: Vec2) -> Option<&Live> {
    let s = slot_of(p)?;
    halls.iter().find(|h| h.slot == s)
}

impl Live {
    /// Keep a body inside the walls.
    pub(crate) fn hold(&self, from: Vec2, to: Vec2) -> Vec2 {
        let c = centre(self.slot);
        self.def.walk(self.down, from - c, to - c) + c
    }
    pub(crate) fn sees(&self, a: Vec2, b: Vec2) -> bool {
        let c = centre(self.slot);
        self.def.sees(self.down, a - c, b - c)
    }
    pub(crate) fn toward(&self, a: Vec2, b: Vec2) -> Vec2 {
        let c = centre(self.slot);
        self.def.toward(self.down, a - c, b - c) + c
    }
    /// A hall coordinate as a place in the zone, moved onto the floor.
    pub(crate) fn at(&self, p: Vec2) -> Vec2 {
        centre(self.slot) + if self.def.stands(self.down, p) { p } else { self.def.nearest(self.down, p) }
    }
    pub(crate) fn threshold(&self) -> Vec2 {
        centre(self.slot) + self.def.threshold()
    }
    /// A boss pulled out of its room, or a foe very far from its post.
    pub(crate) fn strayed(&self, e: &Entity) -> bool {
        match e.tag.as_deref().and_then(boss) {
            Some(b) => {
                let f = self.def.floors[b.room];
                let p = e.pos - centre(self.slot);
                (p.x - f.at.x).abs() > f.half.x + 60.0 || (p.y - f.at.y).abs() > f.half.y + 60.0
            }
            None => e.pos.distance(e.origin) > 1600.0,
        }
    }
}

pub(crate) fn hall_at(halls: &[Live], p: Vec2) -> Option<&Live> {
    live(halls, p)
}

fn foe(id: EntityId, at: Vec2, tag: &str, d: &Dungeon, last: bool) -> Entity {
    let (lo, hi) = d.levels;
    let level = if last { hi } else { lo + (id as u32 % (hi - lo).max(1)) };
    let l = level as i32;
    let mut e = crate::world::st_make_enemy(id, at, tag, d.act);
    e.tag = Some(tag.into());
    e.level = level;
    e.max_health = ((30 + l * 8) as f32 * 1.7) as i32;
    e.damage = ((4 + l) as f32 * 1.1).round() as i32;
    e.xp_value = (10 + level * 3) * 2;
    e.aggro_range = 190.0;
    e.patrol_radius = 26.0;
    e.health = e.max_health;
    e
}

fn make_boss(id: EntityId, at: Vec2, b: &'static Boss, d: &Dungeon, k: usize) -> Entity {
    let level = (d.levels.0 + 2 + k as u32).min(d.levels.1);
    let l = level as i32;
    let mut e = foe(id, at, b.tag, d, true);
    e.name = Some(b.name.into());
    e.level = level;
    e.max_health = (30 + l * 8) * [10, 11, 14][k];
    e.health = e.max_health;
    e.damage = ((4 + l) as f32 * [1.5, 1.6, 1.8][k]).round() as i32;
    e.xp_value = (10 + level * 3) * [8, 9, 14][k];
    e.aggro_range = 230.0;
    e.patrol_radius = 0.0;
    e
}

/// Foes for a crowd of `n`: one to five.
fn grown(base: i32, n: usize) -> i32 {
    (base as f32 * (1.0 + 0.7 * (n.clamp(1, PARTY) - 1) as f32)).round() as i32
}

fn open_hall(zone: &mut Zone, def: &'static Dungeon, next_id: &mut EntityId) -> Option<usize> {
    let slot = (0..SLOTS).find(|s| zone.halls.iter().all(|h| h.slot != *s))?;
    let c = centre(slot);
    let mut fresh = || {
        let id = *next_id;
        *next_id += 1;
        id
    };
    let mut base = HashMap::new();
    for (x, y, who) in def.packs {
        for (k, tag) in who.iter().enumerate() {
            let a = std::f32::consts::TAU * k as f32 / who.len() as f32 + x * 0.01;
            let at = Vec2::new(*x, *y) + Vec2::new(a.cos(), a.sin()) * 38.0;
            let id = fresh();
            let e = foe(id, c + at, tag, def, false);
            base.insert(id, e.max_health);
            zone.insert(id, e);
        }
    }
    let mut fights: [Fight; 3] = Default::default();
    for (k, b) in def.bosses.iter().enumerate() {
        let id = fresh();
        let e = make_boss(id, c + def.floors[b.room].at, b, def, k);
        base.insert(id, e.max_health);
        fights[k].id = id;
        zone.insert(id, e);
    }
    zone.halls.push(Live { def, slot, down: 0, members: Vec::new(), blood: false, empty: 0, crowd: 1, base, fights, rings: Vec::new() });
    Some(slot)
}

fn close_hall(zone: &mut Zone, slot: usize) {
    let gone: Vec<EntityId> = zone.grid.cell_entities(crate::aoi::hall_cell(slot)).to_vec();
    for id in gone {
        if zone.entities.get(&id).is_some_and(|e| e.kind != EntityKind::Player) {
            zone.remove(&id);
        }
    }
    zone.halls.retain(|h| h.slot != slot);
}

/// Everyone standing in a slot.
fn people(zone: &Zone, slot: usize) -> Vec<EntityId> {
    zone.grid
        .cell_entities(crate::aoi::hall_cell(slot))
        .iter()
        .copied()
        .filter(|id| zone.entities.get(id).is_some_and(|e| e.kind == EntityKind::Player))
        .collect()
}

/// Hook in `World::step`, after the zone has stepped.
pub fn tick(zone: &mut Zone, next_id: &mut EntityId, rng: &mut Rng, events: &mut Vec<SimEvent>) {
    let mut halls = std::mem::take(&mut zone.halls);
    // Nobody may be left standing in a hall that no longer exists.
    if zone.tick % TICK_HZ == 0 {
        let entry = zone.entry;
        let lost: Vec<EntityId> = zone
            .entities
            .values()
            .filter(|e| e.kind == EntityKind::Player && slot_of(e.pos).is_some_and(|s| halls.iter().all(|h| h.slot != s)))
            .map(|e| e.id)
            .collect();
        for id in lost {
            if let Some(e) = zone.entities.get_mut(&id) {
                e.pos = entry;
            }
            zone.refile_entity(id);
        }
    }
    for h in halls.iter_mut() {
        run(zone, h, next_id, rng, events);
    }
    for e in zone.entities.values_mut() {
        if e.kind != EntityKind::Player {
            continue;
        }
        let visit = live(&halls, e.pos).map(|h| Visit { id: h.def.id, down: h.down });
        if visit != e.cx.visit {
            e.cx.visit = visit;
            if let Some(owner) = e.owner {
                events.push(SimEvent::Instance { owner, visit });
            }
        }
    }
    let spent: Vec<usize> = halls.iter().filter(|h| h.empty > KEEP_SECS * TICK_HZ as u32).map(|h| h.slot).collect();
    zone.halls = halls;
    for s in spent {
        close_hall(zone, s);
    }
}

fn tell(zone: &Zone, who: &[EntityId], text: &str, events: &mut Vec<SimEvent>) {
    for p in who {
        if let Some(owner) = zone.entities.get(p).and_then(|e| e.owner) {
            events.push(SimEvent::Info { owner, text: text.into() });
        }
    }
}

fn run(zone: &mut Zone, h: &mut Live, next_id: &mut EntityId, rng: &mut Rng, events: &mut Vec<SimEvent>) {
    const DT: f32 = 1.0 / TICK_HZ as f32;
    let here = people(zone, h.slot);
    if here.is_empty() {
        h.empty += 1;
        h.rings.clear();
        return;
    }
    h.empty = 0;
    let c = centre(h.slot);
    let act = zone.act;
    let def = h.def;

    // Foes at rest grow or shrink to the company.
    h.crowd = here.len();
    if zone.tick % TICK_HZ == 0 {
        for (id, base) in &h.base {
            if let Some(e) = zone.entities.get_mut(id) {
                let want = grown(*base, h.crowd);
                if e.cx.threat.is_empty() && e.health == e.max_health && e.max_health != want {
                    e.max_health = want;
                    e.health = want;
                }
            }
        }
    }
    let up: Vec<(EntityId, Vec2)> = here
        .iter()
        .filter_map(|p| zone.entities.get(p))
        .filter(|e| e.health > 0)
        .map(|e| (e.id, e.pos - c))
        .collect();
    if up.len() < here.len() {
        h.blood = true;
    }

    // Circles come due.
    let mut hit: Vec<(EntityId, u32, EntityId)> = Vec::new();
    for r in h.rings.iter_mut() {
        let before = r.left;
        r.left -= DT;
        let inside = |p: Vec2| p.distance(r.at) <= r.r;
        match r.kind {
            RING_BURN => {
                // Twice a second while it lasts.
                if (before * 2.0).ceil() != (r.left * 2.0).ceil() {
                    hit.extend(up.iter().filter(|(_, p)| inside(*p)).map(|(id, _)| (*id, r.pct, r.src)));
                }
            }
            RING_SAFE if r.left <= 0.0 => {
                let room = def.floors[r.room];
                hit.extend(up.iter().filter(|(_, p)| room.has(*p) && !inside(*p)).map(|(id, _)| (*id, r.pct, r.src)));
            }
            RING_HARM if r.left <= 0.0 => {
                hit.extend(up.iter().filter(|(_, p)| inside(*p)).map(|(id, _)| (*id, r.pct, r.src)));
            }
            _ => {}
        }
    }
    h.rings.retain(|r| r.left > 0.0);
    for (id, pct, src) in hit {
        if let Some(e) = zone.entities.get(&id) {
            zone.blasts.push((id, (e.max_health as f32 * pct as f32 / 100.0).round() as i32, src));
        }
    }

    for k in 0..3 {
        if h.down & (1 << k) != 0 {
            continue;
        }
        let b = &def.bosses[k];
        let id = h.fights[k].id;
        let Some(e) = zone.entities.get(&id) else {
            fell(zone, h, k, &here, events);
            continue;
        };
        let (at, hp, stunned) = (e.pos - c, e.health as f32 / e.max_health.max(1) as f32, e.auras.iter().any(|a| a.kind == crate::abilities::AuraKind::Stun));
        let fighting = !e.cx.threat.is_empty() && e.state == crate::world::AiState::Chase;
        if !fighting {
            if h.fights[k].on {
                // It has gone home: everything it started stops.
                let f = std::mem::take(&mut h.fights[k]);
                h.fights[k].id = id;
                h.rings.retain(|r| r.src != id);
                for a in f.adds {
                    zone.remove(&a);
                }
                if let Some(e) = zone.entities.get_mut(&id) {
                    e.enrage_timer = 0.0;
                }
            }
            continue;
        }
        if !h.fights[k].on {
            h.fights[k].on = true;
            h.fights[k].wait = b.moves.iter().map(|m| opening(m)).collect();
            tell(zone, &here, &format!("{}: {}", b.name, b.cry), events);
        }
        let mut rings: Vec<Ring> = Vec::new();
        let f = &mut h.fights[k];
        if let Some((left, pct)) = f.mend.as_mut() {
            *left -= DT;
            if stunned {
                f.mend = None;
                tell(zone, &here, &format!("{} is shaken out of its trance.", b.name), events);
            } else if *left <= 0.0 {
                let pct = *pct;
                f.mend = None;
                if let Some(e) = zone.entities.get_mut(&id) {
                    e.health = (e.health + e.max_health * pct as i32 / 100).min(e.max_health);
                }
                tell(zone, &here, &format!("{} knits itself together.", b.name), events);
            }
        }
        if stunned {
            continue;
        }
        let room = def.floors[b.room];
        // Anyone may be picked, but only those in the room.
        let mut picks: Vec<Vec2> = up.iter().map(|x| x.1).filter(|p| room.has(*p)).collect();
        for i in (1..picks.len()).rev() {
            picks.swap(i, rng.range(0.0, (i + 1) as f32) as usize % (i + 1));
        }
        for (i, m) in b.moves.iter().enumerate() {
            match *m {
                Frenzy { below } => {
                    if hp * 100.0 < below as f32 {
                        if let Some(e) = zone.entities.get_mut(&id) {
                            e.enrage_timer = 1.0;
                        }
                        if !f.frenzied {
                            f.frenzied = true;
                            tell(zone, &here, &format!("{} fights like something with nothing left to lose!", b.name), events);
                        }
                    }
                    continue;
                }
                Call { at: marks, tag, n } => {
                    if f.called < marks.len() && hp * 100.0 < marks[f.called] as f32 {
                        f.called += 1;
                        for j in 0..n {
                            let nid = *next_id;
                            *next_id += 1;
                            let a = std::f32::consts::TAU * j as f32 / n as f32;
                            let p = room.clamp(at + Vec2::new(a.cos(), a.sin()) * 120.0);
                            let mut add = foe(nid, c + p, tag, def, false);
                            add.max_health = grown(add.max_health / 2, h.crowd);
                            add.health = add.max_health;
                            add.xp_value /= 2;
                            add.aggro_range = 900.0;
                            f.adds.push(nid);
                            zone.insert(nid, add);
                        }
                        tell(zone, &here, &format!("{} calls for help!", b.name), events);
                    }
                    continue;
                }
                _ => {}
            }
            f.wait[i] -= DT;
            if f.wait[i] > 0.0 || f.mend.is_some() {
                continue;
            }
            // One wind-up at a time for the two that fill the room.
            let busy = rings.iter().chain(h.rings.iter()).any(|r| r.src == id && r.kind == RING_SAFE);
            if busy {
                f.wait[i] = 1.0;
                continue;
            }
            let ring = |at: Vec2, r: f32, left: f32, pct: u32, kind: u8| Ring { at, r, left, pct, kind, src: id, room: b.room };
            match *m {
                Slam { r, pct, every, warn } => {
                    f.wait[i] = every;
                    rings.push(ring(at, r, warn, pct, RING_HARM));
                }
                Mark { n, r, pct, every, warn } => {
                    f.wait[i] = every;
                    rings.extend(picks.iter().take(n).map(|p| ring(*p, r, warn, pct, RING_HARM)));
                }
                Rain { n, r, pct, every, warn } => {
                    f.wait[i] = every;
                    for _ in 0..n {
                        let p = room.at + Vec2::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)) * (room.half - Vec2::splat(20.0));
                        rings.push(ring(p, r, warn, pct, RING_HARM));
                    }
                }
                Pool { r, pct, every, lasts } => {
                    f.wait[i] = every;
                    rings.extend(picks.first().map(|p| ring(*p, r, lasts, pct, RING_BURN)));
                }
                Shelter { r, pct, every, warn } => {
                    f.wait[i] = every;
                    let p = room.at + Vec2::new(rng.range(-0.75, 0.75), rng.range(-0.75, 0.75)) * room.half;
                    rings.push(ring(p, r, warn, pct, RING_SAFE));
                    tell(zone, &here, &format!("{} gathers itself. Get into the light!", b.name), events);
                }
                Mend { pct, every, warn } => {
                    f.wait[i] = every;
                    if hp < 0.95 {
                        f.mend = Some((warn, pct));
                        tell(zone, &here, &format!("{} begins to mend. Stun it!", b.name), events);
                        events.push(SimEvent::Combat { act, kind: antediluvia_protocol::EventKind::Cast, src: id, dst: None });
                    }
                }
                Call { .. } | Frenzy { .. } => {}
            }
        }
        if !rings.is_empty() {
            events.push(SimEvent::Combat { act, kind: antediluvia_protocol::EventKind::Cast, src: id, dst: None });
        }
        for r in rings {
            for p in &here {
                if let Some(owner) = zone.entities.get(p).and_then(|e| e.owner) {
                    events.push(SimEvent::Telegraph { owner, x: r.at.x, y: r.at.y, r: r.r, secs: r.left, kind: r.kind });
                }
            }
            h.rings.push(r);
        }
    }
}

/// Seconds into a fight before a move is first used.
fn opening(m: &Move) -> f32 {
    match *m {
        Slam { every, .. } | Mark { every, .. } | Rain { every, .. } | Pool { every, .. } => every * 0.55,
        Shelter { every, .. } | Mend { every, .. } => every * 0.6,
        Call { .. } | Frenzy { .. } => 0.0,
    }
}

/// A boss is down: doors open, everyone inside has done it.
fn fell(zone: &mut Zone, h: &mut Live, k: usize, here: &[EntityId], events: &mut Vec<SimEvent>) {
    let def = h.def;
    let b = &def.bosses[k];
    let was = h.down;
    h.down |= 1 << k;
    let id = h.fights[k].id;
    h.rings.retain(|r| r.src != id);
    for a in std::mem::take(&mut h.fights[k].adds) {
        zone.remove(&a);
    }
    let done = h.down == 0b111;
    for p in here {
        let Some(e) = zone.entities.get_mut(p) else { continue };
        if let Some(s) = e.sheet.as_mut() {
            let mut up = |k: String| *s.tally.entry(k).or_insert(0) += 1;
            up("hall_bosses".into());
            if done {
                up("halls".into());
                up(format!("hall_{}", def.id));
                if !h.blood {
                    up("halls_unbroken".into());
                }
            }
        }
        if done {
            // Nobody walks out hurt.
            if e.health > 0 {
                e.health = e.max_health;
            }
        }
    }
    let opened = def.floors.iter().any(|f| f.gate != 0 && f.gate & !h.down == 0 && f.gate & !was != 0);
    let tail = if done {
        format!(" {} is silent.", def.name)
    } else if opened {
        " Somewhere a door grinds open.".into()
    } else {
        String::new()
    };
    tell(zone, here, &format!("{} has fallen.{tail}", b.name), events);
}

impl World {
    /// Step through a dungeon's door.
    pub fn dungeon_enter(&mut self, act: Act, id: EntityId, which: &str) -> Result<String, String> {
        let def = dungeon(which).filter(|d| d.act == act).ok_or("There is no such place here.")?;
        let zone = self.zones.get(&act).ok_or("There is no such place here.")?;
        let e = zone.entities.get(&id).ok_or("You are not here.")?;
        if slot_of(e.pos).is_some() {
            return Err("You are already inside.".into());
        }
        if e.pos.distance(def.at) > DOOR_RANGE {
            return Err(format!("You have to stand at the door of {}.", def.name));
        }
        self.dungeon_go(act, id, def)
    }

    /// As `dungeon_enter`, from anywhere (developer menu, tests).
    pub fn dungeon_go(&mut self, act: Act, id: EntityId, def: &'static Dungeon) -> Result<String, String> {
        let mates: Vec<u64> = {
            let e = self.zones.get(&act).and_then(|z| z.entities.get(&id)).ok_or("You are not here.")?;
            let me = e.owner.unwrap_or(0);
            match self.party_of.get(&me) {
                Some(p) => self.party_of.iter().filter(|(o, q)| *q == p && **o != me).map(|(o, _)| *o).collect(),
                None => Vec::new(),
            }
        };
        let zone = self.zones.get_mut(&act).ok_or("There is no such place here.")?;
        let e = &zone.entities[&id];
        if e.health <= 0 {
            return Err("The dead go no further.".into());
        }
        if e.combat_timer > 0.0 {
            return Err("Not while you are fighting.".into());
        }
        if e.cx.bg_team.is_some() {
            return Err("Not from the battleground.".into());
        }
        let level = e.sheet.as_ref().map_or(1, |s| s.level);
        if level + 2 < def.levels.0 {
            return Err(format!("{} would be the end of you. Come back at level {}.", def.name, def.levels.0 - 2));
        }
        let name = e.name.clone().unwrap_or_default();
        // A party mate's hall first, then the one I left.
        let mut mine: Option<usize> = None;
        for h in zone.halls.iter().filter(|h| h.def.id == def.id) {
            let inside = people(zone, h.slot);
            let with_mates = inside.iter().any(|p| zone.entities[p].owner.is_some_and(|o| mates.contains(&o)));
            if with_mates {
                if inside.len() >= PARTY {
                    return Err("Your party's hall is full.".into());
                }
                mine = Some(h.slot);
                break;
            }
            if inside.is_empty() && h.down != 0b111 && h.members.contains(&name) {
                mine = Some(h.slot);
            }
        }
        let slot = match mine {
            Some(s) => s,
            None => open_hall(zone, def, &mut self.next_id).ok_or("Every hall is taken just now. Try again shortly.")?,
        };
        let h = zone.halls.iter_mut().find(|h| h.slot == slot).unwrap();
        if !h.members.contains(&name) {
            h.members.push(name);
        }
        let down = h.down.count_ones();
        let at = h.threshold();
        let e = zone.entities.get_mut(&id).unwrap();
        e.pos = at;
        e.cx.held = at;
        e.intent = Vec2::ZERO;
        e.mounted = false;
        e.duel_with = None;
        zone.refile_entity(id);
        Ok(if down == 0 { format!("{}. {}", def.name, def.intro) } else { format!("{}. {down} of 3 are down.", def.name) })
    }

    /// Walk back out to the door on the map.
    pub fn dungeon_leave(&mut self, act: Act, id: EntityId) -> Result<String, String> {
        let zone = self.zones.get_mut(&act).ok_or("You are not here.")?;
        let e = zone.entities.get(&id).ok_or("You are not here.")?;
        let Some(h) = live(&zone.halls, e.pos) else { return Err("You are not in a dungeon.".into()) };
        if e.health <= 0 {
            return Err("The dead go no further.".into());
        }
        if e.combat_timer > 0.0 {
            return Err("Not while you are fighting.".into());
        }
        let (at, name) = (h.def.at, h.def.name);
        let at = crate::buildings::free_spot(act, at + Vec2::new(0.0, 70.0), 9.0);
        let e = zone.entities.get_mut(&id).unwrap();
        e.pos = at;
        e.intent = Vec2::ZERO;
        zone.refile_entity(id);
        Ok(format!("You leave {name} behind you."))
    }

    /// The hall a player is standing in.
    pub fn dungeon_visit(&self, act: Act, id: EntityId) -> Option<Visit> {
        let z = self.zones.get(&act)?;
        let p = z.entities.get(&id)?.pos;
        live(&z.halls, p).map(|h| Visit { id: h.def.id, down: h.down })
    }
}

/// Where a character is saved: at the door, if it is inside.
pub(crate) fn saved_at(halls: &[Live], act: Act, p: Vec2) -> Vec2 {
    if slot_of(p).is_none() {
        return p;
    }
    let _ = act;
    live(halls, p).map_or(Vec2::ZERO, |h| h.def.at + Vec2::new(0.0, 70.0))
}

/// The reward beyond the act's essence that a boss always leaves.
pub(crate) fn boss_material(act: Act) -> &'static str {
    match act {
        Act::Eden => "luminous_quartz",
        Act::Hermon => "watcher_steel_scraps",
        Act::Nephilim => "nephilim_bone_fragments",
        Act::Enoch => "mithril_like_edenium",
        Act::Flood => "abyssal_coal",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::new_character;

    fn hero(w: &mut World, owner: u64, d: &Dungeon, level: u32) -> EntityId {
        let mut s = new_character(&format!("Hall{owner}"));
        s.act = d.act;
        (s.x, s.y) = (d.at.x, d.at.y);
        let id = w.spawn_player(owner, s);
        w.dev_set_level(d.act, id, level);
        id
    }
    fn pos(w: &World, act: Act, id: EntityId) -> Vec2 {
        w.zones[&act].entities[&id].pos
    }

    #[test]
    fn every_hall_is_whole() {
        for d in &DUNGEONS {
            for f in d.floors {
                assert!(f.at.x.abs() + f.half.x < 1900.0 && f.at.y.abs() + f.half.y < 1900.0, "{} fits the wire", d.id);
            }
            // With every door open each floor can be reached; with the doors
            // shut the last boss cannot be.
            let from = d.threshold();
            for f in d.floors {
                let (mut p, mut n) = (from, 0);
                while p.distance(f.at) > 5.0 && n < 3000 {
                    let next = d.toward(0b111, p, f.at);
                    let step = (next - p).clamp_length_max(8.0);
                    p = d.walk(0b111, p, p + step);
                    n += 1;
                }
                assert!(p.distance(f.at) <= 5.0, "{}: no way to {:?}, stuck at {p:?}", d.id, f.at);
            }
            let last = &d.floors[d.bosses[2].room];
            let (mut p, mut n) = (from, 0);
            while n < 3000 {
                let next = d.toward(0, p, last.at);
                p = d.walk(0, p, p + (next - p).clamp_length_max(8.0));
                n += 1;
            }
            assert!(!last.has(p), "{}: the last door is open from the start", d.id);
            for (x, y, who) in d.packs {
                assert!(d.stands(0b111, Vec2::new(*x, *y)) && !who.is_empty());
                for a in 0..8 {
                    let a = a as f32 * std::f32::consts::FRAC_PI_4;
                    assert!(d.stands(0b111, Vec2::new(*x, *y) + Vec2::new(a.cos(), a.sin()) * 38.0), "{} pack at {x} {y} stands in a wall", d.id);
                }
                assert!(Vec2::new(*x, *y).distance(from) > 260.0, "{}: a pack at the door", d.id);
            }
            for b in &d.bosses {
                for r in b.relics {
                    let i = crate::crafts::item(r).unwrap_or_else(|| panic!("{r} is not an item"));
                    assert_eq!(i.kind, "gear");
                    assert!((d.levels.0..=60).contains(&i.level), "{r}");
                }
            }
            // The door stands in open country.
            for (c, r) in crate::world::sanctuaries(d.act) {
                assert!(d.at.distance(c) > r + 100.0, "{}: in a sanctuary", d.id);
            }
            let free = crate::buildings::free_spot(d.act, d.at, 40.0);
            assert!(free.distance(d.at) < 1.0, "{}: the door is inside a building", d.id);
            for c in crate::caves::caves_for_act(d.act) {
                assert!(d.at.distance(Vec2::new(c.x, c.y)) > 300.0, "{}: on top of {}", d.id, c.name);
            }
        }
    }

    #[test]
    fn going_in_and_coming_out() {
        let d = &DUNGEONS[0];
        let mut w = World::new(3);
        let low = hero(&mut w, 1, d, 4);
        assert!(w.dungeon_enter(d.act, low, d.id).is_err(), "too low");
        let me = hero(&mut w, 2, d, 12);
        w.dungeon_enter(d.act, me, d.id).unwrap();
        let ev = w.step();
        assert!(ev.iter().any(|e| matches!(e, SimEvent::Instance { owner: 2, visit: Some(v) } if v.id == "cloister")));
        assert!(slot_of(pos(&w, d.act, me)).is_some());
        // On the wire and on paper it is somewhere sensible.
        let st = w.zones[&d.act].entities[&me].to_state();
        assert!(st.x.abs() < 2000.0 && st.y.abs() < 2000.0);
        let s = w.player_sheet(d.act, me).unwrap();
        assert!(Vec2::new(s.x, s.y).distance(d.at) < 100.0);
        // Walls hold.
        for _ in 0..400 {
            w.set_intent(d.act, me, Vec2::X);
            w.step();
        }
        let p = local(pos(&w, d.act, me));
        assert!(d.floors[0].has(p) && p.x > 150.0, "{p:?}");
        // Someone else gets a hall of their own.
        let other = hero(&mut w, 3, d, 12);
        w.dungeon_enter(d.act, other, d.id).unwrap();
        assert_ne!(slot_of(pos(&w, d.act, me)), slot_of(pos(&w, d.act, other)));
        // A party mate does not.
        let mate = hero(&mut w, 4, d, 12);
        w.set_party(2, Some(9));
        w.set_party(4, Some(9));
        w.dungeon_enter(d.act, mate, d.id).unwrap();
        assert_eq!(slot_of(pos(&w, d.act, me)), slot_of(pos(&w, d.act, mate)));
        // Out, and back into the same one.
        w.step();
        let was = slot_of(pos(&w, d.act, other));
        w.dungeon_leave(d.act, other).unwrap();
        let ev = w.step();
        assert!(ev.iter().any(|e| matches!(e, SimEvent::Instance { owner: 3, visit: None })));
        assert!(pos(&w, d.act, other).distance(d.at) < 200.0);
        w.dungeon_enter(d.act, other, d.id).unwrap();
        assert_eq!(slot_of(pos(&w, d.act, other)), was);
        // Two in the hall: the foes in it have grown.
        for _ in 0..25 {
            w.step();
        }
        let z = &w.zones[&d.act];
        let b = |owner_slot: usize| z.entities.values().find(|e| e.tag.as_deref() == Some("hall_nachal") && slot_of(e.pos) == Some(owner_slot)).unwrap().max_health;
        assert!(b(slot_of(pos(&w, d.act, me)).unwrap()) > b(was.unwrap()));
    }

    #[test]
    fn an_empty_hall_closes_behind_you() {
        let d = &DUNGEONS[4];
        let mut w = World::new(3);
        let n = w.zones[&d.act].entities.len();
        let me = hero(&mut w, 2, d, 60);
        w.dungeon_enter(d.act, me, d.id).unwrap();
        assert!(w.zones[&d.act].entities.len() > n + 15);
        w.step();
        w.dungeon_leave(d.act, me).unwrap();
        w.zones.get_mut(&d.act).unwrap().halls[0].empty = KEEP_SECS * TICK_HZ as u32;
        w.step();
        w.step();
        assert!(w.zones[&d.act].halls.is_empty());
        assert!(w.zones[&d.act].entities.values().all(|e| slot_of(e.pos).is_none()));
    }

    /// Kill a boss by draining it while the hero stands beside it.
    fn fell_boss(w: &mut World, act: Act, me: EntityId, tag: &str) -> (Vec<SimEvent>, bool) {
        let mut all = Vec::new();
        for n in 0..4000 {
            let z = w.zones.get_mut(&act).unwrap();
            let Some(b) = z.entities.values().find(|e| e.tag.as_deref() == Some(tag)).map(|e| (e.id, e.pos)) else { return (all, true) };
            let e = z.entities.get_mut(&me).unwrap();
            e.health = e.max_health;
            e.pos = b.1 + Vec2::new(30.0, 0.0);
            e.cx.held = e.pos;
            if n > 1400 {
                z.entities.get_mut(&b.0).unwrap().health = 1;
            }
            w.set_target(act, me, Some(b.0));
            w.queue_attack(act, me);
            all.extend(w.step());
        }
        (all, false)
    }

    #[test]
    fn three_bosses_a_door_and_what_they_leave() {
        for d in &DUNGEONS {
            let mut w = World::new(11);
            let me = hero(&mut w, 2, d, d.levels.1);
            w.dungeon_enter(d.act, me, d.id).unwrap();
            for k in 0..3 {
                let shut = d.floors.iter().filter(|f| f.gate & !w.dungeon_visit(d.act, me).unwrap().down != 0).count();
                let (ev, dead) = fell_boss(&mut w, d.act, me, d.bosses[k].tag);
                assert!(dead, "{} stands", d.bosses[k].name);
                assert!(ev.iter().any(|e| matches!(e, SimEvent::Telegraph { owner: 2, .. })), "{} never winds up", d.bosses[k].name);
                assert!(ev.iter().any(|e| matches!(e, SimEvent::Info { text, .. } if text.starts_with(d.bosses[k].name))));
                assert_eq!(w.dungeon_visit(d.act, me).unwrap().down.count_ones(), k as u32 + 1);
                let s = w.player_sheet(d.act, me).unwrap();
                assert!(d.bosses[k].relics.iter().any(|r| s.inventory.iter().any(|i| i == r)), "{} left nothing: {:?}", d.bosses[k].name, s.inventory);
                if k == 2 {
                    assert_eq!(shut, 0, "all doors open before the last");
                    assert_eq!(s.tally.get(&format!("hall_{}", d.id)), Some(&1));
                    assert_eq!(s.tally.get("hall_bosses"), Some(&3));
                }
            }
            // Nothing in a hall comes back on its own; a finished one is
            // fresh when next entered.
            assert!(w.zones[&d.act].respawns.iter().all(|r| slot_of(r.1.origin).is_none()));
            let old = slot_of(pos(&w, d.act, me));
            for _ in 0..400 {
                w.step();
            }
            w.zones.get_mut(&d.act).unwrap().entities.get_mut(&me).unwrap().combat_timer = 0.0;
            w.dungeon_leave(d.act, me).unwrap();
            w.dungeon_go(d.act, me, d).unwrap();
            assert_ne!(slot_of(pos(&w, d.act, me)), old);
        }
    }

    #[test]
    fn the_fallen_wake_at_the_threshold_and_the_boss_goes_home() {
        let d = &DUNGEONS[2];
        let mut w = World::new(5);
        let me = hero(&mut w, 2, d, 36);
        w.dungeon_enter(d.act, me, d.id).unwrap();
        let room = d.floors[d.bosses[0].room].at;
        w.dev_teleport(d.act, me, room.x + 60.0, room.y);
        for _ in 0..30 {
            w.step();
        }
        fn boss(w: &World) -> &Entity {
            let d = &DUNGEONS[2];
            w.zones[&d.act].entities.values().find(|e| e.tag.as_deref() == Some("hall_gibbor")).unwrap()
        }
        assert!(!boss(&w).cx.threat.is_empty(), "it noticed");
        let bid = boss(&w).id;
        w.zones.get_mut(&d.act).unwrap().blasts.push((me, 999_999, bid));
        let mut woke = false;
        for _ in 0..400 {
            woke |= w.step().iter().any(|e| matches!(e, SimEvent::Info { text, .. } if text.starts_with("You wake")));
        }
        assert!(woke);
        assert!(local(pos(&w, d.act, me)).distance(d.threshold()) < 30.0);
        let b = boss(&w);
        assert!(local(b.pos).distance(room) < 60.0 && b.health == b.max_health, "{:?} {}/{}", local(b.pos), b.health, b.max_health);
        // And a spirit released in here stays in here.
        w.zones.get_mut(&d.act).unwrap().blasts.push((me, 999_999, 0));
        w.step();
        assert!(w.release_spirit(d.act, me).is_ok());
        assert!(slot_of(pos(&w, d.act, me)).is_some());
    }

    #[test]
    fn circles_hurt_only_those_who_stand_wrong() {
        let d = &DUNGEONS[0];
        let mut w = World::new(5);
        let me = hero(&mut w, 2, d, 14);
        w.dungeon_enter(d.act, me, d.id).unwrap();
        w.step();
        let room = 2;
        for (kind, at, hurt) in [(RING_HARM, 0.0, true), (RING_HARM, 200.0, false), (RING_SAFE, 0.0, false), (RING_SAFE, 200.0, true), (RING_BURN, 0.0, true), (RING_BURN, 200.0, false)] {
            let c = Vec2::new(-150.0, 520.0);
            // Clear the company out of the way first.
            let z = w.zones.get_mut(&d.act).unwrap();
            let foes: Vec<_> = z.entities.values().filter(|e| slot_of(e.pos).is_some() && e.kind == EntityKind::Enemy && e.tag.as_deref().is_none_or(|t| !t.starts_with("hall_"))).map(|e| e.id).collect();
            for f in foes {
                z.remove(&f);
            }
            w.dev_teleport(d.act, me, c.x, c.y);
            w.dev_heal(d.act, me);
            let z = w.zones.get_mut(&d.act).unwrap();
            let e = z.entities.get_mut(&me).unwrap();
            e.health = e.max_health;
            z.halls[0].rings.push(Ring { at: c + Vec2::X * at, r: 80.0, left: 1.0, pct: 30, kind, src: 0, room });
            for _ in 0..25 {
                w.step();
            }
            let e = &w.zones[&d.act].entities[&me];
            assert_eq!(e.health < e.max_health * 9 / 10, hurt, "kind {kind} at {at}");
        }
    }

    /// A lone player of the right level lives through ordinary company and a
    /// boss's plain blows long enough to win.
    #[test]
    fn a_hall_is_hard_but_not_hopeless() {
        for d in &DUNGEONS {
            for (k, b) in d.bosses.iter().enumerate() {
                let e = make_boss(1, Vec2::ZERO, b, d, k);
                let hp = 100 + 60 + 15 * (e.level as i32 - 1) + crate::gear::pool().iter().filter(|g| g.act == d.act && g.tier == 2).map(|g| g.def.hp).sum::<i32>();
                let blows = hp / e.damage;
                assert!((5..=20).contains(&blows), "{}: {blows} blows", b.name);
                for m in b.moves {
                    if let Slam { pct, .. } | Mark { pct, .. } | Rain { pct, .. } | Shelter { pct, .. } = m {
                        assert!(*pct < 70);
                    }
                }
            }
        }
    }
}
