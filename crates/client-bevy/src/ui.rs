//! WoW-Classic-style HUD overlay — player unit frame, action bar, quest
//! tracker and chat log.
//!
//! `spawn_ui` creates the full hierarchy once from `setup`.
//! `update_ui` runs every frame, reading `Session` + `Time` to drive bar
//! widths, text labels, quest list, chat lines and cooldown overlays.

use bevy::prelude::*;

use super::{class_bar, Session};
use crate::win::Blocks;
use antediluvia_protocol::{Class, ClientMsg};
use antediluvia_sim::abilities::{class_resource, Resource, BAR_SLOTS};

/// Action-bar tiles: slot 0 is the left-click attack, 1..=10 the class kit.
const BAR_TILES: usize = BAR_SLOTS + 1;
const TILE_PX: f32 = 50.0;
/// Taller than wide: three-line names ("Fires of Hermon") must fit under the key hint.
const TILE_H: f32 = 60.0;
const TILE_GAP: f32 = 4.0;
const STAMINA_COLOR: Color = Color::srgb(0.85, 0.70, 0.18);
/// Bottom of the bar on a screen wide enough for bar and chat side by side.
const BAR_BOTTOM: f32 = 16.0;
/// The bar's height including its padding.
const BAR_OUTER_H: f32 = TILE_H + 12.0;
/// Chat column: left edge and width range (`hud_fit` picks the width).
const CHAT_LEFT: f32 = 14.0;
const CHAT_MAX: f32 = 340.0;
const CHAT_MIN: f32 = 240.0;
/// Clear space between the chat column and the bar.
const CHAT_GAP: f32 = 8.0;
/// Top of the chat stack (log, input and the tab strip above it) measured
/// from the bottom: where a bar that cannot sit beside the chat goes.
const CHAT_STACK_TOP: f32 = 240.0;
/// Most quests the HUD tracker lists before "+N more" (UI-10).
pub const TRACKER_SHOWN: usize = 5;

/// Every ability has a Blender-rendered icon at `sprites/icons/<id>.png`
/// (`scripts/render/icons.py`), plus the plain "attack"; a test checks that
/// each file exists.
pub fn has_ability_icon(id: &str) -> bool {
    id == "attack" || antediluvia_sim::abilities::ability(id).is_some()
}

/// Asset path of an ability's icon, if it is a known ability.
pub fn ability_icon(id: &str) -> Option<String> {
    if has_ability_icon(id) {
        return Some(format!("sprites/icons/{id}.png"));
    }
    // Elixirs and good food show the thing that was drunk or eaten.
    antediluvia_sim::crafts::item(id).map(|i| crate::itemicon::path_of(i.id))
}


// ─── Design tokens ───────────────────────────────────────────────────────────

const PANEL: Color = Color::srgba(0.08, 0.08, 0.12, 0.90);

const BAR_BG: Color = Color::srgb(0.12, 0.12, 0.15);
const HP_COLOR: Color = Color::srgb(0.15, 0.78, 0.22);
/// A hostile target's health.
const TARGET_HP_COLOR: Color = Color::srgb(0.82, 0.20, 0.16);
const MP_COLOR: Color = Color::srgb(0.20, 0.45, 0.90);
const XP_COLOR: Color = Color::srgb(0.58, 0.30, 0.82);
const TEXT_COLOR: Color = Color::srgb(0.92, 0.90, 0.85);
const TEXT_DIM: Color = Color::srgb(0.62, 0.60, 0.55);
const GOLD_ACCENT: Color = Color::srgb(0.98, 0.90, 0.55);
// Dark enough that a recovering ability reads at a glance (UI-12).
const COOLDOWN_OVERLAY: Color = Color::srgba(0.04, 0.04, 0.07, 0.84);
/// The sweep's leading edge (high-contrast bright gold-white).
const COOLDOWN_EDGE: Color = Color::srgb(1.0, 0.96, 0.72);
/// Tile border while the ability is not learned yet.
const LOCKED_BORDER: Color = Color::srgb(0.24, 0.24, 0.27);
/// Tile border while there is not enough mana / stamina for it.
const NO_MANA_BORDER: Color = Color::srgb(0.30, 0.50, 1.0);
const NO_STAMINA_BORDER: Color = Color::srgb(0.95, 0.45, 0.15);
const SLOT_BG: Color = Color::srgb(0.16, 0.16, 0.20);
const SLOT_BORDER: Color = Color::srgb(0.45, 0.40, 0.28);

const FONT_STAT: f32 = 15.0;
const FONT_LABEL: f32 = 13.0;
const FONT_CHAT: f32 = 12.0;
const FONT_KEY: f32 = 11.0;
const FONT_SLOT: f32 = 10.0;

// ─── Marker components ──────────────────────────────────────────────────────

// Player unit frame.
#[derive(Component)]
pub struct PlayerNameText;
#[derive(Component)]
pub struct PlayerLevelText;
#[derive(Component)]
pub struct TargetFrameRoot;
#[derive(Component)]
pub struct TargetNameText;
#[derive(Component)]
pub struct TargetHpText;
/// Target-of-target line.
#[derive(Component)]
pub struct TargetOfText;
/// Fill of the target frame's health bar (UI-16).
#[derive(Component)]
pub struct TargetHpFill;
#[derive(Component)]
pub struct BannerText;
#[derive(Component)]
pub struct HpFill;
#[derive(Component)]
pub struct HpText;
#[derive(Component)]
pub struct MpFill;
#[derive(Component)]
pub struct MpText;
#[derive(Component)]
pub struct XpFill;

/// Marker on the always-on HUD roots (unit frame, action bar, chat) so they
/// hide cleanly while the full-screen character builder is open.
#[derive(Component)]
pub struct HudPreLogin;

// Action bar.
#[derive(Component)]
pub struct ActionBarSlot;
#[derive(Component)]
pub struct ActionBarLabel(pub u8);
/// Blender-rendered ability icon (assets/sprites/icons/<ability>.png).
#[derive(Component)]
pub struct ActionBarIcon(pub u8);
#[derive(Component)]
pub struct ActionBarCooldown(pub u8);
/// Bright top edge of a tile's cooldown sweep.
#[derive(Component)]
pub struct ActionBarCdEdge(pub u8);
/// Full-width row that centres the bar (moved up by `fit_hud`).
#[derive(Component)]
pub struct ActionBarAnchor;
/// Action-bar tile whose hover tooltip describes its ability.
#[derive(Component)]
pub struct ActionBarTip(pub u8);
#[derive(Component)]
pub struct ClassSelectText;

// Quest tracker.
#[derive(Component)]
pub struct QuestTrackerRoot;
#[derive(Component)]
pub struct QuestTrackerText;

// Chat.
#[derive(Component)]
pub struct ChatLogText;
/// The chat column (log + input); `fit_hud` narrows it on small screens.
#[derive(Component)]
pub struct ChatRoot;
/// The log panel: the mouse wheel over it scrolls the chat (UI-03).
#[derive(Component)]
pub struct ChatLogPanel;
#[derive(Component)]
pub struct ChatInputText;
#[derive(Component)]
pub struct ChatInputBar;

