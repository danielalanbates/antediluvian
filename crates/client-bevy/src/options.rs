// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! What the player may set to taste: how rich the picture is, how large the
//! interface, how the camera turns, what is written over heads, and which key
//! does what. Kept between sessions as one line of `name=value` words.
//!
//! Keys are remapped at the source: every system keeps asking for the key it
//! was written for, and [`remap_keys`] turns the key the player pressed into
//! that one before anybody looks.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::RwLock;

use bevy::core_pipeline::bloom::Bloom;
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;

use crate::win::{button, card, row, tab, text, Action, Ctx, GOLD, TEXT, TEXT_DIM};
use crate::Session;

#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Options {
    /// 0 plain, 1 good, 2 best.
    pub detail: u8,
    /// Percent.
    pub size: u32,
    pub camera: u32,
    pub invert: bool,
    pub names: bool,
    pub numbers: bool,
    pub fps: bool,
    pub keys: Keys,
}

impl Default for Options {
    fn default() -> Self {
        // A browser tab has far less to draw with than the app.
        let detail = if cfg!(target_arch = "wasm32") { 1 } else { 2 };
        Self { detail, size: 100, camera: 100, invert: false, names: true, numbers: true, fps: false, keys: Keys::default() }
    }
}

/// One press of a button in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Set {
    Detail(u8),
    Size(i32),
    Camera(i32),
    Invert,
    Names,
    Numbers,
    Fps,
    /// Wait for a key to put on the action that ships on this one.
    Rebind(KeyCode),
    KeysBack,
}

impl Options {
    pub fn set(&mut self, s: Set) {
        let step = |v: u32, d: i32, lo: i32, hi: i32| (v as i32 + d).clamp(lo, hi) as u32;
        match s {
            Set::Detail(d) => self.detail = d.min(2),
            Set::Size(d) => self.size = step(self.size, d, 70, 160),
            Set::Camera(d) => self.camera = step(self.camera, d, 25, 300),
            Set::Invert => self.invert = !self.invert,
            Set::Names => self.names = !self.names,
            Set::Numbers => self.numbers = !self.numbers,
            Set::Fps => self.fps = !self.fps,
            Set::KeysBack => self.keys = Keys::default(),
            Set::Rebind(_) => {}
        }
    }

    pub fn to_line(&self) -> String {
        let b = |v: bool| v as u8;
        let mut s = format!(
            "detail={} size={} camera={} invert={} names={} numbers={} fps={}",
            self.detail, self.size, self.camera, b(self.invert), b(self.names), b(self.numbers), b(self.fps)
        );
        for (home, now) in &self.keys.0 {
            s.push_str(&format!(" {}={}", key_id(*home), key_id(*now)));
        }
        s
    }

    /// Whatever cannot be read keeps its default.
    pub fn from_line(line: &str) -> Self {
        let mut o = Self::default();
        for (k, v) in line.split_whitespace().filter_map(|w| w.split_once('=')) {
            let n = v.parse::<u32>().ok();
            match (k, n) {
                ("detail", Some(n)) => o.detail = n.min(2) as u8,
                ("size", Some(n)) => o.size = n.clamp(70, 160),
                ("camera", Some(n)) => o.camera = n.clamp(25, 300),
                ("invert", Some(n)) => o.invert = n == 1,
                ("names", Some(n)) => o.names = n == 1,
                ("numbers", Some(n)) => o.numbers = n == 1,
                ("fps", Some(n)) => o.fps = n == 1,
                _ => {
                    if let (Some(home), Some(now)) = (key_from(k), key_from(v)) {
                        o.keys.put(home, now);
                    }
                }
            }
        }
        o
    }
}

// ─── Keys ────────────────────────────────────────────────────────────────────

