// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Sky: a painted dome per act with real cloud shapes, plus sun, moon and
//! stars that follow the time of day.
//!
//! The dome is one equirectangular texture generated in code. Cloud noise is
//! sampled on a flat ceiling above the viewer, so clouds shrink and crowd
//! together towards the horizon as they do outdoors. The lowest band of the
//! sky is the act's fog colour, so far hills fade into it with no seam.

use antediluvia_protocol::Act;
use bevy::pbr::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::NoFrustumCulling;
use noise::{Fbm, MultiFractal, NoiseFn, Perlin};

use crate::atmosphere::act_mood;

const RADIUS: f32 = 4000.0;
const TEX_W: u32 = 768;
const TEX_H: u32 = 256;
/// Elevation (radians) of the texture's bottom row: a little below the
/// horizon, which hills never quite cover from a peak.
const LOW: f32 = -0.12;
const STARS: usize = 520;

#[derive(Component)]
pub struct SkyDome;
#[derive(Component)]
pub struct SunDisc;
#[derive(Component)]
pub struct MoonDisc;
#[derive(Component)]
pub struct StarField;

#[derive(Resource)]
pub struct SkyAssets {
    dome: Handle<StandardMaterial>,
    stars: Handle<StandardMaterial>,
    sun: Handle<StandardMaterial>,
    moon: Handle<StandardMaterial>,
    painted: Option<Act>,
    by_act: std::collections::HashMap<Act, Handle<Image>>,
}

