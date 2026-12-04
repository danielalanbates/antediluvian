// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Target selection (UI-16), client-side only: the target frame and Tame
//! use it; the server still aims attacks and spells itself.
//!
//! * Sticky: the current target is kept while it lives and stays within
//!   [`STICKY_RANGE`], instead of re-picking the nearest every snapshot.
//! * With no target, the nearest living enemy within [`ENGAGE_RANGE`] is
//!   picked, as before.
//! * Tab cycles through the five nearest enemies.
//! * Clicking an enemy in the world selects it.

use bevy::prelude::*;

use crate::Session;

/// Auto-pick radius (world units) when nothing is targeted.
pub const ENGAGE_RANGE: f32 = 420.0;
/// A target stays selected while it is this close.
pub const STICKY_RANGE: f32 = 600.0;
/// How many of the nearest enemies Tab cycles through.
pub const TAB_COUNT: usize = 5;
/// Screen pixels around an enemy that a click selects it from.
pub const PICK_RADIUS: f32 = 42.0;

/// A living enemy near the player, from the latest snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct Cand {
    pub id: u64,
    pub dist: f32,
    pub label: String,
    pub hp: i32,
    pub max: i32,
}

/// Keep the current target while it is alive and in range; else the
/// nearest enemy within the engage range. `cands` is sorted nearest first
/// and holds only living enemies.
pub fn pick_target(current: Option<u64>, cands: &[Cand]) -> Option<u64> {
    if let Some(c) = current {
        if cands.iter().any(|e| e.id == c && e.dist <= STICKY_RANGE) {
            return Some(c);
        }
    }
    cands.iter().find(|e| e.dist <= ENGAGE_RANGE).map(|e| e.id)
}

/// Tab: the next of the [`TAB_COUNT`] nearest enemies after the current
/// target (wrapping), or the nearest when the target is not among them.
pub fn tab_target(current: Option<u64>, cands: &[Cand]) -> Option<u64> {
    let near: Vec<u64> = cands.iter().filter(|e| e.dist <= STICKY_RANGE).take(TAB_COUNT).map(|e| e.id).collect();
    if near.is_empty() {
        return current;
    }
    match current.and_then(|c| near.iter().position(|id| *id == c)) {
        Some(i) => Some(near[(i + 1) % near.len()]),
        None => Some(near[0]),
    }
}

