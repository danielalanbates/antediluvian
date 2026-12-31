// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Chat tabs: one per channel above the chat log. A tab filters the log to
//! its lines and, for the channel tabs, sends plain typed text to that
//! channel (slash commands still work from any tab).

use std::collections::VecDeque;

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;

use super::{Action, Blocks, WinAction, WinState, BORDER, BTN, GOLD, TEXT_DIM};
use crate::Session;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ChatTab {
    #[default]
    All,
    Say,
    General,
    Trade,
    Lfg,
    Zone,
    /// Party, raid and guild.
    Group,
    Whisper,
    /// System lines: notices, loot, combat, dev.
    Log,
}

impl ChatTab {
    pub const ALL: [ChatTab; 9] = [
        ChatTab::All,
        ChatTab::Say,
        ChatTab::General,
        ChatTab::Trade,
        ChatTab::Lfg,
        ChatTab::Zone,
        ChatTab::Group,
        ChatTab::Whisper,
        ChatTab::Log,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ChatTab::All => "All",
            ChatTab::Say => "Say",
            ChatTab::General => "General",
            ChatTab::Trade => "Trade",
            ChatTab::Lfg => "LFG",
            ChatTab::Zone => "Zone",
            ChatTab::Group => "Group",
            ChatTab::Whisper => "Whisper",
            ChatTab::Log => "Log",
        }
    }

    pub fn from_name(s: &str) -> Option<ChatTab> {
        let s = s.trim().to_lowercase();
        ChatTab::ALL.into_iter().find(|t| t.label().to_lowercase() == s)
    }

    /// The server channel a tab speaks on, if it is a channel tab.
    pub fn channel(self) -> Option<&'static str> {
        match self {
            ChatTab::General => Some("general"),
            ChatTab::Trade => Some("trade"),
            ChatTab::Lfg => Some("lfg"),
            ChatTab::Zone => Some("zone"),
            _ => None,
        }
    }
}

/// Which tab a logged line belongs to (every line also shows under All).
pub fn classify(line: &str) -> ChatTab {
    if line.starts_with(crate::chatcmd::LOCAL) {
        return ChatTab::Log;
    }
    for (prefix, tab) in [
        ("[general] ", ChatTab::General),
        ("[trade] ", ChatTab::Trade),
        ("[lfg] ", ChatTab::Lfg),
        ("[zone] ", ChatTab::Zone),
        ("[raid] ", ChatTab::Group),
        ("[party] ", ChatTab::Group),
        ("[guild] ", ChatTab::Group),
        ("[G] ", ChatTab::Group),
    ] {
        if line.starts_with(prefix) {
            return tab;
        }
    }
    if line.starts_with("Party") || line.starts_with("Raid") || line.starts_with('<') {
        return ChatTab::Group;
    }
    if line.contains(" whispers: ") || (line.starts_with("To ") && line.contains(": ")) {
        return ChatTab::Whisper;
    }
    // "Name: text" with a single-word name is someone speaking; headings the
    // client prints itself ("Friends: ...") are not.
    if let Some((who, _)) = line.split_once(": ") {
        const HEADINGS: [&str; 8] = ["Friends", "Ignoring", "Channels", "Discovered", "Welcome", "Flight", "Notice", "Repair"];
        let name_like = !who.is_empty()
            && who.len() <= 24
            && who.chars().all(|c| c.is_alphanumeric() || c == '\'' || c == '-')
            && !HEADINGS.contains(&who);
        if name_like {
            return ChatTab::Say;
        }
    }
    ChatTab::Log
}

/// Prefix for structured combat-log entries routed exclusively to `ChatTab::Log`.
pub const COMBAT_PREFIX: &str = "[Combat] ";

