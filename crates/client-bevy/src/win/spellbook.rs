// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Spellbook (P): the talent branches with a + to spend points (UI-07),
//! then every ability of the character's class in bar order, with its key,
//! unlock level, cost, cooldown, cast time and description. Locked
//! abilities are listed dimmed with the level that unlocks them.

use antediluvia_protocol::{CharacterSheet, Class, ClientMsg};
use antediluvia_sim::abilities::{class_blurb, class_resource, kit, Ability};
use antediluvia_sim::together::respec_cost;
use antediluvia_sim::world::{
    TALENT_BRANCHES, TALENT_MAX_RANK, TALENT_POWER_PER_RANK, TALENT_SPIRIT_PER_RANK, TALENT_TOUGHNESS_HP,
};
use bevy::prelude::*;

use super::{button, card, pretty, row, text, Action, Ctx, BAD, GOLD, GOOD, TEXT, TEXT_DIM};

/// What one rank of a talent branch gives, from the sim's own numbers.
pub fn talent_effect(branch: &str) -> String {
    match branch {
        "power" => format!("+{}% damage per rank", TALENT_POWER_PER_RANK * 100.0),
        "toughness" => format!("+{TALENT_TOUGHNESS_HP} max health per rank"),
        "spirit" => format!("+{}% healing per rank", TALENT_SPIRIT_PER_RANK * 100.0),
        _ => String::new(),
    }
}

/// One talent row: (branch, talent id the server expects, current rank,
/// can a point go in now).
pub fn talent_rows(sheet: &CharacterSheet) -> Vec<(&'static str, String, u32, bool)> {
    let Some(class) = sheet.class else { return Vec::new() };
    TALENT_BRANCHES
        .iter()
        .map(|b| {
            let id = format!("{}_{b}", class.as_str());
            let rank = sheet.talents.get(&id).copied().unwrap_or(0);
            let can = sheet.talent_points > 0 && rank < TALENT_MAX_RANK;
            (*b, id, rank, can)
        })
        .collect()
}

/// Bar key for the n-th kit ability (0-based): 1..9 then 0.
pub fn key_label(i: usize) -> String {
    match i {
        0..=8 => (i + 1).to_string(),
        9 => "0".to_string(),
        _ => "-".to_string(),
    }
}

/// "12 stamina  8s cooldown  1.5s cast" - parts that are zero are left out.
pub fn cost_line(a: &Ability) -> String {
    let mut parts = Vec::new();
    if a.cost > 0 {
        parts.push(format!("{} {}", a.cost, class_resource(a.class).as_str()));
    }
    if a.cooldown > 0.0 {
        parts.push(format!("{:.0}s cooldown", a.cooldown));
    }
    parts.push(if a.cast > 0.0 { format!("{:.1}s cast", a.cast) } else { "instant".to_string() });
    if a.range > 0.0 {
        parts.push(format!("range {:.0}", a.range));
    }
    parts.join("   ")
}

