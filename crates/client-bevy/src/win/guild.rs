// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
// PolyForm Noncommercial License 1.0.0 (10% commercial revenue share).
// https://batesai.org | help@batesai.org
//! Guild roster window (G, B2-8): shows guild name, online/total count,
//! sorted member list with presence badges, quick party invite for online
//! guildmates, Refresh and Leave actions.

use antediluvia_protocol::ClientMsg;
use bevy::prelude::*;

use super::{button, card, row, text, Action, Ctx, GOLD, GOOD, TEXT, TEXT_DIM};

/// Rows shown before truncating with a summary line.
pub const ROWS: usize = 100;

/// Sorted roster entries `(member_name, is_online)`: online members first,
/// each group sorted case-insensitively by name.
pub fn roster_rows(members: &[String], online: &[bool]) -> Vec<(String, bool)> {
    let mut rows: Vec<(String, bool)> = members
        .iter()
        .enumerate()
        .map(|(i, name)| (name.clone(), online.get(i).copied().unwrap_or(false)))
        .collect();
    rows.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
            .then_with(|| a.0.cmp(&b.0))
    });
    rows
}

/// One-line guild roster summary header.
pub fn summary(guild: Option<&str>, members: &[String], online: &[bool]) -> String {
    let Some(name) = guild.filter(|g| !g.is_empty()) else {
        return "Not in a guild".to_string();
    };
    if members.is_empty() {
        return format!("<{name}> - press Refresh to load roster");
    }
    if online.is_empty() {
        return format!("<{name}> - {} members", members.len());
    }
    let on = online.iter().take(members.len()).filter(|&&o| o).count();
    format!("<{name}> - {on} of {} members online", members.len())
}

fn send(m: ClientMsg) -> Action {
    Action::Send(vec![m])
}

pub(crate) fn build(p: &mut ChildBuilder, ctx: &Ctx) {
    let st = ctx.st;
    let me = ctx.sheet.name.as_str();
    let guild_name = ctx
        .sheet
        .guild
        .as_deref()
        .or((!st.guild_name.is_empty()).then_some(st.guild_name.as_str()));

    text(p, summary(guild_name, &st.guild_members, &st.guild_online), 13.0, GOLD);

    if guild_name.is_none() {
        card(p, |c| {
            text(c, "You do not belong to a guild yet.", 12.0, TEXT);
            text(c, "Found one with: /guild NAME", 11.0, TEXT_DIM);
            text(c, "Accept an invitation with: /gaccept", 11.0, TEXT_DIM);
        });
        return;
    }

    let rows = roster_rows(&st.guild_members, &st.guild_online);
    card(p, |c| {
        if rows.is_empty() {
            text(c, "Roster not loaded yet. Press Refresh.", 12.0, TEXT_DIM);
        }
        for (member, is_on) in rows.iter().take(ROWS) {
            row(c, |r| {
                let status = if st.guild_online.is_empty() {
                    ""
                } else if *is_on {
                    "  (online)"
                } else {
                    "  (offline)"
                };
                let you = if member == me { " [you]" } else { "" };
                let color = if *is_on || member == me { GOOD } else { TEXT_DIM };
                text(r, format!("{member}{you}{status}"), 12.0, color);
                if member != me && *is_on {
                    r.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(4.0),
                        ..default()
                    })
                    .with_children(|b| {
                        button(b, "Party", send(ClientMsg::PartyInvite { player: member.clone() }), TEXT);
                    });
                }
            });
        }
        if rows.len() > ROWS {
            text(c, format!("...and {} more members", rows.len() - ROWS), 11.0, TEXT_DIM);
        }
    });

    row(p, |r| {
        text(r, "Guild chat: /g TEXT   Invite: /ginvite NAME", 11.0, TEXT_DIM);
        r.spawn(Node {
            flex_direction: FlexDirection::Row,
            column_gap: Val::Px(6.0),
            ..default()
        })
        .with_children(|b| {
            button(b, "Refresh", send(ClientMsg::GuildRoster), TEXT);
            button(b, "Leave guild", send(ClientMsg::GuildLeave), TEXT_DIM);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roster_sorts_online_first_then_alphabetical() {
        let members = vec![
            "Tubal".into(),
            "abel".into(),
            "Seth".into(),
            "Enosh".into(),
        ];
        let online = vec![false, true, false, true];
        let rows = roster_rows(&members, &online);
        assert_eq!(
            rows,
            vec![
                ("abel".into(), true),
                ("Enosh".into(), true),
                ("Seth".into(), false),
                ("Tubal".into(), false),
            ]
        );
    }

    #[test]
    fn summary_reflects_guild_and_online_count() {
        assert_eq!(summary(None, &[], &[]), "Not in a guild");
        assert_eq!(
            summary(Some("Watchers"), &[], &[]),
            "<Watchers> - press Refresh to load roster"
        );
        let m = vec!["Abel".into(), "Seth".into(), "Enosh".into()];
        assert_eq!(
            summary(Some("Watchers"), &m, &[]),
            "<Watchers> - 3 members"
        );
        assert_eq!(
            summary(Some("Watchers"), &m, &[true, false, true]),
            "<Watchers> - 2 of 3 members online"
        );
    }
}
