// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Text-level client binding for the beta server track (B05-B08): the new
//! server messages print into the chat log (and the zone-in banner). The
//! slash commands that send the new client messages live in `chatcmd`.

use antediluvia_protocol::ServerMsg;

use crate::Session;

fn log(session: &mut Session, line: String) {
    crate::push_chat(session, line);
}

/// Show one of the track's server messages. Unknown messages are ignored.
pub(crate) fn on_server_msg(msg: ServerMsg, session: &mut Session) {
    match msg {
        ServerMsg::ZoneBanner { name, subtitle, level_min, level_max, pvp, .. } => {
            let mut line = name;
            if !subtitle.is_empty() {
                line.push_str(&format!(" - {subtitle}"));
            }
            if level_max > 0 {
                line.push_str(&format!("  (levels {level_min}-{level_max})"));
            }
            if pvp {
                line.push_str("  [PvP]");
            }
            session.banner = Some((line, 5.0));
        }
        ServerMsg::ChannelMsg { channel, from, text } => log(session, format!("[{channel}] {from}: {text}")),
        ServerMsg::Whisper { from, to, text } => {
            let line = if from == session.name { format!("To {to}: {text}") } else { format!("{from} whispers: {text}") };
            log(session, line);
        }
        ServerMsg::Emote { text, .. } => log(session, text),
        ServerMsg::RaidInfo { leader, members } => {
            let line = if members.is_empty() {
                "You are not in a raid.".to_string()
            } else {
                format!("Raid ({}), leader {leader}: {}", members.len(), members.join(", "))
            };
            log(session, line);
        }
        ServerMsg::Channels { joined, available } => {
            log(session, format!("Channels joined: {}. Available: {}", joined.join(", "), available.join(", ")));
        }
        ServerMsg::Friends { friends, ignored } => {
            let f: Vec<String> = friends
                .iter()
                .map(|f| if f.online { format!("{} (lv {}, online)", f.name, f.level) } else { format!("{} (offline)", f.name) })
                .collect();
            log(session, format!("Friends: {}", if f.is_empty() { "none".into() } else { f.join(", ") }));
            if !ignored.is_empty() {
                log(session, format!("Ignoring: {}", ignored.join(", ")));
            }
        }
        ServerMsg::WhoList { players, total } => {
            log(session, format!("{total} online:"));
            for p in players.iter().take(8) {
                log(session, format!("  {}{} - lv {} {} ({:?})", p.name, p.title.as_deref().map(|t| format!(" {t}")).unwrap_or_default(), p.level, p.class.as_deref().unwrap_or("classless"), p.act));
            }
        }
        ServerMsg::QuestBoard { place, quests } => {
            log(session, format!("Notice board - {place} ({} quests; /accept <id>, /turnin <id>):", quests.len()));
            for q in quests.iter().take(8) {
                log(session, format!("  {} [{}] {} (lv {}, {} xp)", q.id, q.status, q.title, q.min_level, q.xp));
            }
        }
        ServerMsg::FlightPaths { here, nodes } => {
            log(session, format!("Flight master{} (/fly <id>):", here.map(|h| format!(" at {h}")).unwrap_or_default()));
            for n in nodes.iter().filter(|n| n.known).take(8) {
                log(session, format!("  {} - {} ({} gold)", n.id, n.name, n.cost));
            }
        }
        ServerMsg::Gear { items, repair_cost } => {
            for i in items.iter().filter(|i| i.max_durability > 0).take(8) {
                log(session, format!("  {} [{}] {}/{}", i.item, i.rarity.as_str(), i.durability, i.max_durability));
            }
            log(session, format!("Repair cost: {repair_cost} gold (/repair at an inn)"));
        }
        _ => {}
    }
}
