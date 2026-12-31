// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Leaf colours. The scenery kits paint foliage turquoise or one flat bright
//! green; every such untextured material is moved to a muted natural green
//! when it loads, so trees, hedges and bushes agree with the grass.

use bevy::prelude::*;

/// The natural colour for a kit's leaf colour (linear), or `None` when the
/// colour is not a leaf.
fn natural(c: [f32; 3]) -> Option<[f32; 3]> {
    let [r, g, b] = c;
    // Leafy: green leads red clearly, and blue does not lead green by much.
    if g < 0.12 || r > g * 0.62 || b > g * 1.08 {
        return None;
    }
    // The bluer the kit's leaf, the deeper the pine.
    let cool = (b / g).clamp(0.0, 1.0);
    let k = 0.75 + g * 0.35;
    Some([(0.125 - 0.055 * cool) * k, (0.235 - 0.055 * cool) * k, (0.048 + 0.012 * cool) * k])
}

pub fn settle(mut ev: EventReader<AssetEvent<StandardMaterial>>, mut mats: ResMut<Assets<StandardMaterial>>, server: Res<AssetServer>) {
    for e in ev.read() {
        let AssetEvent::Added { id } = e else { continue };
        // Only scenery kits: never a character, creature or effect.
        let kit = server.get_path(*id).is_some_and(|p| {
            let p = p.path().to_string_lossy().replace('\\', "/");
            p.contains("kenney/") && !p.contains("ui")
        });
        if !kit {
            continue;
        }
        let Some(m) = mats.get(*id) else { continue };
        if m.base_color_texture.is_some() {
            continue;
        }
        let l = m.base_color.to_linear();
        let leaf = natural([l.red, l.green, l.blue]);
        if let Some(m) = mats.get_mut(*id) {
            // The kit files leave every surface marked as metal.
            m.metallic = 0.0;
            m.reflectance = 0.2;
            if let Some(n) = leaf {
                m.base_color = LinearRgba::new(n[0], n[1], n[2], l.alpha).into();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_turn_green_and_nothing_else_changes() {
        for leaf in [[0.17, 0.65, 0.67], [0.16, 0.79, 0.67], [0.1, 0.5, 0.1]] {
            let [r, g, b] = natural(leaf).expect("a leaf");
            assert!(g > r && r > b, "natural greens lean yellow: {r} {g} {b}");
            assert!(g < 0.3, "muted");
        }
        // Bark, autumn leaves, birch, stone, water.
        for other in [[0.8, 0.46, 0.37], [1.0, 0.57, 0.25], [1.0, 0.95, 0.87], [0.4, 0.45, 0.47], [0.1, 0.4, 0.9]] {
            assert_eq!(natural(other), None, "{other:?}");
        }
    }
}
