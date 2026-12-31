//! Windowless screenshot mode for the real game.
//!
//! `ANTEDILUVIA_SHOTS=<dir>` runs the full client (world, mobs, HUD) with no
//! OS window: winit is disabled, every camera renders into an off-screen
//! image, and PNGs are written at the seconds listed in
//! `ANTEDILUVIA_SHOT_TIMES` (default `60`), then the app exits. Pair with
//! `ANTEDILUVIA_AUTOCMD` to drive the scene. Nothing appears on screen and no
//! focus is taken, so verification never needs the machine's display.

use bevy::prelude::*;
use bevy::render::camera::RenderTarget;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::ui::IsDefaultUiCamera;

pub fn enabled() -> bool {
    std::env::var("ANTEDILUVIA_SHOTS").is_ok()
}

/// Capture size: `ANTEDILUVIA_SHOT_SIZE=1024x768` (default 1600x900), so the
/// HUD fit can be checked at the small screens players have.
pub fn shot_size() -> (u32, u32) {
    std::env::var("ANTEDILUVIA_SHOT_SIZE").ok().and_then(|v| parse_size(&v)).unwrap_or((1600, 900))
}

/// "1280x720" -> (1280, 720); sizes under 320x240 are refused.
pub fn parse_size(v: &str) -> Option<(u32, u32)> {
    let (w, h) = v.trim().split_once(['x', 'X'])?;
    let (w, h) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    (w >= 320 && h >= 240 && w <= 8192 && h <= 8192).then_some((w, h))
}

/// Logical size of the screen the UI is laid out on: the window's, or in
/// the windowless shot mode (no window at all) the capture's.
/// In interface pixels: a larger interface has less room.
pub fn screen_size(window: Option<&Window>) -> (f32, f32) {
    let ui = crate::options::ui();
    let (w, h) = match window {
        Some(w) => (w.width(), w.height()),
        None if enabled() => {
            let (w, h) = shot_size();
            (w as f32, h as f32)
        }
        None => (1600.0, 900.0),
    };
    (w / ui, h / ui)
}

#[derive(Resource)]
struct Shots {
    dir: std::path::PathBuf,
    times: Vec<f32>,
    next: usize,
    target: Handle<Image>,
}

pub struct ShotsPlugin;

impl Plugin for ShotsPlugin {
    fn build(&self, app: &mut App) {
        let Ok(dir) = std::env::var("ANTEDILUVIA_SHOTS") else { return };
        let mut times: Vec<f32> = std::env::var("ANTEDILUVIA_SHOT_TIMES")
            .ok()
            .map(|v| v.split(',').filter_map(|t| t.trim().parse().ok()).collect())
            .unwrap_or_else(|| vec![60.0]);
        times.sort_by(|a, b| a.total_cmp(b));
        let dir = std::path::PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&dir);
        app.add_plugins(bevy::app::ScheduleRunnerPlugin::run_loop(std::time::Duration::from_millis(16)))
            .insert_resource(ShotsInit { dir, times })
            .add_systems(PreStartup, (init_target, long_steps))
            .add_systems(Last, (retarget_cameras, take_shots));
    }
}

/// A software GPU draws about one frame a second. Bevy caps a frame at a
/// quarter second of game time, which would make a one-minute scene take four:
/// let slow frames count in full (up to `ANTEDILUVIA_SHOT_DT`, default 1 s).
fn long_steps(mut time: ResMut<Time<Virtual>>) {
    let dt = std::env::var("ANTEDILUVIA_SHOT_DT").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0f32);
    time.set_max_delta(std::time::Duration::from_secs_f32(dt.clamp(0.05, 5.0)));
}

#[derive(Resource)]
struct ShotsInit {
    dir: std::path::PathBuf,
    times: Vec<f32>,
}

fn init_target(mut commands: Commands, init: Res<ShotsInit>, mut images: ResMut<Assets<Image>>) {
    let (width, height) = shot_size();
    let size = Extent3d { width, height, ..default() };
    let mut img = Image::new_fill(
        size,
        TextureDimension::D2,
        &[0, 0, 0, 255],
        TextureFormat::Rgba8UnormSrgb,
        bevy::render::render_asset::RenderAssetUsages::default(),
    );
    img.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC | TextureUsages::RENDER_ATTACHMENT;
    commands.insert_resource(Shots {
        dir: init.dir.clone(),
        times: init.times.clone(),
        next: 0,
        target: images.add(img),
    });
}

/// Cameras are spawned by gameplay code targeting the (absent) window; point
/// each at the image as it appears. The first 3D camera also owns the HUD.
fn retarget_cameras(
    mut commands: Commands,
    shots: Res<Shots>,
    mut cams: Query<(Entity, &mut Camera, Has<Camera3d>), Without<ShotTargeted>>,
) {
    for (e, mut cam, is3d) in &mut cams {
        cam.target = RenderTarget::Image(shots.target.clone());
        // HDR into an image target renders geometry semi-transparent in the
        // capture (grass shows through bodies), so shots are LDR unless
        // ANTEDILUVIA_SHOTS_HDR is set. LDR skips tonemapping/bloom: colours
        // differ slightly from the windowed game.
        if std::env::var("ANTEDILUVIA_SHOTS_HDR").is_err() {
            cam.hdr = false;
        }
        let mut ec = commands.entity(e);
        ec.insert(ShotTargeted);
        if is3d {
            ec.insert(IsDefaultUiCamera);
        }
    }
}

#[derive(Component)]
struct ShotTargeted;

fn take_shots(
    mut commands: Commands,
    time: Res<Time>,
    mut shots: ResMut<Shots>,
    mut exit: EventWriter<AppExit>,
) {
    let t = time.elapsed_secs();
    if let Some(&at) = shots.times.get(shots.next) {
        if t >= at {
            let path = shots.dir.join(format!("shot_{:03}s.png", at as u32));
            info!("shots: capturing {}", path.display());
            commands.spawn(Screenshot::image(shots.target.clone())).observe(
                move |trigger: Trigger<ScreenshotCaptured>| {
                    // Drop alpha: the render target's alpha is not coverage,
                    // and saving it made opaque characters look see-through.
                    match trigger.event().0.clone().try_into_dynamic() {
                        Ok(img) => {
                            if let Err(e) = img.to_rgb8().save(&path) {
                                error!("shots: cannot save {}: {e}", path.display());
                            }
                        }
                        Err(e) => error!("shots: cannot convert capture: {e}"),
                    }
                },
            );
            shots.next += 1;
        }
    } else if t >= shots.times.last().copied().unwrap_or(0.0) + 3.0 {
        exit.send(AppExit::Success);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shot_sizes_parse() {
        assert_eq!(super::parse_size("1280x720"), Some((1280, 720)));
        assert_eq!(super::parse_size(" 1024 X 768 "), Some((1024, 768)));
        assert_eq!(super::parse_size("100x100"), None);
        assert_eq!(super::parse_size("wide"), None);
    }
}
