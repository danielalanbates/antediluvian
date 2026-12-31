// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Doing things together: two-sided trades, marks over targets, ready
//! checks, and reports to the keepers. Second thoughts at the inn (buying
//! back, unlearning talents) come through here too.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, MutexGuard, OnceLock};

use antediluvia_protocol::{ClientMsg, EntityId, Offer, ServerMsg, Swap};
use antediluvia_sim::social;
use antediluvia_sim::together::{can_offer, SWAP_SLOTS};
use antediluvia_sim::world::{World, TICK_HZ};

use crate::db::Db;
use crate::{conn_entity, notice, save_now, send_stats, track, Conn};

/// How long an ask to trade stands.
const ASK_SECS: u64 = 60;
/// How long people have to answer a ready check.
const READY_SECS: u32 = 30;
/// Reports one player can send in an hour.
const REPORTS_AN_HOUR: usize = 5;
/// Marks there are.
const MARKS: u8 = 8;
/// Group key of somebody who is in no group: their marks are their own.
const ALONE: u64 = 1 << 62;

struct Deal {
    who: [u64; 2],
    offer: [Offer; 2],
    rev: u32,
}

struct Check {
    by: String,
    until: u64,
    /// `None` until they answer.
    answers: BTreeMap<u64, Option<bool>>,
}

#[derive(Default)]
struct State {
    now: u64,
    /// asker -> (asked, when).
    asks: HashMap<u64, (u64, u64)>,
    deals: Vec<Deal>,
    marks: HashMap<u64, BTreeMap<u8, EntityId>>,
    /// Marks each connection was last told of.
    told: HashMap<u64, Vec<(EntityId, u8)>>,
    checks: HashMap<u64, Check>,
    /// reporter's name -> (whom, when).
    reports: HashMap<String, Vec<(String, u64)>>,
}

fn state() -> MutexGuard<'static, State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(State::default())).lock().unwrap_or_else(|e| e.into_inner())
}

fn name_of(conns: &HashMap<u64, Conn>, id: u64) -> String {
    conns.get(&id).and_then(|c| c.name.clone()).unwrap_or_default()
}

fn tell(conns: &HashMap<u64, Conn>, id: u64, msg: ServerMsg) {
    if let Some(c) = conns.get(&id) {
        c.send(msg);
    }
}

/// The raid, else the party, else the player alone: (key, members).
fn group(conns: &HashMap<u64, Conn>, id: u64) -> (u64, Vec<u64>) {
    if let Some(g) = track::raid_group(id) {
        return g;
    }
    match conns.get(&id).and_then(|c| c.party) {
        Some(p) => (p, conns.iter().filter(|(_, c)| c.logged_in && c.party == Some(p)).map(|(i, _)| *i).collect()),
        None => (ALONE | id, vec![id]),
    }
}

impl Deal {
    fn side(&self, id: u64) -> Option<usize> {
        self.who.iter().position(|w| *w == id)
    }

    fn show(&self, conns: &HashMap<u64, Conn>) {
        for i in 0..2 {
            let deal = Swap {
                with: name_of(conns, self.who[1 - i]),
                rev: self.rev,
                mine: self.offer[i].clone(),
                theirs: self.offer[1 - i].clone(),
            };
            tell(conns, self.who[i], ServerMsg::Swap { deal });
        }
    }
}

/// Close a deal on both screens and say why.
fn close(conns: &HashMap<u64, Conn>, who: [u64; 2], why: &str) {
    for id in who {
        tell(conns, id, ServerMsg::Swap { deal: Swap::default() });
        notice(conns, id, why.to_string());
    }
}

