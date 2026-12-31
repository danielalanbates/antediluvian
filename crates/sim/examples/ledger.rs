// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Writes the content half of the improvements ledger from the game's own
//! tables, so the list can never claim something the game does not hold:
//!
//! `cargo run --release -p antediluvia-sim --example ledger > docs/beta/IMPROVEMENTS_CONTENT.md`

use antediluvia_sim::{crafts, deeds, dungeons, quests};

fn main() {
    let mut n = 0usize;
    let mut row = |what: &str, id: &str, line: String| {
        n += 1;
        println!("| {n} | {what} | `{id}` | {} |", line.replace('|', "/").replace('\n', " "));
    };
    println!("# Improvements ledger: content of v0.13\n");
    println!("Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.\n");
    println!("Written by `crates/sim/examples/ledger.rs` from the game's data. Every row is in the");
    println!("game and none was there in v0.12. Hand-made features and fixes are in `IMPROVEMENTS.md`.\n");
    println!("| # | Kind | Id | What it is |\n|---|---|---|---|");
    for i in crafts::items() {
        row("item", i.id, format!("{}{}", i.kind, crafts::effect_line(i).map(|e| format!(": {e}")).unwrap_or_default()));
    }
    for r in crafts::recipes() {
        let makings: Vec<String> = r.inputs.iter().map(|(i, c)| format!("{c} {}", i.replace('_', " "))).collect();
        row("recipe", r.id, format!("{} {}: {}", r.skill, r.level, makings.join(", ")));
    }
    for r in crafts::rares() {
        row("rare beast", &r.tag, format!("{}, level {}, carries {}", r.name, r.level, r.relic.replace('_', " ")));
    }
    for d in deeds::deeds() {
        row("deed", d.id, format!("{}: {}{}", d.name, d.text, d.title.map(|t| format!(" (title: {t})")).unwrap_or_default()));
    }
    for d in &dungeons::DUNGEONS {
        row("dungeon", d.id, format!("{}, levels {}-{}", d.name, d.levels.0, d.levels.1));
        for b in &d.bosses {
            row("boss", b.tag, format!("{} in {}, {} special moves", b.name, d.name, b.moves.len()));
        }
    }
    for q in quests::all_quests().iter().filter(|q| QUESTS.contains(&q.id)) {
        row("quest", q.id, q.offer.to_string());
    }
    for s in crafts::sets() {
        row("suit", s.id, format!("{}: bonuses for two, four and six pieces", s.name));
    }
    for (kind, dir) in [("item picture", "assets/sprites/items"), ("music", "assets/audio/music")] {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .map(|d| d.filter_map(|f| f.ok()?.file_name().into_string().ok()).filter(|f| f.ends_with(".png") || f.ends_with(".ogg")).collect())
            .unwrap_or_default();
        names.sort();
        for f in names {
            row(kind, &f, format!("{dir}/{f}"));
        }
    }
}

/// The dungeon quests v0.13 added.
const QUESTS: [&str; 10] = [
    "eden_voices_below_the_garden",
    "eden_the_first_whisper",
    "hermon_what_was_sworn_on",
    "hermon_the_shadow_he_left",
    "nephilim_the_kitchen_in_the_barrow",
    "nephilim_the_first_of_the_slain",
    "enoch_the_breath_under_the_city",
    "enoch_the_smiths_last_order",
    "flood_the_ink_is_rising",
    "flood_who_swallowed_the_library",
];