// ─── Cooldowns ───────────────────────────────────────────────────────────────

/// Client-side cooldown approximation — the server is authoritative, but we
/// show a gray overlay so the player has visual feedback between frames.
#[derive(Resource)]
pub struct Cooldowns {
    pub gcd_until: f32,
    pub slot_until: [f32; 3],
}

impl Default for Cooldowns {
    fn default() -> Self {
        Self { gcd_until: 0.0, slot_until: [0.0; 3] }
    }
}

impl Cooldowns {
    /// Trigger the global cooldown (1.0 s) and the per-slot cooldown.
    pub fn trigger(&mut self, slot: u8, now: f32) {
        self.gcd_until = now + 1.0;
        if (slot as usize) < self.slot_until.len() {
            self.slot_until[slot as usize] = now + 1.0;
        }
    }
}

// ─── Spawn ───────────────────────────────────────────────────────────────────

/// Build the entire HUD hierarchy.  Called once from `setup`.
pub fn spawn_ui(commands: &mut Commands) {
    spawn_player_frame(commands);
    spawn_target_frame(commands);
    // Discovery banner: big gold text, top-center, faded in/out by system.
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: Val::Percent(18.0),
            left: Val::Px(0.0),
            width: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Text::new(""),
                TextFont { font_size: 34.0, ..default() },
                TextColor(GOLD_ACCENT),
                BannerText,
            ));
        });
    spawn_action_bar(commands);
    spawn_quest_tracker(commands);
    spawn_chat(commands);
}

// ── Target frame (below the player frame): nearest hostile in range ─────────

fn spawn_target_frame(commands: &mut Commands) {
    // Left column under the player frame: party member frames (B2-5), then
    // the target frame. The column has no `Interaction`; its frames do.
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: Val::Px(122.0),
            left: Val::Px(14.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(6.0),
            ..default()
        })
        .with_children(|col| {
            crate::partyframes::spawn_slots(col);
            spawn_target_frame_in(col);
        });
}

fn spawn_target_frame_in(col: &mut ChildBuilder) {
    col
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(8.0)),
                row_gap: Val::Px(3.0),
                // Definite, so the health bar's percentage width resolves.
                width: Val::Px(236.0),
                ..default()
            },
            Visibility::Hidden,
            TargetFrameRoot,
            // A click on the HUD is not a swing at the world (UI-05).
            Interaction::default(),
            Blocks,
        ))
        .insert(BackgroundColor(PANEL))
        .with_children(|frame| {
            frame.spawn((
                Text::new(""),
                TextFont { font_size: FONT_STAT, ..default() },
                TextColor(GOLD_ACCENT),
                TargetNameText,
            ));
            // Health bar with "hp / max" over it (UI-16).
            spawn_stat_bar(frame, TARGET_HP_COLOR, "HP", TargetHpFill, TargetHpText);
            // The target's buffs and debuffs, yours outlined in gold (B2-3).
            crate::win::buffs::spawn_target_row(frame);
            frame.spawn((
                Text::new("Tab: next enemy"),
                TextFont { font_size: FONT_KEY, ..default() },
                TextColor(TEXT_DIM),
                TargetOfText,
            ));
        });
}

// ── Player unit frame (top-left) ─────────────────────────────────────────────

fn spawn_player_frame(commands: &mut Commands) {
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: Val::Px(14.0),
            left: Val::Px(14.0),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(Val::Px(8.0)),
            row_gap: Val::Px(3.0),
            // A definite width: with only `min_width` the bars' "100%" had
            // nothing to resolve against, so HP/mana shrank to their text
            // and the XP bar (no text) collapsed to nothing.
            width: Val::Px(236.0),
            ..default()
        })
        .insert((BackgroundColor(PANEL), Interaction::default(), Blocks, HudPreLogin))
        .with_children(|frame| {
            // ─ Name + Level/Lineage header (stacked so long names never collide with lineage) ─
            frame
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(1.0),
                    margin: UiRect::bottom(Val::Px(2.0)),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Text::new("Player"),
                        TextFont { font_size: FONT_STAT, ..default() },
                        TextColor(TEXT_COLOR),
                        PlayerNameText,
                    ));
                    row.spawn((
                        Text::new("Lv 1"),
                        TextFont { font_size: FONT_LABEL, ..default() },
                        TextColor(GOLD_ACCENT),
                        PlayerLevelText,
                    ));
                });

            // ─ HP bar ─
            spawn_stat_bar(frame, HP_COLOR, "HP", HpFill, HpText);

            // ─ MP bar ─
            spawn_stat_bar(frame, MP_COLOR, "MP", MpFill, MpText);

            // ─ XP bar (thin, no text) ─
            frame
                .spawn(Node {
                    width: Val::Percent(100.0),
                    // Tall enough for the rested stretch (win/rested.rs) to read.
                    height: Val::Px(7.0),
                    margin: UiRect::top(Val::Px(2.0)),
                    ..default()
                })
                .insert(BackgroundColor(BAR_BG))
                .with_children(|bar| {
                    bar.spawn((
                        Node {
                            width: Val::Percent(0.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(XP_COLOR),
                        XpFill,
                    ));
                });
        });
}

/// Reusable HP/MP bar: dark container → coloured fill + overlaid text.
fn spawn_stat_bar(
    parent: &mut ChildBuilder,
    color: Color,
    label: &str,
    fill_marker: impl Component,
    text_marker: impl Component,
) {
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Px(18.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        })
        .insert(BackgroundColor(BAR_BG))
        .with_children(|bar_bg| {
            // Coloured fill.
            bar_bg.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    ..default()
                },
                BackgroundColor(color),
                fill_marker,
            ));
            // Centred text (in-flow so it can never escape the bar).
            bar_bg.spawn((
                Text::new(format!("{label} - / -")),
                TextFont { font_size: FONT_LABEL, ..default() },
                TextColor(TEXT_COLOR),
                TextLayout::new_with_no_wrap(),
                text_marker,
            ));
        });
}

// ── Action bar (bottom-center) ───────────────────────────────────────────────

fn spawn_action_bar(commands: &mut Commands) {
    commands
        .spawn((
            // A full-width column that centres its children: the bar stays
            // centred whatever its width (it sizes to the class kit, UI-10).
            // It has no `Interaction`, so the empty space either side is
            // still the world.
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(BAR_BOTTOM),
                // `fit_hud` moves the left edge to push the bar right.
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            },
            ActionBarAnchor,
        ))
        .with_children(|anchor| {
            anchor
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(TILE_GAP),
                    padding: UiRect::all(Val::Px(6.0)),
                    ..default()
                })
                .insert((BackgroundColor(PANEL), Interaction::default(), Blocks, HudPreLogin))
                .with_children(|bar| {
                    for slot in 0..BAR_TILES as u8 {
                        let key_label = match slot {
                            0 => "Click".to_string(), // attack is left-click
                            10 => "0".to_string(),
                            n => n.to_string(),
                        };
                        spawn_action_slot(bar, slot, &key_label);
                    }
                });

            // Class choice (shown only while the character has none).
            anchor
                .spawn((
                    Node {
                        margin: UiRect::top(Val::Px(6.0)),
                        padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)),
                        display: Display::None,
                        width: Val::Px(400.0),
                        flex_wrap: FlexWrap::Wrap,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        column_gap: Val::Px(6.0),
                        row_gap: Val::Px(5.0),
                        ..default()
                    },
                    BackgroundColor(PANEL),
                    ClassSelectText,
                ))
                .with_children(|r| {
                    r.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() })
                        .with_children(|t| crate::win::text(t, "Choose your calling", FONT_LABEL, GOLD_ACCENT));
                    crate::win::class_buttons(r);
                });
        });
}

