// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Buff / debuff icons (B2-3, protocol 18).
//!
//! * Beside the unit frame: the server's aura list for the local player
//!   (`ServerMsg::Auras`), then standing conditions read off the character
//!   sheet (rested, PvP flag, broken gear, exhaustion).
//! * Under the target frame: the target's auras, the ones the player put
//!   there outlined in gold.
//!
//! The server sends seconds left; the client counts them down locally from
//! when the list arrived (`WinState::set_auras`).

use antediluvia_protocol::CharacterSheet;
use antediluvia_sim::abilities::ability;
use bevy::prelude::*;

use super::{charsheet, Tip, TimedAura, WinState};
use crate::Session;

const ICONS: usize = 10;
/// Aura slots under the target frame.
pub const TARGET_ICONS: usize = 8;

/// One icon to draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub text: String,
    pub tip: String,
    pub debuff: bool,
    /// Ability icon asset path, when the aura came from an ability.
    pub icon: Option<String>,
    /// Put there by the local player.
    pub mine: bool,
}

/// Harmful aura kinds (the rest help whoever carries them).
pub fn hostile(kind: &str) -> bool {
    matches!(kind, "dot" | "stun" | "root" | "slow" | "taunt" | "weaken" | "expose")
}

/// Short name of an aura kind, and what it does.
pub fn kind_label(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "dot" => ("Wound", "takes damage over time"),
        "hot" => ("Mend", "heals over time"),
        "stun" => ("Stun", "cannot act"),
        "root" => ("Root", "cannot move"),
        "slow" => ("Slow", "moves slower"),
        "taunt" => ("Taunt", "must attack the taunter"),
        "weaken" => ("Weak", "deals less damage"),
        "expose" => ("Exposed", "takes more damage"),
        "might" => ("Might", "deals more damage"),
        "guard" => ("Guard", "takes less damage"),
        "haste" => ("Haste", "moves faster"),
        "shield" => ("Shield", "a shield soaks damage"),
        _ => ("Aura", ""),
    }
}

/// One live aura as an icon.
pub fn aura_status(a: &TimedAura, now: f32) -> Status {
    let (label, what) = kind_label(&a.kind);
    let left = (a.until - now).max(0.0).ceil();
    let source = ability(&a.ability).map(|ab| ab.name).unwrap_or("");
    let by = if a.mine { " - yours" } else { "" };
    let tip = if source.is_empty() {
        format!("{label}: {what} ({left:.0}s){by}")
    } else {
        format!("{label} ({source}): {what} ({left:.0}s){by}")
    };
    Status {
        text: format!("{label}\n{left:.0}s"),
        tip,
        debuff: hostile(&a.kind),
        icon: crate::ui::ability_icon(&a.ability),
        mine: a.mine,
    }
}

/// Standing conditions read from the sheet.
pub fn sheet_statuses(s: &CharacterSheet) -> Vec<Status> {
    let st = |text: &str, tip: String, debuff: bool| Status { text: text.to_string(), tip, debuff, icon: None, mine: false };
    let mut out = Vec::new();
    if s.rested_xp > 0 {
        out.push(st("Rested", format!("Rested: +{} bonus XP banked for kills", s.rested_xp), false));
    }
    if s.pvp {
        out.push(st("PvP", "Flagged for world PvP".to_string(), true));
    }
    let (_, _, broken) = charsheet::wear_summary(s);
    if broken > 0 {
        out.push(st("Broken", format!("{broken} broken piece(s) give no bonus - repair at an inn"), true));
    }
    if s.wakefulness < 5.0 {
        out.push(st("Weary", "Exhausted: rest at an inn or eat".to_string(), true));
    }
    out
}

/// The player's row: live auras (helpful first), then sheet conditions.
pub fn icons(auras: &[TimedAura], sheet: &CharacterSheet, now: f32) -> Vec<Status> {
    let mut live: Vec<&TimedAura> = auras.iter().filter(|a| a.until > now).collect();
    live.sort_by_key(|a| hostile(&a.kind));
    let mut out: Vec<Status> = live.into_iter().map(|a| aura_status(a, now)).collect();
    out.extend(sheet_statuses(sheet));
    out.truncate(ICONS);
    out
}

