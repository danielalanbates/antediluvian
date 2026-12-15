// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Bags (B): the inventory as a slot grid. Border and name take the item's
//! rarity colour, worn gear shows its durability, hovering shows a tooltip
//! and a right-click uses or equips the item (or sells it while the vendor
//! window is open, as in the classics).

use antediluvia_protocol::{CharacterSheet, ClientMsg};
use antediluvia_sim::{durability, economy, world as simw};
use bevy::prelude::*;

use super::{layout, pretty, text, Action, Blocks, Ctx, RightAction, Tip, Win, GOLD, INSET, TEXT, TEXT_DIM};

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

/// Most characters per word on a bag slot (UI-13).
const WORD_MAX: usize = 7;

fn shorten(w: &str) -> String {
    if w.chars().count() <= WORD_MAX {
        w.to_string()
    } else {
        w.chars().take(WORD_MAX - 1).collect::<String>() + "."
    }
}

/// Bag-slot label (UI-13): at most two lines of at most seven characters
/// ("Enchanted Bronze Blade" -> "Enchan." / "Blade"). Small words go first
/// when a name has more than two; the tooltip carries the full name.
pub fn short_label(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let words: Vec<&str> = if words.len() > 2 {
        let kept: Vec<&str> =
            words.iter().copied().filter(|w| !matches!(w.to_lowercase().as_str(), "of" | "the" | "a" | "an")).collect();
        match kept.len() {
            0 | 1 => words.clone(),
            n => vec![kept[0], kept[n - 1]],
        }
    } else {
        words
    };
    words.iter().take(2).map(|w| shorten(w)).collect::<Vec<_>>().join("\n")
}

/// Corner glyph for what kind of thing an item is: the gear slot it fills,
/// a mount, something to use, a key item; plain materials get none.
pub fn slot_glyph(item: &str) -> &'static str {
    if let Some(d) = simw::item_def(item) {
        return match d.slot {
            "weapon" => "Wpn",
            "chest" => "Chst",
            "head" => "Head",
            "neck" => "Neck",
            "back" => "Back",
            "wrist" => "Wrst",
            "legs" => "Legs",
            "finger" => "Ring",
            _ => "Gear",
        };
    }
    if item.starts_with("mount:") {
        "Mnt"
    } else if simw::CONSUMABLES.contains(&item) {
        "Use"
    } else if simw::KEY_ITEMS.contains(&item) {
        "Key"
    } else {
        ""
    }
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
    } else if simw::CONSUMABLES.contains(&item) {
        Some(("use", ClientMsg::UseItem { item: item.to_string() }))
    } else {
        None
    }
}

/// Which trading window a right-click in the bags serves: the vendor or the
/// auction house, whichever is on top; `None` when neither is open.
pub fn trade_mode(open: &[Win]) -> Option<Win> {
    open.iter().rev().find(|w| matches!(w, Win::Vendor | Win::Auction)).copied()
}

