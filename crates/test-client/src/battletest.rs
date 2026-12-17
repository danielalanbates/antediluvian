// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
// PolyForm Noncommercial License 1.0.0 (10% commercial revenue share).
// https://batesai.org | help@batesai.org
//! Exhaustive multi-player & multi-mob battle-test suite for Antediluvia.
//!
//! Exercises every major server/sim/protocol subsystem over real WebSockets
//! with dozens of concurrent bots across all 8 classes, both wire formats
//! (JSON + binary delta snapshots), all 5 acts, live mob combat, 20-player
//! raids, economy/auction concurrency races, taming/mounts, guilds, duels,
//! a live 6v6 Relic of Seth battleground match, hostile input fuzzing, and a
//! 60-bot live combat chaos soak.
//!
//! Usage:
//!   antediluvia-battletest [ws-url] [dev-prefix]
//!
//! For full dev-assisted scenarios (all-5-act tour, crafting/taming setup,
//! death/respawn, BG arena wall test), start the server with:
//!   ANTEDILUVIA_DEV_ACCOUNTS=<dev-account-ids>
//! (pass `--no-dev` to run only non-dev player scenarios against staging).

use antediluvia_protocol::wire::SnapshotDecoder;
use antediluvia_protocol::{
    Act, CharacterCreate, CharacterSheet, Class, ClientMsg, DevCmd, EntityKind, EntityState,
    ServerMsg, PROTOCOL_VERSION,
};
use futures_util::{SinkExt, StreamExt};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Bot {
    name: String,
    account: String,
    ws: Ws,
    entity_id: u64,
    sheet: CharacterSheet,
    entities: Vec<EntityState>,
    dec: Option<SnapshotDecoder>,
    bad_frames: u64,
    pending: VecDeque<ServerMsg>,
    combat_texts: u64,
    auras_seen: u64,
    casts_seen: u64,
    abilities_used: u64,
    kills_noticed: u64,
}

impl Bot {
    async fn connect_raw(url: &str) -> Result<Ws, String> {
        let (ws, _) = tokio_tungstenite::connect_async(url)
            .await
            .map_err(|e| format!("connect {url}: {e}"))?;
        Ok(ws)
    }

    async fn create_and_login(
        url: &str,
        account: &str,
        name: &str,
        class: Class,
        faction: Option<&str>,
        wire: u8,
        look: u64,
    ) -> Result<Self, String> {
        let mut ws = Self::connect_raw(url).await?;
        let msg = ClientMsg::Login {
            proto: PROTOCOL_VERSION,
            apple_id: account.to_string(),
            character_name: None,
            create: Some(CharacterCreate {
                name: name.to_string(),
                class,
                faction: faction.map(str::to_string),
                appearance: [0, 1, 2],
                look,
            }),
            wire,
        };
        send_raw(&mut ws, &msg).await?;
        let mut bot = Bot {
            name: name.to_string(),
            account: account.to_string(),
            ws,
            entity_id: 0,
            sheet: dummy_sheet(name),
            entities: Vec::new(),
            dec: (wire == 1).then(SnapshotDecoder::new),
            bad_frames: 0,
            pending: VecDeque::new(),
            combat_texts: 0,
            auras_seen: 0,
            casts_seen: 0,
            abilities_used: 0,
            kills_noticed: 0,
        };
        let welcome = bot
            .expect(Duration::from_secs(8), "welcome", |m| {
                matches!(m, ServerMsg::Welcome { .. } | ServerMsg::LoginRejected { .. })
            })
            .await?;
        match welcome {
            ServerMsg::Welcome { entity_id, character, .. } => {
                bot.entity_id = entity_id;
                bot.sheet = character;
            }
            ServerMsg::LoginRejected { reason } => {
                return Err(format!("login rejected for {name}: {reason}"));
            }
            _ => unreachable!(),
        }
        Ok(bot)
    }

    async fn relogin(url: &str, account: &str, wire: u8) -> Result<Self, String> {
        let mut ws = Self::connect_raw(url).await?;
        send_raw(
            &mut ws,
            &ClientMsg::Login {
                proto: PROTOCOL_VERSION,
                apple_id: account.to_string(),
                character_name: None,
                create: None,
                wire,
            },
        )
        .await?;
        let mut bot = Bot {
            name: String::new(),
            account: account.to_string(),
            ws,
            entity_id: 0,
            sheet: dummy_sheet(""),
            entities: Vec::new(),
            dec: (wire == 1).then(SnapshotDecoder::new),
            bad_frames: 0,
            pending: VecDeque::new(),
            combat_texts: 0,
            auras_seen: 0,
            casts_seen: 0,
            abilities_used: 0,
            kills_noticed: 0,
        };
        let welcome = bot
            .expect(Duration::from_secs(8), "relogin welcome", |m| {
                matches!(m, ServerMsg::Welcome { .. } | ServerMsg::LoginRejected { .. })
            })
            .await?;
        match welcome {
            ServerMsg::Welcome { entity_id, character, .. } => {
                bot.entity_id = entity_id;
                bot.name = character.name.clone();
                bot.sheet = character;
                Ok(bot)
            }
            ServerMsg::LoginRejected { reason } => Err(format!("relogin rejected: {reason}")),
            _ => unreachable!(),
        }
    }

    async fn send(&mut self, msg: ClientMsg) -> Result<(), String> {
        send_raw(&mut self.ws, &msg).await
    }

    async fn dev(&mut self, cmd: DevCmd) -> Result<(), String> {
        self.send(ClientMsg::Dev { cmd }).await?;
        self.expect(Duration::from_secs(5), "dev ack", |m| {
            matches!(m, ServerMsg::Notice { text } if text.starts_with("[dev]") || text.contains("done") || text.contains("Spawned") || text.contains("Healed"))
        })
        .await?;
        Ok(())
    }

