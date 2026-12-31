//! Antediluvia — networked Bevy client (3D, WoW-Classic-style presentation).
//!
//! This is a *thin* client: it holds no game logic. It connects to the
//! authoritative server, sends input intents (`Move`/`Attack`/`Cast`), and
//! renders whatever entities the server reports in its per-tick snapshots.
//! All movement, AI, combat and progression happen server-side.
//!
//! Presentation: third-person orbit camera (right-drag to rotate, scroll to
//! zoom), rigged & animated glTF characters (KayKit CC0 packs — adventurers
//! for players/NPCs, skeletons for enemies) with an Idle/Run/Attack animation
//! state machine, low-poly environment, floating health bars, an inn ring at
//! the zone entry, and a class action bar (keys 1/2) once a class is chosen.
//!
//! The server world is top-down 2D; it maps into 3D as (x, height, y).
//!
//! Usage: antediluvia-client-bevy <account-id> [name] [ws-url]
//!   defaults: url="ws://127.0.0.1:8787"; no name opens the character builder
//!   for a new account (the macOS launcher passes only the account id).

mod account;
mod atmosphere;
mod beta;
mod bgfield;
mod castbar;
mod chatcmd;
mod partyframes;
mod fct;
mod nameplates;
mod targeting;
mod crowd;
mod track_ui;
mod touch;
mod audio;
mod marks;
mod music;
mod ambient;
mod creaturegen;
mod dressing;
mod shots;
mod fonts;
mod skydome;
mod face;
mod formations;
mod beastgrafts;
mod mobmodels;
mod look;
mod equipment;
mod grass;
// Embedded single-player. Native-only: it owns an OS thread and paces itself
// with `Instant`/`thread::sleep`, none of which exist in a browser. The wasm
// build always talks to the hosted server.
#[cfg(not(target_arch = "wasm32"))]
mod local;
mod link;

/// Local player's visual jump arc (v0.5.0): height offset over time.
#[derive(Resource, Default)]
struct PlayerJump { start: Option<f32> }
mod net;
mod perf;
mod gesture;
mod options;
mod predict;
mod propgen;
mod lighting;
mod menu;
mod terrain;
mod terrain_material;
mod ui;
mod variety;
mod village;
mod vfx;
mod itemicon;
mod nodes;
mod figures;
mod dungeon;
mod win;

use atmosphere::{act_mood, update_atmosphere, Sun};
use audio::{ambient_system, init_audio_assets, one_shot, AudioAssets, Pool};
use equipment::{apply_loadouts, init_equip_assets, Loadout};
use antediluvia_protocol::{
    Act, CharacterSheet, Class, ClientMsg, DevCmd, EntityKind, EntityState, EventKind, ServerMsg,
};
use terrain::{build_terrain_mesh, terrain_height};
use ui::{spawn_ui, update_action_tips, update_banner, update_target_frame, update_ui_frames, update_ui_panels, Cooldowns};
use variety::{
    apply_tints, attach_species_parts, formation_color, species_parts_seed, species_stretch,
    species_variation, SpeciesParts, TintCache, TintRig,
};
use vfx::{init_vfx, pulse_inn_ring, spawn_burst, update_vfx, InnRing, VfxAssets};
use bevy::gltf::GltfAssetLabel;
use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::prelude::*;
use net::{start_network, NetRx, NetTx};
use std::collections::{HashMap, HashSet, VecDeque};
use std::f32::consts::FRAC_PI_2;
use std::time::Duration;

/// Where this client connects and who it logs in as, resolved before Bevy
/// starts. Native takes it from argv; the browser takes it from the host page.
///
/// `account_id` is an opaque per-player id: `local-<uuid>` from the macOS
/// launcher (`scripts/app/launcher.sh`), `web_<hex>` from browser storage.
/// It goes over the wire in the protocol's `apple_id` field, a historical
/// name kept for compatibility; there is no Sign in with Apple.
struct LaunchConfig {
    account_id: String,
    url: String,
    character_name: Option<String>,
}

const DEFAULT_URL: &str = "ws://127.0.0.1:8787";

/// Native: `antediluvia-client-bevy <account-id> [name] [ws-url]` — after the
/// account id, an argument that looks like a URL is treated as one, otherwise
/// as a character name (test tooling; players use the builder).
#[cfg(not(target_arch = "wasm32"))]
fn launch_config() -> LaunchConfig {
    let mut args = std::env::args().skip(1);
    let account_id = args.next().unwrap_or_else(|| "local_user_1".into());
    let url_or_name = args.next().unwrap_or_else(|| DEFAULT_URL.into());
    let (character_name, url) = if is_ws_url(&url_or_name) {
        (None, url_or_name)
    } else {
        (Some(url_or_name), args.next().unwrap_or_else(|| DEFAULT_URL.into()))
    };
    LaunchConfig { account_id, url, character_name }
}

/// Browser: there is no argv. The server comes from `window.ANTEDILUVIA_SERVER`
/// if the host page set one, else a `?server=` query parameter, else the page's
/// own origin with the `/ws` path — so a page served over https automatically
/// dials `wss://`, which is the only scheme browsers permit from a secure page.
#[cfg(target_arch = "wasm32")]
fn launch_config() -> LaunchConfig {
    use wasm_bindgen::JsValue;

    let window = web_sys::window();
    // `?server=` and `?name=` are test hooks (the browser gate, local play),
    // honoured only on a page served from this machine. On the public page a
    // shared link must not be able to point the client at another server: the
    // account id is the player's only credential, and that server could log in
    // with it.
    let local_page = window
        .as_ref()
        .and_then(|w| w.location().hostname().ok())
        .is_some_and(|h| h == "localhost" || h == "127.0.0.1" || h == "[::1]");
    let query = |key: &str| -> Option<String> {
        if !local_page {
            return None;
        }
        let search = window.as_ref()?.location().search().ok()?;
        let params = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
        params.get(key).filter(|v| !v.is_empty())
    };

    // A global on the host page wins: it lets the page pick the shard without
    // exposing it in a shareable, editable URL.
    let global = window
        .as_ref()
        .and_then(|w| {
            js_sys::Reflect::get(&JsValue::from(w.clone()), &JsValue::from_str("ANTEDILUVIA_SERVER")).ok()
        })
        .and_then(|v| v.as_string())
        .filter(|v| !v.is_empty());

    let url = global
        .or_else(|| query("server").filter(|v| is_ws_url(v)))
        .or_else(|| {
            let loc = window.as_ref()?.location();
            let host = loc.host().ok()?;
            let scheme = if loc.protocol().ok()?.starts_with("https") { "wss" } else { "ws" };
            Some(format!("{scheme}://{host}/ws"))
        })
        .unwrap_or_else(|| DEFAULT_URL.into());

    let character_name = query("name");
    // Identity: a random per-browser account id kept in localStorage, so a
    // returning player keeps their character. It is the only credential, so a
    // new id carries 128 random bits. Ids stored by older builds (`web_` + 8
    // hex) are kept as they are, so nobody loses a character.
    let fresh = || {
        let mut b = [0u8; 16];
        if getrandom::fill(&mut b).is_err() {
            for x in b.iter_mut() {
                *x = (js_sys::Math::random() * 256.0) as u8;
            }
        }
        format!("web_{}", b.iter().map(|x| format!("{x:02x}")).collect::<String>())
    };
    let account_id = match window.as_ref().and_then(|w| w.local_storage().ok().flatten()) {
        Some(store) => match store.get_item("antediluvia_id") {
            Ok(Some(id)) if !id.is_empty() => id,
            _ => {
                let id = fresh();
                let _ = store.set_item("antediluvia_id", &id);
                id
            }
        },
        // Site data blocked: a session-only id. Never a shared fallback id,
        // which would put every such player on one account.
        None => fresh(),
    };

    LaunchConfig { account_id, url, character_name }
}

fn is_ws_url(s: &str) -> bool {
    s.starts_with("ws://") || s.starts_with("wss://")
}

fn main() {
    // Bevy's glTF loader waits for its textures by ticking the task pool on
    // the same thread, which can start another glTF load on top of it. With
    // many models loading at once those nest (five deep in the crash report of
    // 2026-11-23) and overflow the default 2 MB worker stack. std reads this
    // variable the first time it spawns a thread, so it must be set here.
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var_os("RUST_MIN_STACK").is_none() {
        std::env::set_var("RUST_MIN_STACK", "16777216");
    }
    // Art-review mode: a minimal app that renders nothing but the procedural
    // prop grid. It deliberately shares none of the gameplay systems — those
    // expect a live world and network resources this mode never creates.
    if std::env::var("ANTEDILUVIA_PROPSHEET").is_ok() {
        App::new()
            .add_plugins(DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Antediluvia - procedural prop sheet".into(),
                    resolution: (1600.0, 900.0).into(),
                    ..default()
                }),
                ..default()
            }))
            .insert_resource(ClearColor(Color::srgb(0.45, 0.62, 0.82)))
            .insert_resource(AmbientLight { color: Color::WHITE, brightness: 400.0 })
            .add_systems(
                Startup,
                |mut c: Commands,
                 mut m: ResMut<Assets<Mesh>>,
                 mut mat: ResMut<Assets<StandardMaterial>>| {
                    propgen::spawn_contact_sheet(&mut c, &mut m, &mut mat);
                },
            )
            .run();
        return;
    }

    // Same art-review contract as the prop sheet above, for creature bodies.
    // With ANTEDILUVIA_BEASTSHEET_OUT=<png> it renders off-screen (no window,
    // no focus change) and writes the image — safe to run while someone is
    // using the machine.
    // The same off-screen path serves every review sheet: generated beasts,
    // character looks, procedural props, landforms and real bestiary species.
    let offscreen = [
        ("ANTEDILUVIA_BEASTSHEET_OUT", 0u8),
        ("ANTEDILUVIA_CHARSHEET_OUT", 1),
        ("ANTEDILUVIA_PROPSHEET_OUT", 2),
        ("ANTEDILUVIA_LANDSHEET_OUT", 3),
        ("ANTEDILUVIA_SPECIESSHEET_OUT", 4),
        ("ANTEDILUVIA_STORYSHEET_OUT", 5),
    ]
    .iter()
    .find_map(|(k, kind)| std::env::var(k).ok().map(|o| (o, *kind)));
    if let Some((out, sheet)) = offscreen {
        use bevy::render::camera::RenderTarget;
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
        use bevy::render::view::screenshot::{save_to_disk, Screenshot};
        use bevy::winit::WinitPlugin;
        App::new()
            .add_plugins(
                DefaultPlugins
                    .set(WindowPlugin {
                        primary_window: None,
                        exit_condition: bevy::window::ExitCondition::DontExit,
                        close_when_requested: false,
                    })
                    .disable::<WinitPlugin>(),
            )
            .add_plugins(bevy::app::ScheduleRunnerPlugin::run_loop(std::time::Duration::from_millis(16)))
            .insert_resource(AmbientLight { color: Color::WHITE, brightness: 400.0 })
            .insert_resource(TintCache::default())
            .insert_resource(face::RestyledFaces::default())
            .insert_resource(look::apply::LookAssets::default())
            .add_systems(PreStartup, init_equip_assets)
            .add_systems(PreUpdate, (apply_loadouts, look::apply::apply_looks))
            .add_systems(Update, (apply_tints, face::restyle_faces))
            .add_systems(
                Startup,
                move |mut c: Commands,
                 mut m: ResMut<Assets<Mesh>>,
                 mut mat: ResMut<Assets<StandardMaterial>>,
                 mut images: ResMut<Assets<Image>>,
                 server: Res<AssetServer>| {
                    match sheet {
                        1 => spawn_character_sheet(&mut c, &mut m, &mut mat, &server),
                        2 => propgen::spawn_contact_sheet(&mut c, &mut m, &mut mat),
                        3 => formations::spawn_land_sheet(&mut c, &mut m, &mut mat),
                        4 => mobmodels::spawn_species_sheet(&mut c, &mut m, &mut mat),
                        5 => figures::spawn_sheet(&mut c, &mut m, &mut mat, &server),
                        _ => creaturegen::spawn_beast_sheet(&mut c, &mut m, &mut mat),
                    }
                    let size = Extent3d { width: 1600, height: 900, ..default() };
                    let mut img = Image::new_fill(
                        size,
                        TextureDimension::D2,
                        &[115, 158, 209, 255],
                        TextureFormat::Rgba8UnormSrgb,
                        bevy::render::render_asset::RenderAssetUsages::default(),
                    );
                    img.texture_descriptor.usage =
                        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC | TextureUsages::RENDER_ATTACHMENT;
                    c.insert_resource(OffscreenTarget(images.add(img)));
                },
            )
            .add_systems(
                Update,
                move |mut c: Commands,
                      target: Res<OffscreenTarget>,
                      mut cams: Query<&mut Camera, With<Camera3d>>,
                      mut frame: Local<u32>,
                      mut exit: EventWriter<AppExit>| {
                    *frame += 1;
                    for mut cam in &mut cams {
                        cam.target = RenderTarget::Image(target.0.clone());
                        cam.clear_color = ClearColorConfig::Custom(Color::srgb(0.45, 0.62, 0.82));
                    }
                    if *frame == 240 {
                        c.spawn(Screenshot::image(target.0.clone())).observe(save_to_disk(out.clone()));
                    }
                    if *frame == 330 {
                        exit.send(AppExit::Success);
                    }
                },
            )
            .run();
        return;
    }
    if std::env::var("ANTEDILUVIA_BEASTSHEET").is_ok() {
        App::new()
            .add_plugins(DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Antediluvia - procedural beast sheet".into(),
                    resolution: (1600.0, 900.0).into(),
                    ..default()
                }),
                ..default()
            }))
            .insert_resource(ClearColor(Color::srgb(0.45, 0.62, 0.82)))
            .insert_resource(AmbientLight { color: Color::WHITE, brightness: 400.0 })
            .add_systems(
                Startup,
                |mut c: Commands,
                 mut m: ResMut<Assets<Mesh>>,
                 mut mat: ResMut<Assets<StandardMaterial>>| {
                    creaturegen::spawn_beast_sheet(&mut c, &mut m, &mut mat);
                },
            )
            .run();
        return;
    }

    let LaunchConfig { account_id, url, character_name } = launch_config();

    // Start the network thread before the app so login is already in flight.
    let display_name = character_name.clone().unwrap_or_else(|| account_id.clone());
    let account_id_for_session = account_id.clone();

    #[cfg(not(target_arch = "wasm32"))]
    let (tx, rx) = if url == "local" || std::env::var("ANTEDILUVIA_LOCAL").is_ok() {
        // Embedded single-player: run the World in-process.
        // A default character is used unless one is created in the builder.
        net::set_link(net::Link::Open);
        local::start_local(display_name.clone(), None)
    } else {
        start_network(url, account_id, character_name)
    };
    // The browser has no in-process server to fall back to.
    #[cfg(target_arch = "wasm32")]
    let (tx, rx) = start_network(url, account_id, character_name);

    // Asset root: ANTEDILUVIA_ASSETS env override (app bundle), else the
    // workspace-level assets/ dir, independent of cwd.
    // In the browser this is a URL path relative to the hosting page, not a
    // filesystem path — Bevy fetches assets over HTTP. Stated explicitly
    // because the native branch below relies on `canonicalize`, which has no
    // meaning in wasm and would only fall back here by accident.
    #[cfg(target_arch = "wasm32")]
    let assets_dir = "assets".to_string();

    #[cfg(not(target_arch = "wasm32"))]
    let assets_dir = std::env::var("ANTEDILUVIA_ASSETS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"))
        .canonicalize()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "assets".into());

    #[allow(unused_mut)]
    let mut plugins = DefaultPlugins
                .set(AssetPlugin {
                    file_path: assets_dir,
                    // Bevy probes for a sidecar "<asset>.meta" before every
                    // load. Over HTTP that 404s, and a static host answers a
                    // 404 with an HTML error page — which Bevy then tries to
                    // parse as meta, failing every single asset load. We ship
                    // no .meta files, so skip the probe entirely.
                    meta_check: bevy::asset::AssetMetaCheck::Never,
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Antediluvia".into(),
                        resolution: (1600.0, 900.0).into(),
                        resizable: true,
                        // In the browser the canvas must follow the viewport,
                        // otherwise the render target stays at the fixed
                        // resolution above and the page just scales it — a
                        // blurry image with mouse picking that misses.
                        #[cfg(target_arch = "wasm32")]
                        fit_canvas_to_parent: true,
                        // Browsers reserve Ctrl/Cmd+W, F5 and friends; letting
                        // the game swallow them traps or surprises the player.
                        #[cfg(target_arch = "wasm32")]
                        prevent_default_event_handling: false,
                        ..default()
                    }),
                    ..default()
                });
    #[cfg(not(target_arch = "wasm32"))]
    if shots::enabled() {
        plugins = plugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: bevy::window::ExitCondition::DontExit,
                close_when_requested: false,
            })
            .disable::<bevy::winit::WinitPlugin>();
    }

    App::new()
        .add_plugins(plugins)
        .add_plugins(fonts::FontsPlugin)
        .add_plugins(shots::ShotsPlugin)
        .add_plugins(perf::PerfPlugin)
        .add_plugins(win::WinPlugin)
        .add_plugins(options::OptionsPlugin)
        .add_plugins(bgfield::BgFieldPlugin)
        .add_plugins(beta::BetaPlugin)
        .add_plugins(terrain_material::TerrainMaterialPlugin)
        .init_resource::<lighting::EnvMaps>()
        .init_resource::<music::Conductor>()
        .init_resource::<predict::Predictor>()
        .add_systems(Update, (lighting::apply_env_map, lighting::drift_ripples))
        // Sky.
        .insert_resource(ClearColor(Color::srgb(0.45, 0.62, 0.82)))
        .insert_resource(AmbientLight { color: Color::WHITE, brightness: 300.0 })
        // Higher-resolution shadow atlas for crisp, modern-looking shadows.
        .insert_resource(bevy::pbr::DirectionalLightShadowMap { size: 2048 })
        .insert_resource(tx)
        // Before everything else, so a scripted key press is news to all.
        .add_systems(PreUpdate, dev_autocmd.after(bevy::input::InputSystem))
        .insert_resource(AutoCmd {
            held: Vec::new(),
            cmds: std::env::var("ANTEDILUVIA_AUTOCMD")
                .map(|v| v.split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
                .unwrap_or_default(),
            next_at: 4.0, // let the zone finish building first
        })
        .insert_non_send_resource(rx)
        .insert_resource(EntityMap::default())
        .insert_resource(Orbit::default())
        .insert_resource(Cooldowns::default())
        .insert_resource(TintCache::default())
        .insert_resource(creaturegen::ProcBodyCache::default())
        .init_resource::<nodes::NodeCache>()
        .init_resource::<figures::FigureCache>()
        .insert_resource(face::RestyledFaces::default())
        .insert_resource(look::apply::LookAssets::default())
        .add_systems(Update, (face::restyle_faces, nameplates::update_name_labels, grass::update_far_grass))
        .insert_resource(grass::FarGrass::default())
        // Systems that graft children onto (or insert into) rig entities found
        // by query. In Update they could queue work on an entity the snapshot
        // system despawns in the same frame -> "entity does not exist" panic
        // (caught by the headless browser gate). PreUpdate's commands flush
        // before Update runs, so they only ever touch live entities.
        .add_systems(
            PreUpdate,
            (apply_loadouts, apply_tints, attach_species_parts, nodes::build, figures::build, creaturegen::build_proc_bodies, look::apply::apply_looks),
        )
        .insert_resource(PlayerJump::default())
        .insert_resource(LeftDrag::default())
        .insert_resource(PropColliders::default())
        .insert_resource(Session {
            name: display_name,
            account_id: account_id_for_session,
            ..default()
        })
        .insert_resource(menu::MenuOpen::default())
        .insert_resource(touch::TouchMode::default())
        .insert_resource(touch::TouchMove::default())
        .insert_resource(touch::TouchLookDelta::default())
        .insert_resource(touch::TouchSlots::default())
        .insert_resource(touch::TouchButtons::default())
        .add_event::<CombatEvt>()
        .add_systems(Startup, castbar::spawn_cast_bar)
        .add_systems(Update, castbar::update_cast_bar)
        // Action bar (UI-05/10/12) and the HUD fit for small screens.
        .add_systems(
            Update,
            (
                ui::bar_clicks,
                ui::update_bar_state,
                ui::fit_hud,
                targeting::tab_key,
                // After every way the target can change this frame (B2-4).
                targeting::sync_target.after(targeting::tab_key).after(mouse_click_attack).after(receive_from_server),
                menu::menu_scroll,
                partyframes::update,
            ),
        )
        .init_resource::<fct::FctQueue>()
        .add_systems(Update, (fct::spawn_labels, fct::update_labels).chain())
        .add_systems(Update, crowd::log_crowd)
        .add_systems(Startup, (setup, init_vfx, init_equip_assets, init_audio_assets, grass::init_grass, ambient::init_ambient, touch::touch_startup))
        .add_systems(
            Update,
            (
                receive_from_server,
                send_input,
                // After the window hotkeys and the menu: an Escape that
                // cancels the chat line must not also close a window or open
                // the menu in the same frame (they still see chat as active).
                chat_input.after(menu::menu_toggle),
                orbit_camera,
                mouse_click_attack,
                sync_prop_colliders,
                drain_scenery_queue,
                face_billboards,
                attach_rigs,
                (animate_movement, gesture::act.after(animate_movement).after(apply_combat_events), gesture::asides.after(chat_input)),
                trigger_attack_anim,
                look::builder::builder_screen.after(orbit_camera),
                link::panel.before(look::builder::builder_screen).before(menu::menu_toggle),
                dev_console,
                menu::menu_toggle,
                menu::menu_buttons,
                menu::menu_hover,
            ),
        )
        .add_systems(
            Update,
            (
                apply_combat_events,
                update_vfx,
                pulse_inn_ring,
                update_ui_frames,
                update_action_tips,
                (update_target_frame, ui::update_target_of),
                update_banner,
                update_ui_panels,
                (update_atmosphere, skydome::update_sky, dungeon::gloom.after(update_atmosphere).after(skydome::update_sky).after(lighting::apply_env_map)),
                grass::update_grass,
                grass::sway_grass,
                ambient::update_ambient_critters,
                ambient::animate_ambient_critters,
                ambient::update_ambient_particles,
                ambient::animate_ambient_particles,
                animate_water,
                player_jump,
                (ambient_system, music::conduct.after(receive_from_server)),
                creaturegen::animate_proc_gait,
                smooth_motion,
            ),
        )
        .add_systems(Update, update_hit_flinch.after(smooth_motion))
        .add_systems(
            Update,
            (
                // Touch first: it feeds TouchMove / TouchLookDelta to input and
                // camera systems. Inert on desktop.
                touch::touch_input.before(send_input).before(orbit_camera),
                ui::toggle_hud_for_builder,
                touch::touch_layout.after(ui::toggle_hud_for_builder),
                touch::overlay_poll,
                look::builder::scroll_builder_rows,
                spawn_heal_vfx.after(receive_from_server),
                (dungeon::swap_scenery, dungeon::draw_rings).chain().after(receive_from_server),
            ),
        )
        .run();
}