/// The enemy whose screen position is nearest the cursor, within
/// [`PICK_RADIUS`] pixels.
pub fn pick_on_screen(cursor: Vec2, on_screen: &[(u64, Vec2)]) -> Option<u64> {
    on_screen
        .iter()
        .map(|(id, p)| (*id, p.distance(cursor)))
        .filter(|(_, d)| *d <= PICK_RADIUS)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// Point the session at `id`, filling the frame from the candidate list.
pub fn set_target(session: &mut Session, id: Option<u64>) {
    session.target_id = id;
    session.target = id
        .and_then(|id| session.enemies.iter().find(|e| e.id == id))
        .map(|e| (e.label.clone(), e.hp, e.max));
}

/// What to tell the server (B2-4): `Some(target)` when the selection
/// differs from what it last heard for this character. `last` is
/// (character entity, target) as last sent, `None` before the first send;
/// a fresh login starts from "no target" on the server.
pub fn target_to_send(last: Option<(u64, Option<u64>)>, me: Option<u64>, target: Option<u64>) -> Option<Option<u64>> {
    let me = me?;
    let known = match last {
        Some((who, t)) if who == me => t,
        _ => None,
    };
    (known != target).then_some(target)
}

/// Send `ClientMsg::Target` whenever the selection changes: Tab, a click,
/// the sticky re-pick, or a clear when the target died or left.
pub fn sync_target(session: Res<Session>, tx: Res<crate::net::NetTx>, mut last: Local<Option<(u64, Option<u64>)>>) {
    if let Some(target) = target_to_send(*last, session.my_id, session.target_id) {
        tx.send(antediluvia_protocol::ClientMsg::Target { id: target });
        *last = session.my_id.map(|me| (me, target));
    } else if let (Some(me), Some((who, _))) = (session.my_id, *last) {
        if who != me {
            // Relogged with no target selected: the server agrees already.
            *last = Some((me, session.target_id));
        }
    }
}

/// Tab cycles the target (not while typing or in the menu).
pub fn tab_key(keys: Res<ButtonInput<KeyCode>>, mut session: ResMut<Session>, menu_open: Res<crate::menu::MenuOpen>) {
    if !keys.just_pressed(KeyCode::Tab) || session.typing() || menu_open.0 {
        return;
    }
    let next = tab_target(session.target_id, &session.enemies);
    if next != session.target_id {
        set_target(&mut session, next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(id: u64, dist: f32) -> Cand {
        Cand { id, dist, label: format!("e{id}"), hp: 10, max: 10 }
    }

    #[test]
    fn target_sticks_while_alive_and_in_range() {
        let cands = [c(1, 100.0), c(2, 300.0), c(3, 550.0)];
        assert_eq!(pick_target(None, &cands), Some(1), "nearest when nothing is targeted");
        assert_eq!(pick_target(Some(3), &cands), Some(3), "kept at 550 although 1 is nearer");
        // Out of range (or dead: absent from the list) -> nearest again.
        assert_eq!(pick_target(Some(3), &[c(1, 100.0), c(3, 650.0)]), Some(1));
        assert_eq!(pick_target(Some(9), &cands), Some(1));
        assert_eq!(pick_target(Some(1), &[c(5, 500.0)]), None, "nothing within the engage range");
    }

    #[test]
    fn tab_cycles_the_five_nearest() {
        let cands: Vec<Cand> = (1..=7).map(|i| c(i, i as f32 * 50.0)).collect();
        assert_eq!(tab_target(None, &cands), Some(1));
        assert_eq!(tab_target(Some(1), &cands), Some(2));
        assert_eq!(tab_target(Some(5), &cands), Some(1), "wraps after the fifth");
        assert_eq!(tab_target(Some(7), &cands), Some(1), "a far target restarts at the nearest");
        assert_eq!(tab_target(Some(4), &[]), Some(4), "no enemies: unchanged");
    }

    #[test]
    fn click_picks_the_nearest_enemy_under_the_cursor() {
        let on = [(1, Vec2::new(100.0, 100.0)), (2, Vec2::new(130.0, 100.0))];
        assert_eq!(pick_on_screen(Vec2::new(125.0, 100.0), &on), Some(2));
        assert_eq!(pick_on_screen(Vec2::new(90.0, 95.0), &on), Some(1));
        assert_eq!(pick_on_screen(Vec2::new(400.0, 400.0), &on), None);
    }

    /// B2-4: one message per change, none while logged out, and a relog
    /// starts from no target.
    #[test]
    fn target_changes_are_sent_once() {
        assert_eq!(target_to_send(None, None, Some(5)), None, "not logged in");
        assert_eq!(target_to_send(None, Some(1), None), None, "nothing selected yet");
        assert_eq!(target_to_send(None, Some(1), Some(5)), Some(Some(5)));
        assert_eq!(target_to_send(Some((1, Some(5))), Some(1), Some(5)), None, "unchanged");
        assert_eq!(target_to_send(Some((1, Some(5))), Some(1), Some(6)), Some(Some(6)));
        assert_eq!(target_to_send(Some((1, Some(6))), Some(1), None), Some(None), "cleared");
        assert_eq!(target_to_send(Some((1, Some(6))), Some(2), Some(6)), Some(Some(6)), "new login");
    }

    #[test]
    fn set_target_fills_the_frame() {
        let mut s = Session { enemies: vec![c(4, 10.0)], ..Session::default() };
        set_target(&mut s, Some(4));
        assert_eq!(s.target, Some(("e4".to_string(), 10, 10)));
        set_target(&mut s, None);
        assert_eq!((s.target_id, s.target.clone()), (None, None));
    }
}
