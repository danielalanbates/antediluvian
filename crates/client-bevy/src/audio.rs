//! CHUNK C12 — audio: combat one-shots, per-act ambient beds, UI clicks.
//!
//! SFX are Kenney CC0 packs (assets/audio/sfx); ambient loops are synthesized
//! CC0 beds (scripts/gen_ambient.py). One-shots ride the server's combat
//! events (never the 20 Hz snapshots), get a slight deterministic pitch
//! wobble so repeats don't machine-gun, and fall off with distance from the
//! camera. Ambient crossfades over ~2 s on act travel and ducks ~30% at
//! night. `ANTEDILUVIA_MUTE=1` silences everything (CI/screenshots).

use bevy::audio::{AudioSink, AudioSinkPlayback, PlaybackSettings, Volume};
use bevy::prelude::*;

use antediluvia_protocol::Act;

/// Master gain applied to everything the game plays — combat one-shots, UI
/// clicks and the ambient beds alike. The per-sound values below stay as the
/// authored mix (their balance relative to each other is what they encode);
/// this scales the whole thing to how loud the game should actually be.
pub const MASTER_VOLUME: f32 = 0.10;

#[derive(Resource)]
pub struct AudioAssets {
    pub attack: Vec<Handle<AudioSource>>,
    pub cast: Vec<Handle<AudioSource>>,
    pub hit: Vec<Handle<AudioSource>>,
    pub die: Vec<Handle<AudioSource>>,
    pub levelup: Handle<AudioSource>,
    pub click: Handle<AudioSource>,
    ambient: Vec<(Act, Handle<AudioSource>)>,
    /// Falling rain, and wind.
    weather: [Handle<AudioSource>; 2],
    pub muted: bool,
    /// User volume multiplier in `0.0..=1.5` (applied on top of `MASTER_VOLUME`).
    pub volume: f32,
    /// The score, on its own switch: some players want only the world.
    pub music: bool,
    /// Monotone counter driving the deterministic pitch wobble.
    pub seq: u32,
}

impl AudioAssets {
    /// Combined master gain (`0.0` when muted).
    pub fn effective_gain(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            MASTER_VOLUME * self.volume.clamp(0.0, 1.5)
        }
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        self.keep();
    }

    pub fn toggle_music(&mut self) {
        self.music = !self.music;
        self.keep();
    }

    fn keep(&self) {
        persist_prefs(&prefs_text(self.muted, self.volume, self.music));
    }

    pub fn step_volume(&mut self, delta: f32) {
        self.volume = ((self.volume + delta) * 4.0).round().clamp(0.0, 6.0) / 4.0;
        if self.volume > 0.0 {
            self.muted = false;
        }
        self.keep();
    }
}

/// "muted volume music", as in `0 1.00 1`.
fn prefs_text(muted: bool, volume: f32, music: bool) -> String {
    format!("{} {volume:.2} {}", muted as u8, music as u8)
}

fn parse_prefs(text: &str) -> (bool, f32, bool) {
    let mut w = text.split_whitespace();
    let muted = w.next() == Some("1");
    let volume = w.next().and_then(|v| v.parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(1.0);
    (muted, volume.clamp(0.0, 1.5), w.next() != Some("0"))
}

#[cfg(target_arch = "wasm32")]
fn load_prefs() -> (bool, f32, bool) {
    let get = |k: &str| {
        let store = web_sys::window().and_then(|w| w.local_storage().ok().flatten())?;
        store.get_item(k).ok().flatten()
    };
    let old = || format!("{} {}", get("antediluvia_muted").unwrap_or_default(), get("antediluvia_vol").unwrap_or_default());
    parse_prefs(&get("antediluvia_sound").unwrap_or_else(old))
}

#[cfg(target_arch = "wasm32")]
fn persist_prefs(text: &str) {
    if let Some(store) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = store.set_item("antediluvia_sound", text);
    }
}

/// Beside the launcher's account key.
#[cfg(target_os = "macos")]
fn prefs_file() -> Option<std::path::PathBuf> {
    let dir = std::path::PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/Antediluvia");
    dir.is_dir().then(|| dir.join("sound"))
}

#[cfg(all(not(target_arch = "wasm32"), not(target_os = "macos")))]
fn prefs_file() -> Option<std::path::PathBuf> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn load_prefs() -> (bool, f32, bool) {
    parse_prefs(&prefs_file().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default())
}