/// True when the message was one of ours.
pub(crate) fn handle(id: u64, msg: &ClientMsg, world: &mut World, conns: &mut HashMap<u64, Conn>, db: &Db) -> bool {
    let ours = matches!(
        msg,
        ClientMsg::Respec
            | ClientMsg::BuyBack { .. }
            | ClientMsg::SwapAsk { .. }
            | ClientMsg::SwapOffer { .. }
            | ClientMsg::SwapAgree { .. }
            | ClientMsg::SwapEnd
            | ClientMsg::Mark { .. }
            | ClientMsg::ReadyCheck
            | ClientMsg::Ready { .. }
            | ClientMsg::Report { .. }
    );
    let (true, Some((act, ent))) = (ours, conn_entity(conns, id)) else { return ours };
    let me = name_of(conns, id);
    let mut g = state();
    let st = &mut *g;
    match msg {
        ClientMsg::Respec | ClientMsg::BuyBack { .. } => {
            let done = match msg {
                ClientMsg::BuyBack { item } => world.buy_back(act, ent, item),
                _ => world.respec(act, ent),
            };
            let (Ok(text) | Err(text)) = done;
            notice(conns, id, text);
            send_stats(world, conns, id);
        }
        ClientMsg::SwapAsk { player } => {
            let (_, other) = match world.swap_partner(act, ent, player.trim()) {
                Ok(v) => v,
                Err(t) => {
                    notice(conns, id, t);
                    return true;
                }
            };
            let them = name_of(conns, other);
            if !track::hears(other, &me) {
                notice(conns, id, format!("{them} is not accepting that from you."));
            } else if st.deals.iter().any(|d| d.side(id).is_some()) {
                notice(conns, id, "You are already trading.".into());
            } else if st.deals.iter().any(|d| d.side(other).is_some()) {
                notice(conns, id, format!("{them} is trading with someone else."));
            } else if st.asks.get(&other).is_some_and(|(to, _)| *to == id) {
                st.asks.remove(&other);
                st.asks.remove(&id);
                let deal = Deal { who: [other, id], offer: Default::default(), rev: 1 };
                deal.show(conns);
                st.deals.push(deal);
            } else {
                st.asks.insert(id, (other, st.now));
                notice(conns, id, format!("You ask {them} to trade."));
                notice(conns, other, format!("{me} asks you to trade. /swap {me} to accept."));
                // `rev` 0: an ask, not yet a trade.
                tell(conns, other, ServerMsg::Swap { deal: Swap { with: me, ..Default::default() } });
            }
        }
        ClientMsg::SwapOffer { items, gold } => {
            let Some(d) = st.deals.iter_mut().find(|d| d.side(id).is_some()) else {
                notice(conns, id, "You are not trading.".into());
                return true;
            };
            let side = d.side(id).unwrap_or(0);
            let fits = items.len() <= SWAP_SLOTS && world.sheet_of(act, ent).is_some_and(|s| can_offer(s, items, *gold));
            if fits {
                d.rev += 1;
                d.offer[side].items.clone_from(items);
                d.offer[side].gold = *gold;
                for o in &mut d.offer {
                    o.agreed = false;
                }
            } else {
                notice(conns, id, "You cannot offer that.".into());
            }
            d.show(conns);
        }
        ClientMsg::SwapAgree { rev } => {
            let Some(at) = st.deals.iter().position(|d| d.side(id).is_some()) else {
                notice(conns, id, "You are not trading.".into());
                return true;
            };
            let d = &mut st.deals[at];
            let side = d.side(id).unwrap_or(0);
            // An agreement to an offer that has just changed counts for nothing.
            if d.rev == *rev {
                d.offer[side].agreed = true;
            }
            if !d.offer.iter().all(|o| o.agreed) {
                d.show(conns);
                return true;
            }
            let near = world.swap_partner(act, ent, &name_of(conns, d.who[1 - side]));
            let done = near.and_then(|(e, _)| world.swap(act, (ent, &d.offer[side]), (e, &d.offer[1 - side])));
            match done {
                Ok(()) => {
                    let who = d.who;
                    st.deals.remove(at);
                    close(conns, who, "The trade is done.");
                    // Both sides at once, so a crash cannot duplicate or lose it.
                    for w in who {
                        save_now(world, conns, db, w);
                        send_stats(world, conns, w);
                    }
                }
                Err(t) => {
                    d.rev += 1;
                    for o in &mut d.offer {
                        o.agreed = false;
                    }
                    for w in d.who {
                        notice(conns, w, t.clone());
                    }
                    d.show(conns);
                }
            }
        }
        ClientMsg::SwapEnd => {
            if let Some(at) = st.deals.iter().position(|d| d.side(id).is_some()) {
                let d = st.deals.remove(at);
                close(conns, d.who, "The trade is called off.");
            }
            let asked: Vec<u64> = st.asks.iter().filter(|(_, (to, _))| *to == id).map(|(a, _)| *a).collect();
            for a in asked {
                st.asks.remove(&a);
                notice(conns, a, format!("{me} does not want to trade."));
            }
            st.asks.remove(&id);
        }
        ClientMsg::Mark { id: target, mark } => {
            if *mark > MARKS || (*mark > 0 && !world.is_alive(*target)) {
                notice(conns, id, "You cannot mark that.".into());
                return true;
            }
            let (key, members) = group(conns, id);
            let marks = st.marks.entry(key).or_default();
            marks.retain(|_, e| e != target);
            if *mark > 0 {
                marks.insert(*mark, *target);
            }
            for m in members {
                st.tell_marks(conns, m, key);
            }
        }
        ClientMsg::ReadyCheck => {
            let (key, members) = group(conns, id);
            if members.len() < 2 {
                notice(conns, id, "You are not in a group.".into());
            } else if st.checks.contains_key(&key) {
                notice(conns, id, "A ready check is already under way.".into());
            } else {
                let answers = members.iter().map(|m| (*m, (*m == id).then_some(true))).collect();
                st.checks.insert(key, Check { by: me.clone(), until: st.now + READY_SECS as u64 * TICK_HZ, answers });
                for m in members {
                    notice(conns, m, format!("{me} asks whether everyone is ready."));
                    if m != id {
                        tell(conns, m, ServerMsg::ReadyCheck { by: me.clone(), secs: READY_SECS });
                    }
                }
            }
        }
        ClientMsg::Ready { yes } => {
            let (key, members) = group(conns, id);
            let Some(c) = st.checks.get_mut(&key) else {
                notice(conns, id, "Nobody is asking.".into());
                return true;
            };
            if let Some(a) = c.answers.get_mut(&id) {
                if a.replace(*yes) != Some(*yes) && !yes {
                    for m in &members {
                        notice(conns, *m, format!("{me} is not ready."));
                    }
                }
            }
            if c.answers.values().all(|a| a.is_some()) {
                st.settle(conns, key);
            }
        }
        ClientMsg::Report { player, why } => {
            let text = st.report(&me, player, why, act.as_str(), world.player_pos(act, ent), db);
            notice(conns, id, text);
        }
        _ => {}
    }
    true
}