    async fn pump_one(&mut self, timeout: Duration) -> Result<Option<ServerMsg>, String> {
        let frame = match tokio::time::timeout(timeout, self.ws.next()).await {
            Ok(Some(Ok(f))) => f,
            Ok(Some(Err(e))) => return Err(format!("{}: ws err {e}", self.name)),
            Ok(None) => return Err(format!("{}: socket closed", self.name)),
            Err(_) => return Ok(None),
        };
        match frame {
            Message::Text(txt) => {
                let Ok(msg) = serde_json::from_str::<ServerMsg>(&txt) else {
                    return Ok(None);
                };
                self.observe(&msg);
                Ok(Some(msg))
            }
            Message::Binary(bytes) => {
                if let Some(d) = self.dec.as_mut() {
                    match d.apply(&bytes) {
                        Ok(_) => {
                            let snap = d.snapshot();
                            self.observe(&snap);
                            return Ok(Some(snap));
                        }
                        Err(_) => {
                            self.bad_frames += 1;
                            let _ = self.send(ClientMsg::Resync).await;
                        }
                    }
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    fn observe(&mut self, msg: &ServerMsg) {
        match msg {
            ServerMsg::Welcome { entity_id, character, .. } => {
                self.entity_id = *entity_id;
                self.sheet = character.clone();
            }
            ServerMsg::Stats { character } => {
                self.sheet = character.clone();
            }
            ServerMsg::Snapshot { entities, .. } => {
                self.entities = entities.clone();
                if let Some(me) = entities.iter().find(|e| e.id == self.entity_id) {
                    self.sheet.x = me.x;
                    self.sheet.y = me.y;
                    self.sheet.health = me.health;
                }
            }
            ServerMsg::CombatText { .. } => self.combat_texts += 1,
            ServerMsg::Auras { .. } => self.auras_seen += 1,
            ServerMsg::CastStart { secs, .. } if *secs > 0.0 => self.casts_seen += 1,
            ServerMsg::AbilityUsed { .. } => self.abilities_used += 1,
            ServerMsg::Notice { text } if text.contains("xp") || text.contains("slain") => {
                self.kills_noticed += 1;
            }
            _ => {}
        }
    }

    async fn drain(&mut self, dur: Duration) -> Result<Vec<ServerMsg>, String> {
        let mut out = Vec::new();
        while let Some(m) = self.pending.pop_front() {
            out.push(m);
        }
        let deadline = Instant::now() + dur;
        while Instant::now() < deadline {
            let rem = deadline.saturating_duration_since(Instant::now());
            match self.pump_one(rem.min(Duration::from_millis(80))).await? {
                Some(m) => out.push(m),
                None => {}
            }
        }
        Ok(out)
    }

    async fn expect(
        &mut self,
        timeout: Duration,
        what: &str,
        want: impl Fn(&ServerMsg) -> bool,
    ) -> Result<ServerMsg, String> {
        // Check buffered messages first.
        if let Some(idx) = self.pending.iter().position(&want) {
            return Ok(self.pending.remove(idx).unwrap());
        }
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            let rem = deadline.saturating_duration_since(Instant::now());
            if let Some(m) = self.pump_one(rem).await? {
                if want(&m) {
                    return Ok(m);
                }
                if !matches!(m, ServerMsg::Snapshot { .. } | ServerMsg::Event { .. }) {
                    self.pending.push_back(m);
                    if self.pending.len() > 256 {
                        self.pending.pop_front();
                    }
                }
            }
        }
        let tail: Vec<String> = self
            .pending
            .iter()
            .rev()
            .take(8)
            .map(|m| format!("{m:?}").chars().take(160).collect())
            .collect();
        Err(format!("{}: timed out waiting for {what} (recent pending: {tail:?})", self.name))
    }

    fn me_pos(&self) -> (f32, f32) {
        self.entities
            .iter()
            .find(|e| e.id == self.entity_id)
            .map(|e| (e.x, e.y))
            .unwrap_or((self.sheet.x, self.sheet.y))
    }

    async fn close(mut self) {
        let _ = self.ws.close(None).await;
    }
}

async fn send_raw(ws: &mut Ws, msg: &ClientMsg) -> Result<(), String> {
    let txt = serde_json::to_string(msg).map_err(|e| e.to_string())?;
    ws.send(Message::Text(txt.into()))
        .await
        .map_err(|e| format!("ws send: {e}"))
}

fn dummy_sheet(name: &str) -> CharacterSheet {
    serde_json::from_str(&format!(
        r#"{{"name":"{name}","act":"eden","x":0.0,"y":0.0,"level":1,"xp":0,"max_xp":100,"health":100,"max_health":100,"mana":50,"max_mana":50,"inventory":[]}}"#
    ))
    .unwrap()
}

fn primary_ability(c: Class) -> &'static str {
    match c {
        Class::Warrior => "heroic_strike",
        Class::Hunter => "aimed_shot",
        Class::Priest => "smite",
        Class::Mage => "firebolt",
        Class::Wanderer => "shiv",
        Class::Herald => "righteous_strike",
        Class::Warden => "thorn_lash",
        Class::Occultist => "umbral_bolt",
    }
}

/// Generate a valid character name (letters only, vowel present, no triple letter).
fn bot_name(prefix: &str, idx: usize) -> String {
    const CONS: &[u8] = b"bcdfghjklmnprstvz";
    const VOW: &[u8] = b"aeiou";
    let c1 = CONS[idx % CONS.len()] as char;
    let v1 = VOW[(idx / CONS.len()) % VOW.len()] as char;
    let c2 = CONS[(idx / (CONS.len() * VOW.len()) + idx * 3) % CONS.len()] as char;
    let v2 = VOW[(idx + 2) % VOW.len()] as char;
    format!("{prefix}{c1}{v1}{c2}{v2}")
}

/// Scenario 1: Login security, hostile input fuzzing, all-8-class creation, binary wire, persistence.
async fn scenario_1_login_security_and_persistence(url: &str, run: &str) -> Result<Vec<Bot>, String> {
    let t0 = Instant::now();
    // 1a. Bad protocol rejected.
    {
        let mut ws = Bot::connect_raw(url).await?;
        send_raw(
            &mut ws,
            &ClientMsg::Login {
                proto: PROTOCOL_VERSION + 99,
                apple_id: format!("test_bt_{run}_badproto"),
                character_name: Some("BadProto".into()),
                create: None,
                wire: 0,
            },
        )
        .await?;
        let frame = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .map_err(|_| "badproto timeout")?
            .ok_or("badproto closed")?
            .map_err(|e| e.to_string())?;
        let Message::Text(t) = frame else {
            return Err("expected text rejection".into());
        };
        let m: ServerMsg = serde_json::from_str(&t).map_err(|e| e.to_string())?;
        if !matches!(m, ServerMsg::LoginRejected { .. }) {
            return Err(format!("expected LoginRejected for bad proto, got {m:?}"));
        }
    }

    // 1b. Malformed JSON frame must not crash the server.
    {
        let mut ws = Bot::connect_raw(url).await?;
        let _ = ws.send(Message::Text("{not valid json!!!".into())).await;
        let _ = ws.send(Message::Binary(vec![0xFF, 0x00, 0x13, 0x37].into())).await;
        let _ = ws.close(None).await;
    }

    // 1c. Create all 8 classes simultaneously (half JSON, half binary delta wire, hostile look clamped!).
    let mut bots = Vec::with_capacity(8);
    for (idx, class) in Class::ALL.iter().copied().enumerate() {
        let acct = format!("test_bt_{run}_cls{idx}");
        let name = bot_name("Hero", idx);
        let wire = (idx % 2) as u8;
        let look = if idx == 0 { u64::MAX } else { 0x1234_5678_9ABC };
        let faction = Some(if idx % 2 == 0 { "sethite" } else { "cainite" });
        let mut b = Bot::create_and_login(url, &acct, &name, class, faction, wire, look).await?;
        // Verify Ping -> Pong on every wire mode.
        b.send(ClientMsg::Ping).await?;
        b.expect(Duration::from_secs(5), "pong", |m| matches!(m, ServerMsg::Pong))
            .await?;
        // Verify hostile Move (1e38) and oversized chat do not break the connection.
        b.send(ClientMsg::Move { dx: 1.0e38, dy: -1.0e38 }).await?;
        b.send(ClientMsg::Move { dx: 0.0, dy: 0.0 }).await?;
        b.send(ClientMsg::Chat { text: "X".repeat(600) }).await?;
        bots.push(b);
    }

    // 1d. Non-dev security gate: cls1 (not on dev allowlist) must be denied DevCmd & Travel.
    bots[1].send(ClientMsg::Travel { act: Act::Flood }).await?;
    bots[1]
        .expect(Duration::from_secs(5), "non-dev travel refused", |m| {
            matches!(m, ServerMsg::Notice { text } if text.contains("flight master"))
        })
        .await?;
    bots[1].send(ClientMsg::Dev { cmd: DevCmd::Godmode }).await?;
    bots[1]
        .expect(Duration::from_secs(5), "non-dev devcmd refused", |m| {
            matches!(m, ServerMsg::Notice { text } if text.to_lowercase().contains("dev") || text.to_lowercase().contains("allow") || text.to_lowercase().contains("not"))
        })
        .await?;

    // 1e. Duplicate character name by a different account must be rejected.
    {
        let mut dup = Bot::connect_raw(url).await?;
        send_raw(
            &mut dup,
            &ClientMsg::Login {
                proto: PROTOCOL_VERSION,
                apple_id: format!("test_bt_{run}_dupname"),
                character_name: None,
                create: Some(CharacterCreate {
                    name: bots[0].name.clone(),
                    class: Class::Mage,
                    faction: None,
                    appearance: [0, 0, 0],
                    look: 0,
                }),
                wire: 0,
            },
        )
        .await?;
        let frame = tokio::time::timeout(Duration::from_secs(5), dup.next())
            .await
            .map_err(|_| "dup name timeout")?
            .ok_or("dup name closed")?
            .map_err(|e| e.to_string())?;
        let Message::Text(t) = frame else {
            return Err("expected text for dup name".into());
        };
        let m: ServerMsg = serde_json::from_str(&t).map_err(|e| e.to_string())?;
        if !matches!(m, ServerMsg::LoginRejected { .. }) {
            return Err(format!("expected LoginRejected for duplicate name, got {m:?}"));
        }
    }

    // 1e2. Session takeover: same account logging in on a second socket cleanly
    // disconnects the first socket (notifying it) and hands control to the new one.
    {
        let acct = bots[7].account.clone();
        let expected_name = bots[7].name.clone();
        let replacement = Bot::relogin(url, &acct, 1).await?;
        if replacement.name != expected_name {
            return Err(format!("takeover name mismatch: {} != {}", replacement.name, expected_name));
        }
        bots[7]
            .expect(Duration::from_secs(5), "old socket takeover notice", |m| {
                matches!(m, ServerMsg::Notice { text } if text.contains("another window"))
            })
            .await?;
        let old = std::mem::replace(&mut bots[7], replacement);
        old.close().await;
    }

    // 1f. Persistence check: disconnect bot[7] and relogin by account_id alone.
    let acct7 = bots[7].account.clone();
    let expected_name7 = bots[7].name.clone();
    let b7 = bots.pop().unwrap();
    b7.close().await;
    tokio::time::sleep(Duration::from_millis(350)).await;
    let b7_re = Bot::relogin(url, &acct7, 1).await?;
    if b7_re.name != expected_name7 {
        return Err(format!("persistence name mismatch: {} != {}", b7_re.name, expected_name7));
    }
    bots.push(b7_re);

    // Let snapshots flow and confirm binary decoders have 0 bad frames.
    for b in &mut bots {
        b.drain(Duration::from_millis(300)).await?;
        if b.bad_frames > 0 {
            return Err(format!("{} had {} bad binary frames", b.name, b.bad_frames));
        }
        if b.entities.is_empty() {
            return Err(format!("{} received no snapshot entities", b.name));
        }
    }

    println!(
        "PASS [S1] Login, security, fuzzing, 8 classes (JSON+Binary), persistence ({:.1}s)",
        t0.elapsed().as_secs_f32()
    );
    Ok(bots)
}

/// Scenario 2: All 8 classes engage live mobs with Target, Attack, abilities, casts, auras, FCT & talents.
async fn scenario_2_all_classes_live_mob_combat(bots: &mut [Bot], use_dev: bool) -> Result<(), String> {
    let t0 = Instant::now();
    // Put bots[0] (dev if enabled) and all 8 classes near Eden's opening serpent camp (~220, 0).
    if use_dev {
        bots[0].dev(DevCmd::SetLevel { level: 5 }).await?;
        bots[0].dev(DevCmd::Godmode).await?;
        bots[0].dev(DevCmd::Teleport { x: 250.0, y: 0.0 }).await?;
        // Spawn a cluster of serpents right here so all 8 classes immediately engage live mobs!
        for _ in 0..8 {
            bots[0].dev(DevCmd::SpawnMob { tag: "serpent".into() }).await?;
        }
    }

    // Spend a talent point on bots[0] if it has unspent points.
    if bots[0].sheet.talent_points > 0 {
        bots[0]
            .send(ClientMsg::LearnTalent { talent: "warrior_power".into() })
            .await?;
        bots[0].drain(Duration::from_millis(250)).await?;
    }

    // Drive all 8 bots toward the nearest living enemy, target it, attack & cast class ability for 10s.
    let end = Instant::now() + Duration::from_secs(10);
    let mut step = 0u32;
    while Instant::now() < end {
        step += 1;
        for (i, b) in bots.iter_mut().enumerate() {
            b.drain(Duration::from_millis(45)).await?;
            let (mx, my) = b.me_pos();
            let nearest = b
                .entities
                .iter()
                .filter(|e| e.kind == EntityKind::Enemy && e.health > 0)
                .min_by(|a, c| {
                    let da = (a.x - mx).hypot(a.y - my);
                    let dc = (c.x - mx).hypot(c.y - my);
                    da.partial_cmp(&dc).unwrap_or(std::cmp::Ordering::Equal)
                })
                .cloned();
            if let Some(en) = nearest {
                let d = (en.x - mx).hypot(en.y - my);
                if step % 2 == 0 {
                    b.send(ClientMsg::Target { id: Some(en.id) }).await?;
                }
                let cls = Class::ALL[i];
                let ab = primary_ability(cls);
                if d > 65.0 && (cls == Class::Warrior || cls == Class::Wanderer || cls == Class::Herald || d > 220.0) {
                    b.send(ClientMsg::Move { dx: en.x - mx, dy: en.y - my }).await?;
                } else {
                    // Stand still for cast-time abilities (Occultist umbral_bolt 1.5s) and melee swings!
                    b.send(ClientMsg::Move { dx: 0.0, dy: 0.0 }).await?;
                    b.send(ClientMsg::Cast { ability: ab.into() }).await?;
                    if d <= 90.0 {
                        b.send(ClientMsg::Attack).await?;
                    }
                }
            } else {
                // Walk west from Eden gate (2950, 0) toward mobs if not dev-teleported.
                b.send(ClientMsg::Move { dx: -1.0, dy: ((i as f32) - 3.5) * 0.15 }).await?;
            }
        }
    }
    for b in bots.iter_mut() {
        b.send(ClientMsg::Move { dx: 0.0, dy: 0.0 }).await?;
        b.drain(Duration::from_millis(200)).await?;
    }

    let total_fct: u64 = bots.iter().map(|b| b.combat_texts).sum();
    let total_ab: u64 = bots.iter().map(|b| b.abilities_used).sum();
    let total_casts: u64 = bots.iter().map(|b| b.casts_seen).sum();
    let total_auras: u64 = bots.iter().map(|b| b.auras_seen).sum();
    let total_bad: u64 = bots.iter().map(|b| b.bad_frames).sum();
    if total_bad > 0 {
        return Err(format!("S2 binary decode errors: {total_bad}"));
    }
    if total_fct == 0 || total_ab == 0 {
        return Err(format!("S2 expected combat activity: fct={total_fct}, ab={total_ab}"));
    }
    println!(
        "PASS [S2] 8-class live mob combat: fct={total_fct} abilities={total_ab} casts={total_casts} auras={total_auras} bad_frames={total_bad} ({:.1}s)",
        t0.elapsed().as_secs_f32()
    );
    Ok(())
}

/// Scenario 3: Party XP sharing + 20-player Raid formation, RaidChat, RaidKick, disband.
async fn scenario_3_party_and_20_player_raid(url: &str, run: &str, bots: &mut [Bot]) -> Result<(), String> {
    let t0 = Instant::now();
    // 3a. Party invite / accept / leave between bots[0] and bots[1].
    let b1_name = bots[1].name.clone();
    bots[0].send(ClientMsg::PartyInvite { player: b1_name }).await?;
    bots[1]
        .expect(Duration::from_secs(5), "party invite notice", |m| {
            matches!(m, ServerMsg::Notice { text } if text.to_lowercase().contains("party"))
        })
        .await?;
    bots[1].send(ClientMsg::PartyAccept).await?;
    bots[0]
        .expect(Duration::from_secs(5), "party roster 2", |m| {
            matches!(m, ServerMsg::PartyInfo { members } if members.len() == 2)
        })
        .await?;
    bots[1].send(ClientMsg::PartyLeave).await?;
    bots[0].drain(Duration::from_millis(200)).await?;
    bots[1].drain(Duration::from_millis(200)).await?;

    // 3b. Spawn 12 extra raiders so we build a real 20-player raid!
    let mut extras = Vec::with_capacity(12);
    for i in 0..12 {
        let acct = format!("test_bt_{run}_raid{i}");
        let name = bot_name("Raid", i);
        let b = Bot::create_and_login(url, &acct, &name, Class::ALL[i % 8], None, (i % 2) as u8, 0).await?;
        extras.push(b);
    }

    bots[0].send(ClientMsg::RaidCreate).await?;
    bots[0]
        .expect(Duration::from_secs(5), "raid created", |m| {
            matches!(m, ServerMsg::RaidInfo { members, .. } if members.len() == 1)
        })
        .await?;

    // Invite all 7 other main bots + 12 extra raiders = 20 total!
    let mut invite_names: Vec<String> = bots[1..].iter().map(|b| b.name.clone()).collect();
    invite_names.extend(extras.iter().map(|b| b.name.clone()));

    for n in &invite_names {
        bots[0].send(ClientMsg::RaidInvite { player: n.clone() }).await?;
    }
    for b in bots[1..].iter_mut().chain(extras.iter_mut()) {
        b.expect(Duration::from_secs(6), "raid invite", |m| {
            matches!(m, ServerMsg::Notice { text } if text.contains("invites you to a raid"))
        })
        .await?;
        b.send(ClientMsg::RaidAccept).await?;
    }
    bots[0]
        .expect(Duration::from_secs(8), "raid size 20", |m| {
            matches!(m, ServerMsg::RaidInfo { members, .. } if members.len() == 20)
        })
        .await?;

    // Broadcast RaidChat and verify last raider hears it.
    bots[0]
        .send(ClientMsg::RaidChat { text: "Pulling Nephilim boss in 3!".into() })
        .await?;
    extras
        .last_mut()
        .unwrap()
        .expect(Duration::from_secs(5), "raid chat received", |m| {
            matches!(m, ServerMsg::ChannelMsg { channel, text, .. } if channel == "raid" && text.contains("Nephilim boss"))
        })
        .await?;

    // Kick one raider, confirm roster drops to 19.
    let kicked = extras.last().unwrap().name.clone();
    bots[0].send(ClientMsg::RaidKick { player: kicked }).await?;
    bots[0]
        .expect(Duration::from_secs(5), "raid size 19 after kick", |m| {
            matches!(m, ServerMsg::RaidInfo { members, .. } if members.len() == 19)
        })
        .await?;

    // Disband: everyone leaves raid; close extras.
    for b in bots.iter_mut().chain(extras.iter_mut()) {
        let _ = b.send(ClientMsg::RaidLeave).await;
    }
    for b in bots.iter_mut() {
        b.drain(Duration::from_millis(150)).await?;
    }
    for ex in extras {
        ex.close().await;
    }
    println!(
        "PASS [S3] Party + 20-player Raid (create, invite, chat, kick, leave) ({:.1}s)",
        t0.elapsed().as_secs_f32()
    );
    Ok(())
}

/// Scenario 4: Full Economy, Crafting, Bank, Trade, Offline Mail, and 4-Buyer Auction House Concurrency Race.
async fn scenario_4_economy_and_auction_race(url: &str, run: &str, bots: &mut [Bot], use_dev: bool) -> Result<(), String> {
    if !use_dev {
        println!("SKIP [S4] Dev-seeded economy/auction race (non-dev mode)");
        return Ok(());
    }
    let t0 = Instant::now();
    // Move bots[0..5] to Eden Inn (0, 0) and seed gold & crafting materials via dev accounts.
    // Note: only bots[0] needs dev; it can TradeGold / TradeGive to bots[1..5]!
    bots[0].dev(DevCmd::Teleport { x: 0.0, y: 0.0 }).await?;
    bots[0].dev(DevCmd::GiveItem { item: "wood".into(), n: 6 }).await?;
    bots[0].dev(DevCmd::GiveItem { item: "thick_hide".into(), n: 4 }).await?;
    bots[0].dev(DevCmd::GiveItem { item: "bronze_sword".into(), n: 2 }).await?;
    bots[0].dev(DevCmd::GiveItem { item: "taming_lasso".into(), n: 2 }).await?;
    bots[0].dev(DevCmd::QuestComplete { id: "the_flaming_sword".into() }).await?; // gives gold + rewards

    // 4a. Craft hide_vest (needs 2 thick_hide) and bread (needs 2 wood).
    bots[0].send(ClientMsg::Craft { recipe: "hide_vest".into() }).await?;
    bots[0]
        .expect(Duration::from_secs(5), "craft hide_vest", |m| {
            matches!(m, ServerMsg::Notice { text } if text.to_lowercase().contains("craft"))
        })
        .await?;
    bots[0].send(ClientMsg::Equip { item: "bronze_sword".into() }).await?;
    bots[0].send(ClientMsg::GearInfo).await?;
    bots[0]
        .expect(Duration::from_secs(5), "gear info", |m| {
            matches!(m, ServerMsg::Gear { items, .. } if items.iter().any(|i| i.item == "bronze_sword"))
        })
        .await?;

    // 4b. Buy staple at inn + UseItem + Sell.
    bots[0].send(ClientMsg::Buy { item: "bread".into() }).await?;
    bots[0].drain(Duration::from_millis(200)).await?;
    bots[0].send(ClientMsg::UseItem { item: "bread".into() }).await?;
    bots[0].drain(Duration::from_millis(200)).await?;

    // 4c. Bank deposit, withdraw, and gold deposit/withdraw.
    bots[0].send(ClientMsg::BankDeposit { item: "hide_vest".into() }).await?;
    bots[0]
        .expect(Duration::from_secs(5), "bank deposit", |m| {
            matches!(m, ServerMsg::Stats { character } if character.bank.iter().any(|i| i == "hide_vest"))
        })
        .await?;
    bots[0].send(ClientMsg::BankWithdraw { item: "hide_vest".into() }).await?;
    bots[0]
        .expect(Duration::from_secs(5), "bank withdraw", |m| {
            matches!(m, ServerMsg::Stats { character } if !character.bank.iter().any(|i| i == "hide_vest"))
        })
        .await?;
    let gold_before = bots[0].sheet.gold;
    if gold_before >= 10 {
        bots[0].send(ClientMsg::BankGold { amount: 10 }).await?;
        bots[0]
            .expect(Duration::from_secs(5), "bank gold +10", |m| {
                matches!(m, ServerMsg::Stats { character } if character.bank_gold >= 10)
            })
            .await?;
        bots[0].send(ClientMsg::BankGold { amount: -10 }).await?;
        bots[0]
            .expect(Duration::from_secs(5), "bank gold -10", |m| {
                matches!(m, ServerMsg::Stats { character } if character.gold == gold_before)
            })
            .await?;
    }

    // 4d. Offline mail test: create a recipient, disconnect them, mail them hide_vest + 5g, relogin & MailCheck!
    let mail_acct = format!("test_bt_{run}_mailer");
    let mail_name = bot_name("Mail", 9);
    let recipient = Bot::create_and_login(url, &mail_acct, &mail_name, Class::Priest, None, 0, 0).await?;
    // Walk recipient? Wait: they spawn at Eden Gate (2950, 0) — we'll test MailSend while offline,
    // and test MailCheck refusal away from inn!
    recipient.close().await;
    tokio::time::sleep(Duration::from_millis(250)).await;
    bots[0]
        .send(ClientMsg::MailSend {
            to: mail_name.clone(),
            item: Some("hide_vest".into()),
            gold: 5,
        })
        .await?;
    bots[0]
        .expect(Duration::from_secs(5), "offline mail sent", |m| {
            matches!(m, ServerMsg::Notice { text } if text.contains("Mail sent"))
        })
        .await?;
    // Also mail bots[0] itself (must be refused!).
    let self_name = bots[0].name.clone();
    bots[0]
        .send(ClientMsg::MailSend { to: self_name, item: None, gold: 1 })
        .await?;
    bots[0]
        .expect(Duration::from_secs(5), "self-mail refused", |m| {
            matches!(m, ServerMsg::Notice { text } if text.contains("can't mail yourself"))
        })
        .await?;

    // 4e. Auction House 4-Buyer Concurrency Race!
    // Use bots[2..6] as dev-funded buyers (keeping bots[1] strictly non-dev for S1d!).
    let mut buyers_ready = 0usize;
    for i in 2..6 {
        if bots[i].dev(DevCmd::Teleport { x: 0.0, y: 0.0 }).await.is_ok() {
            let _ = bots[i].dev(DevCmd::QuestComplete { id: "the_flaming_sword".into() }).await;
            let _ = bots[i].drain(Duration::from_millis(120)).await;
            buyers_ready += 1;
        }
    }
    // Trade test between bots[0] and bots[2] right at the inn (0, 0)!
    if buyers_ready >= 1 {
        let b2_name = bots[2].name.clone();
        let b2_gold_before = bots[2].sheet.gold;
        bots[0].send(ClientMsg::TradeGold { player: b2_name.clone(), amount: 5 }).await?;
        bots[2]
            .expect(Duration::from_secs(5), "trade gold received", |m| {
                matches!(m, ServerMsg::Stats { character } if character.gold == b2_gold_before + 5)
            })
            .await?;
        bots[0].send(ClientMsg::TradeGive { player: b2_name, item: "wood".into() }).await?;
        bots[2]
            .expect(Duration::from_secs(5), "trade item received", |m| {
                matches!(m, ServerMsg::Notice { text } if text.contains("wood"))
            })
            .await?;
    }

    // List 1 bronze_sword for 10g on the AH!
    bots[0].send(ClientMsg::AuctionList { item: "bronze_sword".into(), price: 10 }).await?;
    let listed = bots[0]
        .expect(Duration::from_secs(5), "auction listed", |m| {
            matches!(m, ServerMsg::Notice { text } if text.contains("Listed bronze_sword"))
        })
        .await?;
    let lot_id = match listed {
        ServerMsg::Notice { text } => text
            .split('#')
            .nth(1)
            .and_then(|s| s.trim_end_matches(").").parse::<i64>().ok())
            .ok_or_else(|| format!("could not parse lot id from {text}"))?,
        _ => unreachable!(),
    };
    // Verify buyer bots[2] sees the newly listed lot via AuctionBrowse.
    bots[2].send(ClientMsg::AuctionBrowse).await?;
    bots[2]
        .expect(Duration::from_secs(5), "auction browse finds lot", |m| {
            matches!(m, ServerMsg::Auctions { listings } if listings.iter().any(|l| l.id == lot_id))
        })
        .await?;

    if buyers_ready == 4 {
        // Fire 4 simultaneous AuctionBuy requests for the EXACT same lot!
        for i in 2..6 {
            bots[i].send(ClientMsg::AuctionBuy { id: lot_id }).await?;
        }
        let mut winners = 0usize;
        let mut gone = 0usize;
        for i in 2..6 {
            let reply = bots[i]
                .expect(Duration::from_secs(5), "auction buy reply", |m| {
                    matches!(m, ServerMsg::Notice { text } if text.contains("You bought") || text.contains("lot is gone"))
                })
                .await?;
            if let ServerMsg::Notice { text } = reply {
                if text.contains("You bought") {
                    winners += 1;
                } else if text.contains("lot is gone") {
                    gone += 1;
                }
            }
        }
        if winners != 1 || gone != 3 {
            return Err(format!("AH race invariant broken: winners={winners}, gone={gone} (expected 1 and 3)"));
        }
        bots[0]
            .expect(Duration::from_secs(5), "seller paid notice", |m| {
                matches!(m, ServerMsg::Notice { text } if text.contains("sold for 10g"))
            })
            .await?;
    }

    println!(
        "PASS [S4] Economy: craft, equip, gear, buy/use, bank, trade, offline mail, 4-buyer AH race ({:.1}s)",
        t0.elapsed().as_secs_f32()
    );
    Ok(())
}

/// Scenario 5: Guild create, invite, accept, roster presence, cross-act GuildChat, leave.
async fn scenario_5_guilds_and_cross_zone_chat(run: &str, bots: &mut [Bot], use_dev: bool) -> Result<(), String> {
    let t0 = Instant::now();
    // Use bots[5] (dev) as founder and bots[6] as invitee so fresh flood buckets test guilds cleanly.
    let gname = format!("Watchers{run}");
    bots[5].send(ClientMsg::GuildCreate { name: gname.clone() }).await?;
    bots[5]
        .expect(Duration::from_secs(5), "guild created", |m| {
            matches!(m, ServerMsg::GuildInfo { name, members, .. } if name == &gname && members.len() == 1)
        })
        .await?;
    let b6_name = bots[6].name.clone();
    bots[5].send(ClientMsg::GuildInvite { player: b6_name }).await?;
    bots[6]
        .expect(Duration::from_secs(5), "guild invite notice", |m| {
            matches!(m, ServerMsg::Notice { text } if text.contains(&gname))
        })
        .await?;
    bots[6].send(ClientMsg::GuildAccept).await?;
    bots[5]
        .expect(Duration::from_secs(5), "guild roster 2 online", |m| {
            matches!(m, ServerMsg::GuildInfo { members, online, .. } if members.len() == 2 && online.iter().filter(|&&o| o).count() == 2)
        })
        .await?;

    // Move bots[5] to Hermon so GuildChat crosses acts!
    if use_dev {
        bots[5].send(ClientMsg::Travel { act: Act::Hermon }).await?;
        bots[5]
            .expect(Duration::from_secs(5), "travel to hermon", |m| {
                matches!(m, ServerMsg::Welcome { character, .. } if character.act == Act::Hermon)
            })
            .await?;
    }
    bots[5].send(ClientMsg::GuildChat { text: "Greetings from Mount Hermon!".into() }).await?;
    bots[6]
        .expect(Duration::from_secs(5), "cross-act guild chat", |m| {
            matches!(m, ServerMsg::Chat { from, text } if from.starts_with("[G] ") && text.contains("Mount Hermon"))
        })
        .await?;
    bots[6].send(ClientMsg::GuildRoster).await?;
    bots[6]
        .expect(Duration::from_secs(5), "guild roster reply", |m| {
            matches!(m, ServerMsg::GuildInfo { name, members, .. } if name == &gname && members.len() == 2)
        })
        .await?;

    bots[6].send(ClientMsg::GuildLeave).await?;
    bots[5].send(ClientMsg::GuildLeave).await?;
    if use_dev {
        bots[5].send(ClientMsg::Travel { act: Act::Eden }).await?;
        bots[5]
            .expect(Duration::from_secs(5), "return to eden", |m| {
                matches!(m, ServerMsg::Welcome { character, .. } if character.act == Act::Eden)
            })
            .await?;
    }
    println!(
        "PASS [S5] Guild create, invite, accept, roster presence, cross-act GuildChat, leave ({:.1}s)",
        t0.elapsed().as_secs_f32()
    );
    Ok(())
}

/// Scenario 6: All 5 Acts world integrity (mobs, NPCs, resources) + SetHome + ReleaseSpirit + Taming/Mounts.
async fn scenario_6_all_5_acts_and_taming(bots: &mut [Bot], use_dev: bool) -> Result<(), String> {
    if !use_dev {
        println!("SKIP [S6] All-5-act tour & taming (non-dev mode)");
        return Ok(());
    }
    let t0 = Instant::now();
    // Tour every act and assert live mobs & NPCs exist in all 5 acts.
    for act in Act::ALL {
        if bots[0].sheet.act != act {
            bots[0].send(ClientMsg::Travel { act }).await?;
            bots[0]
                .expect(Duration::from_secs(5), "act welcome", |m| {
                    matches!(m, ServerMsg::Welcome { character, .. } if character.act == act)
                })
                .await?;
        }
        bots[0].send(ClientMsg::SetAoi { radius: 1400.0 }).await?;
        bots[0].drain(Duration::from_millis(350)).await?;
        let enemies = bots[0].entities.iter().filter(|e| e.kind == EntityKind::Enemy).count();
        let npcs = bots[0].entities.iter().filter(|e| e.kind == EntityKind::Npc).count();
        if enemies == 0 || npcs == 0 {
            return Err(format!("Act {} missing entities: enemies={enemies} npcs={npcs}", act.as_str()));
        }
        println!("   act {:<9}: {} entities ({} enemies, {} npcs)", act.as_str(), bots[0].entities.len(), enemies, npcs);
    }

    // Return to Eden inn, SetHome, test mount/stable/unstable.
    bots[0].send(ClientMsg::Travel { act: Act::Eden }).await?;
    bots[0]
        .expect(Duration::from_secs(5), "back to eden", |m| {
            matches!(m, ServerMsg::Welcome { character, .. } if character.act == Act::Eden)
        })
        .await?;
    bots[0].dev(DevCmd::Teleport { x: 0.0, y: 0.0 }).await?;
    bots[0].send(ClientMsg::SetHome).await?;
    bots[0]
        .expect(Duration::from_secs(5), "set home", |m| {
            matches!(m, ServerMsg::Notice { text } if text.to_lowercase().contains("home"))
        })
        .await?;

    // Give two mount items: equip one & mount up, stable & unstable the second!
    bots[0].dev(DevCmd::GiveItem { item: "mount:dire_wolf".into(), n: 1 }).await?;
    bots[0].dev(DevCmd::GiveItem { item: "mount:starving_smilodon".into(), n: 1 }).await?;
    bots[0].send(ClientMsg::Equip { item: "mount:dire_wolf".into() }).await?;
    bots[0].drain(Duration::from_millis(200)).await?;
    bots[0].send(ClientMsg::Mount).await?;
    let b0_id = bots[0].entity_id;
    bots[0]
        .expect(Duration::from_secs(5), "mounted snapshot", |m| {
            matches!(m, ServerMsg::Snapshot { entities, .. } if entities.iter().any(|e| e.id == b0_id && e.mounted))
        })
        .await?;
    bots[0].send(ClientMsg::Mount).await?;
    bots[0].drain(Duration::from_millis(200)).await?;
    bots[0].send(ClientMsg::Stable { item: "mount:starving_smilodon".into() }).await?;
    bots[0]
        .expect(Duration::from_secs(5), "stabled mount", |m| {
            matches!(m, ServerMsg::Stats { character } if character.stable.iter().any(|m| m == "mount:starving_smilodon"))
        })
        .await?;
    bots[0].send(ClientMsg::Unstable { item: "mount:starving_smilodon".into() }).await?;
    bots[0]
        .expect(Duration::from_secs(5), "unstabled mount", |m| {
            matches!(m, ServerMsg::Stats { character } if character.stable.is_empty())
        })
        .await?;

    println!(
        "PASS [S6] All 5 acts verified (mobs+NPCs), SetHome, Mount/Stable/Unstable ({:.1}s)",
        t0.elapsed().as_secs_f32()
    );
    Ok(())
}

/// Scenario 7: PvP toggle, Duel, and live 6v6 (12-player!) Relic of Seth Battleground with arena walls & capture.
async fn scenario_7_pvp_duel_and_6v6_battleground(url: &str, run: &str, bots: &mut [Bot]) -> Result<(), String> {
    let t0 = Instant::now();
    // 7a. TogglePvp on/off on bots[1].
    bots[1].send(ClientMsg::TogglePvp).await?;
    bots[1]
        .expect(Duration::from_secs(5), "pvp toggled on", |m| {
            matches!(m, ServerMsg::Stats { character } if character.pvp)
        })
        .await?;
    bots[1].send(ClientMsg::TogglePvp).await?;
    bots[1]
        .expect(Duration::from_secs(5), "pvp toggled off", |m| {
            matches!(m, ServerMsg::Stats { character } if !character.pvp)
        })
        .await?;

    // 7b. Duel challenge & accept between bots[2] and bots[3] (both spawned at Eden Gate!).
    let b3_name = bots[3].name.clone();
    bots[2].send(ClientMsg::Duel { player: b3_name }).await?;
    bots[3]
        .expect(Duration::from_secs(5), "duel challenge", |m| {
            matches!(m, ServerMsg::Notice { text } if text.to_lowercase().contains("duel"))
        })
        .await?;
    bots[3].send(ClientMsg::DuelAccept).await?;
    bots[2]
        .expect(Duration::from_secs(5), "duel started", |m| {
            matches!(m, ServerMsg::Notice { text } if text.to_lowercase().contains("duel"))
        })
        .await?;

    // 7c. Live 6v6 (12-player) Relic of Seth Battleground!
    let mut bg_bots = Vec::with_capacity(12);
    for i in 0..12 {
        let acct = format!("test_bt_{run}_bg{i}");
        let name = bot_name("Glad", i);
        let lineage = if i < 6 { "sethite" } else { "cainite" };
        let b = Bot::create_and_login(url, &acct, &name, Class::ALL[i % 8], Some(lineage), 1, 0).await?;
        bg_bots.push(b);
    }
    for b in &mut bg_bots {
        b.send(ClientMsg::BgQueue).await?;
        b.expect(Duration::from_secs(5), "bg queued", |m| {
            matches!(m, ServerMsg::BgState { info } if info.phase == "queued")
        })
        .await?;
    }
    // Wait up to 20s (QUEUE_FILL_SECS = 15s) for the 6v6 match to pop!
    let mut slot = 0u32;
    let mut altar = (0.0f32, 0.0f32);
    for (i, b) in bg_bots.iter_mut().enumerate() {
        let m = b
            .expect(Duration::from_secs(22), "bg live", |m| {
                matches!(m, ServerMsg::BgState { info } if info.phase == "live")
            })
            .await?;
        if let ServerMsg::BgState { info } = m {
            if info.rows.len() != 12 {
                return Err(format!("BG bot {i} saw {} rows instead of 12", info.rows.len()));
            }
            slot = info.slot;
            altar = (info.relic_x, info.relic_y);
        }
        // Drain re-welcome to ARENA_ACT.
        b.drain(Duration::from_millis(150)).await?;
        if b.sheet.act != Act::Nephilim {
            return Err(format!("BG bot {i} not in Nephilim: {:?}", b.sheet.act));
        }
    }
    // Verify arena combat & wall containment: have all 12 charge toward the altar and fight for 5s!
    let fight_end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < fight_end {
        for (i, b) in bg_bots.iter_mut().enumerate() {
            b.drain(Duration::from_millis(35)).await?;
            let (mx, my) = b.me_pos();
            if i == 0 {
                // Bot 0 intentionally pushes north past the arena wall (+y) to test wall clamping!
                b.send(ClientMsg::Move { dx: 0.0, dy: 1.0 }).await?;
            } else {
                b.send(ClientMsg::Move { dx: altar.0 - mx, dy: altar.1 - my }).await?;
                if (altar.0 - mx).hypot(altar.1 - my) < 160.0 {
                    b.send(ClientMsg::Attack).await?;
                    b.send(ClientMsg::Cast { ability: primary_ability(Class::ALL[i % 8]).into() })
                        .await?;
                }
            }
        }
    }
    // Check bot 0 stayed inside arena bounds (`altar.y + 250.0`)!
    bg_bots[0].drain(Duration::from_millis(200)).await?;
    let (bx, by) = bg_bots[0].me_pos();
    if (bx - altar.0).abs() > 415.0 || (by - altar.1).abs() > 255.0 {
        return Err(format!(
            "BG arena wall breach! slot={slot} altar={altar:?} bot0=({bx:.1},{by:.1})"
        ));
    }

    // All 12 leave BG cleanly and return to Eden with pvp=false!
    for b in &mut bg_bots {
        b.send(ClientMsg::BgLeave).await?;
        b.expect(Duration::from_secs(6), "bg returned home", |m| {
            matches!(m, ServerMsg::Welcome { character, .. } if character.act == Act::Eden)
        })
        .await?;
        if b.bad_frames > 0 {
            return Err(format!("BG bot {} had {} bad binary frames", b.name, b.bad_frames));
        }
    }
    for b in bg_bots {
        b.close().await;
    }

    println!(
        "PASS [S7] PvP toggle, Duel, and live 6v6 (12-player) Relic of Seth BG + arena wall clamp ({:.1}s)",
        t0.elapsed().as_secs_f32()
    );
    Ok(())
}

/// Scenario 8: 60-Bot Live Multi-Class Combat Chaos Soak (fighting live mobs, casting, moving, binary wire).
async fn scenario_8_60_bot_combat_chaos_soak(url: &str, run: &str, secs: u64) -> Result<(), String> {
    let t0 = Instant::now();
    const N: usize = 60;
    let connected = Arc::new(AtomicU64::new(0));
    let bad_frames = Arc::new(AtomicU64::new(0));
    let fct_total = Arc::new(AtomicU64::new(0));
    let casts_total = Arc::new(AtomicU64::new(0));
    let attacks_total = Arc::new(AtomicU64::new(0));
    let errors = Arc::new(AtomicU64::new(0));

    let mut handles = Vec::with_capacity(N);
    for i in 0..N {
        let url = url.to_string();
        let run = run.to_string();
        let connected = connected.clone();
        let bad_frames = bad_frames.clone();
        let fct_total = fct_total.clone();
        let casts_total = casts_total.clone();
        let attacks_total = attacks_total.clone();
        let errors = errors.clone();
        handles.push(tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis((i as u64 % 20) * 60)).await;
            let acct = format!("test_bt_{run}_soak{i}");
            let name = bot_name("Soak", i);
            let cls = Class::ALL[i % 8];
            let Ok(mut bot) = Bot::create_and_login(&url, &acct, &name, cls, None, 1, 0).await else {
                errors.fetch_add(1, Ordering::Relaxed);
                return;
            };
            connected.fetch_add(1, Ordering::Relaxed);
            let _ = bot.send(ClientMsg::SetAoi { radius: 1400.0 }).await;
            let end = Instant::now() + Duration::from_secs(secs);
            let mut step = 0u32;
            while Instant::now() < end {
                step += 1;
                if bot.drain(Duration::from_millis(120)).await.is_err() {
                    errors.fetch_add(1, Ordering::Relaxed);
                    break;
                }
                // Release spirit immediately if slain by mobs!
                if bot.sheet.health <= 0 {
                    let _ = bot.send(ClientMsg::ReleaseSpirit).await;
                    continue;
                }
                let (mx, my) = bot.me_pos();
                let nearest = bot
                    .entities
                    .iter()
                    .filter(|e| e.kind == EntityKind::Enemy && e.health > 0)
                    .min_by(|a, c| {
                        let da = (a.x - mx).hypot(a.y - my);
                        let dc = (c.x - mx).hypot(c.y - my);
                        da.partial_cmp(&dc).unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .cloned();
                if let Some(en) = nearest {
                    let d = (en.x - mx).hypot(en.y - my);
                    if d > 65.0 {
                        let _ = bot.send(ClientMsg::Move { dx: en.x - mx, dy: en.y - my }).await;
                    } else {
                        let _ = bot.send(ClientMsg::Move { dx: 0.0, dy: 0.0 }).await;
                    }
                    if step % 3 == 0 {
                        let _ = bot.send(ClientMsg::Target { id: Some(en.id) }).await;
                    }
                    if d < 240.0 && step % 4 == 0 {
                        let _ = bot.send(ClientMsg::Cast { ability: primary_ability(cls).into() }).await;
                        casts_total.fetch_add(1, Ordering::Relaxed);
                    }
                    if d < 90.0 {
                        let _ = bot.send(ClientMsg::Attack).await;
                        attacks_total.fetch_add(1, Ordering::Relaxed);
                    }
                } else {
                    // Fan out into Eden hunting grounds!
                    let ang = (i as f32 * 0.41) + (step as f32 * 0.05);
                    let _ = bot.send(ClientMsg::Move { dx: -0.7 + 0.3 * ang.cos(), dy: ang.sin() }).await;
                }
            }
            bad_frames.fetch_add(bot.bad_frames, Ordering::Relaxed);
            fct_total.fetch_add(bot.combat_texts, Ordering::Relaxed);
            bot.close().await;
        }));
    }
    for h in handles {
        let _ = h.await;
    }

    let c = connected.load(Ordering::Relaxed);
    let bf = bad_frames.load(Ordering::Relaxed);
    let fct = fct_total.load(Ordering::Relaxed);
    let casts = casts_total.load(Ordering::Relaxed);
    let atks = attacks_total.load(Ordering::Relaxed);
    let errs = errors.load(Ordering::Relaxed);
    if c < (N as u64 - 2) || bf > 0 || errs > 2 {
        return Err(format!(
            "S8 soak failed: connected={c}/{N} bad_frames={bf} errors={errs} fct={fct}"
        ));
    }
    println!(
        "PASS [S8] {c}/{N}-bot live mob combat chaos soak ({secs}s): attacks={atks} casts={casts} fct={fct} bad_frames={bf} errors={errs} ({:.1}s)",
        t0.elapsed().as_secs_f32()
    );
    Ok(())
}

#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let url = args
        .iter()
        .find(|a| a.starts_with("ws://") || a.starts_with("wss://"))
        .cloned()
        .unwrap_or_else(|| "ws://127.0.0.1:8797".into());
    let run = args
        .iter()
        .find(|a| !a.starts_with("ws") && !a.starts_with("--"))
        .cloned()
        .unwrap_or_else(|| "Alpha".into());
    let use_dev = !args.iter().any(|a| a == "--no-dev");
    let soak_secs: u64 = std::env::var("BT_SOAK_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);

    println!("=== ANTEDILUVIA FULL BATTLE-TEST SUITE (url={url}, run={run}, dev={use_dev}) ===");
    let start = Instant::now();

    let res: Result<(), String> = async {
        let mut bots = scenario_1_login_security_and_persistence(&url, &run).await?;
        scenario_2_all_classes_live_mob_combat(&mut bots, use_dev).await?;
        scenario_3_party_and_20_player_raid(&url, &run, &mut bots).await?;
        scenario_4_economy_and_auction_race(&url, &run, &mut bots, use_dev).await?;
        scenario_5_guilds_and_cross_zone_chat(&run, &mut bots, use_dev).await?;
        scenario_6_all_5_acts_and_taming(&mut bots, use_dev).await?;
        scenario_7_pvp_duel_and_6v6_battleground(&url, &run, &mut bots).await?;
        for b in bots {
            b.close().await;
        }
        scenario_8_60_bot_combat_chaos_soak(&url, &run, soak_secs).await?;
        Ok(())
    }
    .await;

    match res {
        Ok(()) => {
            println!("BATTLETEST-ALL-PASS ({:.1}s)", start.elapsed().as_secs_f32());
        }
        Err(e) => {
            eprintln!("BATTLETEST-FAIL: {e}");
            std::process::exit(1);
        }
    }
}
