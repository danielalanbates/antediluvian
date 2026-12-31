// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Bags (B): the inventory as a slot grid. Border and name take the item's
//! rarity colour, worn gear shows its durability, hovering shows a tooltip
//! and a right-click uses or equips the item (or sells it while the vendor
//! window is open, as in the classics).

use antediluvia_protocol::{CharacterSheet, ClientMsg};
use antediluvia_sim::{crafts, durability, economy, world as simw};
use bevy::prelude::*;

use super::{button, card, layout, pretty, row, text, Action, Blocks, Ctx, RightAction, Tip, Win, WinAction, GOLD, INSET, TEXT, TEXT_DIM};

const COLS: usize = 6;
const SLOT: f32 = 48.0;

/// Collapse the flat inventory into stacks, keeping first-seen order.
pub fn stacks(inv: &[String]) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = Vec::new();
    for it in inv {
        match out.iter_mut().find(|(i, _)| i == it) {
            Some((_, n)) => *n += 1,
            None => out.push((it.clone(), 1)),
        }
    }
    out
}

/// Bag order by kind (worn gear, food and draughts, makings, the rest),
/// best first within each: what the Sort button shows. Only the view
/// changes; the bags themselves keep their order.
pub fn sort_stacks(v: &mut [(String, u32)]) {
    let kind = |i: &str| -> u8 {
        if simw::item_def(i).is_some() {
            0
        } else if i == "hearthstone" {
            1
        } else if crafts::is_consumable(i) {
            2
        } else if simw::KEY_ITEMS.contains(&i) || i.starts_with("mount:") {
            3
        } else {
            4
        }
    };
    let sub = |i: &str| crafts::item(i).map(|x| x.kind).unwrap_or("");
    v.sort_by(|(a, _), (b, _)| {
        kind(a)
            .cmp(&kind(b))
            .then_with(|| if kind(a) == 4 { sub(a).cmp(sub(b)) } else { std::cmp::Ordering::Equal })
            .then_with(|| (durability::rarity_of(b) as u8).cmp(&(durability::rarity_of(a) as u8)))
            .then_with(|| a.cmp(b))
    });
}

/// Footer "n / cap items", and whether to warn (three or fewer free).
pub fn fill_line(items: usize, cap: usize) -> (String, bool) {
    (format!("{items} / {cap} items"), cap.saturating_sub(items) <= 3)
}

/// What a right-click does with an item.
pub fn item_action(item: &str, vendor_open: bool) -> Option<(&'static str, ClientMsg)> {
    if vendor_open {
        return economy::sell_price(item).map(|_| ("sell", ClientMsg::Sell { item: item.to_string() }));
    }
    if simw::item_def(item).is_some() {
        Some(("equip", ClientMsg::Equip { item: item.to_string() }))
    } else if crafts::is_consumable(item) {
        Some(("use", ClientMsg::UseItem { item: item.to_string() }))
    } else {
        None
    }
}

/// Which trading window a right-click in the bags serves: the vendor, the
/// auction house, the bank or the mail, whichever is on top; `None` when
/// none is open.
pub fn trade_mode(open: &[Win]) -> Option<Win> {
    open.iter().rev().find(|w| matches!(w, Win::Vendor | Win::Auction | Win::Bank | Win::Mail | Win::Swap)).copied()
}

/// Right-click on a bag item: sell (vendor on top), list (auction house on
/// top), store (bank), wrap (mail), else use or equip.
pub fn right_click(item: &str, mode: Option<Win>) -> Option<(&'static str, Action)> {
    match mode {
        Some(Win::Auction) => super::auction::listable(item).then(|| ("list", Action::AhDraft(item.to_string()))),
        Some(Win::Bank) => Some(("store", Action::Send(vec![ClientMsg::BankDeposit { item: item.to_string() }]))),
        Some(Win::Mail) => (item != "hearthstone").then(|| ("wrap", Action::Wrap(item.to_string()))),
        Some(Win::Swap) => (item != "hearthstone").then(|| ("offer", Action::Lay(super::swap::Lay::Add(item.to_string())))),
        m => item_action(item, m == Some(Win::Vendor)).map(|(verb, msg)| (verb, Action::Send(vec![msg]))),
    }
}

