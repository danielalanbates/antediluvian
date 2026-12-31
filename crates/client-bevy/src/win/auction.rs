// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Auction house window (UI-01): every lot with its seller and price and a
//! Buy button, a Refresh button, and listing from the bags. Opens when the
//! server answers `AuctionBrowse` (`/ah`, or the Escape menu). With the
//! window open, right-clicking an item in the bags puts it on the listing
//! line with a default price and -/+ controls. Buying and listing work only
//! at an inn; the server checks that, the gold and the item.

use antediluvia_protocol::{AuctionListing, ClientMsg};
use antediluvia_sim::{durability, economy, world as simw};
use bevy::prelude::*;

use super::{button, card, layout, pretty, row, text, Action, Ctx, BAD, GOLD, GOOD, TEXT, TEXT_DIM};

/// Lowest and highest price the server accepts.
pub const MIN_PRICE: u32 = 1;
pub const MAX_PRICE: u32 = 1_000_000;

/// Can this item go on the auction house? The hearthstone and key items
/// are not for sale (the server would take them; nobody means to).
pub fn listable(item: &str) -> bool {
    item != "hearthstone" && !simw::KEY_ITEMS.contains(&item)
}

/// Starting price for a new listing: the item's table worth (the seeded
/// lots sell at 90-140% of it), or 10 gold for anything the table lacks.
pub fn default_price(item: &str) -> u32 {
    economy::vendor_price(item).unwrap_or(10).clamp(MIN_PRICE, MAX_PRICE)
}

/// Price after a -/+ step, kept within what the server accepts.
pub fn step_price(price: u32, delta: i64) -> u32 {
    (price as i64 + delta).clamp(MIN_PRICE as i64, MAX_PRICE as i64) as u32
}

/// Display order: cheapest first within each item, items alphabetical.
pub fn sorted(listings: &[AuctionListing]) -> Vec<&AuctionListing> {
    let mut v: Vec<&AuctionListing> = listings.iter().collect();
    v.sort_by(|a, b| a.item.cmp(&b.item).then(a.price.cmp(&b.price)).then(a.id.cmp(&b.id)));
    v
}

/// What the Buy column shows for a lot: a Buy action, or why not.
pub fn buy_state(lot: &AuctionListing, me: &str, gold: u32) -> Result<Action, String> {
    if lot.seller.eq_ignore_ascii_case(me) {
        Err("yours".to_string())
    } else if gold < lot.price {
        Err("too dear".to_string())
    } else {
        Ok(Action::Send(vec![ClientMsg::AuctionBuy { id: lot.id }, ClientMsg::AuctionBrowse]))
    }
}

pub(crate) fn build(p: &mut ChildBuilder, ctx: &Ctx) {
    let s = ctx.sheet;
    let lots = ctx.st.auctions.as_deref().unwrap_or(&[]);
    row(p, |r| {
        text(r, format!("{} lots   Buying and listing work at an inn.", lots.len()), 12.0, TEXT_DIM);
        text(r, format!("{} gold", s.gold), 13.0, GOLD);
    });

    // ── Listing line ──
    match &ctx.st.ah_draft {
        Some((item, price)) => card(p, |c| {
            text(c, format!("List {}", pretty(item)), 13.0, layout::rarity_color(durability::rarity_of(item)));
            row(c, |r| {
                r.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(3.0), ..default() }).with_children(|b| {
                    button(b, "-10", Action::AhPrice(-10), TEXT);
                    button(b, "-1", Action::AhPrice(-1), TEXT);
                    text(b, format!(" {price} gold "), 13.0, GOLD);
                    button(b, "+1", Action::AhPrice(1), TEXT);
                    button(b, "+10", Action::AhPrice(10), TEXT);
                });
                r.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|b| {
                    button(b, "List", Action::AhList, GOOD);
                    button(b, "Cancel", Action::AhCancel, TEXT_DIM);
                });
            });
            text(c, format!("You receive {} gold when it sells (5% house cut).", economy::ah_cut(*price)), 11.0, TEXT_DIM);
        }),
        None => text(p, format!("To sell: right-click an item in your bags ({}) while this window is open.", crate::options::key_label(KeyCode::KeyB)), 11.0, TEXT_DIM),
    }

    // ── Lots ──
    card(p, |c| {
        if lots.is_empty() {
            text(c, "No lots listed. Press Refresh.", 12.0, TEXT_DIM);
        }
        for lot in sorted(lots) {
            row(c, |r| {
                let color = layout::rarity_color(durability::rarity_of(&lot.item));
                r.spawn((
                    Node { align_items: AlignItems::Center, column_gap: Val::Px(8.0), ..default() },
                    Interaction::default(),
                    super::Blocks,
                    super::Tip(super::bags::item_tip(s, &lot.item, Some(super::Win::Crafting))),
                ))
                .with_children(|l| {
                    crate::itemicon::spawn(l, &lot.item, 30.0);
                    l.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|t| {
                        text(t, pretty(&lot.item), 12.0, color);
                        text(t, format!("from {}  (lot {})", lot.seller, lot.id), 10.0, TEXT_DIM);
                    });
                });
                match buy_state(lot, &s.name, s.gold) {
                    Ok(action) => button(r, format!("Buy  {}g", lot.price), action, GOLD),
                    Err(why) => text(r, format!("{}g - {why}", lot.price), 11.0, if why == "yours" { TEXT_DIM } else { BAD }),
                }
            });
        }
    });
    row(p, |r| {
        text(r, "Lots refresh when you buy or list.", 11.0, TEXT_DIM);
        button(r, "Refresh", Action::Send(vec![ClientMsg::AuctionBrowse]), TEXT);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lot(id: i64, item: &str, seller: &str, price: u32) -> AuctionListing {
        AuctionListing { id, seller: seller.into(), item: item.into(), price }
    }

    #[test]
    fn buy_is_offered_only_when_affordable_and_not_ours() {
        let l = lot(3, "bronze_sword", "Alulim", 40);
        assert!(matches!(buy_state(&l, "Abel", 40), Ok(Action::Send(m)) if matches!(m[..], [ClientMsg::AuctionBuy { id: 3 }, ClientMsg::AuctionBrowse])));
        assert_eq!(buy_state(&l, "Abel", 39).err().as_deref(), Some("too dear"));
        assert_eq!(buy_state(&l, "alulim", 999).err().as_deref(), Some("yours"));
    }

    #[test]
    fn prices_default_to_worth_and_step_within_bounds() {
        assert_eq!(default_price("bread"), economy::vendor_price("bread").unwrap());
        assert_eq!(default_price("no_such_item"), 10);
        assert_eq!(step_price(5, -10), MIN_PRICE);
        assert_eq!(step_price(5, 10), 15);
        assert_eq!(step_price(MAX_PRICE, 10), MAX_PRICE);
    }

    #[test]
    fn lots_sort_by_item_then_price_and_key_items_stay_home() {
        let v = [lot(1, "hide_vest", "A", 9), lot(2, "bread", "B", 4), lot(3, "bread", "C", 2)];
        let ids: Vec<i64> = sorted(&v).iter().map(|l| l.id).collect();
        assert_eq!(ids, [3, 2, 1]);
        assert!(listable("bronze_sword"));
        assert!(!listable("hearthstone"));
        assert!(!listable("gate_token"));
    }
}