/// Format a `ServerMsg::CombatText` event involving the local player for the
/// `Log` tab. Returns `None` for ambient third-party combat so 1,000-player
/// crowds never flood the player's chat history.
pub fn format_combat_log(src_me: bool, dst_me: bool, amount: i32, flags: u8) -> Option<String> {
    if !src_me && !dst_me {
        return None;
    }
    use antediluvia_protocol::fct;
    let crit = (flags & fct::CRIT) != 0;
    if (flags & fct::HEAL) != 0 && amount > 0 {
        let suffix = if crit { " (critical!)" } else { "" };
        return Some(match (src_me, dst_me) {
            (true, true) => format!("{COMBAT_PREFIX}You heal yourself for +{amount}{suffix}."),
            (true, false) => format!("{COMBAT_PREFIX}You heal an ally for +{amount}{suffix}."),
            (false, true) => format!("{COMBAT_PREFIX}You are healed for +{amount}{suffix}."),
            _ => return None,
        });
    }
    if (flags & fct::MISS) != 0 {
        return Some(if src_me {
            format!("{COMBAT_PREFIX}Your attack misses.")
        } else {
            format!("{COMBAT_PREFIX}An attack misses you.")
        });
    }
    if (flags & fct::ABSORB) != 0 {
        return Some(if src_me {
            format!("{COMBAT_PREFIX}Your attack is absorbed.")
        } else {
            format!("{COMBAT_PREFIX}Your ward absorbs an attack.")
        });
    }
    if amount <= 0 {
        return None;
    }
    let dot = (flags & fct::DOT) != 0;
    Some(match (src_me, dst_me, crit, dot) {
        (true, _, true, _) => format!("{COMBAT_PREFIX}You critically hit for {amount} damage!"),
        (true, _, false, true) => format!("{COMBAT_PREFIX}Your affliction ticks for {amount} damage."),
        (true, _, false, false) => format!("{COMBAT_PREFIX}You hit for {amount} damage."),
        (false, true, true, _) => format!("{COMBAT_PREFIX}You suffer a {amount} critical hit!"),
        (false, true, false, true) => format!("{COMBAT_PREFIX}You suffer {amount} periodic damage."),
        (false, true, false, false) => format!("{COMBAT_PREFIX}You take {amount} damage."),
        _ => return None,
    })
}

/// Does the tab show this line? Local feedback (`chatcmd::LOCAL`) shows on
/// every tab: it answers whatever was just typed, wherever. Structured
/// `[Combat] ` entries stay on `ChatTab::Log` so `All` stays readable.
pub fn shows(tab: ChatTab, line: &str) -> bool {
    if line.starts_with(COMBAT_PREFIX) {
        return tab == ChatTab::Log;
    }
    tab == ChatTab::All || line.starts_with(crate::chatcmd::LOCAL) || classify(line) == tab
}

/// A window of the tab's lines: `n` lines ending `below` lines above the
/// newest (0 = the newest at the bottom). Returns the lines and how many
/// newer lines sit below them; `below` is clamped so the view stays full.
pub fn visible_window<'a>(log: &'a VecDeque<String>, tab: ChatTab, n: usize, below: usize) -> (Vec<&'a str>, usize) {
    let lines: Vec<&str> = log.iter().filter(|l| shows(tab, l)).map(String::as_str).collect();
    let below = below.min(lines.len().saturating_sub(n));
    let end = lines.len() - below;
    (lines[end.saturating_sub(n)..end].to_vec(), below)
}

/// Lines a scrolled-back view must move up by so it stays on the same text
/// when `new_lines` lines arrived (only those this tab shows count).
pub fn anchor_shift(log: &VecDeque<String>, tab: ChatTab, new_lines: u64) -> usize {
    log.iter().rev().take(new_lines.min(log.len() as u64) as usize).filter(|l| shows(tab, l)).count()
}

/// Lines one wheel event scrolls the chat by (positive = towards older).
pub fn wheel_lines(unit: MouseScrollUnit, y: f32, carry: &mut f32) -> isize {
    *carry += match unit {
        MouseScrollUnit::Line => y * 3.0,
        MouseScrollUnit::Pixel => y / 16.0,
    };
    let whole = carry.trunc();
    *carry -= whole;
    whole as isize
}

/// Lines shown in the chat panel.
pub const CHAT_LINES: usize = 8;

/// Chat scrollback (UI-03): the wheel over the chat log, or PageUp /
/// PageDown, moves through the kept history. A scrolled-back view stays on
/// its text as new lines arrive; switching tabs returns to the newest.
#[allow(clippy::too_many_arguments)]
pub(crate) fn scroll_chat(
    mut wheel: EventReader<MouseWheel>,
    keys: Res<ButtonInput<KeyCode>>,
    session: Res<Session>,
    mut st: ResMut<WinState>,
    panel: Query<&Interaction, With<crate::ui::ChatLogPanel>>,
    mut carry: Local<f32>,
    mut seen: Local<(u64, Option<ChatTab>)>,
) {
    let total = session.chat_total;
    if seen.1 != Some(st.chat_tab) {
        // A new tab starts at its newest line.
        if seen.1.is_some() && st.chat_scroll != 0 {
            st.chat_scroll = 0;
        }
        seen.1 = Some(st.chat_tab);
    }
    if total > seen.0 && st.chat_scroll > 0 {
        let shift = anchor_shift(&session.chat_log, st.chat_tab, total - seen.0);
        st.chat_scroll += shift;
    }
    seen.0 = total;
    let over = panel.iter().any(|i| *i != Interaction::None);
    let mut delta: isize = 0;
    for w in wheel.read() {
        if over {
            delta += wheel_lines(w.unit, w.y, &mut carry);
        }
    }
    if session.builder.is_none() {
        if keys.just_pressed(KeyCode::PageUp) {
            delta += CHAT_LINES as isize - 1;
        }
        if keys.just_pressed(KeyCode::PageDown) {
            delta -= CHAT_LINES as isize - 1;
        }
    }
    if delta != 0 {
        let lines = session.chat_log.iter().filter(|l| shows(st.chat_tab, l)).count();
        let max = lines.saturating_sub(CHAT_LINES) as isize;
        let next = (st.chat_scroll as isize + delta).clamp(0, max) as usize;
        if next != st.chat_scroll {
            st.chat_scroll = next;
        }
    }
}