impl State {
    /// Send `id` the marks of its group, if they changed.
    fn tell_marks(&mut self, conns: &HashMap<u64, Conn>, id: u64, key: u64) {
        let marks: Vec<(EntityId, u8)> = self.marks.get(&key).into_iter().flatten().map(|(m, e)| (*e, *m)).collect();
        if self.told.get(&id).map_or(!marks.is_empty(), |t| *t != marks) {
            tell(conns, id, ServerMsg::Marks { marks: marks.clone() });
            self.told.insert(id, marks);
        }
    }

    /// End a ready check and say how it went.
    fn settle(&mut self, conns: &HashMap<u64, Conn>, key: u64) {
        let Some(c) = self.checks.remove(&key) else { return };
        let list = |want: Option<bool>| {
            let mut v: Vec<String> =
                c.answers.iter().filter(|(id, a)| **a == want && conns.contains_key(id)).map(|(id, _)| name_of(conns, *id)).collect();
            v.sort();
            v.join(", ")
        };
        let (no, silent) = (list(Some(false)), list(None));
        // Whoever dropped out without a word is not ready either.
        let gone = c.answers.iter().any(|(id, a)| a.is_none() && !conns.contains_key(id));
        let text = match (no.is_empty(), silent.is_empty()) {
            (true, true) if gone => "Someone left before answering.".to_string(),
            (true, true) => "Everyone is ready.".to_string(),
            (false, true) => format!("Not ready: {no}."),
            (true, false) => format!("No answer from {silent}."),
            (false, false) => format!("Not ready: {no}. No answer from {silent}."),
        };
        for id in c.answers.keys() {
            notice(conns, *id, text.clone());
            tell(conns, *id, ServerMsg::ReadyCheck { by: c.by.clone(), secs: 0 });
        }
    }