/// Every action with a key of its own, by the key it ships on.
pub const ACTIONS: &[(KeyCode, &str)] = &[
    (KeyCode::KeyW, "Walk forward"),
    (KeyCode::KeyS, "Walk back"),
    (KeyCode::KeyA, "Step left"),
    (KeyCode::KeyD, "Step right"),
    (KeyCode::KeyR, "Keep walking"),
    (KeyCode::Space, "Jump"),
    (KeyCode::Tab, "Next enemy"),
    (KeyCode::KeyE, "Talk"),
    (KeyCode::KeyF, "Use what is here"),
    (KeyCode::KeyT, "Tame"),
    (KeyCode::KeyZ, "Mark the target"),
    (KeyCode::KeyH, "Mount"),
    (KeyCode::KeyX, "Sit and rest"),
    (KeyCode::Digit1, "Bar 1"),
    (KeyCode::Digit2, "Bar 2"),
    (KeyCode::Digit3, "Bar 3"),
    (KeyCode::Digit4, "Bar 4"),
    (KeyCode::Digit5, "Bar 5"),
    (KeyCode::Digit6, "Bar 6"),
    (KeyCode::Digit7, "Bar 7"),
    (KeyCode::Digit8, "Bar 8"),
    (KeyCode::Digit9, "Bar 9"),
    (KeyCode::Digit0, "Bar 10"),
    (KeyCode::KeyB, "Bags"),
    (KeyCode::KeyC, "Character"),
    (KeyCode::KeyL, "Quest log"),
    (KeyCode::KeyP, "Spellbook"),
    (KeyCode::KeyM, "Map"),
    (KeyCode::KeyO, "Social"),
    (KeyCode::KeyG, "Guild"),
    (KeyCode::KeyN, "Crafting"),
    (KeyCode::KeyJ, "Deeds"),
    (KeyCode::KeyK, "Keys and commands"),
];

/// Keys a player can put an action on: (key, name shown, name kept).
const NAMED: &[(KeyCode, &str)] = &[
    (KeyCode::Space, "Space"),
    (KeyCode::Tab, "Tab"),
    (KeyCode::ShiftLeft, "Left Shift"),
    (KeyCode::ShiftRight, "Right Shift"),
    (KeyCode::ControlLeft, "Left Ctrl"),
    (KeyCode::AltLeft, "Left Alt"),
    (KeyCode::CapsLock, "Caps Lock"),
    (KeyCode::Minus, "-"),
    (KeyCode::Equal, "="),
    (KeyCode::BracketLeft, "["),
    (KeyCode::BracketRight, "]"),
    (KeyCode::Backslash, "\\"),
    (KeyCode::Semicolon, ";"),
    (KeyCode::Quote, "'"),
    (KeyCode::Comma, ","),
    (KeyCode::Period, "."),
    (KeyCode::Slash, "/"),
    (KeyCode::Insert, "Insert"),
    (KeyCode::Delete, "Delete"),
    (KeyCode::Home, "Home"),
    (KeyCode::End, "End"),
    (KeyCode::NumpadDecimal, "Pad ."),
    (KeyCode::NumpadAdd, "Pad +"),
    (KeyCode::NumpadSubtract, "Pad -"),
    (KeyCode::NumpadMultiply, "Pad *"),
    (KeyCode::NumpadDivide, "Pad /"),
];

/// The name on the key cap, for a key an action may use; `None` for the rest
/// (Esc, Enter, arrows and the like keep their jobs).
pub fn key_name(k: KeyCode) -> Option<String> {
    if let Some((_, n)) = NAMED.iter().find(|(c, _)| *c == k) {
        return Some((*n).to_string());
    }
    let id = format!("{k:?}");
    let one = |p: &str| id.strip_prefix(p).filter(|r| r.len() == 1).map(str::to_string);
    if let Some(l) = one("Key").or_else(|| one("Digit")) {
        return Some(l);
    }
    if let Some(n) = one("Numpad") {
        return Some(format!("Pad {n}"));
    }
    let f: Option<u8> = id.strip_prefix('F').and_then(|n| n.parse().ok());
    f.filter(|n| (1..=12).contains(n)).map(|n| format!("F{n}"))
}

/// The word a key is kept under.
fn key_id(k: KeyCode) -> String {
    format!("{k:?}")
}

fn key_from(id: &str) -> Option<KeyCode> {
    use KeyCode::*;
    const OTHERS: [KeyCode; 58] = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV,
        KeyW, KeyX, KeyY, KeyZ, Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Numpad0, Numpad1, Numpad2,
        Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9, F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
    ];
    OTHERS.into_iter().chain(NAMED.iter().map(|(k, _)| *k)).find(|k| key_id(*k) == id)
}

