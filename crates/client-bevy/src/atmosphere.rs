use antediluvia_protocol::Act;
use bevy::prelude::*;

/// Marker for the sun directional light.
#[derive(Component)]
pub struct Sun;

/// Atmosphere colors per act.
pub struct Mood {
    pub fog_color: Color,
    pub fog_density: f32, // for start/end or density
    pub ambient_color: Color,
    pub sun_color: Color,
    pub sky_horizon: Color,
    pub sky_zenith: Color,
}

pub fn act_mood(act: Act) -> Mood {
    match act {
        Act::Eden => Mood {
            // A clear summer sky. The old greens tinted every shadow teal,
            // because this sky is also what lights the world.
            fog_color: Color::srgb(0.80, 0.85, 0.88),
            fog_density: 0.0005,
            ambient_color: Color::srgb(0.96, 0.96, 1.0),
            sun_color: Color::srgb(1.0, 0.94, 0.82),
            sky_horizon: Color::srgb(0.74, 0.84, 0.92),
            sky_zenith: Color::srgb(0.22, 0.43, 0.76),
        },
        Act::Hermon => Mood {
            fog_color: Color::srgb(0.6, 0.7, 0.9), // cool blue
            fog_density: 0.0004,
            ambient_color: Color::srgb(0.8, 0.85, 1.0),
            sun_color: Color::srgb(0.9, 0.9, 1.0),
            sky_horizon: Color::srgb(0.7, 0.8, 0.95),
            sky_zenith: Color::srgb(0.2, 0.3, 0.6),
        },
        Act::Nephilim => Mood {
            fog_color: Color::srgb(0.8, 0.5, 0.4), // dusty red
            fog_density: 0.0005,
            ambient_color: Color::srgb(0.9, 0.7, 0.6),
            sun_color: Color::srgb(1.0, 0.7, 0.5),
            sky_horizon: Color::srgb(0.8, 0.6, 0.4),
            sky_zenith: Color::srgb(0.5, 0.3, 0.2),
        },
        Act::Enoch => Mood {
            fog_color: Color::srgb(0.5, 0.5, 0.55), // smoggy gray
            fog_density: 0.0006,
            ambient_color: Color::srgb(0.7, 0.7, 0.75),
            sun_color: Color::srgb(0.9, 0.9, 0.9),
            sky_horizon: Color::srgb(0.6, 0.6, 0.65),
            sky_zenith: Color::srgb(0.4, 0.4, 0.45),
        },
        Act::Flood => Mood {
            fog_color: Color::srgb(0.15, 0.2, 0.25), // storm-dark
            fog_density: 0.001,
            ambient_color: Color::srgb(0.4, 0.45, 0.5),
            sun_color: Color::srgb(0.6, 0.65, 0.7),
            sky_horizon: Color::srgb(0.25, 0.3, 0.35),
            sky_zenith: Color::srgb(0.1, 0.15, 0.2),
        },
    }
}

/// Screenshot-tuning knob: `ANTEDILUVIA_FOG=<multiplier>`.
fn fog_scale() -> f32 {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(v) = std::env::var("ANTEDILUVIA_FOG").ok().and_then(|v| v.parse().ok()) {
        return v;
    }
    // Realism pass: at the physical exposure the old densities were a wall.
    0.3
}

/// The one shadow-casting light at time of day `t`: the way to it, how
/// strong it is against the noon sun, and whether it is the moon. Both fade
/// to nothing at the horizon, so the hand-over is never seen.
pub fn key_light(t: f32) -> (Vec3, f32, bool) {
    let h = ((t - 0.25) * std::f32::consts::TAU).sin();
    if h >= 0.0 {
        (crate::skydome::sun_dir(t), h.powf(0.75), false)
    } else {
        (crate::skydome::sun_dir((t + 0.5).fract()), 0.17 * (-h * 2.2).min(1.0), true)
    }
}

