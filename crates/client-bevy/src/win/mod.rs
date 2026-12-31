// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Classic MMO windows (B01/B02/B04/B06-B08 client side).
//!
//! One small framework, one module per window:
//!
//! * `WinState` holds which windows are open (a stack: the last one is on
//!   top and is what Escape closes), the data the server sent for them
//!   (board, flight routes, friends, who, raid, channels, loot) and the
//!   latest snapshot reduced to radar blips (minimap, markers, death).
//! * Windows are rebuilt from scratch whenever their data changes. They are
//!   plain Bevy UI; nothing here reads movement keys, so an open window never
//!   stops the character from walking.
//! * Every button carries a [`WinAction`]; most simply send `ClientMsg`s, so
//!   the same windows work against the server and the solo (`local`) driver.
//!
//! `ANTEDILUVIA_AUTOCMD="ui bags;ui map;ui close"` opens windows in the
//! windowless screenshot mode (see [`WinState::autocmd`]).

pub mod announce;
pub mod auction;
pub mod bags;
pub mod bank;
pub mod board;
pub mod buffs;
pub mod charsheet;
pub mod chattabs;
pub mod crafting;
pub mod death;
pub mod deeds;
pub mod devpanel;
pub mod flight;
pub mod guild;
pub mod keybinds;
pub mod layout;
pub mod loot;
pub mod player;
pub mod mail;
pub mod markers;
pub mod minimap;
pub mod questlog;
pub mod rested;
pub mod rolls;
pub mod social;
pub mod spellbook;
pub mod swap;
pub mod vendor;
pub mod worldmap;
pub mod zonebanner;
pub mod bgboard;

use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};

use antediluvia_protocol::{
    Act, AuctionListing, BoardQuest, CharacterSheet, ClientMsg, EntityKind, EntityState, FlightNode, FriendEntry,
    ServerMsg, WhoEntry,
};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::ui::{FocusPolicy, RelativeCursorPosition};

use crate::net::NetTx;
use crate::Session;

// ─── Design tokens (match ui.rs / menu.rs) ───────────────────────────────────

// Nearly opaque: windows may overlap, and text bleeding through is unreadable.
pub(crate) const PANEL: Color = Color::srgba(0.08, 0.08, 0.12, 0.985);
pub(crate) const INSET: Color = Color::srgb(0.13, 0.13, 0.17);
pub(crate) const TEXT: Color = Color::srgb(0.92, 0.90, 0.85);
pub(crate) const TEXT_DIM: Color = Color::srgb(0.62, 0.60, 0.55);
pub(crate) const GOLD: Color = Color::srgb(0.98, 0.90, 0.55);
pub(crate) const GOOD: Color = Color::srgb(0.45, 0.90, 0.45);
pub(crate) const BAD: Color = Color::srgb(0.95, 0.38, 0.32);
pub(crate) const BTN: Color = Color::srgb(0.16, 0.16, 0.20);
pub(crate) const BTN_HOVER: Color = Color::srgb(0.26, 0.26, 0.33);
pub(crate) const BORDER: Color = Color::srgb(0.45, 0.40, 0.28);

// ─── Window identity ─────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Win {
    Bags,
    Character,
    QuestLog,
    Spellbook,
    Map,
    Vendor,
    Loot,
    Board,
    Flight,
    Social,
    Guild,
    Auction,
    Keybinds,
    Crafting,
    Deeds,
    Bank,
    Mail,
    Rolls,
    Options,
    Player,
    Swap,
    Ready,
}

impl Win {
    pub const ALL: [Win; 22] = [
        Win::Bags,
        Win::Character,
        Win::QuestLog,
        Win::Spellbook,
        Win::Map,
        Win::Vendor,
        Win::Loot,
        Win::Board,
        Win::Flight,
        Win::Social,
        Win::Guild,
        Win::Auction,
        Win::Keybinds,
        Win::Crafting,
        Win::Deeds,
        Win::Bank,
        Win::Mail,
        Win::Rolls,
        Win::Options,
        Win::Player,
        Win::Swap,
        Win::Ready,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Win::Bags => "Bags",
            Win::Character => "Character",
            Win::QuestLog => "Quest Log",
            Win::Spellbook => "Spellbook",
            Win::Map => "World Map",
            Win::Vendor => "Vendor",
            Win::Loot => "Loot",
            Win::Board => "Notice Board",
            Win::Flight => "Flight Master",
            Win::Social => "Social",
            Win::Guild => "Guild",
            Win::Auction => "Auction House",
            Win::Keybinds => "Keys and Commands",
            Win::Crafting => "Crafting",
            Win::Deeds => "Deeds",
            Win::Bank => "Bank",
            Win::Mail => "Mail and Parcels",
            Win::Rolls => "Party Loot",
            Win::Options => "Options",
            Win::Player => "Player",
            Win::Swap => "Trade",
            Win::Ready => "Ready?",
        }
    }

    /// Name used by the `ui <name>` autocmd and `/ui <name>`.
    pub fn name(self) -> &'static str {
        match self {
            Win::Bags => "bags",
            Win::Character => "character",
            Win::QuestLog => "quests",
            Win::Spellbook => "spellbook",
            Win::Map => "map",
            Win::Vendor => "vendor",
            Win::Loot => "loot",
            Win::Board => "board",
            Win::Flight => "flight",
            Win::Social => "social",
            Win::Guild => "guild",
            Win::Auction => "auction",
            Win::Keybinds => "keys",
            Win::Crafting => "crafting",
            Win::Deeds => "deeds",
            Win::Bank => "bank",
            Win::Mail => "mail",
            Win::Rolls => "rolls",
            Win::Options => "options",
            Win::Player => "player",
            Win::Swap => "swap",
            Win::Ready => "ready",
        }
    }

    pub fn from_name(s: &str) -> Option<Win> {
        let s = s.trim().to_lowercase();
        Win::ALL.into_iter().find(|w| w.name() == s).or(match s.as_str() {
            "bag" | "inventory" => Some(Win::Bags),
            "char" | "sheet" | "paperdoll" => Some(Win::Character),
            "questlog" | "quest" | "log" => Some(Win::QuestLog),
            "spells" | "abilities" => Some(Win::Spellbook),
            "worldmap" => Some(Win::Map),
            "flights" => Some(Win::Flight),
            "friends" | "who" | "raid" => Some(Win::Social),
            "guildroster" | "roster" => Some(Win::Guild),
            "ah" | "auctions" | "auctionhouse" => Some(Win::Auction),
            "keybinds" | "bindings" | "help" | "commands" => Some(Win::Keybinds),
            "craft" | "professions" => Some(Win::Crafting),
            "achievements" | "titles" => Some(Win::Deeds),
            "settings" => Some(Win::Options),
            "vault" => Some(Win::Bank),
            "parcel" | "parcels" => Some(Win::Mail),
            "trade" => Some(Win::Swap),
            _ => None,
        })
    }

    /// Key that toggles the window (the data-driven ones open on arrival).
    pub fn key(self) -> Option<KeyCode> {
        match self {
            Win::Bags => Some(KeyCode::KeyB),
            Win::Character => Some(KeyCode::KeyC),
            Win::QuestLog => Some(KeyCode::KeyL),
            Win::Spellbook => Some(KeyCode::KeyP),
            Win::Map => Some(KeyCode::KeyM),
            Win::Social => Some(KeyCode::KeyO),
            Win::Guild => Some(KeyCode::KeyG),
            Win::Keybinds => Some(KeyCode::KeyK),
            Win::Crafting => Some(KeyCode::KeyN),
            Win::Deeds => Some(KeyCode::KeyJ),
            _ => None,
        }
    }

    /// Messages that refresh a window's server-side data when it opens.
    fn on_open(self) -> Vec<ClientMsg> {
        match self {
            Win::Social => vec![ClientMsg::FriendList, ClientMsg::Who { filter: None }, ClientMsg::ChannelList],
            Win::Guild => vec![ClientMsg::GuildRoster],
            Win::Auction => vec![ClientMsg::AuctionBrowse],
            Win::Mail => vec![ClientMsg::FriendList, ClientMsg::Who { filter: None }],
            _ => Vec::new(),
        }
    }
}