#[cfg(not(target_arch = "wasm32"))]
fn persist_prefs(text: &str) {
    // Tests press these buttons too; only the real app keeps the answer.
    if let Some(p) = prefs_file().filter(|_| !cfg!(test)) {
        let _ = std::fs::write(p, text);
    }
}

/// A looping ambient bed for one act; `target` is the volume the fader eases
/// toward (0.0 while fading out, then despawn).
#[derive(Component)]
pub struct AmbientBed {
    pub act: Act,
    pub target: f32,
}

pub fn init_audio_assets(mut commands: Commands, assets: Res<AssetServer>) {
    let load = |p: &str| assets.load::<AudioSource>(p.to_string());
    let (saved_muted, saved_vol, saved_music) = load_prefs();
    let env_muted = std::env::var("ANTEDILUVIA_MUTE").is_ok_and(|v| v == "1");
    commands.insert_resource(AudioAssets {
        attack: vec![load("audio/sfx/attack_0.ogg"), load("audio/sfx/attack_1.ogg")],
        cast: vec![load("audio/sfx/cast_0.ogg"), load("audio/sfx/cast_1.ogg")],
        hit: vec![
            load("audio/sfx/hit_0.ogg"),
            load("audio/sfx/hit_1.ogg"),
            load("audio/sfx/hit_2.ogg"),
        ],
        die: vec![load("audio/sfx/die_0.ogg")],
        levelup: load("audio/sfx/levelup.ogg"),
        click: load("audio/sfx/click.ogg"),
        ambient: Act::ALL
            .iter()
            .map(|a| (*a, load(&format!("audio/ambient/{}.ogg", a.as_str()))))
            .collect(),
        weather: [load("audio/ambient/rain.ogg"), load("audio/ambient/wind.ogg")],
        muted: env_muted || saved_muted,
        volume: saved_vol,
        music: saved_music,
        seq: 0,
    });
}

