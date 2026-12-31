// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Chat-line commands: one typed line becomes the messages it sends and the
//! feedback it prints locally. Pure (no Bevy, no socket), so every command
//! is unit-tested.
//!
//! The rule that matters: a line that starts with `/` is a command. If no
//! command matches, nothing is sent. A mistyped `/wisper Bob secret` used to
//! fall through to public chat; now it prints "Unknown command" instead.

use antediluvia_protocol::{Class, ClientMsg};

use crate::gesture::Aside;

/// Local feedback lines start with this. The chat tabs show them on every
/// tab, so a mistyped command on the Trade tab still says what went wrong.
pub const LOCAL: &str = "> ";

/// What one chat line does.
#[derive(Debug, Default)]
pub struct Outcome {
    /// Messages to send, in order.
    pub send: Vec<ClientMsg>,
    /// Text to print in the chat log only (may hold several lines).
    pub local: Option<String>,
    /// A job for the client itself (follow, inspect, time played).
    pub aside: Option<Aside>,
}

impl Outcome {
    fn send(m: ClientMsg) -> Self {
        Outcome { send: vec![m], ..Default::default() }
    }
    fn local(s: impl Into<String>) -> Self {
        Outcome { local: Some(s.into()), ..Default::default() }
    }
    fn aside(a: Aside) -> Self {
        Outcome { aside: Some(a), ..Default::default() }
    }
    fn usage(u: &str) -> Self {
        Outcome::local(format!("Usage - {u}"))
    }
}