// ─── Components / resources ──────────────────────────────────────────────────

/// A server-owned entity mirrored into the Bevy world. Holds the server id.
#[derive(Component)]
struct ServerEnt(u64);

/// The local player's entity (the one whose server id matches our own).
/// `pub(crate)` so the ambient life pipeline (`ambient.rs`) can find the
/// player without going through the snapshot system.
#[derive(Component)]
pub(crate) struct PlayerTag;

#[derive(Component)]
pub(crate) struct MainCamera;

// (HudText / ActionBarText markers replaced by ui.rs components.)

/// A node that should always face the camera (health-bar holders).
#[derive(Component)]
struct Billboard;

/// Where the server last put this entity (10 Hz); the render transform eases
/// toward it every frame so movement stays smooth between snapshots.
#[derive(Component)]
#[require(Glide)]
struct NetTarget {
    pos: Vec3,
    rot: f32,
}

/// The straight, even stride between two snapshots. Easing toward the newest
/// spot instead made everybody surge and brake ten times a second.
#[derive(Component, Default)]
struct Glide {
    from: Vec3,
    to: Vec3,
    start: f32,
    secs: f32,
}

impl Glide {
    /// A new spot at `now`; `here` is where the body is drawn.
    fn aim(&mut self, now: f32, here: Vec3, to: Vec3) {
        if to.distance_squared(self.to) < 1e-4 && self.secs > 0.0 {
            return;
        }
        // The next stride most likely takes as long as the last one did. After
        // a rest there is no telling, so assume the common ten a second.
        let gap = now - self.start;
        self.secs = if self.secs > 0.0 && gap < 0.55 { gap.max(0.08) * 1.08 } else { 0.11 };
        // Carry on from where the old stride is by now, not from last frame's
        // spot, or every snapshot would cost a frame's walk.
        let from = if self.start > 0.0 && here.distance_squared(self.to) < 200.0 * 200.0 { self.at(now) } else { here };
        *self = Self { from, to, start: now, secs: self.secs };
    }

    fn at(&self, now: f32) -> Vec3 {
        self.from.lerp(self.to, ((now - self.start) / self.secs.max(1e-3)).clamp(0.0, 1.0))
    }
}

/// On the SceneRoot entity of a character: the animation clips this rig uses.
/// `attach_rigs` finds this by walking up from the scene's `AnimationPlayer`.
#[derive(Component, Clone)]
struct RigClips {
    idle: Handle<AnimationClip>,
    run: Handle<AnimationClip>,
    attack: Handle<AnimationClip>,
    death: Handle<AnimationClip>,
    hit: Option<Handle<AnimationClip>>,
    cast: Option<Handle<AnimationClip>>,
}

/// Short procedural hit-reaction impulse applied to an entity's model child on
/// `EventKind::Hit` (B2-6): gives instant visual feedback on every entity,
/// including wildlife and procedurally generated creatures without a hit clip.
#[derive(Component)]
struct HitFlinch {
    started: f32,
}

const FLINCH_SECS: f32 = 0.22;

/// Pure recoil curve for [`HitFlinch`]: returns `(pitch_rad, scale_mul)`.
/// Peaks fast at ~25% of [`FLINCH_SECS`] then eases back to neutral.
fn flinch_curve(elapsed: f32) -> (f32, Vec3) {
    if elapsed <= 0.0 || elapsed >= FLINCH_SECS {
        return (0.0, Vec3::ONE);
    }
    let t = elapsed / FLINCH_SECS;
    let env = if t < 0.25 {
        t / 0.25
    } else {
        1.0 - (t - 0.25) / 0.75
    };
    let pitch = -0.22 * env;
    let squash = Vec3::new(1.0 + 0.08 * env, 1.0 - 0.08 * env, 1.0 + 0.08 * env);
    (pitch, squash)
}

/// Optional `(hit, cast)` glTF animation indices for a rig asset (B2-6).
fn extra_clips(file: &str) -> (Option<usize>, Option<usize>) {
    if file.starts_with("models/characters/") {
        // KayKit Adventurers: 34 = Hit_A, 62 = Spellcast_Shoot.
        (Some(34), Some(62))
    } else if file.starts_with("models/enemies/Skeleton_") {
        // KayKit Skeletons: 38 = Hit_A, 77 = Spellcast_Shoot.
        (Some(38), Some(77))
    } else if file.starts_with("models/humanoids/") {
        // Quaternius Ultimate Animated Characters: 6 = RecieveHit.
        (Some(6), None)
    } else {
        (None, None)
    }
}

/// A `ServerMsg::Event` forwarded out of the network drain for the animation
/// systems (remote swings, casts, hits, deaths).
#[derive(Event)]
struct CombatEvt {
    kind: EventKind,
    src: u64,
    dst: Option<u64>,
}

/// Added to the SceneRoot entity once its `AnimationPlayer` is wired up:
/// graph node indices plus the entity that owns the `AnimationPlayer`.
#[derive(Component)]
struct RigAnim {
    player: Entity,
    idle: AnimationNodeIndex,
    run: AnimationNodeIndex,
    attack: AnimationNodeIndex,
    death: AnimationNodeIndex,
    hit: Option<AnimationNodeIndex>,
    cast: Option<AnimationNodeIndex>,
}

/// On a character's root: movement-derived animation state. `rig` points at
/// the SceneRoot entity (which carries `RigClips`/`RigAnim`).
#[derive(Component)]
struct Mover {
    rig: Entity,
    last: Vec3,
    moving: bool,
    /// While `time.elapsed_secs()` is below this, an attack one-shot owns the rig.
    attack_until: f32,
    was_attacking: bool,
    /// Lying where it fell, until it has health again.
    down: bool,
    /// Sitting: when the seated pose takes over from sitting down.
    sit: Option<f32>,
    /// The one-shot is an emote: a step ends it.
    emoting: bool,
}

impl Mover {
    fn new(rig: Entity, last: Vec3) -> Self {
        Self { rig, last, moving: false, attack_until: 0.0, was_attacking: false, down: false, sit: None, emoting: false }
    }
}

/// Per-server-entity bookkeeping: scene root (translation only), the rotating
/// model node, and the health-bar fill node.
struct Mirrored {
    root: Entity,
    model: Option<Entity>,
    bar_fill: Option<Entity>,
    /// Holder of the overhead health bar, hidden while unhurt.
    bar: Option<Entity>,
    bar_shown: std::sync::atomic::AtomicBool,
    /// Spawned wolf scene while the player is mounted (C06).
    mount_model: Option<Entity>,
    /// While `time.elapsed_secs()` is below this, the entity is playing its
    /// death animation — keep the corpse visible even if it left the snapshot.
    dying_until: f32,
    /// Crowd LOD of another player: `Some(true)` = shared block figure,
    /// `Some(false)` = full rig. `None` for everything else.
    lod_cheap: Option<bool>,
}

#[derive(Resource, Default)]
struct EntityMap(HashMap<u64, Mirrored>);

#[derive(Resource)]
pub struct Session {
    pub name: String,
    pub my_id: Option<u64>,
    pub class: Option<Class>,
    /// Act whose terrain is currently built (server world is flat; this only
    /// drives presentation).
    pub act: Act,
    /// Full character sheet from the server (replaces old `hud` string).
    pub sheet: Option<CharacterSheet>,
    /// Rolling chat / notice log (last `CHAT_KEEP` lines kept).
    pub chat_log: VecDeque<String>,
    /// Lines ever pushed into `chat_log`: lets the scrolled-back chat stay
    /// put while new lines arrive (the log itself drops its oldest).
    pub chat_total: u64,
    /// Current text being typed (Enter-to-chat).
    pub chat_input: String,
    /// True while the chat input bar is focused.
    pub chat_active: bool,
    /// 0.0 to 1.0 time of day (driven by server).
    pub time_of_day: f32,
    /// Nearest hostile within engage range: (display name, hp, max hp).
    pub target: Option<(String, i32, i32)>,
    /// Entity id of the current target (for targeted actions like Tame).
    pub target_id: Option<u64>,
    /// Living enemies near the player, nearest first (Tab / click targeting).
    pub enemies: Vec<targeting::Cand>,
    /// Big centered announcement (text, seconds remaining).
    pub banner: Option<(String, f32)>,
    /// Account id this session logs in with (C13 re-login from builder);
    /// see `LaunchConfig`.
    pub account_id: String,
    /// Why the server refused a login made outside the builder (shown by
    /// `beta::update_status`; cleared on Welcome).
    pub login_error: Option<String>,
    /// Character-builder state; `Some` while the create screen is up (C13).
    pub builder: Option<Builder>,
    /// Account has dev rights (server-advised, C14).
    pub is_dev: bool,
    /// Dev console: `Some(input)` while open (backquote toggles).
    pub dev_input: Option<String>,
    /// Current party roster (P1); empty = not in a party.
    pub party: Vec<String>,
    /// The other members with health from the latest snapshot (B2-5).
    pub party_view: Vec<partyframes::Member>,
    /// Ability cooldowns as told by the server (B03): id -> (start, end) in
    /// client seconds. Drives the action-bar sweep.
    pub ability_cd: std::collections::HashMap<String, (f32, f32)>,
    /// Global cooldown window (start, end).
    pub gcd: (f32, f32),
    /// Cast in progress: (ability id, start, end).
    pub cast: Option<(String, f32, f32)>,
    /// Server entity ids that just received a heal this frame (for `vfx.heal` bursts).
    pub heal_vfx: Vec<u64>,
    /// Circles a boss is drawing on the floor, for `dungeon::draw_rings`.
    pub teles: Vec<dungeon::Tele>,
    /// Codes and sign-in (`link`).
    pub link: link::LinkState,
    /// Who the target is busy with: (entity, name, health 0..1, foe).
    pub target_of: Option<(u64, String, f32, bool)>,
    /// What chat lines asked of the client itself (`gesture::asides`).
    pub asides: Vec<gesture::Aside>,
}

pub use look::builder::Builder;

impl Session {
    /// Login accepted: adopt the character the server sent. Until now `name`
    /// held whatever the launcher passed (usually the account id); own
    /// whispers are recognised by it, so it must become the real name.
    pub fn on_welcome(&mut self, entity_id: u64, character: &CharacterSheet, is_dev: bool) {
        self.is_dev = is_dev;
        self.my_id = Some(entity_id);
        self.class = character.class;
        self.builder = None;
        self.login_error = None;
        self.name = character.name.clone();
    }

    /// A text field owns the keyboard: chat line, dev console or the
    /// character builder's name. Game keys (move, talk, mount, tame, bar)
    /// must not fire while this is true.
    pub fn typing(&self) -> bool {
        self.chat_active || self.dev_input.is_some() || self.builder.is_some() || self.link.open
    }
}

impl Default for Session {
    fn default() -> Self {
        Self {
            name: String::new(),
            my_id: None,
            class: None,
            act: Act::Eden,
            sheet: None,
            chat_log: VecDeque::with_capacity(24),
            chat_total: 0,
            chat_input: String::new(),
            chat_active: false,
            time_of_day: 0.5,
            target: None,
            target_id: None,
            enemies: Vec::new(),
            account_id: String::new(),
            login_error: None,
            is_dev: false,
            dev_input: None,
            banner: None,
            builder: None,
            party: Vec::new(),
            party_view: Vec::new(),
            ability_cd: std::collections::HashMap::new(),
            gcd: (0.0, 0.0),
            cast: None,
            heal_vfx: Vec::new(),
            teles: Vec::new(),
            link: Default::default(),
            target_of: None,
            asides: Vec::new(),
        }
    }
}

/// Marker on the act's terrain mesh entity (rebuilt on zone travel).
#[derive(Component)]
pub struct Terrain;

/// Water surface — animated with a gentle vertical swell for life.
#[derive(Component)]
struct WaterPlane { level: f32 }

/// Bob the water surface so it reads as a living body, not a static pane.
fn animate_water(time: Res<Time>, mut q: Query<(&WaterPlane, &mut Transform)>) {
    let t = time.elapsed_secs();
    for (w, mut tf) in &mut q {
        tf.translation.y = w.level + (t * 0.6).sin() * 1.2;
    }
}

/// Third-person orbit camera state (WoW-style).
#[derive(Resource)]
struct Orbit {
    yaw: f32,
    pitch: f32,
    dist: f32,
}

impl Default for Orbit {
    fn default() -> Self {
        Self { yaw: 0.0, pitch: 0.36, dist: 540.0 }
    }
}

/// Cached meshes + materials for the non-character environment pieces.
#[derive(Resource)]
struct RenderAssets {
    bar: Handle<Mesh>,
    m_bar_bg: Handle<StandardMaterial>,
    m_bar_hp: Handle<StandardMaterial>,
    m_bar_foe: Handle<StandardMaterial>,
    /// C15 crowd LOD: shared capsule impostor for far players.
    lod_capsule: Handle<Mesh>,
    /// One material per skin tone; distant players index in by entity id.
    m_lod: Vec<Handle<StandardMaterial>>,
}

/// Players farther than this from the local player are block figures with no
/// rig, animation, or nameplate (C15).
const RIG_LOD_RADIUS: f32 = 350.0;
/// Most other players drawn as full rigs at once. Every rig is a skinned
/// mesh with its own look meshes, so a crowd standing on one spot must not
/// turn into hundreds of them; the rest stay block figures however near.
const MAX_PLAYER_RIGS: usize = 40;

/// Should a player's stand-in change? `cheap` is what it is now, `dist` its
/// distance from the local player, `rigs` how many other players are full
/// rigs right now. Returns the new `cheap` when it must be respawned.
///
/// The choice used to be made once, when the entity first appeared: a player
/// who arrived from afar stayed a block figure while standing next to you
/// (seen in the 200-bot run of 2026-11-23). Promotion and demotion use
/// different radii so someone pacing along the boundary does not flicker.
fn lod_swap(cheap: bool, dist: f32, rigs: usize) -> Option<bool> {
    if cheap && dist < RIG_LOD_RADIUS * 0.8 && rigs < MAX_PLAYER_RIGS {
        Some(false)
    } else if !cheap && dist > RIG_LOD_RADIUS * 1.25 {
        Some(true)
    } else {
        None
    }
}

/// Stand-in for a player seen for the first time.
fn lod_initial(dist: f32, rigs: usize) -> bool {
    dist > RIG_LOD_RADIUS || rigs >= MAX_PLAYER_RIGS
}

#[derive(Resource)]
struct OffscreenTarget(Handle<Image>);

/// Art-review sheet of the player bodies' faces, for `ANTEDILUVIA_CHARSHEET_OUT`.
/// Uses the same rig files, tint and hairstyle grafts as in-game players.
fn spawn_character_sheet(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    server: &AssetServer,
) {
    let envf = |k: &str, d: f32| -> f32 {
        std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
    };
    let spacing = envf("ANTEDILUVIA_CHARSHEET_SPACING", 1.6);
    // Mob review: bull-rig species with their in-game tints, plus a skeleton.
    if std::env::var("ANTEDILUVIA_CHARSHEET_MOBS").is_ok() {
        let mobs: [(&str, &str); 4] = [
            ("models/wildlife/Bull.gltf", "rabid_cave_bear_scavenger"),
            ("models/wildlife/Bull.gltf", "corrupted_mammoth_goliath"),
            ("models/wildlife/Bull.gltf", "aurochs_calf"),
            ("models/enemies/Skeleton_Minion.glb", "raider"),
        ];
        for (i, (f, tag)) in mobs.iter().enumerate() {
            let (hue, light, _) = species_variation(tag);
            let k = if f.contains("Skeleton") { 1.0 } else { 0.8 };
            commands.spawn((
                SceneRoot(server.load(GltfAssetLabel::Scene(0).from_asset(*f))),
                Transform::from_xyz((i as f32 - 1.5) * spacing, 0.0, 0.0).with_scale(Vec3::splat(k)),
                TintRig { hue, light, hair_hue: None },
            ));
        }
    }
    if std::env::var("ANTEDILUVIA_CHARSHEET_MOBS").is_err() {
        // Player looks: the same rigs, colours, faces and grafts as in game.
        look::spawn_look_sheet(commands, meshes, materials, server);
        return;
    }
    let ground = meshes.add(Plane3d::default().mesh().size(40.0, 40.0));
    let gmat = materials.add(StandardMaterial { base_color: Color::srgb(0.30, 0.33, 0.26), ..default() });
    commands.spawn((Mesh3d(ground), MeshMaterial3d(gmat)));
    commands.spawn((
        DirectionalLight { illuminance: 14_000.0, shadows_enabled: true, ..default() },
        Transform::from_xyz(4.0, 8.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let (h, d, look_y) = (
        envf("ANTEDILUVIA_CHARSHEET_CAMH", 2.0),
        envf("ANTEDILUVIA_CHARSHEET_CAMD", 5.5),
        envf("ANTEDILUVIA_CHARSHEET_LOOKY", 1.5),
    );
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, h, d).looking_at(Vec3::new(0.0, look_y, 0.0), Vec3::Y),
    ));
}

/// World scale of a generated creature body (authored ~1 unit tall). Matches
/// the on-screen size of the ~24x Quaternius animal rigs.
const PROC_BODY_SCALE: f32 = 34.0;

/// Height of a character's health bar above the ground.
const BAR_HEIGHT: f32 = 64.0;
const BAR_WIDTH: f32 = 34.0;
/// Bar height over a body `k` times its kind's size.
fn bar_height(k: f32) -> f32 {
    BAR_HEIGHT * k.max(1.0)
}

/// World-units scale for the ~1.8-unit-tall KayKit rigs.
const CHAR_SCALE: f32 = 30.0;
/// Boss ("alpha") enemies render half again as large.
const ALPHA_SCALE: f32 = 45.0;
/// Quaternius character-pack bodies are ~30% taller than the KayKit rigs.
const HUMANOID_SCALE: f32 = 23.0;

/// How long a corpse stays after death. Long enough for Death_A (~1.2 s) to
/// finish before the entity is reclaimed; `attack_until` is held past this so
/// movement never steals the rig back mid-fall.
const CORPSE_LINGER_SECS: f32 = 1.5;

