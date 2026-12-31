// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Your own steps, taken at once. The server decides where everyone stands,
//! but its answer is a round trip old; waiting for it made every key press
//! feel late. So your character moves here the moment you steer, by the same
//! rules the server uses (speed, walls, dungeon floors), and each snapshot
//! is laid against the path you just walked.
//!
//! No clocks are compared. If the server's spot lies on that path, it is
//! simply behind, which is fine. If it lies beside it, something happened
//! that we did not foresee (a shove, a beast in the way), and the difference
//! is taken over and smoothed out on screen.

use std::collections::VecDeque;

use bevy::prelude::Resource;
use glam::Vec2;

/// How long a walked path is remembered, in seconds.
const MEMORY: f32 = 1.6;
/// A jump of the server's position this long is a teleport.
const SNAP: f32 = 200.0;
/// Standing still this long, both sides must agree.
const SETTLED: f32 = 0.6;
/// Never run further ahead than this many seconds of walking.
const LEASH: f32 = 1.0;

#[derive(Default, Resource)]
pub struct Predictor {
    /// The direction last sent to the server; both sides walk by it.
    pub steer: bevy::math::Vec2,
    pos: Vec2,
    path: VecDeque<(f32, Vec2)>,
    /// The server's last few positions and when they came.
    server: VecDeque<(f32, Vec2)>,
    /// What is still to be smoothed away on screen.
    offset: Vec2,
    dir: Vec2,
    /// When `dir` last changed.
    turned: f32,
    /// Learned correction to the expected speed (a snare, exhaustion).
    factor: f32,
    /// The speed expected last frame, to notice mounting and snares.
    hint: f32,
    checked: f32,
    live: bool,
}

impl Predictor {
    /// Forget everything: no character, or a new land.
    pub fn stop(&mut self) {
        *self = Self { steer: self.steer, ..Self::default() };
    }

    /// Our own best knowledge of where we stand.
    pub fn at(&self) -> Option<Vec2> {
        self.live.then_some(self.pos)
    }

    /// One frame. `speed` is units a second as far as the client knows;
    /// `walk(from, to)` answers where such a step really ends.
    /// Returns where to draw the character.
    pub fn step(&mut self, t: f32, dt: f32, dir: Vec2, speed: f32, walk: impl Fn(Vec2, Vec2) -> Vec2) -> Vec2 {
        if (dir - self.dir).length_squared() > 1e-6 {
            // Between standing and walking the server's pace says nothing yet.
            self.dir = dir;
            self.turned = t;
        }
        if (speed - self.hint).abs() > 1.0 {
            self.hint = speed;
            self.factor = 1.0;
            self.checked = t;
        }
        let dt = dt.min(0.1);
        if dir != Vec2::ZERO {
            let step = dir.normalize_or_zero() * speed * self.factor * dt;
            // Short strides, so a slow frame cannot step across a wall.
            let n = (step.length() / 8.0).ceil().max(1.0);
            for _ in 0..n as usize {
                self.pos = walk(self.pos, self.pos + step / n);
            }
            if let Some(&(_, s)) = self.server.back() {
                let ahead = self.pos - s;
                let leash = (speed * LEASH).max(60.0);
                if ahead.length() > leash {
                    self.pos = s + ahead.normalize() * leash;
                }
            }
        }
        self.path.push_back((t, self.pos));
        while self.path.front().is_some_and(|p| t - p.0 > MEMORY) {
            self.path.pop_front();
        }
        self.offset *= (-9.0 * dt).exp();
        self.pos + self.offset
    }