/// Typed text as it should be dispatched from a tab: plain text on a channel
/// tab goes to that channel; commands and the other tabs are left alone.
pub fn route(text: &str, tab: ChatTab) -> String {
    match tab.channel() {
        Some(ch) if !text.trim_start().starts_with('/') && !text.trim().is_empty() => format!("/{ch} {}", text.trim()),
        _ => text.to_string(),
    }
}

#[derive(Component)]
pub(crate) struct ChatTabBtn(ChatTab);

pub(crate) fn spawn(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                // Just above the chat panel (log up to 172 px + input bar).
                bottom: Val::Px(214.0),
                left: Val::Px(14.0),
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(2.0),
                row_gap: Val::Px(2.0),
                max_width: Val::Px(340.0),
                ..default()
            },
            Visibility::Hidden,
            ChatTabStrip,
        ))
        .with_children(|strip| {
            for tab in ChatTab::ALL {
                strip
                    .spawn((
                        Button,
                        Node { padding: UiRect::axes(Val::Px(4.0), Val::Px(2.0)), border: UiRect::all(Val::Px(1.0)), ..default() },
                        BackgroundColor(BTN),
                        BorderColor(BORDER),
                        WinAction(Action::ChatTab(tab)),
                        Blocks,
                        ChatTabBtn(tab),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Text::new(tab.label()),
                            TextFont { font_size: 10.0, ..default() },
                            TextColor(TEXT_DIM),
                            ChatTabText(tab),
                        ));
                    });
            }
        });
}

#[derive(Component)]
pub(crate) struct ChatTabStrip;
#[derive(Component)]
pub(crate) struct ChatTabText(ChatTab);