/// Which glTF file + animation indices + scale a snapshot entity renders with.
///
/// Animation indices are stable per pack (verified against the shipped GLBs):
/// adventurers: Idle=36 Running_A=48 1H_slice=1 2H_chop=8 Spellcast_Shoot=62;
/// skeletons:   Idle=40 Running_A=54 1H_slice=2 2H_chop=9 Spellcast_Shoot=77.
fn rig_for(e: &EntityState) -> (&'static str, [usize; 4], f32) {
    const ADV: [usize; 3] = [36, 48, 23]; // idle, run, death
    const SKEL: [usize; 3] = [40, 54, 24];
    match e.kind {
        EntityKind::Player => {
            let (class_file, attack) = match e.tag.as_deref() {
                Some("warrior") => ("models/characters/Barbarian.glb", 8),
                Some("hunter") => ("models/characters/Rogue.glb", 1),
                Some("priest") => ("models/characters/Knight.glb", 62),
                Some("mage") => ("models/characters/Mage.glb", 62),
                // B09 classes use distinct adventurer silhouettes (attack clip:
                // 1 = slice, 8 = chop, 62 = cast).
                Some("wanderer") => ("models/characters/Rogue_Hooded.glb", 1),
                Some("herald") => ("models/characters/Knight.glb", 8),
                Some("warden") => ("models/characters/Barbarian.glb", 62),
                Some("occultist") => ("models/characters/Mage.glb", 62),
                _ => ("models/characters/Knight.glb", 1),
            };
            // Builder appearance (C13): body index overrides the rig model.
            let file = match e.appearance.map(|a| a[0]) {
                Some(1) => "models/characters/Barbarian.glb",
                Some(2) => "models/characters/Rogue.glb",
                Some(3) => "models/characters/Mage.glb",
                Some(0) => "models/characters/Knight.glb",
                _ => class_file,
            };
            (file, [ADV[0], ADV[1], attack, ADV[2]], CHAR_SCALE)
        }
        EntityKind::Npc => {
            // Role-cast bodies: every NPC used to be the same hooded rogue,
            // so the inn read as a row of clones.
            let (file, attack) = match e.name.as_deref().unwrap_or("") {
                "Elder" | "Seer" => ("models/characters/Mage.glb", 62),
                "Innkeeper" | "Jabal" => ("models/characters/Barbarian.glb", 8),
                "Quartermaster" | "Sentinel" => ("models/characters/Knight.glb", 62),
                "Wanderer" => ("models/characters/Rogue.glb", 1),
                _ => ("models/characters/Rogue_Hooded.glb", 1),
            };
            (file, [ADV[0], ADV[1], attack, ADV[2]], CHAR_SCALE)
        }
        EntityKind::Wildlife => {
            // Quaternius Animated Animals. Two clip orderings:
            // herbivores (Alpaca/Bull/Deer): Attack_Headbutt=0 Death=2 Gallop=4 Idle=6
            // predators (Fox/ShibaInu/Wolf): Attack=0 Death=1 Gallop=3 Idle=5
            const HERB: [usize; 4] = [6, 4, 0, 2]; // idle, run, attack, death
            const PRED: [usize; 4] = [5, 3, 0, 1];
            let tag = e.tag.as_deref().unwrap_or("");
            match tag {
                "goat" => ("models/wildlife/Alpaca.gltf", HERB, 22.0),
                "boar" => ("models/wildlife/Bull.gltf", HERB, 26.0),
                "dog" => ("models/wildlife/ShibaInu.gltf", PRED, 20.0),
                "fox" => ("models/wildlife/Fox.gltf", PRED, 20.0),
                "deer" => ("models/wildlife/Deer.gltf", HERB, 24.0),
                // Bestiary species (C03): crude keyword → model mapping.
                t => beast_rig(t).unwrap_or(("models/wildlife/Deer.gltf", HERB, 24.0)),
            }
        }
        _ => {
            let tag = e.tag.as_deref().unwrap_or("");
            // Hostile bestiary beasts used to fall through to the skeleton
            // minions below — a "Cave Bear Brute" rendered as a skeleton.
            if is_bestiary(tag) && creaturegen::named_plan(tag).is_none() {
                if let Some(r) = beast_rig(tag) {
                    return r;
                }
            }
            match figures::body(tag) {
                Some(figures::Body::Folk(f, _)) => return (humanoid_file(f), [2, 8, 13, 0], HUMANOID_SCALE),
                Some(figures::Body::Beast(k, _)) => {
                    if let Some(r) = beast_rig(k) {
                        return r;
                    }
                }
                _ => {}
            }
            // The Omens that walk like men; the beasts are generated bodies.
            match tag {
                "giant_omen" => return ("models/humanoids/Viking_Male.glb", [2, 8, 13, 0], HUMANOID_SCALE),
                "watcher_omen" => return ("models/humanoids/Wizard.glb", [2, 8, 13, 0], HUMANOID_SCALE),
                "shade_omen" => return ("models/humanoids/Ninja_Male.glb", [2, 8, 13, 0], HUMANOID_SCALE),
                _ => {}
            }
            if tag.ends_with("_alpha") {
                return (
                    "models/enemies/Skeleton_Warrior.glb",
                    [SKEL[0], SKEL[1], 9, SKEL[2]],
                    ALPHA_SCALE,
                );
            }
            // Deterministic variety: hash the species tag onto the minion set.
            let h = tag.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
            // Quaternius Ultimate Animated Characters (CC0): Death=0 Idle=2
            // Run=8 SwordSlash=13. Raiders, cultists and the fallen used to
            // be only three skeletons.
            const UAC: [usize; 4] = [2, 8, 13, 0];
            const HUMANOIDS: [&str; 12] = [
                "models/humanoids/Goblin_Male.glb",
                "models/humanoids/Goblin_Female.glb",
                "models/humanoids/Zombie_Male.glb",
                "models/humanoids/Zombie_Female.glb",
                "models/humanoids/Viking_Male.glb",
                "models/humanoids/Viking_Female.glb",
                "models/humanoids/Ninja_Male.glb",
                "models/humanoids/Ninja_Female.glb",
                "models/humanoids/Pirate_Male.glb",
                "models/humanoids/Pirate_Female.glb",
                "models/humanoids/Witch.glb",
                "models/humanoids/Wizard.glb",
            ];
            match h % 15 {
                0 => ("models/enemies/Skeleton_Minion.glb", [SKEL[0], SKEL[1], 2, SKEL[2]], CHAR_SCALE),
                1 => ("models/enemies/Skeleton_Rogue.glb", [SKEL[0], SKEL[1], 2, SKEL[2]], CHAR_SCALE),
                2 => ("models/enemies/Skeleton_Mage.glb", [SKEL[0], SKEL[1], 77, SKEL[2]], CHAR_SCALE),
                n => (HUMANOIDS[(n - 3) as usize], UAC, HUMANOID_SCALE),
            }
        }
    }
}

fn humanoid_file(stem: &str) -> &'static str {
    match stem {
        "Soldier_Male" => "models/humanoids/Soldier_Male.glb",
        "Goblin_Male" => "models/humanoids/Goblin_Male.glb",
        "Knight_Golden_Male" => "models/humanoids/Knight_Golden_Male.glb",
        "Ninja_Male" => "models/humanoids/Ninja_Male.glb",
        "Pirate_Male" => "models/humanoids/Pirate_Male.glb",
        "Viking_Female" => "models/humanoids/Viking_Female.glb",
        "Viking_Male" => "models/humanoids/Viking_Male.glb",
        "Witch" => "models/humanoids/Witch.glb",
        "Worker_Female" => "models/humanoids/Worker_Female.glb",
        "Worker_Male" => "models/humanoids/Worker_Male.glb",
        "Zombie_Male" => "models/humanoids/Zombie_Male.glb",
        _ => "models/humanoids/Wizard.glb",
    }
}

/// Quaternius animal rig for a species keyword, or `None` when no downloaded
/// animal fits (those get a generated body instead, see `proc_body_plan`).
/// Herbivore/predator clip orderings: idle, run, attack, death.
fn beast_rig(tag: &str) -> Option<(&'static str, [usize; 4], f32)> {
    const HERB: [usize; 4] = [6, 4, 0, 2];
    const PRED: [usize; 4] = [5, 3, 0, 1];
    let has = |ks: &[&str]| ks.iter().any(|k| tag.contains(k));
    // Quaternius Farm Animals (Death=0 Idle=1 Jump=2 Run=3): the jump reads
    // as a charge, so it doubles as the attack.
    const FARM: [usize; 4] = [1, 3, 2, 0];
    Some(if has(&["wolf", "hound", "jackal", "dog"]) {
        ("models/wildlife/Wolf.gltf", PRED, 22.0)
    } else if has(&["cat", "smilodon", "panther", "lion", "fox"]) {
        ("models/wildlife/Fox.gltf", PRED, 24.0)
    } else if has(&["boar", "hog", "swine", "pig"]) {
        ("models/beasts/Pig.glb", FARM, 22.0)
    } else if has(&["auroch", "bison", "bull", "cattle"]) {
        ("models/beasts/Cow.glb", FARM, 26.0)
    } else if has(&["horse", "zebra", "onager", "steed"]) {
        ("models/beasts/Horse.glb", FARM, 20.0)
    } else if has(&["bear", "mammoth", "mastodon", "behemoth"]) {
        ("models/wildlife/Bull.gltf", HERB, 30.0)
    } else if has(&["sheep", "ibex"]) {
        ("models/beasts/Sheep.glb", FARM, 22.0)
    } else if has(&["llama", "camel"]) {
        ("models/beasts/Llama.glb", FARM, 18.0)
    } else if has(&["goat", "alpaca"]) {
        ("models/wildlife/Alpaca.gltf", HERB, 22.0)
    } else if has(&["deer", "elk", "stag", "antelope"]) {
        ("models/wildlife/Deer.gltf", HERB, 24.0)
    } else {
        return None;
    })
}

/// Whether a tag is a bestiary species. Not `mobs::mob_by_tag`: the sim hides
/// `_alpha` species from that lookup (they take boss stats), but they are
/// still that animal and must render as one.
fn is_bestiary(tag: &str) -> bool {
    static TAGS: std::sync::OnceLock<std::collections::HashSet<&'static str>> = std::sync::OnceLock::new();
    TAGS.get_or_init(|| antediluvia_sim::mobs::all_mobs().iter().map(|m| m.tag.as_str()).collect())
        .contains(tag)
}

/// How much larger than its kind an Omen or a named rare stands (1 for all
/// others).
fn grandeur(e: &EntityState) -> f32 {
    static RARES: std::sync::OnceLock<std::collections::HashSet<&'static str>> = std::sync::OnceLock::new();
    if e.kind != EntityKind::Enemy {
        return 1.0;
    }
    let tag = e.tag.as_deref().unwrap_or("");
    if tag.ends_with("_omen") {
        return 4.2;
    }
    if let Some(b) = figures::body(tag) {
        let own = match b {
            figures::Body::Folk(_, k) | figures::Body::Beast(_, k) | figures::Body::Grown(_, k) => k,
            figures::Body::Built => 1.0,
        };
        return own * if tag.ends_with("_alpha") { 1.6 } else { 1.0 };
    }
    let rares = RARES.get_or_init(|| antediluvia_sim::crafts::rares().iter().map(|r| r.name.as_str()).collect());
    if e.name.as_deref().is_some_and(|n| rares.contains(n)) { 1.6 } else { 1.0 }
}

/// Generated-body plan for a bestiary beast that has no fitting animal rig.
fn proc_body_plan(e: &EntityState) -> Option<u32> {
    if !matches!(e.kind, EntityKind::Enemy | EntityKind::Wildlife) {
        return None;
    }
    let tag = e.tag.as_deref()?;
    if tag.ends_with("_omen") {
        return creaturegen::named_plan(tag);
    }
    match figures::body(tag) {
        Some(figures::Body::Grown(plan, _)) => return Some(plan),
        Some(figures::Body::Built) => return Some(0),
        Some(_) => return None,
        None => {}
    }
    if !is_bestiary(tag) {
        return None;
    }
    match creaturegen::named_plan(tag) {
        Some(p) => Some(p),
        None if beast_rig(tag).is_none() => Some(creaturegen::plan_for_species(tag)),
        None => None,
    }
}

/// A class's abilities in action-bar order (keys 1-9 then 0), read from the
/// sim's data table so the bar can never drift from what the server accepts.
pub fn class_bar(class: Class) -> Vec<&'static antediluvia_sim::abilities::Ability> {
    antediluvia_sim::abilities::kit(class)
}

/// Keys for action-bar slots 1..=10.
const BAR_KEYS: [KeyCode; antediluvia_sim::abilities::BAR_SLOTS] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
    KeyCode::Digit0,
];

// ─── Props / scenery ─────────────────────────────────────────────────────────

/// Cheap deterministic hash → [0, 1). Used for prop variety so every client
/// renders the same world.
fn hash01(seed: u64) -> f32 {
    let h = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(0x2545_F491_4F6C_DD1D);
    ((h >> 40) & 0xFF_FFFF) as f32 / 16_777_216.0
}

/// Harvestable tree models per act (lush → pines → dead → parkland → coast).
fn tree_set(act: Act) -> [&'static str; 3] {
    match act {
        Act::Eden => [
            "models/props/nature/tree_single_A.gltf",
            "models/props/nature/tree_single_B.gltf",
            "models/props/nature/trees_A_medium.gltf",
        ],
        Act::Hermon => [
            "models/props/nature/tree_single_B.gltf",
            "models/props/nature/trees_B_small.gltf",
            "models/props/nature/tree_single_A.gltf",
        ],
        Act::Nephilim => [
            "models/props/halloween/tree_dead_large.gltf",
            "models/props/halloween/tree_dead_medium.gltf",
            "models/props/halloween/tree_dead_small.gltf",
        ],
        Act::Enoch => [
            "models/props/nature/tree_single_A.gltf",
            "models/props/nature/tree_single_B.gltf",
            "models/props/nature/trees_B_small.gltf",
        ],
        Act::Flood => [
            "models/props/halloween/tree_dead_small.gltf",
            "models/props/halloween/tree_dead_medium.gltf",
            "models/props/nature/rock_single_C.gltf",
        ],
    }
}

const ROCKS: [&str; 3] = [
    "models/props/nature/rock_single_A.gltf",
    "models/props/nature/rock_single_B.gltf",
    "models/props/nature/rock_single_C.gltf",
];

/// Kenney flora/scatter per act (CC0, assets/models/kenney/nature) — adds
/// biome-specific variety on top of the KayKit tree/rock scatter.
fn kenney_flora(act: Act) -> [&'static str; 6] {
    match act {
        Act::Eden => [
            "models/kenney/nature/tree_detailed.glb",
            "models/kenney/nature/tree_default.glb",
            "models/kenney/nature/flower_purpleA.glb",
            "models/kenney/nature/flower_yellowB.glb",
            "models/kenney/nature/mushroom_redGroup.glb",
            "models/kenney/nature/plant_bushDetailed.glb",
        ],
        Act::Hermon => [
            "models/kenney/nature/tree_pineTallA.glb",
            "models/kenney/nature/tree_pineDefaultA.glb",
            "models/kenney/nature/tree_pineSmallB.glb",
            "models/kenney/nature/tree_pineRoundC.glb",
            "models/kenney/nature/rock_largeA.glb",
            "models/kenney/nature/log_large.glb",
        ],
        Act::Nephilim => [
            "models/kenney/nature/tree_blocks_dark.glb",
            "models/kenney/nature/tree_cone_dark.glb",
            "models/kenney/nature/cliff_block_rock.glb",
            "models/kenney/nature/log.glb",
            "models/kenney/nature/mushroom_tanTall.glb",
            "models/kenney/nature/cactus_short.glb",
        ],
        Act::Enoch => [
            "models/kenney/fantasy-town/tree-high.glb",
            "models/kenney/fantasy-town/hedge.glb",
            "models/kenney/fantasy-town/rock-wide.glb",
            "models/kenney/fantasy-town/lantern.glb",
            "models/kenney/graveyard/debris.glb",
            "models/kenney/fantasy-town/fence-broken.glb",
        ],
        Act::Flood => [
            "models/kenney/pirate/palm-detailed-bend.glb",
            "models/kenney/pirate/palm-straight.glb",
            "models/kenney/pirate/rocks-sand-a.glb",
            "models/kenney/pirate/patch-sand.glb",
            "models/kenney/pirate/grass-patch.glb",
            "models/kenney/nature/canoe.glb",
        ],
    }
}

/// KayKit hexagon props are ~1–2 units across; world characters are ~55u.
const TREE_SCALE: f32 = 34.0;
const ROCK_SCALE: f32 = 26.0;

/// CHUNK_10: scatter decor / formations only render within this band; the
/// fade end sits deep enough in the fog that the pop is invisible, and the
/// far field drops ~hundreds of unique-mesh draw calls per frame.
/// Radius kept clear of procedural formations / scatter around every POI so
/// its set-dressing reads as a place instead of a rock pile.
const POI_CLEARANCE: f32 = 260.0;

const DECOR_RANGE: bevy::render::view::VisibilityRange = bevy::render::view::VisibilityRange {
    start_margin: 0.0..0.0,
    end_margin: 1900.0..2400.0,
    use_aabb: false,
};

/// Towns and capitals are landmarks: they stay drawn much further out than
/// scatter (a few hundred meshes per act, so the cost is small).
const BUILDING_RANGE: bevy::render::view::VisibilityRange = bevy::render::view::VisibilityRange {
    start_margin: 0.0..0.0,
    end_margin: 3600.0..4300.0,
    use_aabb: false,
};

/// Spawn one static prop scene (no server entity) and return it.
/// Crowd-LOD stand-in for a distant player: head + torso + two legs merged
/// into ONE mesh, so it costs exactly what the old single capsule cost but
/// actually reads as a person at range. Built from axis-aligned boxes; at
/// 350 m+ the silhouette is all that survives anyway.
fn lod_humanoid_mesh() -> Mesh {
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut nor: Vec<[f32; 3]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();

    // Push one axis-aligned box (centre, half-extents) as 6 flat-shaded quads.
    let mut push_box = |c: [f32; 3], h: [f32; 3]| {
        const FACES: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
            ([0., 0., 1.], [1., 0., 0.], [0., 1., 0.]), // +Z
            ([0., 0., -1.], [-1., 0., 0.], [0., 1., 0.]), // -Z
            ([1., 0., 0.], [0., 0., -1.], [0., 1., 0.]), // +X
            ([-1., 0., 0.], [0., 0., 1.], [0., 1., 0.]), // -X
            ([0., 1., 0.], [1., 0., 0.], [0., 0., -1.]), // +Y
            ([0., -1., 0.], [1., 0., 0.], [0., 0., 1.]), // -Y
        ];
        // Scale an axis vector by the half-extent along the axis it points
        // down. Doing this component-wise matters: using h[0]/h[1]/h[2]
        // positionally instead distorts every non-Z face into a slab.
        let ax = |v: [f32; 3]| [v[0] * h[0], v[1] * h[1], v[2] * h[2]];
        for (n, u, v) in FACES {
            let (dn, du, dv) = (ax(n), ax(u), ax(v));
            let base = pos.len() as u32;
            for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                pos.push([
                    c[0] + dn[0] + du[0] * su + dv[0] * sv,
                    c[1] + dn[1] + du[1] * su + dv[1] * sv,
                    c[2] + dn[2] + du[2] * su + dv[2] * sv,
                ]);
                nor.push(n);
            }
            idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    };

    // Proportions roughly match the real rig so the LOD swap isn't a pop.
    // Stacked feet-up so the figure stands ON the ground plane, ~46 units
    // tall to match the capsule it replaces (no pop at the LOD boundary).
    push_box([0.0, 40.0, 0.0], [6.0, 6.0, 6.0]); // head
    push_box([0.0, 24.0, 0.0], [9.0, 9.0, 5.0]); // torso (wider than deep)
    push_box([-4.5, 8.0, 0.0], [3.0, 8.0, 3.0]); // left leg
    push_box([4.5, 8.0, 0.0], [3.0, 8.0, 3.0]); // right leg

    let mut mesh = Mesh::new(
        bevy::render::mesh::PrimitiveTopology::TriangleList,
        bevy::render::render_asset::RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    mesh.insert_indices(bevy::render::mesh::Indices::U32(idx));
    mesh
}

/// Solid world decor the player must not walk through.
///
/// Every prop (buildings, trees, rocks, fences, carts) is spawned CLIENT-side
/// by `dressing.rs` / `kenney_flora`; the server's `World` only tracks mobs,
/// wildlife and resource nodes, so it cannot possibly block movement against
/// scenery it never hears about. Until props are mirrored server-side this
/// registry gives the client enough to refuse a movement intent that would
/// walk into one. Non-authoritative — a modified client could still clip —
/// but decor collision isn't a security boundary.
#[derive(Resource, Default)]
struct PropColliders {
    /// (centre on the ground plane, radius)
    items: Vec<(Vec2, f32)>,
}

impl PropColliders {
    /// First collider whose disc contains `p`.
    fn blocking(&self, p: Vec2) -> Option<(Vec2, f32)> {
        self.items
            .iter()
            .copied()
            .find(|(c, r)| c.distance_squared(p) < r * r)
    }
}

/// How far ahead of the player we test for a blocker. Roughly a body radius,
/// so you stop against a wall rather than sinking into it.
const PLAYER_RADIUS: f32 = 14.0;

fn spawn_prop(
    commands: &mut Commands,
    asset_server: &AssetServer,
    path: &str,
    pos: Vec3,
    scale: f32,
    yaw: f32,
) -> Entity {
    let mut e = commands.spawn((
        SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(path.to_string()))),
        Transform::from_translation(pos)
            .with_scale(Vec3::splat(scale))
            .with_rotation(Quat::from_rotation_y(yaw)),
    ));
    // Structures and trees are solid; ground cover is not — walking into a
    // flower must not stop you. Kenney/Poly Haven names are descriptive
    // enough to classify on, and getting this wrong the safe way (missing a
    // collider) is far better than invisible walls in open grass.
    let lower = path.to_ascii_lowercase();
    if ["rock", "cliff", "boulder", "stone"].iter().any(|k| lower.contains(k)) {
        e.insert(terrain_material::RockScene);
    }
    const SOFT: [&str; 8] = [
        "flower", "grass", "plant", "mushroom", "fern", "moss", "mound", "mud",
    ];
    if !SOFT.iter().any(|s| lower.contains(s)) {
        e.insert(SolidProp { radius: (scale * 0.5).clamp(8.0, 45.0) });
    }
    e.id()
}

/// Given a desired movement direction, return one that doesn't walk into a
/// prop. If the straight line is blocked we try sliding along the obstacle
/// (the component perpendicular to the surface normal) before giving up, so
/// you scrape past a wall instead of sticking to it.
fn deflect_around_props(dir: Vec2, from: &Vec2, colliders: &PropColliders) -> Vec2 {
    if dir == Vec2::ZERO {
        return dir;
    }
    // Already overlapping something (prop spawned on us, teleport, big disc)?
    // Never trap the player: allow anything heading outward, and if they're
    // pushing further in, send them straight out instead.
    if let Some((centre, _)) = colliders.blocking(*from) {
        let out = (*from - centre).normalize_or_zero();
        if out == Vec2::ZERO {
            return dir;
        }
        return if dir.dot(out) > 0.0 { dir } else { out };
    }
    let step = dir.normalize_or_zero() * PLAYER_RADIUS;
    let Some((centre, _)) = colliders.blocking(*from + step) else {
        return dir; // path is clear
    };
    // Slide: drop the component pointing into the obstacle.
    let normal = (*from - centre).normalize_or_zero();
    if normal == Vec2::ZERO {
        return Vec2::ZERO;
    }
    let slid = dir - normal * dir.dot(normal).min(0.0);
    if slid.length_squared() < 1e-4 {
        return Vec2::ZERO;
    }
    let slid_step = slid.normalize_or_zero() * PLAYER_RADIUS;
    if colliders.blocking(*from + slid_step).is_some() {
        return Vec2::ZERO; // wedged in a corner
    }
    slid
}

/// Marks a prop the player should collide with; `radius` is on the ground plane.
#[derive(Component, Copy, Clone)]
struct SolidProp {
    radius: f32,
}

/// Keep the collider registry equal to the solid props that exist now.
/// v0.12: rebuilt whenever one is added or removed. It used to only append,
/// so after zone travel the old act's walls and trees stayed behind as
/// invisible blockers at the same coordinates in the new act.
fn sync_prop_colliders(
    mut colliders: ResMut<PropColliders>,
    added: Query<(), Added<SolidProp>>,
    mut removed: RemovedComponents<SolidProp>,
    all: Query<(&GlobalTransform, &SolidProp)>,
) {
    let any_removed = removed.read().count() > 0;
    if added.is_empty() && !any_removed {
        return;
    }
    colliders.items.clear();
    for (gt, solid) in &all {
        let t = gt.translation();
        colliders.items.push((Vec2::new(t.x, t.z), solid.radius));
    }
}

