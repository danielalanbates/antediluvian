// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Deeds window (J): long goals by page, each with its progress and reward,
//! and the titles they earn.

use antediluvia_protocol::{CharacterSheet, ClientMsg};
use antediluvia_sim::deeds::{self, Deed};
use bevy::prelude::*;

use super::{bar, button, card, row, tab, text, Action, Ctx, GOLD, GOOD, TEXT, TEXT_DIM};

/// A page's deeds: nearest to done first, finished ones last.
pub fn page(s: &CharacterSheet, name: &str) -> Vec<(&'static Deed, u32, bool)> {
    let mut v: Vec<(&'static Deed, u32, bool)> = deeds::deeds()
        .iter()
        .filter(|d| d.page == name)
        .map(|d| {
            let done = s.deeds.iter().any(|x| x == d.id);
            (d, if done { d.need } else { deeds::progress(s, d).min(d.need) }, done)
        })
        .collect();
    let part = |x: &(&Deed, u32, bool)| x.1 as f32 / x.0.need.max(1) as f32;
    v.sort_by(|a, b| a.2.cmp(&b.2).then(part(b).total_cmp(&part(a))));
    v
}

pub(crate) fn build(p: &mut ChildBuilder, ctx: &Ctx) {
    let s = ctx.sheet;
    row(p, |r| {
        text(r, format!("{} of {} deeds done", s.deeds.len(), deeds::deeds().len()), 12.0, TEXT_DIM);
        text(r, format!("{} points", deeds::points(s)), 13.0, GOLD);
    });
    let titles = deeds::titles(s);
    if !titles.is_empty() {
        card(p, |c| {
            text(c, "Your title", 12.0, TEXT_DIM);
            c.spawn(Node { column_gap: Val::Px(4.0), row_gap: Val::Px(4.0), flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|t| {
                let wear = |x: &str| Action::Send(vec![ClientMsg::SetTitle { title: x.to_string() }]);
                tab(t, "None", s.title.is_none(), wear(""));
                for x in titles {
                    tab(t, x, s.title.as_deref() == Some(x), wear(x));
                }
            });
        });
    }
    p.spawn(Node { column_gap: Val::Px(4.0), row_gap: Val::Px(4.0), flex_wrap: FlexWrap::Wrap, flex_shrink: 0.0, ..default() }).with_children(|t| {
        for name in deeds::PAGES {
            let list = page(s, name);
            let done = list.iter().filter(|d| d.2).count();
            tab(t, format!("{name} {done}/{}", list.len()), ctx.st.deed_page == name, Action::DeedPage(name));
        }
    });
    for (d, at, done) in page(s, ctx.st.deed_page) {
        card(p, |c| {
            row(c, |r| {
                text(r, d.name, 13.0, if done { GOOD } else { TEXT });
                text(r, if done { "done".to_string() } else { format!("{at} of {}", d.need) }, 11.0, if done { GOOD } else { TEXT_DIM });
            });
            let reward = match d.title {
                Some(t) => format!("{}  {} points and the title \"{t}\".", d.text, d.points),
                None => format!("{}  {} points.", d.text, d.points),
            };
            text(c, reward, 11.0, TEXT_DIM);
            if !done {
                bar(c, at as f32 / d.need.max(1) as f32, GOLD);
            }
        });
    }
    if s.title.is_some() {
        row(p, |r| {
            text(r, "Others see your title in /who.", 11.0, TEXT_DIM);
            button(r, "Take it off", Action::Send(vec![ClientMsg::SetTitle { title: String::new() }]), TEXT_DIM);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_cover_every_deed_and_sort_by_progress() {
        let mut s = antediluvia_sim::world::new_character("Tester");
        let n: usize = deeds::PAGES.iter().map(|x| page(&s, x).len()).sum();
        assert_eq!(n, deeds::deeds().len());
        s.tally.insert("kills".into(), 90);
        s.deeds.push("kills_10".into());
        let v = page(&s, "Battle");
        assert_eq!(v[0].0.id, "kills_100", "the nearest goal comes first");
        assert_eq!((v.last().unwrap().0.id, v.last().unwrap().2), ("kills_10", true));
    }
}
