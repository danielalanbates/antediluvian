// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Loot rolls: when the party finds something good, each member says need,
//! greed or pass before the time runs out.

use antediluvia_protocol::ClientMsg;
use antediluvia_sim::durability;
use bevy::prelude::*;

use super::{bags, bar, button, card, layout, pretty, row, text, Action, Blocks, Ctx, Tip, Win, WinState, GOLD, GOOD, TEXT, TEXT_DIM};

/// A roll waiting for an answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Roll {
    pub id: u32,
    pub item: String,
    pub left: f32,
    pub of: f32,
}

/// A roll opened (`secs` > 0) or settled.
pub fn on_roll(st: &mut WinState, id: u32, item: String, secs: u32) {
    st.rolls.retain(|r| r.id != id);
    if secs > 0 {
        st.rolls.push(Roll { id, item, left: secs as f32, of: secs as f32 });
        if !st.is_open(Win::Rolls) {
            st.open.insert(0, Win::Rolls); // never steals Escape's order
        }
    } else if st.rolls.is_empty() {
        st.close(Win::Rolls);
    }
    st.dirty = true;
}

/// Count the rolls down; whatever is not answered is a pass.
pub(crate) fn tick(time: Res<Time>, mut st: ResMut<WinState>) {
    if !st.rolls.is_empty() {
        step(&mut st, time.delta_secs());
    }
}

fn step(st: &mut WinState, dt: f32) {
    let mut changed = false;
    for r in &mut st.rolls {
        let before = r.left.ceil();
        r.left -= dt;
        changed |= r.left.ceil() != before;
    }
    st.rolls.retain(|r| r.left > 0.0);
    st.dirty |= changed;
    if st.rolls.is_empty() {
        st.close(Win::Rolls);
    }
}

pub(crate) fn build(p: &mut ChildBuilder, ctx: &Ctx) {
    if ctx.st.rolls.is_empty() {
        text(p, "Nothing to roll for. Rare finds are rolled for when you hunt in a party.", 12.0, TEXT_DIM);
    }
    for r in &ctx.st.rolls {
        card(p, |c| {
            c.spawn((
                Node { align_items: AlignItems::Center, column_gap: Val::Px(8.0), ..default() },
                Interaction::default(),
                Blocks,
                Tip(bags::item_tip(ctx.sheet, &r.item, Some(Win::Rolls))),
            ))
            .with_children(|l| {
                crate::itemicon::spawn(l, &r.item, 36.0);
                text(l, pretty(&r.item), 13.0, layout::rarity_color(durability::rarity_of(&r.item)));
            });
            bar(c, r.left / r.of.max(1.0), GOLD);
            row(c, |b| {
                let say = |choice: u8| Action::Roll(r.id, choice);
                button(b, "Need", say(2), GOOD);
                button(b, "Greed", say(1), GOLD);
                button(b, "Pass", say(0), TEXT);
                text(b, format!("{} s", r.left.ceil().max(0.0)), 12.0, TEXT_DIM);
            });
        });
    }
}

/// The answer to a roll, and the roll leaves the window.
pub fn answer(st: &mut WinState, id: u32, choice: u8) -> ClientMsg {
    st.rolls.retain(|r| r.id != id);
    st.dirty = true;
    if st.rolls.is_empty() {
        st.close(Win::Rolls);
    }
    ClientMsg::LootChoice { id, choice }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolls_open_count_down_and_close() {
        let mut st = WinState::default();
        on_roll(&mut st, 1, "bronze_sword".into(), 30);
        on_roll(&mut st, 2, "bread".into(), 5);
        assert!(st.is_open(Win::Rolls));
        step(&mut st, 6.0);
        assert_eq!(st.rolls.iter().map(|r| r.id).collect::<Vec<_>>(), [1], "time ran out on the bread");
        assert!(matches!(answer(&mut st, 1, 2), ClientMsg::LootChoice { id: 1, choice: 2 }));
        assert!(!st.is_open(Win::Rolls));
        on_roll(&mut st, 3, "bread".into(), 30);
        on_roll(&mut st, 3, "bread".into(), 0);
        assert!(st.rolls.is_empty() && !st.is_open(Win::Rolls), "settled by the others");
    }
}