/// Formation and landmark sites still to spawn for the current act.
#[derive(Resource)]
struct SceneryQueue {
    act: Act,
    sites: Vec<formations::Site>,
    sorted: bool,
    prop_mat: Handle<StandardMaterial>,
}

/// Sites spawned per frame. Each is a unique procedural mesh, so building
/// them all at once was a multi-second freeze on login and zone travel.
const SCENERY_PER_FRAME: usize = 48;

fn drain_scenery_queue(
    mut commands: Commands,
    queue: Option<ResMut<SceneryQueue>>,
    session: Res<Session>,
    q_player: Query<&Transform, With<PlayerTag>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(mut q) = queue else { return };
    if q.act != session.act {
        commands.remove_resource::<SceneryQueue>();
        return;
    }
    if !q.sorted {
        // Nearest last, so `pop` takes the closest site first.
        let at = q_player.get_single().map(|t| Vec2::new(t.translation.x, t.translation.z)).unwrap_or(Vec2::ZERO);
        q.sites.sort_by(|a, b| {
            let da = Vec2::new(a.x, a.z).distance_squared(at);
            let db = Vec2::new(b.x, b.z).distance_squared(at);
            db.partial_cmp(&da).unwrap_or(std::cmp::Ordering::Equal)
        });
        q.sorted = true;
    }
    let act = q.act;
    for _ in 0..SCENERY_PER_FRAME {
        let Some(site) = q.sites.pop() else {
            commands.remove_resource::<SceneryQueue>();
            return;
        };
        let (x, z, seed, size) = (site.x, site.z, site.seed, site.size);
        let y = terrain_height(act, x, z);
        let xf = Transform::from_xyz(x, y, z)
            .with_scale(Vec3::splat(size))
            .with_rotation(Quat::from_rotation_y(site.yaw));
        let mesh = Mesh3d(meshes.add(formations::site_mesh(&site)));
        match site.kind {
            formations::SiteKind::Rock => {
                commands.spawn((
                    mesh,
                    MeshMaterial3d(materials.add(StandardMaterial {
                        base_color: formation_color(seed),
                        perceptual_roughness: 0.95,
                        ..default()
                    })),
                    terrain_material::RockSkin((seed % terrain_material::ROCK_TINTS.len() as u64) as usize),
                    xf,
                    Terrain,
                    DECOR_RANGE,
                ));
            }
            formations::SiteKind::Land(_) => {
                commands.spawn((mesh, MeshMaterial3d(q.prop_mat.clone()), xf, Terrain, DECOR_RANGE));
            }
            formations::SiteKind::Prop => {
                commands.spawn((
                    mesh,
                    MeshMaterial3d(q.prop_mat.clone()),
                    xf,
                    SolidProp { radius: (size * 4.0).clamp(8.0, 45.0) },
                    Terrain,
                    DECOR_RANGE,
                ));
            }
        }
    }
}

/// Terrain PBR ground textures (photoscanned grass/rock; loaded at startup).
#[derive(Resource, Clone)]
struct GroundDetail { diff: Handle<Image>, nor: Handle<Image>, arm: Handle<Image>, ripple: Handle<Image> }

/// Load a texture tiled (Repeat sampler) — needed for terrain PBR maps.
fn load_tiled(asset_server: &AssetServer, path: &str) -> Handle<Image> {
    use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
    asset_server.load_with_settings(path.to_string(), |s: &mut ImageLoaderSettings| {
        s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..default()
        });
    })
}

/// Procedural turf/soil speckle: value noise multiplied over the terrain's
/// vertex-color palette. sRGB, tileable by construction (hash per texel).
fn ground_detail_texture() -> Image {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    const N: usize = 256;
    let mut data = vec![0u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let h = {
                let s = (x as u64) << 32 | y as u64;
                let mut v = s.wrapping_mul(0x9E37_79B9_7F4A_7C15);
                v ^= v >> 33;
                v = v.wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
                ((v >> 40) & 0xFF) as f32 / 255.0
            };
            // Mostly bright with sparse dark blades/pebbles.
            let v = if h > 0.92 { 0.62 } else { 0.86 + h * 0.14 };
            let g = (v * 255.0) as u8;
            let i = (y * N + x) * 4;
            data[i] = g;
            data[i + 1] = g;
            data[i + 2] = g;
            data[i + 3] = 255;
        }
    }
    let mut img = Image::new(
        Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        bevy::render::render_asset::RenderAssetUsages::default(),
    );
    img.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        address_mode_v: bevy::image::ImageAddressMode::Repeat,
        ..default()
    });
    img
}

/// Everything act-scoped and purely visual: the terrain mesh, the inn set at
/// the entry, and a deterministic decor scatter. All tagged `Terrain` so zone
/// travel despawns and rebuilds the lot.
fn spawn_act_scenery(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    ground: GroundDetail,
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
    act: Act,
) {
    // Fidelity (v0.5.0): a tiling procedural detail texture multiplies the
    // vertex-color palette so the ground reads as turf/soil instead of flat
    // polygons.
    commands.spawn((
        Mesh3d(meshes.add(build_terrain_mesh(act))),
        MeshMaterial3d(materials.add(StandardMaterial {
            // CC0 photoscanned grass/rock (Poly Haven): real diffuse detail,
            // a normal map for surface relief, and packed AO/rough/metal.
            base_color: Color::srgb(0.9, 0.95, 0.85),
            base_color_texture: Some(ground.diff),
            normal_map_texture: Some(ground.nor),
            metallic_roughness_texture: Some(ground.arm.clone()),
            occlusion_texture: Some(ground.arm),
            uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(320.0)),
            perceptual_roughness: 1.0,
            ..default()
        })),
        Transform::default(),
        Terrain,
        terrain_material::SplatGround(act),
    ));

    // Water plane (doc-driven): Eden's rivers, the Abyssal Basins' floodwater.
    if let Some(level) = terrain::water_level(act) {
        // Deep, dark, rippled and sky-reflective (Fresnel via the IBL) instead
        // of a flat translucent blue pane.
        let water_mat = materials.add(StandardMaterial {
            base_color: Color::srgba(0.03, 0.09, 0.10, 0.92),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.06,
            reflectance: 0.6,
            normal_map_texture: Some(ground.ripple.clone()),
            ..default()
        });
        commands.spawn((
            Mesh3d(meshes.add(Plane3d::default().mesh().size(
                antediluvia_protocol::WORLD_BOUNDS * 2.0 + 600.0,
                antediluvia_protocol::WORLD_BOUNDS * 2.0 + 600.0,
            ))),
            MeshMaterial3d(water_mat.clone()),
            Transform::from_xyz(0.0, level, 0.0),
            WaterPlane { level },
            lighting::RippleWater(water_mat),
            Terrain,
        ));
    }

    // Inn set at the zone entry (flat by construction). Enoch is the city act.
    let inn: &[(&str, Vec3, f32, f32)] = if act == Act::Enoch {
        &[
            ("models/props/city/building_A.gltf", Vec3::new(-130.0, 0.0, -110.0), 40.0, 0.6),
            ("models/props/city/streetlight.gltf", Vec3::new(60.0, 0.0, -50.0), 30.0, 0.0),
            ("models/props/city/bush.gltf", Vec3::new(-40.0, 0.0, 90.0), 70.0, 1.9),
        ]
    } else {
        &[
            ("models/props/village/building_tavern_red.gltf", Vec3::new(-130.0, 0.0, -110.0), 55.0, 0.6),
            ("models/props/village/building_well_red.gltf", Vec3::new(90.0, -6.0, -70.0), 28.0, 0.0),
            ("models/props/city/bush.gltf", Vec3::new(-30.0, 0.0, 140.0), 64.0, 0.8),
            ("models/props/city/bush.gltf", Vec3::new(55.0, 0.0, 135.0), 56.0, 2.4),
            // Hamlet dressing (Kenney kits): market stall, cart, lanterns,
            // fence run and a notice-board feel by the tavern door.
            ("models/kenney/fantasy-town/stall-red.glb", Vec3::new(150.0, 0.0, -140.0), 34.0, 3.5),
            ("models/kenney/fantasy-town/cart.glb", Vec3::new(190.0, 0.0, -60.0), 30.0, 1.2),
            ("models/kenney/fantasy-town/lantern.glb", Vec3::new(-60.0, 0.0, -60.0), 30.0, 0.0),
            ("models/kenney/fantasy-town/lantern.glb", Vec3::new(40.0, 0.0, -160.0), 30.0, 0.0),
            ("models/kenney/fantasy-town/fence.glb", Vec3::new(-190.0, 0.0, -30.0), 32.0, 1.57),
            ("models/kenney/fantasy-town/fence.glb", Vec3::new(-190.0, 0.0, 30.0), 32.0, 1.57),
            ("models/kenney/fantasy-town/fence-gate.glb", Vec3::new(-190.0, 0.0, 90.0), 32.0, 1.57),
            ("models/kenney/survival/campfire-pit.glb", Vec3::new(120.0, 0.0, 90.0), 30.0, 0.0),
            ("models/kenney/nature/log_stack.glb", Vec3::new(-170.0, 0.0, -170.0), 30.0, 0.4),
        ]
    };
    for (path, pos, scale, yaw) in inn {
        let e = spawn_prop(commands, asset_server, path, *pos, *scale, *yaw);
        commands.entity(e).try_insert(Terrain);
    }

    // Non-gameplay decor scatter, deterministic per act.
    let act_idx = Act::ALL.iter().position(|a| *a == act).unwrap_or(0) as u64;
    let trees = tree_set(act);
    let flora = kenney_flora(act);
    let poi_sites: Vec<(f32, f32)> = pois_for_act(act)
        .map(|p| (p.x, p.y))
        .chain(antediluvia_sim::dungeons::DUNGEONS.iter().filter(|d| d.act == act).map(|d| (d.at.x, d.at.y)))
        .collect();
    for i in 0..340u64 { // C05 450 → v0.12 340: lighter scatter for CPU/GPU
        let s = act_idx * 100_000 + i;
        let x = (hash01(s * 4 + 1) - 0.5) * antediluvia_protocol::WORLD_BOUNDS * 2.0;
        let z = (hash01(s * 4 + 2) - 0.5) * antediluvia_protocol::WORLD_BOUNDS * 2.0;
        if (x * x + z * z).sqrt() < 300.0 || village::is_settled(act, x, z) {
            continue; // keep the inn clearing and the towns open
        }
        // Same landmark clearance as the formations below.
        if poi_sites
            .iter()
            .any(|(px, pz)| ((x - px).powi(2) + (z - pz).powi(2)).sqrt() < POI_CLEARANCE)
        {
            continue;
        }
        let (path, scale) = match (hash01(s * 4 + 3) * 4.0) as u32 {
            0 => ("models/props/city/bush.gltf", 42.0 + hash01(s * 4) * 24.0),
            1 => (ROCKS[(s % 3) as usize], 10.0 + hash01(s * 4) * 12.0),
            2 => (flora[(s % 6) as usize], 24.0 + hash01(s * 4) * 14.0),
            _ => (trees[(s % 3) as usize], TREE_SCALE * (0.55 + hash01(s * 4) * 0.35)),
        };
        let pos = Vec3::new(x, terrain_height(act, x, z), z);
        let e = spawn_prop(commands, asset_server, path, pos, scale, hash01(s * 4 + 5) * 6.283);
        // CHUNK_10: decor fades out into the fog instead of drawing world-wide.
        commands.entity(e).try_insert((Terrain, DECOR_RANGE));
    }

    // Procedural scatter: 1,200 formation sites (deformed-dome rocks and the
    // landform families of `formations.rs`) and 600 landmark props per act,
    // every one a unique mesh. The site list lives in `formations::act_sites`
    // so the distinct-model test walks exactly what is spawned here. Landforms
    // and props carry their colour in vertex attributes and share ONE
    // material; each site is one mesh and one draw.
    let prop_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.9,
        ..default()
    });
    // v0.12: the sites are queued and spawned nearest-first over a few
    // frames (`drain_scenery_queue`) instead of building ~1,200 unique meshes
    // in the single frame the zone loads.
    commands.insert_resource(SceneryQueue {
        act,
        sites: formations::act_sites(act_idx, &poi_sites, antediluvia_protocol::WORLD_BOUNDS, POI_CLEARANCE),
        sorted: false,
        prop_mat: prop_mat.clone(),
    });

    // Villages, towns and the two capitals (v0.12): procedural buildings,
    // one merged mesh each, sharing the vertex-colour prop material.
    let mut blockers = CameraBlockers::default();
    for b in village::buildings_for(act) {
        let mesh = village::building_mesh(&b);
        if let Some(aabb) = bevy::render::mesh::MeshAabb::compute_aabb(&mesh) {
            let inv = Transform::from_xyz(b.x, b.y, b.z).with_rotation(Quat::from_rotation_y(b.yaw)).compute_affine().inverse();
            blockers.boxes.push((inv, Vec3::from(aabb.min()), Vec3::from(aabb.max()), Vec2::new(b.x, b.z), b.radius()));
        }
        let mut e = commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(prop_mat.clone()),
            Transform::from_xyz(b.x, b.y, b.z).with_rotation(Quat::from_rotation_y(b.yaw)),
            Terrain,
            BUILDING_RANGE,
        ));
        for (cx, cz, r) in village::colliders(&b) {
            e.with_children(|c| {
                c.spawn((Transform::from_xyz(cx, 0.0, cz), Visibility::Hidden, SolidProp { radius: r }));
            });
        }
    }
    commands.insert_resource(blockers);

    // Cave mouths (C09): two big flanking rocks and a leaning capstone make
    // a readable entrance arch at each cave center.
    for (i, cave) in caves_for_act(act).enumerate() {
        let h = terrain_height(act, cave.x, cave.y);
        let base = Vec3::new(cave.x, h, cave.y);
        let s0 = i as u64 * 13 + 5;
        for (j, (dx, dz, sc, tilt)) in [
            (-55.0f32, 0.0f32, 46.0f32, 0.0f32),
            (55.0, 0.0, 42.0, 0.0),
            (0.0, -8.0, 50.0, 1.35),
        ].iter().enumerate() {
            let e = spawn_prop(
                commands,
                asset_server,
                ROCKS[(i + j) % 3],
                base + Vec3::new(*dx, if *tilt > 0.0 { 34.0 } else { 0.0 }, *dz),
                *sc,
                hash01(s0 + j as u64) * 6.283,
            );
            if *tilt > 0.0 {
                commands.entity(e).try_insert(Terrain);
                // capstone leans across the gap
                commands.entity(e).entry::<Transform>().and_modify(move |mut t| {
                    t.rotation = Quat::from_rotation_z(*tilt * 0.35) * t.rotation;
                });
            } else {
                commands.entity(e).try_insert(Terrain);
            }
        }
    }

    // POI set-dressing (Kenney kits): themed prop arrangements per site.
    dressing::dress_pois(
        commands,
        asset_server,
        act,
        pois_for_act(act).map(|p| (p.name.as_str(), p.x, p.y)),
        |x, z| terrain_height(act, x, z),
    );

    dungeon::spawn_doors(commands, meshes, materials, act);

    // POI cairns (C04): a small stone stack marks each discoverable site.
    for (i, poi) in pois_for_act(act).enumerate() {
        let pos = Vec3::new(poi.x, terrain_height(act, poi.x, poi.y), poi.y);
        let e = spawn_prop(
            commands,
            asset_server,
            ROCKS[i % 3],
            pos,
            14.0,
            hash01(i as u64 * 7 + 3) * 6.283,
        );
        commands.entity(e).try_insert(Terrain);
    }
}

// ─── POIs (C04): cairn markers + data ────────────────────────────────────────

#[derive(serde::Deserialize)]
struct PoiDef {
    name: String,
    act: String,
    x: f32,
    y: f32,
}

#[derive(serde::Deserialize)]
pub struct CaveDef {
    pub act: String,
    pub x: f32,
    pub y: f32,
}

/// Cave pockets (C09): entrance props here, interior darkening in atmosphere.
pub fn caves_for_act(act: Act) -> impl Iterator<Item = &'static CaveDef> {
    static CAVES: std::sync::OnceLock<Vec<CaveDef>> = std::sync::OnceLock::new();
    let all = CAVES.get_or_init(|| {
        serde_json::from_str(include_str!("../../../assets/data/caves.json"))
            .expect("caves.json parses")
    });
    let key = act.as_str();
    all.iter().filter(move |c| c.act == key)
}

fn pois_for_act(act: Act) -> impl Iterator<Item = &'static PoiDef> {
    static POIS: std::sync::OnceLock<Vec<PoiDef>> = std::sync::OnceLock::new();
    let all = POIS.get_or_init(|| {
        serde_json::from_str(include_str!("../../../assets/data/pois.json"))
            .expect("pois.json parses")
    });
    let key = act.as_str();
    all.iter().filter(move |p| p.act == key)
}

// ─── Systems ─────────────────────────────────────────────────────────────────

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    asset_server: Res<AssetServer>,
) {
    let initial_mood = act_mood(Act::Eden);

    // Fidelity pass (v0.5.0): HDR + filmic tonemap + bloom + FXAA + SSAO —
    // modern-MMO image quality on top of the stylized art. MSAA stays Off
    // (retina cost, and SSAO requires it); FXAA covers the edges.
    commands.spawn((
        Camera3d::default(),
        Camera { hdr: true, ..default() },
        bevy::core_pipeline::tonemapping::Tonemapping::TonyMcMapface,
        bevy::core_pipeline::bloom::Bloom { intensity: 0.06, ..bevy::core_pipeline::bloom::Bloom::NATURAL },
        bevy::render::camera::Exposure { ev100: lighting::look().0 },
        bevy::core_pipeline::fxaa::Fxaa::default(),
        bevy::pbr::ShadowFilteringMethod::Gaussian,
        {
            // Filmic grade: gentle contrast S-curve + a touch more saturation
            // so the stylized palette reads with modern punch, not flat.
            // Realism pass (2026-09-14): the old +32% saturation and lifted
            // blacks made everything read as toy-bright and hazy. Photographic
            // grade now: neutral saturation, real contrast, IBL does the fill.
            let mut cg = bevy::render::view::ColorGrading::default();
            cg.global.exposure = 0.0;
            cg.global.post_saturation = 1.0;
            cg.midtones.contrast = 1.1;
            cg.global.post_saturation = 1.15;
            cg
        },
        Transform::from_xyz(0.0, 300.0, 420.0).looking_at(Vec3::ZERO, Vec3::Y),
        DistanceFog {
            color: initial_mood.fog_color,
            // No sun-glow term: it scales with the (physical, 75 klx) sun and
            // washed a bright veil over the whole view.
            directional_light_color: Color::NONE,
            directional_light_exponent: 24.0,
            falloff: FogFalloff::Exponential { density: initial_mood.fog_density },
        },
        Msaa::Off,
        MainCamera,
    ));
    // Contact shadows where objects meet the ground (desktop only — WebGL2
    // has no compute shaders).
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var("ANTEDILUVIA_NO_SSAO").is_err() {
        commands.queue(|w: &mut World| {
            let mut q = w.query_filtered::<Entity, With<MainCamera>>();
            if let Some(e) = q.iter(w).next() {
                w.entity_mut(e).insert(bevy::pbr::ScreenSpaceAmbientOcclusion::default());
            }
        });
    }

    // Sun.
    commands.spawn((
        DirectionalLight {
            illuminance: 16_000.0,
            shadows_enabled: true,
            shadow_depth_bias: 0.02,
            shadow_normal_bias: 1.8,
            ..default()
        },
        // Crisp near shadows, soft falloff; 4 cascades over ~900 m.
        bevy::pbr::CascadeShadowConfigBuilder {
            num_cascades: 4,
            maximum_distance: 900.0,
            first_cascade_far_bound: 140.0,
            ..default()
        }
        .build(),
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.9, 0.6, 0.0)),
        Sun,
    ));

    // Rim/bounce fake lights removed (2026-09-14): sky IBL in lighting.rs
    // replaces them with physically based fill.

    // Sky.
    skydome::spawn_sky(&mut commands, &mut meshes, &mut materials);

    // Terrain + inn + decor (rebuilt on zone travel).
    let ground = GroundDetail {
        diff: load_tiled(&asset_server, "textures/pbr/aerial_grass_rock/aerial_grass_rock_diff_1k.jpg"),
        nor: load_tiled(&asset_server, "textures/pbr/aerial_grass_rock/aerial_grass_rock_nor_gl_1k.jpg"),
        arm: load_tiled(&asset_server, "textures/pbr/aerial_grass_rock/aerial_grass_rock_arm_1k.jpg"),
        ripple: images.add(lighting::ripple_normal_texture()),
    };
    commands.insert_resource(ground.clone());
    spawn_act_scenery(&mut commands, &mut meshes, ground, &mut materials, &asset_server, Act::Eden);

    // Inn boundary at the zone entry (rest / bank / mail area). Pulses. A thin
    // band at INN_RADIUS, not a filled disc — the disc painted the whole
    // hamlet flat yellow and hid the terrain.
    let ring_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.95, 0.82, 0.30, 0.35),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Annulus::new(212.0, 220.0).mesh().resolution(96))),
        MeshMaterial3d(ring_mat.clone()),
        Transform::from_xyz(0.0, 1.5, 0.0).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
        InnRing(ring_mat),
    ));

    let assets = RenderAssets {
        bar: meshes.add(Rectangle::new(1.0, 4.0)),
        m_bar_bg: materials.add(StandardMaterial {
            base_color: Color::srgb(0.10, 0.10, 0.10),
            unlit: true,
            ..default()
        }),
        m_bar_hp: materials.add(StandardMaterial {
            base_color: Color::srgb(0.15, 0.85, 0.20),
            unlit: true,
            ..default()
        }),
        m_bar_foe: materials.add(StandardMaterial {
            base_color: Color::srgb(0.86, 0.20, 0.14),
            unlit: true,
            ..default()
        }),
        lod_capsule: meshes.add(lod_humanoid_mesh()),
        // One shared tan capsule for the whole distant crowd was the single
        // ugliest thing on screen at 1000 players — a field of identical
        // featureless pills. Same draw-call budget, but now a head/torso/legs
        // silhouette in the SAME 16-tone skin palette the real rigs use, so a
        // crowd reads as a crowd of people instead of cloned markers.
        m_lod: look::SKIN
            .iter()
            .map(|(_, c)| {
                materials.add(StandardMaterial {
                    base_color: Color::srgb(c[0], c[1], c[2]),
                    perceptual_roughness: 0.9,
                    ..default()
                })
            })
            .collect(),
    };
    commands.insert_resource(assets);

    // WoW-style HUD panels (unit frame, action bar, quest tracker, chat).
    spawn_ui(&mut commands);
}