// ─── State ───────────────────────────────────────────────────────────────────

/// One entity of the latest snapshot, reduced to what the radar needs.
#[derive(Clone, Debug)]
pub struct Blip {
    pub id: u64,
    pub kind: EntityKind,
    pub x: f32,
    pub y: f32,
    pub name: Option<String>,
    pub alive: bool,
    /// Gathering spots: their own dot colour.
    pub dot: Option<[f32; 3]>,
}

/// One aura the server reported (`ServerMsg::Auras`), with its end time on
/// the client clock.
#[derive(Clone, Debug, PartialEq)]
pub struct TimedAura {
    pub kind: String,
    pub ability: String,
    pub until: f32,
    pub mine: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SocialTab {
    #[default]
    Friends,
    Ignore,
    Who,
    Raid,
    Channels,
}

#[derive(Clone, Debug)]
pub struct ZoneCard {
    pub name: String,
    pub subtitle: String,
    pub pvp: bool,
    pub left: f32,
}

#[derive(Resource)]
pub struct WinState {
    /// Open windows, bottom to top.
    pub open: Vec<Win>,
    /// Something a window shows changed: rebuild.
    pub dirty: bool,
    /// Escape closed a window this frame, so the game menu must not open.
    pub esc_consumed: bool,
    /// `ui menu` autocmd: open the Escape menu without a key press.
    pub want_menu: bool,
    /// The pointer is over a window (suppresses click-to-attack).
    pub pointer_busy: bool,
    // ── radar ──
    pub blips: Vec<Blip>,
    /// Own position and facing from the latest snapshot.
    pub me: Option<(f32, f32, f32)>,
    pub me_health: i32,
    // ── server data ──
    pub board: Option<(String, Vec<BoardQuest>)>,
    pub flights: Option<(Option<String>, Vec<FlightNode>)>,
    pub friends: Vec<FriendEntry>,
    pub ignored: Vec<String>,
    pub who: Vec<WhoEntry>,
    pub who_total: u32,
    pub raid_leader: String,
    pub raid: Vec<String>,
    pub guild_name: String,
    pub guild_members: Vec<String>,
    pub guild_online: Vec<bool>,
    pub channels_joined: Vec<String>,
    pub channels_available: Vec<String>,
    /// Most recent drops, newest last.
    pub loot: VecDeque<String>,
    /// A drop arrived: (re)start the loot window's timer.
    pub loot_fresh: bool,
    /// Seconds until the auto-opened loot window closes itself.
    pub loot_left: f32,
    pub zone: Option<ZoneCard>,
    /// Battleground queue / match state (B10); `None` when idle.
    pub bg: Option<antediluvia_protocol::BgInfo>,
    /// Latest aura list per entity (B2-3); dropped when the entity leaves.
    pub auras: HashMap<u64, Vec<TimedAura>>,
    pub chat_tab: chattabs::ChatTab,
    pub social_tab: SocialTab,
    /// How far each window's body is scrolled, kept across rebuilds (UI-03).
    pub scroll: HashMap<Win, f32>,
    /// Chat scrollback: lines of the current tab below the view (0 = newest).
    pub chat_scroll: usize,
    /// Latest auction-house lots (reply to `AuctionBrowse`).
    pub auctions: Option<Vec<AuctionListing>>,
    /// Item being put up for auction and its asking price.
    pub ah_draft: Option<(String, u32)>,
    /// Where the player dragged each window, from its home spot (UI-11).
    pub offsets: HashMap<Win, (f32, f32)>,
    /// A title-row drag in progress.
    pub drag: Option<WinDrag>,
    /// Bags: the item clicked on, and whether the view is sorted.
    pub bag_pick: Option<String>,
    pub bag_sort: bool,
    /// Crafting: the open tab, and whether to hide what cannot be made.
    pub craft_tab: &'static str,
    pub craft_ready: bool,
    pub deed_page: &'static str,
    pub parcel: mail::Parcel,
    pub rolls: Vec<rolls::Roll>,
    /// News lines waiting for the banner, with the seconds each has left.
    pub news: VecDeque<(String, f32)>,
    /// Options the player just pressed; `options.rs` applies them.
    pub settings: Vec<crate::options::Set>,
    /// The action waiting for its new key.
    pub rebind: Option<KeyCode>,
    /// The trade on the table, or somebody's ask for one.
    pub swap: Option<antediluvia_protocol::Swap>,
    /// Changes to our side the player just clicked (`swap::tick`).
    pub lays: Vec<swap::Lay>,
    /// Somebody asks whether the group is ready.
    pub ready: Option<swap::Check>,
    /// Marks our group put over its targets: (who, 1 to 8).
    pub marks: Vec<(u64, u8)>,
    /// The player being looked at (`Win::Player`).
    pub card: player::Card,
    /// Whom the character walks after.
    pub follow: Option<String>,
    /// Emotes to act out: (who, which).
    pub acts: Vec<(String, String)>,
    /// Players in view with no health left, yourself included.
    pub fallen: std::collections::HashSet<u64>,
    /// Text to start the chat line with.
    pub prefill: Option<String>,
}

/// A window being dragged by its title row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WinDrag {
    pub win: Win,
    /// Cursor where the drag began.
    pub start: Vec2,
    /// The window's offset when it began.
    pub from: (f32, f32),
}

impl Default for WinState {
    fn default() -> Self {
        Self {
            open: Vec::new(),
            dirty: false,
            esc_consumed: false,
            want_menu: false,
            pointer_busy: false,
            blips: Vec::new(),
            me: None,
            me_health: 1,
            board: None,
            flights: None,
            friends: Vec::new(),
            ignored: Vec::new(),
            who: Vec::new(),
            who_total: 0,
            raid_leader: String::new(),
            raid: Vec::new(),
            guild_name: String::new(),
            guild_members: Vec::new(),
            guild_online: Vec::new(),
            channels_joined: Vec::new(),
            channels_available: Vec::new(),
            loot: VecDeque::new(),
            loot_fresh: false,
            loot_left: 0.0,
            zone: None,
            bg: None,
            auras: HashMap::new(),
            chat_tab: chattabs::ChatTab::All,
            social_tab: SocialTab::Friends,
            scroll: HashMap::new(),
            chat_scroll: 0,
            auctions: None,
            ah_draft: None,
            offsets: HashMap::new(),
            drag: None,
            bag_pick: None,
            bag_sort: false,
            settings: Vec::new(),
            rebind: None,
            swap: None,
            lays: Vec::new(),
            ready: None,
            marks: Vec::new(),
            card: player::Card::default(),
            follow: None,
            acts: Vec::new(),
            fallen: Default::default(),
            prefill: None,
            craft_tab: crafting::BASICS,
            craft_ready: false,
            deed_page: antediluvia_sim::deeds::PAGES[0],
            parcel: mail::Parcel::default(),
            rolls: Vec::new(),
            news: VecDeque::new(),
        }
    }
}

impl WinState {
    pub fn is_open(&self, w: Win) -> bool {
        self.open.contains(&w)
    }

    /// Open (or raise) a window.
    pub fn open(&mut self, w: Win) {
        self.open.retain(|o| *o != w);
        self.open.push(w);
        self.dirty = true;
    }

    /// Bring a window to the front without rebuilding it (click-to-raise).
    /// False when it was already on top or is not open.
    pub fn raise(&mut self, w: Win) -> bool {
        match self.open.iter().position(|o| *o == w) {
            Some(i) if i + 1 < self.open.len() => {
                let w = self.open.remove(i);
                self.open.push(w);
                true
            }
            _ => false,
        }
    }