/// The key written on a bar tile.
#[derive(Component)]
pub(crate) struct BarKey(u8);

/// Keep the tiles' keys in step with the player's own.
pub(crate) fn label_bar_keys(opts: Res<crate::options::Options>, mut q: Query<(&BarKey, &mut Text)>) {
    if !opts.is_changed() {
        return;
    }
    for (k, mut t) in &mut q {
        let home = crate::options::ACTIONS.iter().find(|(_, w)| *w == format!("Bar {}", k.0 + 1)).map(|(h, _)| *h);
        t.0 = home.and_then(|h| crate::options::key_name(opts.keys.now(h))).unwrap_or_default();
    }
}

fn spawn_action_slot(parent: &mut ChildBuilder, slot: u8, key: &str) {
    parent
        .spawn((
            Node {
                width: Val::Px(TILE_PX),
                height: Val::Px(TILE_H),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(2.0)),
                overflow: Overflow::clip(),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(SLOT_BG),
            BorderColor(SLOT_BORDER),
            ActionBarSlot,
            // Hover tooltip (name, cost, cooldown, range, text): the tile
            // itself shows only the icon, key and cooldown seconds.
            Interaction::default(),
            crate::win::Tip(String::new()),
            ActionBarTip(slot),
            // Clicking a tile uses it (`bar_clicks`), never a world swing.
            Blocks,
        ))
        .with_children(|s| {
            // Rendered icon fills the slot behind the text layers.
            s.spawn((
                ImageNode::default(),
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    ..default()
                },
                Visibility::Hidden,
                ActionBarIcon(slot),
            ));
            // Cooldown sweep (hidden by default): anchored to the bottom, its
            // height is the fraction of the cooldown still to run. Spawned
            // before the key and name so they draw on top of it (UI-12).
            s.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    bottom: Val::Px(0.0),
                    ..default()
                },
                BackgroundColor(COOLDOWN_OVERLAY),
                Visibility::Hidden,
                ActionBarCooldown(slot),
            ))
            .with_children(|o| {
                // The sweep's leading edge, so the remaining time reads.
                o.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(3.0),
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        ..default()
                    },
                    BackgroundColor(COOLDOWN_EDGE),
                    Visibility::Hidden,
                    ActionBarCdEdge(slot),
                ));
            });
            // Key hint (top).
            s.spawn((
                Text::new(key),
                TextFont { font_size: FONT_KEY, ..default() },
                TextColor(TEXT_DIM),
                BarKey(slot),
            ));
            // Ability name (centre).
            let default_name = if slot == 0 { "Attack" } else { "" };
            s.spawn((
                Text::new(default_name),
                TextFont { font_size: FONT_SLOT, ..default() },
                TextColor(TEXT_COLOR),
                TextLayout::new_with_justify(JustifyText::Center),
                Node { max_width: Val::Px(TILE_PX - 4.0), ..default() },
                ActionBarLabel(slot),
            ));
        });
}

// ── Quest tracker (right side) ───────────────────────────────────────────────

fn spawn_quest_tracker(commands: &mut Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                // Below the minimap (win/minimap.rs), which owns the corner.
                top: Val::Px(220.0),
                right: Val::Px(14.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(8.0)),
                row_gap: Val::Px(2.0),
                min_width: Val::Px(180.0),
                max_width: Val::Px(240.0),
                // `fit_hud` caps the height to the screen; long logs clip.
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(PANEL),
            Visibility::Hidden,
            QuestTrackerRoot,
            Interaction::default(),
            Blocks,
        ))
        .with_children(|panel| {
            // Title.
            panel.spawn((
                Text::new("Quests"),
                TextFont { font_size: FONT_STAT, ..default() },
                TextColor(GOLD_ACCENT),
            ));
            // Dynamic quest lines (filled by update_ui).
            panel.spawn((
                Text::new(""),
                TextFont { font_size: FONT_LABEL, ..default() },
                TextColor(TEXT_COLOR),
                QuestTrackerText,
            ));
        });
}

// ── Chat (bottom-left) ───────────────────────────────────────────────────────

fn spawn_chat(commands: &mut Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(16.0),
                left: Val::Px(CHAT_LEFT),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                width: Val::Px(CHAT_MAX),
                ..default()
            },
            ChatRoot,
            HudPreLogin,
        ))
        .with_children(|chat| {
            // Log area.
            chat.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    // Bottom-anchored: when wrapped lines overflow the box
                    // the OLDEST text is clipped, never the newest line.
                    justify_content: JustifyContent::FlexEnd,
                    padding: UiRect::all(Val::Px(6.0)),
                    max_height: Val::Px(160.0),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(PANEL),
                Interaction::default(),
                Blocks,
                ChatLogPanel,
            ))
            .with_children(|log_panel| {
                log_panel.spawn((
                    Text::new(""),
                    TextFont { font_size: FONT_CHAT, ..default() },
                    TextColor(TEXT_COLOR),
                    ChatLogText,
                ));
            });

            // Input bar.
            chat.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(6.0), Val::Px(4.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(PANEL),
                BorderColor(SLOT_BORDER),
                Visibility::Hidden,
                ChatInputBar,
                Interaction::default(),
                Blocks,
            ))
            .with_children(|input_bg| {
                input_bg.spawn((
                    Text::new(""),
                    TextFont { font_size: FONT_CHAT, ..default() },
                    TextColor(TEXT_COLOR),
                    ChatInputText,
                ));
            });
        });
}

/// Tooltip text for an action-bar ability at the player's level.
pub fn ability_tip(ab: &antediluvia_sim::abilities::Ability, level: u32) -> String {
    let res = match class_resource(ab.class) {
        Resource::Stamina => "stamina",
        _ => "mana",
    };
    let mut lines = vec![ab.name.to_string()];
    let mut facts = Vec::new();
    if ab.cost > 0 {
        facts.push(format!("{} {res}", ab.cost));
    }
    facts.push(if ab.cast > 0.0 { format!("{:.1}s cast", ab.cast) } else { "Instant".into() });
    if ab.cooldown > 0.0 {
        facts.push(format!("{:.0}s cooldown", ab.cooldown));
    }
    if ab.range > 0.0 {
        facts.push(format!("{:.0} range", ab.range));
    }
    lines.push(facts.join(" · "));
    lines.push(ab.desc.to_string());
    if level < ab.min_level {
        lines.push(format!("Learned at level {}", ab.min_level));
    }
    lines.join("\n")
}