/// The actions that moved: (the key it ships on, the key it is on now).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keys(Vec<(KeyCode, KeyCode)>);

impl Keys {
    /// The key an action is on now.
    pub fn now(&self, home: KeyCode) -> KeyCode {
        self.0.iter().find(|(h, _)| *h == home).map_or(home, |(_, n)| *n)
    }

    /// Put an action on a key. Whatever was there takes the old key, so no
    /// action is ever left without one.
    pub fn put(&mut self, home: KeyCode, to: KeyCode) -> bool {
        let known = |k: KeyCode| ACTIONS.iter().any(|(a, _)| *a == k);
        if !known(home) || key_name(to).is_none() {
            return false;
        }
        let old = self.now(home);
        if let Some((other, _)) = ACTIONS.iter().find(|(a, _)| *a != home && self.now(*a) == to) {
            self.write(*other, old);
        }
        self.write(home, to);
        true
    }

    fn write(&mut self, home: KeyCode, to: KeyCode) {
        self.0.retain(|(h, _)| *h != home);
        if home != to {
            self.0.push((home, to));
        }
    }

    /// What a pressed key stands for: another key, or nothing at all when its
    /// action moved away. `None` means it means itself.
    fn meaning(&self, pressed: KeyCode) -> Option<Option<KeyCode>> {
        if let Some((home, _)) = self.0.iter().find(|(_, now)| *now == pressed) {
            return Some(Some(*home));
        }
        self.0.iter().any(|(home, _)| *home == pressed).then_some(None)
    }
}

/// Turn the keys pressed this frame into the ones the game asks about.
pub fn remap_keys(
    opts: Res<Options>,
    session: Res<Session>,
    mut events: EventReader<KeyboardInput>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
) {
    if opts.keys.0.is_empty() || session.typing() {
        events.clear();
        return;
    }
    let moved: Vec<(KeyCode, bool, Option<KeyCode>)> =
        events.read().filter_map(|e| Some((e.key_code, e.state.is_pressed(), opts.keys.meaning(e.key_code)?))).collect();
    for (raw, _, _) in &moved {
        // Unless the same frame's events pressed it as a stand-in.
        keys.reset(*raw);
    }
    for (_, down, home) in moved {
        match (home, down) {
            (Some(h), true) => keys.press(h),
            (Some(h), false) => keys.release(h),
            (None, _) => {}
        }
    }
}

static KEYS: RwLock<Vec<(KeyCode, KeyCode)>> = RwLock::new(Vec::new());

/// The name of the key an action is on, for labels all over the interface.
pub fn key_label(home: KeyCode) -> String {
    let now = KEYS.read().ok().and_then(|k| k.iter().find(|(h, _)| *h == home).map(|(_, n)| *n)).unwrap_or(home);
    key_name(now).unwrap_or_default()
}

// ─── Interface size ──────────────────────────────────────────────────────────

static UI: AtomicU32 = AtomicU32::new(100);

/// How much larger than its own numbers the interface is drawn. Screen
/// positions must be divided by this before they become `Val::Px`.
pub fn ui() -> f32 {
    UI.load(Ordering::Relaxed) as f32 / 100.0
}

pub fn set_ui(scale: f32) {
    UI.store((scale * 100.0).round().max(10.0) as u32, Ordering::Relaxed);
}

// ─── Keeping ─────────────────────────────────────────────────────────────────

/// Small named notes kept on this machine: browser storage on the web, files
/// beside the launcher's account key in the app.
pub mod kept {
    #[cfg(target_arch = "wasm32")]
    pub fn read(name: &str) -> Option<String> {
        let store = web_sys::window().and_then(|w| w.local_storage().ok().flatten())?;
        store.get_item(&format!("antediluvia_{name}")).ok().flatten()
    }