    fn report(&mut self, me: &str, player: &str, why: &str, act: &str, pos: Option<glam::Vec2>, db: &Db) -> String {
        let player: String = player.trim().chars().take(32).collect();
        let Some(why) = social::clean_chat(why) else { return "Say what happened: /report NAME what happened".into() };
        if player.eq_ignore_ascii_case(me) {
            return "That is you.".into();
        }
        if !matches!(db.character_exists(&player), Ok(true)) {
            return "No character by that name.".into();
        }
        let now = self.now;
        let mine = self.reports.entry(me.to_lowercase()).or_default();
        mine.retain(|(_, at)| now < at + 3600 * TICK_HZ);
        if mine.iter().any(|(p, _)| p.eq_ignore_ascii_case(&player)) {
            return format!("Your report about {player} is already in.");
        }
        if mine.len() >= REPORTS_AN_HOUR {
            return "You have sent several reports. Try again later.".into();
        }
        let at = pos.map(|p| format!("{act} {:.0},{:.0}", p.x, p.y)).unwrap_or_else(|| act.to_string());
        if let Err(e) = db.report_add(me, &player, &why, &at) {
            tracing::error!("report: {e}");
            return "Server error.".into();
        }
        mine.push((player.clone(), now));
        format!("Your report about {player} is in. /ignore {player} hides them until it is looked at.")
    }
}

