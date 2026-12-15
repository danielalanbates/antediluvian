//! CHUNK_09 — visible equipment.
//!
//! The KayKit Adventurer rigs ship every held-item mesh (swords, axes, staff,
//! shields) parented to their hand slots; glTF has no visibility flag so they
//! all render by default. This module mirrors each player's equipped
//! weapon/chest off the snapshot onto a `Loadout` component and then toggles
//! `Visibility` on the rig's item nodes so only the equipped weapon shows.

use bevy::prelude::*;

/// Wire loadout for a player character, mirrored onto its scene root.
#[derive(Component, Default, Clone, PartialEq)]
pub struct Loadout {
    pub weapon: Option<String>,
    pub chest: Option<String>,
    /// Back slot + wearer's lineage (C10): lineage_mantle tints the torso
    /// in the faction's color.
    pub back: Option<String>,
    pub faction: Option<String>,
}

/// The loadout most recently applied to this rig's nodes (None = never).
#[derive(Component, Default)]
pub struct LoadoutApplied(Option<Loadout>);

/// Shared chest-armor override material (hide_vest tint).
#[derive(Resource)]
pub struct EquipAssets {
    vest: Handle<StandardMaterial>,
    /// C10 revered mantle tints: sethite (deep blue) / cainite (ember red).
    mantle_sethite: Handle<StandardMaterial>,
    mantle_cainite: Handle<StandardMaterial>,
}

pub fn init_equip_assets(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(EquipAssets {
        vest: materials.add(StandardMaterial {
            base_color: Color::srgb(0.42, 0.30, 0.18), // tanned hide
            perceptual_roughness: 0.9,
            ..default()
        }),
        mantle_sethite: materials.add(StandardMaterial {
            base_color: Color::srgb(0.18, 0.28, 0.60),
            emissive: LinearRgba::rgb(0.02, 0.04, 0.12),
            perceptual_roughness: 0.6,
            ..default()
        }),
        mantle_cainite: materials.add(StandardMaterial {
            base_color: Color::srgb(0.60, 0.16, 0.10),
            emissive: LinearRgba::rgb(0.12, 0.02, 0.01),
            perceptual_roughness: 0.6,
            ..default()
        }),
    });
}

/// Every held-item node name across the Adventurer rigs. Everything here is
/// hidden unless it is the equipped weapon's node.
const ITEM_NODES: &[&str] = &[
    "1H_Sword",
    "1H_Sword_Offhand",
    "2H_Sword",
    "1H_Axe",
    "1H_Axe_Offhand",
    "2H_Axe",
    "2H_Staff",
    "Badge_Shield",
    "Rectangle_Shield",
    "Round_Shield",
    "Spike_Shield",
    "Barbarian_Round_Shield",
    "1H_Crossbow",
    "2H_Crossbow",
    "Knife",
    "Knife_Offhand",
    "Throwable",
    "Spellbook",
    "Spellbook_open",
];

/// Item id → rig node to show. Rigs missing the node just show bare hands.
/// The hand-placed three first; every other weapon (the content-0.8 gear
/// pool has dozens) borrows the nearest mesh the rigs carry by a keyword in
/// its id (B2-9), so a new weapon is never bare hands.
pub fn weapon_node(item: &str) -> Option<&'static str> {
    match item {
        "bronze_sword" => return Some("1H_Sword"),
        "stone_axe" => return Some("1H_Axe"),
        "oak_staff" => return Some("2H_Staff"),
        _ => {}
    }
    let is_weapon = antediluvia_sim::world::item_def(item).is_some_and(|d| d.slot == "weapon");
    let words: Vec<&str> = item.split(['_', ':']).collect();
    let has = |keys: &[&str]| words.iter().any(|w| keys.contains(w));
    let node = if has(&["greatsword", "claymore", "crusher"]) {
        "2H_Sword"
    } else if has(&["sword", "blade", "sabre", "saber", "scimitar", "falchion", "cutlass"]) {
        "1H_Sword"
    } else if has(&["greataxe", "poleaxe", "halberd"]) {
        "2H_Axe"
    } else if has(&["axe", "hatchet", "cleaver", "mace", "hammer", "maul", "club", "flail", "morningstar"]) {
        // No blunt mesh in the pack: the axe reads closest in the hand.
        "1H_Axe"
    } else if has(&["staff", "rod", "wand", "stave", "spear", "lance", "pike", "trident", "glaive", "scepter", "sceptre"]) {
        // Poles share the staff.
        "2H_Staff"
    } else if has(&["bow", "longbow", "shortbow", "crossbow", "sling"]) {
        "1H_Crossbow"
    } else if has(&["dagger", "knife", "dirk", "stiletto", "fang", "sickle"]) {
        "Knife"
    } else if is_weapon {
        "1H_Sword"
    } else {
        return None;
    };
    Some(node)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B2-9: every weapon the game knows shows a mesh the rigs have.
    #[test]
    fn every_weapon_has_a_held_mesh() {
        let mut n = 0;
        for id in antediluvia_sim::world::ITEMS.iter().map(|d| d.id).chain(antediluvia_sim::gear::pool().iter().map(|g| g.def.id)) {
            let Some(d) = antediluvia_sim::world::item_def(id) else { continue };
            if d.slot != "weapon" {
                continue;
            }
            let node = weapon_node(id).unwrap_or_else(|| panic!("{id} would be bare hands"));
            assert!(ITEM_NODES.contains(&node), "{id} -> {node}");
            n += 1;
        }
        assert!(n > 10, "only {n} weapons checked");
        assert_eq!(weapon_node("rusty_dagger"), Some("Knife"));
        assert_eq!(weapon_node("ash_spear"), Some("2H_Staff"));
        assert_eq!(weapon_node("war_hammer"), Some("1H_Axe"));
        assert_eq!(weapon_node("hunting_bow"), Some("1H_Crossbow"));
        assert_eq!(weapon_node("bread"), None, "not a weapon");
        assert_eq!(weapon_node("bronze_sword"), Some("1H_Sword"));
    }
}