/// Play a one-shot from `pool`, volume-attenuated by distance to the camera.
pub fn one_shot(
    commands: &mut Commands,
    audio: &mut AudioAssets,
    pool: Pool,
    dist: f32,
) {
    let gain = audio.effective_gain();
    if gain <= 0.0 {
        return;
    }
    audio.seq = audio.seq.wrapping_add(1);
    let n = audio.seq;
    let handles = match pool {
        Pool::Attack => &audio.attack,
        Pool::Cast => &audio.cast,
        Pool::Hit => &audio.hit,
        Pool::Die => &audio.die,
        Pool::LevelUp => std::slice::from_ref(&audio.levelup),
        Pool::Click => std::slice::from_ref(&audio.click),
    };
    let h = handles[(n as usize) % handles.len()].clone();
    // Deterministic wobble in 0.9..1.1 (no rand dep) and simple falloff.
    let pitch = 0.9 + 0.2 * ((n.wrapping_mul(2654435761) >> 16) & 0xFF) as f32 / 255.0;
    let vol = (1.0 / (1.0 + dist / 400.0)).clamp(0.05, 1.0)
        * if pool == Pool::Click { 0.5 } else { 0.9 }
        * gain;
    commands.spawn((
        AudioPlayer::new(h),
        PlaybackSettings::DESPAWN
            .with_speed(pitch)
            .with_volume(Volume::new(vol)),
    ));
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pool {
    Attack,
    Cast,
    Hit,
    Die,
    LevelUp,
    Click,
}

/// Keep exactly one ambient bed per current act, crossfading over ~2 s on
/// travel and ducking to 70% during night hours.
pub fn ambient_system(
    mut commands: Commands,
    audio: Res<AudioAssets>,
    session: Res<crate::Session>,
    time: Res<Time>,
    mut beds: Query<(Entity, &mut AmbientBed, Option<&AudioSink>)>,
) {
    let gain = audio.effective_gain();
    if gain <= 0.0 {
        for (_, _, sink) in &mut beds {
            if let Some(sink) = sink {
                if sink.volume() > 0.0 {
                    sink.set_volume(0.0);
                }
            }
        }
        return;
    }
    // Night = sun below the horizon (same 0..1 clock the atmosphere uses).
    let tod = session.time_of_day;
    let night = !(0.25..0.75).contains(&tod);
    // No birdsong through a mile of rock.
    let hush = if crate::dungeon::inside() { 0.12 } else { 1.0 };
    let full = (if night { 0.28 } else { 0.4 }) * hush * gain;

    let mut have_current = false;
    for (ent, mut bed, sink) in &mut beds {
        if bed.act == session.act {
            have_current = true;
            bed.target = full;
        } else {
            bed.target = 0.0;
        }
        if let Some(sink) = sink {
            let v = sink.volume();
            let step = time.delta_secs() / 2.0 * full.max(0.01);
            let nv = if v < bed.target {
                (v + step).min(bed.target)
            } else {
                (v - step).max(bed.target)
            };
            sink.set_volume(nv);
            if bed.target == 0.0 && nv <= 0.001 {
                commands.entity(ent).despawn();
            }
        }
    }
    if !have_current {
        if let Some((_, h)) = audio.ambient.iter().find(|(a, _)| *a == session.act) {
            commands.spawn((
                AudioPlayer::new(h.clone()),
                PlaybackSettings::LOOP.with_volume(Volume::new(0.0)),
                AmbientBed { act: session.act, target: full },
            ));
        }
    }
}

/// The rain or wind loop, while there is any to hear.
#[derive(Component)]
pub struct WeatherLoop(usize);

pub fn weather_sound(
    mut commands: Commands,
    audio: Res<AudioAssets>,
    session: Res<crate::Session>,
    time: Res<Time>,
    loops: Query<(Entity, &WeatherLoop, Option<&AudioSink>)>,
) {
    let w = crate::weather::now(session.act).sound();
    // The flood land's own bed is rain already.
    let rain = if session.act == Act::Flood { 0.0 } else { w.0 };
    let want = [rain, w.1].map(|v| v * 0.45 * audio.effective_gain());
    let mut on = [false; 2];
    for (e, l, sink) in &loops {
        on[l.0] = true;
        let Some(sink) = sink else { continue };
        let step = time.delta_secs() * MASTER_VOLUME * 0.3;
        let v = sink.volume() + (want[l.0] - sink.volume()).clamp(-step, step);
        sink.set_volume(v);
        if want[l.0] <= 0.0 && v <= 0.0005 {
            commands.entity(e).despawn();
        }
    }
    for i in 0..2 {
        if want[i] > 0.0 && !on[i] {
            commands.spawn((
                AudioPlayer::new(audio.weather[i].clone()),
                PlaybackSettings::LOOP.with_volume(Volume::new(0.0)),
                WeatherLoop(i),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stub_audio() -> AudioAssets {
        AudioAssets {
            attack: vec![],
            cast: vec![],
            hit: vec![],
            die: vec![],
            levelup: Handle::default(),
            click: Handle::default(),
            ambient: vec![],
            weather: Default::default(),
            muted: false,
            volume: 1.0,
            music: true,
            seq: 0,
        }
    }

    #[test]
    fn sound_settings_survive_a_round_trip_and_nonsense() {
        assert_eq!(parse_prefs(&prefs_text(true, 0.25, false)), (true, 0.25, false));
        assert_eq!(parse_prefs(&prefs_text(false, 1.5, true)), (false, 1.5, true));
        assert_eq!(parse_prefs(""), (false, 1.0, true));
        assert_eq!(parse_prefs("1 0.50"), (true, 0.5, true), "an older client's two settings");
        assert_eq!(parse_prefs("x NaN y"), (false, 1.0, true));
        assert_eq!(parse_prefs("0 99 1").1, 1.5);
    }

    #[test]
    fn volume_steps_clamp_and_mute_silences_gain() {
        let mut a = stub_audio();
        assert!((a.effective_gain() - MASTER_VOLUME).abs() < 1e-6);
        a.toggle_mute();
        assert_eq!(a.effective_gain(), 0.0);
        // Raising volume unmutes automatically and steps cleanly by 0.25.
        a.step_volume(0.25);
        assert!(!a.muted);
        assert!((a.volume - 1.25).abs() < 1e-6);
        a.step_volume(10.0);
        assert!((a.volume - 1.5).abs() < 1e-6);
        a.step_volume(-10.0);
        assert_eq!(a.volume, 0.0);
        assert_eq!(a.effective_gain(), 0.0);
    }
}