    /// Draw order of an open window: later-opened (or raised) on top, all
    /// above the HUD and below the game menu (50) and tooltips (100).
    pub fn z_of(&self, w: Win) -> i32 {
        // Questions with a clock running stay in sight.
        if matches!(w, Win::Ready | Win::Rolls) {
            return 40 + (w == Win::Ready) as i32;
        }
        10 + self.open.iter().position(|o| *o == w).unwrap_or(0) as i32
    }

    pub fn close(&mut self, w: Win) {
        let before = self.open.len();
        self.open.retain(|o| *o != w);
        if self.open.len() != before {
            self.dirty = true;
        }
    }

    /// Returns true when the window is open afterwards.
    pub fn toggle(&mut self, w: Win) -> bool {
        if self.is_open(w) {
            self.close(w);
            false
        } else {
            self.open(w);
            true
        }
    }

    /// Close the topmost window. False when none was open.
    pub fn close_top(&mut self) -> bool {
        match self.open.pop() {
            Some(_) => {
                self.dirty = true;
                true
            }
            None => false,
        }
    }

    /// `ui <what>` from `ANTEDILUVIA_AUTOCMD`: `ui bags`, `ui only map`,
    /// `ui close`, `ui menu`, `ui social:who`, `ui chat:trade`, `ui talk`,
    /// `ui interact`, `ui accept`. Returns the messages to send.
    /// Announce a place across the top of the screen.
    pub fn arrive(&mut self, name: &str, subtitle: &str) {
        self.zone = Some(ZoneCard { name: name.into(), subtitle: subtitle.into(), pvp: false, left: zonebanner::SHOW_SECS });
    }

    pub fn autocmd(&mut self, arg: &str, act: Act) -> Vec<ClientMsg> {
        let arg = arg.trim();
        if let Some(rest) = arg.strip_prefix("only ") {
            self.open.clear();
            self.dirty = true;
            return self.autocmd(rest, act);
        }
        match arg {
            "close" | "none" => {
                self.open.clear();
                self.dirty = true;
                return Vec::new();
            }
            "menu" => {
                self.want_menu = true;
                return Vec::new();
            }
            // Scripted stand-ins for the E and F keys and for clicking the
            // first "Accept" on the open board.
            "talk" => return vec![ClientMsg::Talk],
            "interact" => {
                return self
                    .me
                    .and_then(|(x, y, _)| markers::place_action(act, x, y))
                    .map(|(_, m)| vec![m])
                    .unwrap_or_default();
            }
            "accept" => {
                let first = self.board.as_ref().and_then(|(_, q)| q.iter().find(|q| q.status == "available"));
                return first
                    .map(|q| vec![ClientMsg::QuestAccept { id: q.id.clone() }, ClientMsg::QuestBoard])
                    .unwrap_or_default();
            }
            _ => {}
        }
        // "scroll 200": scroll the top window's body (wheel stand-in);
        // "chatscroll 12": scroll the chat back 12 lines.
        if let Some(n) = arg.strip_prefix("scroll ").and_then(|n| n.trim().parse::<f32>().ok()) {
            if let Some(top) = self.open.last().copied() {
                self.scroll.insert(top, n.max(0.0));
                self.dirty = true;
            }
            return Vec::new();
        }
        // "learn warden_power": the spellbook's talent + button.
        if let Some(id) = arg.strip_prefix("learn ") {
            return vec![ClientMsg::LearnTalent { talent: id.trim().to_string() }];
        }
        // "ahlist": the List button on the drafted listing.
        if arg == "ahlist" {
            return match self.ah_draft.take() {
                Some((item, price)) => {
                    self.dirty = true;
                    vec![ClientMsg::AuctionList { item, price }, ClientMsg::AuctionBrowse]
                }
                None => Vec::new(),
            };
        }
        // "ahdraft bronze_sword": the right-click that drafts a listing.
        if let Some(item) = arg.strip_prefix("ahdraft ") {
            let item = item.trim().to_string();
            self.ah_draft = Some((item.clone(), auction::default_price(&item)));
            self.dirty = true;
            return Vec::new();
        }
        if let Some(n) = arg.strip_prefix("chatscroll ").and_then(|n| n.trim().parse::<usize>().ok()) {
            self.chat_scroll = n;
            return Vec::new();
        }
        if let Some(item) = arg.strip_prefix("offer ") {
            self.lays.push(match item.parse() {
                Ok(gold) => swap::Lay::Gold(gold),
                Err(_) => swap::Lay::Add(item.to_string()),
            });
            return Vec::new();
        }
        if arg == "agree" {
            return self.swap.iter().map(|d| ClientMsg::SwapAgree { rev: d.rev }).collect();
        }
        if let Some(tab) = arg.strip_prefix("chat:") {
            if let Some(t) = chattabs::ChatTab::from_name(tab) {
                self.chat_tab = t;
            }
            return Vec::new();
        }
        let (name, sub) = arg.split_once(':').unwrap_or((arg, ""));
        let Some(w) = Win::from_name(name) else { return Vec::new() };
        if w == Win::Social {
            self.social_tab = match sub {
                "ignore" => SocialTab::Ignore,
                "who" => SocialTab::Who,
                "raid" => SocialTab::Raid,
                "channels" => SocialTab::Channels,
                _ => self.social_tab,
            };
        }
        if w == Win::Crafting {
            if let Some(t) = antediluvia_sim::crafts::CRAFTS.into_iter().find(|c| *c == sub) {
                self.craft_tab = t;
            }
        }
        if w == Win::Deeds {
            if let Some(t) = antediluvia_sim::deeds::PAGES.into_iter().find(|c| c.eq_ignore_ascii_case(sub)) {
                self.deed_page = t;
            }
        }
        self.open(w);
        // The data-driven windows ask the server; it replies only when the
        // character stands at a board / flight master.
        match w {
            Win::Board => vec![ClientMsg::QuestBoard],
            Win::Flight => vec![ClientMsg::FlightList],
            other => other.on_open(),
        }
    }

    /// Reduce a snapshot to radar blips.
    pub fn radar(&mut self, entities: &[EntityState], my_id: Option<u64>) {
        // Auras of entities that left the view go with them.
        if !self.auras.is_empty() {
            let here: std::collections::HashSet<u64> = entities.iter().map(|e| e.id).collect();
            self.auras.retain(|id, _| here.contains(id) || Some(*id) == my_id);
        }
        self.blips.clear();
        self.fallen.clear();
        for e in entities {
            if e.kind == EntityKind::Player && e.health <= 0 {
                self.fallen.insert(e.id);
            }
            if Some(e.id) == my_id {
                self.me = Some((e.x, e.y, e.rot));
                self.me_health = e.health;
                continue;
            }
            self.blips.push(Blip { id: e.id, kind: e.kind, x: e.x, y: e.y, name: e.name.clone(), alive: e.health > 0, dot: e.tag.as_deref().filter(|_| e.kind == EntityKind::Resource).and_then(crate::nodes::dot) });
        }
    }

    /// A server notice: loot lines feed the loot window, vendor greetings
    /// open the vendor window.
    pub fn on_notice(&mut self, text: &str) {
        if let Some(item) = loot::parse_loot(text) {
            if self.loot.len() >= loot::KEEP {
                self.loot.pop_front();
            }
            self.loot.push_back(item.to_string());
            self.loot_fresh = true;
            self.dirty = true;
        } else if text.starts_with("Innkeeper:") || text.starts_with("Quartermaster:") {
            self.open(Win::Vendor);
        }
    }

    /// The server's aura list for `entity` replaces the last one; `secs`
    /// become end times on the client clock.
    pub fn set_auras(&mut self, entity: u64, auras: Vec<antediluvia_protocol::AuraInfo>, now: f32) {
        let list: Vec<TimedAura> = auras
            .into_iter()
            .map(|a| TimedAura { kind: a.kind, ability: a.ability, until: now + a.secs.max(0.0), mine: a.mine })
            .collect();
        if list.is_empty() {
            self.auras.remove(&entity);
        } else {
            self.auras.insert(entity, list);
        }
    }