    /// A snapshot says the server has us at `s`.
    pub fn snapshot(&mut self, t: f32, s: Vec2) {
        let jumped = self.server.back().is_some_and(|l| l.1.distance(s) > SNAP);
        if !self.live || jumped || self.pos.distance(s) > SNAP * 2.0 {
            let (steer, dir, hint) = (self.steer, self.dir, self.hint);
            *self = Self { pos: s, steer, dir, hint, turned: t, checked: t, factor: 1.0, live: true, ..Self::default() };
            self.path.push_back((t, s));
            self.server.push_back((t, s));
            return;
        }
        self.server.push_back((t, s));
        while self.server.len() > 2 && t - self.server[1].0 > 0.5 {
            self.server.pop_front();
        }
        let still = self.dir == Vec2::ZERO && t - self.turned > SETTLED && self.server.iter().all(|p| p.1.distance(s) < 0.5);
        let gap = if still { s - self.pos } else { s - self.nearest_on_path(s) };
        // Alone, a hair of difference is rounding; leave it be.
        if gap.length() > if still { 0.5 } else { 3.0 } {
            let shift = gap * if still { 0.5 } else { 0.35 };
            self.pos += shift;
            self.offset -= shift;
            for p in &mut self.path {
                p.1 += shift;
            }
        }
        self.learn_pace(t);
    }

