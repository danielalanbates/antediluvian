// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! The words a keeper of a live world types, in the console or after
//! `/keeper`: one line becomes one command. The server decides who may.

use antediluvia_protocol::DevCmd;

pub const USAGE: &str = "/keeper who | goto NAME | bring NAME | announce TEXT | reports | mute NAME MINUTES | unmute NAME | kick NAME WHY | bar NAME DAYS WHY | unbar NAME";

/// How long a kick keeps someone out, so that it is not undone by the game
/// reconnecting by itself.
const KICK_MINUTES: u32 = 5;

pub fn parse(line: &str) -> Option<DevCmd> {
    let (word, rest) = cut(line);
    let (who, more) = cut(rest);
    let player = (!who.is_empty()).then(|| who.to_string());
    Some(match (word.to_lowercase().as_str(), player) {
        ("who", None) => DevCmd::Online,
        ("reports", None) => DevCmd::Reports,
        ("announce", Some(_)) => DevCmd::Tell { text: rest.to_string() },
        ("goto", Some(player)) => DevCmd::Goto { player },
        ("bring", Some(player)) => DevCmd::Bring { player },
        ("mute", Some(player)) => DevCmd::Mute { player, minutes: more.parse().ok()? },
        ("unmute", Some(player)) => DevCmd::Mute { player, minutes: 0 },
        ("kick", Some(player)) => DevCmd::Bar { player, minutes: KICK_MINUTES, why: more.to_string() },
        ("bar", Some(player)) => {
            let (days, why) = cut(more);
            DevCmd::Bar { player, minutes: days.parse::<u32>().ok()?.checked_mul(1440)?, why: why.to_string() }
        }
        ("unbar", Some(player)) => DevCmd::Bar { player, minutes: 0, why: String::new() },
        _ => return None,
    })
}

fn cut(s: &str) -> (&str, &str) {
    let s = s.trim();
    s.split_once(char::is_whitespace).map(|(a, b)| (a, b.trim())).unwrap_or((s, ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeper_lines_read_as_typed() {
        assert!(matches!(parse("who"), Some(DevCmd::Online)));
        assert!(matches!(parse(" announce The world rests soon"), Some(DevCmd::Tell { text }) if text == "The world rests soon"));
        assert!(matches!(parse("mute Jubal 10"), Some(DevCmd::Mute { player, minutes: 10 }) if player == "Jubal"));
        assert!(matches!(parse("kick Jubal"), Some(DevCmd::Bar { minutes: 5, why, .. }) if why.is_empty()));
        assert!(matches!(parse("bar Jubal 7 selling gold"), Some(DevCmd::Bar { minutes: 10080, why, .. }) if why == "selling gold"));
        assert!(matches!(parse("unbar Jubal"), Some(DevCmd::Bar { minutes: 0, .. })));
        for bad in ["", "mute Jubal", "mute Jubal soon", "bar Jubal", "bar Jubal 4294967295", "goto", "dance"] {
            assert!(parse(bad).is_none(), "{bad}");
        }
    }
}
