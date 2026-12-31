//! In-game menu (Escape): character summary, world-PvP opt-in/out, help, and
//! a developer section for dev-allowlisted accounts (C14).
//!
//! Client-side only - every button maps to an existing `ClientMsg` and the
//! server re-authorizes each one. The menu is rebuilt fresh on every open so
//! labels (PvP state, dev section) are never stale.

use antediluvia_protocol::{Act, ClientMsg, DevCmd};
use bevy::prelude::*;

use crate::net::NetTx;
use crate::Session;

/// True while the menu overlay is up (also used to suppress click-attacks).
#[derive(Resource, Default)]
pub struct MenuOpen(pub bool);

#[derive(Component)]
pub(crate) struct MenuRoot;
/// The menu's panel: it scrolls when it is taller than the screen.
#[derive(Component)]
pub(crate) struct MenuPanel;

#[derive(Component)]
pub(crate) struct MenuAction(MenuCmd);

#[derive(Clone)]
pub(crate) enum MenuCmd {
    Close,
    TogglePvp,
    Dev(DevCmd),
    Travel(Act),
    /// B10: join or leave the battleground queue.
    Bg(bool),
    /// Open the auction house (UI-01): the server's lot list opens it.
    Auction,
    /// Open one of the classic windows (the keybinds list, UI-08).
    Open(crate::win::Win),
    /// Show the account key so it can be copied (OPS-01).
    AccountKey,
    /// Switch this browser to another account key (OPS-01).
    UseKey,
    /// One-time codes and sign-in (`crate::link`).
    OtherDevices,
    /// Toggle sound mute in-game.
    ToggleMute,
    ToggleMusic,
    /// Step master sound volume down (-1) or up (+1).
    Volume(i8),
}

// ─── Design tokens (match ui.rs) ─────────────────────────────────────────────

const PANEL: Color = Color::srgba(0.08, 0.08, 0.12, 0.96);
const DIM: Color = Color::srgba(0.0, 0.0, 0.0, 0.55);
const TEXT: Color = Color::srgb(0.92, 0.90, 0.85);
const TEXT_DIM: Color = Color::srgb(0.62, 0.60, 0.55);
const GOLD: Color = Color::srgb(0.98, 0.90, 0.55);
const BTN: Color = Color::srgb(0.16, 0.16, 0.20);
const BTN_HOVER: Color = Color::srgb(0.24, 0.24, 0.30);
const BTN_BORDER: Color = Color::srgb(0.45, 0.40, 0.28);

/// Escape toggles the menu. Chat, the character builder, and the dev console
/// own the keyboard while they're up, so the menu stays out of their way.
pub(crate) fn menu_toggle(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    session: Res<Session>,
    audio: Res<crate::audio::AudioAssets>,
    mut menu_open: ResMut<MenuOpen>,
    roots: Query<Entity, With<MenuRoot>>,
    mut wins: ResMut<crate::win::WinState>,
) {
    // `ui menu` (scripted, windowless verification) opens the menu as
    // Escape would.
    let forced = wins.want_menu;
    if forced {
        wins.want_menu = false;
    }
    if !forced {
        if !keys.just_pressed(KeyCode::Escape) {
            return;
        }
        // Escape closes the topmost window first; only with none open does
        // it reach the game menu.
        if wins.esc_consumed {
            return;
        }
    }
    if session.builder.is_some() || session.chat_active || session.dev_input.is_some() || session.link.open {
        return;
    }
    menu_open.0 = !menu_open.0;
    for e in &roots {
        commands.entity(e).despawn_recursive();
    }
    if menu_open.0 {
        build_menu(&mut commands, &session, &audio);
    }
}