/// Multi-line tooltip for an item the character carries or wears; `mode`
/// is the open trading window, if any (see [`trade_mode`]).
pub fn item_tip(sheet: &CharacterSheet, item: &str, mode: Option<Win>) -> String {
    let rarity = durability::rarity_of(item);
    let mut lines = vec![pretty(item), pretty(rarity.as_str())];
    if let Some(d) = simw::item_def(item) {
        lines.push(format!("{} slot", pretty(d.slot)));
        // Content 0.8 gear has a level (B2-9): red while it is out of reach.
        if d.level > 1 {
            let req = format!("Requires level {}", d.level);
            lines.push(if sheet.level < d.level { format!("{}{req}", super::WARN) } else { req });
        }
        let mut stats = Vec::new();
        if d.melee != 0 {
            stats.push(format!("+{} melee", d.melee));
        }
        if d.spell != 0 {
            stats.push(format!("+{} spell", d.spell));
        }
        if d.hp != 0 {
            stats.push(format!("+{} health", d.hp));
        }
        if !stats.is_empty() {
            lines.push(stats.join("  "));
        }
        if let Some(set) = crafts::item(item).and_then(|i| i.set) {
            if let Some(k) = crafts::sets().iter().position(|x| x.id == set) {
                lines.push(format!("{} ({} worn)", crafts::sets()[k].name, crafts::worn_sets(sheet)[k]));
                for n in [2, 4, 6] {
                    let (now, before) = (crafts::set_step(crafts::sets()[k].level, n), crafts::set_step(crafts::sets()[k].level, n - 2));
                    let bits: Vec<String> = [(now.0 - before.0, "melee"), (now.1 - before.1, "spell"), (now.2 - before.2, "health")]
                        .iter()
                        .filter(|(v, _)| *v > 0)
                        .map(|(v, w)| format!("+{v} {w}"))
                        .collect();
                    lines.push(format!("  {n} pieces: {}", bits.join("  ")));
                }
            }
        }
        let max = durability::max_durability(item);
        if max > 0 {
            let cur = durability::current(sheet, item);
            lines.push(if cur == 0 { format!("Durability 0 / {max} - BROKEN") } else { format!("Durability {cur} / {max}") });
        }
    } else if crafts::is_consumable(item) {
        match crafts::item(item) {
            Some(i) => {
                let gives: Vec<String> = [(i.heal, "health"), (i.mana, "mana"), (i.stamina, "stamina"), (i.wake as i32, "wakefulness")]
                    .iter()
                    .filter(|(v, _)| *v > 0)
                    .map(|(v, w)| format!("+{v} {w}"))
                    .collect();
                if !gives.is_empty() {
                    lines.push(gives.join("  "));
                }
                lines.extend(crafts::effect_line(i));
            }
            None => lines.push("Consumable".into()),
        }
    } else if simw::KEY_ITEMS.contains(&item) {
        lines.push("Key item".into());
    } else if let Some(i) = crafts::item(item) {
        // What a material is for: the crafts that ask for it.
        let mut by: Vec<&str> = crafts::recipes().iter().filter(|r| r.inputs.iter().any(|(x, _)| *x == i.id)).map(|r| r.skill).collect();
        by.dedup();
        by.sort_unstable();
        by.dedup();
        if !by.is_empty() {
            lines.push(format!("Used in {}", by.join(", ")));
        }
    }
    if let Some(p) = economy::sell_price(item) {
        lines.push(format!("Sells for {p} gold"));
    }
    match right_click(item, mode) {
        Some((verb, _)) => lines.push(format!("Right-click to {verb}")),
        None if mode == Some(Win::Vendor) => lines.push("The innkeeper will not buy this".into()),
        None if mode == Some(Win::Auction) => lines.push("Not for the auction house".into()),
        None => {}
    }
    // The id chat commands take (they also accept the name as shown).
    lines.push(format!("id: {item}"));
    lines.join("\n")
}

/// One square of a bag-like grid: the item's picture framed in its rarity
/// colour, the stack count or the wear in the corner.
pub(crate) fn slot(grid: &mut ChildBuilder, sheet: &CharacterSheet, item: &str, n: u32, picked: bool, left: Option<Action>, right: Option<Action>, tip: String) {
    let color = layout::rarity_color(durability::rarity_of(item));
    let max = durability::max_durability(item);
    let cur = durability::current(sheet, item);
    let mut s = grid.spawn((
        Button,
        Node {
            width: Val::Px(SLOT),
            height: Val::Px(SLOT),
            border: UiRect::all(Val::Px(2.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(if picked { super::BTN_HOVER } else { INSET }),
        BorderColor(if picked { GOLD } else { color.with_alpha(0.75) }),
        Blocks,
        Tip(tip),
    ));
    if let Some(a) = left {
        s.insert(WinAction(a));
    }
    if let Some(a) = right {
        s.insert(RightAction(a));
    }
    s.with_children(|s| {
        crate::itemicon::spawn(s, item, SLOT - 6.0);
        let foot = match (n > 1, max > 0 && cur < max) {
            (true, _) => n.to_string(),
            (false, true) => format!("{}%", cur * 100 / max),
            _ => return,
        };
        let foot_color = if n > 1 { TEXT } else { layout::wear_color(cur, max) };
        s.spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(1.0),
                bottom: Val::Px(0.0),
                padding: UiRect::horizontal(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.02, 0.04, 0.78)),
        ))
        .with_children(|b| text(b, foot, 11.0, foot_color));
    });
}