/// Keep each action-bar tile's tooltip in step with the class and level.
pub fn update_action_tips(session: Res<Session>, mut q: Query<(&ActionBarTip, &mut crate::win::Tip)>) {
    if !session.is_changed() {
        return;
    }
    let bar = session.class.map(class_bar).unwrap_or_default();
    let level = session.sheet.as_ref().map_or(1, |c| c.level);
    for (slot, mut tip) in q.iter_mut() {
        let text = match slot.0 {
            0 => "Attack\nA basic swing at your target. Click the world (or press the key) to attack.".to_string(),
            n => bar.get(n as usize - 1).map(|ab| ability_tip(ab, level)).unwrap_or_default(),
        };
        if tip.0 != text {
            tip.0 = text;
        }
    }
}

// ─── Action bar state (UI-05, UI-10, UI-12) ──────────────────────────────────

/// Fraction of a (start, end) window still to run at `now`.
fn remaining(now: f32, (start, end): (f32, f32)) -> f32 {
    if now >= end || end <= start { 0.0 } else { ((end - now) / (end - start)).clamp(0.0, 1.0) }
}

/// What one bar tile shows right now.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TileState {
    /// The tile is on the bar at all: the attack, or a slot the kit fills.
    pub shown: bool,
    /// Fraction of its cooldown still to run (1.0 while locked).
    pub frac: f32,
    /// Not learned yet at this level.
    pub locked: bool,
    /// Not enough mana / stamina for it right now.
    pub short: bool,
}

/// State of bar tile `slot` (0 = attack, 1..=10 = the class kit).
pub fn tile_state(slot: u8, session: &Session, cooldowns: &Cooldowns, now: f32) -> TileState {
    if slot == 0 {
        let frac = (cooldowns.gcd_until - now).clamp(0.0, 1.0);
        return TileState { shown: true, frac, locked: false, short: false };
    }
    let bar = session.class.map(class_bar).unwrap_or_default();
    let Some(ab) = bar.get(slot as usize - 1) else { return TileState::default() };
    let sheet = session.sheet.as_ref();
    let level = sheet.map_or(1, |c| c.level);
    if level < ab.min_level {
        return TileState { shown: true, frac: 1.0, locked: true, short: false };
    }
    let have = sheet.map_or(0, |c| match class_resource(ab.class) {
        Resource::Stamina => c.stamina,
        Resource::Mana => c.mana,
    });
    let frac = session
        .ability_cd
        .get(ab.id)
        .map_or(0.0, |w| remaining(now, *w))
        .max(remaining(now, session.gcd));
    TileState { shown: true, frac, locked: false, short: ab.cost > 0 && have < ab.cost }
}

/// What clicking bar tile `slot` sends: the same message as its key.
/// Locked and empty tiles send nothing.
pub fn tile_msg(slot: u8, class: Option<Class>, level: u32) -> Option<ClientMsg> {
    if slot == 0 {
        return Some(ClientMsg::Attack);
    }
    let bar = class.map(class_bar).unwrap_or_default();
    bar.get(slot as usize - 1)
        .filter(|ab| level >= ab.min_level)
        .map(|ab| ClientMsg::Cast { ability: ab.id.into() })
}

/// Number of tiles on the bar: the attack plus the class kit.
pub fn bar_tiles(class: Option<Class>) -> usize {
    1 + class.map_or(0, |c| class_bar(c).len().min(BAR_SLOTS))
}

/// Click-to-cast (UI-05): pressing a tile does what its key does.
pub fn bar_clicks(
    q: Query<(&Interaction, &ActionBarTip), Changed<Interaction>>,
    session: Res<Session>,
    menu_open: Res<crate::menu::MenuOpen>,
    tx: Res<crate::net::NetTx>,
    time: Res<Time>,
    mut cooldowns: ResMut<Cooldowns>,
) {
    if menu_open.0 || session.builder.is_some() || session.sheet.is_none() {
        return;
    }
    let level = session.sheet.as_ref().map_or(1, |c| c.level);
    for (i, tile) in &q {
        if *i != Interaction::Pressed {
            continue;
        }
        if let Some(msg) = tile_msg(tile.0, session.class, level) {
            if tile.0 == 0 {
                cooldowns.trigger(0, time.elapsed_secs());
            }
            tx.send(msg);
        }
    }
}

/// Hide the in-world HUD while the character builder is active (or before
/// login completes) so unit frames and action-bar tiles never bleed behind
/// the character creation panel.
pub fn toggle_hud_for_builder(
    session: Res<Session>,
    mut hud: Query<&mut Visibility, With<HudPreLogin>>,
) {
    let show = session.builder.is_none() && session.sheet.is_some();
    for mut v in &mut hud {
        set_vis(&mut v, show);
    }
}

/// Hide the tiles the kit leaves empty, tint the border of locked tiles and
/// of those the player cannot pay for, and draw the sweep's leading edge.
#[allow(clippy::type_complexity)]
pub fn update_bar_state(
    session: Res<Session>,
    time: Res<Time>,
    cooldowns: Res<Cooldowns>,
    mut tiles: Query<(&ActionBarTip, &mut Node, &mut BorderColor)>,
    mut edges: Query<(&ActionBarCdEdge, &mut Visibility)>,
) {
    let now = time.elapsed_secs();
    let stamina = session.class.is_some_and(|c| class_resource(c) == Resource::Stamina);
    for (tile, mut node, mut border) in &mut tiles {
        let st = tile_state(tile.0, &session, &cooldowns, now);
        let display = if st.shown { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        let want = if st.locked {
            LOCKED_BORDER
        } else if st.short {
            if stamina { NO_STAMINA_BORDER } else { NO_MANA_BORDER }
        } else {
            SLOT_BORDER
        };
        if border.0 != want {
            border.0 = want;
        }
    }
    for (edge, mut vis) in &mut edges {
        let st = tile_state(edge.0, &session, &cooldowns, now);
        set_vis(&mut vis, !st.locked && st.frac > 0.0 && st.frac < 1.0);
    }
}

/// Where the bottom HUD goes on a given screen (UI-10).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudFit {
    /// Width of the chat column.
    pub chat_w: f32,
    /// Bottom of the action bar; the cast bar and hint ride above it.
    pub bar_bottom: f32,
    /// Left edge of the row the bar is centred in (0 = centred on screen).
    pub bar_anchor_left: f32,
    /// Tallest the quest tracker may grow.
    pub tracker_max_h: f32,
}

/// Width of a bar of `tiles` tiles, padding included.
pub fn bar_width(tiles: usize) -> f32 {
    let n = tiles.max(1) as f32;
    n * TILE_PX + (n - 1.0) * TILE_GAP + 12.0
}

/// Where the bar's left edge lands for a given `bar_anchor_left`.
#[cfg(test)]
pub fn bar_left(sw: f32, tiles: usize, anchor_left: f32) -> f32 {
    (anchor_left + sw - bar_width(tiles)) / 2.0
}