pub(crate) fn menu_buttons(
    mut commands: Commands,
    mut q: Query<(&Interaction, &MenuAction), (Changed<Interaction>, With<Button>)>,
    mut menu_open: ResMut<MenuOpen>,
    tx: Res<NetTx>,
    roots: Query<Entity, With<MenuRoot>>,
    mut wins: ResMut<crate::win::WinState>,
    mut session: ResMut<Session>,
    mut audio: ResMut<crate::audio::AudioAssets>,
) {
    for (interaction, action) in &mut q {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match &action.0 {
            MenuCmd::Close => close_menu(&mut commands, &mut menu_open, &roots),
            MenuCmd::TogglePvp => {
                tx.send(ClientMsg::TogglePvp);
                close_menu(&mut commands, &mut menu_open, &roots);
            }
            MenuCmd::Dev(cmd) => {
                tx.send(ClientMsg::Dev { cmd: cmd.clone() });
                // Stay open so testers can chain dev actions.
            }
            MenuCmd::Travel(act) => {
                tx.send(ClientMsg::Travel { act: *act });
                close_menu(&mut commands, &mut menu_open, &roots);
            }
            MenuCmd::AccountKey => {
                close_menu(&mut commands, &mut menu_open, &roots);
                #[cfg(target_arch = "wasm32")]
                {
                    crate::account::show_key(&session.account_id);
                    local(&mut session, "Account key shown. Keep a copy somewhere safe.");
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    for line in crate::account::native_key_lines(&session.account_id) {
                        local(&mut session, &line);
                    }
                }
            }
            MenuCmd::OtherDevices => {
                session.link.open = true;
                session.link.note = None;
                close_menu(&mut commands, &mut menu_open, &roots);
            }
            MenuCmd::UseKey => {
                close_menu(&mut commands, &mut menu_open, &roots);
                #[cfg(target_arch = "wasm32")]
                {
                    let current = session.account_id.clone();
                    let outcome = crate::account::use_other_key(&current);
                    local(&mut session, outcome.line());
                }
                #[cfg(not(target_arch = "wasm32"))]
                {
                    for line in crate::account::native_switch_lines() {
                        local(&mut session, &line);
                    }
                }
            }
            MenuCmd::Open(w) => {
                wins.open(*w);
                close_menu(&mut commands, &mut menu_open, &roots);
            }
            MenuCmd::Auction => {
                tx.send(ClientMsg::AuctionBrowse);
                close_menu(&mut commands, &mut menu_open, &roots);
            }
            MenuCmd::Bg(join) => {
                tx.send(if *join { ClientMsg::BgQueue } else { ClientMsg::BgLeave });
                close_menu(&mut commands, &mut menu_open, &roots);
            }
            MenuCmd::ToggleMute => {
                audio.toggle_mute();
                for e in &roots {
                    commands.entity(e).despawn_recursive();
                }
                build_menu(&mut commands, &session, &audio);
            }
            MenuCmd::ToggleMusic => {
                audio.toggle_music();
                for e in &roots {
                    commands.entity(e).despawn_recursive();
                }
                build_menu(&mut commands, &session, &audio);
            }
            MenuCmd::Volume(step) => {
                audio.step_volume(*step as f32 * 0.25);
                for e in &roots {
                    commands.entity(e).despawn_recursive();
                }
                build_menu(&mut commands, &session, &audio);
            }
        }
    }
}

/// A local feedback line in the chat (shown on every tab).
fn local(session: &mut Session, line: &str) {
    crate::push_chat(session, format!("{}{line}", crate::chatcmd::LOCAL));
}

fn close_menu(
    commands: &mut Commands,
    menu_open: &mut ResMut<MenuOpen>,
    roots: &Query<Entity, With<MenuRoot>>,
) {
    menu_open.0 = false;
    for e in roots {
        commands.entity(e).despawn_recursive();
    }
}