/// Spawn the 3D rig for a snapshot entity. Returns (root, health-bar fill).
fn spawn_visual(
    commands: &mut Commands,
    assets: &RenderAssets,
    asset_server: &AssetServer,
    e: &EntityState,
    is_me: bool,
    act: Act,
    cheap: bool,
) -> Mirrored {
    let pos = Vec3::new(e.x, terrain_height(act, e.x, e.y), e.y);
    let rot = Quat::from_rotation_y(-e.rot);
    let mut bar_fill = None;
    let mut bar = None;
    let mut model = None;

    // Root carries translation only; the model child carries facing, so the
    // health bar (also a root child) can billboard independently.
    let root = commands
        .spawn((Transform::from_translation(pos), Visibility::default(), ServerEnt(e.id)))
        .id();
    match e.kind {
        // C15 crowd LOD: distant players are one shared capsule, no rig,
        // no animation graph, no nameplate.
        EntityKind::Player if cheap => {
            let lod_look = antediluvia_protocol::Look::unpack(e.look.unwrap_or(0));
            let lod_scale = look::body_scale(lod_look);
            let mut m = Entity::PLACEHOLDER;
            commands.entity(root).with_children(|p| {
                m = p
                    .spawn((
                        Mesh3d(assets.lod_capsule.clone()),
                        MeshMaterial3d(assets.m_lod[lod_look.skin as usize % assets.m_lod.len()].clone()),
                        // Skin tone, build and height survive at range: one
                        // shared mesh, one of 20 shared materials, a scale.
                        Transform::from_xyz(0.0, 30.0 * lod_scale.y, 0.0).with_rotation(rot).with_scale(lod_scale),
                    ))
                    .id();
            });
            model = Some(m);
        }
        EntityKind::Enemy | EntityKind::Wildlife if proc_body_plan(e).is_some() => {
            let tag = e.tag.as_deref().unwrap_or("");
            let plan = proc_body_plan(e).unwrap_or(0);
            let (_, _, k) = species_variation(tag);
            let k = k * grandeur(e);
            // Generated bodies are authored ~1 unit tall facing -Z; the
            // animal rigs they stand beside are ~24x and face +X after the
            // model node's yaw, hence the opposite quarter-turn.
            let built = figures::body(tag) == Some(figures::Body::Built);
            let base = Transform::from_scale(Vec3::splat(if built { grandeur(e) } else { PROC_BODY_SCALE * k }))
                .with_rotation(Quat::from_rotation_y(-FRAC_PI_2));
            let mut m = Entity::PLACEHOLDER;
            let mut body = Entity::PLACEHOLDER;
            commands.entity(root).with_children(|p| {
                m = p
                    .spawn((Transform::default().with_rotation(rot), Visibility::default()))
                    .with_children(|yaw| {
                        let mut gait = creaturegen::ProcGait::new(root, base, pos);
                        body = if built {
                            gait.bob = figures::bob(tag);
                            yaw.spawn((base, figures::FigurePending(tag.to_string()), Visibility::default(), gait)).id()
                        } else {
                            let seed = creaturegen::species_seed(tag);
                            yaw.spawn((base, creaturegen::ProcBodyPending { seed, plan }, gait)).id()
                        };
                    })
                    .id();
            });
            commands.entity(root).try_insert(Mover::new(body, pos));
            model = Some(m);
        }
        EntityKind::Player | EntityKind::Enemy | EntityKind::Npc | EntityKind::Wildlife => {
            let (file, [i_idle, i_run, i_attack, i_death], mut scale) = rig_for(e);
            // Visual variety: species-stable tint+scale for mobs, rendered
            // skin/hair choices for players (hundreds of combos each).
            let mut stretch = Vec3::ONE;
            let mut parts = None;
            let tint = match e.kind {
                EntityKind::Enemy | EntityKind::Wildlife => {
                    let tag = e.tag.as_deref().unwrap_or("");
                    let (hue, light, k) = species_variation(tag);
                    scale *= k * grandeur(e);
                    // Species-unique geometry: body-plan stretch + grafted
                    // adornment meshes (silhouette, not just tint).
                    // Skeleton rigs are thin humanoids already; the per-axis
                    // body-plan stretch made them look spindly. Keep it for
                    // the animal rigs, uniform for the skeletons.
                    if !file.contains("Skeleton") && !file.contains("humanoids/") {
                        stretch = species_stretch(tag);
                    }
                    parts = Some(SpeciesParts { seed: species_parts_seed(tag) });
                    Some(TintRig { hue, light, hair_hue: None })
                }
                _ => None,
            };
            // Players wear their look: build and height scale the rig here,
            // colours, face, hair and mantle are applied by `look::apply`.
            let player_look = (e.kind == EntityKind::Player)
                .then(|| antediluvia_protocol::Look::unpack(e.look.unwrap_or(0)));
            if let Some(l) = player_look {
                stretch = look::body_scale(l);
            }
            let (i_hit, i_cast) = extra_clips(file);
            let clips = RigClips {
                idle: asset_server.load(GltfAssetLabel::Animation(i_idle).from_asset(file)),
                run: asset_server.load(GltfAssetLabel::Animation(i_run).from_asset(file)),
                attack: asset_server.load(GltfAssetLabel::Animation(i_attack).from_asset(file)),
                death: asset_server.load(GltfAssetLabel::Animation(i_death).from_asset(file)),
                hit: i_hit.map(|i| asset_server.load(GltfAssetLabel::Animation(i).from_asset(file))),
                cast: i_cast.map(|i| asset_server.load(GltfAssetLabel::Animation(i).from_asset(file))),
            };
            let scene = asset_server.load(GltfAssetLabel::Scene(0).from_asset(file));
            let mut m = Entity::PLACEHOLDER;
            let mut rig = Entity::PLACEHOLDER;
            commands.entity(root).with_children(|p| {
                m = p
                    .spawn((Transform::default().with_rotation(rot), Visibility::default()))
                    .with_children(|yaw| {
                        // glTF rigs face +Z; the server's facing convention is
                        // +X, hence the baked quarter-turn.
                        rig = yaw
                            .spawn((
                                SceneRoot(scene),
                                Transform::from_scale(Vec3::splat(scale) * stretch)
                                    .with_rotation(Quat::from_rotation_y(FRAC_PI_2)),
                                clips,
                            ))
                            .id();
                    })
                    .id();
            });
            if let Some(t) = tint {
                commands.entity(rig).try_insert(t);
            }
            if let Some(p) = parts {
                commands.entity(rig).try_insert(p);
            }
            if let Some(l) = player_look {
                commands.entity(rig).try_insert(look::apply::LookRig { look: l });
            }
            commands.entity(root).try_insert(Mover::new(rig, pos));
            model = Some(m);
        }
        EntityKind::Resource if e.tag.as_deref().is_some_and(nodes::is_node) => {
            let tag = e.tag.as_deref().unwrap_or("");
            let yaw = hash01(e.id * 7 + 1) * 6.283;
            // Where the ground lies under water, the spot stands on an islet
            // at the surface, never on the river bed.
            let sunk = terrain::water_level(act).map_or(0.0, |w| (w - pos.y).max(0.0));
            commands.entity(root).with_children(|p| {
                if sunk > 4.0 && tag != "pool_spring" {
                    p.spawn((
                        Transform::from_xyz(0.0, sunk, 0.0),
                        nodes::NodePending { tag: "islet".into(), variant: e.id },
                        Visibility::default(),
                    ));
                }
                p.spawn((
                    Transform::from_xyz(0.0, if sunk > 4.0 { sunk + 1.0 } else { 0.0 }, 0.0)
                        .with_scale(Vec3::splat(0.9 + hash01(e.id) * 0.3)).with_rotation(Quat::from_rotation_y(yaw)),
                    nodes::NodePending { tag: tag.to_string(), variant: e.id },
                    Visibility::default(),
                ));
            });
            nameplates::spawn_plate_within(commands, root, &nodes::label(tag), Color::srgb(0.80, 0.95, 0.78), 58.0, 260.0);
        }
        EntityKind::Resource => {
            let (path, scale) = if e.tag.as_deref() == Some("rock") {
                (ROCKS[(e.id % 3) as usize], ROCK_SCALE * (0.9 + hash01(e.id) * 0.4))
            } else {
                (tree_set(act)[(e.id % 3) as usize], TREE_SCALE * (0.9 + hash01(e.id) * 0.4))
            };
            let yaw = hash01(e.id * 7 + 1) * 6.283;
            commands.entity(root).with_children(|p| {
                p.spawn((
                    SceneRoot(
                        asset_server.load(GltfAssetLabel::Scene(0).from_asset(path.to_string())),
                    ),
                    Transform::from_scale(Vec3::splat(scale))
                        .with_rotation(Quat::from_rotation_y(yaw)),
                ));
            });
        }
    };

    // Health bar for anything that fights or lives; in a crowd only the
    // players drawn as full rigs carry one (B11, see `crowd`). Never the
    // local player: the unit frame shows it.
    if !is_me && crowd::wants_health_bar(e.kind, cheap) {
        let mut fill = Entity::PLACEHOLDER;
        let mut whole = Entity::PLACEHOLDER;
        let hurt = e.health < e.max_health;
        let m_fill = if e.kind == EntityKind::Player { &assets.m_bar_hp } else { &assets.m_bar_foe };
        commands.entity(root).with_children(|p| {
            let mut h = p.spawn((
                Transform::from_xyz(0.0, bar_height(grandeur(e)), 0.0),
                if hurt { Visibility::Inherited } else { Visibility::Hidden },
                Billboard,
            ));
            whole = h.id();
            h.with_children(|holder| {
                holder.spawn((
                    Mesh3d(assets.bar.clone()),
                    MeshMaterial3d(assets.m_bar_bg.clone()),
                    Transform::default().with_scale(Vec3::new(BAR_WIDTH + 2.0, 1.3, 1.0)),
                ));
                fill = holder
                    .spawn((
                        Mesh3d(assets.bar.clone()),
                        MeshMaterial3d(m_fill.clone()),
                        Transform::from_xyz(0.0, 0.0, 0.5).with_scale(Vec3::new(BAR_WIDTH, 1.0, 1.0)),
                    ))
                    .id();
            });
        });
        bar_fill = Some(fill);
        bar = Some(whole);
    }

    // Floating gold name over NPCs, WoW-style, so the Elder, Innkeeper and
    // Quartermaster can be told apart at a glance; pale blue names over the
    // other players near enough to be full rigs (B11: bounded by the rig
    // budget, block figures have none).
    if let Some(colour) = crowd::name_plate(e.kind, is_me, cheap) {
        if let Some(name) = e.name.as_deref() {
            let height = if e.kind == EntityKind::Npc { NAME_HEIGHT } else { PLAYER_NAME_HEIGHT };
            nameplates::spawn_plate(commands, root, name, colour, height);
        }
    }

    // Named rares and Omens are worth spotting from afar; an ordinary foe's
    // name shows once you are near enough to pick a fight.
    let grand = grandeur(e);
    let known = grand >= 4.0 || e.name.is_some() && grand > 1.0;
    if !known && e.health > 0 && matches!(e.kind, EntityKind::Enemy | EntityKind::Wildlife) {
        let name = e.name.clone().unwrap_or_else(|| win::pretty(e.tag.as_deref().unwrap_or("")));
        let colour = if e.kind == EntityKind::Enemy { Color::srgb(1.0, 0.66, 0.56) } else { Color::srgb(0.96, 0.90, 0.62) };
        if !name.is_empty() {
            nameplates::spawn_plate_within(commands, root, &name, colour, bar_height(grand) + 14.0, 330.0);
        }
    }
    if known {
        if let Some(name) = e.name.as_deref() {
            nameplates::spawn_plate(commands, root, name, Color::srgb(1.0, 0.52, 0.30), 46.0 + 40.0 * grand);
        }
    }

    if is_me {
        commands.entity(root).try_insert(PlayerTag);
    }
    let lod_cheap = (e.kind == EntityKind::Player && !is_me).then_some(cheap);
    Mirrored { root, model, bar_fill, bar, bar_shown: (e.health < e.max_health).into(), mount_model: None, dying_until: 0.0, lod_cheap }
}