#[allow(clippy::type_complexity)]
pub(crate) fn update(
    session: Res<Session>,
    st: Res<WinState>,
    mut strip: Query<&mut Visibility, With<ChatTabStrip>>,
    mut btns: Query<(&ChatTabBtn, &mut BackgroundColor), Without<ChatTabStrip>>,
    mut labels: Query<(&ChatTabText, &mut TextColor)>,
) {
    if let Ok(mut vis) = strip.get_single_mut() {
        let want = if session.sheet.is_some() && session.builder.is_none() { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
    for (btn, mut bg) in &mut btns {
        let c = if btn.0 == st.chat_tab { Color::srgb(0.30, 0.26, 0.14) } else { BTN };
        if bg.0 != c {
            bg.0 = c;
        }
    }
    for (label, mut color) in &mut labels {
        let c = if label.0 == st.chat_tab { GOLD } else { TEXT_DIM };
        if color.0 != c {
            color.0 = c;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_land_on_their_tabs() {
        assert_eq!(classify("[general] Abel: hello"), ChatTab::General);
        assert_eq!(classify("[trade] Cain: selling ore"), ChatTab::Trade);
        assert_eq!(classify("[lfg] Seth: healer lf group"), ChatTab::Lfg);
        assert_eq!(classify("[zone] Enosh: where is the cave"), ChatTab::Zone);
        assert_eq!(classify("[raid] Seth: pull in 5"), ChatTab::Group);
        assert_eq!(classify("[G] Seth: guild meeting"), ChatTab::Group);
        assert_eq!(classify("Party: Abel, Seth"), ChatTab::Group);
        assert_eq!(classify("Raid (3), leader Seth: Abel, Seth, Enosh"), ChatTab::Group);
        assert_eq!(classify("Abel whispers: psst"), ChatTab::Whisper);
        assert_eq!(classify("To Abel: hi"), ChatTab::Whisper);
        assert_eq!(classify("Abel: hello there"), ChatTab::Say);
        assert_eq!(classify("Innkeeper: I stock bread 2g."), ChatTab::Say);
        assert_eq!(classify("You collected wolf_pelt."), ChatTab::Log);
        assert_eq!(classify("Friends: none"), ChatTab::Log);
        assert_eq!(classify("Login rejected: bad version"), ChatTab::Log);
        assert_eq!(classify("[dev] time set to 0.30"), ChatTab::Log);
    }

    #[test]
    fn tabs_filter_the_log_and_keep_order() {
        let log: VecDeque<String> = ["Abel: one", "[trade] Cain: ore", "You collected x.", "Abel: two", "[trade] Cain: more"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(visible_window(&log, ChatTab::All, 8, 0).0.len(), 5);
        assert_eq!(visible_window(&log, ChatTab::Say, 8, 0).0, ["Abel: one", "Abel: two"]);
        assert_eq!(visible_window(&log, ChatTab::Trade, 1, 0).0, ["[trade] Cain: more"]);
        assert!(visible_window(&log, ChatTab::Whisper, 8, 0).0.is_empty());
        assert_eq!(visible_window(&log, ChatTab::All, 2, 0).0, ["Abel: two", "[trade] Cain: more"]);
    }

    /// Feedback to a typed command shows on whatever tab it was typed on.
    #[test]
    fn local_feedback_shows_on_every_tab() {
        let log: VecDeque<String> = ["[trade] Cain: ore", "> Unknown command /wisper. Type /help."]
            .iter()
            .map(|s| s.to_string())
            .collect();
        for tab in ChatTab::ALL {
            assert!(visible_window(&log, tab, 8, 0).0.iter().any(|l| l.contains("Unknown command")), "{tab:?}");
        }
        assert_eq!(classify("> Usage - /w NAME TEXT"), ChatTab::Log);
    }

    /// UI-03: the chat scrolls back through history and stays put while
    /// new lines arrive.
    #[test]
    fn chat_scrollback_windows_and_anchoring() {
        let mut log: VecDeque<String> = (0..20).map(|i| format!("Abel: line {i}")).collect();
        let (v, below) = visible_window(&log, ChatTab::All, 8, 0);
        assert_eq!((v.first().copied(), v.last().copied(), below), (Some("Abel: line 12"), Some("Abel: line 19"), 0));
        let (v, below) = visible_window(&log, ChatTab::All, 8, 5);
        assert_eq!((v.last().copied(), below), (Some("Abel: line 14"), 5));
        // Past the oldest line the view clamps, still full.
        let (v, below) = visible_window(&log, ChatTab::All, 8, 99);
        assert_eq!((v.len(), v[0], below), (8, "Abel: line 0", 12));
        // Short logs show what there is.
        let short: VecDeque<String> = ["Abel: hi".to_string()].into();
        assert_eq!(visible_window(&short, ChatTab::All, 8, 3), (vec!["Abel: hi"], 0));
        // Two new lines, one of them on the tab: a Say view moves up by one.
        log.push_back("Abel: new".into());
        log.push_back("[trade] Cain: ore".into());
        assert_eq!(anchor_shift(&log, ChatTab::Say, 2), 1);
        assert_eq!(anchor_shift(&log, ChatTab::All, 2), 2);
        let mut carry = 0.0;
        assert_eq!(wheel_lines(MouseScrollUnit::Line, 1.0, &mut carry), 3);
        assert_eq!(wheel_lines(MouseScrollUnit::Pixel, 10.0, &mut carry), 0);
        assert_eq!(wheel_lines(MouseScrollUnit::Pixel, 10.0, &mut carry), 1, "pixels add up");
    }

    #[test]
    fn channel_tabs_route_plain_text_only() {
        assert_eq!(route("hello all", ChatTab::General), "/general hello all");
        assert_eq!(route("/who", ChatTab::General), "/who");
        assert_eq!(route("hello", ChatTab::Say), "hello");
        assert_eq!(route("hello", ChatTab::All), "hello");
        assert_eq!(route("wts ore", ChatTab::Trade), "/trade wts ore");
    }

    #[test]
    fn tab_names_round_trip() {
        for t in ChatTab::ALL {
            assert_eq!(ChatTab::from_name(t.label()), Some(t));
        }
        assert_eq!(ChatTab::from_name("nope"), None);
    }

    #[test]
    fn combat_log_formats_and_stays_on_log_tab() {
        use antediluvia_protocol::fct;
        assert_eq!(format_combat_log(false, false, 20, 0), None);
        let crit = format_combat_log(true, false, 42, fct::CRIT).unwrap();
        assert!(crit.starts_with(COMBAT_PREFIX) && crit.contains("42"));
        assert!(shows(ChatTab::Log, &crit));
        assert!(!shows(ChatTab::All, &crit));
        let heal = format_combat_log(true, true, 36, fct::HEAL).unwrap();
        assert!(heal.contains("+36"));
        let absorb = format_combat_log(false, true, 0, fct::ABSORB).unwrap();
        assert!(absorb.contains("absorbs"));
        let dot = format_combat_log(true, false, 11, fct::DOT).unwrap();
        assert!(dot.contains("11"));
    }
}
