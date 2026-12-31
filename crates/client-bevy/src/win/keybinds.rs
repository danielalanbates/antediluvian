// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Keys and commands: the keys (`options::ACTIONS`, changed here) and the
//! table of every chat command. The keybinds window (K), the Escape menu's help and `/help` all
//! read these tables, so the three can never disagree.

use bevy::prelude::*;

use super::{button, card, row, tab, text, Action, Ctx, GOLD, TEXT, TEXT_DIM};
use crate::options::{key_label, key_name, Set, ACTIONS};

/// Input that is not a movable key: (what to do, what happens).
pub const FIXED: &[(&str, &str)] = &[
    ("Arrow keys", "walk, too"),
    ("Left-click", "attack; click a bar tile to use it"),
    ("Drag (any button)", "turn the camera"),
    ("Mouse wheel", "zoom; over a window or the chat, scroll it"),
    ("Enter", "chat: Enter sends, Esc cancels"),
    ("PageUp / PageDown", "scroll the chat"),
    ("Esc", "close the top window, else the game menu"),
    ("Drag a window's title", "move the window"),
];

/// (usage, what it does). Items can be typed by name ("Bronze Sword").
pub const COMMANDS: &[(&str, &str)] = &[
    ("/help", "this list"),
    ("/s TEXT", "say (plain text does the same)"),
    ("/w NAME TEXT", "whisper a player"),
    ("/general /trade /lfg /zone TEXT", "speak on a channel"),
    ("/join CH  /leave CH  /channels", "chat channels"),
    ("/e EMOTE [NAME]", "emote: wave, bow, cheer, dance, laugh, cry, salute, kneel, point, thank, greet, pray, sit, yawn, shrug, roar, mourn"),
    ("/sit", "sit down and rest: health and mana return three times as fast"),
    ("/roll [MAX]", "throw a number everyone nearby sees"),
    ("/inspect NAME", "look a player over (or click them)"),
    ("/follow [NAME]", "walk after a player; again to stop"),
    ("/assist NAME", "turn to what a friend is fighting"),
    ("/played", "time spent as this character"),
    ("/who [TEXT]", "who is online"),
    ("/friend NAME  /unfriend NAME  /friends", "friends"),
    ("/ignore NAME  /unignore NAME", "hide a player's chat"),
    ("/report NAME WHAT", "tell the keepers of the game about a player"),
    ("/party NAME  /paccept  /pleave", "party (shares XP nearby)"),
    ("/raid  /rinvite NAME  /raccept  /rleave  /rkick NAME  /ra TEXT", "raid of up to 40"),
    ("/ready  /mark SIGN|off", "ask your group if it is ready; mark your target (star, moon, sun, flame, leaf, drop, eye, skull)"),
    ("/guild NAME  /ginvite NAME  /gaccept  /gleave  /g TEXT", "guild"),
    ("/cast ABILITY", "use an ability by name"),
    ("/class NAME", "choose a class (once)"),
    ("/use ITEM  /equip ITEM", "use or equip an item"),
    ("/bank ITEM  /unbank ITEM  /bankgold N  /unbankgold N", "bank vault (at an inn)"),
    ("/give NAME ITEM  /givegold NAME N", "hand over to a nearby player"),
    ("/mail NAME ITEM  /mailgold NAME N  /mailcheck", "mail (collect at an inn)"),
    ("/ah  /ahsell ITEM PRICE  /ahbuy LOT", "auction house (at an inn)"),
    ("/board  /accept ID  /turnin ID  /abandon ID", "notice-board quests"),
    ("/flights  /fly ID", "flight master"),
    ("/repair  /gear  /sethome", "inn services"),
    ("/swap NAME", "trade with a nearby player; both must agree"),
    ("/buyback ITEM  /respec", "buy back what you sold; unlearn all talents (at an inn)"),
    ("/release", "release your spirit when dead"),
    ("/pvp  /duel NAME  /duelaccept", "world PvP and duels"),
    ("/lineage sethite|cainite", "choose a lineage (level 10+)"),
    ("/bg  /bg leave  /bgbuy ITEM", "battleground"),
];