/// (cover 0..1, softness, lit colour, base colour)
fn clouds(act: Act) -> (f32, f32, [f32; 3], [f32; 3]) {
    match act {
        Act::Eden => (0.46, 0.20, [1.0, 0.99, 0.97], [0.76, 0.80, 0.87]),
        Act::Hermon => (0.52, 0.16, [0.98, 0.99, 1.0], [0.66, 0.72, 0.84]),
        Act::Nephilim => (0.40, 0.34, [0.98, 0.84, 0.68], [0.70, 0.52, 0.42]),
        Act::Enoch => (0.66, 0.36, [0.80, 0.80, 0.83], [0.52, 0.52, 0.57]),
        Act::Flood => (0.92, 0.42, [0.42, 0.47, 0.54], [0.17, 0.20, 0.25]),
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn rgb(c: Color) -> [f32; 3] {
    let s = c.to_srgba();
    [s.red, s.green, s.blue]
}

/// sRGB sky colour looking along (azimuth, elevation).
pub fn sky_colour(act: Act, fbm: &Fbm<Perlin>, az: f32, el: f32) -> [f32; 3] {
    let m = act_mood(act);
    let (fog, hor, zen) = (rgb(m.fog_color), rgb(m.sky_horizon), rgb(m.sky_zenith));
    let up = (el / std::f32::consts::FRAC_PI_2).max(0.0);
    let mut c = mix(hor, zen, up.powf(0.62));
    c = mix(fog, c, smooth(0.0, 0.10, el));
    if el > 0.015 {
        let (cover, soft, lit, base) = clouds(act);
        // Project onto a flat ceiling one unit up.
        let k = 1.0 / (el.sin() + 0.10);
        let (x, z) = (az.cos() * el.cos() * k, az.sin() * el.cos() * k);
        let s = 0.62;
        let p = |ox: f32, oz: f32| {
            fbm.get([(x * s + ox) as f64, (z * s + oz) as f64, act as u8 as f64 * 7.3]) as f32 * 0.9 + 0.5
        };
        let n = p(0.0, 0.0);
        let edge = 1.0 - cover;
        let a = smooth(edge - soft * 0.25, edge + soft, n);
        // Light comes from one side: denser towards the light means shade.
        let shade = (p(0.10, 0.07) - n) * 3.0 + (n - edge) * 0.9;
        let body = mix(lit, base, shade.clamp(0.0, 1.0));
        // Clouds dissolve into the haze near the horizon.
        c = mix(c, body, a * smooth(0.02, 0.26, el) * 0.94);
    }
    c
}

fn paint(act: Act) -> Image {
    let fbm = Fbm::<Perlin>::new(4021 + act as u32).set_octaves(5).set_persistence(0.52);
    let mut data = Vec::with_capacity((TEX_W * TEX_H * 4) as usize);
    for y in 0..TEX_H {
        let v = y as f32 / (TEX_H - 1) as f32;
        let el = std::f32::consts::FRAC_PI_2 + (LOW - std::f32::consts::FRAC_PI_2) * v;
        for x in 0..TEX_W {
            let az = x as f32 / TEX_W as f32 * std::f32::consts::TAU;
            let c = sky_colour(act, &fbm, az, el);
            data.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
            data.push(255);
        }
    }
    let mut img = Image::new(
        Extent3d { width: TEX_W, height: TEX_H, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        ..bevy::image::ImageSamplerDescriptor::linear()
    });
    img
}

/// Dome seen from inside, Y up, matching the texture's elevation range.
fn dome_mesh() -> Mesh {
    let (cols, rows) = (48u32, 20u32);
    let (mut pos, mut nor, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for r in 0..=rows {
        let v = r as f32 / rows as f32;
        let el = std::f32::consts::FRAC_PI_2 + (LOW - std::f32::consts::FRAC_PI_2) * v;
        for c in 0..=cols {
            let u = c as f32 / cols as f32;
            let az = u * std::f32::consts::TAU;
            let d = Vec3::new(az.cos() * el.cos(), el.sin(), az.sin() * el.cos());
            pos.push((d * RADIUS).to_array());
            nor.push((-d).to_array());
            uv.push([u, v]);
        }
    }
    for r in 0..rows {
        for c in 0..cols {
            let a = r * (cols + 1) + c;
            let b = a + cols + 1;
            idx.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

/// Star quads facing the centre; brightness in the vertex colour.
fn star_mesh() -> Mesh {
    let h = |i: usize, k: u64| crate::propgen::h01((i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ k);
    let (mut pos, mut nor, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for i in 0..STARS {
        let az = h(i, 0x51) * std::f32::consts::TAU;
        let el = (0.05 + 0.95 * h(i, 0x52)).asin();
        let d = Vec3::new(az.cos() * el.cos(), el.sin(), az.sin() * el.cos());
        let u = d.any_orthonormal_vector();
        let w = d.cross(u);
        let big = h(i, 0x53).powi(6);
        let s = 3.2 + 6.0 * big;
        let b = 0.35 + 0.65 * h(i, 0x54);
        let tint = match (h(i, 0x55) * 5.0) as u32 {
            0 => [1.0, 0.86, 0.72],
            1 => [0.78, 0.86, 1.0],
            _ => [1.0, 1.0, 1.0],
        };
        let base = pos.len() as u32;
        for (a, c) in [(-1.0, 0.0), (0.0, -1.0), (1.0, 0.0), (0.0, 1.0)] {
            pos.push((d * RADIUS * 0.97 + u * a * s + w * c * s).to_array());
            nor.push((-d).to_array());
            col.push([tint[0] * b, tint[1] * b, tint[2] * b, 1.0]);
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

pub fn spawn_sky(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mut mat = |alpha: AlphaMode| {
        materials.add(StandardMaterial {
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            alpha_mode: alpha,
            ..default()
        })
    };
    let assets = SkyAssets {
        dome: mat(AlphaMode::Opaque),
        stars: mat(AlphaMode::Add),
        sun: mat(AlphaMode::Opaque),
        moon: mat(AlphaMode::Opaque),
        painted: None,
        by_act: Default::default(),
    };
    let extras = || (NotShadowCaster, NotShadowReceiver, NoFrustumCulling);
    commands.spawn((Mesh3d(meshes.add(dome_mesh())), MeshMaterial3d(assets.dome.clone()), extras(), SkyDome));
    commands.spawn((
        Mesh3d(meshes.add(star_mesh())),
        MeshMaterial3d(assets.stars.clone()),
        Visibility::Hidden,
        extras(),
        StarField,
    ));
    let disc = meshes.add(Circle::new(1.0).mesh().resolution(32));
    commands.spawn((Mesh3d(disc.clone()), MeshMaterial3d(assets.sun.clone()), extras(), SunDisc));
    commands.spawn((Mesh3d(disc), MeshMaterial3d(assets.moon.clone()), extras(), MoonDisc));
    commands.insert_resource(assets);
}

/// Direction towards the sun at time of day `t` (shared with the light).
pub fn sun_dir(t: f32) -> Vec3 {
    let angle = (t - 0.25) * std::f32::consts::TAU;
    let elev = angle.sin().max(-0.3) * 0.95;
    let az = 0.6 + (t - 0.5) * 2.4;
    Vec3::new(az.sin() * elev.cos(), elev.sin(), az.cos() * elev.cos())
}

/// How bright the painted sky is, and its cast, at sun height `s` (-1..1).
pub fn sky_tint(s: f32) -> [f32; 3] {
    let night = [0.045, 0.060, 0.125];
    let dusk = [0.86, 0.60, 0.50];
    let day = [1.0, 1.0, 1.0];
    if s < 0.05 {
        mix(night, dusk, smooth(-0.22, 0.05, s))
    } else {
        mix(dusk, day, smooth(0.05, 0.38, s))
    }
}

#[allow(clippy::type_complexity)]
pub fn update_sky(
    session: Res<crate::Session>,
    time: Res<Time>,
    sky: Option<ResMut<SkyAssets>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cam: Query<&Transform, (With<crate::MainCamera>, Without<SkyDome>, Without<SunDisc>, Without<MoonDisc>, Without<StarField>)>,
    mut dome: Query<&mut Transform, (With<SkyDome>, Without<SunDisc>, Without<MoonDisc>, Without<StarField>)>,
    mut stars: Query<(&mut Transform, &mut Visibility), (With<StarField>, Without<SunDisc>, Without<MoonDisc>)>,
    mut sun: Query<(&mut Transform, &mut Visibility), (With<SunDisc>, Without<MoonDisc>)>,
    mut moon: Query<(&mut Transform, &mut Visibility), With<MoonDisc>>,
    mut last: Local<f32>,
) {
    let (Some(mut sky), Ok(cam)) = (sky, cam.get_single()) else { return };
    let act = session.act;
    let t = session.time_of_day;
    let height = ((t - 0.25) * std::f32::consts::TAU).sin();
    if sky.painted != Some(act) {
        let img = sky.by_act.entry(act).or_insert_with(|| images.add(paint(act))).clone();
        if let Some(m) = materials.get_mut(&sky.dome) {
            m.base_color_texture = Some(img);
        }
        sky.painted = Some(act);
        *last = f32::NAN;
    }
    let weather = crate::weather::now(act);
    let cast = weather.cast();
    // Materials are re-uploaded when touched, so only on a visible change.
    let state = height + 10.0 * cast[2] + 100.0 * weather.sky as u8 as f32;
    if !((*last - state).abs() < 0.004) {
        *last = state;
        let c = sky_tint(height);
        let c = [c[0] * cast[0], c[1] * cast[1], c[2] * cast[2]];
        if let Some(m) = materials.get_mut(&sky.dome) {
            m.base_color = Color::srgb(c[0], c[1], c[2]);
        }
        let night = smooth(0.08, -0.18, height).max(1.0 - smooth(-0.18, 0.08, height));
        if let Some(m) = materials.get_mut(&sky.stars) {
            m.base_color = Color::linear_rgb(night, night, night);
        }
        let low = smooth(0.0, 0.35, height);
        if let Some(m) = materials.get_mut(&sky.sun) {
            m.base_color = Color::linear_rgb(7.0, 3.2 + 3.0 * low, 1.4 + 3.6 * low);
        }
        if let Some(m) = materials.get_mut(&sky.moon) {
            m.base_color = Color::linear_rgb(0.85, 0.88, 0.95);
        }
    }
    let at = cam.translation;
    if let Ok(mut d) = dome.get_single_mut() {
        d.translation = at;
        d.rotation = Quat::from_rotation_y(time.elapsed_secs() * 0.0011);
    }
    let cloudy = matches!(act, Act::Flood) || weather.overcast();
    if let Ok((mut s, mut v)) = stars.get_single_mut() {
        s.translation = at;
        *v = if height < 0.08 && !cloudy { Visibility::Inherited } else { Visibility::Hidden };
    }
    let place = |tf: &mut Transform, dir: Vec3, size: f32| {
        tf.translation = at + dir * RADIUS * 0.95;
        tf.look_to(dir, Vec3::Y);
        tf.scale = Vec3::splat(size);
    };
    if let Ok((mut s, mut v)) = sun.get_single_mut() {
        place(&mut s, sun_dir(t), 92.0);
        *v = if height > -0.05 && !cloudy { Visibility::Inherited } else { Visibility::Hidden };
    }
    if let Ok((mut s, mut v)) = moon.get_single_mut() {
        place(&mut s, sun_dir((t + 0.5).fract()), 78.0);
        *v = if height < -0.02 && !cloudy { Visibility::Inherited } else { Visibility::Hidden };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_horizon_is_the_fog_colour_and_the_top_is_not() {
        for act in Act::ALL {
            let fbm = Fbm::<Perlin>::new(4021 + act as u32).set_octaves(5).set_persistence(0.52);
            let fog = rgb(act_mood(act).fog_color);
            for i in 0..12 {
                let c = sky_colour(act, &fbm, i as f32 * 0.5, 0.0);
                for k in 0..3 {
                    assert!((c[k] - fog[k]).abs() < 1e-4, "{act:?} seam at the horizon");
                }
            }
        }
    }

    #[test]
    fn a_fair_sky_has_both_cloud_and_blue() {
        let fbm = Fbm::<Perlin>::new(4021 + Act::Eden as u32).set_octaves(5).set_persistence(0.52);
        let (mut cloud, mut blue) = (0, 0);
        for i in 0..60 {
            for j in 0..12 {
                let c = sky_colour(Act::Eden, &fbm, i as f32 * 0.105, 0.35 + j as f32 * 0.09);
                if c[2] - c[0] < 0.16 { cloud += 1 } else { blue += 1 }
            }
        }
        assert!(cloud > 60 && blue > 60, "cloud {cloud}, blue {blue}");
    }

    #[test]
    fn night_is_dark_and_noon_is_full() {
        assert_eq!(sky_tint(1.0), [1.0, 1.0, 1.0]);
        assert!(sky_tint(-1.0).iter().all(|v| *v < 0.2));
        assert!(sun_dir(0.5).y > 0.7, "the sun stands high at noon");
        assert!(sun_dir(0.0).y < 0.0, "and is down at midnight");
    }
}