    /// Auras on an entity (empty when none or no entity).
    pub fn auras_of(&self, id: Option<u64>) -> &[TimedAura] {
        id.and_then(|id| self.auras.get(&id)).map_or(&[], |v| v.as_slice())
    }
}

/// Route the beta-server-track messages: structured data goes to the windows,
/// the rest (and anything a closed window would otherwise hide) to the chat.
pub(crate) fn on_server_msg(msg: ServerMsg, session: &mut Session, st: &mut WinState) {
    match msg {
        ServerMsg::QuestBoard { place, quests } => {
            st.board = Some((place, quests));
            st.open(Win::Board);
        }
        ServerMsg::Auctions { listings } => {
            st.auctions = Some(listings);
            st.open(Win::Auction);
        }
        ServerMsg::FlightPaths { here, nodes } => {
            st.flights = Some((here, nodes));
            st.open(Win::Flight);
        }
        ServerMsg::ZoneBanner { ref name, ref subtitle, pvp, .. } => {
            st.zone = Some(ZoneCard { name: name.clone(), subtitle: subtitle.clone(), pvp, left: zonebanner::SHOW_SECS });
            crate::track_ui::on_server_msg(msg, session);
            // The dedicated banner replaces the one-line fallback.
            session.banner = None;
        }
        ServerMsg::Friends { ref friends, ref ignored } => {
            st.friends = friends.clone();
            st.ignored = ignored.clone();
            st.dirty = true;
            if !st.is_open(Win::Social) {
                crate::track_ui::on_server_msg(msg, session);
            }
        }
        ServerMsg::WhoList { ref players, total } => {
            st.who = players.clone();
            st.who_total = total;
            st.dirty = true;
            if !st.is_open(Win::Social) {
                crate::track_ui::on_server_msg(msg, session);
            }
        }
        ServerMsg::RaidInfo { ref leader, ref members } => {
            st.raid_leader = leader.clone();
            st.raid = members.clone();
            st.dirty = true;
            crate::track_ui::on_server_msg(msg, session);
        }
        ServerMsg::Channels { ref joined, ref available } => {
            st.channels_joined = joined.clone();
            st.channels_available = available.clone();
            st.dirty = true;
            if !st.is_open(Win::Social) {
                crate::track_ui::on_server_msg(msg, session);
            }
        }
        ServerMsg::GuildInfo { name, members, online } => {
            st.guild_name = name.clone();
            st.guild_members = members.clone();
            st.guild_online = online;
            st.dirty = true;
            if !st.is_open(Win::Guild) {
                let line = if name.is_empty() {
                    "Left guild.".to_string()
                } else {
                    format!("<{name}>: {}", members.join(", "))
                };
                crate::push_chat(session, line);
            }
        }
        // The bags and character sheet compute rarity and wear from the sheet
        // (same sim tables as the server), so `Gear` only matters to `/gear`.
        ServerMsg::BgState { info } => {
            st.bg = (info.phase != "idle").then_some(info);
        }
        ServerMsg::Inspect { who } => player::on_answer(st, *who),
        ServerMsg::Assist { id } => {
            if session.enemies.iter().any(|e| e.id == id) {
                crate::targeting::set_target(session, Some(id));
            } else {
                crate::push_chat(session, "Their foe is out of your sight.".to_string());
            }
        }
        ServerMsg::Emote { ref from, ref emote, .. } => {
            if st.acts.len() < 64 {
                st.acts.push((from.clone(), emote.clone()));
            }
            crate::track_ui::on_server_msg(msg, session);
        }
        ServerMsg::Swap { deal } => swap::on_swap(st, deal),
        ServerMsg::Marks { marks } => {
            st.marks = marks;
            st.dirty = true;
        }
        ServerMsg::ReadyCheck { by, secs } => swap::on_check(st, by, secs),
        ServerMsg::LootRoll { id, item, secs } => rolls::on_roll(st, id, item, secs),
        ServerMsg::Announce { text } => {
            crate::push_chat(session, text.clone());
            if st.news.len() < 6 {
                st.news.push_back((text, announce::SHOW_SECS));
            }
        }
        other => crate::track_ui::on_server_msg(other, session),
    }
}

