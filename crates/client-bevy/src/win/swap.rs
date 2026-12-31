// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! The trade window: both sides lay out what they offer, and nothing changes
//! hands until both have agreed to exactly what is on the table. The ready
//! check of a party or raid lives here too, being the same kind of question.

use antediluvia_protocol::{CharacterSheet, ClientMsg, Offer, Swap};
use antediluvia_sim::together::{can_offer, SWAP_SLOTS};
use bevy::prelude::*;

use super::{bags, bar, button, card, row, text, Action, Ctx, Win, WinState, BAD, GOLD, GOOD, TEXT, TEXT_DIM};
use crate::net::NetTx;

/// Somebody asks whether we are ready.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub by: String,
    pub left: f32,
    pub of: f32,
}

/// The server's word on a trade: an ask (`rev` 0), a table, or its end.
pub fn on_swap(st: &mut WinState, deal: Swap) {
    st.dirty = true;
    if deal.with.is_empty() {
        st.swap = None;
        st.close(Win::Swap);
    } else {
        let asked = deal.rev == 0;
        st.swap = Some(deal);
        if asked && !st.is_open(Win::Swap) {
            st.open.insert(0, Win::Swap); // never steals Escape's order
        } else if !asked && !st.is_open(Win::Swap) {
            st.open(Win::Swap);
        }
    }
}

/// A ready check opened (`secs` > 0) or ended.
pub fn on_check(st: &mut WinState, by: String, secs: u32) {
    st.dirty = true;
    if secs == 0 {
        st.ready = None;
        st.close(Win::Ready);
        return;
    }
    st.ready = Some(Check { by, left: secs as f32, of: secs as f32 });
    if !st.is_open(Win::Ready) {
        st.open.insert(0, Win::Ready);
    }
}

/// Closing the window calls the trade off; a ready check runs out by itself.
pub(crate) fn tick(time: Res<Time>, mut st: ResMut<WinState>, session: Res<crate::Session>, tx: Res<NetTx>) {
    if st.swap.is_none() && st.ready.is_none() && st.lays.is_empty() {
        return;
    }
    for l in std::mem::take(&mut st.lays) {
        if let Some(m) = lay(&mut st, session.sheet.as_ref(), &l) {
            tx.send(m);
        }
    }
    if let Some(m) = step(&mut st, time.delta_secs()) {
        tx.send(m);
    }
}

fn step(st: &mut WinState, dt: f32) -> Option<ClientMsg> {
    if let Some(r) = &mut st.ready {
        let before = r.left.ceil();
        r.left -= dt;
        let (now, open) = (r.left, st.open.contains(&Win::Ready));
        st.dirty |= now.ceil() != before;
        if now <= 0.0 || !open {
            st.ready = None;
            st.close(Win::Ready);
        }
    }
    (st.swap.is_some() && !st.is_open(Win::Swap)).then(|| {
        st.swap = None;
        ClientMsg::SwapEnd
    })
}

/// A change to our own side of the table.
#[derive(Clone, Debug, PartialEq)]
pub enum Lay {
    Add(String),
    Take(usize),
    Gold(i64),
}

/// Our offer after `lay`, or `None` when it cannot be made.
pub fn relaid(sheet: &CharacterSheet, mine: &Offer, lay: &Lay) -> Option<Offer> {
    let mut o = Offer { agreed: false, ..mine.clone() };
    match lay {
        Lay::Add(item) if o.items.len() < SWAP_SLOTS && item != "hearthstone" => o.items.push(item.clone()),
        Lay::Add(_) => return None,
        Lay::Take(i) if *i < o.items.len() => {
            o.items.remove(*i);
        }
        Lay::Take(_) => return None,
        Lay::Gold(d) => o.gold = (o.gold as i64 + d).clamp(0, sheet.gold as i64) as u32,
    }
    (o != *mine && can_offer(sheet, &o.items, o.gold)).then_some(o)
}

/// Lay it on the table now, so quick clicks add up, and tell the server.
pub fn lay(st: &mut WinState, sheet: Option<&CharacterSheet>, lay: &Lay) -> Option<ClientMsg> {
    let (sheet, deal) = (sheet?, st.swap.as_mut().filter(|d| d.rev > 0)?);
    let offer = relaid(sheet, &deal.mine, lay)?;
    deal.mine = offer.clone();
    deal.theirs.agreed = false;
    st.dirty = true;
    Some(ClientMsg::SwapOffer { items: offer.items, gold: offer.gold })
}

/// One side of the table.
fn side(p: &mut ChildBuilder, ctx: &Ctx, who: &str, o: &Offer, ours: bool) {
    card(p, |c| {
        row(c, |r| {
            text(r, who.to_string(), 13.0, GOLD);
            text(r, if o.agreed { "agrees" } else { "still deciding" }, 12.0, if o.agreed { GOOD } else { TEXT_DIM });
        });
        let laid: Vec<(String, u32)> = o.items.iter().map(|i| (i.clone(), 1)).collect();
        let mut at = 0;
        bags::grid(c, &laid, SWAP_SLOTS, |g, item, _| {
            let take = ours.then(|| Action::Lay(Lay::Take(at)));
            let mut tip = bags::item_tip(ctx.sheet, item, Some(Win::Swap));
            if ours {
                tip.push_str("\nClick to take it back");
            }
            bags::slot(g, ctx.sheet, item, 1, false, take.clone(), take, tip);
            at += 1;
        });
        row(c, |r| {
            text(r, format!("{} gold", o.gold), 12.0, if o.gold > 0 { GOLD } else { TEXT_DIM });
            if ours {
                r.spawn(Node { column_gap: Val::Px(3.0), ..default() }).with_children(|b| {
                    for d in [-100i64, -10, -1, 1, 10, 100] {
                        button(b, format!("{d:+}"), Action::Lay(Lay::Gold(d)), TEXT);
                    }
                });
            }
        });
    });
}

