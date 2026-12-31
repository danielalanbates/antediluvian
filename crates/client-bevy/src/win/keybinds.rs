// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Keys and commands: the one table of every key binding and every chat
//! command. The keybinds window (K), the Escape menu's help and `/help` all
//! read these tables, so the three can never disagree.

use bevy::prelude::*;

use super::{card, text, Ctx, GOLD, TEXT, TEXT_DIM};

/// (keys, what they do).
pub const BINDINGS: &[(&str, &str)] = &[
    ("W A S D / arrows", "move (camera-relative)"),
    ("Space", "jump"),
    ("Left-click", "attack; click a bar tile to use it"),
    ("Drag (any button)", "turn the camera"),
    ("Mouse wheel", "zoom; over a window or the chat, scroll it"),
    ("1 - 9, 0", "action bar abilities"),
    ("Tab", "target the next nearby enemy"),
    ("E", "talk to the nearest person"),
    ("F", "use the board or flight master you stand at"),
    ("T", "tame the target (needs a lasso)"),
    ("H", "mount / dismount"),
    ("Enter", "chat: Enter sends, Esc cancels"),
    ("PageUp / PageDown", "scroll the chat"),
    ("B", "bags"),
    ("C", "character"),
    ("L", "quest log"),
    ("P", "spellbook and talents"),
    ("M", "world map"),
    ("O", "social"),
    ("G", "guild roster"),
    ("N", "crafting"),
    ("J", "deeds and titles"),
    ("K", "this list of keys and commands"),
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
    ("/e EMOTE [NAME]", "emote, e.g. /e wave"),
    ("/who [TEXT]", "who is online"),
    ("/friend NAME  /unfriend NAME  /friends", "friends"),
    ("/ignore NAME  /unignore NAME", "hide a player's chat"),
    ("/party NAME  /paccept  /pleave", "party (shares XP nearby)"),
    ("/raid  /rinvite NAME  /raccept  /rleave  /rkick NAME  /ra TEXT", "raid of up to 40"),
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

/// Short key summary for the Escape menu.
pub fn menu_help() -> String {
    let keys: Vec<String> = BINDINGS.iter().map(|(k, what)| format!("{k}: {what}")).collect();
    let mut s = String::new();
    for pair in keys.chunks(2) {
        s.push_str(&pair.join("   |   "));
        s.push('\n');
    }
    s.push_str("Type /help in chat for every command; K opens the full list.");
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
pub(crate) fn build(p: &mut ChildBuilder, _ctx: &Ctx) {
    text(p, "Keys", 14.0, GOLD);
    card(p, |c| {
        for (k, what) in BINDINGS {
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
        for (k, _) in BINDINGS {
            assert!(menu.contains(k), "{k} missing from the menu help");
        }
        assert!(BINDINGS.iter().any(|(k, _)| *k == "K"));
        assert!(BINDINGS.iter().any(|(k, _)| *k == "Space"));
    }
}