/// Chat and bar never overlap: below ~1100 px the chat narrows to the room
/// left of the centred bar; below that the bar moves to the right edge; and
/// when even that leaves no room for the narrowest chat, the bar moves up
/// above the chat stack.
pub fn hud_fit(sw: f32, sh: f32, tiles: usize) -> HudFit {
    let bar_w = bar_width(tiles);
    let centred_room = (sw - bar_w) / 2.0 - CHAT_LEFT - CHAT_GAP;
    let right_left = sw - CHAT_LEFT - bar_w; // bar flush with the right margin
    let right_room = right_left - CHAT_LEFT - CHAT_GAP;
    let (chat_w, bar_bottom, bar_anchor_left) = if centred_room >= CHAT_MIN {
        (centred_room.min(CHAT_MAX), BAR_BOTTOM, 0.0)
    } else if right_room >= CHAT_MIN {
        // Centred in [anchor, sw] == starting at `right_left`.
        (right_room.min(CHAT_MAX), BAR_BOTTOM, 2.0 * right_left + bar_w - sw)
    } else {
        (CHAT_MAX.min(sw - 2.0 * CHAT_LEFT).max(120.0), CHAT_STACK_TOP, 0.0)
    };
    // The tracker starts under the minimap (top 220) and stops clear of the
    // bottom HUD.
    let tracker_max_h = (sh - 220.0 - BAR_OUTER_H - 24.0).max(120.0);
    HudFit { chat_w, bar_bottom, bar_anchor_left, tracker_max_h }
}

/// Apply [`hud_fit`] for the current screen and kit.
#[allow(clippy::type_complexity)]
pub fn fit_hud(
    windows: Query<&Window>,
    session: Res<Session>,
    mut nodes: ParamSet<(
        Query<&mut Node, With<ChatRoot>>,
        Query<&mut Node, With<ActionBarAnchor>>,
        Query<&mut Node, With<crate::castbar::CastBarRoot>>,
        Query<&mut Node, With<crate::win::markers::HintRow>>,
        Query<&mut Node, With<QuestTrackerRoot>>,
        Query<&mut Node, With<crate::win::chattabs::ChatTabStrip>>,
    )>,
    mut last: Local<Option<(HudFit, bool)>>,
) {
    let (sw, sh) = crate::shots::screen_size(windows.iter().next());
    let fit = hud_fit(sw, sh, bar_tiles(session.class));
    // Until a calling is picked, the picker lifts the bar and the hint.
    let picking = session.class.is_none();
    if *last == Some((fit, picking)) {
        return;
    }
    *last = Some((fit, picking));
    for mut n in nodes.p0().iter_mut() {
        n.width = Val::Px(fit.chat_w);
    }
    for mut n in nodes.p1().iter_mut() {
        n.bottom = Val::Px(fit.bar_bottom);
        n.left = Val::Px(fit.bar_anchor_left);
    }
    // Cast bar and the "press F" hint sit above the bar wherever it is.
    for mut n in nodes.p2().iter_mut() {
        n.bottom = Val::Px(fit.bar_bottom + BAR_OUTER_H + 24.0);
    }
    for mut n in nodes.p3().iter_mut() {
        n.bottom = Val::Px(fit.bar_bottom + BAR_OUTER_H + if picking { 122.0 } else { 52.0 });
    }
    for mut n in nodes.p4().iter_mut() {
        n.max_height = Val::Px(fit.tracker_max_h);
    }
    for mut n in nodes.p5().iter_mut() {
        n.max_width = Val::Px(fit.chat_w);
    }
}

/// Quest tracker lines: at most [`TRACKER_SHOWN`] quests, then "+N more".
pub fn tracker_text(party: &[String], cs: &antediluvia_protocol::CharacterSheet) -> String {
    let mut lines = String::new();
    // Party roster (P1) rides at the top of the tracker panel.
    if !party.is_empty() {
        lines.push_str(&format!("! Party: {}\n", party.join(", ")));
    }
    for name in cs.quests.keys().take(TRACKER_SHOWN) {
        if !lines.is_empty() {
            lines.push('\n');
        }
        // Theme-pillar quests (C08) carry their pillar as a prefix.
        let theme = if name.starts_with("fa_") { "[Forbidden Arts] " } else { "" };
        // Title, objective and real progress (win/questlog.rs).
        lines.push_str(&format!("* {theme}{}", crate::win::questlog::tracker_line(name, cs)));
    }
    let more = cs.quests.len().saturating_sub(TRACKER_SHOWN);
    if more > 0 {
        lines.push_str(&format!("\n+{more} more (L opens the quest log)"));
    }
    lines
}

