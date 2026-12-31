// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Another player's card: who they are, what they wear, and everything you
//! can do with them. Opens on a click on the player, or `/inspect NAME`.

use antediluvia_protocol::{ClientMsg, DevCmd, Inspected};
use antediluvia_sim::durability;
use bevy::prelude::*;

use super::{bags, button, card, charsheet, layout, pretty, row, text, Action, Ctx, Win, WinState, BAD, GOLD, GOOD, TEXT, TEXT_DIM};

/// The player being looked at. `who` arrives a moment after the click.
#[derive(Clone, Debug, Default)]
pub struct Card {
    pub name: String,
    pub who: Option<Inspected>,
}

/// Open the card on `name`; the returned message asks for the rest.
pub fn look_at(st: &mut WinState, name: &str) -> ClientMsg {
    if st.card.name != name {
        st.card = Card { name: name.to_string(), who: None };
    }
    st.open(Win::Player);
    ClientMsg::Inspect { player: name.to_string() }
}

/// The answer: fills the open card, however the name was typed.
pub fn on_answer(st: &mut WinState, who: Inspected) {
    if st.is_open(Win::Player) && st.card.name.eq_ignore_ascii_case(&who.name) {
        st.card = Card { name: who.name.clone(), who: Some(who) };
        st.dirty = true;
    }
}

/// "Level 12 Warden, Sethite" and the lines under the name.
pub fn summary(w: &Inspected) -> Vec<String> {
    let class = w.class.as_deref().map(pretty).unwrap_or_else(|| "Classless".into());
    let kin = w.faction.as_deref().map(|f| format!(", {}", pretty(f))).unwrap_or_default();
    let mut out = vec![format!("Level {} {class}{kin}", w.level)];
    if let Some(g) = &w.guild {
        out.push(format!("Of the guild {g}"));
    }
    out.push(format!("{} health, {} deeds for {} points", w.max_health, w.deeds, w.points));
    out
}

pub(crate) fn build(p: &mut ChildBuilder, ctx: &Ctx) {
    let st = ctx.st;
    let name = st.card.name.clone();
    let title = st.card.who.as_ref().and_then(|w| w.title.clone()).map(|t| format!(" {t}")).unwrap_or_default();
    text(p, format!("{name}{title}"), 16.0, GOLD);
    match &st.card.who {
        Some(w) => {
            for line in summary(w) {
                text(p, line, 12.0, TEXT);
            }
            card(p, |c| {
                for slot in charsheet::SLOTS {
                    let worn = w.gear.iter().find(|(s, _)| s == slot).map(|(_, i)| i.as_str());
                    row(c, |r| {
                        text(r, pretty(slot), 11.0, TEXT_DIM);
                        match worn {
                            Some(i) => {
                                let color = layout::rarity_color(durability::rarity_of(i));
                                r.spawn((Interaction::default(), super::Tip(bags::item_tip(ctx.sheet, i, None))))
                                    .insert((Text::new(pretty(i)), TextFont { font_size: 12.0, ..default() }, TextColor(color)));
                            }
                            None => text(r, "nothing", 11.0, TEXT_DIM.with_alpha(0.6)),
                        }
                    });
                }
            });
        }
        None => text(p, "Looking them over...", 12.0, TEXT_DIM),
    }
    if name.eq_ignore_ascii_case(&ctx.sheet.name) {
        return;
    }
    let to = |m: fn(String) -> ClientMsg| Action::Send(vec![m(name.clone())]);
    let following = st.follow.as_deref() == Some(name.as_str());
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(5.0), row_gap: Val::Px(5.0), ..default() }).with_children(|b| {
        button(b, "Whisper", Action::Say(format!("/w {name} ")), GOLD);
        if !ctx.party.iter().any(|m| *m == name) {
            button(b, "Invite to party", to(|player| ClientMsg::PartyInvite { player }), GOLD);
        }
        button(b, if following { "Stop following" } else { "Follow" }, Action::Follow((!following).then(|| name.clone())), if following { GOOD } else { TEXT });
        button(b, "Trade", to(|player| ClientMsg::SwapAsk { player }), TEXT);
        button(b, "Wave", Action::Send(vec![ClientMsg::Emote { emote: "wave".into(), target: Some(name.clone()) }]), TEXT);
        button(b, "Duel", to(|player| ClientMsg::Duel { player }), TEXT);
        if !st.friends.iter().any(|f| f.name == name) {
            button(b, "Add friend", to(|player| ClientMsg::FriendAdd { player }), TEXT);
        }
        if ctx.sheet.guild.is_some() && st.card.who.as_ref().is_some_and(|w| w.guild.is_none()) {
            button(b, "Invite to guild", to(|player| ClientMsg::GuildInvite { player }), TEXT);
        }
        button(b, "Ignore", to(|player| ClientMsg::IgnoreAdd { player }), TEXT_DIM);
        button(b, "Report", Action::Say(format!("/report {name} ")), TEXT_DIM);
        if ctx.keeper {
            let to = |m: fn(String) -> DevCmd| Action::Send(vec![ClientMsg::Dev { cmd: m(name.clone()) }]);
            button(b, "Go to", to(|player| DevCmd::Goto { player }), BAD);
            button(b, "Bring here", to(|player| DevCmd::Bring { player }), BAD);
            button(b, "Mute", Action::Say(format!("/keeper mute {name} 10")), BAD);
            button(b, "Kick", Action::Say(format!("/keeper kick {name} ")), BAD);
            button(b, "Shut out", Action::Say(format!("/keeper bar {name} 7 ")), BAD);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_waits_for_its_own_answer() {
        let mut st = WinState::default();
        assert!(matches!(look_at(&mut st, "Adah"), ClientMsg::Inspect { player } if player == "Adah"));
        assert!(st.is_open(Win::Player));
        on_answer(&mut st, Inspected { name: "Zillah".into(), ..default() });
        assert!(st.card.who.is_none(), "an answer about somebody else changes nothing");
        on_answer(&mut st, Inspected { name: "Adah".into(), level: 12, class: Some("warden".into()), ..default() });
        assert_eq!(summary(st.card.who.as_ref().unwrap())[0], "Level 12 Warden");
        st.close(Win::Player);
        on_answer(&mut st, Inspected { name: "Adah".into(), level: 13, ..default() });
        assert_eq!(st.card.who.as_ref().unwrap().level, 12, "a closed card stays as it was");
    }
}