fn build_menu(commands: &mut Commands, session: &Session, audio: &crate::audio::AudioAssets) {
    let (title, sub) = match &session.sheet {
        Some(s) => {
            let class = s.class.map(|c| c.as_str()).unwrap_or("classless");
            let lineage = s.faction.as_deref().unwrap_or("undecided");
            (
                format!("{} - level {} {}", s.name, s.level, class),
                format!(
                    "Lineage: {}   Gold: {}   World PvP: {}",
                    lineage,
                    s.gold,
                    if s.pvp { "ON" } else { "OFF" }
                ),
            )
        }
        None => ("Antediluvia".to_string(), "Not logged in yet.".to_string()),
    };

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(DIM),
            // Above the classic windows (`win`), which rebuild while open.
            GlobalZIndex(50),
            MenuRoot,
        ))
        .with_children(|dim| {
            dim.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    row_gap: Val::Px(8.0),
                    padding: UiRect::all(Val::Px(22.0)),
                    min_width: Val::Px(380.0),
                    max_width: Val::Px(700.0),
                    // Never taller than the screen: on a short one (or with
                    // the developer panel) the wheel scrolls it.
                    max_height: Val::Percent(96.0),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                BackgroundColor(PANEL),
                MenuPanel,
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new(title),
                    TextFont { font_size: 22.0, ..default() },
                    TextColor(GOLD),
                ));
                panel.spawn((
                    Text::new(sub),
                    TextFont { font_size: 14.0, ..default() },
                    TextColor(TEXT_DIM),
                ));
                panel.spawn((
                    Text::new("ESC closes this menu."),
                    TextFont { font_size: 12.0, ..default() },
                    TextColor(TEXT_DIM),
                ));

                // ── Quick windows (touch- and newcomer-friendly) ──
                panel
                    .spawn(Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(6.0), row_gap: Val::Px(6.0), ..default() })
                    .with_children(|row| {
                        menu_button(row, MenuCmd::Open(crate::win::Win::Character), "Char (C)", GOLD, true);
                        menu_button(row, MenuCmd::Open(crate::win::Win::Bags), "Bags (B)", GOLD, true);
                        menu_button(row, MenuCmd::Open(crate::win::Win::QuestLog), "Quests (L)", GOLD, true);
                        menu_button(row, MenuCmd::Open(crate::win::Win::Map), "Map (M)", GOLD, true);
                        menu_button(row, MenuCmd::Open(crate::win::Win::Spellbook), "Spells (P)", GOLD, true);
                        menu_button(row, MenuCmd::Open(crate::win::Win::Guild), "Guild (G)", GOLD, true);
                        menu_button(row, MenuCmd::Open(crate::win::Win::Social), "Social (O)", GOLD, true);
                        menu_button(row, MenuCmd::Open(crate::win::Win::Crafting), "Crafts (N)", GOLD, true);
                        menu_button(row, MenuCmd::Open(crate::win::Win::Deeds), "Deeds (J)", GOLD, true);
                        menu_button(row, MenuCmd::Open(crate::win::Win::Mail), "Mail", GOLD, true);
                    });

                // ── Audio controls (mute + volume) ──
                let pct = (audio.volume * 100.0).round() as i32;
                let sound_lbl = if audio.muted || pct == 0 {
                    "Sound: MUTED - click to unmute".to_string()
                } else {
                    format!("Sound: ON ({pct}%) - click to mute")
                };
                panel
                    .spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(8.0), ..default() })
                    .with_children(|row| {
                        menu_button(row, MenuCmd::ToggleMute, &sound_lbl, GOLD, true);
                        menu_button(row, MenuCmd::ToggleMusic, if audio.music { "Music: ON" } else { "Music: OFF" }, GOLD, true);
                        menu_button(row, MenuCmd::Volume(-1), "Vol -", TEXT_DIM, true);
                        menu_button(row, MenuCmd::Volume(1), "Vol +", TEXT_DIM, true);
                    });

                // ── PvP opt-in/out ──
                let pvp_on = session.sheet.as_ref().is_some_and(|s| s.pvp);
                menu_button(
                    &mut *panel,
                    MenuCmd::TogglePvp,
                    if pvp_on {
                        "World PvP: ON - click to opt out"
                    } else {
                        "World PvP: OFF - click to opt in"
                    },
                    GOLD,
                    false,
                );
                panel.spawn((
                    Text::new("Enemy capital lands flag you for PvP while you stand in them, opt-in or not."),
                    TextFont { font_size: 12.0, ..default() },
                    TextColor(TEXT_DIM),
                ));

                menu_button(&mut *panel, MenuCmd::Auction, "Auction house (buy and sell at an inn)", GOLD, false);

                // ── B10 battleground ──
                menu_button(&mut *panel, MenuCmd::Bg(true), "Battleground: queue for the Relic of Seth", GOLD, false);
                menu_button(&mut *panel, MenuCmd::Bg(false), "Battleground: leave the queue or the field", TEXT_DIM, false);

                // ── Developer section (dev-allowlisted accounts only) ──
                if session.is_dev {
                    crate::win::devpanel::build(panel);
                }

                // ── Help ──
                // Built from the same table as the K window and /help (UI-08).
                // Dev accounts get the developer panel instead (the menu
                // would not fit a laptop screen with both); K has it all.
                if !session.is_dev {
                    panel.spawn((
                        Text::new("- HELP -"),
                        TextFont { font_size: 14.0, ..default() },
                        TextColor(GOLD),
                    ));
                    panel.spawn((
                        Text::new(crate::win::keybinds::menu_help()),
                        TextFont { font_size: 11.0, ..default() },
                        TextColor(TEXT),
                    ));
                }
                menu_button(&mut *panel, MenuCmd::Open(crate::win::Win::Keybinds), "Keys and commands (K)", GOLD, false);

                menu_button(&mut *panel, MenuCmd::OtherDevices, "Play on another device", GOLD, false);

                // ── Account key (OPS-01): the only way back to a character ──
                panel
                    .spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(8.0), ..default() })
                    .with_children(|row| {
                        menu_button(row, MenuCmd::AccountKey, "Account key (copy it, keep it safe)", GOLD, true);
                        menu_button(row, MenuCmd::UseKey, "Use another key", TEXT_DIM, true);
                    });

                menu_button(&mut *panel, MenuCmd::Close, "Return to the world", GOLD, false);
            });
        });
}

