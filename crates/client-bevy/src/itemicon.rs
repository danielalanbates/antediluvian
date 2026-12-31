// Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
//! Item pictures. Every item in the game maps to one of the rendered kinds
//! in `assets/sprites/items/` (drawn by `scripts/render/items.py`), and the
//! pale materials take a tint from the land they come from, so five ores or
//! fifteen herbs read as different things from a single picture each.
//!
//! Spawn an [`ItemIcon`] with the item id; `attach` fills in the picture.

use std::collections::HashMap;

use antediluvia_protocol::{Act, Rarity};
use antediluvia_sim::{crafts, durability, world as simw};
use bevy::prelude::*;

/// A node that shows an item's picture.
#[derive(Component)]
pub struct ItemIcon(pub String);

/// Pictures already asked for. Held, so windows that rebuild never flash.
#[derive(Resource, Default)]
pub struct ItemPictures(HashMap<String, Handle<Image>>);

/// Colour cast of an act's raw materials.
fn cast(act: Act, kind: &str) -> [f32; 3] {
    let metal = matches!(kind, "ore" | "ingot");
    match (act, kind) {
        (Act::Eden, _) if metal => [1.0, 0.66, 0.42],
        (Act::Hermon, _) if metal => [0.78, 0.84, 0.94],
        (Act::Nephilim, _) if metal => [0.92, 0.46, 0.36],
        (Act::Enoch, _) if metal => [0.55, 0.60, 0.70],
        (Act::Flood, _) if metal => [0.66, 0.95, 1.0],
        (Act::Eden, "gem") => [1.0, 0.62, 0.34],
        (Act::Hermon, "gem") => [0.86, 0.22, 0.34],
        (Act::Nephilim, "gem") => [1.0, 0.82, 0.22],
        (Act::Enoch, "gem") => [0.70, 0.62, 0.84],
        (Act::Flood, "gem") => [0.42, 0.82, 0.96],
        (Act::Eden, "essence") => [1.0, 0.74, 0.30],
        (Act::Hermon, "essence") => [0.62, 0.84, 1.0],
        (Act::Nephilim, "essence") => [1.0, 0.44, 0.34],
        (Act::Enoch, "essence") => [1.0, 0.54, 0.16],
        (Act::Flood, "essence") => [0.36, 0.66, 1.0],
        (Act::Eden, "cloth" | "fibre") => [1.0, 0.96, 0.84],
        (Act::Hermon, "cloth" | "fibre") => [0.72, 0.86, 0.66],
        (Act::Nephilim, "cloth" | "fibre") => [0.94, 0.70, 0.52],
        (Act::Enoch, "cloth" | "fibre") => [0.72, 0.68, 0.78],
        (Act::Flood, "cloth" | "fibre") => [0.56, 0.78, 0.88],
        (Act::Eden, "hide" | "leather") => [1.0, 0.92, 0.80],
        (Act::Hermon, "hide" | "leather") => [0.80, 0.88, 1.0],
        (Act::Nephilim, "hide" | "leather") => [1.0, 0.70, 0.54],
        (Act::Enoch, "hide" | "leather") => [0.62, 0.58, 0.60],
        (Act::Flood, "hide" | "leather") => [0.54, 0.72, 0.70],
        (Act::Eden, "herb") => [1.0, 0.98, 0.86],
        (Act::Hermon, "herb") => [0.76, 0.92, 1.0],
        (Act::Nephilim, "herb") => [1.0, 0.62, 0.52],
        (Act::Enoch, "herb") => [0.92, 0.70, 1.0],
        (Act::Flood, "herb") => [0.54, 0.86, 0.86],
        (Act::Eden, "fish") => [1.0, 0.98, 0.92],
        (Act::Hermon, "fish") => [0.92, 0.82, 0.86],
        (Act::Nephilim, "fish") => [0.82, 0.68, 0.50],
        (Act::Enoch, "fish") => [0.98, 0.80, 0.42],
        (Act::Flood, "fish") => [0.48, 0.70, 0.86],
        (Act::Eden, "meat") => [1.0, 1.0, 1.0],
        (Act::Hermon, "meat") => [0.88, 0.76, 0.80],
        (Act::Nephilim, "meat") => [0.92, 0.80, 0.66],
        (Act::Enoch, "meat") => [0.74, 0.60, 0.54],
        (Act::Flood, "meat") => [1.0, 0.86, 0.88],
        _ => [1.0, 1.0, 1.0],
    }
}

/// 1 plain, 2 fine, 3 masterwork: which of a gear kind's three pictures.
fn grade(item: &str) -> u8 {
    match durability::rarity_of(item) {
        Rarity::Poor | Rarity::Common => 1,
        Rarity::Uncommon => 2,
        _ => 3,
    }
}

/// The weapon picture an item's name asks for.
fn weapon(item: &str, spell: bool) -> &'static str {
    let has = |w: &[&str]| w.iter().any(|w| item.contains(w));
    if has(&["staff", "rod", "crook", "wand", "sceptre"]) {
        "staff"
    } else if has(&["dagger", "knife", "fang", "stiletto"]) {
        "dagger"
    } else if has(&["axe", "cleaver", "crusher", "hatchet", "maul", "hammer"]) {
        "axe"
    } else if has(&["sickle", "scythe"]) {
        "sickle"
    } else if has(&["glaive", "spear", "pike", "harpoon", "lance"]) {
        "glaive"
    } else if spell {
        "staff"
    } else {
        "blade"
    }
}