/// Every sim tick: once a second, close what has fallen apart.
pub(crate) fn tick(ticks: u64, world: &World, conns: &HashMap<u64, Conn>) {
    if ticks % TICK_HZ != 0 {
        return;
    }
    let mut g = state();
    let st = &mut *g;
    st.now = ticks;
    st.asks.retain(|a, (to, at)| conns.contains_key(a) && conns.contains_key(to) && ticks < *at + ASK_SECS * TICK_HZ);
    let (keep, broken): (Vec<Deal>, Vec<Deal>) = std::mem::take(&mut st.deals).into_iter().partition(|d| {
        let near = conn_entity(conns, d.who[0]).and_then(|(act, e)| world.swap_partner(act, e, &name_of(conns, d.who[1])).ok());
        near.is_some() && d.who.iter().all(|w| conn_entity(conns, *w).is_some_and(|(_, e)| world.is_alive(e)))
    });
    st.deals = keep;
    for d in broken {
        close(conns, d.who, "The trade is called off.");
    }
    for marks in st.marks.values_mut() {
        marks.retain(|_, e| world.is_alive(*e));
    }
    st.marks.retain(|_, m| !m.is_empty());
    st.told.retain(|id, _| conns.contains_key(id));
    // People who joined, left, or whose marked foe fell.
    if !(st.marks.is_empty() && st.told.values().all(|t| t.is_empty())) {
        for (id, c) in conns.iter().filter(|(_, c)| c.logged_in) {
            let key = track::raid_group(*id).map(|g| g.0).or(c.party).unwrap_or(ALONE | *id);
            st.tell_marks(conns, *id, key);
        }
    }
    let over: Vec<u64> = st
        .checks
        .iter()
        .filter(|(_, c)| ticks >= c.until || c.answers.iter().all(|(id, a)| a.is_some() || !conns.contains_key(id)))
        .map(|(k, _)| *k)
        .collect();
    for k in over {
        st.settle(conns, k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::tests::{serial, Rig};
    use antediluvia_protocol::Act;
    use glam::Vec2;

    fn rig() -> Rig {
        *state() = State::default();
        let mut r = Rig::new();
        r.login(1, "Adah", Act::Eden, Vec2::ZERO);
        r.login(2, "Jubal", Act::Eden, Vec2::new(30.0, 0.0));
        r.login(3, "Lamech", Act::Eden, Vec2::new(60.0, 0.0));
        r.tick();
        r
    }

    fn say(r: &mut Rig, id: u64, m: ClientMsg) {
        assert!(handle(id, &m, &mut r.world, &mut r.conns, &r.db));
    }

    fn deal(r: &mut Rig, id: u64) -> Option<Swap> {
        r.drain(id).into_iter().rev().find_map(|m| if let ServerMsg::Swap { deal } = m { Some(deal) } else { None })
    }

    #[test]
    fn a_trade_takes_two_agreements_to_the_same_offers() {
        let _g = serial();
        let mut r = rig();
        let (a, b) = (r.conns[&1].entity.unwrap(), r.conns[&2].entity.unwrap());
        r.world.give_item(Act::Eden, a, "bread".into());
        r.world.add_gold(Act::Eden, b, 40);
        let gold = (r.sheet(1).gold, r.sheet(2).gold);
        say(&mut r, 1, ClientMsg::SwapAsk { player: "jubal".into() });
        assert_eq!(deal(&mut r, 2).unwrap(), Swap { with: "Adah".into(), ..Default::default() }, "asked, not open yet");
        say(&mut r, 2, ClientMsg::SwapAsk { player: "Adah".into() });
        assert_eq!(deal(&mut r, 1).unwrap().rev, 1);
        // A third person cannot cut in.
        say(&mut r, 3, ClientMsg::SwapAsk { player: "Adah".into() });
        assert!(r.notices(3)[0].contains("someone else"));
        say(&mut r, 1, ClientMsg::SwapOffer { items: vec!["bread".into()], gold: 0 });
        say(&mut r, 2, ClientMsg::SwapOffer { items: vec![], gold: 10 });
        let seen = deal(&mut r, 1).unwrap();
        assert_eq!((seen.theirs.gold, seen.rev), (10, 3));
        say(&mut r, 1, ClientMsg::SwapAgree { rev: 3 });
        // Jubal lowers the price at the last moment: Adah's agreement is void.
        say(&mut r, 2, ClientMsg::SwapOffer { items: vec![], gold: 1 });
        say(&mut r, 2, ClientMsg::SwapAgree { rev: 4 });
        say(&mut r, 1, ClientMsg::SwapAgree { rev: 3 });
        assert_eq!(r.sheet(1).gold, gold.0, "an agreement to the old offer does nothing");
        say(&mut r, 2, ClientMsg::SwapOffer { items: vec![], gold: 10 });
        say(&mut r, 2, ClientMsg::SwapAgree { rev: 5 });
        say(&mut r, 1, ClientMsg::SwapAgree { rev: 5 });
        assert_eq!((r.sheet(1).gold, r.sheet(2).gold), (gold.0 + 10, gold.1 - 10));
        assert!(r.sheet(2).inventory.contains(&"bread".to_string()));
        assert_eq!(deal(&mut r, 2).unwrap(), Swap::default(), "the window closes");
    }

    #[test]
    fn a_trade_ends_when_someone_walks_off_or_leaves() {
        let _g = serial();
        let mut r = rig();
        for (x, y) in [(1, "Jubal"), (2, "Adah")] {
            say(&mut r, x, ClientMsg::SwapAsk { player: y.into() });
        }
        say(&mut r, 1, ClientMsg::SwapOffer { items: vec!["a crown".into()], gold: 0 });
        assert!(r.notices(1).iter().any(|n| n.contains("cannot offer")));
        tick(TICK_HZ, &r.world, &r.conns);
        assert_eq!(state().deals.len(), 1);
        r.logout(2);
        tick(2 * TICK_HZ, &r.world, &r.conns);
        assert!(state().deals.is_empty());
        assert_eq!(deal(&mut r, 1).unwrap(), Swap::default());
    }

    #[test]
    fn marks_reach_the_group_and_nobody_else() {
        let _g = serial();
        let mut r = rig();
        for id in [1, 2] {
            r.conns.get_mut(&id).unwrap().party = Some(1);
        }
        let foe = r.conns[&3].entity.unwrap();
        let marks = |r: &mut Rig, id| r.drain(id).into_iter().find_map(|m| if let ServerMsg::Marks { marks } = m { Some(marks) } else { None });
        for id in 1..=3 {
            r.drain(id);
        }
        say(&mut r, 1, ClientMsg::Mark { id: foe, mark: 8 });
        assert_eq!(marks(&mut r, 2), Some(vec![(foe, 8)]));
        assert_eq!(marks(&mut r, 3), None);
        r.drain(1);
        // A new mark on the same foe replaces the old one.
        say(&mut r, 2, ClientMsg::Mark { id: foe, mark: 1 });
        assert_eq!(marks(&mut r, 1), Some(vec![(foe, 1)]));
        say(&mut r, 1, ClientMsg::Mark { id: foe, mark: 9 });
        assert!(r.notices(1)[0].contains("cannot mark"));
        // Leaving the party takes the marks off that screen; so does the foe going.
        r.conns.get_mut(&2).unwrap().party = None;
        tick(TICK_HZ, &r.world, &r.conns);
        r.logout(3);
        tick(2 * TICK_HZ, &r.world, &r.conns);
        assert_eq!(marks(&mut r, 1), Some(vec![]));
    }

    #[test]
    fn a_ready_check_counts_everyone() {
        let _g = serial();
        let mut r = rig();
        say(&mut r, 1, ClientMsg::ReadyCheck);
        assert!(r.notices(1).iter().any(|n| n.contains("not in a group")));
        for id in 1..=3 {
            r.conns.get_mut(&id).unwrap().party = Some(1);
            r.drain(id);
        }
        say(&mut r, 1, ClientMsg::ReadyCheck);
        assert!(r.drain(2).iter().any(|m| matches!(m, ServerMsg::ReadyCheck { secs, .. } if *secs > 0)));
        say(&mut r, 2, ClientMsg::Ready { yes: true });
        say(&mut r, 3, ClientMsg::Ready { yes: false });
        assert!(r.notices(1).contains(&"Not ready: Lamech.".to_string()));
        say(&mut r, 1, ClientMsg::ReadyCheck);
        let at = state().now + (READY_SECS as u64 + 1) * TICK_HZ;
        tick(at - at % TICK_HZ, &r.world, &r.conns);
        assert!(r.notices(1).contains(&"No answer from Jubal, Lamech.".to_string()));
        // Dropping out is not a yes.
        say(&mut r, 1, ClientMsg::ReadyCheck);
        say(&mut r, 2, ClientMsg::Ready { yes: true });
        r.logout(3);
        let at = state().now + (READY_SECS as u64 + 1) * TICK_HZ;
        tick(at - at % TICK_HZ, &r.world, &r.conns);
        assert!(r.notices(1).contains(&"Someone left before answering.".to_string()));
    }

    #[test]
    fn reports_are_kept_once_each() {
        let _g = serial();
        let mut r = rig();
        for (who, n) in [("Jubal", 1), ("jubal", 1), ("Nobody Here", 1), ("Adah", 1), ("Lamech", 2)] {
            say(&mut r, 1, ClientMsg::Report { player: who.into(), why: "spams\nthe chat".into() });
            assert_eq!(r.db.reports(50).unwrap().len(), n, "{who}");
        }
        say(&mut r, 2, ClientMsg::Report { player: "Adah".into(), why: "  ".into() });
        let all = r.db.reports(50).unwrap();
        assert_eq!(all.len(), 2, "a report says what happened");
        assert!(all[1].contains("Adah") && all[1].contains("Jubal") && !all[1].contains('\n'));
    }
}