/// System to update the sun, ambient light, fog, and sky position based on `time_of_day`.
pub fn update_atmosphere(
    session: Res<crate::Session>,
    time: Res<Time>,
    mut commands: Commands,
    mut meshes: Local<Option<Handle<Mesh>>>,
    mut materials: Local<Option<Handle<StandardMaterial>>>,
    mut q_sun: Query<(&mut Transform, &mut DirectionalLight), (With<Sun>, Without<crate::MainCamera>)>,
    mut q_cam: Query<(Entity, &Transform, &mut DistanceFog), (With<crate::MainCamera>, Without<Sun>)>,
    mut ambient: ResMut<AmbientLight>,
    mut global_meshes: ResMut<Assets<Mesh>>,
    mut global_materials: ResMut<Assets<StandardMaterial>>,
) {
    let t = session.time_of_day; // 0.0 to 1.0
    // Time of day logic: 
    // 0.25 = sunrise (sun at horizon)
    // 0.5 = noon (sun at zenith)
    // 0.75 = sunset (sun at horizon)
    // 0.0 / 1.0 = midnight (sun below horizon)
    
    // Convert t to an angle where 0.5 is -PI/2 (looking down), 0.25 is 0 (looking horizontal).
    // angle = (t - 0.25) * 2PI. At 0.25 -> 0. At 0.5 -> PI/2.
    let angle = (t - 0.25) * std::f32::consts::TAU;

    // Ambient light: minimum ~80 at night.
    let mood = act_mood(session.act);
    
    // Pitch around X axis.
    if let Ok((mut sun_tf, mut sun_light)) = q_sun.get_single_mut() {
        // Realism pass: the sun used to pass straight overhead, so at noon
        // every shadow hid under its caster and the world looked overcast.
        // Real temperate sun peaks ~55° and swings across the south sky.
        // At night the moon takes over the same light.
        let (dir, strength, moon) = key_light(t);
        *sun_tf = Transform::IDENTITY.looking_to(-dir, Vec3::Y);
        
        sun_light.illuminance = crate::lighting::look().2 * strength;
        sun_light.color = if moon { Color::srgb(0.62, 0.74, 1.0) } else { mood.sun_color };
    }

    let day_factor = (angle.sin()).max(0.0);
    // Sky IBL (lighting.rs) now provides the fill; this is only a floor.
    ambient.brightness = 100.0 + 30.0 * day_factor;
    ambient.color = mood.ambient_color;

    // Cave interiors (C09): darken ambient + tighten fog inside a pocket.
    let in_cave = q_cam.get_single().ok().map(|(_, cam_tf, _)| {
        let p = cam_tf.translation;
        crate::caves_for_act(session.act)
            .any(|c| (p.x - c.x).hypot(p.z - c.y) < 260.0)
    }).unwrap_or(false);
    if in_cave {
        ambient.brightness *= 0.25;
    }

    if let Ok((cam_ent, _, mut fog)) = q_cam.get_single_mut() {
        // Update fog color (darken slightly at night, but mostly retain mood)
        // The same tint as the painted sky, so hills fade into it unseen.
        let tint = crate::skydome::sky_tint(angle.sin());
        let base_fog = mood.fog_color.to_srgba();
        let cave_dim = if in_cave { 0.35 } else { 1.0 };
        fog.color = Color::srgba(
            base_fog.red * tint[0] * cave_dim,
            base_fog.green * tint[1] * cave_dim,
            base_fog.blue * tint[2] * cave_dim,
            1.0
        );
        fog.falloff = FogFalloff::Exponential {
            density: mood.fog_density * if in_cave { 4.0 } else { 1.0 } * fog_scale(),
        };

        // Spawn rain in Flood act
        if session.act == Act::Flood && !crate::dungeon::inside() {
            let mesh = meshes.get_or_insert_with(|| global_meshes.add(Sphere::new(1.0))).clone();
            let mat = materials.get_or_insert_with(|| global_materials.add(StandardMaterial {
                base_color: Color::srgba(0.6, 0.7, 0.8, 0.4),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                ..default()
            })).clone();

            let spawn_count = 5; // Drops per frame
            for i in 0..spawn_count {
                let s = time.elapsed_secs_f64() * 1000.0 + i as f64;
                let x = (s.sin() * 41.0 % 1.0) as f32 * 400.0 - 200.0;
                let y = 150.0 + (s.cos() * 53.0 % 1.0) as f32 * 50.0;
                let z = (s.sin() * 79.0 % 1.0) as f32 * -300.0 - 50.0; // In front of camera
                
                let mut p = commands.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(x, y, z).with_scale(Vec3::new(0.5, 12.0, 0.5)),
                    crate::vfx::Particle {
                        vel: Vec3::new(-10.0, -300.0, 0.0), // Falling fast, slightly diagonal
                        life: 1.0,
                        max_life: 1.0,
                        base_scale: 1.0,
                    },
                ));
                p.set_parent(cam_ent);
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_always_a_light_above_the_ground_but_at_the_hand_over() {
        for i in 0..240 {
            let t = i as f32 / 240.0;
            let (dir, strength, moon) = key_light(t);
            assert!(dir.y >= -0.01 && (0.0..=1.0).contains(&strength), "t {t}");
            let from_horizon = ((t - 0.25).abs()).min((t - 0.75).abs());
            if from_horizon > 0.04 {
                assert!(strength > 0.08, "dark at t {t}");
                assert_eq!(moon, !(0.25..=0.75).contains(&t), "t {t}");
            }
        }
        assert!(key_light(0.5).1 > 4.0 * key_light(0.0).1, "night is still night");
    }
}