/// Height above the root where NPC names float (above the rig's head).
const NAME_HEIGHT: f32 = 80.0;
/// Player names sit just above the health bar.
const PLAYER_NAME_HEIGHT: f32 = BAR_HEIGHT + 14.0;
/// "chasm_fiend" → "Chasm Fiend" for the target frame.
fn prettify_tag(tag: &str) -> String {
    tag.split('_')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Lines of chat history kept (the chat tabs filter this, so it has to hold
/// more than one screen).
pub(crate) const CHAT_KEEP: usize = 200;

/// Push a line into the rolling chat log, keeping at most `CHAT_KEEP` entries.
pub(crate) fn push_chat(session: &mut Session, line: String) {
    if session.chat_log.len() >= CHAT_KEEP {
        session.chat_log.pop_front();
    }
    session.chat_log.push_back(line);
    session.chat_total += 1;
}

/// Drain server messages, reconcile the entity set, update the HUD.
fn receive_from_server(
    mut commands: Commands,
    mut rx: NonSendMut<NetRx>,
    mut map: ResMut<EntityMap>,
    mut session: ResMut<Session>,
    assets: Res<RenderAssets>,
    asset_server: Res<AssetServer>,
    mut transforms: Query<&mut Transform>,
    mut combat: EventWriter<CombatEvt>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    terrain_q: Query<Entity, With<Terrain>>,
    loadouts: Query<&Loadout>,
    ground: Res<GroundDetail>,
    mut wins: ResMut<win::WinState>,
    mut fct_q: ResMut<fct::FctQueue>,
) {
    // Rebuild the terrain when the character's act changes (login or travel).
    let set_act = |commands: &mut Commands,
                       session: &mut Session,
                       meshes: &mut Assets<Mesh>,
                       materials: &mut Assets<StandardMaterial>,
                       act: Act| {
        if session.act == act {
            return;
        }
        session.act = act;
        for t in terrain_q.iter() {
            commands.entity(t).despawn_recursive();
        }
        spawn_act_scenery(commands, meshes, ground.clone(), materials, &asset_server, act);
    };
    let mut latest: Option<Vec<EntityState>> = None;
    while let Ok(msg) = rx.0.try_recv() {
        match msg {
            ServerMsg::Welcome { entity_id, character, is_dev } => {
                // A fresh session starts on the map until told otherwise.
                dungeon::set(None, 0);
                session.on_welcome(entity_id, &character, is_dev);
                // The browser gate (scripts/web_gate.py) reads this line.
                info!("[beta] in world as {}", character.name);
                set_act(&mut commands, &mut session, &mut meshes, &mut materials, character.act);
                push_chat(&mut session, format!("Welcome to {}, {}!", antediluvia_sim::travel::act_title(character.act), character.name));
                session.sheet = Some(character);
            }
            ServerMsg::Stats { character } => {
                // A class choice changes our model: force a respawn of our rig.
                if session.class != character.class {
                    if let Some(m) = session.my_id.and_then(|id| map.0.remove(&id)) {
                        commands.entity(m.root).despawn_recursive();
                    }
                }
                session.class = character.class;
                set_act(&mut commands, &mut session, &mut meshes, &mut materials, character.act);
                session.sheet = Some(character);
            }
            ServerMsg::LoginRejected { reason } => {
                if reason.contains("no character on this account") {
                    // First launch on this account: open the builder (C13).
                    // Not an error to show a new player: no chat line.
                    if session.builder.is_none() {
                        session.builder = Some(Builder::default());
                        info!("[beta] character builder open (new account)");
                    }
                } else {
                    warn!("[net] login rejected: {reason}");
                    if let Some(b) = session.builder.as_mut() {
                        b.submitted = false;
                        b.error = Some(reason.clone());
                    } else {
                        // No builder to show it in (an old cached build, a
                        // second tab): the status notice says it instead.
                        session.login_error = Some(reason.clone());
                    }
                    push_chat(&mut session, format!("Login rejected: {reason}"));
                }
            }
            ServerMsg::Notice { text } => {
                if text.starts_with("Discovered:") || text.contains("flagged for PvP") {
                    session.banner = Some((text.clone(), 5.0));
                }
                wins.on_notice(&text); // loot and vendor windows
                push_chat(&mut session, win::plain_words(&text));
            }
            ServerMsg::Chat { from, text } => push_chat(&mut session, format!("{from}: {text}")),
            ServerMsg::Snapshot { time_of_day, entities, .. } => {
                session.time_of_day = time_of_day;
                latest = Some(entities);
            }
            msg @ ServerMsg::GuildInfo { .. } => {
                win::on_server_msg(msg, &mut session, &mut wins);
            }
            ServerMsg::PartyInfo { members } => {
                session.party = members.clone();
                if members.is_empty() {
                    push_chat(&mut session, "Party disbanded.".into());
                } else {
                    push_chat(&mut session, format!("Party: {}", members.join(", ")));
                }
            }
            ServerMsg::Event { kind, src, dst, .. } => {
                // Claim the corpse-linger NOW, not in `apply_combat_events`.
                // The server drops a slain mob from the very next snapshot, and
                // the despawn sweep at the end of this system runs before any
                // other system reads this event — so with `dying_until` still
                // at zero the entity was deleted first and the death animation
                // never played at all.
                if kind == EventKind::Die {
                    if let Some(m) = map.0.get_mut(&src) {
                        m.dying_until = time.elapsed_secs() + CORPSE_LINGER_SECS;
                    }
                } else if kind == EventKind::LevelUp && session.my_id == Some(src) {
                    let lvl = session.sheet.as_ref().map_or(2, |s| s.level);
                    session.banner = Some((format!("LEVEL UP!  Level {lvl} Reached"), 4.5));
                }
                combat.send(CombatEvt { kind, src, dst });
            }
            ServerMsg::CastStart { ability, secs } => {
                let now = time.elapsed_secs();
                session.cast = (secs > 0.0).then(|| (ability, now, now + secs));
                if secs > 0.0 {
                    session.gcd = (now, now + 1.0);
                }
            }
            ServerMsg::AbilityUsed { ability, cooldown } => {
                let now = time.elapsed_secs();
                // A cast-time ability already ran its global cooldown.
                let was_cast = session.cast.take().is_some_and(|(id, _, _)| id == ability);
                if !was_cast {
                    session.gcd = (now, now + 1.0);
                }
                session.ability_cd.insert(ability, (now, now + cooldown));
            }
            // Auras on us or on what we hit (B2-3).
            ServerMsg::Auras { entity, auras } => wins.set_auras(entity, auras, time.elapsed_secs()),
            // Floating combat text (B2-2), emerald-gold heal bursts, and Combat Log tab.
            ServerMsg::CombatText { src, dst, amount, flags } => {
                if (flags & antediluvia_protocol::fct::HEAL) != 0 && amount > 0 {
                    session.heal_vfx.push(dst);
                }
                let src_me = session.my_id == Some(src);
                let dst_me = session.my_id == Some(dst);
                if let Some(line) = win::chattabs::format_combat_log(src_me, dst_me, amount, flags) {
                    push_chat(&mut session, line);
                }
                fct_q.0.push(fct::Pending { src, dst, amount, flags });
            }
            // Answer to the heartbeat (net.rs, B2-1).
            ServerMsg::Pong => debug!("[net] heartbeat answered"),
            // Into, out of, or further through a dungeon.
            ServerMsg::Instance { dungeon: id, bosses } => {
                let before = dungeon::here().map(|(d, _)| d.id);
                dungeon::set(id.as_deref(), bosses);
                let now = dungeon::here();
                if now.map(|(d, _)| d.id) != before {
                    if let Some((d, _)) = now {
                        wins.arrive(d.name, &format!("Levels {}-{}", d.levels.0, d.levels.1));
                    }
                }
                wins.dirty = true;
            }
            ServerMsg::TargetOf { id, name, hp, foe } => session.target_of = name.map(|n| (id, n, hp, foe)),
            ServerMsg::Telegraph { x, y, r, secs, kind } => session.teles.push(dungeon::Tele { x, y, r, secs, kind }),
            // beta-server-track (B05-B08): windows where there is one,
            // chat text for the rest.
            other => {
                if let Some(other) = link::on_server_msg(other, &mut session) {
                    win::on_server_msg(other, &mut session, &mut wins);
                }
            }
        }
    }

    if let Some(mut entities) = latest {
        let my_id = session.my_id;
        wins.radar(&entities, my_id); // minimap, markers, death prompt
        // Target frame: nearest living enemy within engage range.
        let me_pos = entities.iter().find(|e| Some(e.id) == my_id).map(|e| (e.x, e.y));
        // Nearest first, so when a whole crowd comes into view at once the
        // rig budget goes to the players closest to us (B11).
        if let Some((mx, my)) = me_pos {
            entities.sort_by(|a, b| crowd::dist2(a, mx, my).total_cmp(&crowd::dist2(b, mx, my)));
        }
        // Target (UI-16): living enemies within the sticky range, nearest
        // first; the current target is kept while it lives and stays near.
        session.enemies = me_pos.map_or_else(Vec::new, |(mx, my)| {
            let mut v: Vec<targeting::Cand> = entities
                .iter()
                .filter(|e| e.kind == EntityKind::Enemy && e.health > 0)
                .map(|e| (e, (e.x - mx).hypot(e.y - my)))
                .filter(|(_, dist)| *dist <= targeting::STICKY_RANGE)
                .map(|(e, dist)| targeting::Cand {
                    id: e.id,
                    dist,
                    label: e.name.clone().unwrap_or_else(|| prettify_tag(e.tag.as_deref().unwrap_or("Creature"))),
                    hp: e.health,
                    max: e.max_health,
                })
                .collect();
            v.sort_by(|a, b| a.dist.total_cmp(&b.dist));
            v
        });
        session.party_view = partyframes::party_rows(&session.party, &session.name, &entities);
        let pick = targeting::pick_target(session.target_id, &session.enemies);
        targeting::set_target(&mut session, pick);
        let mut seen: HashSet<u64> = HashSet::with_capacity(entities.len());
        let mut map_updates: Vec<(u64, Option<Entity>)> = Vec::new();
        // Crowd LOD is re-judged every snapshot: a stand-in that must change
        // is dropped here and respawned by the loop below in the same pass.
        let mut rigs = map.0.values().filter(|m| m.lod_cheap == Some(false)).count();
        let mut lod_forced: HashMap<u64, bool> = HashMap::new();
        if let Some((px, py)) = me_pos {
            for e in entities.iter().filter(|e| e.kind == EntityKind::Player && e.health > 0) {
                let Some(cheap) = map.0.get(&e.id).and_then(|m| m.lod_cheap) else { continue };
                let dist = Vec2::new(e.x - px, e.y - py).length();
                if let Some(want) = lod_swap(cheap, dist, rigs) {
                    if let Some(m) = map.0.remove(&e.id) {
                        commands.entity(m.root).despawn_recursive();
                    }
                    if want {
                        rigs -= 1;
                    } else {
                        rigs += 1;
                    }
                    lod_forced.insert(e.id, want);
                }
            }
        }
        for e in &entities {
            seen.insert(e.id);
            let is_me = Some(e.id) == my_id;
            match map.0.get(&e.id) {
                Some(m) => {
                    // Mirror the equipped weapon/chest onto the rig (players only).
                    if e.kind == EntityKind::Player {
                        let lo = Loadout {
                            weapon: e.weapon.clone(),
                            chest: e.chest.clone(),
                            back: e.back.clone(),
                            faction: e.faction.clone(),
                        };
                        if loadouts.get(m.root).map_or(true, |cur| *cur != lo) {
                            commands.entity(m.root).try_insert(lo);
                        }
                    }
                    // Movement smoothing: record the authoritative target;
                    // `smooth_motion` eases the transform toward it per frame.
                    commands.entity(m.root).try_insert(NetTarget {
                        pos: Vec3::new(e.x, terrain_height(session.act, e.x, e.y), e.y),
                        rot: e.rot,
                    });
                    if let Some(model) = m.model {
                        if let Ok(mut t) = transforms.get_mut(model) {
                            // Rider sits on the wolf's back while mounted.
                            t.translation.y = if e.mounted { 16.0 } else { 0.0 };
                        }
                    }
                    // Mount model appears/disappears with the flag (C06).
                    match (e.mounted, m.mount_model) {
                        (true, None) => {
                            // Species-appropriate model (C07 keyword map).
                            let sp = e.mount_species.as_deref().unwrap_or("wolf");
                            let (path, scale) = if ["bear", "mammoth", "mastodon", "behemoth", "ox", "auroch", "bull", "bison"]
                                .iter().any(|k| sp.contains(k))
                            {
                                ("models/wildlife/Bull.gltf", 32.0)
                            } else if ["cat", "smilodon", "panther", "lion", "fox"].iter().any(|k| sp.contains(k)) {
                                ("models/wildlife/Fox.gltf", 30.0)
                            } else {
                                ("models/wildlife/Wolf.gltf", 26.0)
                            };
                            let wolf = commands
                                .spawn((
                                    SceneRoot(asset_server.load(
                                        GltfAssetLabel::Scene(0).from_asset(path.to_string()),
                                    )),
                                    Transform::from_scale(Vec3::splat(scale))
                                        .with_rotation(Quat::from_rotation_y(-e.rot + std::f32::consts::FRAC_PI_2)),
                                ))
                                .id();
                            commands.entity(m.root).add_child(wolf);
                            map_updates.push((e.id, Some(wolf)));
                        }
                        (false, Some(wolf)) => {
                            commands.entity(wolf).despawn_recursive();
                            map_updates.push((e.id, None));
                        }
                        _ => {}
                    }
                    if let (Some(fill), true) = (m.bar_fill, e.max_health > 0) {
                        if let Ok(mut t) = transforms.get_mut(fill) {
                            let frac = (e.health.max(0) as f32 / e.max_health as f32).clamp(0.0, 1.0);
                            t.scale.x = BAR_WIDTH * frac;
                            t.translation.x = -(BAR_WIDTH * (1.0 - frac)) * 0.5;
                        }
                        if let Some(mut b) = m.bar.and_then(|b| commands.get_entity(b)) {
                            let hurt = e.health < e.max_health && e.health > 0;
                            if m.bar_shown.swap(hurt, std::sync::atomic::Ordering::Relaxed) != hurt {
                                b.try_insert(if hurt { Visibility::Inherited } else { Visibility::Hidden });
                            }
                        }
                    }
                }
                None => {
                    let cheap = e.kind == EntityKind::Player
                        && !is_me
                        && match lod_forced.get(&e.id) {
                            Some(want) => *want,
                            None => {
                                let c = me_pos.map_or(false, |(px, py)| {
                                    lod_initial(Vec2::new(e.x - px, e.y - py).length(), rigs)
                                });
                                if !c {
                                    rigs += 1;
                                }
                                c
                            }
                        };
                    let m = spawn_visual(&mut commands, &assets, &asset_server, e, is_me, session.act, cheap);
                    if e.kind == EntityKind::Player {
                        commands
                            .entity(m.root)
                            .try_insert(Loadout {
                                weapon: e.weapon.clone(),
                                chest: e.chest.clone(),
                                back: e.back.clone(),
                                faction: e.faction.clone(),
                            });
                    }
                    map.0.insert(e.id, m);
                }
            }
        }
        for (id, v) in map_updates {
            if let Some(m) = map.0.get_mut(&id) {
                m.mount_model = v;
            }
        }
        // Despawn entities that left the AoI / zone / died — but let anything
        // mid-death-animation linger as a corpse until its timer runs out.
        let now = time.elapsed_secs();
        let gone: Vec<u64> = map
            .0
            .iter()
            .filter(|(id, m)| !seen.contains(id) && now >= m.dying_until)
            .map(|(id, _)| *id)
            .collect();
        for id in gone {
            if let Some(m) = map.0.remove(&id) {
                commands.entity(m.root).despawn_recursive();
            }
        }
    }
}

/// Read the keyboard and send movement intent + attacks + casts. Movement is
/// camera-relative (WoW-style) and only sent when the direction changes.
/// Chat mode (Enter-to-chat) steals all keys while active.
fn send_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut jump: ResMut<PlayerJump>,
    tx: Res<NetTx>,
    orbit: Res<Orbit>,
    session: Res<Session>,
    time: Res<Time>,
    mut sent: Local<(Vec2, f32)>,
    mut autorun: Local<bool>,
    colliders: Res<PropColliders>,
    mut steps: ResMut<predict::Predictor>,
    q_me: Query<&Transform, With<PlayerTag>>,
    menu_open: Res<menu::MenuOpen>,
    touch_move: Res<touch::TouchMove>,
    mut wins: ResMut<win::WinState>,
) {
    // Ground-plane position of the local player, for prop collision tests.
    let me_pos = steps.at().map(|p| Vec2::new(p.x, p.y)).or_else(|| q_me.get_single().ok().map(|t| Vec2::new(t.translation.x, t.translation.z))).unwrap_or(Vec2::ZERO);
    // While chat, the dev console or the builder owns the keyboard, game keys
    // are disabled (typing "heal" in the console used to press H and E).
    if session.typing() {
        // Still send zero movement if we were moving.
        if sent.0 != Vec2::ZERO {
            *sent = (Vec2::ZERO, time.elapsed_secs());
            steps.steer = Vec2::ZERO;
            tx.send(ClientMsg::Move { dx: 0.0, dy: 0.0 });
        }
        *autorun = false;
        return;
    }

    let now = time.elapsed_secs();

    let mut f = 0i8; // forward/back
    let mut s = 0i8; // strafe
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        f += 1;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        f -= 1;
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        s -= 1;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        s += 1;
    }
    // Touch joystick (touch.rs), quantized onto the same grid and summed
    // with the keys so both work at once.
    let (tf, ts) = touch::quantize_stick(touch_move.0);
    f = (f + tf).clamp(-1, 1);
    s = (s + ts).clamp(-1, 1);

    // R keeps walking until a step forward or back (or R again) ends it.
    if keys.just_pressed(KeyCode::KeyR) {
        *autorun = !*autorun;
    } else if f != 0 {
        *autorun = false;
    } else if *autorun {
        f = 1;
    }

    // Camera forward projected onto the ground, in server coords (x, y=z).
    let fwd = Vec2::new(-orbit.yaw.sin(), -orbit.yaw.cos());
    let right = Vec2::new(-fwd.y, fwd.x);
    let dir = (fwd * f as f32 + right * s as f32).normalize_or_zero();
    // Following someone: any step of your own ends it.
    let mut dir = dir;
    if wins.follow.is_some() {
        let them = wins.blips.iter().find(|b| b.kind == EntityKind::Player && b.name.as_deref().is_some_and(|n| wins.follow.as_deref().is_some_and(|f| f.eq_ignore_ascii_case(n)))).map(|b| Vec2::new(b.x, b.y));
        match gesture::follow_step(me_pos, them).filter(|_| dir == Vec2::ZERO && wins.me_health > 0) {
            Some(step) => dir = step,
            None => {
                wins.follow = None;
                wins.dirty = true;
            }
        }
    }
    let dir = deflect_around_props(dir, &me_pos, &colliders).normalize_or_zero();
    // Starting and stopping go out at once; a turn of the camera or a scrape
    // along a wall at most fifteen times a second.
    let halted = (dir == Vec2::ZERO) != (sent.0 == Vec2::ZERO);
    if halted || (dir.dot(sent.0) < 0.9995 && dir != Vec2::ZERO && now - sent.1 > 0.066) {
        *sent = (dir, now);
        steps.steer = dir;
        tx.send(ClientMsg::Move { dx: dir.x, dy: dir.y });
    }
    // Space is JUMP only. It used to also fire Attack and burn the ability
    // cooldown on the same press, which is what made jumping feel glitchy —
    // every hop swung your weapon. Attack now lives on left-click.
    if keys.just_pressed(KeyCode::Space) {
        jump.start.get_or_insert(now); // ignored while already mid-air
    }
    if keys.just_pressed(KeyCode::KeyE) {
        tx.send(ClientMsg::Talk);
    }
    if keys.just_pressed(KeyCode::KeyX) {
        tx.send(ClientMsg::Emote { emote: "sit".into(), target: None });
    }
    // Mount moved from M to H when M became the world map (classic binding).
    if keys.just_pressed(KeyCode::KeyH) {
        tx.send(ClientMsg::Mount);
    }
    // Tame the current target (C07): needs a lasso and a weakened tameable
    // beast; the server enforces all the gates and replies with a notice.
    if keys.just_pressed(KeyCode::KeyT) {
        if let Some(target) = session.target_id {
            tx.send(ClientMsg::Tame { target });
        }
    }
    // Action bar (B03): keys 1-9 and 0 cast the class kit in slot order.
    // The server decides; its `AbilityUsed` reply starts the cooldown sweep.
    // Not while the escape menu, builder or dev console owns the keyboard.
    let keys_free = !menu_open.0 && session.builder.is_none() && session.dev_input.is_none();
    if let Some(class) = session.class.filter(|_| keys_free) {
        let bar = class_bar(class);
        for (key, ab) in BAR_KEYS.iter().zip(bar.iter()) {
            if keys.just_pressed(*key) {
                tx.send(ClientMsg::Cast { ability: ab.id.into() });
            }
        }
    }
    // (Classless in-world F1–F4 pick removed — class is chosen in the
    // character builder now, C13.)
}
/// Dev console (C14): backquote toggles a one-line command input on dev
/// accounts. Commands: tp X Y | give ITEM [N] | level N | heal | spawn TAG |
/// kill | god | xp N | questdone ID | time T | travel ACT. Server re-checks authorization.
fn dev_console(
    mut kb_events: EventReader<KeyboardInput>,
    keys: Res<ButtonInput<KeyCode>>,
    mut session: ResMut<Session>,
    tx: Res<NetTx>,
) {
    if !session.is_dev {
        return;
    }
    if keys.just_pressed(KeyCode::Backquote) {
        session.dev_input = match session.dev_input {
            None => Some(String::new()),
            Some(_) => None,
        };
        kb_events.clear();
        let msg = if session.dev_input.is_some() {
            "[dev] console open - tp X Y | give ITEM N | level N | heal | spawn TAG | kill | god | xp N | questdone ID | time T | travel ACT | dungeon ID (cloister, vaults, barrow, underforge, archive)"
        } else {
            "[dev] console closed"
        };
        push_chat(&mut session, msg.into());
        return;
    }
    if session.dev_input.is_none() {
        return;
    }
    let mut submit = false;
    for ev in kb_events.read() {
        if !ev.state.is_pressed() {
            continue;
        }
        let inp = session.dev_input.as_mut().unwrap();
        match &ev.logical_key {
            bevy::input::keyboard::Key::Character(c) if c != "`" => inp.push_str(c),
            bevy::input::keyboard::Key::Space => inp.push(' '),
            bevy::input::keyboard::Key::Backspace => { inp.pop(); }
            bevy::input::keyboard::Key::Enter => submit = true,
            _ => {}
        }
    }
    if !submit {
        return;
    }
    let line = session.dev_input.take().unwrap_or_default();
    if !dispatch_dev_line(&line, &tx) && !line.trim().is_empty() {
        push_chat(&mut session, format!("[dev] bad command: {line}"));
    }
}

/// Parse one dev-console line and send it. Returns false on a bad command.
fn dispatch_dev_line(line: &str, tx: &NetTx) -> bool {
    let parts: Vec<&str> = line.split_whitespace().collect();
    let cmd = match parts.as_slice() {
        ["tp", x, y] => x.parse().ok().zip(y.parse().ok()).map(|(x, y)| DevCmd::Teleport { x, y }),
        ["give", item] => Some(DevCmd::GiveItem { item: item.to_string(), n: 1 }),
        ["give", item, n] => n.parse().ok().map(|n| DevCmd::GiveItem { item: item.to_string(), n }),
        ["level", n] => n.parse().ok().map(|level| DevCmd::SetLevel { level }),
        ["heal"] => Some(DevCmd::Heal),
        ["spawn", tag] => Some(DevCmd::SpawnMob { tag: tag.to_string() }),
        ["kill"] => Some(DevCmd::KillTarget),
        ["god"] => Some(DevCmd::Godmode),
        ["xp", n] => n.parse().ok().map(|amount| DevCmd::GiveXp { amount }),
        ["questdone", id] => Some(DevCmd::QuestComplete { id: id.to_string() }),
        ["dungeon", "leave"] => {
            tx.send(ClientMsg::DungeonLeave);
            return true;
        }
        ["dungeon", id] => {
            let Some(d) = antediluvia_sim::dungeons::dungeon(id) else { return false };
            tx.send(ClientMsg::Dev { cmd: DevCmd::Teleport { x: d.at.x, y: d.at.y } });
            tx.send(ClientMsg::DungeonEnter { id: d.id.to_string() });
            return true;
        }
        ["time", t] => t.parse().ok().map(|t| DevCmd::TimeOfDay { t }),
        ["travel", a] => {
            let act = match *a {
                "eden" => Some(Act::Eden),
                "hermon" => Some(Act::Hermon),
                "nephilim" => Some(Act::Nephilim),
                "enoch" => Some(Act::Enoch),
                "flood" => Some(Act::Flood),
                _ => None,
            };
            match act {
                Some(act) => {
                    tx.send(ClientMsg::Travel { act });
                    return true;
                }
                None => return false,
            }
        }
        _ => None,
    };
    match cmd {
        Some(c) => {
            tx.send(ClientMsg::Dev { cmd: c });
            true
        }
        None => false,
    }
}

/// Dev autopilot: `ANTEDILUVIA_AUTOCMD="god;time 0.35;travel flood;tp 1 2"`
/// runs one console command every 3 s — reliable scripted verification
/// without synthetic keyboard events.
#[derive(Resource)]
struct AutoCmd {
    cmds: std::collections::VecDeque<String>,
    next_at: f32,
    /// Keys held down for a while ("hold WD 2.5"), and until when.
    held: Vec<(KeyCode, f32)>,
}

/// "W", "7", "Space": the keys a scripted run can press.
fn key_named(k: &str) -> Option<KeyCode> {
    use KeyCode::*;
    const LETTERS: [KeyCode; 26] = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV,
        KeyW, KeyX, KeyY, KeyZ,
    ];
    const DIGITS: [KeyCode; 10] = [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
    match k {
        "Space" => Some(Space),
        "Escape" => Some(Escape),
        "Tab" => Some(Tab),
        "Enter" => Some(Enter),
        _ => match k.as_bytes() {
            [c @ b'A'..=b'Z'] => Some(LETTERS[(c - b'A') as usize]),
            [c @ b'0'..=b'9'] => Some(DIGITS[(c - b'0') as usize]),
            _ => None,
        },
    }
}

fn dev_autocmd(
    time: Res<Time>,
    ac: Option<ResMut<AutoCmd>>,
    tx: Res<NetTx>,
    mut wins: ResMut<win::WinState>,
    mut session: ResMut<Session>,
    mut orbit: ResMut<Orbit>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut opts: ResMut<options::Options>,
) {
    let Some(mut ac) = ac else { return };
    let now = time.elapsed_secs();
    ac.held.retain(|(k, until)| {
        if now >= *until {
            keys.release(*k);
        }
        now < *until
    });
    if now < ac.next_at {
        return;
    }
    if let Some(line) = ac.cmds.pop_front() {
        info!("[autocmd] {line}");
        // A leading '/' means "type this into chat"; anything else is a dev
        // console line. Lets a scripted run drive party/bank/mail/trade too.
        if let Some(arg) = line.strip_prefix("look ") {
            // "look random", "look name Enoch", "look create": drive the
            // character builder in a windowless run.
            if let Some(b) = session.builder.as_mut() {
                look::builder::autocmd(b, arg);
            }
        } else if let Some(arg) = line.strip_prefix("cam ") {
            // "cam 1400 0.9": pull the camera back for a crowd shot (B11).
            if let Some((dist, pitch)) = crowd::parse_cam(arg) {
                orbit.dist = dist;
                if let Some(p) = pitch {
                    orbit.pitch = p;
                }
            }
        } else if let Some(arg) = line.strip_prefix("ui ") {
            // "ui bags", "ui only map", "ui close", "ui menu": open windows
            // without a key press (windowless screenshot runs).
            for m in wins.autocmd(arg, session.act) {
                tx.send(m);
            }
        } else if let Some(arg) = line.strip_prefix("link ") {
            // "link open", "link code", "link type ABCD2345": the code panel.
            match arg.split_once(' ').unwrap_or((arg, "")) {
                ("open", _) => session.link.open = true,
                ("code", _) => tx.send(ClientMsg::LinkCode),
                ("type", t) => session.link.typed = link::clean(t),
                ("use", t) => tx.send(ClientMsg::LinkRedeem { code: t.into() }),
                _ => session.link.open = false,
            }
        } else if let Some(arg) = line.strip_prefix("press ") {
            // "press B": one tap of a real key, through the same input the
            // keyboard feeds.
            if let Some(k) = key_named(arg.trim()) {
                keys.press(k);
                ac.held.push((k, now + 0.1));
            }
        } else if let Some((names, secs)) = line.strip_prefix("hold ").and_then(|a| a.split_once(' ')) {
            // "hold WD 2.5": hold keys down for some seconds.
            let secs: f32 = secs.trim().parse().unwrap_or(1.0);
            for k in names.chars().filter_map(|c| key_named(&c.to_string())) {
                keys.press(k);
                ac.held.push((k, now + secs));
            }
        } else if let Some(arg) = line.strip_prefix("opt ") {
            // "opt detail=0 size=130": the Options window's buttons.
            *opts = options::Options::from_line(arg);
        } else if line == "tab" {
            // The Tab key (UI-16), for windowless runs.
            let next = targeting::tab_target(session.target_id, &session.enemies);
            targeting::set_target(&mut session, next);
        } else if line.starts_with('/') {
            let feedback = dispatch_chat_line(&line, &tx, &mut session);
            push_local(&mut session, feedback);
        } else {
            dispatch_dev_line(&line, &tx);
        }
        ac.next_at = now + 3.0;
    }
}