/// Old single items and materials, by hand.
fn oddment(item: &str) -> Option<&'static str> {
    Some(match item {
        "wood" => "staff_1",
        "stone" | "orichalcum_ore" => "ore",
        "luminous_quartz" => "gem",
        "bread" | "bitter_bread" => "dish_bread",
        "fruit" => "fruit",
        "golden_apple" => "apple",
        "energy_drink" => "elixir_haste",
        "healing_potion" => "potion_heal",
        "dew_of_hermon_vial" => "potion_mana",
        "hearthstone" => "hearthstone",
        "gate_token" => "token",
        "dire_wolf_horn" => "horn",
        "taming_lasso" => "lasso",
        "abyssal_slime" => "slime",
        "cainite_trophy" => "trophy",
        "celestial_ichor" => "elixir_guard",
        "giant_s_bone" | "heavy_bone" => "bone",
        "glowing_venom_gland" => "gland",
        "iron_scales" => "scales",
        "massive_ivory_tusk" => "tusk",
        "star_metal_dust" => "dust",
        "tainted_meat" => "meat",
        "watcher_s_core" => "core",
        "thick_leather" => "leather",
        "thick_hide" => "hide",
        _ if item.contains("pelt") => "pelt",
        _ if item.contains("fang") || item.contains("claw") => "fang",
        _ if item.contains("scroll") || item.contains("tablet") => "scroll",
        _ => return None,
    })
}

/// The picture and tint of an item.
pub fn icon_of(item: &str) -> (String, Color) {
    let plain = |k: &str| (k.to_string(), Color::WHITE);
    if let Some(i) = crafts::item(item).filter(|i| i.gear.is_none()) {
        let [r, g, b] = i.act.map(|a| cast(a, i.kind)).unwrap_or([1.0; 3]);
        return (i.icon.to_string(), Color::srgb(r, g, b));
    }
    if let Some(d) = simw::item_def(item) {
        let kind = if d.slot == "weapon" { weapon(item, d.spell > d.melee) } else { d.slot };
        return plain(&format!("{kind}_{}", grade(item)));
    }
    if item.starts_with("mount:") {
        return plain("saddle");
    }
    match item {
        "orichalcum_ore" => ("ore".into(), Color::srgb(1.0, 0.58, 0.50)),
        "luminous_quartz" => ("gem".into(), Color::srgb(0.70, 1.0, 0.90)),
        _ => plain(oddment(item).unwrap_or("pouch")),
    }
}

/// Asset path of an item's picture.
pub fn path_of(item: &str) -> String {
    format!("sprites/items/{}.png", icon_of(item).0)
}

/// A square picture of an item.
pub(crate) fn spawn(p: &mut ChildBuilder, item: &str, size: f32) {
    p.spawn((
        Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() },
        ItemIcon(item.to_string()),
    ));
}

/// Fill in the pictures of icons spawned since the last frame.
pub(crate) fn attach(
    mut commands: Commands,
    new: Query<(Entity, &ItemIcon), Added<ItemIcon>>,
    mut pictures: ResMut<ItemPictures>,
    assets: Option<Res<AssetServer>>,
) {
    let Some(assets) = assets else { return };
    for (e, icon) in &new {
        let (kind, tint) = icon_of(&icon.0);
        let image = pictures
            .0
            .entry(kind)
            .or_insert_with_key(|k| assets.load(format!("sprites/items/{k}.png")))
            .clone();
        if let Some(mut ec) = commands.get_entity(e) {
            ec.try_insert(ImageNode { image, color: tint, ..default() });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exists(item: &str) {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        assert!(root.join(path_of(item)).exists(), "{item} wants {}", path_of(item));
    }

    #[test]
    fn every_item_has_a_picture_on_disk() {
        for i in crafts::items() {
            exists(i.id);
        }
        for g in antediluvia_sim::gear::pool() {
            exists(g.def.id);
        }
        for d in simw::ITEMS {
            exists(d.id);
        }
        for i in simw::CONSUMABLES.iter().chain(simw::KEY_ITEMS) {
            exists(i);
            assert_ne!(icon_of(i).0, "pouch", "{i} deserves its own picture");
        }
        exists("mount:dire_wolf");
        exists("something_nobody_drew");
    }

    #[test]
    fn priced_materials_are_not_all_pouches() {
        let raw = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data/prices.json")).unwrap();
        let prices: HashMap<String, serde_json::Value> = serde_json::from_str(&raw).unwrap();
        for id in prices.keys() {
            exists(id);
            assert_ne!(icon_of(id).0, "pouch", "{id}");
        }
    }

    #[test]
    fn names_choose_the_weapon_and_rarity_the_finish() {
        assert_eq!(icon_of("oak_staff").0, "staff_1");
        assert!(icon_of("stone_axe").0.starts_with("axe_"));
        assert!(icon_of("flint_edged_sickle").0.starts_with("sickle_"));
        assert!(icon_of("leviathan_bone_glaive").0.starts_with("glaive_"));
        assert_eq!(icon_of("warlords_star_blade").0, "blade_3");
        let (a, b) = (icon_of("havilah_copper_ore"), icon_of("deep_silver_ore"));
        assert_eq!(a.0, b.0);
        assert_ne!(a.1, b.1, "ores of two lands differ in colour");
    }
}
