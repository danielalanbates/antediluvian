// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Bank window: the vault beside your bags, gold in and out, and the
//! stable for mounts. The server checks that you stand at an inn.

use antediluvia_protocol::ClientMsg;
use bevy::prelude::*;

use super::{bags, button, row, text, Action, Ctx, BAD, GOLD, TEXT, TEXT_DIM};

/// Items the vault holds.
pub const VAULT: usize = 60;

/// Amounts offered by the gold buttons, no more than `have`.
pub fn gold_steps(have: u32) -> Vec<u32> {
    let mut v: Vec<u32> = [10, 100, 1000].into_iter().filter(|n| *n < have).collect();
    if have > 0 {
        v.push(have);
    }
    v
}

fn send(m: ClientMsg) -> Action {
    Action::Send(vec![m])
}

pub(crate) fn build(p: &mut ChildBuilder, ctx: &Ctx) {
    let s = ctx.sheet;
    row(p, |r| {
        text(r, "Vault", 13.0, GOLD);
        text(r, format!("{} / {VAULT} items", s.bank.len()), 12.0, if s.bank.len() >= VAULT { BAD } else { TEXT_DIM });
    });
    bags::grid(p, &bags::stacks(&s.bank), 16, |g, item, n| {
        let take = || send(ClientMsg::BankWithdraw { item: item.to_string() });
        let tip = bags::item_tip(s, item, Some(super::Win::Bank)).replace("Right-click: store", "Click: take out");
        bags::slot(g, s, item, n, false, Some(take()), Some(take()), tip);
    });
    text(p, "Bags", 13.0, GOLD);
    bags::grid(p, &bags::stacks(&s.inventory), 8, |g, item, n| {
        let put = || send(ClientMsg::BankDeposit { item: item.to_string() });
        let tip = bags::item_tip(s, item, Some(super::Win::Bank)).replace("Right-click: store", "Click: store");
        bags::slot(g, s, item, n, false, Some(put()), Some(put()), tip);
    });
    for (label, have, sign) in [("In your purse", s.gold, 1i64), ("In the vault", s.bank_gold, -1)] {
        row(p, |r| {
            text(r, format!("{label}: {have} gold"), 12.0, GOLD);
            r.spawn(Node { column_gap: Val::Px(4.0), ..default() }).with_children(|b| {
                for n in gold_steps(have) {
                    let verb = if sign > 0 { "Store" } else { "Take" };
                    let amount = if n == have { "all".to_string() } else { n.to_string() };
                    button(b, format!("{verb} {amount}"), send(ClientMsg::BankGold { amount: n as i64 * sign }), TEXT);
                }
            });
        });
    }
    let mounts: Vec<&String> = s.inventory.iter().filter(|i| i.starts_with("mount:")).collect();
    if !mounts.is_empty() || !s.stable.is_empty() {
        text(p, "Stable", 13.0, GOLD);
        for (item, stabled) in s.stable.iter().map(|i| (i, true)).chain(mounts.into_iter().map(|i| (i, false))) {
            row(p, |r| {
                text(r, super::pretty(item.trim_start_matches("mount:")), 12.0, TEXT);
                let item = item.clone();
                if stabled {
                    button(r, "Take out", send(ClientMsg::Unstable { item }), TEXT);
                } else {
                    button(r, "Leave at the stable", send(ClientMsg::Stable { item }), TEXT);
                }
            });
        }
    }
    text(p, "The vault opens only while you stand at an inn.", 11.0, TEXT_DIM);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gold_buttons_never_offer_more_than_you_have() {
        assert!(gold_steps(0).is_empty());
        assert_eq!(gold_steps(7), [7]);
        assert_eq!(gold_steps(100), [10, 100]);
        assert_eq!(gold_steps(2500), [10, 100, 1000, 2500]);
    }
}