/// Enter-to-chat: toggle chat mode, receive character input, send on Enter.
fn chat_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut kb_events: EventReader<KeyboardInput>,
    mut session: ResMut<Session>,
    tx: Res<NetTx>,
    wins: Res<win::WinState>,
) {
    if session.builder.is_some() || session.dev_input.is_some() {
        return; // builder (C13) or dev console (C14) owns the keyboard
    }
    if keys.just_pressed(KeyCode::Enter) {
        if session.chat_active {
            // Send the message if non-empty, then close chat.
            let text = session.chat_input.trim().to_string();
            if !text.is_empty() {
                // On a channel tab, plain text goes to that channel.
                let feedback = dispatch_chat_line(&win::chattabs::route(&text, wins.chat_tab), &tx, &mut session);
                push_local(&mut session, feedback);
            }
            session.chat_input.clear();
            session.chat_active = false;
        } else {
            session.chat_active = true;
        }
        return;
    }
    if keys.just_pressed(KeyCode::Escape) && session.chat_active {
        session.chat_input.clear();
        session.chat_active = false;
        return;
    }
    if !session.chat_active {
        // Drain so they don't pile up.
        kb_events.clear();
        return;
    }
    // Backspace.
    if keys.just_pressed(KeyCode::Backspace) {
        session.chat_input.pop();
    }
    // Character input via KeyboardInput logical_key.
    for ev in kb_events.read() {
        if !ev.state.is_pressed() {
            continue;
        }
        if let bevy::input::keyboard::Key::Character(ref s) = ev.logical_key {
            for ch in s.chars() {
                if !ch.is_control() {
                    session.chat_input.push(ch);
                }
            }
        } else if ev.logical_key == bevy::input::keyboard::Key::Space {
            session.chat_input.push(' ');
        }
    }
}

/// Parse one chat line, send what it sends, and return the local feedback to
/// print (usage, "Unknown command", `/help`). Split out of `chat_input` so the
/// scripted driver (`ANTEDILUVIA_AUTOCMD`) can exercise every slash command
/// without synthesising keystrokes — GUI keystroke injection is unsafe here,
/// it lands in whatever window happens to be focused. The parsing itself is
/// `chatcmd::parse` (pure, unit-tested).
pub fn dispatch_chat_line(text: &str, tx: &NetTx, session: &mut Session) -> Option<String> {
    let out = chatcmd::parse(text);
    session.asides.extend(out.aside);
    for m in out.send {
        tx.send(m);
    }
    out.local
}

/// Print `dispatch_chat_line` feedback into the chat log, one entry per line,
/// marked as local so every chat tab shows it.
fn push_local(session: &mut Session, feedback: Option<String>) {
    for line in feedback.iter().flat_map(|f| f.lines()) {
        push_chat(session, format!("{}{line}", chatcmd::LOCAL));
    }
}

/// Does the camera get this mouse input? A drag that began over the UI
/// (a window, the HUD, the menu) belongs to the UI for its whole length, and
/// the wheel belongs to whatever UI is under the pointer (UI-06).
fn camera_owns_mouse(drag_started_on_ui: bool, pointer_on_ui: bool, menu_open: bool) -> (bool, bool) {
    let drag = !drag_started_on_ui && !menu_open;
    let wheel = !pointer_on_ui && !menu_open;
    (drag, wheel)
}

/// WoW-style third-person camera: right-drag orbits, wheel zooms, always
/// looking at the player.
#[allow(clippy::too_many_arguments)]
fn orbit_camera(
    buttons: Res<ButtonInput<MouseButton>>,
    mut motion: EventReader<MouseMotion>,
    mut wheel: EventReader<MouseWheel>,
    mut orbit: ResMut<Orbit>,
    mut cam: Query<&mut Transform, (With<MainCamera>, Without<PlayerTag>)>,
    player: Query<&Transform, With<PlayerTag>>,
    wins: Res<win::WinState>,
    menu_open: Res<menu::MenuOpen>,
    mut drag_on_ui: Local<bool>,
    mut touch_look: ResMut<touch::TouchLookDelta>,
    blockers: Option<Res<CameraBlockers>>,
    session: Res<Session>,
    time: Res<Time>,
    opts: Res<options::Options>,
    mut cam_pull: Local<f32>,
) {
    let turn = opts.camera as f32 / 100.0;
    let tilt = if opts.invert { -turn } else { turn };
    if *cam_pull <= 0.0 {
        *cam_pull = 1.0;
    }
    if buttons.get_just_pressed().next().is_some() {
        *drag_on_ui = wins.pointer_busy || menu_open.0;
    }
    let (drag_ok, wheel_ok) = camera_owns_mouse(*drag_on_ui, wins.pointer_busy, menu_open.0);
    // Touch drag on the right half (touch.rs fills TouchLookDelta). Same
    // Orbit resource and pitch clamp as the mouse drag below.
    if touch_look.0 != Vec2::ZERO {
        orbit.yaw -= touch_look.0.x * 0.006 * turn;
        orbit.pitch = (orbit.pitch + touch_look.0.y * 0.005 * tilt).clamp(0.08, 1.35);
        touch_look.0 = Vec2::ZERO;
    }
    // Press-and-drag with ANY button orbits both axes — WoW-style. Left is
    // included because on a trackpad a plain press-drag is the natural gesture
    // and right-drag is awkward; a left press that doesn't travel far is
    // treated as a click (attack) by `mouse_click_attack` instead.
    if drag_ok
        && (buttons.pressed(MouseButton::Left)
            || buttons.pressed(MouseButton::Right)
            || buttons.pressed(MouseButton::Middle))
    {
        for m in motion.read() {
            orbit.yaw -= m.delta.x * 0.005 * turn;
            orbit.pitch = (orbit.pitch + m.delta.y * 0.004 * tilt).clamp(0.08, 1.35);
        }
    } else {
        motion.clear();
    }
    // Trackpad: two-finger swipe. Horizontal turns the camera (standard),
    // vertical zooms. Pixel-unit scrolls (trackpad) are small, so scale up.
    for w in wheel.read() {
        if !wheel_ok {
            continue; // scrolls the window / chat under the pointer instead
        }
        let k = match w.unit {
            bevy::input::mouse::MouseScrollUnit::Line => (1.0, 30.0),
            bevy::input::mouse::MouseScrollUnit::Pixel => (0.02, 1.2),
        };
        orbit.yaw -= w.x * k.0;
        orbit.dist = (orbit.dist - w.y * k.1).clamp(140.0, 900.0);
    }

    let Ok(mut cam_t) = cam.get_single_mut() else { return };
    let target = match player.get_single() {
        Ok(t) => t.translation + Vec3::Y * 26.0,
        Err(_) => Vec3::ZERO,
    };
    let offset = Vec3::new(
        orbit.dist * orbit.pitch.cos() * orbit.yaw.sin(),
        orbit.dist * orbit.pitch.sin(),
        orbit.dist * orbit.pitch.cos() * orbit.yaw.cos(),
    );
    // v0.12: pull in in front of a wall or roof between you and the camera
    // (smoothly back out when it clears), and never sink below the ground.
    let want = blockers.map_or(1.0, |b| b.clear_fraction(target, target + offset));
    let k = if want < *cam_pull { 1.0 } else { (time.delta_secs() * 4.0).min(1.0) };
    *cam_pull += (want - *cam_pull) * k;
    let mut eye = target + offset * cam_pull.max(0.06);
    let ground = terrain_height(session.act, eye.x, eye.z) + 6.0;
    if eye.y < ground {
        eye.y = ground;
    }
    *cam_t = Transform::from_translation(eye).looking_at(target, Vec3::Y);
}

/// Buildings the camera may not pass through (v0.12): each is the inverse
/// of the building's transform, its local mesh bounds, and a ground circle
/// for a cheap first rejection.
#[derive(Resource, Default)]
struct CameraBlockers {
    boxes: Vec<(bevy::math::Affine3A, Vec3, Vec3, Vec2, f32)>,
}

impl CameraBlockers {
    /// Fraction (0..1) of the segment `a -> b` that is clear of buildings.
    fn clear_fraction(&self, a: Vec3, b: Vec3) -> f32 {
        let mut best = 1.0f32;
        let seg_mid = Vec2::new((a.x + b.x) * 0.5, (a.z + b.z) * 0.5);
        let seg_half = Vec2::new(a.x - b.x, a.z - b.z).length() * 0.5;
        for (inv, lo, hi, c, r) in &self.boxes {
            if c.distance(seg_mid) > r + seg_half + 10.0 {
                continue;
            }
            let la = inv.transform_point3(a);
            let lb = inv.transform_point3(b);
            if let Some(t) = slab_hit(la, lb, *lo - Vec3::splat(6.0), *hi + Vec3::splat(6.0)) {
                best = best.min(t);
            }
        }
        best
    }
}

/// Entry parameter (0..1) of segment `a -> b` into the box `lo..hi`, if any.
/// A segment that starts inside reports 0.
fn slab_hit(a: Vec3, b: Vec3, lo: Vec3, hi: Vec3) -> Option<f32> {
    let d = b - a;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for i in 0..3 {
        if d[i].abs() < 1e-6 {
            if a[i] < lo[i] || a[i] > hi[i] {
                return None;
            }
        } else {
            let (mut n, mut f) = ((lo[i] - a[i]) / d[i], (hi[i] - a[i]) / d[i]);
            if n > f {
                std::mem::swap(&mut n, &mut f);
            }
            t0 = t0.max(n);
            t1 = t1.min(f);
            if t0 > t1 {
                return None;
            }
        }
    }
    Some(t0)
}

/// When a spawned glTF scene's `AnimationPlayer` appears, walk up its ancestry
/// to the `RigClips` scene root, build a three-node animation graph
/// (idle/run/attack), start Idle looping, and record the node indices so the
/// movement/attack systems can drive the rig.
fn attach_rigs(
    mut commands: Commands,
    mut added: Query<(Entity, &mut AnimationPlayer), Added<AnimationPlayer>>,
    parents: Query<&Parent>,
    clips: Query<&RigClips>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    for (ent, mut player) in added.iter_mut() {
        // Ascend to the SceneRoot entity carrying this rig's clip handles.
        let mut cur = ent;
        let rig_ent = loop {
            if clips.get(cur).is_ok() {
                break Some(cur);
            }
            match parents.get(cur) {
                Ok(p) => cur = p.get(),
                Err(_) => break None,
            }
        };
        let Some(rig_ent) = rig_ent else { continue };
        let Ok(rc) = clips.get(rig_ent) else { continue };

        let mut clip_list = vec![
            rc.idle.clone(),
            rc.run.clone(),
            rc.attack.clone(),
            rc.death.clone(),
        ];
        let hit_idx = rc.hit.as_ref().map(|h| {
            let idx = clip_list.len();
            clip_list.push(h.clone());
            idx
        });
        let cast_idx = rc.cast.as_ref().map(|c| {
            let idx = clip_list.len();
            clip_list.push(c.clone());
            idx
        });
        let (graph, nodes) = AnimationGraph::from_clips(clip_list);
        let mut transitions = AnimationTransitions::new();
        transitions.play(&mut player, nodes[0], Duration::ZERO).repeat();
        // The scene can be despawned (AoI cull / zone travel) in the same frame
        // its AnimationPlayer appears — try_insert instead of panicking (B0003).
        commands
            .entity(ent)
            .try_insert((AnimationGraphHandle(graphs.add(graph)), transitions));
        commands.entity(rig_ent).try_insert(RigAnim {
            player: ent,
            idle: nodes[0],
            run: nodes[1],
            attack: nodes[2],
            death: nodes[3],
            hit: hit_idx.map(|i| nodes[i]),
            cast: cast_idx.map(|i| nodes[i]),
        });
    }
}

/// Crossfade each character between Idle and Running based on how far its
/// root actually moved (server-authoritative positions), unless an attack
/// one-shot currently owns the rig.
fn animate_movement(
    time: Res<Time>,
    mut movers: Query<(&Transform, &mut Mover), With<ServerEnt>>,
    rigs: Query<&RigAnim>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let now = time.elapsed_secs();
    for (t, mut mv) in movers.iter_mut() {
        let moved = (t.translation - mv.last).length();
        mv.last = t.translation;
        let Ok(rig) = rigs.get(mv.rig) else { continue };
        let Ok((mut player, mut trans)) = players.get_mut(rig.player) else { continue };

        if mv.down {
            continue;
        }
        let want_run = moved > 0.05;
        if want_run && (mv.emoting || mv.sit.is_some()) {
            mv.attack_until = 0.0;
            mv.was_attacking = true;
            mv.emoting = false;
            mv.sit = None;
        }
        if now < mv.attack_until {
            mv.was_attacking = true;
            mv.sit = None;
            continue;
        }
        mv.emoting = false;
        if mv.sit.is_some() {
            continue;
        }
        if want_run != mv.moving || mv.was_attacking {
            mv.moving = want_run;
            mv.was_attacking = false;
            let node = if want_run { rig.run } else { rig.idle };
            trans
                .play(&mut player, node, Duration::from_millis(150))
                .repeat();
        }
    }
}

/// Play the local player's attack/cast animation immediately when an action-bar
/// ability key (1-9, 0) is pressed (never on Space/jump or while typing).
fn trigger_attack_anim(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    session: Res<Session>,
    mut me: Query<&mut Mover, With<PlayerTag>>,
    rigs: Query<&RigAnim>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
    mut commands: Commands,
    mut audio: ResMut<AudioAssets>,
) {
    if session.chat_active || session.builder.is_some() || session.dev_input.is_some() {
        return;
    }
    let primary = keys.just_pressed(KeyCode::Digit1);
    let ability = [
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
        KeyCode::Digit0,
    ]
    .into_iter()
    .any(|k| keys.just_pressed(k));
    if !primary && !ability {
        return;
    }
    // UI click for the bar press itself (C12).
    one_shot(&mut commands, &mut audio, Pool::Click, 0.0);
    let Ok(mut mv) = me.get_single_mut() else { return };
    let Ok(rig) = rigs.get(mv.rig) else { return };
    let Ok((mut player, mut trans)) = players.get_mut(rig.player) else { return };
    let node = if ability { rig.cast.unwrap_or(rig.attack) } else { rig.attack };
    trans.play(&mut player, node, Duration::from_millis(40));
    mv.attack_until = time.elapsed_secs() + 0.7;
}

/// How far the cursor has travelled since the left button went down. Under
/// this many pixels on release counts as a click (attack); more than this and
/// the gesture was a camera drag, so no attack fires.
#[derive(Resource, Default)]
struct LeftDrag {
    travel: f32,
}
const CLICK_SLOP: f32 = 6.0;

/// Left-click attacks; left-press-and-drag rotates the camera (handled in
/// `orbit_camera`). Splitting them this way is what WoW does, and it frees
/// Space to be a real jump.
fn mouse_click_attack(
    buttons: Res<ButtonInput<MouseButton>>,
    mut motion: EventReader<MouseMotion>,
    mut drag: ResMut<LeftDrag>,
    mut cooldowns: ResMut<Cooldowns>,
    time: Res<Time>,
    mut session: ResMut<Session>,
    menu_open: Res<menu::MenuOpen>,
    tx: Res<NetTx>,
    mut wins: ResMut<win::WinState>,
    map: Res<EntityMap>,
    roots: Query<&GlobalTransform>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    windows: Query<&Window>,
) {
    // The character builder, menu, and chat own the input while they're up;
    // so does a window under the pointer (a click on a button is not a swing).
    if session.builder.is_some() || session.dev_input.is_some() || session.chat_active || menu_open.0 || wins.pointer_busy {
        motion.clear();
        return;
    }
    if buttons.just_pressed(MouseButton::Left) {
        drag.travel = 0.0;
    }
    if buttons.pressed(MouseButton::Left) {
        for m in motion.read() {
            drag.travel += m.delta.length();
        }
    } else {
        motion.clear();
    }
    if buttons.just_released(MouseButton::Left) && drag.travel < CLICK_SLOP {
        // A click on an enemy also selects it (UI-16).
        let cursor = windows.iter().next().and_then(|w| w.cursor_position());
        if let (Some(cursor), Ok((camera, cam_xf))) = (cursor, cam.get_single()) {
            let on_screen: Vec<(u64, Vec2)> = session
                .enemies
                .iter()
                .filter_map(|e| {
                    let root = roots.get(map.0.get(&e.id)?.root).ok()?;
                    let p = camera.world_to_viewport(cam_xf, root.translation() + Vec3::Y * 30.0).ok()?;
                    Some((e.id, p))
                })
                .collect();
            if let Some(id) = targeting::pick_on_screen(cursor, &on_screen) {
                targeting::set_target(&mut session, Some(id));
            } else if session.target_id.is_none() {
                // With no foe about, a click on someone means them: a player
                // opens their card, a villager starts to talk.
                let folk: Vec<(u64, Vec2)> = wins
                    .blips
                    .iter()
                    .filter(|b| b.name.is_some() && matches!(b.kind, EntityKind::Player | EntityKind::Npc))
                    .filter_map(|b| {
                        let root = roots.get(map.0.get(&b.id)?.root).ok()?;
                        let p = camera.world_to_viewport(cam_xf, root.translation() + Vec3::Y * 30.0).ok()?;
                        Some((b.id, p))
                    })
                    .collect();
                let hit = targeting::pick_on_screen(cursor, &folk).and_then(|id| wins.blips.iter().find(|b| b.id == id).cloned());
                match hit {
                    Some(b) if b.kind == EntityKind::Player => {
                        let ask = win::player::look_at(&mut wins, &b.name.unwrap_or_default());
                        return tx.send(ask);
                    }
                    Some(_) => return tx.send(ClientMsg::Talk),
                    None => {}
                }
            }
        }
        tx.send(ClientMsg::Attack);
        cooldowns.trigger(0, time.elapsed_secs());
    }
}

/// Apply the local player's visual jump arc to their model child (v0.5.0).
/// A ~0.5s parabola up to ~26 units; resets when it lands.
fn player_jump(
    time: Res<Time>,
    mut jump: ResMut<PlayerJump>,
    q_root: Query<&Children, With<PlayerTag>>,
    mut q_tf: Query<&mut Transform>,
) {
    let Ok(children) = q_root.get_single() else { return };
    let Some(&model) = children.iter().next() else { return };
    let Ok(mut t) = q_tf.get_mut(model) else { return };
    const DUR: f32 = 0.5;
    const PEAK: f32 = 26.0;
    match jump.start {
        Some(t0) => {
            let e = time.elapsed_secs() - t0;
            if e >= DUR {
                jump.start = None;
                t.translation.y = 0.0;
            } else {
                let p = e / DUR; // 0..1
                t.translation.y = PEAK * (4.0 * p * (1.0 - p)); // parabola
            }
        }
        None => {
            if t.translation.y != 0.0 {
                t.translation.y = 0.0;
            }
        }
    }
}