    fn nearest_on_path(&self, s: Vec2) -> Vec2 {
        let mut best = self.path.back().map_or(self.pos, |p| p.1);
        for (a, b) in self.path.iter().zip(self.path.iter().skip(1)) {
            let ab = b.1 - a.1;
            let k = if ab.length_squared() > 1e-6 { ((s - a.1).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
            let p = a.1 + ab * k;
            if p.distance_squared(s) < best.distance_squared(s) {
                best = p;
            }
        }
        best
    }

    /// Walking steadily, compare how far each side got in the same time.
    fn learn_pace(&mut self, t: f32) {
        if self.dir == Vec2::ZERO || t - self.turned < 1.1 || t - self.checked < 0.5 {
            return;
        }
        let (Some(a), Some(b)) = (self.server.front(), self.server.back()) else { return };
        let span = b.0 - a.0;
        if span < 0.35 {
            return;
        }
        let ours = |t: f32| self.path.iter().find(|p| p.0 >= t).map_or(self.pos, |p| p.1);
        let mine = ours(a.0).distance(ours(b.0));
        let theirs = a.1.distance(b.1);
        self.checked = t;
        let ratio = if mine < 4.0 { theirs / (self.hint * span).max(1.0) / self.factor.max(0.05) } else { theirs / mine };
        if !(0.88..=1.12).contains(&ratio) {
            self.factor = (self.factor.max(0.05) * ratio).clamp(0.0, 2.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pretend server: hears steering `half` seconds late, is heard `half`
    /// seconds late, moves at 20 Hz and reports at 10 Hz.
    struct Net {
        half: f32,
        steer: VecDeque<(f32, Vec2)>,
        news: VecDeque<(f32, Vec2)>,
        dir: Vec2,
        pos: Vec2,
        next_tick: f32,
        ticks: u32,
        speed: f32,
    }

    impl Net {
        fn new(half: f32, speed: f32) -> Self {
            Net { half, steer: VecDeque::new(), news: VecDeque::new(), dir: Vec2::ZERO, pos: Vec2::ZERO, next_tick: 0.0, ticks: 0, speed }
        }
        fn run(&mut self, t: f32, dir: Vec2, p: &mut Predictor, walk: &impl Fn(Vec2, Vec2) -> Vec2) {
            if self.steer.back().map_or(Vec2::ZERO, |s| s.1) != dir {
                self.steer.push_back((t + self.half, dir));
            }
            while self.next_tick <= t {
                while self.steer.len() > 1 && self.steer[1].0 <= self.next_tick {
                    self.steer.pop_front();
                }
                if let Some(s) = self.steer.front().filter(|s| s.0 <= self.next_tick) {
                    self.dir = s.1;
                }
                self.pos = walk(self.pos, self.pos + self.dir * self.speed * 0.05);
                if self.ticks % 2 == 0 {
                    self.news.push_back((self.next_tick + self.half, self.pos));
                }
                self.ticks += 1;
                self.next_tick += 0.05;
            }
            while self.news.front().is_some_and(|n| n.0 <= t) {
                let n = self.news.pop_front().unwrap();
                p.snapshot(t, n.1);
            }
        }
    }

    const FREE: fn(Vec2, Vec2) -> Vec2 = |_, to| to;

    /// Run a steering plan at 60 fps; returns every drawn position.
    fn play(net: &mut Net, p: &mut Predictor, secs: f32, hint: f32, plan: impl Fn(f32) -> Vec2, walk: impl Fn(Vec2, Vec2) -> Vec2) -> Vec<Vec2> {
        let mut seen = Vec::new();
        for i in 0..(secs * 60.0) as usize {
            let t = 1.0 + i as f32 / 60.0;
            net.run(t, plan(t - 1.0), p, &walk);
            seen.push(p.step(t, 1.0 / 60.0, plan(t - 1.0), hint, &walk));
        }
        seen
    }

    #[test]
    fn the_first_step_does_not_wait_for_the_server() {
        let (mut net, mut p) = (Net::new(0.15, 180.0), Predictor::default());
        let seen = play(&mut net, &mut p, 1.2, 180.0, |t| if t > 1.0 { Vec2::X } else { Vec2::ZERO }, FREE);
        assert!(seen[62].x > 1.0, "moving within three frames: {:?}", seen[62]);
        assert!(net.pos.x < seen[71].x, "ahead of the server");
    }

    #[test]
    fn running_and_turning_is_smooth_and_ends_where_the_server_says() {
        for half in [0.02, 0.1, 0.25] {
            let (mut net, mut p) = (Net::new(half, 180.0), Predictor::default());
            let plan = |t: f32| match t {
                t if t < 1.0 => Vec2::ZERO,
                t if t < 3.0 => Vec2::X,
                t if t < 4.0 => Vec2::Y,
                t if t < 6.0 => Vec2::new(-0.6, -0.8),
                _ => Vec2::ZERO,
            };
            let seen = play(&mut net, &mut p, 8.5, 180.0, plan, FREE);
            let stride = 180.0 / 60.0;
            for w in seen.windows(2) {
                assert!(w[0].distance(w[1]) < stride * 1.7, "a lurch of {} at {half}", w[0].distance(w[1]));
            }
            assert!(seen.last().unwrap().distance(net.pos) < 1.0, "apart by {} at {half}", seen.last().unwrap().distance(net.pos));
        }
    }

    #[test]
    fn an_unforeseen_wall_pulls_us_back() {
        let wall = |_: Vec2, to: Vec2| Vec2::new(to.x.min(200.0), to.y);
        let (mut net, mut p) = (Net::new(0.1, 180.0), Predictor::default());
        let mut last = Vec2::ZERO;
        for i in 0..420 {
            let t = 1.0 + i as f32 / 60.0;
            let dir = if t < 5.0 { Vec2::X } else { Vec2::ZERO };
            net.run(t, dir, &mut p, &wall);
            last = p.step(t, 1.0 / 60.0, dir, 180.0, FREE);
            assert!(last.x < 200.0 + 181.0, "ran away to {last}");
        }
        assert!(last.distance(Vec2::new(200.0, 0.0)) < 1.5, "ended at {last}");
    }

    #[test]
    fn a_snare_we_did_not_know_of_is_learned() {
        let (mut net, mut p) = (Net::new(0.08, 90.0), Predictor::default());
        let seen = play(&mut net, &mut p, 6.0, 180.0, |_| Vec2::X, FREE);
        let pace = (seen[359].x - seen[299].x) / 1.0;
        assert!((70.0..115.0).contains(&pace), "still striding at {pace}");
    }

    #[test]
    fn a_teleport_is_not_a_slide() {
        let mut p = Predictor::default();
        p.snapshot(1.0, Vec2::ZERO);
        p.step(1.02, 0.02, Vec2::X, 180.0, FREE);
        p.snapshot(1.1, Vec2::new(900.0, 0.0));
        assert_eq!(p.step(1.12, 0.0, Vec2::ZERO, 180.0, FREE), Vec2::new(900.0, 0.0));
    }
}