/// One menu button: bordered node + label. `compact` is the small form the
/// developer panel packs into rows.
pub(crate) fn menu_button(parent: &mut ChildBuilder, cmd: MenuCmd, label: &str, accent: Color, compact: bool) {
    let (pad, font) = if compact { (UiRect::axes(Val::Px(8.0), Val::Px(4.0)), 12.0) } else { (UiRect::axes(Val::Px(14.0), Val::Px(8.0)), 15.0) };
    parent
        .spawn((
            Button,
            Node {
                padding: pad,
                justify_content: JustifyContent::Center,
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(BTN),
            BorderColor(BTN_BORDER),
            MenuAction(cmd),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new(label),
                TextFont {
                    font_size: font,
                    ..default()
                },
                TextColor(accent),
            ));
        });
}

/// The mouse wheel scrolls the open menu (the camera ignores it then).
pub(crate) fn menu_scroll(
    mut wheel: EventReader<bevy::input::mouse::MouseWheel>,
    menu_open: Res<MenuOpen>,
    mut q: Query<&mut ScrollPosition, With<MenuPanel>>,
) {
    let dy: f32 = wheel.read().map(|w| crate::win::wheel_px(w.unit, w.y)).sum();
    if !menu_open.0 || dy == 0.0 {
        return;
    }
    for mut sp in &mut q {
        sp.offset_y = (sp.offset_y - dy).max(0.0);
    }
}

/// Hover highlight for menu buttons (runs after `menu_buttons`).
pub(crate) fn menu_hover(
    mut q: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<Button>, With<MenuAction>),
    >,
) {
    for (interaction, mut bg) in &mut q {
        *bg = BackgroundColor(match *interaction {
            Interaction::Hovered | Interaction::Pressed => BTN_HOVER,
            Interaction::None => BTN,
        });
    }
}