/// An item (or ability) typed by name, as the id the server matches:
/// "Bronze Sword" -> "bronze_sword", "Lamech's Helm" -> "lamechs_helm",
/// "Mount: Dire Wolf" -> "mount:dire_wolf". Ids pass through unchanged.
pub fn item_arg(s: &str) -> String {
    let s = s.trim().to_lowercase().replace(['\'', '\u{2019}', '`'], "").replace(": ", ":");
    s.split(|c: char| c.is_whitespace() || c == '-' || c == '_')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

/// Parse a class name as typed (`/class warden`).
pub fn class_from_str(s: &str) -> Option<Class> {
    Class::ALL.into_iter().find(|c| c.as_str() == s.trim().to_lowercase())
}

/// "NAME REST" -> (NAME, REST), both non-empty.
fn name_and_rest(rest: &str) -> Option<(&str, &str)> {
    let (a, b) = rest.split_once(' ')?;
    let b = b.trim();
    (!a.is_empty() && !b.is_empty()).then_some((a, b))
}

/// "NAME N" with N a positive whole number.
fn name_and_amount(rest: &str) -> Option<(&str, u32)> {
    let (who, n) = name_and_rest(rest)?;
    n.parse::<u32>().ok().filter(|n| *n > 0).map(|n| (who, n))
}

/// What a typed chat line does. Plain text is said aloud; `/...` is a
/// command, and an unknown or malformed one sends nothing.
pub fn parse(text: &str) -> Outcome {
    let text = text.trim();
    if text.is_empty() {
        return Outcome::default();
    }
    if !text.starts_with('/') {
        return Outcome::send(ClientMsg::Chat { text: text.to_string() });
    }
    let (cmd, rest) = match text.split_once(char::is_whitespace) {
        Some((c, r)) => (c.to_lowercase(), r.trim()),
        None => (text.to_lowercase(), ""),
    };
    let has = !rest.is_empty();
    let s = |v: &str| v.to_string();
    use ClientMsg as M;
    let msg = match cmd.as_str() {
        "/help" | "/?" | "/commands" => return Outcome::local(crate::win::keybinds::help_lines().join("\n")),
        // ── Talking ──────────────────────────────────────────────────────
        "/s" | "/say" if has => M::Chat { text: s(rest) },
        "/s" | "/say" => return Outcome::usage("/s TEXT"),
        "/w" | "/whisper" | "/tell" => match name_and_rest(rest) {
            Some((to, body)) => M::Whisper { to: s(to), text: s(body) },
            None => return Outcome::usage("/w NAME TEXT"),
        },
        "/general" | "/trade" | "/lfg" | "/zone" if has => M::ChannelSay { channel: s(&cmd[1..]), text: s(rest) },
        "/general" | "/trade" | "/lfg" | "/zone" => return Outcome::usage(&format!("{cmd} TEXT")),
        "/join" if has => M::ChannelJoin { channel: rest.to_lowercase() },
        "/leave" if has => M::ChannelLeave { channel: rest.to_lowercase() },
        "/join" | "/leave" => return Outcome::usage(&format!("{cmd} general|trade|lfg|zone")),
        "/channels" => M::ChannelList,
        "/e" | "/emote" if has => {
            let (emote, target) = match rest.split_once(' ') {
                Some((e, t)) => (e.to_lowercase(), Some(s(t.trim()))),
                None => (rest.to_lowercase(), None),
            };
            M::Emote { emote, target }
        }
        "/e" | "/emote" => return Outcome::usage("/e EMOTE [NAME]"),
        "/sit" | "/rest" => M::Emote { emote: "sit".into(), target: None },
        "/roll" | "/dice" | "/random" => match if has { rest.rsplit('-').next().and_then(|n| n.trim().parse::<u32>().ok()) } else { Some(100) } {
            Some(max) if (2..=10_000).contains(&max) => M::Dice { max },
            _ => return Outcome::usage("/roll [MAX], from 2 to 10000"),
        },
        "/assist" if has => M::Assist { player: s(rest) },
        "/assist" => return Outcome::usage("/assist NAME"),
        "/inspect" | "/look" if has => return Outcome::aside(Aside::Inspect(s(rest))),
        "/inspect" | "/look" => return Outcome::usage("/inspect NAME"),
        "/follow" => return Outcome::aside(Aside::Follow(has.then(|| s(rest)))),
        "/played" => return Outcome::aside(Aside::Played),
        "/who" => M::Who { filter: has.then(|| s(rest)) },
        "/friend" if has => M::FriendAdd { player: s(rest) },
        "/unfriend" if has => M::FriendRemove { player: s(rest) },
        "/ignore" if has => M::IgnoreAdd { player: s(rest) },
        "/unignore" if has => M::IgnoreRemove { player: s(rest) },
        "/friend" | "/unfriend" | "/ignore" | "/unignore" => return Outcome::usage(&format!("{cmd} NAME")),
        "/friends" => M::FriendList,
        "/report" => match name_and_rest(rest) {
            Some((who, why)) => M::Report { player: s(who), why: s(why) },
            None => return Outcome::usage("/report NAME WHAT HAPPENED"),
        },
        // ── Party, raid, guild ───────────────────────────────────────────
        "/party" | "/invite" if has => M::PartyInvite { player: s(rest) },
        "/party" | "/invite" => return Outcome::usage("/party NAME"),
        "/paccept" => M::PartyAccept,
        "/pleave" => M::PartyLeave,
        "/raid" => M::RaidCreate,
        "/rinvite" if has => M::RaidInvite { player: s(rest) },
        "/rkick" if has => M::RaidKick { player: s(rest) },
        "/ra" if has => M::RaidChat { text: s(rest) },
        "/rinvite" | "/rkick" => return Outcome::usage(&format!("{cmd} NAME")),
        "/ra" => return Outcome::usage("/ra TEXT"),
        "/raccept" => M::RaidAccept,
        "/ready" => M::ReadyCheck,
        "/mark" => match crate::marks::parse(rest) {
            Some(mark) => return Outcome::aside(Aside::Mark(mark)),
            None => return Outcome::usage(&format!("/mark {}, 1 to 8, or off", crate::marks::NAMES.join(" "))),
        },
        "/rleave" => M::RaidLeave,
        "/guild" if has => M::GuildCreate { name: s(rest) },
        "/guild" => return Outcome::usage("/guild NAME (founds a guild)"),
        "/ginvite" if has => M::GuildInvite { player: s(rest) },
        "/ginvite" => return Outcome::usage("/ginvite NAME"),
        "/gaccept" => M::GuildAccept,
        "/gleave" => M::GuildLeave,
        "/g" if has => M::GuildChat { text: s(rest) },
        "/g" => return Outcome::usage("/g TEXT"),
        // ── Character ────────────────────────────────────────────────────
        "/cast" if has => M::Cast { ability: item_arg(rest) },
        "/cast" => return Outcome::usage("/cast ABILITY"),
        "/class" => match class_from_str(rest) {
            Some(class) => M::SelectClass { class },
            None => {
                let all: Vec<&str> = Class::ALL.iter().map(|c| c.as_str()).collect();
                return Outcome::local(format!("Choose a class - /class {}", all.join(" | ")));
            }
        },
        "/use" if has => M::UseItem { item: item_arg(rest) },
        "/equip" if has => M::Equip { item: item_arg(rest) },
        "/use" | "/equip" => return Outcome::usage(&format!("{cmd} ITEM")),
        "/lineage" if has => M::ChooseFaction { faction: rest.to_lowercase() },
        "/lineage" => return Outcome::usage("/lineage sethite|cainite"),
        "/pvp" => M::TogglePvp,
        "/duel" if has => M::Duel { player: s(rest) },
        "/duel" => return Outcome::usage("/duel NAME"),
        "/duelaccept" => M::DuelAccept,
        "/release" => M::ReleaseSpirit,
        // ── Inn: bank, mail, trade, auction ──────────────────────────────
        "/bank" if has => M::BankDeposit { item: item_arg(rest) },
        "/unbank" if has => M::BankWithdraw { item: item_arg(rest) },
        "/bank" | "/unbank" => return Outcome::usage(&format!("{cmd} ITEM")),
        "/bankgold" | "/unbankgold" => match rest.parse::<i64>() {
            Ok(a) if a > 0 => M::BankGold { amount: if cmd == "/bankgold" { a } else { -a } },
            _ => return Outcome::usage(&format!("{cmd} AMOUNT")),
        },
        "/give" => match name_and_rest(rest) {
            Some((p, it)) => M::TradeGive { player: s(p), item: item_arg(it) },
            None => return Outcome::usage("/give NAME ITEM"),
        },
        "/givegold" => match name_and_amount(rest) {
            Some((p, a)) => M::TradeGold { player: s(p), amount: a },
            None => return Outcome::usage("/givegold NAME AMOUNT"),
        },
        "/mail" => match name_and_rest(rest) {
            Some((p, it)) => M::MailSend { to: s(p), item: Some(item_arg(it)), gold: 0 },
            None => return Outcome::usage("/mail NAME ITEM"),
        },
        "/mailgold" => match name_and_amount(rest) {
            Some((p, a)) => M::MailSend { to: s(p), item: None, gold: a },
            None => return Outcome::usage("/mailgold NAME AMOUNT"),
        },
        "/mailcheck" => M::MailCheck,
        "/sethome" => M::SetHome,
        "/ah" => M::AuctionBrowse,
        "/ahsell" => {
            let parsed = rest
                .rsplit_once(' ')
                .and_then(|(item, price)| price.trim().parse::<u32>().ok().map(|p| (item.trim(), p)))
                .filter(|(item, p)| !item.is_empty() && *p > 0);
            match parsed {
                Some((item, price)) => M::AuctionList { item: item_arg(item), price },
                None => return Outcome::usage("/ahsell ITEM PRICE"),
            }
        }
        "/ahbuy" => match rest.trim_start_matches('#').parse::<i64>() {
            Ok(id) => M::AuctionBuy { id },
            Err(_) => return Outcome::usage("/ahbuy LOT"),
        },
        "/repair" => M::Repair,
        "/sell" if has => M::Sell { item: item_arg(rest) },
        "/sell" => return Outcome::usage("/sell ITEM"),
        "/buyback" if has => M::BuyBack { item: item_arg(rest) },
        "/buyback" => return Outcome::usage("/buyback ITEM"),
        "/respec" | "/unlearn" => M::Respec,
        "/keeper" => match crate::keeper::parse(rest) {
            Some(cmd) => M::Dev { cmd },
            None => return Outcome::usage(crate::keeper::USAGE),
        },
        "/swap" if has => M::SwapAsk { player: s(rest) },
        "/swap" => return Outcome::usage("/swap NAME"),
        "/gear" => M::GearInfo,
        // ── Quests and travel ────────────────────────────────────────────
        "/board" => M::QuestBoard,
        "/accept" if has => M::QuestAccept { id: s(rest) },
        "/turnin" if has => M::QuestTurnIn { id: s(rest) },
        "/abandon" if has => M::QuestAbandon { id: s(rest) },
        "/accept" | "/turnin" | "/abandon" => return Outcome::usage(&format!("{cmd} QUEST_ID")),
        "/flights" => M::FlightList,
        "/fly" if has => M::FlightTake { node: s(rest) },
        "/fly" => return Outcome::usage("/fly ID (see /flights)"),
        // ── B10 battleground ─────────────────────────────────────────────
        "/bg" if rest.eq_ignore_ascii_case("leave") => M::BgLeave,
        "/bg" if !has => M::BgQueue,
        "/bg" => return Outcome::usage("/bg  or  /bg leave"),
        "/bgbuy" if has => M::BgBuy { item: item_arg(rest) },
        "/bgbuy" => return Outcome::usage("/bgbuy ITEM"),
        _ => return Outcome::local(format!("Unknown command {cmd}. Type /help.")),
    };
    Outcome::send(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(line: &str) -> ClientMsg {
        let o = parse(line);
        assert!(o.local.is_none(), "{line}: {:?}", o.local);
        assert_eq!(o.send.len(), 1, "{line}");
        o.send.into_iter().next().unwrap()
    }

    fn silent(line: &str) -> String {
        let o = parse(line);
        assert!(o.send.is_empty(), "{line} must send nothing, sent {:?}", o.send);
        o.local.expect("feedback")
    }

    #[test]
    fn unknown_commands_are_never_broadcast() {
        assert!(silent("/wisper Bob secret").contains("Unknown command /wisper"));
        assert!(silent("/x").contains("Type /help"));
        assert!(silent("/ hello").contains("Unknown command"));
        // A whisper without a message, or without a name, says how.
        assert!(silent("/w Bob").starts_with("Usage"));
        assert!(silent("/w").starts_with("Usage"));
        assert!(matches!(one("/w Bob the secret"), ClientMsg::Whisper { to, text } if to == "Bob" && text == "the secret"));
        assert!(matches!(one("/W Bob hi"), ClientMsg::Whisper { .. }), "commands are case-insensitive");
        // Plain text is still chat.
        assert!(matches!(one("hello world"), ClientMsg::Chat { text } if text == "hello world"));
        assert!(parse("   ").send.is_empty() && parse("   ").local.is_none());
    }

    #[test]
    fn malformed_arguments_send_nothing() {
        assert!(silent("/bankgold lots").starts_with("Usage"));
        assert!(silent("/givegold Bob -5").starts_with("Usage"));
        assert!(silent("/ahsell Bronze Sword").starts_with("Usage"));
        assert!(silent("/ahbuy abc").starts_with("Usage"));
        assert!(silent("/class bard").contains("warrior"));
        assert!(silent("/mail Bob").starts_with("Usage"));
    }

    #[test]
    fn help_prints_locally() {
        let h = silent("/help");
        assert!(h.lines().count() > 10);
        assert!(h.contains("/w NAME TEXT"));
    }

    #[test]
    fn item_names_become_ids() {
        assert_eq!(item_arg("Bronze Sword"), "bronze_sword");
        assert_eq!(item_arg("  bronze_sword "), "bronze_sword");
        assert_eq!(item_arg("Lamech's Helm"), "lamechs_helm");
        assert_eq!(item_arg("Enchanted-Bronze  Blade"), "enchanted_bronze_blade");
        assert_eq!(item_arg("Mount: Dire Wolf"), "mount:dire_wolf");
        // pretty() and item_arg() round-trip for every equippable item.
        for d in antediluvia_sim::world::ITEMS {
            assert_eq!(item_arg(&crate::win::pretty(d.id)), d.id);
        }
    }

    #[test]
    fn every_item_command_takes_names() {
        assert!(matches!(one("/bank Bronze Sword"), ClientMsg::BankDeposit { item } if item == "bronze_sword"));
        assert!(matches!(one("/unbank Wolf Pelt"), ClientMsg::BankWithdraw { item } if item == "wolf_pelt"));
        assert!(matches!(one("/give Bob Bronze Sword"), ClientMsg::TradeGive { player, item } if player == "Bob" && item == "bronze_sword"));
        assert!(matches!(one("/mail Bob Hide Vest"), ClientMsg::MailSend { to, item: Some(i), gold: 0 } if to == "Bob" && i == "hide_vest"));
        assert!(matches!(one("/ahsell Bronze Sword 40"), ClientMsg::AuctionList { item, price: 40 } if item == "bronze_sword"));
        assert!(matches!(one("/use Bread"), ClientMsg::UseItem { item } if item == "bread"));
        assert!(matches!(one("/equip Oak Staff"), ClientMsg::Equip { item } if item == "oak_staff"));
        assert!(matches!(one("/bgbuy Relic Bearer's Band"), ClientMsg::BgBuy { item } if item == "relic_bearers_band"));
        assert!(matches!(one("/cast Fires of Hermon"), ClientMsg::Cast { ability } if ability == "fires_of_hermon"));
    }

    #[test]
    fn the_rest_of_the_commands_still_work() {
        assert!(matches!(one("/class Warden"), ClientMsg::SelectClass { class: Class::Warden }));
        assert!(matches!(one("/unbankgold 25"), ClientMsg::BankGold { amount: -25 }));
        assert!(matches!(one("/mailgold Bob 7"), ClientMsg::MailSend { item: None, gold: 7, .. }));
        assert!(matches!(one("/swap Bob"), ClientMsg::SwapAsk { player } if player == "Bob"));
        assert!(matches!(one("/buyback Bronze Sword"), ClientMsg::BuyBack { item } if item == "bronze_sword"));
        assert!(matches!(one("/ready"), ClientMsg::ReadyCheck));
        assert!(matches!(one("/respec"), ClientMsg::Respec));
        assert!(matches!(one("/report Bob keeps blocking the door"), ClientMsg::Report { player, why } if player == "Bob" && why == "keeps blocking the door"));
        assert!(parse("/report Bob").send.is_empty());
        assert_eq!(parse("/mark skull").aside, Some(Aside::Mark(8)));
        assert!(matches!(one("/ahbuy #12"), ClientMsg::AuctionBuy { id: 12 }));
        assert!(matches!(one("/trade wts ore"), ClientMsg::ChannelSay { channel, text } if channel == "trade" && text == "wts ore"));
        assert!(matches!(one("/e wave Bob"), ClientMsg::Emote { emote, target: Some(t) } if emote == "wave" && t == "Bob"));
        assert!(matches!(one("/sit"), ClientMsg::Emote { emote, .. } if emote == "sit"));
        assert!(matches!(one("/roll"), ClientMsg::Dice { max: 100 }));
        assert!(matches!(one("/roll 1-20"), ClientMsg::Dice { max: 20 }));
        assert!(parse("/roll 1").send.is_empty());
        assert!(matches!(one("/assist Bob"), ClientMsg::Assist { player } if player == "Bob"));
        assert_eq!(parse("/follow Bob").aside, Some(Aside::Follow(Some("Bob".into()))));
        assert_eq!(parse("/follow").aside, Some(Aside::Follow(None)));
        assert_eq!(parse("/played").aside, Some(Aside::Played));
        assert!(matches!(one("/who"), ClientMsg::Who { filter: None }));
        assert!(matches!(one("/who mage"), ClientMsg::Who { filter: Some(f) } if f == "mage"));
        assert!(matches!(one("/bg"), ClientMsg::BgQueue));
        assert!(matches!(one("/bg leave"), ClientMsg::BgLeave));
        assert!(matches!(one("/g hi all"), ClientMsg::GuildChat { .. }));
        assert!(matches!(one("/paccept"), ClientMsg::PartyAccept));
        assert!(matches!(one("/s hello"), ClientMsg::Chat { text } if text == "hello"));
        assert!(matches!(one("/ah"), ClientMsg::AuctionBrowse));
    }
}