/// Drive player frame + action bar elements from `Session` each frame.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update_ui_frames(
    session: Res<Session>,
    time: Res<Time>,
    cooldowns: Res<Cooldowns>,
    mut q_name: Query<&mut Text, (With<PlayerNameText>, Without<PlayerLevelText>, Without<HpText>, Without<MpText>, Without<ActionBarLabel>, Without<ClassSelectText>)>,
    mut q_level: Query<&mut Text, (With<PlayerLevelText>, Without<PlayerNameText>, Without<HpText>, Without<MpText>, Without<ActionBarLabel>, Without<ClassSelectText>)>,
    mut q_hp_fill: Query<&mut Node, (With<HpFill>, Without<MpFill>, Without<XpFill>, Without<ActionBarCooldown>)>,
    mut q_hp_text: Query<&mut Text, (With<HpText>, Without<PlayerNameText>, Without<PlayerLevelText>, Without<MpText>, Without<ActionBarLabel>, Without<ClassSelectText>)>,
    mut q_mp_fill: Query<(&mut Node, &mut BackgroundColor), (With<MpFill>, Without<HpFill>, Without<XpFill>, Without<ActionBarCooldown>)>,
    mut q_mp_text: Query<&mut Text, (With<MpText>, Without<PlayerNameText>, Without<PlayerLevelText>, Without<HpText>, Without<ActionBarLabel>, Without<ClassSelectText>)>,
    mut q_xp_fill: Query<&mut Node, (With<XpFill>, Without<HpFill>, Without<MpFill>, Without<ActionBarCooldown>)>,
    mut q_action_labels: Query<(&ActionBarLabel, &mut Text), (Without<PlayerNameText>, Without<PlayerLevelText>, Without<HpText>, Without<MpText>, Without<ClassSelectText>)>,
    asset_server: Res<AssetServer>,
    mut icon_cache: Local<[String; BAR_TILES]>,
    mut q_icons: Query<(&ActionBarIcon, &mut ImageNode, &mut Visibility), (Without<ActionBarCooldown>, Without<QuestTrackerRoot>, Without<ClassSelectText>, Without<ChatInputBar>)>,
    mut q_cd_overlay: Query<(&ActionBarCooldown, &mut Visibility, &mut Node), (Without<QuestTrackerRoot>, Without<ActionBarIcon>, Without<HpFill>, Without<MpFill>, Without<XpFill>)>,
    mut q_class_select: Query<&mut Node, (With<ClassSelectText>, Without<HpFill>, Without<MpFill>, Without<XpFill>, Without<ActionBarCooldown>, Without<ActionBarIcon>, Without<QuestTrackerRoot>, Without<ChatInputBar>)>,
) {
    let now = time.elapsed_secs();
    let sheet = session.sheet.as_ref();

    // ── Player frame ─────────────────────────────────────────────────────
    if let Some(cs) = sheet {
        if let Ok(mut t) = q_name.get_single_mut() {
            set_text(&mut t, &cs.name);
        }
        if let Ok(mut t) = q_level.get_single_mut() {
            // Unit frame shows lineage + standing once chosen (C10).
            let line = match cs.faction.as_deref() {
                Some(f) => {
                    let rep = cs.reputation.get(f).copied().unwrap_or(0);
                    let rank = match rep {
                        i32::MIN..=2999 => "neutral",
                        3000..=8999 => "friendly",
                        9000..=20999 => "honored",
                        _ => "revered",
                    };
                    format!("Lv {} | {f} ({rank})", cs.level)
                }
                None => format!("Lv {}", cs.level),
            };
            set_text(&mut t, &line);
        }

        // HP bar.
        let hp_frac = if cs.max_health > 0 {
            (cs.health.max(0) as f32 / cs.max_health as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if let Ok(mut n) = q_hp_fill.get_single_mut() {
            set_width(&mut n, hp_frac);
        }
        if let Ok(mut t) = q_hp_text.get_single_mut() {
            set_text(&mut t, &format!("{} / {}", cs.health.max(0), cs.max_health));
        }

        // Resource bar: mana, or stamina for the classes that spend it.
        let stamina = cs.class.is_some_and(|c| class_resource(c) == Resource::Stamina);
        let (cur, max, label, color) = if stamina {
            (cs.stamina, cs.max_stamina, "Stamina", STAMINA_COLOR)
        } else {
            (cs.mana, cs.max_mana, "Mana", MP_COLOR)
        };
        let mp_frac = if max > 0 { (cur.max(0) as f32 / max as f32).clamp(0.0, 1.0) } else { 0.0 };
        if let Ok((mut n, mut bg)) = q_mp_fill.get_single_mut() {
            set_width(&mut n, mp_frac);
            if bg.0 != color {
                bg.0 = color;
            }
        }
        if let Ok(mut t) = q_mp_text.get_single_mut() {
            set_text(&mut t, &format!("{label} {} / {}", cur.max(0), max));
        }

        // XP bar.
        let xp_frac = if cs.max_xp > 0 {
            (cs.xp as f32 / cs.max_xp as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if let Ok(mut n) = q_xp_fill.get_single_mut() {
            set_width(&mut n, xp_frac);
        }
    }

    // ── Action bar (B03): 10 class slots after the attack tile ────────────
    let bar = session.class.map(class_bar).unwrap_or_default();
    let level = sheet.map_or(1, |c| c.level);
    for (label, mut text) in q_action_labels.iter_mut() {
        let pretty = match label.0 {
            0 if has_ability_icon("attack") => String::new(),
            0 => "Attack".to_string(),
            n => match bar.get(n as usize - 1) {
                None => String::new(),
                Some(ab) if level < ab.min_level => format!("Lv {}", ab.min_level),
                Some(ab) => match session.ability_cd.get(ab.id) {
                    // Long cooldowns count down in seconds.
                    Some((_, end)) if *end - now > 1.5 => format!("{:.0}s", *end - now),
                    // Iconed abilities show their name in the tooltip.
                    _ if has_ability_icon(ab.id) => String::new(),
                    _ => ab.name.to_string(),
                },
            },
        };
        if **text != pretty {
            **text = pretty;
        }
    }

    // Ability icons. The cache holds the ability id, so the path is only
    // built (and the image only reloaded) when a slot's ability changes.
    for (icon, mut img, mut vis) in q_icons.iter_mut() {
        let id: Option<&str> = match icon.0 {
            0 => Some("attack"),
            n => bar
                .get(n as usize - 1)
                .filter(|ab| level >= ab.min_level)
                .map(|ab| ab.id),
        };
        let cache = &mut icon_cache[(icon.0 as usize).min(BAR_TILES - 1)];
        match id.and_then(|id| ability_icon(id).map(|p| (id, p))) {
            None => {
                cache.clear();
                set_vis(&mut vis, false);
            }
            Some((id, path)) => {
                if cache != id {
                    *cache = id.to_string();
                    img.image = asset_server.load(path);
                }
                set_vis(&mut vis, true);
            }
        }
    }

    // Cooldown sweeps: the dark overlay drains downward as the ability (or
    // the global cooldown) recovers. Level-locked slots stay fully dark.
    for (cd, mut vis, mut node) in q_cd_overlay.iter_mut() {
        let frac = tile_state(cd.0, &session, &cooldowns, now).frac;
        let want = Val::Percent(frac * 100.0);
        if node.height != want {
            node.height = want;
        }
        set_vis(&mut vis, frac > 0.0);
    }

    // The class choice under the bar, until a class is chosen.
    // `Display` rather than `Visibility`, so the bar sits lower without it.
    if let Ok(mut node) = q_class_select.get_single_mut() {
        let want = if session.class.is_none() && session.sheet.is_some() { Display::Flex } else { Display::None };
        if node.display != want {
            node.display = want;
        }
    }
}

/// Drive quest tracker + chat panels from `Session` each frame.
#[allow(clippy::type_complexity)]
pub fn update_ui_panels(
    session: Res<Session>,
    wins: Res<crate::win::WinState>,
    mut q_quest_root: Query<&mut Visibility, (With<QuestTrackerRoot>, Without<ChatInputBar>)>,
    mut q_quest_text: Query<&mut Text, (With<QuestTrackerText>, Without<ChatLogText>, Without<ChatInputText>)>,
    mut q_chat_log: Query<&mut Text, (With<ChatLogText>, Without<QuestTrackerText>, Without<ChatInputText>)>,
    mut q_chat_input_text: Query<&mut Text, (With<ChatInputText>, Without<QuestTrackerText>, Without<ChatLogText>)>,
    mut q_chat_input_bar: Query<&mut Visibility, (With<ChatInputBar>, Without<QuestTrackerRoot>)>,
) {
    let sheet = session.sheet.as_ref();

    // ── Quest tracker ────────────────────────────────────────────────────
    if let Some(cs) = sheet {
        let has_quests = !cs.quests.is_empty();
        if let Ok(mut vis) = q_quest_root.get_single_mut() {
            set_vis(&mut vis, has_quests);
        }
        if has_quests {
            if let Ok(mut t) = q_quest_text.get_single_mut() {
                set_text(&mut t, &tracker_text(&session.party, cs));
            }
        }
    }

    // ── Chat log ─────────────────────────────────────────────────────────
    if let Ok(mut t) = q_chat_log.get_single_mut() {
        // Eight lines of the selected chat tab (win/chattabs.rs), scrolled
        // back by the wheel or PageUp (UI-03).
        use crate::win::chattabs::{visible_window, CHAT_LINES};
        let (visible, below) = visible_window(&session.chat_log, wins.chat_tab, CHAT_LINES, wins.chat_scroll);
        let mut joined = visible.join("\n");
        if below > 0 {
            joined.push_str(&format!("\n-- {below} newer below (PageDown) --"));
        }
        if **t != joined {
            **t = joined;
        }
    }

    // ── Chat input ───────────────────────────────────────────────────────
    if let Ok(mut vis) = q_chat_input_bar.get_single_mut() {
        set_vis(&mut vis, session.chat_active);
    }
    if session.chat_active {
        if let Ok(mut t) = q_chat_input_text.get_single_mut() {
            let display = format!("Say: {}_", session.chat_input);
            if **t != display {
                **t = display;
            }
        }
    }
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

// The HUD systems run every frame. Writing through a `Mut` marks the
// component changed even when the value is the same, and a changed `Text` or
// `Node` is laid out again; these write only when the value really differs.

pub(crate) fn set_text(t: &mut Mut<Text>, s: &str) {
    if t.0 != s {
        t.0.clear();
        t.0.push_str(s);
    }
}

/// Bar fill width as a whole-tenth percentage of `frac` (0..=1).
pub(crate) fn set_width(n: &mut Mut<Node>, frac: f32) {
    let frac = if frac.is_finite() { frac.clamp(0.0, 1.0) } else { 0.0 };
    let want = Val::Percent((frac * 1000.0).round() / 10.0);
    if n.width != want {
        n.width = want;
    }
}

pub(crate) fn set_vis(v: &mut Mut<Visibility>, shown: bool) {
    let want = if shown { Visibility::Inherited } else { Visibility::Hidden };
    if **v != want {
        **v = want;
    }
}

#[cfg(test)]
mod change_tests {
    use super::*;
    use bevy::ecs::world::World;

    /// The tooltip names the ability, its cost in the class resource, and
    /// the level gate while it is still locked.
    #[test]
    fn ability_tooltips_carry_name_cost_and_gate() {
        let ab = antediluvia_sim::abilities::ability("fires_of_hermon").unwrap();
        let locked = ability_tip(ab, 1);
        assert!(locked.starts_with("Fires of Hermon\n"));
        assert!(locked.contains("mana"));
        assert!(locked.contains(&format!("Learned at level {}", ab.min_level)));
        assert!(!ability_tip(ab, 60).contains("Learned at level"));
        let rend = antediluvia_sim::abilities::ability("rend").unwrap();
        assert!(ability_tip(rend, 60).contains("stamina"));
    }

    fn warden(level: u32) -> Session {
        let mut sheet = antediluvia_sim::world::new_character("Tester");
        sheet.class = Some(Class::Warden);
        sheet.level = level;
        sheet.mana = 0;
        Session { class: Some(Class::Warden), sheet: Some(sheet), ..Session::default() }
    }

    /// UI-05: a tile click sends what its key sends; locked or empty tiles
    /// send nothing.
    #[test]
    fn tile_clicks_send_the_key_message() {
        assert!(matches!(tile_msg(0, None, 1), Some(ClientMsg::Attack)));
        assert!(tile_msg(1, None, 1).is_none(), "classless: only the attack tile");
        let kit = class_bar(Class::Warden);
        assert!(matches!(tile_msg(1, Some(Class::Warden), 60), Some(ClientMsg::Cast { ability }) if ability == kit[0].id));
        let last = kit.len() as u8;
        let gate = kit[last as usize - 1].min_level;
        assert!(gate > 1, "the last warden ability is gated");
        assert!(tile_msg(last, Some(Class::Warden), gate - 1).is_none(), "locked");
        assert!(tile_msg(last, Some(Class::Warden), gate).is_some());
        assert!(tile_msg(last + 1, Some(Class::Warden), 60).is_none(), "past the kit");
    }

    /// UI-10/12: empty tiles hide, locked ones stay dark, a tile the player
    /// cannot pay for says so, and the sweep runs from 1 to 0.
    #[test]
    fn tile_state_tracks_kit_lock_resource_and_cooldown() {
        let cd = Cooldowns::default();
        let s = warden(1);
        let kit = class_bar(Class::Warden);
        assert_eq!(bar_tiles(Some(Class::Warden)), 1 + kit.len());
        assert_eq!(bar_tiles(None), 1);
        assert!(tile_state(0, &s, &cd, 0.0).shown);
        assert!(!tile_state(kit.len() as u8 + 1, &s, &cd, 0.0).shown, "empty slot is hidden");
        let last = tile_state(kit.len() as u8, &s, &cd, 0.0);
        assert!(last.locked && last.frac == 1.0);
        let first = tile_state(1, &s, &cd, 0.0);
        assert!(!first.locked);
        assert_eq!(first.short, kit[0].cost > 0, "no mana: anything with a cost is short");
        let mut s = warden(60);
        s.ability_cd.insert(kit[0].id.to_string(), (10.0, 20.0));
        assert!((tile_state(1, &s, &cd, 15.0).frac - 0.5).abs() < 1e-5);
        assert_eq!(tile_state(1, &s, &cd, 25.0).frac, 0.0);
        let mut cd = Cooldowns::default();
        cd.trigger(0, 5.0);
        assert!(tile_state(0, &s, &cd, 5.5).frac > 0.0);
        assert_eq!(tile_state(0, &s, &cd, 6.5).frac, 0.0);
    }

    /// UI-10: chat and bar never overlap, at the sizes players use.
    #[test]
    fn chat_and_bar_never_overlap() {
        let tiles = bar_tiles(Some(Class::Warrior));
        for (sw, sh) in [(1600.0, 900.0), (1280.0, 720.0), (1100.0, 700.0), (1024.0, 768.0), (800.0, 600.0), (640.0, 480.0), (2560.0, 1440.0)] {
            let f = hud_fit(sw, sh, tiles);
            let left = bar_left(sw, tiles, f.bar_anchor_left);
            assert!(left >= 0.0 && left + bar_width(tiles) <= sw + 0.01, "{sw}x{sh}: bar off screen {f:?}");
            let side_by_side = CHAT_LEFT + f.chat_w + CHAT_GAP <= left + 0.01;
            let stacked = f.bar_bottom >= CHAT_STACK_TOP;
            assert!(side_by_side || stacked, "{sw}x{sh}: {f:?}");
            assert!(f.chat_w >= 120.0 && CHAT_LEFT + f.chat_w <= sw, "{sw}x{sh}: {f:?}");
            assert!(f.tracker_max_h >= 120.0);
        }
        // Wide screens keep the full chat with the bar at the bottom.
        assert_eq!(
            hud_fit(1600.0, 900.0, tiles),
            HudFit { chat_w: CHAT_MAX, bar_bottom: BAR_BOTTOM, bar_anchor_left: 0.0, tracker_max_h: 900.0 - 220.0 - BAR_OUTER_H - 24.0 }
        );
        assert_eq!(hud_fit(1280.0, 720.0, tiles).chat_w, CHAT_MAX);
        // 1024 wide: the chat narrows, the bar stays at the bottom.
        let f = hud_fit(1024.0, 768.0, tiles);
        assert!(f.chat_w < CHAT_MAX && f.bar_bottom == BAR_BOTTOM, "{f:?}");
        // 800 wide: the bar moves to the right edge, still at the bottom.
        let f = hud_fit(800.0, 600.0, tiles);
        assert!(f.bar_bottom == BAR_BOTTOM && f.bar_anchor_left > 0.0, "{f:?}");
        assert_eq!(bar_left(800.0, tiles, f.bar_anchor_left) + bar_width(tiles), 800.0 - CHAT_LEFT);
        // 640 wide: no room at all beside it, so it moves up.
        assert_eq!(hud_fit(640.0, 480.0, tiles).bar_bottom, CHAT_STACK_TOP);
    }

    /// UI-10: the tracker lists five quests, then says how many more.
    #[test]
    fn tracker_caps_at_five_quests() {
        let mut cs = antediluvia_sim::world::new_character("Tester");
        cs.quests.clear();
        for q in antediluvia_sim::quests::QUESTS.iter().take(8) {
            cs.quests.insert(q.id.to_string(), 0);
        }
        let t = tracker_text(&[], &cs);
        assert_eq!(t.matches("* ").count(), TRACKER_SHOWN, "{t}");
        assert!(t.ends_with("+3 more (L opens the quest log)"), "{t}");
        cs.quests = cs.quests.into_iter().take(2).collect();
        assert!(!tracker_text(&["Abel".into()], &cs).contains("more"));
        assert!(tracker_text(&["Abel".into()], &cs).starts_with("! Party: Abel"));
    }

    /// Every ability (and the plain attack) has its rendered icon on disk.
    #[test]
    fn every_ability_has_an_icon_file() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let mut ids: Vec<&str> = antediluvia_sim::abilities::ABILITIES.iter().map(|a| a.id).collect();
        ids.push("attack");
        assert!(ids.len() >= 65, "expected 64 abilities + attack, got {}", ids.len());
        for id in ids {
            let path = ability_icon(id).expect("known ability");
            assert!(root.join(&path).is_file(), "missing icon {path}");
        }
        assert!(ability_icon("no_such_ability").is_none());
    }

    /// Review regression: an unchanged HUD value must not mark its component
    /// changed (that re-ran text and UI layout every frame).
    #[test]
    fn hud_setters_only_touch_on_real_change() {
        let mut world = World::new();
        let e = world.spawn((Text::new("100 / 100"), Node::default(), Visibility::Hidden)).id();
        world.clear_trackers();
        {
            let mut t = world.get_mut::<Text>(e).unwrap();
            set_text(&mut t, "100 / 100");
            assert!(!t.is_changed(), "same text must not count as a change");
            set_text(&mut t, "90 / 100");
            assert!(t.is_changed());
            assert_eq!(t.0, "90 / 100");
        }
        {
            let mut n = world.get_mut::<Node>(e).unwrap();
            set_width(&mut n, 0.5);
            assert_eq!(n.width, Val::Percent(50.0));
        }
        world.clear_trackers();
        {
            let mut n = world.get_mut::<Node>(e).unwrap();
            set_width(&mut n, 0.5);
            set_width(&mut n, 0.50004);
            assert!(!n.is_changed(), "same width must not count as a change");
            set_width(&mut n, f32::NAN);
            assert_eq!(n.width, Val::Percent(0.0), "a bad fraction from the server draws an empty bar");
            set_width(&mut n, 7.0);
            assert_eq!(n.width, Val::Percent(100.0));
        }
        {
            let mut v = world.get_mut::<Visibility>(e).unwrap();
            set_vis(&mut v, false);
            assert!(!v.is_changed());
            set_vis(&mut v, true);
            assert!(v.is_changed() && *v == Visibility::Inherited);
        }
    }
}

/// Fill the target frame from `Session.target`; hide it when nothing is near.
pub fn update_target_frame(
    session: Res<Session>,
    mut q_root: Query<&mut Visibility, With<TargetFrameRoot>>,
    mut q_name: Query<&mut Text, (With<TargetNameText>, Without<TargetHpText>)>,
    mut q_hp: Query<&mut Text, (With<TargetHpText>, Without<TargetNameText>)>,
    mut q_fill: Query<&mut Node, With<TargetHpFill>>,
) {
    let Ok(mut vis) = q_root.get_single_mut() else { return };
    match &session.target {
        Some((name, hp, max)) => {
            if *vis != Visibility::Visible {
                *vis = Visibility::Visible;
            }
            if let Ok(mut t) = q_name.get_single_mut() {
                set_text(&mut t, name);
            }
            if let Ok(mut t) = q_hp.get_single_mut() {
                set_text(&mut t, &format!("{} / {}", hp.max(&0), max));
            }
            if let Ok(mut n) = q_fill.get_single_mut() {
                set_width(&mut n, if *max > 0 { *hp.max(&0) as f32 / *max as f32 } else { 0.0 });
            }
        }
        None => set_vis(&mut vis, false),
    }
}

/// Who the target is busy with, in words: "On you", "On Tamar, 60%".
pub fn target_of_words(of: Option<&(u64, String, f32, bool)>, me: Option<u64>) -> (String, bool) {
    match of {
        Some((id, ..)) if Some(*id) == me => ("Attacking you".into(), true),
        Some((_, name, hp, _)) => (format!("Attacking {} ({}%)", crate::win::pretty(name), (hp * 100.0).ceil() as i32), false),
        None => ("Tab: next enemy".into(), false),
    }
}

pub fn update_target_of(session: Res<Session>, mut q: Query<(&mut Text, &mut TextColor), With<TargetOfText>>) {
    let (words, me) = target_of_words(session.target_of.as_ref(), session.my_id);
    for (mut t, mut c) in &mut q {
        set_text(&mut t, &words);
        let want = if me { Color::srgb(1.0, 0.55, 0.42) } else if session.target_of.is_some() { TEXT_COLOR } else { TEXT_DIM };
        if c.0 != want {
            c.0 = want;
        }
    }
}

/// Show and fade the discovery banner from `Session.banner`.
pub fn update_banner(
    time: Res<Time>,
    mut session: ResMut<Session>,
    mut q: Query<(&mut Text, &mut TextColor), With<BannerText>>,
) {
    let Ok((mut text, mut color)) = q.get_single_mut() else { return };
    match session.banner.as_mut() {
        Some((msg, left)) => {
            *left -= time.delta_secs().min(0.1); // long loading frames must not eat the banner
            let alpha = (*left / 0.8).clamp(0.0, 1.0); // fade out over the last 0.8 s
            set_text(&mut text, msg);
            let want = GOLD_ACCENT.with_alpha(alpha);
            if color.0 != want {
                color.0 = want;
            }
            if *left <= 0.0 {
                session.banner = None;
                **text = String::new();
            }
        }
        None => {
            if !text.is_empty() {
                **text = String::new();
            }
        }
    }
}