// ─── Actions ─────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub enum Action {
    Nothing,
    Setting(crate::options::Set),
    Close(Win),
    /// Send these messages in order.
    Send(Vec<ClientMsg>),
    SocialTab(SocialTab),
    ChatTab(chattabs::ChatTab),
    /// Put a bag item on the auction listing line (UI-01).
    AhDraft(String),
    /// Raise or lower the listing price.
    AhPrice(i64),
    /// List the drafted item, then re-read the lots.
    AhList,
    AhCancel,
    /// Pick a bag item (again: put it back).
    BagPick(String),
    BagSort,
    CraftTab(&'static str),
    CraftReady,
    DeedPage(&'static str),
    /// Put an item in the parcel (and open the parcel window).
    Wrap(String),
    Unwrap,
    ParcelTo(String),
    ParcelGold(i64),
    ParcelGive(bool),
    ParcelSend,
    /// Answer a loot roll: 0 pass, 1 greed, 2 need.
    Roll(u32, u8),
    /// Open another window from a button.
    Open(Win),
    /// Start a chat line with this text.
    Say(String),
    /// Walk after someone, or stop.
    Follow(Option<String>),
    /// Change our side of the trade.
    Lay(swap::Lay),
    /// Answer a ready check.
    Ready(bool),
}

/// Left-click action of a button.
#[derive(Component)]
pub struct WinAction(pub Action);
/// Right-click action (bag slots).
#[derive(Component)]
pub struct RightAction(pub Action);
/// Hover text.
#[derive(Component)]
pub struct Tip(pub String);
/// Root node of a window.
#[derive(Component)]
pub struct WinRoot(pub Win);
/// A window's title row: drag it to move the window (UI-11).
#[derive(Component)]
pub struct DragHandle(pub Win);
/// A window's scrolling body (everything under the title row).
#[derive(Component)]
pub struct WinBody(pub Win);
/// The pointer over this node belongs to the UI, not the world.
#[derive(Component)]
pub struct Blocks;
/// Gets the standard hover highlight.
#[derive(Component)]
pub struct Hoverable;
#[derive(Component)]
struct TipRoot;
#[derive(Component)]
struct TipText;

fn perform(action: &Action, st: &mut WinState, tx: &NetTx) {
    match action {
        Action::Nothing => {}
        Action::Setting(s) => st.settings.push(*s),
        Action::Close(w) => st.close(*w),
        Action::Send(msgs) => {
            for m in msgs {
                tx.send(m.clone());
            }
        }
        Action::SocialTab(t) => {
            st.social_tab = *t;
            st.dirty = true;
        }
        Action::ChatTab(t) => st.chat_tab = *t,
        Action::AhDraft(item) => {
            st.ah_draft = Some((item.clone(), auction::default_price(item)));
            st.dirty = true;
        }
        Action::AhPrice(d) => {
            if let Some((_, price)) = st.ah_draft.as_mut() {
                *price = auction::step_price(*price, *d);
                st.dirty = true;
            }
        }
        Action::AhList => {
            if let Some((item, price)) = st.ah_draft.take() {
                tx.send(ClientMsg::AuctionList { item, price });
                tx.send(ClientMsg::AuctionBrowse);
                st.dirty = true;
            }
        }
        Action::AhCancel => {
            st.ah_draft = None;
            st.dirty = true;
        }
        Action::Roll(id, choice) => tx.send(rolls::answer(st, *id, *choice)),
        Action::ParcelSend => {
            if let Ok(msgs) = mail::messages(&st.parcel) {
                for m in msgs {
                    tx.send(m);
                }
                st.parcel = mail::Parcel { to: st.parcel.to.take(), give: st.parcel.give, ..default() };
                st.dirty = true;
            }
        }
        Action::Say(line) => st.prefill = Some(line.clone()),
        Action::Follow(who) => {
            st.follow = who.clone();
            st.dirty = true;
        }
        Action::Lay(l) => st.lays.push(l.clone()),
        Action::Ready(yes) => {
            tx.send(ClientMsg::Ready { yes: *yes });
            st.ready = None;
            st.close(Win::Ready);
        }
        Action::Open(w) => {
            st.open(*w);
            for m in w.on_open() {
                tx.send(m);
            }
        }
        Action::Wrap(item) => {
            st.parcel.item = Some(item.clone());
            st.bag_pick = None;
            if !st.is_open(Win::Mail) {
                perform(&Action::Open(Win::Mail), st, tx);
            }
            st.dirty = true;
        }
        other => {
            match other {
                Action::BagPick(i) => st.bag_pick = (st.bag_pick.as_ref() != Some(i)).then(|| i.clone()),
                Action::BagSort => st.bag_sort = !st.bag_sort,
                Action::CraftTab(t) => {
                    st.craft_tab = t;
                    st.scroll.remove(&Win::Crafting);
                }
                Action::CraftReady => st.craft_ready = !st.craft_ready,
                Action::DeedPage(t) => {
                    st.deed_page = t;
                    st.scroll.remove(&Win::Deeds);
                }
                Action::Unwrap => st.parcel.item = None,
                Action::ParcelTo(n) => st.parcel.to = Some(n.clone()),
                Action::ParcelGold(d) => st.parcel.gold = (st.parcel.gold as i64 + d).max(0) as u32,
                Action::ParcelGive(g) => {
                    st.parcel.give = *g;
                    st.parcel.to = None;
                }
                _ => {}
            }
            st.dirty = true;
        }
    }
}

// ─── UI helpers ──────────────────────────────────────────────────────────────

pub(crate) fn text(p: &mut ChildBuilder, s: impl Into<String>, size: f32, color: Color) {
    p.spawn((Text::new(s), TextFont { font_size: size, ..default() }, TextColor(color)));
}

/// A standard bordered button.
pub(crate) fn button(p: &mut ChildBuilder, label: impl Into<String>, action: Action, color: Color) {
    p.spawn((
        Button,
        Node {
            padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
            border: UiRect::all(Val::Px(1.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(BTN),
        BorderColor(BORDER),
        WinAction(action),
        Blocks,
        Hoverable,
    ))
    .with_children(|b| {
        b.spawn((
            Text::new(label),
            TextFont { font_size: 12.0, ..default() },
            TextColor(color),
            TextLayout::new_with_no_wrap(),
        ));
    });
}

/// A button of a tab strip: lit when it is the chosen one.
pub(crate) fn tab(p: &mut ChildBuilder, label: impl Into<String>, on: bool, action: Action) {
    p.spawn((
        Button,
        Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)), border: UiRect::all(Val::Px(1.0)), ..default() },
        BackgroundColor(if on { Color::srgb(0.30, 0.26, 0.14) } else { BTN }),
        BorderColor(if on { GOLD.with_alpha(0.6) } else { BORDER }),
        WinAction(action),
        Blocks,
    ))
    .with_children(|b| {
        b.spawn((
            Text::new(label),
            TextFont { font_size: 12.0, ..default() },
            TextColor(if on { GOLD } else { TEXT_DIM }),
            TextLayout::new_with_no_wrap(),
        ));
    });
}

/// A thin progress bar, `part` of the way from 0 to 1.
pub(crate) fn bar(p: &mut ChildBuilder, part: f32, color: Color) {
    p.spawn((
        Node { width: Val::Percent(100.0), height: Val::Px(6.0), flex_shrink: 0.0, ..default() },
        BackgroundColor(Color::srgb(0.05, 0.05, 0.07)),
    ))
    .with_children(|b| {
        b.spawn((
            Node { width: Val::Percent(part.clamp(0.0, 1.0) * 100.0), height: Val::Percent(100.0), ..default() },
            BackgroundColor(color.with_alpha(0.85)),
        ));
    });
}

/// One button per class, for a character that has none yet.
pub(crate) fn class_buttons(p: &mut ChildBuilder) {
    for class in antediluvia_protocol::Class::ALL {
        button(p, pretty(class.as_str()), Action::Send(vec![ClientMsg::SelectClass { class }]), TEXT);
    }
}

/// A horizontal row with a gap; children are laid out left to right.
pub(crate) fn row(p: &mut ChildBuilder, f: impl FnOnce(&mut ChildBuilder)) {
    p.spawn(Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        column_gap: Val::Px(8.0),
        ..default()
    })
    .with_children(f);
}

/// A dark inset block (list rows, cards).
pub(crate) fn card(p: &mut ChildBuilder, f: impl FnOnce(&mut ChildBuilder)) {
    p.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(Val::Px(6.0)),
            row_gap: Val::Px(2.0),
            ..default()
        },
        BackgroundColor(INSET),
    ))
    .with_children(f);
}

/// First halves of names that belong to someone ("gardeners_helm").
const OWNERS: &[&str] = &[
    "abels", "arkwrights", "artificers", "cains", "camps", "champions", "drinkers", "eaters", "enochs", "gardeners",
    "gaths", "giants", "gluttons", "gnawers", "healers", "hunters", "jareds", "lahmus", "lamechs", "mahaways", "mothers",
    "ohyahs", "penemues", "queens", "rahabs", "ravens", "rootmothers", "runners", "sailors", "semjazas", "shepherds",
    "ships", "smelters", "tenders", "titans", "tollkeepers", "widows",
];

/// "bronze_sword" -> "Bronze Sword"; "mount:dire_wolf" -> "Mount: Dire
/// Wolf"; "gardeners_helm" -> "Gardener's Helm"; small words stay small.
pub fn pretty(id: &str) -> String {
    let id = id.replace("giant_s_", "giants_").replace(':', ": ");
    let words: Vec<&str> = id.split(['_', ' ']).filter(|w| !w.is_empty()).collect();
    let last = words.len().saturating_sub(1);
    words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            if i > 0 && matches!(*w, "of" | "the" | "and" | "in") {
                return w.to_string();
            }
            let mut s: String = w.chars().next().map(|f| f.to_uppercase().collect::<String>()).unwrap_or_default() + &w[w.chars().next().map_or(0, char::len_utf8)..];
            if i < last && OWNERS.contains(w) {
                s.insert(s.len() - 1, '\'');
            }
            s
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A server line with item ids written as names: "You equip the
/// gardeners_helm." reads "You equip the Gardener's Helm."
pub fn plain_words(line: &str) -> String {
    let id = |w: &str| w.contains('_') && w.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b':');
    line.split(' ')
        .map(|w| {
            let core = w.trim_matches(|c: char| !c.is_ascii_alphanumeric());
            if id(core) { w.replacen(core, &pretty(core), 1) } else { w.to_string() }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn spawn_window(commands: &mut Commands, st: &WinState, win: Win, screen: (f32, f32), body: impl FnOnce(&mut ChildBuilder)) {
    let r = layout::rect(win, screen.0, screen.1);
    let scroll = st.scroll.get(&win).copied().unwrap_or(0.0);
    let (x, y) = layout::place(r, st.offsets.get(&win).copied().unwrap_or_default(), screen.0, screen.1);
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(x),
                top: Val::Px(y),
                width: Val::Px(r.w),
                max_height: Val::Px(r.h),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(10.0)),
                row_gap: Val::Px(5.0),
                border: UiRect::all(Val::Px(1.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor(BORDER),
            Interaction::default(),
            FocusPolicy::Block,
            Blocks,
            WinRoot(win),
            // Which window the wheel is over, even while a button inside it
            // holds the hover (`scroll_windows`, click-to-raise).
            RelativeCursorPosition::default(),
            GlobalZIndex(st.z_of(win)),
        ))
        .with_children(|p| {
            // Title row: the drag handle (UI-11).
            p.spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    column_gap: Val::Px(8.0),
                    ..default()
                },
                Interaction::default(),
                DragHandle(win),
            ))
            .with_children(|r| {
                text(r, win.title(), 17.0, GOLD);
                button(r, "X", Action::Close(win), TEXT_DIM);
            });
            // The body scrolls; the title row stays put (UI-03). It may
            // shrink below its content (min height 0) to fit the window.
            p.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.0),
                    min_height: Val::Px(0.0),
                    flex_shrink: 1.0,
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                ScrollPosition { offset_x: 0.0, offset_y: scroll },
                WinBody(win),
            ))
            .with_children(body);
        });
}

