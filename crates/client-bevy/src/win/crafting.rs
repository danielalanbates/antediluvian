// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Crafting window (N): one tab per craft, every recipe with its makings
//! (what you hold against what it asks), and Make buttons. Skills rise as
//! you work; a recipe's colour says how much it still teaches.

use antediluvia_protocol::{CharacterSheet, ClientMsg};
use antediluvia_sim::{crafts, durability, world as simw};
use bevy::prelude::*;

use super::{bags, button, card, layout, pretty, row, tab, text, Action, Blocks, Ctx, Tip, BAD, GOLD, GOOD, TEXT, TEXT_DIM};

/// The tab of recipes that need no trade: bread, a lasso, an axe.
pub const BASICS: &str = "basics";

/// One recipe as the window shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Rec {
    pub id: &'static str,
    pub count: usize,
    /// (item, held, needed).
    pub needs: Vec<(&'static str, usize, usize)>,
    /// Skill it asks for, and whether the character has it.
    pub skill: Option<(&'static str, u32, bool)>,
    /// How many times it could be made right now.
    pub makes: usize,
    /// Skill points the next one would teach.
    pub lesson: u32,
}

fn held(s: &CharacterSheet, item: &str) -> usize {
    s.inventory.iter().filter(|i| i.as_str() == item).count()
}

/// The recipes of a tab, easiest first.
pub fn list(s: &CharacterSheet, tab: &str) -> Vec<Rec> {
    if tab == BASICS {
        return simw::RECIPES
            .iter()
            .map(|r| {
                let needs: Vec<_> = r.inputs.iter().map(|(i, n)| (*i, held(s, i), *n)).collect();
                let skill = r.needs.map(|(k, n)| (k, n, s.professions.get(k).copied().unwrap_or(0) >= n));
                let makes = needs.iter().map(|(_, h, n)| h / n).min().unwrap_or(0);
                Rec { id: r.output, count: 1, needs, skill, makes: if skill.is_none_or(|k| k.2) { makes } else { 0 }, lesson: 0 }
            })
            .collect();
    }
    let have = crafts::skill_of(s, tab);
    let mut v: Vec<Rec> = crafts::recipes()
        .iter()
        .filter(|r| r.skill == tab)
        .map(|r| {
            let ok = have >= r.level;
            Rec {
                id: r.id,
                count: r.count,
                needs: r.inputs.iter().map(|(i, n)| (*i, held(s, i), *n)).collect(),
                skill: Some((r.skill, r.level, ok)),
                makes: if ok { crafts::can_make(s, r) } else { 0 },
                lesson: if ok { crafts::lesson(r, have) } else { 0 },
            }
        })
        .collect();
    v.sort_by_key(|r| r.skill.map(|k| k.1).unwrap_or(0));
    v
}

/// The next recipes out of reach that are worth showing: those within one
/// land's worth of skill. The rest are only counted.
pub fn shown(v: Vec<Rec>, have: u32, only_ready: bool) -> (Vec<Rec>, usize) {
    let all = v.len();
    let keep: Vec<Rec> = v
        .into_iter()
        .filter(|r| if only_ready { r.makes > 0 } else { r.skill.is_none_or(|k| k.1 <= have + crafts::TIER_SKILL) })
        .collect();
    let hidden = all - keep.len();
    (keep, hidden)
}

pub(crate) fn build(p: &mut ChildBuilder, ctx: &Ctx) {
    let s = ctx.sheet;
    let open = ctx.st.craft_tab;
    p.spawn(Node { column_gap: Val::Px(4.0), row_gap: Val::Px(4.0), flex_wrap: FlexWrap::Wrap, flex_shrink: 0.0, ..default() }).with_children(|t| {
        for c in crafts::CRAFTS.into_iter().chain([BASICS]) {
            tab(t, pretty(c), c == open, Action::CraftTab(c));
        }
    });
    let have = crafts::skill_of(s, open);
    row(p, |r| {
        if open == BASICS {
            text(r, "Things anyone can make", 13.0, GOLD);
        } else {
            text(r, format!("{} {have} of {}", pretty(open), simw::PROFESSION_CAP), 13.0, GOLD);
        }
        button(r, if ctx.st.craft_ready { "Show all" } else { "Only what I can make" }, Action::CraftReady, TEXT);
    });
    if open != BASICS {
        super::bar(p, have as f32 / simw::PROFESSION_CAP as f32, GOLD);
    }
    let (recs, hidden) = shown(list(s, open), have, ctx.st.craft_ready);
    if recs.is_empty() {
        text(p, "Nothing here you can make right now. Ore veins, herbs, fibre plants and fishing pools are marked on the minimap; hides and meat come from beasts.", 12.0, TEXT_DIM);
    }
    for rec in &recs {
        card(p, |c| {
            row(c, |r| {
                r.spawn((
                    Node { align_items: AlignItems::Center, column_gap: Val::Px(8.0), flex_shrink: 1.0, ..default() },
                    Interaction::default(),
                    Blocks,
                    Tip(bags::item_tip(s, rec.id, Some(super::Win::Crafting))),
                ))
                .with_children(|l| {
                    crate::itemicon::spawn(l, rec.id, 38.0);
                    l.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|t| {
                        let name = if rec.count > 1 { format!("{} x{}", pretty(rec.id), rec.count) } else { pretty(rec.id) };
                        text(t, name, 13.0, layout::rarity_color(durability::rarity_of(rec.id)));
                        t.spawn(Node { column_gap: Val::Px(10.0), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|n| {
                            for (item, held, need) in &rec.needs {
                                text(n, format!("{} {held}/{need}", pretty(item)), 11.0, if held >= need { GOOD } else { TEXT_DIM });
                            }
                        });
                    });
                });
                match rec.skill {
                    Some((k, n, false)) => {
                        r.spawn(Node { flex_shrink: 0.0, ..default() })
                            .with_children(|b| text(b, format!("{} {n}", pretty(k)), 11.0, BAD));
                    }
                    _ if rec.makes == 0 => {
                        r.spawn(Node { flex_shrink: 0.0, ..default() })
                            .with_children(|b| text(b, "Need makings", 11.0, TEXT_DIM));
                    }
                    _ => {
                        r.spawn(Node { column_gap: Val::Px(4.0), flex_shrink: 0.0, ..default() }).with_children(|b| {
                            let make = |n: usize| Action::Send(vec![ClientMsg::Craft { recipe: rec.id.to_string() }; n]);
                            button(b, "Make", make(1), GOLD);
                            if rec.makes > 1 {
                                let n = rec.makes.min(10);
                                button(b, format!("Make {n}"), make(n), TEXT);
                            }
                        });
                    }
                }
            });
        });
    }
    if hidden > 0 && !ctx.st.craft_ready {
        text(p, format!("{hidden} more recipes open as your skill grows."), 11.0, TEXT_DIM);
    }
    let gather: Vec<String> = crafts::GATHERING.iter().map(|g| format!("{} {}", pretty(g), s.professions.get(*g).copied().unwrap_or(0))).collect();
    text(p, format!("Gathering: {}", gather.join("   ")), 11.0, TEXT_DIM);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_recipe_is_on_exactly_one_tab() {
        let s = simw::new_character("Tester");
        let n: usize = crafts::CRAFTS.iter().map(|c| list(&s, c).len()).sum();
        assert_eq!(n, crafts::recipes().len());
        assert_eq!(list(&s, BASICS).len(), simw::RECIPES.len());
    }

    #[test]
    fn makings_and_skill_decide_what_can_be_made() {
        let mut s = simw::new_character("Tester");
        s.inventory.clear();
        let first = |s: &CharacterSheet| list(s, "smithing").into_iter().next().unwrap();
        assert_eq!(first(&s).makes, 0);
        let r = first(&s);
        for (i, _, n) in &r.needs {
            s.inventory.extend(vec![i.to_string(); n * 3]);
        }
        let now = first(&s);
        assert_eq!(now.makes, 3);
        assert!(now.lesson > 0 && now.skill.unwrap().2);
        let last = list(&s, "smithing").pop().unwrap();
        assert_eq!((last.makes, last.skill.unwrap().2), (0, false), "the hardest piece is out of reach");
        let (keep, hidden) = shown(list(&s, "smithing"), 1, false);
        assert!(hidden > 0 && keep.iter().all(|r| r.skill.unwrap().1 <= 61));
        assert_eq!(shown(list(&s, "smithing"), 1, true).0.len(), 1);
    }
}