/// Walk a character's scene and set item-node visibility to match `Loadout`.
/// Scenes load async, so this retries every frame until the rig's nodes exist,
/// then re-runs only when the loadout changes.
pub fn apply_loadouts(
    mut commands: Commands,
    mut roots: Query<(Entity, &Loadout, Option<&mut LoadoutApplied>)>,
    children_q: Query<&Children>,
    names: Query<&Name>,
    meshes: Query<&Mesh3d>,
    equip: Res<EquipAssets>,
    look_rigs: Query<(), With<crate::look::apply::LookRig>>,
    pristine: Query<&crate::look::apply::Pristine>,
) {
    for (root, loadout, applied) in &mut roots {
        if let Some(a) = &applied {
            if a.0.as_ref() == Some(loadout) {
                continue;
            }
        }
        let show = loadout.weapon.as_deref().and_then(weapon_node);
        let mut touched = false;
        // Breadth-first over the whole character hierarchy.
        let mut stack = vec![root];
        while let Some(ent) = stack.pop() {
            if let Ok(kids) = children_q.get(ent) {
                stack.extend(kids.iter().copied());
            }
            let Ok(name) = names.get(ent) else { continue };
            if ITEM_NODES.contains(&name.as_str()) {
                let vis = if Some(name.as_str()) == show {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                commands.entity(ent).try_insert(vis);
                touched = true;
            } else if name.as_str().ends_with("_Body") {
                // Torso tint: the revered lineage mantle (C10) outranks the
                // hide vest; children of *_Body carry the Mesh3d + material.
                let mat = if loadout.back.as_deref() == Some("lineage_mantle") {
                    match loadout.faction.as_deref() {
                        Some("cainite") => Some(equip.mantle_cainite.clone()),
                        _ => Some(equip.mantle_sethite.clone()),
                    }
                } else if loadout.chest.as_deref() == Some("animal_skins") && look_rigs.get(root).is_ok() {
                    // A character with a look starts in the outfit chosen
                    // (and dyed) in the builder: the skins ARE that outfit.
                    None
                } else if matches!(loadout.chest.as_deref(), Some("hide_vest") | Some("animal_skins")) {
                    Some(equip.vest.clone())
                } else {
                    None
                };
                if let Some(mat) = mat {
                    if let Ok(kids) = children_q.get(ent) {
                        for kid in kids.iter() {
                            if meshes.get(*kid).is_ok() {
                                commands.entity(*kid).try_insert(MeshMaterial3d(mat.clone()));
                                // The look's dyed copy carries colours meant
                                // for the texture; a flat material gets the
                                // rig's own mesh back.
                                if let Ok(p) = pristine.get(*kid) {
                                    commands.entity(*kid).try_insert(Mesh3d(p.0.clone()));
                                }
                            }
                        }
                    }
                }
            }
        }
        // Only record success once the rig's nodes were actually found —
        // before the GLB scene spawns there is nothing to toggle yet.
        if touched {
            match applied {
                Some(mut a) => a.0 = Some(loadout.clone()),
                None => {
                    commands.entity(root).try_insert(LoadoutApplied(Some(loadout.clone())));
                }
            }
        }
    }
}