/// Everything a window body may read.
pub struct Ctx<'a> {
    pub sheet: &'a CharacterSheet,
    pub act: Act,
    pub st: &'a WinState,
    pub map_bg: Option<Handle<Image>>,
    /// Names in the player's party.
    pub party: &'a [String],
    /// A keeper of this world: other players' cards offer more.
    pub keeper: bool,
    pub opts: &'a crate::options::Options,
}

// ─── Systems ─────────────────────────────────────────────────────────────────

fn keys_free(session: &Session, menu_open: &crate::menu::MenuOpen) -> bool {
    !session.chat_active && session.builder.is_none() && session.dev_input.is_none() && !menu_open.0
}

/// Window hotkeys. Escape closes the top window (and tells the game menu to
/// stay shut this frame); F uses the board or flight master you stand at.
pub(crate) fn hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    session: Res<Session>,
    menu_open: Res<crate::menu::MenuOpen>,
    mut st: ResMut<WinState>,
    tx: Res<NetTx>,
) {
    if st.esc_consumed {
        st.esc_consumed = false;
    }
    if !keys_free(&session, &menu_open) || session.sheet.is_none() {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) && st.close_top() {
        st.esc_consumed = true;
        return;
    }
    for w in Win::ALL {
        if w.key().is_some_and(|k| keys.just_pressed(k)) && st.toggle(w) {
            for m in w.on_open() {
                tx.send(m);
            }
        }
    }
    if keys.just_pressed(KeyCode::KeyF) {
        if let Some(msg) = st.me.and_then(|(x, y, _)| markers::place_action(session.act, x, y)) {
            tx.send(msg.1);
        }
    }
    if keys.just_pressed(KeyCode::KeyZ) {
        if let Some(id) = session.target_id {
            tx.send(ClientMsg::Mark { id, mark: crate::marks::next_mark(&st.marks, id) });
        }
    }
}

/// Cheap digest of everything the windows read from the sheet.
fn fingerprint(s: &CharacterSheet) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.inventory.hash(&mut h);
    s.equipment.hash(&mut h);
    s.durability.hash(&mut h);
    s.quests.hash(&mut h);
    s.quests_done.len().hash(&mut h);
    s.discovered.len().hash(&mut h);
    s.reputation.hash(&mut h);
    // Talent ranks: the spellbook's + rows (UI-07).
    s.talents.hash(&mut h);
    s.professions.hash(&mut h);
    (s.gold, s.level, s.xp, s.rested_xp, s.pvp, s.talent_points, s.max_health, s.max_mana).hash(&mut h);
    s.class.map(|c| c.as_str()).hash(&mut h);
    s.faction.hash(&mut h);
    s.guild.hash(&mut h);
    s.bank.hash(&mut h);
    s.sold.hash(&mut h);
    s.stable.hash(&mut h);
    (s.bank_gold, s.deeds.len()).hash(&mut h);
    s.title.hash(&mut h);
    s.tally.hash(&mut h);
    h.finish()
}

#[allow(clippy::too_many_arguments)]
fn rebuild(
    mut commands: Commands,
    mut st: ResMut<WinState>,
    session: Res<Session>,
    roots: Query<Entity, With<WinRoot>>,
    windows: Query<&Window>,
    opts: Res<crate::options::Options>,
    mut images: ResMut<Assets<Image>>,
    mut last: Local<(u64, f32, f32, bool)>,
    mut map_bg: Local<Option<(Act, Handle<Image>)>>,
) {
    let screen = crate::shots::screen_size(windows.iter().next());
    let Some(sheet) = session.sheet.as_ref().filter(|_| session.builder.is_none()) else {
        for e in &roots {
            commands.entity(e).despawn_recursive();
        }
        last.3 = false;
        return;
    };
    let fp = if st.open.is_empty() { 0 } else { fingerprint(sheet) ^ (session.act as u64) };
    if !st.dirty && last.3 && *last == (fp, screen.0, screen.1, true) {
        return;
    }
    *last = (fp, screen.0, screen.1, true);
    st.dirty = false;
    for e in &roots {
        commands.entity(e).despawn_recursive();
    }
    if st.is_open(Win::Map) && !crate::dungeon::inside() && map_bg.as_ref().map(|(a, _)| *a) != Some(session.act) {
        *map_bg = Some((session.act, images.add(worldmap::terrain_image(session.act))));
    }
    let ctx = Ctx { sheet, act: session.act, st: &st, map_bg: map_bg.as_ref().filter(|_| !crate::dungeon::inside()).map(|(_, h)| h.clone()), party: &session.party, keeper: session.is_dev, opts: &opts };
    worldmap::fit(screen.1);
    for w in st.open.clone() {
        spawn_window(&mut commands, &st, w, screen, |p| match w {
            Win::Bags => bags::build(p, &ctx),
            Win::Character => charsheet::build(p, &ctx),
            Win::QuestLog => questlog::build(p, &ctx),
            Win::Spellbook => spellbook::build(p, &ctx),
            Win::Map => worldmap::build(p, &ctx),
            Win::Vendor => vendor::build(p, &ctx),
            Win::Loot => loot::build(p, &ctx),
            Win::Board => board::build(p, &ctx),
            Win::Flight => flight::build(p, &ctx),
            Win::Social => social::build(p, &ctx),
            Win::Guild => guild::build(p, &ctx),
            Win::Auction => auction::build(p, &ctx),
            Win::Keybinds => keybinds::build(p, &ctx),
            Win::Crafting => crafting::build(p, &ctx),
            Win::Deeds => deeds::build(p, &ctx),
            Win::Bank => bank::build(p, &ctx),
            Win::Mail => mail::build(p, &ctx),
            Win::Rolls => rolls::build(p, &ctx),
            Win::Options => crate::options::build(p, &ctx),
            Win::Player => player::build(p, &ctx),
            Win::Swap => swap::build(p, &ctx),
            Win::Ready => swap::build_ready(p, &ctx),
        });
    }
}

#[allow(clippy::type_complexity)]
fn clicks(
    left: Query<(&Interaction, &WinAction), Changed<Interaction>>,
    right: Query<(&Interaction, &RightAction)>,
    blockers: Query<&Interaction, With<Blocks>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut st: ResMut<WinState>,
    tx: Res<NetTx>,
) {
    for (i, a) in &left {
        if *i == Interaction::Pressed {
            perform(&a.0, &mut st, &tx);
        }
    }
    if buttons.just_pressed(MouseButton::Right) {
        if let Some((_, a)) = right.iter().find(|(i, _)| **i != Interaction::None) {
            perform(&a.0, &mut st, &tx);
        }
    }
    let busy = blockers.iter().any(|i| *i != Interaction::None);
    if st.pointer_busy != busy {
        st.pointer_busy = busy;
    }
}

/// Pixels a wheel event scrolls a window by.
pub fn wheel_px(unit: MouseScrollUnit, y: f32) -> f32 {
    match unit {
        MouseScrollUnit::Line => y * 40.0,
        MouseScrollUnit::Pixel => y,
    }
}

/// The window the wheel scrolls: the topmost open one under the pointer.
pub fn scroll_target(open: &[Win], under_pointer: &[Win]) -> Option<Win> {
    open.iter().rev().find(|w| under_pointer.contains(w)).copied()
}

