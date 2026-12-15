// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Party frames (B2-5): up to four small frames under the player frame,
//! one per other party member, with name and health from the latest
//! snapshot. A member outside the snapshot (another zone, too far) is
//! greyed out with "away".

use antediluvia_protocol::{EntityKind, EntityState};
use bevy::prelude::*;

use crate::win::Blocks;
use crate::Session;

/// Most member frames shown.
pub const SLOTS: usize = 4;

/// One member as the frames show it: name and (hp, max) when in view.
pub type Member = (String, Option<(i32, i32)>);

/// The other members (not `me`), in roster order, with health from the
/// snapshot when they are in it.
pub fn party_rows(members: &[String], me: &str, entities: &[EntityState]) -> Vec<Member> {
    members
        .iter()
        .filter(|m| !m.eq_ignore_ascii_case(me))
        .take(SLOTS)
        .map(|m| {
            let hp = entities
                .iter()
                .find(|e| e.kind == EntityKind::Player && e.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(m)))
                .map(|e| (e.health.max(0), e.max_health));
            (m.clone(), hp)
        })
        .collect()
}

/// One member frame.
#[derive(Component)]
pub struct PartySlot {
    i: usize,
    name: Entity,
    fill: Entity,
    hp: Entity,
}

const PANEL: Color = Color::srgba(0.08, 0.08, 0.12, 0.85);
const NAME: Color = Color::srgb(0.92, 0.90, 0.85);
const DIM: Color = Color::srgb(0.50, 0.50, 0.50);
const HP: Color = Color::srgb(0.15, 0.78, 0.22);
const HP_AWAY: Color = Color::srgb(0.30, 0.30, 0.32);

/// Spawn the slots into `col` (the HUD's left column, above the target
/// frame). Hidden (`Display::None`) until there is a member to show.
pub fn spawn_slots(col: &mut ChildBuilder) {
    for i in 0..SLOTS {
        let (mut name, mut fill, mut hp) = (Entity::PLACEHOLDER, Entity::PLACEHOLDER, Entity::PLACEHOLDER);
        let mut slot = col.spawn((
            Node {
                width: Val::Px(180.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(4.0)),
                row_gap: Val::Px(2.0),
                display: Display::None,
                ..default()
            },
            BackgroundColor(PANEL),
            Interaction::default(),
            Blocks,
        ));
        slot.with_children(|f| {
            name = f.spawn((Text::new(""), TextFont { font_size: 12.0, ..default() }, TextColor(NAME))).id();
            f.spawn((Node { width: Val::Percent(100.0), height: Val::Px(12.0), ..default() }, BackgroundColor(Color::srgb(0.12, 0.12, 0.15))))
                .with_children(|bar| {
                    fill = bar
                        .spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(0.0),
                                top: Val::Px(0.0),
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor(HP),
                            PartyFill,
                        ))
                        .id();
                    hp = bar
                        .spawn((
                            Text::new(""),
                            TextFont { font_size: 10.0, ..default() },
                            TextColor(NAME),
                            Node { margin: UiRect::left(Val::Px(4.0)), ..default() },
                        ))
                        .id();
                });
        });
        slot.insert(PartySlot { i, name, fill, hp });
    }
}

/// Fill the slots from `Session::party_view`.
#[allow(clippy::type_complexity)]
pub fn update(
    session: Res<Session>,
    mut slots: Query<(&PartySlot, &mut Node), Without<PartyFill>>,
    mut texts: Query<(&mut Text, &mut TextColor)>,
    mut fills: Query<(&mut Node, &mut BackgroundColor), With<PartyFill>>,
) {
    let rows = if session.builder.is_none() { &session.party_view[..] } else { &[] };
    for (slot, mut node) in &mut slots {
        let Some((name, hp)) = rows.get(slot.i) else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        if node.display != Display::Flex {
            node.display = Display::Flex;
        }
        let away = hp.is_none();
        if let Ok((mut t, mut c)) = texts.get_mut(slot.name) {
            crate::ui::set_text(&mut t, name);
            let want = if away { DIM } else { NAME };
            if c.0 != want {
                c.0 = want;
            }
        }
        if let Ok((mut t, _)) = texts.get_mut(slot.hp) {
            let line = match hp {
                Some((h, m)) => format!("{h} / {m}"),
                None => "away".to_string(),
            };
            crate::ui::set_text(&mut t, &line);
        }
        if let Ok((mut n, mut bg)) = fills.get_mut(slot.fill) {
            let frac = match hp {
                Some((h, m)) if *m > 0 => *h as f32 / *m as f32,
                Some(_) => 0.0,
                None => 1.0,
            };
            crate::ui::set_width(&mut n, frac);
            let want = if away { HP_AWAY } else { HP };
            if bg.0 != want {
                bg.0 = want;
            }
        }
    }
}

/// Marker on a slot's health fill.
#[derive(Component)]
pub struct PartyFill;

#[cfg(test)]
mod tests {
    use super::*;

    fn player(id: u64, name: &str, hp: i32) -> EntityState {
        serde_json::from_value(serde_json::json!({
            "id": id, "kind": "player", "x": 0.0, "y": 0.0, "rot": 0.0,
            "health": hp, "max_health": 100, "name": name
        }))
        .unwrap()
    }

    #[test]
    fn rows_skip_me_and_grey_out_the_absent() {
        let members: Vec<String> = ["Abel", "Seth", "Enosh", "Kenan", "Mahalel", "Jared"].iter().map(|s| s.to_string()).collect();
        let ents = vec![player(1, "seth", 40), player(2, "Abel", 100), player(3, "Kenan", -5)];
        let rows = party_rows(&members, "abel", &ents);
        assert_eq!(rows.len(), SLOTS, "four frames at most, without me");
        assert_eq!(rows[0], ("Seth".to_string(), Some((40, 100))));
        assert_eq!(rows[1], ("Enosh".to_string(), None), "not in the snapshot: away");
        assert_eq!(rows[2].1, Some((0, 100)), "dead shows empty, never negative");
        assert!(party_rows(&[], "Abel", &ents).is_empty());
    }
}