/// The target's row: harmful auras first (what you put on a foe matters
/// most), yours before others'.
pub fn target_icons(auras: &[TimedAura], now: f32) -> Vec<Status> {
    let mut live: Vec<&TimedAura> = auras.iter().filter(|a| a.until > now).collect();
    live.sort_by_key(|a| (!hostile(&a.kind), !a.mine));
    live.into_iter().take(TARGET_ICONS).map(|a| aura_status(a, now)).collect()
}

fn colours(s: &Status) -> (Color, Color) {
    let fill = if s.debuff { Color::srgba(0.26, 0.08, 0.08, 0.90) } else { Color::srgba(0.08, 0.20, 0.10, 0.90) };
    let edge = if s.mine {
        Color::srgb(1.0, 0.85, 0.30)
    } else if s.debuff {
        Color::srgb(0.85, 0.30, 0.25)
    } else {
        Color::srgb(0.35, 0.75, 0.40)
    };
    (fill, edge)
}

/// One icon slot: border box, ability picture behind, text on top.
#[derive(Component)]
pub(crate) struct BuffIcon {
    i: usize,
    label: Entity,
    image: Entity,
    /// Target row (else the player's).
    target: bool,
    /// Icon path currently loaded.
    shown: String,
}

fn spawn_slot(row: &mut ChildBuilder, i: usize, target: bool, w: f32, h: f32, font: f32) {
    let mut label = Entity::PLACEHOLDER;
    let mut image = Entity::PLACEHOLDER;
    let mut icon = row.spawn((
        Node {
            width: Val::Px(w),
            height: Val::Px(h),
            border: UiRect::all(Val::Px(if target { 2.0 } else { 1.0 })),
            justify_content: JustifyContent::Center,
            align_items: if target { AlignItems::FlexEnd } else { AlignItems::Center },
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(Color::srgba(0.08, 0.20, 0.10, 0.90)),
        BorderColor(Color::srgb(0.35, 0.75, 0.40)),
        Interaction::default(),
        Tip(String::new()),
        Visibility::Hidden,
        super::Blocks,
    ));
    icon.with_children(|b| {
        image = b
            .spawn((
                ImageNode::default(),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    ..default()
                },
                Visibility::Hidden,
            ))
            .id();
        label = b
            .spawn((
                Text::new(""),
                TextFont { font_size: font, ..default() },
                TextColor(super::TEXT),
                TextLayout::new_with_justify(JustifyText::Center),
            ))
            .id();
    });
    icon.insert(BuffIcon { i, label, image, target, shown: String::new() });
}

pub(crate) fn spawn(mut commands: Commands) {
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: Val::Px(14.0),
            left: Val::Px(262.0),
            flex_direction: FlexDirection::Row,
            column_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|row| {
            for i in 0..ICONS {
                spawn_slot(row, i, false, 46.0, 34.0, 10.0);
            }
        });
}

/// The aura row inside the target frame (called from `ui::spawn_target_frame`).
pub(crate) fn spawn_target_row(frame: &mut ChildBuilder) {
    frame
        .spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(3.0), flex_wrap: FlexWrap::Wrap, ..default() })
        .with_children(|row| {
            for i in 0..TARGET_ICONS {
                spawn_slot(row, i, true, 26.0, 26.0, 9.0);
            }
        });
}