/// Click-to-raise and title-row dragging (UI-11). A press anywhere on a
/// window brings it to the front; a press on its title row drags it, kept
/// on screen. Positions survive rebuilds (`WinState::offsets`).
#[allow(clippy::type_complexity)]
fn drag_windows(
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    mut st: ResMut<WinState>,
    handles: Query<(&Interaction, &DragHandle)>,
    under: Query<(&WinRoot, &RelativeCursorPosition)>,
    mut roots: Query<(&WinRoot, &mut Node, &mut GlobalZIndex)>,
) {
    let screen = crate::shots::screen_size(windows.iter().next());
    let cursor = windows.iter().next().and_then(|w| w.cursor_position()).map(|c| c / crate::options::ui());
    if buttons.just_pressed(MouseButton::Left) {
        let hit: Vec<Win> = under.iter().filter(|(_, rc)| rc.mouse_over()).map(|(r, _)| r.0).collect();
        if let Some(top) = scroll_target(&st.open, &hit) {
            st.raise(top);
        }
        if let (Some(c), Some((_, h))) = (cursor, handles.iter().find(|(i, _)| **i == Interaction::Pressed)) {
            let from = st.offsets.get(&h.0).copied().unwrap_or_default();
            st.drag = Some(WinDrag { win: h.0, start: c, from });
        }
    }
    if let Some(d) = st.drag {
        if !buttons.pressed(MouseButton::Left) {
            st.drag = None;
        } else if let Some(c) = cursor {
            let r = layout::rect(d.win, screen.0, screen.1);
            let want = (d.from.0 + c.x - d.start.x, d.from.1 + c.y - d.start.y);
            let (x, y) = layout::place(r, want, screen.0, screen.1);
            let off = (x - r.x, y - r.y);
            if st.offsets.get(&d.win) != Some(&off) {
                st.offsets.insert(d.win, off);
                for (root, mut node, _) in &mut roots {
                    if root.0 == d.win {
                        node.left = Val::Px(x);
                        node.top = Val::Px(y);
                    }
                }
            }
        }
    }
    for (root, _, mut z) in &mut roots {
        let want = st.z_of(root.0);
        if z.0 != want {
            z.0 = want;
        }
    }
}

/// Mouse wheel over a window scrolls its body (the camera ignores it, see
/// `orbit_camera`). Offsets survive the window's rebuilds.
fn scroll_windows(
    mut wheel: EventReader<MouseWheel>,
    mut st: ResMut<WinState>,
    roots: Query<(&WinRoot, &RelativeCursorPosition)>,
    mut bodies: Query<(&WinBody, &mut ScrollPosition)>,
) {
    // Keep the offsets the layout clamped (a list got shorter, say). Only
    // changed ones: a body about to be rebuilt still holds the old offset
    // and must not overwrite a new one (`ui scroll`, a rebuild).
    for (b, sp) in &mut bodies {
        if sp.is_changed() && st.scroll.get(&b.0).copied().unwrap_or(0.0) != sp.offset_y {
            st.scroll.insert(b.0, sp.offset_y);
        }
    }
    let dy: f32 = wheel.read().map(|w| wheel_px(w.unit, w.y)).sum();
    if dy == 0.0 {
        return;
    }
    let under: Vec<Win> = roots.iter().filter(|(_, rc)| rc.mouse_over()).map(|(r, _)| r.0).collect();
    let Some(target) = scroll_target(&st.open, &under) else { return };
    for (b, mut sp) in &mut bodies {
        if b.0 == target {
            // Wheel up (positive) moves towards the top of the list.
            sp.offset_y = (sp.offset_y - dy).max(0.0);
            st.scroll.insert(target, sp.offset_y);
        }
    }
}

#[allow(clippy::type_complexity)]
fn hover(mut q: Query<(&Interaction, &mut BackgroundColor), (Changed<Interaction>, With<Hoverable>)>) {
    for (i, mut bg) in &mut q {
        bg.0 = if *i == Interaction::None { BTN } else { BTN_HOVER };
    }
}

fn spawn_tooltip(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                max_width: Val::Px(280.0),
                padding: UiRect::all(Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.03, 0.05, 0.97)),
            BorderColor(BORDER),
            GlobalZIndex(100),
            Visibility::Hidden,
            TipRoot,
        ))
        .with_children(|p| {
            p.spawn((Text::new(""), TextFont { font_size: 12.0, ..default() }, TextColor(TEXT), TipText));
        });
}

/// A tooltip line starting with this is drawn in the warning colour
/// (an unmet requirement); the marker itself is not shown.
pub const WARN: char = '\u{7}';

/// Tooltip text split into (line, is a warning), markers stripped.
pub fn tip_lines(tip: &str) -> Vec<(String, bool)> {
    tip.split('\n')
        .map(|l| match l.strip_prefix(WARN) {
            Some(rest) => (rest.to_string(), true),
            None => (l.to_string(), false),
        })
        .collect()
}

fn tooltip(
    mut commands: Commands,
    tips: Query<(&Interaction, &Tip)>,
    windows: Query<&Window>,
    mut root: Query<(&mut Node, &mut Visibility), With<TipRoot>>,
    label: Query<Entity, With<TipText>>,
    mut shown: Local<String>,
) {
    let Ok((mut node, mut vis)) = root.get_single_mut() else { return };
    let cursor = windows.iter().next().and_then(|w| w.cursor_position().map(|c| (c / crate::options::ui(), w.width() / crate::options::ui(), w.height() / crate::options::ui())));
    let hovered = tips.iter().find(|(i, _)| **i != Interaction::None);
    match (hovered, cursor) {
        (Some((_, tip)), Some((c, w, h))) => {
            let (x, y) = layout::tip_pos(c.x, c.y, w, h);
            node.left = Val::Px(x);
            node.top = Val::Px(y);
            // One span per line, so a line can be red (B2-9).
            if *shown != tip.0 {
                shown.clone_from(&tip.0);
                if let Ok(l) = label.get_single() {
                    commands.entity(l).despawn_descendants().with_children(|p| {
                        let lines = tip_lines(&tip.0);
                        let last = lines.len().saturating_sub(1);
                        for (i, (line, warn)) in lines.into_iter().enumerate() {
                            let text = if i < last { format!("{line}\n") } else { line };
                            p.spawn((
                                TextSpan::new(text),
                                TextFont { font_size: 12.0, ..default() },
                                TextColor(if warn { BAD } else { TEXT }),
                            ));
                        }
                    });
                }
            }
            *vis = Visibility::Inherited;
        }
        _ => {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
        }
    }
}

pub struct WinPlugin;