/// An empty square.
fn hollow(grid: &mut ChildBuilder) {
    grid.spawn((
        Node { width: Val::Px(SLOT), height: Val::Px(SLOT), border: UiRect::all(Val::Px(2.0)), ..default() },
        BackgroundColor(INSET),
        BorderColor(Color::srgb(0.22, 0.22, 0.26)),
    ));
}

/// A wrapping grid of squares, padded with empty ones to `least`.
pub(crate) fn grid(p: &mut ChildBuilder, stacks: &[(String, u32)], least: usize, mut each: impl FnMut(&mut ChildBuilder, &str, u32)) {
    p.spawn(Node {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        column_gap: Val::Px(4.0),
        row_gap: Val::Px(4.0),
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|g| {
        for i in 0..layout::bag_slots(stacks.len(), COLS, least.div_ceil(COLS)) {
            match stacks.get(i) {
                Some((item, n)) => each(g, item, *n),
                None => hollow(g),
            }
        }
    });
}

pub(crate) fn build(p: &mut ChildBuilder, ctx: &Ctx) {
    let sheet = ctx.sheet;
    let mode = trade_mode(&ctx.st.open);
    let mut stacks = stacks(&sheet.inventory);
    if ctx.st.bag_sort {
        sort_stacks(&mut stacks);
    }
    let pick = ctx.st.bag_pick.as_deref().filter(|i| sheet.inventory.iter().any(|x| x == i));
    grid(p, &stacks, 24, |g, item, n| {
        let right = right_click(item, mode).map(|(_, a)| a);
        slot(g, sheet, item, n, pick == Some(item), Some(Action::BagPick(item.to_string())), right, item_tip(sheet, item, mode));
    });
    // The picked item: its name and everything that can be done with it, so
    // touch screens and one-button mice miss nothing.
    if let Some(item) = pick {
        card(p, |c| {
            row(c, |r| {
                r.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(6.0), ..default() }).with_children(|l| {
                    crate::itemicon::spawn(l, item, 26.0);
                    text(l, pretty(item), 13.0, layout::rarity_color(durability::rarity_of(item)));
                });
            });
            c.spawn(Node { column_gap: Val::Px(5.0), row_gap: Val::Px(4.0), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|r| {
                if let Some((verb, action)) = right_click(item, mode) {
                    button(r, pretty(verb), action, GOLD);
                }
                if mode != Some(Win::Mail) && item != "hearthstone" {
                    button(r, "Give or mail", Action::Wrap(item.to_string()), TEXT);
                }
            });
        });
    }
    row(p, |r| {
        text(r, format!("{} gold", sheet.gold), 13.0, GOLD);
        let (line, warn) = fill_line(sheet.inventory.len(), simw::inv_cap(sheet));
        text(r, line, 12.0, if warn { super::BAD } else { TEXT_DIM });
        button(r, if ctx.st.bag_sort { "Unsort" } else { "Sort" }, Action::BagSort, TEXT);
    });
    text(
        p,
        match mode {
            Some(Win::Vendor) => "Right-click an item to sell it.",
            Some(Win::Auction) => "Right-click an item to list it on the auction house.",
            Some(Win::Bank) => "Right-click an item to store it in the vault.",
            Some(Win::Mail) => "Right-click an item to wrap it for sending.",
            _ => "Right-click to use or equip. Click for more.",
        },
        11.0,
        TEXT_DIM,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The footer warns when the bags are nearly full.
    #[test]
    fn fill_line_warns_near_the_cap() {
        assert_eq!(fill_line(10, 40), ("10 / 40 items".to_string(), false));
        assert!(fill_line(37, 40).1);
        assert!(fill_line(45, 40).1, "over the cap still warns");
    }

    /// Sorting groups gear, draughts and makings and loses nothing.
    #[test]
    fn sorting_groups_by_kind() {
        let inv: Vec<String> =
            ["havilah_copper_ore", "minor_healing_draught", "bronze_sword", "havilah_copper_ore", "river_agate", "hearthstone"].iter().map(|s| s.to_string()).collect();
        let mut v = stacks(&inv);
        sort_stacks(&mut v);
        let ids: Vec<&str> = v.iter().map(|(i, _)| i.as_str()).collect();
        assert_eq!(ids, ["bronze_sword", "hearthstone", "minor_healing_draught", "river_agate", "havilah_copper_ore"]);
        assert_eq!(v[4].1, 2);
    }

    /// Crafted goods say what they do, set pieces what their suit adds.
    #[test]
    fn tooltips_explain_crafted_goods() {
        let s = antediluvia_sim::world::new_character("Tester");
        assert!(item_tip(&s, "minor_healing_draught", None).contains("health"));
        assert!(item_tip(&s, "minor_elixir_of_might", None).contains("more damage"));
        assert!(item_tip(&s, "havilah_copper_ore", None).contains("Used in"));
        let t = item_tip(&s, "gardeners_helm", None);
        assert!(t.contains("Gardener's Regalia (0 worn)") && t.contains("6 pieces:"), "{t}");
        assert!(matches!(right_click("bread", Some(Win::Bank)), Some(("store", _))));
        assert!(matches!(right_click("bread", Some(Win::Mail)), Some(("wrap", Action::Wrap(_)))));
    }

    #[test]
    fn stacks_keep_order_and_count() {
        let inv: Vec<String> = ["bread", "wolf_pelt", "bread", "bronze_sword", "bread"].iter().map(|s| s.to_string()).collect();
        assert_eq!(
            stacks(&inv),
            vec![("bread".to_string(), 3), ("wolf_pelt".to_string(), 1), ("bronze_sword".to_string(), 1)]
        );
        assert!(stacks(&[]).is_empty());
    }

    #[test]
    fn right_click_equips_gear_uses_food_and_sells_at_a_vendor() {
        assert!(matches!(item_action("bronze_sword", false), Some(("equip", ClientMsg::Equip { .. }))));
        assert!(matches!(item_action("bread", false), Some(("use", ClientMsg::UseItem { .. }))));
        assert!(item_action("gate_token", false).is_none());
        // With the vendor open, anything with a price sells instead.
        assert!(matches!(item_action("bread", true), Some(("sell", ClientMsg::Sell { .. }))));
    }

    #[test]
    fn tooltip_names_rarity_stats_and_wear() {
        let mut s = antediluvia_sim::world::new_character("Tester");
        s.inventory.push("bronze_sword".into());
        let tip = item_tip(&s, "bronze_sword", None);
        assert!(tip.starts_with("Bronze Sword\n"), "{tip}");
        assert!(tip.contains("Weapon slot") && tip.contains("+8 melee"), "{tip}");
        assert!(tip.contains("Durability") && tip.contains("Right-click to equip"), "{tip}");
        assert!(tip.ends_with("\nid: bronze_sword"), "{tip}");
        // A levelled piece says what level it needs, marked while too high.
        let high = antediluvia_sim::gear::pool().iter().map(|g| &g.def).find(|d| d.level > 5).expect("levelled gear");
        s.level = 1;
        let t = item_tip(&s, high.id, None);
        assert!(t.contains(&format!("{}Requires level {}", super::super::WARN, high.level)), "{t}");
        s.level = 60;
        let t = item_tip(&s, high.id, None);
        assert!(t.contains("Requires level") && !t.contains(super::super::WARN), "{t}");
        s.durability.insert("bronze_sword".into(), 0);
        assert!(item_tip(&s, "bronze_sword", None).contains("BROKEN"));
    }

    /// UI-01: with the auction house on top, a right-click drafts a listing;
    /// with the vendor on top it sells.
    #[test]
    fn right_click_follows_the_top_trading_window() {
        assert_eq!(trade_mode(&[Win::Bags]), None);
        assert_eq!(trade_mode(&[Win::Vendor, Win::Bags, Win::Auction]), Some(Win::Auction));
        assert_eq!(trade_mode(&[Win::Auction, Win::Vendor, Win::Bags]), Some(Win::Vendor));
        assert!(matches!(right_click("bread", Some(Win::Auction)), Some(("list", Action::AhDraft(i))) if i == "bread"));
        assert!(right_click("hearthstone", Some(Win::Auction)).is_none());
        assert!(matches!(right_click("bread", Some(Win::Vendor)), Some(("sell", _))));
        assert!(matches!(right_click("bread", None), Some(("use", _))));
        let s = antediluvia_sim::world::new_character("Tester");
        assert!(item_tip(&s, "bread", Some(Win::Auction)).contains("Right-click to list"));
    }
}