#[allow(clippy::type_complexity)]
pub(crate) fn update(
    time: Res<Time>,
    session: Res<Session>,
    st: Res<WinState>,
    asset_server: Res<AssetServer>,
    mut q: Query<(&mut BuffIcon, &mut Visibility, &mut BackgroundColor, &mut BorderColor, &mut Tip)>,
    mut texts: Query<&mut Text>,
    mut images: Query<(&mut ImageNode, &mut Visibility), Without<BuffIcon>>,
) {
    let now = time.elapsed_secs();
    let in_world = session.sheet.is_some() && session.builder.is_none();
    let mine: Vec<Status> = match session.sheet.as_ref().filter(|_| in_world) {
        Some(s) => icons(st.auras_of(session.my_id), s, now),
        None => Vec::new(),
    };
    let theirs: Vec<Status> =
        if in_world { target_icons(st.auras_of(session.target_id.filter(|t| Some(*t) != session.my_id)), now) } else { Vec::new() };
    for (mut icon, mut vis, mut bg, mut border, mut tip) in &mut q {
        let shown = if icon.target { &theirs } else { &mine };
        let Some(s) = shown.get(icon.i) else {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        };
        if *vis != Visibility::Inherited {
            *vis = Visibility::Inherited;
        }
        let (fill, edge) = colours(s);
        if bg.0 != fill {
            bg.0 = fill;
        }
        if border.0 != edge {
            border.0 = edge;
        }
        if tip.0 != s.tip {
            tip.0 = s.tip.clone();
        }
        // The target row shows only the seconds over the picture.
        let text = match (&s.icon, icon.target) {
            (Some(_), _) => s.text.split('\n').nth(1).unwrap_or("").to_string(),
            (None, true) => s.text.split('\n').next().unwrap_or("").to_string(),
            (None, false) => s.text.clone(),
        };
        if let Ok(mut t) = texts.get_mut(icon.label) {
            if **t != text {
                **t = text;
            }
        }
        let want = s.icon.clone().unwrap_or_default();
        if let Ok((mut img, mut ivis)) = images.get_mut(icon.image) {
            if icon.shown != want {
                if !want.is_empty() {
                    img.image = asset_server.load(want.clone());
                }
                icon.shown = want.clone();
            }
            let v = if want.is_empty() { Visibility::Hidden } else { Visibility::Inherited };
            if *ivis != v {
                *ivis = v;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aura(kind: &str, ability: &str, until: f32, mine: bool) -> TimedAura {
        TimedAura { kind: kind.into(), ability: ability.into(), until, mine }
    }

    #[test]
    fn auras_become_icons_with_time_left() {
        let a = aura("guard", "barkskin", 12.4, true);
        let s = aura_status(&a, 10.0);
        assert_eq!(s.text, "Guard\n3s");
        assert!(!s.debuff && s.mine);
        assert!(s.tip.contains("Barkskin") && s.tip.contains("yours"), "{}", s.tip);
        assert_eq!(s.icon.as_deref(), Some("sprites/icons/barkskin.png"));
        assert!(aura_status(&aura("dot", "thorn_lash", 15.0, false), 10.0).debuff);
        // Unknown ability: still drawn, no picture.
        assert_eq!(aura_status(&aura("stun", "mystery", 11.0, false), 10.0).icon, None);
    }

    #[test]
    fn player_row_puts_buffs_first_then_conditions() {
        let mut s = antediluvia_sim::world::new_character("Tester");
        s.rested_xp = 300;
        s.pvp = false;
        s.durability.clear();
        let auras = vec![aura("slow", "x", 20.0, false), aura("might", "y", 20.0, true), aura("hot", "z", 5.0, true)];
        let row = icons(&auras, &s, 10.0);
        assert_eq!(row.len(), 3, "the expired aura is gone, rested is added");
        assert!(row[0].text.starts_with("Might") && row[1].text.starts_with("Slow"));
        assert_eq!(row[2].text, "Rested");
    }

    #[test]
    fn target_row_puts_my_debuffs_first() {
        let auras = vec![
            aura("might", "a", 20.0, false),
            aura("dot", "b", 20.0, false),
            aura("root", "c", 20.0, true),
        ];
        let row = target_icons(&auras, 10.0);
        assert!(row[0].mine && row[0].debuff);
        assert!(!row[1].mine && row[1].debuff);
        assert!(!row[2].debuff);
        let many: Vec<TimedAura> = (0..20).map(|i| aura("dot", "b", 20.0 + i as f32, false)).collect();
        assert_eq!(target_icons(&many, 10.0).len(), TARGET_ICONS);
        for k in ["dot", "hot", "stun", "root", "slow", "taunt", "weaken", "expose", "might", "guard", "haste", "shield"] {
            assert_ne!(kind_label(k).0, "Aura", "{k}");
        }
    }
}