/// Right-click on a bag item: sell (vendor on top), list (auction house on
/// top), else use or equip.
pub fn right_click(item: &str, mode: Option<Win>) -> Option<(&'static str, Action)> {
    match mode {
        Some(Win::Auction) => super::auction::listable(item).then(|| ("list", Action::AhDraft(item.to_string()))),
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
        let max = durability::max_durability(item);
        if max > 0 {
            let cur = durability::current(sheet, item);
            lines.push(if cur == 0 { format!("Durability 0 / {max} - BROKEN") } else { format!("Durability {cur} / {max}") });
        }
    } else if simw::CONSUMABLES.contains(&item) {
        lines.push("Consumable".into());
    } else if simw::KEY_ITEMS.contains(&item) {
        lines.push("Key item".into());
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

pub(crate) fn build(p: &mut ChildBuilder, ctx: &Ctx) {
    let sheet = ctx.sheet;
    let mode = trade_mode(&ctx.st.open);
    let stacks = stacks(&sheet.inventory);
    let slots = layout::bag_slots(stacks.len(), COLS, 4);
    p.spawn(Node {
        flex_direction: FlexDirection::Row,
        flex_wrap: FlexWrap::Wrap,
        column_gap: Val::Px(4.0),
        row_gap: Val::Px(4.0),
        ..default()
    })
    .with_children(|grid| {
        for i in 0..slots {
            let node = Node {
                width: Val::Px(SLOT),
                height: Val::Px(SLOT),
                border: UiRect::all(Val::Px(2.0)),
                padding: UiRect::all(Val::Px(1.0)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                overflow: Overflow::clip(),
                ..default()
            };
            let Some((item, n)) = stacks.get(i) else {
                grid.spawn((node, BackgroundColor(INSET), BorderColor(Color::srgb(0.22, 0.22, 0.26))));
                continue;
            };
            let color = layout::rarity_color(durability::rarity_of(item));
            let max = durability::max_durability(item);
            let cur = durability::current(sheet, item);
            let mut slot = grid.spawn((
                Button,
                node,
                BackgroundColor(INSET),
                BorderColor(color),
                Blocks,
                Tip(item_tip(sheet, item, mode)),
            ));
            if let Some((_, action)) = right_click(item, mode) {
                slot.insert(RightAction(action));
            }
            slot.with_children(|s| {
                s.spawn((Text::new(short_label(&pretty(item))), TextFont { font_size: 9.0, ..default() }, TextColor(color)));
                // What kind of thing it is, in the top-right corner.
                let glyph = slot_glyph(item);
                if !glyph.is_empty() {
                    s.spawn((
                        Text::new(glyph),
                        TextFont { font_size: 8.0, ..default() },
                        TextColor(TEXT_DIM),
                        Node { position_type: PositionType::Absolute, right: Val::Px(1.0), bottom: Val::Px(0.0), ..default() },
                    ));
                }
                let foot = match (*n > 1, max > 0) {
                    (true, _) => format!("x{n}"),
                    (false, true) => format!("{}%", cur * 100 / max),
                    _ => String::new(),
                };
                let foot_color = if *n > 1 { TEXT } else { layout::wear_color(cur, max) };
                s.spawn((Text::new(foot), TextFont { font_size: 10.0, ..default() }, TextColor(foot_color)));
            });
        }
    });
    super::row(p, |r| {
        text(r, format!("{} gold", sheet.gold), 13.0, GOLD);
        let (line, warn) = fill_line(sheet.inventory.len(), simw::inv_cap(sheet));
        text(r, line, 12.0, if warn { super::BAD } else { TEXT_DIM });
    });
    text(
        p,
        match mode {
            Some(Win::Vendor) => "Right-click an item to sell it.",
            Some(Win::Auction) => "Right-click an item to list it on the auction house.",
            _ => "Right-click: use or equip. Hover for details.",
        },
        11.0,
        TEXT_DIM,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UI-13: names fit a slot in two short lines; the corner says what kind
    /// of item it is; the footer warns when the bags are nearly full.
    #[test]
    fn slot_labels_glyphs_and_fill() {
        assert_eq!(short_label("Enchanted Bronze Blade"), "Enchan.\nBlade");
        assert_eq!(short_label("Ring of the Dreamer"), "Ring\nDreamer");
        assert_eq!(short_label("Bread"), "Bread");
        assert_eq!(short_label("Healing Potion"), "Healing\nPotion");
        assert_eq!(short_label("Hearthstone"), "Hearth.");
        for line in short_label("Amulet Of The Unbound").lines() {
            assert!(line.chars().count() <= 7, "{line}");
        }
        assert_eq!(slot_glyph("bronze_sword"), "Wpn");
        assert_eq!(slot_glyph("hide_vest"), "Chst");
        assert_eq!(slot_glyph("bread"), "Use");
        assert_eq!(slot_glyph("gate_token"), "Key");
        assert_eq!(slot_glyph("wolf_pelt"), "");
        assert_eq!(fill_line(10, 40), ("10 / 40 items".to_string(), false));
        assert!(fill_line(37, 40).1);
        assert!(fill_line(45, 40).1, "over the cap still warns");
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