    #[cfg(target_arch = "wasm32")]
    pub fn write(name: &str, text: &str) {
        if let Some(store) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = store.set_item(&format!("antediluvia_{name}"), text);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn file(name: &str) -> Option<std::path::PathBuf> {
        if !cfg!(target_os = "macos") {
            return None;
        }
        let dir = std::path::PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/Antediluvia");
        dir.is_dir().then(|| dir.join(name))
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn read(name: &str) -> Option<String> {
        std::fs::read_to_string(file(name)?).ok()
    }

    /// Tests press these buttons too; only the real game keeps the answer.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn write(name: &str, text: &str) {
        if let Some(p) = file(name).filter(|_| !cfg!(test)) {
            let _ = std::fs::write(p, text);
        }
    }
}

// ─── Taking effect ───────────────────────────────────────────────────────────

pub struct OptionsPlugin;

impl Plugin for OptionsPlugin {
    fn build(&self, app: &mut App) {
        let mut opts = Options::from_line(&kept::read("options").unwrap_or_default());
        // Scripted runs: ANTEDILUVIA_OPTIONS="detail=0 size=130".
        if let Ok(line) = std::env::var("ANTEDILUVIA_OPTIONS") {
            opts = Options::from_line(&line);
        }
        app.insert_resource(opts)
            .add_systems(PreUpdate, remap_keys.after(bevy::input::InputSystem))
            .add_systems(Update, (catch_key.before(crate::win::hotkeys), press, take_effect).chain())
            .add_systems(Update, crate::ui::label_bar_keys);
    }
}

/// A press waiting to be applied (the windows only leave a note).
fn press(mut wins: ResMut<crate::win::WinState>, mut opts: ResMut<Options>) {
    for s in std::mem::take(&mut wins.settings) {
        match s {
            Set::Rebind(home) => wins.rebind = (wins.rebind != Some(home)).then_some(home),
            s => opts.set(s),
        }
        wins.dirty = true;
    }
}

/// While the keys window waits for a key, the next one goes to the action.
fn catch_key(
    mut wins: ResMut<crate::win::WinState>,
    mut opts: ResMut<Options>,
    mut events: EventReader<KeyboardInput>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
) {
    let Some(home) = wins.rebind else {
        events.clear();
        return;
    };
    if !wins.is_open(crate::win::Win::Keybinds) {
        wins.rebind = None;
        return;
    }
    let Some(k) = events.read().find(|e| e.state.is_pressed()).map(|e| e.key_code) else { return };
    // Esc and keys that cannot be used leave things as they are.
    opts.keys.put(home, k);
    wins.rebind = None;
    wins.dirty = true;
    keys.reset_all();
}

#[allow(clippy::type_complexity)]
fn take_effect(
    mut commands: Commands,
    opts: Res<Options>,
    mut started: Local<bool>,
    mut had_bloom: Local<Option<Bloom>>,
    mut sun: Query<&mut DirectionalLight, With<crate::Sun>>,
    cam: Query<(Entity, Option<&Bloom>), With<crate::MainCamera>>,
    mut grass: Query<&mut Visibility, Or<(With<crate::grass::GrassTuft>, With<crate::grass::FarGrassChunk>)>>,
) {
    // Dungeons light themselves; the sun is theirs while inside.
    if !crate::dungeon::inside() {
        let want = opts.detail > 0 && std::env::var_os("ANTEDILUVIA_NO_SHADOWS").is_none();
        for mut s in &mut sun {
            if s.shadows_enabled != want {
                s.shadows_enabled = want;
            }
        }
    }
    let want = if opts.detail == 0 { Visibility::Hidden } else { Visibility::Inherited };
    for mut v in &mut grass {
        if *v != want {
            *v = want;
        }
    }
    if !opts.is_changed() && *started {
        return;
    }
    let Ok((camera, bloom)) = cam.get_single() else { return };
    if let Some(b) = bloom {
        *had_bloom = Some(b.clone());
    }
    let mut c = commands.entity(camera);
    if opts.detail == 0 {
        c.remove::<Bloom>();
    } else if let Some(b) = had_bloom.clone().filter(|_| bloom.is_none()) {
        c.insert(b);
    }
    // Contact shadows need compute shaders, which browsers' WebGL lacks.
    #[cfg(not(target_arch = "wasm32"))]
    {
        use bevy::pbr::ScreenSpaceAmbientOcclusion as Ssao;
        if opts.detail == 2 && std::env::var_os("ANTEDILUVIA_NO_SSAO").is_none() {
            c.insert(Ssao::default());
        } else {
            c.remove::<Ssao>();
        }
    }
    if let Ok(mut k) = KEYS.write() {
        k.clone_from(&opts.keys.0);
    }
    if *started {
        kept::write("options", &opts.to_line());
    }
    *started = true;
}

// ─── The windows ─────────────────────────────────────────────────────────────

pub(crate) fn build(p: &mut ChildBuilder, ctx: &Ctx) {
    let o = ctx.opts;
    let set = |s: Set| Action::Setting(s);
    let line = |c: &mut ChildBuilder, name: &str, why: &str, f: &dyn Fn(&mut ChildBuilder)| {
        row(c, |r| {
            r.spawn(Node { flex_direction: FlexDirection::Column, flex_shrink: 1.0, max_width: Val::Px(230.0), ..default() }).with_children(|t| {
                text(t, name, 13.0, TEXT);
                text(t, why, 11.0, TEXT_DIM);
            });
            r.spawn(Node { column_gap: Val::Px(4.0), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|t| f(t));
        });
    };
    let on_off = |t: &mut ChildBuilder, on: bool, s: Set| {
        // The one already chosen does nothing when pressed again.
        tab(t, "On", on, if on { Action::Nothing } else { set(s) });
        tab(t, "Off", !on, if on { set(s) } else { Action::Nothing });
    };
    let step = |t: &mut ChildBuilder, v: u32, less: Set, more: Set| {
        button(t, "-", set(less), GOLD);
        text(t, format!("{v}%"), 13.0, TEXT);
        button(t, "+", set(more), GOLD);
    };
    text(p, "Picture", 14.0, GOLD);
    card(p, |c| {
        line(c, "Detail", "Shadows, grass and glow. Lower is faster.", &|t| {
            for (i, n) in ["Plain", "Good", "Best"].into_iter().enumerate() {
                tab(t, n, o.detail == i as u8, set(Set::Detail(i as u8)));
            }
        });
        line(c, "Interface size", "Every window, bar and label.", &|t| step(t, o.size, Set::Size(-10), Set::Size(10)));
        line(c, "Frame counter", "Shows how fast the picture is drawn.", &|t| on_off(t, o.fps, Set::Fps));
    });
    text(p, "Camera", 14.0, GOLD);
    card(p, |c| {
        line(c, "Turning speed", "How far a drag turns the view.", &|t| step(t, o.camera, Set::Camera(-25), Set::Camera(25)));
        line(c, "Flip up and down", "Drag up to look up.", &|t| on_off(t, o.invert, Set::Invert));
    });
    text(p, "Over heads", 14.0, GOLD);
    card(p, |c| {
        line(c, "Names", "Of people and creatures nearby.", &|t| on_off(t, o.names, Set::Names));
        line(c, "Damage numbers", "Rise from whoever was struck or healed.", &|t| on_off(t, o.numbers, Set::Numbers));
    });
    row(p, |r| {
        text(r, "Sound and music are in the Esc menu.", 11.0, TEXT_DIM);
        button(r, "Change keys", Action::Open(crate::win::Win::Keybinds), GOLD);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_survive_being_kept() {
        let mut o = Options { detail: 0, size: 130, camera: 75, invert: true, names: false, numbers: false, fps: true, ..Options::default() };
        o.keys.put(KeyCode::KeyB, KeyCode::KeyI);
        o.keys.put(KeyCode::Digit1, KeyCode::ShiftLeft);
        assert_eq!(Options::from_line(&o.to_line()), o);
        assert_eq!(Options::from_line(""), Options::default());
        let odd = Options::from_line("detail=9 size=4000 camera=x KeyB=Escape KeyB nonsense=1 =");
        assert_eq!((odd.detail, odd.size, odd.camera), (2, 160, 100));
        assert_eq!(odd.keys, Keys::default(), "Esc keeps its job");
    }

    #[test]
    fn taking_a_used_key_swaps_the_two_actions() {
        let mut k = Keys::default();
        assert!(k.put(KeyCode::KeyB, KeyCode::KeyC));
        assert_eq!((k.now(KeyCode::KeyB), k.now(KeyCode::KeyC)), (KeyCode::KeyC, KeyCode::KeyB));
        assert!(k.put(KeyCode::KeyB, KeyCode::KeyB));
        assert_eq!(k, Keys::default(), "and back again leaves no trace");
        // Any run of changes leaves every action on a key of its own.
        for (i, (a, _)) in ACTIONS.iter().enumerate() {
            k.put(*a, ACTIONS[(i * 7 + 3) % ACTIONS.len()].0);
            k.put(*a, [KeyCode::F5, KeyCode::Quote, KeyCode::Numpad3][i % 3]);
        }
        let mut now: Vec<String> = ACTIONS.iter().map(|(a, _)| key_id(k.now(*a))).collect();
        now.sort();
        now.dedup();
        assert_eq!(now.len(), ACTIONS.len());
    }

    #[test]
    fn a_moved_key_is_pressed_held_and_released_as_the_old_one() {
        use bevy::input::ButtonState;
        let mut app = App::new();
        let mut o = Options::default();
        o.keys.put(KeyCode::KeyW, KeyCode::KeyZ);
        o.keys.put(KeyCode::KeyB, KeyCode::KeyC);
        app.insert_resource(o).insert_resource(Session::default()).init_resource::<ButtonInput<KeyCode>>().add_event::<KeyboardInput>().add_event::<bevy::input::keyboard::KeyboardFocusLost>();
        app.add_systems(Update, (bevy::input::keyboard::keyboard_input_system, remap_keys).chain());
        let hit = |app: &mut App, k: KeyCode, down: bool| {
            app.world_mut().send_event(KeyboardInput {
                key_code: k,
                logical_key: bevy::input::keyboard::Key::Character("x".into()),
                state: if down { ButtonState::Pressed } else { ButtonState::Released },
                repeat: false,
                window: Entity::PLACEHOLDER,
            });
        };
        let is = |app: &App, k: KeyCode| app.world().resource::<ButtonInput<KeyCode>>().pressed(k);
        let new = |app: &App, k: KeyCode| app.world().resource::<ButtonInput<KeyCode>>().just_pressed(k);
        hit(&mut app, KeyCode::KeyZ, true);
        app.update();
        assert!(new(&app, KeyCode::KeyW) && !is(&app, KeyCode::KeyZ));
        // The keyboard repeats a held key: still one press.
        hit(&mut app, KeyCode::KeyZ, true);
        app.update();
        assert!(is(&app, KeyCode::KeyW) && !new(&app, KeyCode::KeyW));
        hit(&mut app, KeyCode::KeyZ, false);
        app.update();
        assert!(!is(&app, KeyCode::KeyW));
        // W itself has nothing left to do; C and B traded places.
        hit(&mut app, KeyCode::KeyW, true);
        hit(&mut app, KeyCode::KeyC, true);
        app.update();
        assert!(!is(&app, KeyCode::KeyW) && new(&app, KeyCode::KeyB) && !is(&app, KeyCode::KeyC));
    }

    #[test]
    fn every_action_key_has_a_name_and_a_word() {
        for (k, what) in ACTIONS {
            assert!(key_name(*k).is_some(), "{what}");
            assert_eq!(key_from(&key_id(*k)), Some(*k), "{what}");
        }
        for k in [KeyCode::Escape, KeyCode::Enter, KeyCode::ArrowUp, KeyCode::Backquote] {
            assert_eq!(key_name(k), None);
        }
        assert_eq!(key_name(KeyCode::F11).as_deref(), Some("F11"));
        assert_eq!(key_name(KeyCode::Numpad7).as_deref(), Some("Pad 7"));
        for (_, w) in ACTIONS.iter().filter(|(k, _)| crate::win::Win::ALL.iter().any(|w| w.key() == Some(*k))) {
            assert!(!w.is_empty());
        }
        for w in crate::win::Win::ALL {
            assert!(w.key().is_none_or(|k| ACTIONS.iter().any(|(a, _)| *a == k)), "{} cannot be moved", w.title());
        }
    }
}