impl Plugin for WinPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WinState>()
            .init_resource::<crate::itemicon::ItemPictures>()
            .add_systems(
                Startup,
                (
                    spawn_tooltip,
                    minimap::spawn,
                    buffs::spawn,
                    zonebanner::spawn,
                    announce::spawn,
                    bgboard::spawn,
                    markers::spawn,
                    chattabs::spawn,
                ),
            )
            .add_systems(Update, hotkeys.before(crate::menu::menu_toggle))
            .add_systems(Update, (clicks, rebuild, crate::itemicon::attach, hover, tooltip).chain().after(hotkeys))
            // (buffs::update also fills the target frame's aura row.)
            .add_systems(Update, (scroll_windows, chattabs::scroll_chat, drag_windows.after(clicks)))
            .add_systems(
                Update,
                (
                    minimap::update,
                    worldmap::update_player,
                    buffs::update,
                    rested::update,
                    death::update,
                    zonebanner::update,
                    bgboard::update,
                    markers::update,
                    chattabs::update,
                    loot::auto_close,
                    rolls::tick,
                    swap::tick,
                    announce::update,
                ),
            )
            .init_resource::<crate::marks::MarkArt>()
            .add_systems(Update, (crate::marks::attach.after(rebuild), crate::marks::float));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_closes_the_top_window_first() {
        let mut st = WinState::default();
        assert!(!st.close_top(), "nothing open: Escape falls through to the menu");
        st.open(Win::Bags);
        st.open(Win::Map);
        st.open(Win::Bags); // raising must not duplicate
        assert_eq!(st.open, vec![Win::Map, Win::Bags]);
        assert!(st.close_top());
        assert_eq!(st.open, vec![Win::Map]);
        assert!(st.close_top());
        assert!(!st.close_top());
    }

    #[test]
    fn toggle_and_names_round_trip() {
        let mut st = WinState::default();
        for w in Win::ALL {
            assert_eq!(Win::from_name(w.name()), Some(w));
            assert!(st.toggle(w));
            assert!(!st.toggle(w));
        }
        assert!(st.open.is_empty());
        assert_eq!(Win::from_name("nonsense"), None);
    }

    #[test]
    fn autocmd_opens_closes_and_asks_the_server() {
        let mut st = WinState::default();
        let a = Act::Eden;
        assert!(st.autocmd("bags", a).is_empty());
        assert!(st.is_open(Win::Bags));
        assert_eq!(st.autocmd("only social:who", a).len(), 3);
        assert_eq!(st.open, vec![Win::Social]);
        assert_eq!(st.social_tab, SocialTab::Who);
        assert!(matches!(st.autocmd("board", a)[..], [ClientMsg::QuestBoard]));
        st.autocmd("chat:trade", a);
        assert_eq!(st.chat_tab, chattabs::ChatTab::Trade);
        st.autocmd("menu", a);
        assert!(st.want_menu);
        st.autocmd("scroll 120", a);
        assert_eq!(st.scroll.get(&Win::Board), Some(&120.0), "scrolls the top window");
        st.autocmd("chatscroll 9", a);
        assert_eq!(st.chat_scroll, 9);
        st.autocmd("close", a);
        assert!(st.open.is_empty());
        // Stand-ins for E, F and the first Accept button.
        assert!(matches!(st.autocmd("talk", a)[..], [ClientMsg::Talk]));
        assert!(st.autocmd("interact", a).is_empty(), "no position yet");
        st.me = Some((0.0, 0.0, 0.0));
        assert!(matches!(st.autocmd("interact", a)[..], [ClientMsg::FlightList]), "the inn has a flight master");
        assert!(st.autocmd("accept", a).is_empty(), "no board read");
    }

    #[test]
    fn notices_feed_loot_and_vendor() {
        let mut st = WinState::default();
        st.on_notice("You collected wolf_pelt.");
        assert_eq!(st.loot.back().map(String::as_str), Some("wolf_pelt"));
        assert!(st.loot_fresh);
        st.on_notice("Innkeeper: I stock bread 2g.");
        assert!(st.is_open(Win::Vendor));
        for i in 0..40 {
            st.on_notice(&format!("You collected thing_{i}."));
        }
        assert_eq!(st.loot.len(), loot::KEEP);
    }

    /// UI-11: raising reorders without a rebuild, and the draw order
    /// follows the stack (Escape then closes the raised window first).
    #[test]
    fn raise_brings_a_window_to_the_front() {
        let mut st = WinState::default();
        st.open(Win::Bags);
        st.open(Win::Map);
        st.dirty = false;
        assert!(st.z_of(Win::Map) > st.z_of(Win::Bags));
        assert!(st.raise(Win::Bags));
        assert!(!st.dirty, "no rebuild for a raise");
        assert_eq!(st.open, vec![Win::Map, Win::Bags]);
        assert!(st.z_of(Win::Bags) > st.z_of(Win::Map));
        assert!(!st.raise(Win::Bags), "already on top");
        assert!(!st.raise(Win::Social), "not open");
        assert!(st.close_top());
        assert_eq!(st.open, vec![Win::Map]);
        assert!(st.z_of(Win::Map) < 50, "under the game menu");
    }

    /// UI-03: the wheel scrolls the topmost window under the pointer.
    #[test]
    fn wheel_goes_to_the_top_window_under_the_pointer() {
        let open = [Win::Bags, Win::Social, Win::Map];
        assert_eq!(scroll_target(&open, &[Win::Bags, Win::Social]), Some(Win::Social));
        assert_eq!(scroll_target(&open, &[Win::Bags]), Some(Win::Bags));
        assert_eq!(scroll_target(&open, &[]), None);
        assert_eq!(scroll_target(&[], &[Win::Bags]), None, "a closing window does not scroll");
        assert_eq!(wheel_px(MouseScrollUnit::Line, 1.0), 40.0);
        assert_eq!(wheel_px(MouseScrollUnit::Pixel, -12.0), -12.0);
    }

    /// Every system added for the UI batch builds its parameters without a
    /// conflict (Bevy only reports B0001 when the app first runs).
    #[test]
    fn ui_systems_have_no_conflicting_queries() {
        fn check<M>(sys: impl IntoSystem<(), (), M>) {
            let mut world = World::new();
            let mut s = IntoSystem::into_system(sys);
            s.initialize(&mut world);
        }
        check(scroll_windows);
        check(drag_windows);
        check(crate::menu::menu_scroll);
        check(crate::menu::menu_buttons);
        check(crate::targeting::tab_key);
        check(crate::fct::spawn_labels);
        check(crate::fct::update_labels);
        check(crate::targeting::sync_target);
        check(crate::partyframes::update);
        check(crate::win::buffs::update);
        check(chattabs::scroll_chat);
        check(clicks);
        check(rebuild);
        check(crate::itemicon::attach);
        check(announce::update);
        check(rolls::tick);
        check(swap::tick);
        check(crate::marks::attach);
        check(crate::marks::float);
        check(crate::ui::bar_clicks);
        check(crate::ui::update_bar_state);
        check(crate::ui::fit_hud);
        check(crate::ui::update_ui_frames);
        check(crate::ui::update_ui_panels);
        check(crate::ui::update_target_frame);
    }

    /// B2-3: aura lists replace, count down from arrival, and leave with
    /// their entity.
    #[test]
    fn auras_are_kept_per_entity_and_pruned() {
        use antediluvia_protocol::AuraInfo;
        let mut st = WinState::default();
        let info = |kind: &str, secs: f32| AuraInfo { kind: kind.into(), ability: "barkskin".into(), secs, mine: true };
        st.set_auras(7, vec![info("guard", 12.0)], 100.0);
        st.set_auras(9, vec![info("dot", 4.0), info("slow", 2.0)], 100.0);
        assert_eq!(st.auras_of(Some(7))[0].until, 112.0);
        assert_eq!(st.auras_of(Some(9)).len(), 2);
        assert!(st.auras_of(None).is_empty() && st.auras_of(Some(3)).is_empty());
        st.set_auras(9, vec![], 101.0);
        assert!(st.auras_of(Some(9)).is_empty(), "an empty list clears");
        st.set_auras(9, vec![info("dot", 4.0)], 101.0);
        // Entity 9 leaves the snapshot; 7 (me) stays even if absent.
        st.radar(&[], Some(7));
        assert!(st.auras_of(Some(9)).is_empty());
        assert_eq!(st.auras_of(Some(7)).len(), 1);
    }

    #[test]
    fn warning_lines_are_marked_and_stripped() {
        let tip = format!("Bronze Sword\n{WARN}Requires level 9\nid: x");
        assert_eq!(
            tip_lines(&tip),
            vec![("Bronze Sword".to_string(), false), ("Requires level 9".to_string(), true), ("id: x".to_string(), false)]
        );
    }

    #[test]
    fn pretty_names() {
        assert_eq!(pretty("bronze_sword"), "Bronze Sword");
        assert_eq!(pretty("mount:dire_wolf"), "Mount: Dire Wolf");
        assert_eq!(pretty("gardeners_helm"), "Gardener's Helm");
        assert_eq!(pretty("amulet_of_abels_flock"), "Amulet of Abel's Flock");
        assert_eq!(pretty("the_ark"), "The Ark");
        assert_eq!(plain_words("You equip the gardeners_helm."), "You equip the Gardener's Helm.");
        assert_eq!(plain_words("5 gold left"), "5 gold left");
    }
}