/// Animate remote entities from server combat events: swings/casts play the
/// attack one-shot, deaths play the death one-shot and pin the corpse in place
/// for a moment before the despawn logic reclaims it. The local player's own
/// Attack/Cast events are skipped — `trigger_attack_anim` already played them
/// instantly on key-press.
fn apply_combat_events(
    time: Res<Time>,
    mut commands: Commands,
    mut evs: EventReader<CombatEvt>,
    session: Res<Session>,
    mut map: ResMut<EntityMap>,
    mut movers: Query<&mut Mover>,
    rigs: Query<&RigAnim>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
    transforms: Query<&Transform>,
    vfx: Res<VfxAssets>,
    mut audio: ResMut<AudioAssets>,
    cam: Query<&Transform, (With<MainCamera>, Without<Billboard>)>,
) {
    let now = time.elapsed_secs();
    let cam_pos = cam.get_single().map(|t| t.translation).unwrap_or(Vec3::ZERO);
    // World position of a mirrored entity's root (chest height for bursts).
    let pos_of = |map: &EntityMap, id: u64, transforms: &Query<&Transform>| {
        map.0
            .get(&id)
            .and_then(|m| transforms.get(m.root).ok())
            .map(|t| t.translation + Vec3::Y * 30.0)
    };
    for ev in evs.read() {
        // One-shot audio riding the same events (C12).
        {
            let at = pos_of(&map, ev.src, &transforms)
                .or_else(|| ev.dst.and_then(|d| pos_of(&map, d, &transforms)));
            let dist = at.map(|p| p.distance(cam_pos)).unwrap_or(600.0);
            let pool = match ev.kind {
                EventKind::Attack => Pool::Attack,
                EventKind::Cast => Pool::Cast,
                EventKind::Hit => Pool::Hit,
                EventKind::Die => Pool::Die,
                EventKind::LevelUp => Pool::LevelUp,
            };
            one_shot(&mut commands, &mut audio, pool, dist);
        }
        // Purely visual bursts (also for our own events — they read well).
        match ev.kind {
            EventKind::Cast => {
                if let Some(p) = pos_of(&map, ev.src, &transforms) {
                    spawn_burst(&mut commands, &vfx, vfx.cast.clone(), p, 22, 120.0, 0.65, 0.3);
                }
            }
            EventKind::Hit => {
                if let Some(id) = ev.dst {
                    if let Some(p) = pos_of(&map, id, &transforms) {
                        spawn_burst(&mut commands, &vfx, vfx.hit.clone(), p, 14, 100.0, 0.45, 0.2);
                    }
                }
            }
            EventKind::Die => {
                if let Some(p) = pos_of(&map, ev.src, &transforms) {
                    spawn_burst(&mut commands, &vfx, vfx.die.clone(), p, 18, 70.0, 0.7, 0.5);
                }
            }
            EventKind::LevelUp => {
                if let Some(p) = pos_of(&map, ev.src, &transforms) {
                    // Gold column: strong upward bias, slow fade.
                    spawn_burst(&mut commands, &vfx, vfx.levelup.clone(), p, 26, 150.0, 1.0, 0.85);
                }
                continue; // no rig change
            }
            EventKind::Attack => {}
        }
        // B2-6: Hit reactions apply to `ev.dst` (including the local player).
        if ev.kind == EventKind::Hit {
            if let Some(dst_id) = ev.dst {
                if let Some(m) = map.0.get(&dst_id) {
                    if let Some(model_ent) = m.model {
                        commands.entity(model_ent).try_insert(HitFlinch { started: now });
                    }
                    if let Ok(mut mv) = movers.get_mut(m.root) {
                        // Never interrupt an active swing, cast, or death clip.
                        if now >= mv.attack_until {
                            if let Ok(rig) = rigs.get(mv.rig) {
                                if let Some(hit_node) = rig.hit {
                                    if let Ok((mut player, mut trans)) = players.get_mut(rig.player) {
                                        trans.play(&mut player, hit_node, Duration::from_millis(60));
                                        mv.attack_until = now + 0.35;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            continue;
        }
        let Some(m) = map.0.get_mut(&ev.src) else { continue };
        if ev.kind == EventKind::Die {
            // Normally already set when the message arrived; this covers an
            // entity that only became known to us on the same tick it died.
            m.dying_until = m.dying_until.max(now + CORPSE_LINGER_SECS);
        }
        let Ok(mut mv) = movers.get_mut(m.root) else { continue };
        // If the local player just triggered their own key-press anim a moment
        // ago, don't restart it when the server echo arrives; mouse-click attacks
        // (which don't go through `trigger_attack_anim`) still play cleanly.
        if session.my_id == Some(ev.src)
            && matches!(ev.kind, EventKind::Attack | EventKind::Cast)
            && now + 0.35 < mv.attack_until
        {
            continue;
        }
        if ev.kind == EventKind::Die {
            // Generated bodies have no death clip; their gait system topples
            // them. Harmless on rigged entities, which never query it.
            commands.entity(mv.rig).try_insert(creaturegen::ProcDied);
        }
        let Ok(rig) = rigs.get(mv.rig) else { continue };
        let Ok((mut player, mut trans)) = players.get_mut(rig.player) else { continue };
        match ev.kind {
            EventKind::Attack => {
                trans.play(&mut player, rig.attack, Duration::from_millis(100));
                mv.attack_until = now + 0.9;
            }
            EventKind::Cast => {
                let node = rig.cast.unwrap_or(rig.attack);
                trans.play(&mut player, node, Duration::from_millis(80));
                mv.attack_until = now + 0.9;
            }
            EventKind::Die => {
                trans.play(&mut player, rig.death, Duration::from_millis(80));
                // Longer than the corpse-linger so movement never re-takes the rig.
                mv.attack_until = now + 2.5;
            }
            EventKind::Hit | EventKind::LevelUp => {}
        }
    }
}

/// Spawn rising emerald-gold heal bursts whenever `CombatText` reports a heal.
fn spawn_heal_vfx(
    mut commands: Commands,
    mut session: ResMut<Session>,
    map: Res<EntityMap>,
    transforms: Query<&Transform>,
    vfx: Res<VfxAssets>,
) {
    for dst in session.heal_vfx.drain(..) {
        if let Some(p) = map
            .0
            .get(&dst)
            .and_then(|m| transforms.get(m.root).ok())
            .map(|t| t.translation + Vec3::Y * 26.0)
        {
            spawn_burst(&mut commands, &vfx, vfx.heal.clone(), p, 18, 95.0, 0.72, 0.75);
        }
    }
}

/// Drive short recoil tilt + squash pulse on entities struck by a blow (B2-6).
fn update_hit_flinch(
    time: Res<Time>,
    mut commands: Commands,
    mut q: Query<(Entity, &HitFlinch, &mut Transform)>,
) {
    let now = time.elapsed_secs();
    for (ent, flinch, mut tf) in &mut q {
        let elapsed = now - flinch.started;
        if elapsed >= FLINCH_SECS {
            tf.scale = Vec3::ONE;
            let (yaw, _, _) = tf.rotation.to_euler(EulerRot::YXZ);
            tf.rotation = Quat::from_rotation_y(yaw);
            commands.entity(ent).remove::<HitFlinch>();
        } else {
            let (pitch, scale) = flinch_curve(elapsed);
            tf.scale = scale;
            let (yaw, _, _) = tf.rotation.to_euler(EulerRot::YXZ);
            tf.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
        }
    }
}

/// Move everyone between snapshots: the player's own character by its
/// predicted steps (`predict.rs`), all others in even strides.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn smooth_motion(
    time: Res<Time>,
    session: Res<Session>,
    wins: Res<win::WinState>,
    mut steps: ResMut<predict::Predictor>,
    mut who: Local<Option<u64>>,
    mut trace: Local<Option<bool>>,
    mut roots: Query<(Ref<NetTarget>, &mut Glide, &mut Transform, &ServerEnt)>,
    map: Res<EntityMap>,
    mut models: Query<&mut Transform, Without<NetTarget>>,
) {
    let (now, dt) = (time.elapsed_secs(), time.delta_secs());
    if *who != session.my_id {
        *who = session.my_id;
        steps.stop();
    }
    let k_rig = 1.0 - (-crowd::ease_rate(false) * dt).exp();
    let k_far = 1.0 - (-crowd::ease_rate(true) * dt).exp();
    for (target, mut glide, mut t, ent) in &mut roots {
        let mirrored = map.0.get(&ent.0);
        let mut rot = target.rot;
        if Some(ent.0) == session.my_id {
            if target.is_changed() {
                steps.snapshot(now, glam::Vec2::new(target.pos.x, target.pos.z));
            }
            let speed = own_speed(&session, &wins, ent.0, now, mirrored.is_some_and(|m| m.mount_model.is_some()));
            let steer = steps.steer;
            let p = steps.step(now, dt, glam::Vec2::new(steer.x, steer.y), speed, |from, to| own_step(session.act, from, to));
            t.translation = Vec3::new(p.x, terrain_height(session.act, p.x, p.y), p.y);
            if *trace.get_or_insert_with(|| std::env::var_os("ANTEDILUVIA_TRACE").is_some()) {
                println!("step {now:.3} {:.1} {:.1} {:.1} {:.1} {:.2} {:.2} {speed:.0}", p.x, p.y, target.pos.x, target.pos.z, steer.x, steer.y);
            }
            if steer != Vec2::ZERO && speed > 0.0 {
                rot = steer.y.atan2(steer.x);
            }
        } else {
            if target.is_changed() {
                glide.aim(now, t.translation, target.pos);
            }
            t.translation = if (target.pos - t.translation).length_squared() > 200.0 * 200.0 {
                target.pos // teleport/travel: snap, don't glide
            } else {
                glide.at(now)
            };
        }
        // Block figures are updated at 2.5 Hz: turn, do not dart (B11).
        let k = if mirrored.is_some_and(|m| m.lod_cheap == Some(true)) { k_far } else { k_rig };
        if let Some(m) = mirrored.and_then(|m| m.model) {
            if let Ok(mut mt) = models.get_mut(m) {
                let want = Quat::from_rotation_y(-rot);
                mt.rotation = mt.rotation.slerp(want, k);
            }
        }
    }
}

/// How fast the server will let us walk, as far as we can tell from here.
/// What we cannot see (how strong a snare is), `predict.rs` learns.
fn own_speed(session: &Session, wins: &win::WinState, me: u64, now: f32, mounted: bool) -> f32 {
    let Some(sheet) = session.sheet.as_ref().filter(|s| s.health > 0) else { return 0.0 };
    if wins.auras_of(Some(me)).iter().any(|a| a.until > now && matches!(a.kind.as_str(), "stun" | "root")) {
        return 0.0;
    }
    antediluvia_sim::world::travel_speed(sheet, mounted)
}

/// The server's own rules for where a step ends (`World::step`).
fn own_step(act: Act, from: glam::Vec2, to: glam::Vec2) -> glam::Vec2 {
    if let Some((d, down)) = dungeon::here() {
        return d.walk(down, from, to);
    }
    let edge = glam::Vec2::splat(antediluvia_sim::world::WORLD_BOUNDS);
    antediluvia_sim::buildings::push_out(act, to, 9.0).clamp(-edge, edge)
}

/// Keep health bars facing the camera. Bars are children of translation-only
/// roots, so a plain camera-yaw rotation is exact.
fn face_billboards(orbit: Res<Orbit>, mut plates: Query<&mut Transform, With<Billboard>>) {
    let want = Quat::from_rotation_y(orbit.yaw);
    for mut t in plates.iter_mut() {
        t.rotation = want;
    }
}

#[cfg(test)]
mod collision_tests {
    use super::*;

    fn beast(kind: &str, tag: &str) -> EntityState {
        serde_json::from_value(serde_json::json!({
            "id": 1, "kind": kind, "x": 0.0, "y": 0.0, "rot": 0.0,
            "health": 10, "max_health": 10, "tag": tag
        }))
        .unwrap()
    }

    #[test]
    fn bestiary_beasts_get_beast_bodies_not_skeletons() {
        // Hostile beast with a fitting animal rig: the rig, not a skeleton.
        let bear = beast("enemy", "rabid_cave_bear_scavenger");
        assert_eq!(proc_body_plan(&bear), None);
        assert_eq!(rig_for(&bear).0, "models/wildlife/Bull.gltf");
        // Named species with no rig: a generated body of the named plan.
        assert_eq!(proc_body_plan(&beast("enemy", "corrupted_megatherium")), Some(7));
        // The species name outranks the "behemoth" rig keyword.
        assert_eq!(proc_body_plan(&beast("wildlife", "gilded_pterosaur_behemoth_rider_mount")), Some(9));
        assert!(matches!(proc_body_plan(&beast("wildlife", "mutated_deep_crawler_watcher_pet")), Some(4 | 5)));
        // Non-bestiary enemies keep the skeleton roster.
        let raider = beast("enemy", "raider");
        assert_eq!(proc_body_plan(&raider), None);
        assert!(rig_for(&raider).0.contains("Skeleton"));
        // Players and NPCs never get generated bodies.
        assert_eq!(proc_body_plan(&beast("npc", "corrupted_megatherium")), None);
    }

    #[test]
    fn no_bestiary_species_renders_as_a_skeleton() {
        for m in antediluvia_sim::mobs::all_mobs() {
            let e = beast("enemy", &m.tag);
            if proc_body_plan(&e).is_none() {
                assert!(
                    !rig_for(&e).0.contains("Skeleton"),
                    "{} still renders as a skeleton",
                    m.tag
                );
            }
        }
    }

    #[test]
    fn camera_stops_in_front_of_a_building() {
        let lo = Vec3::new(-10.0, 0.0, -10.0);
        let hi = Vec3::new(10.0, 30.0, 10.0);
        // Straight through the middle: enters at a quarter of the way.
        let t = slab_hit(Vec3::new(-20.0, 10.0, 0.0), Vec3::new(20.0, 10.0, 0.0), lo, hi).unwrap();
        assert!((t - 0.25).abs() < 1e-4, "{t}");
        // Passing above the roof is clear.
        assert!(slab_hit(Vec3::new(-20.0, 40.0, 0.0), Vec3::new(20.0, 40.0, 0.0), lo, hi).is_none());
        // Starting inside reports 0.
        assert_eq!(slab_hit(Vec3::ZERO, Vec3::new(50.0, 5.0, 0.0), lo, hi), Some(0.0));
        let b = Transform::from_xyz(100.0, 0.0, 0.0).with_rotation(Quat::from_rotation_y(0.7));
        let blockers = CameraBlockers {
            boxes: vec![(b.compute_affine().inverse(), lo, hi, Vec2::new(100.0, 0.0), 15.0)],
        };
        let f = blockers.clear_fraction(Vec3::new(60.0, 10.0, 0.0), Vec3::new(140.0, 10.0, 0.0));
        assert!(f > 0.2 && f < 0.5, "{f}");
        assert_eq!(blockers.clear_fraction(Vec3::new(60.0, 10.0, 60.0), Vec3::new(140.0, 10.0, 60.0)), 1.0);
    }

    fn wall_at(x: f32, z: f32, r: f32) -> PropColliders {
        PropColliders { items: vec![(Vec2::new(x, z), r)] }
    }

    /// Open ground must not be altered — no invisible walls.
    #[test]
    fn clear_path_is_unchanged() {
        let c = wall_at(1000.0, 1000.0, 40.0);
        let dir = Vec2::new(0.0, -1.0);
        assert_eq!(deflect_around_props(dir, &Vec2::ZERO, &c), dir);
    }

    /// Walking straight into a prop stops you rather than passing through.
    #[test]
    fn head_on_into_prop_is_blocked() {
        // Prop dead ahead: player starts OUTSIDE its disc (25 > 12) but the
        // probe point one body-radius forward lands inside it (11 < 12).
        let c = wall_at(0.0, -25.0, 12.0);
        let out = deflect_around_props(Vec2::new(0.0, -1.0), &Vec2::ZERO, &c);
        assert_eq!(out, Vec2::ZERO, "must not walk into a solid prop");
    }

    /// A glancing approach slides along the obstacle instead of sticking.
    #[test]
    fn glancing_approach_slides() {
        // Small prop just ahead; the player starts clear of its disc.
        let c = wall_at(0.0, -20.0, 8.0);
        let out = deflect_around_props(Vec2::new(0.45, -1.0).normalize(), &Vec2::ZERO, &c);
        assert_ne!(out, Vec2::ZERO, "a glancing hit should slide, not stop dead");
        assert!(out.x > 0.0, "slide must keep the sideways component");
    }

    /// A player already overlapping a prop must always be able to get out —
    /// otherwise a prop spawning on top of you is a permanent soft-lock.
    #[test]
    fn overlapping_player_can_always_escape() {
        let c = wall_at(0.0, 0.0, 50.0); // player at the centre, deep inside
        // Pushing further in is redirected outward, never zeroed.
        let out = deflect_around_props(Vec2::new(0.0, -1.0), &Vec2::new(0.0, 10.0), &c);
        assert_ne!(out, Vec2::ZERO, "must never trap the player inside a prop");
        assert!(out.y > 0.0, "should be pushed away from the prop centre");
        // Heading outward is passed through untouched.
        let away = Vec2::new(0.0, 1.0);
        assert_eq!(deflect_around_props(away, &Vec2::new(0.0, 10.0), &c), away);
    }

    /// Standing still stays still.
    #[test]
    fn zero_input_stays_zero() {
        let c = wall_at(0.0, 0.0, 50.0);
        assert_eq!(deflect_around_props(Vec2::ZERO, &Vec2::ZERO, &c), Vec2::ZERO);
    }
}

#[cfg(test)]
mod crowd_lod_tests {
    use super::*;

    /// Review regression: the stand-in follows the distance, with a gap
    /// between the two radii, and never exceeds the rig budget.
    #[test]
    fn lod_follows_distance_with_hysteresis_and_a_budget() {
        // A block figure that walks up to you becomes a rig.
        assert_eq!(lod_swap(true, 50.0, 0), Some(false));
        // Not while the budget is full.
        assert_eq!(lod_swap(true, 50.0, MAX_PLAYER_RIGS), None);
        // A rig that walks away becomes a block figure.
        assert_eq!(lod_swap(false, RIG_LOD_RADIUS * 2.0, 5), Some(true));
        // Between the radii nothing changes, whichever it is.
        for d in [RIG_LOD_RADIUS * 0.85, RIG_LOD_RADIUS, RIG_LOD_RADIUS * 1.2] {
            assert_eq!(lod_swap(true, d, 0), None, "{d}");
            assert_eq!(lod_swap(false, d, 0), None, "{d}");
        }
        // Already right: no respawn.
        assert_eq!(lod_swap(false, 10.0, 0), None);
        assert_eq!(lod_swap(true, 2000.0, 0), None);
        // First sight.
        assert!(!lod_initial(100.0, 0));
        assert!(lod_initial(100.0, MAX_PLAYER_RIGS), "budget full: block figure even when near");
        assert!(lod_initial(RIG_LOD_RADIUS + 1.0, 0));
        // 1000 players on one spot: walking the swap rule over all of them
        // settles at the budget, not at 1000 rigs.
        let mut rigs = 0;
        for _ in 0..1000 {
            if lod_swap(true, 20.0, rigs) == Some(false) {
                rigs += 1;
            }
        }
        assert_eq!(rigs, MAX_PLAYER_RIGS);
    }
}

#[cfg(test)]
mod keyboard_owner_tests {
    use super::*;

    /// Review regression: the dev console and the builder's name field own
    /// the keyboard exactly like the chat line does.
    #[test]
    fn typing_blocks_game_keys_for_chat_console_and_builder() {
        let mut s = Session::default();
        assert!(!s.typing());
        s.chat_active = true;
        assert!(s.typing());
        s.chat_active = false;
        s.dev_input = Some("hea".into());
        assert!(s.typing());
        s.dev_input = None;
        s.builder = Some(Builder::default());
        assert!(s.typing());
        s.builder = None;
        assert!(!s.typing());
    }

    /// UI-06: dragging a window or scrolling a list must not move the camera.
    #[test]
    fn ui_keeps_the_mouse_from_the_camera() {
        assert_eq!(camera_owns_mouse(false, false, false), (true, true));
        assert_eq!(camera_owns_mouse(true, true, false), (false, false), "drag began on a window");
        // A drag that began on the world keeps orbiting when it passes over UI,
        // but the wheel over a window scrolls the window.
        assert_eq!(camera_owns_mouse(false, true, false), (true, false));
        assert_eq!(camera_owns_mouse(false, false, true), (false, false), "menu open");
    }

    /// OPS-14: the session name was the account id, so the echo of our own
    /// whisper printed as "web_... whispers: hi" instead of "To Bob: hi".
    #[test]
    fn welcome_adopts_the_character_name_for_whisper_echoes() {
        let mut s = Session { name: "web_0123456789abcdef0123456789abcdef".into(), ..Session::default() };
        let sheet = antediluvia_sim::world::new_character("Abel");
        s.on_welcome(7, &sheet, false);
        assert_eq!(s.name, "Abel");
        assert_eq!(s.my_id, Some(7));
        track_ui::on_server_msg(ServerMsg::Whisper { from: "Abel".into(), to: "Bob".into(), text: "hi".into() }, &mut s);
        assert_eq!(s.chat_log.back().map(String::as_str), Some("To Bob: hi"));
        track_ui::on_server_msg(ServerMsg::Whisper { from: "Bob".into(), to: "Abel".into(), text: "yo".into() }, &mut s);
        assert_eq!(s.chat_log.back().map(String::as_str), Some("Bob whispers: yo"));
    }
}

#[cfg(test)]
mod quaternius_rig_tests {
    /// Animation count of a .glb, read straight from its JSON chunk.
    fn clip_count(path: &std::path::Path) -> usize {
        let b = std::fs::read(path).unwrap_or_else(|_| panic!("missing {}", path.display()));
        let n = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
        let json = std::str::from_utf8(&b[20..20 + n]).unwrap();
        let Some(i) = json.find("\"animations\":[") else { return 0 };
        json[i..].matches("\"channels\"").count()
    }

    /// Every new-rig clip index must exist, or Bevy silently plays nothing.
    #[test]
    fn new_rig_clip_indices_exist() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let mut checked = 0;
        for tag in ["wild_boar", "aurochs_calf", "sheep", "camel", "horse"] {
            let (file, clips, _) = super::beast_rig(tag).unwrap();
            assert!(file.starts_with("models/beasts/"), "{tag} -> {file}");
            assert!(clip_count(&root.join(file)) > *clips.iter().max().unwrap(), "{file}");
            checked += 1;
        }
        for f in std::fs::read_dir(root.join("models/humanoids")).unwrap().flatten() {
            if f.path().extension().is_some_and(|e| e == "glb") {
                assert!(clip_count(&f.path()) > 13, "{}", f.path().display());
                checked += 1;
            }
        }
        assert!(checked >= 20);
    }

    #[test]
    fn extra_hit_and_cast_clip_indices_exist() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let files = [
            "models/characters/Barbarian.glb",
            "models/characters/Knight.glb",
            "models/characters/Mage.glb",
            "models/characters/Rogue.glb",
            "models/characters/Rogue_Hooded.glb",
            "models/enemies/Skeleton_Mage.glb",
            "models/enemies/Skeleton_Minion.glb",
            "models/enemies/Skeleton_Rogue.glb",
            "models/enemies/Skeleton_Warrior.glb",
            "models/humanoids/Goblin_Male.glb",
            "models/humanoids/Viking_Female.glb",
        ];
        for file in files {
            let n = clip_count(&root.join(file));
            let (hit, cast) = super::extra_clips(file);
            assert!(hit.is_some(), "{file} should have a hit clip");
            if let Some(h) = hit {
                assert!(n > h, "{file} has {n} clips, hit={h}");
            }
            if let Some(c) = cast {
                assert!(n > c, "{file} has {n} clips, cast={c}");
            }
        }
    }

    #[test]
    fn hit_flinch_curve_peaks_and_returns_to_neutral() {
        assert_eq!(super::flinch_curve(0.0), (0.0, super::Vec3::ONE));
        let (peak_pitch, peak_scale) = super::flinch_curve(super::FLINCH_SECS * 0.25);
        assert!(peak_pitch < -0.15, "expected backward tilt at peak: {peak_pitch}");
        assert!(peak_scale.y < 1.0 && peak_scale.x > 1.0, "expected squash at peak: {peak_scale:?}");
        assert_eq!(super::flinch_curve(super::FLINCH_SECS), (0.0, super::Vec3::ONE));
    }

    #[test]
    fn others_walk_in_even_strides_and_stop_where_they_stop() {
        use super::{Glide, Vec3};
        // Snapshots a tenth of a second apart, 18 units each; drawn at 60 Hz.
        let (mut g, mut here, mut last) = (Glide::default(), Vec3::ZERO, 0.0f32);
        let mut strides = Vec::new();
        for f in 0..120 {
            let now = f as f32 / 60.0;
            if f % 6 == 0 && f <= 90 {
                g.aim(now, here, Vec3::X * 18.0 * (f / 6 + 1) as f32);
            }
            here = g.at(now);
            if (12..90).contains(&f) {
                strides.push(here.x - last);
            }
            last = here.x;
        }
        let (lo, hi) = strides.iter().fold((f32::MAX, 0.0f32), |(a, b), s| (a.min(*s), b.max(*s)));
        assert!(lo > 2.0 && hi < 4.0, "strides from {lo} to {hi}, wanted about 3");
        assert!((here.x - 18.0 * 16.0).abs() < 0.01);
    }

    #[test]
    fn scripted_keys_are_real_keys() {
        use bevy::prelude::KeyCode;
        assert_eq!(super::key_named("W"), Some(KeyCode::KeyW));
        assert_eq!(super::key_named("7"), Some(KeyCode::Digit7));
        assert_eq!(super::key_named("Space"), Some(KeyCode::Space));
        assert_eq!(super::key_named("w"), None);
    }
}