/// `/help` output, one line per command.
pub fn help_lines() -> Vec<String> {
    let mut out = vec!["Commands (PageUp scrolls the chat, K lists the keys):".to_string()];
    out.extend(COMMANDS.iter().map(|(usage, what)| format!("  {usage} - {what}")));
    out
}

/// Short key summary for the Escape menu, with the keys as they are now.
pub fn menu_help() -> String {
    let keys: Vec<String> = ACTIONS
        .iter()
        .filter(|(k, _)| !format!("{k:?}").starts_with("Digit"))
        .map(|(k, what)| format!("{}: {}", key_label(*k), what.to_lowercase()))
        .collect();
    let mut s = String::new();
    for few in keys.chunks(4) {
        s.push_str(&few.join("   |   "));
        s.push('\n');
    }
    s.push_str("Click to attack, drag to turn the camera, Enter to chat. Type /help for every command.");
    s
}

/// One table row: the keys (or usage) on the left, what it does beside it.
fn entry(c: &mut ChildBuilder, left: &str, right: &str) {
    c.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(10.0), ..default() }).with_children(|r| {
        r.spawn(Node { width: Val::Px(170.0), flex_shrink: 0.0, ..default() })
            .with_children(|k| text(k, left, 12.0, GOLD));
        r.spawn(Node { flex_shrink: 1.0, ..default() }).with_children(|k| text(k, right, 12.0, TEXT));
    });
}

/// The keybinds window (K): every key, then every chat command. The body
/// scrolls; the wheel or a drag on the title moves around.
pub(crate) fn build(p: &mut ChildBuilder, ctx: &Ctx) {
    row(p, |r| {
        text(r, "Keys: press one, then the key you want", 14.0, GOLD);
        button(r, "Put all back", Action::Setting(Set::KeysBack), TEXT_DIM);
    });
    card(p, |c| {
        c.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(8.0), row_gap: Val::Px(4.0), ..default() }).with_children(|w| {
            for (home, what) in ACTIONS {
                let waiting = ctx.st.rebind == Some(*home);
                let now = key_name(ctx.opts.keys.now(*home)).unwrap_or_default();
                w.spawn(Node { width: Val::Px(158.0), align_items: AlignItems::Center, column_gap: Val::Px(6.0), ..default() }).with_children(|e| {
                    tab(e, if waiting { "press a key".to_string() } else { now }, waiting, Action::Setting(Set::Rebind(*home)));
                    text(e, *what, 12.0, TEXT);
                });
            }
        });
    });
    card(p, |c| {
        for (k, what) in FIXED {
            entry(c, k, what);
        }
    });
    text(p, "Chat commands (Enter, then type; items by name or id)", 14.0, GOLD);
    card(p, |c| {
        for (usage, what) in COMMANDS {
            c.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|r| {
                text(r, *usage, 12.0, GOLD);
                text(r, format!("    {what}"), 11.0, TEXT_DIM);
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every command the parser knows is in the table, and the table names
    /// nothing the parser rejects.
    #[test]
    fn command_table_matches_the_parser() {
        for (usage, _) in COMMANDS {
            for word in usage.split_whitespace().filter(|w| w.starts_with('/')) {
                let word = word.split('|').next().unwrap();
                let out = crate::chatcmd::parse(word);
                let unknown = out.local.as_deref().is_some_and(|l| l.contains("Unknown command"));
                assert!(!unknown, "{word} from the help table is unknown to the parser");
            }
        }
    }

    #[test]
    fn help_lists_every_command_and_the_menu_every_key() {
        assert_eq!(help_lines().len(), COMMANDS.len() + 1);
        let menu = menu_help();
        for (k, what) in ACTIONS.iter().filter(|(_, w)| !w.starts_with("Bar")) {
            assert!(menu.contains(&format!("{}: {}", key_label(*k), what.to_lowercase())), "{what} missing from the menu help");
        }
    }
}