pub(crate) fn build(p: &mut ChildBuilder, ctx: &Ctx) {
    let Some(deal) = &ctx.st.swap else {
        text(p, "Nobody is trading with you. Click a player near you and choose Trade.", 12.0, TEXT_DIM);
        return;
    };
    if deal.rev == 0 {
        text(p, format!("{} asks you to trade.", deal.with), 14.0, GOLD);
        row(p, |r| {
            button(r, "Trade", Action::Send(vec![ClientMsg::SwapAsk { player: deal.with.clone() }]), GOOD);
            button(r, "No, thank you", Action::Close(Win::Swap), TEXT);
        });
        return;
    }
    side(p, ctx, &format!("{} offers", deal.with), &deal.theirs, false);
    side(p, ctx, "You offer", &deal.mine, true);
    row(p, |r| {
        if deal.mine.agreed {
            text(r, format!("Waiting for {}", deal.with), 12.0, GOOD);
        } else {
            button(r, "Agree to this trade", Action::Send(vec![ClientMsg::SwapAgree { rev: deal.rev }]), GOOD);
        }
        button(r, "Call it off", Action::Close(Win::Swap), BAD);
    });
    text(p, "Click to offer. A change asks you both again.", 11.0, TEXT_DIM);
    let mut rest = ctx.sheet.inventory.clone();
    for i in &deal.mine.items {
        if let Some(at) = rest.iter().position(|r| r == i) {
            rest.remove(at);
        }
    }
    rest.retain(|i| i != "hearthstone");
    bags::grid(p, &bags::stacks(&rest), 12, |g, item, n| {
        let add = Some(Action::Lay(Lay::Add(item.to_string())));
        bags::slot(g, ctx.sheet, item, n, false, add.clone(), add, bags::item_tip(ctx.sheet, item, Some(Win::Swap)));
    });
}

pub(crate) fn build_ready(p: &mut ChildBuilder, ctx: &Ctx) {
    let Some(c) = &ctx.st.ready else { return };
    text(p, format!("{} asks: are you ready?", c.by), 14.0, GOLD);
    bar(p, c.left / c.of.max(1.0), GOLD);
    row(p, |r| {
        button(r, "I am ready", Action::Ready(true), GOOD);
        button(r, "Not yet", Action::Ready(false), BAD);
        text(r, format!("{} s", c.left.ceil().max(0.0)), 12.0, TEXT_DIM);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deal(rev: u32) -> Swap {
        Swap { with: "Adah".into(), rev, ..Default::default() }
    }

    #[test]
    fn an_ask_opens_and_closing_it_says_no() {
        let mut st = WinState::default();
        on_swap(&mut st, deal(0));
        assert!(st.is_open(Win::Swap) && step(&mut st, 0.1).is_none());
        st.close(Win::Swap);
        assert!(matches!(step(&mut st, 0.1), Some(ClientMsg::SwapEnd)));
        assert!(st.swap.is_none() && step(&mut st, 0.1).is_none(), "said once");
        on_swap(&mut st, deal(1));
        on_swap(&mut st, Swap::default());
        assert!(!st.is_open(Win::Swap) && step(&mut st, 0.1).is_none(), "over: nothing more to say");
    }

    #[test]
    fn the_table_holds_only_what_is_in_the_bags() {
        let mut s = antediluvia_sim::world::new_character("Me");
        s.inventory = vec!["bread".into(), "bread".into(), "hearthstone".into()];
        s.gold = 30;
        let mut st = WinState::default();
        assert!(lay(&mut st, Some(&s), &Lay::Gold(1)).is_none(), "no table yet");
        on_swap(&mut st, deal(1));
        let add = |i: &str| Lay::Add(i.into());
        assert!(lay(&mut st, Some(&s), &add("bread")).is_some());
        assert!(lay(&mut st, Some(&s), &add("bread")).is_some());
        assert!(lay(&mut st, Some(&s), &add("bread")).is_none(), "only two loaves");
        assert!(lay(&mut st, Some(&s), &add("hearthstone")).is_none());
        assert!(matches!(lay(&mut st, Some(&s), &Lay::Gold(100)), Some(ClientMsg::SwapOffer { gold: 30, items }) if items.len() == 2));
        assert!(lay(&mut st, Some(&s), &Lay::Gold(10)).is_none(), "nothing changed");
        assert!(matches!(lay(&mut st, Some(&s), &Lay::Take(0)), Some(ClientMsg::SwapOffer { items, .. }) if items.len() == 1));
        assert!(lay(&mut st, Some(&s), &Lay::Take(4)).is_none());
    }

    #[test]
    fn a_ready_check_counts_down_and_goes() {
        let mut st = WinState::default();
        on_check(&mut st, "Adah".into(), 2);
        assert!(st.is_open(Win::Ready));
        step(&mut st, 1.0);
        assert!(st.ready.is_some());
        step(&mut st, 1.5);
        assert!(st.ready.is_none() && !st.is_open(Win::Ready));
        on_check(&mut st, "Adah".into(), 30);
        on_check(&mut st, "Adah".into(), 0);
        assert!(st.ready.is_none());
    }
}
