// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Parcels: send an item or gold to any character by mail, or hand it to
//! someone standing near you. Names are picked from the people you know and
//! the people you can see, so nothing has to be typed.

use antediluvia_protocol::{ClientMsg, EntityKind};
use antediluvia_sim::durability;
use bevy::prelude::*;

use super::{button, card, layout, pretty, row, tab, text, Action, Ctx, WinState, GOLD, GOOD, TEXT, TEXT_DIM};

/// What is being sent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parcel {
    pub to: Option<String>,
    pub item: Option<String>,
    pub gold: u32,
    /// Hand it over now instead of mailing it.
    pub give: bool,
}

/// People offered as recipients: those nearby when giving; friends, party,
/// guild and people seen when mailing. Never yourself, never twice.
pub fn people(st: &WinState, party: &[String], me: &str, give: bool) -> Vec<String> {
    let near = st.blips.iter().filter(|b| b.kind == EntityKind::Player).filter_map(|b| b.name.clone());
    let mut all: Vec<String> = Vec::new();
    if !give {
        all.extend(st.friends.iter().map(|f| f.name.clone()));
        all.extend(party.iter().cloned());
        all.extend(st.raid.iter().cloned());
        all.extend(st.guild_members.iter().cloned());
    }
    all.extend(near);
    if !give {
        all.extend(st.who.iter().map(|w| w.name.clone()));
    }
    let mut out: Vec<String> = Vec::new();
    for n in all {
        if !n.eq_ignore_ascii_case(me) && !out.iter().any(|x| x.eq_ignore_ascii_case(&n)) {
            out.push(n);
        }
    }
    out.truncate(24);
    out
}

/// The messages that send a parcel, or what it still lacks.
pub fn messages(p: &Parcel) -> Result<Vec<ClientMsg>, &'static str> {
    let Some(to) = p.to.clone() else { return Err("Choose who it is for.") };
    if p.item.is_none() && p.gold == 0 {
        return Err("Add an item or some gold.");
    }
    if !p.give {
        return Ok(vec![ClientMsg::MailSend { to, item: p.item.clone(), gold: p.gold }]);
    }
    let mut v = Vec::new();
    if let Some(item) = p.item.clone() {
        v.push(ClientMsg::TradeGive { player: to.clone(), item });
    }
    if p.gold > 0 {
        v.push(ClientMsg::TradeGold { player: to, amount: p.gold });
    }
    Ok(v)
}

pub(crate) fn build(p: &mut ChildBuilder, ctx: &Ctx) {
    let s = ctx.sheet;
    let parcel = &ctx.st.parcel;
    p.spawn(Node { column_gap: Val::Px(4.0), ..default() }).with_children(|t| {
        tab(t, "Send by mail", !parcel.give, Action::ParcelGive(false));
        tab(t, "Hand over nearby", parcel.give, Action::ParcelGive(true));
    });
    card(p, |c| {
        row(c, |r| match &parcel.item {
            Some(item) => {
                r.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(8.0), ..default() }).with_children(|l| {
                    crate::itemicon::spawn(l, item, 34.0);
                    text(l, pretty(item), 13.0, layout::rarity_color(durability::rarity_of(item)));
                });
                button(r, "Remove", Action::Unwrap, TEXT_DIM);
            }
            None => text(r, format!("No item. Right-click one in your bags ({}) to add it.", crate::options::key_label(KeyCode::KeyB)), 12.0, TEXT_DIM),
        });
        row(c, |r| {
            text(r, format!("Gold: {} of {}", parcel.gold, s.gold), 12.0, GOLD);
            r.spawn(Node { column_gap: Val::Px(3.0), ..default() }).with_children(|b| {
                for d in [-100i64, -10, -1, 1, 10, 100] {
                    button(b, format!("{d:+}"), Action::ParcelGold(d), TEXT);
                }
            });
        });
    });
    text(p, if parcel.give { "To (people near you)" } else { "To" }, 12.0, TEXT_DIM);
    let list = people(ctx.st, ctx.party, &s.name, parcel.give);
    if list.is_empty() {
        let why = if parcel.give {
            "Nobody is close enough. Walk up to them first."
        } else {
            "No names yet. Friends, guildmates and people you meet appear here. You can also type /mail NAME ITEM."
        };
        text(p, why, 12.0, TEXT_DIM);
    }
    p.spawn(Node { column_gap: Val::Px(4.0), row_gap: Val::Px(4.0), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|t| {
        for n in list {
            let on = parcel.to.as_deref() == Some(n.as_str());
            tab(t, n.clone(), on, Action::ParcelTo(n));
        }
    });
    row(p, |r| match messages(parcel) {
        Ok(_) => {
            let verb = if parcel.give { "Hand it over" } else { "Send" };
            text(r, format!("For {}", parcel.to.as_deref().unwrap_or("")), 12.0, GOOD);
            button(r, verb, Action::ParcelSend, GOLD);
        }
        Err(why) => text(r, why, 12.0, TEXT_DIM),
    });
    row(p, |r| {
        text(r, "Mail waiting for you is handed over at any inn.", 11.0, TEXT_DIM);
        button(r, "Collect mail", Action::Send(vec![ClientMsg::MailCheck]), TEXT);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::Blip;

    #[test]
    fn recipients_are_known_people_and_never_yourself() {
        let mut st = WinState::default();
        let blip = |kind, name: &str| Blip { id: 0, kind, x: 0.0, y: 0.0, name: Some(name.into()), alive: true, dot: None };
        st.blips = vec![blip(EntityKind::Player, "Naamah"), blip(EntityKind::Enemy, "Wolf"), blip(EntityKind::Player, "Me")];
        st.guild_members = vec!["me".into(), "Jubal".into(), "naamah".into()];
        assert_eq!(people(&st, &["Adah".into()], "Me", false), ["Adah", "Jubal", "naamah"]);
        assert_eq!(people(&st, &["Adah".into()], "Me", true), ["Naamah"], "handing over needs them near");
    }

    #[test]
    fn a_parcel_needs_a_name_and_something_inside() {
        let mut p = Parcel::default();
        assert!(messages(&p).is_err());
        p.to = Some("Jubal".into());
        assert!(messages(&p).is_err());
        p.gold = 5;
        assert!(matches!(messages(&p).unwrap()[..], [ClientMsg::MailSend { gold: 5, item: None, .. }]));
        p.item = Some("bread".into());
        p.give = true;
        assert!(matches!(messages(&p).unwrap()[..], [ClientMsg::TradeGive { .. }, ClientMsg::TradeGold { amount: 5, .. }]));
    }
}