pub(crate) fn build(p: &mut ChildBuilder, ctx: &Ctx) {
    let s = ctx.sheet;
    let Some(class) = s.class else {
        text(p, "You have not chosen a calling yet. Each fights in its own way; read them, then pick one.", 12.0, TEXT);
        for class in Class::ALL {
            let (name, pitch) = class_blurb(class);
            card(p, |c| {
                row(c, |r| {
                    r.spawn(Node { flex_direction: FlexDirection::Column, max_width: Val::Px(300.0), ..default() }).with_children(|t| {
                        text(t, name, 14.0, GOLD);
                        text(t, pitch, 11.0, TEXT_DIM);
                    });
                    button(r, "Choose", Action::Send(vec![ClientMsg::SelectClass { class }]), GOOD);
                });
            });
        }
        return;
    };
    let (name, pitch) = class_blurb(class);
    text(p, format!("{name} - {pitch}"), 12.0, TEXT_DIM);
    // ── Talents (UI-07): one point per level after the first ──
    card(p, |c| {
        row(c, |r| {
            text(r, "Talents", 14.0, GOLD);
            let pts = s.talent_points;
            text(r, format!("{pts} point{} to spend", if pts == 1 { "" } else { "s" }), 12.0, if pts > 0 { GOOD } else { TEXT_DIM });
        });
        for (branch, id, rank, can) in talent_rows(s) {
            row(c, |r| {
                r.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|t| {
                    text(t, format!("{}  {rank}/{TALENT_MAX_RANK}", pretty(branch)), 12.0, if rank > 0 { TEXT } else { TEXT_DIM });
                    text(t, talent_effect(branch), 11.0, TEXT_DIM);
                });
                if can {
                    button(r, "+", Action::Send(vec![ClientMsg::LearnTalent { talent: id }]), GOOD);
                } else if rank >= TALENT_MAX_RANK {
                    text(r, "max", 11.0, GOLD);
                }
            });
        }
        if !s.talents.is_empty() {
            let cost = respec_cost(s);
            row(c, |r| {
                let price = if cost == 0 { "free".to_string() } else { format!("{cost} gold") };
                text(r, format!("Unlearn everything, at an inn: {price}"), 11.0, if s.gold >= cost { TEXT_DIM } else { BAD });
                button(r, "Unlearn", Action::Send(vec![ClientMsg::Respec]), TEXT);
            });
        }
    });
    let abilities = kit(class);
    let known = abilities.iter().filter(|a| s.level >= a.min_level).count();
    text(p, format!("{known} of {} abilities learned (level {})", abilities.len(), s.level), 12.0, TEXT_DIM);
    for (i, a) in abilities.iter().enumerate() {
        let unlocked = s.level >= a.min_level;
        card(p, |c| {
            row(c, |r| {
                text(r, format!("[{}] {}", key_label(i), a.name), 13.0, if unlocked { GOLD } else { TEXT_DIM });
                text(
                    r,
                    if unlocked { format!("Level {}", a.min_level) } else { format!("Unlocks at level {}", a.min_level) },
                    11.0,
                    TEXT_DIM,
                );
            });
            text(c, cost_line(a), 11.0, if unlocked { TEXT } else { TEXT_DIM });
            text(c, a.desc, 11.0, TEXT_DIM);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antediluvia_protocol::Class;
    use antediluvia_sim::abilities::BAR_SLOTS;

    /// UI-07: the + sends the id the server's `learn_talent` accepts, and
    /// only while there is a point and the branch is not full.
    #[test]
    fn talent_rows_use_server_ids_and_gate_on_points() {
        let mut s = antediluvia_sim::world::new_character("Tester");
        s.class = None;
        assert!(talent_rows(&s).is_empty());
        s.class = Some(Class::Warden);
        s.talent_points = 0;
        let rows = talent_rows(&s);
        assert_eq!(rows.len(), TALENT_BRANCHES.len());
        assert_eq!(rows[0].1, "warden_power");
        assert!(rows.iter().all(|r| !r.3), "no points, no +");
        s.talent_points = 2;
        s.talents.insert("warden_toughness".into(), TALENT_MAX_RANK);
        let rows = talent_rows(&s);
        assert!(rows[0].3);
        assert_eq!((rows[1].1.as_str(), rows[1].2, rows[1].3), ("warden_toughness", TALENT_MAX_RANK, false));
        for b in TALENT_BRANCHES {
            assert!(!talent_effect(b).is_empty());
        }
        assert_eq!(talent_effect("power"), "+1% damage per rank");
        assert_eq!(talent_effect("spirit"), "+1.5% healing per rank");
    }

    #[test]
    fn keys_follow_the_bar() {
        assert_eq!(key_label(0), "1");
        assert_eq!(key_label(8), "9");
        assert_eq!(key_label(9), "0");
        assert_eq!(key_label(BAR_SLOTS), "-");
    }

    #[test]
    fn every_class_lists_its_whole_kit_in_unlock_order() {
        for class in Class::ALL {
            let k = kit(class);
            assert!(!k.is_empty() && k.len() <= BAR_SLOTS, "{class:?}");
            assert!(k.windows(2).all(|w| w[0].min_level <= w[1].min_level));
            for a in k {
                let line = cost_line(a);
                assert!(line.contains("cast") || line.contains("instant"), "{line}");
                assert!(!a.desc.is_empty());
            }
        }
    }
}
