#!/usr/bin/env python3
# Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
"""Write assets/data/crafting.json and assets/data/rares.json.

Names are authored below; numbers come from the act tier, so every act has
the same shape: five gathered materials, three herbs, two fish, a crafted
suit of eleven pieces in two qualities, six potions and elixirs, four dishes
and eight named rares, each with a relic of its own.

Run from the repository root:  python3 scripts/gen_content.py
"""
import json
import math
import random

ACTS = ["eden", "hermon", "nephilim", "enoch", "flood"]
BAND = {"eden": (1, 12), "hermon": (13, 24), "nephilim": (25, 36), "enoch": (37, 48), "flood": (49, 60)}

# id, per act: ore, ingot, hide, leather, plant fibre, cloth, gem, essence
MATS = {
    "eden": ["havilah_copper_ore", "copper_ingot", "supple_hide", "garden_leather", "pishon_flax", "linen_bolt", "river_agate", "ember_of_the_cherubim"],
    "hermon": ["summit_iron_ore", "iron_ingot", "shaggy_hide", "frostbound_leather", "mountain_nettle", "nettlecloth_bolt", "ice_garnet", "oath_stone_shard"],
    "nephilim": ["red_waste_ore", "red_iron_ingot", "cracked_hide", "wasteland_leather", "desert_cotton", "duskcotton_bolt", "sun_jasper", "titans_marrow"],
    "enoch": ["foundry_slag_ore", "city_steel_ingot", "sooted_hide", "furnace_leather", "ashworm_silk", "ashsilk_bolt", "smoke_opal", "everburning_coal"],
    "flood": ["deep_silver_ore", "deep_silver_ingot", "drowned_hide", "pitch_cured_leather", "tide_hemp", "stormweave_bolt", "abyss_pearl", "heart_of_the_fountains"],
}
HERBS = {
    "eden": ["healers_hyssop", "gihon_lotus", "sunroot"],
    "hermon": ["frostmint", "cedar_moss", "giants_thistle"],
    "nephilim": ["blood_aloe", "bitter_wormwood", "camel_thorn"],
    "enoch": ["smelters_sage", "gutter_poppy", "brass_fern"],
    "flood": ["drowned_lily", "stormwort", "black_kelp"],
}
FISH = {
    "eden": ["silver_barbel", "tigris_carp"],
    "hermon": ["snowmelt_trout", "blind_char"],
    "nephilim": ["mudskin_catfish", "wadi_eel"],
    "enoch": ["canal_perch", "brassgill"],
    "flood": ["lantern_eel", "deluge_sturgeon"],
}
MEAT = {"eden": "tender_haunch", "hermon": "mountain_venison", "nephilim": "tough_brisket", "enoch": "smoked_shank", "flood": "salted_flank"}

# kind -> (skill, fine name, masterwork name) per act
KINDS = ["blade", "staff", "chest", "legs", "head", "wrist", "back", "neck", "finger", "hands", "feet"]
SKILL = {"blade": "smithing", "head": "smithing", "staff": "carving", "chest": "leatherworking", "legs": "leatherworking",
         "hands": "leatherworking", "feet": "leatherworking", "wrist": "tailoring", "back": "tailoring", "neck": "jewelry", "finger": "jewelry"}
SUIT = {
    "eden": ("Gardener", {
        "blade": ("copper_pruning_blade", "gardeners_falcata"), "staff": ("carved_fig_staff", "gardeners_crook"),
        "chest": ("stitched_garden_vest", "gardeners_jack"), "legs": ("stitched_garden_trousers", "gardeners_breeks"),
        "head": ("beaten_copper_cap", "gardeners_helm"), "wrist": ("linen_wrist_wraps", "gardeners_vambraces"),
        "back": ("linen_travel_cloak", "gardeners_mantle"), "neck": ("agate_pendant", "gardeners_amulet"),
        "finger": ("agate_ring", "gardeners_seal"), "hands": ("stitched_garden_gloves", "gardeners_gauntlets"),
        "feet": ("stitched_garden_boots", "gardeners_treads")}),
    "hermon": ("Oathbound", {
        "blade": ("summit_iron_sword", "oathbound_longblade"), "staff": ("frosted_cedar_staff", "oathbound_warstaff"),
        "chest": ("frosthide_brigandine", "oathbound_hauberk"), "legs": ("frosthide_leggings", "oathbound_legplates"),
        "head": ("ridged_iron_helm", "oathbound_greathelm"), "wrist": ("nettlecloth_cuffs", "oathbound_bracers"),
        "back": ("nettlecloth_shawl", "oathbound_cape"), "neck": ("garnet_choker", "oathbound_torc"),
        "finger": ("garnet_band", "oathbound_signet"), "hands": ("frosthide_mitts", "oathbound_grips"),
        "feet": ("frosthide_boots", "oathbound_sabatons")}),
    "nephilim": ("Giantbane", {
        "blade": ("red_iron_scimitar", "giantbane_cleaver"), "staff": ("ironwood_stave", "giantbane_totem"),
        "chest": ("wasteland_cuirass", "giantbane_cuirass"), "legs": ("wasteland_leggings", "giantbane_greaves"),
        "head": ("red_iron_visor", "giantbane_warhelm"), "wrist": ("duskcotton_bindings", "giantbane_armguards"),
        "back": ("duskcotton_burnoose", "giantbane_warcloak"), "neck": ("jasper_beads", "giantbane_gorget"),
        "finger": ("jasper_ring", "giantbane_loop"), "hands": ("wasteland_gloves", "giantbane_fists"),
        "feet": ("wasteland_boots", "giantbane_stompers")}),
    "enoch": ("Artificer", {
        "blade": ("city_steel_gladius", "artificers_edge"), "staff": ("brass_shod_staff", "artificers_conductor"),
        "chest": ("furnace_leather_coat", "artificers_warcoat"), "legs": ("furnace_leather_kilt", "artificers_legguards"),
        "head": ("riveted_steel_mask", "artificers_visor"), "wrist": ("ashsilk_sleeves", "artificers_manacles"),
        "back": ("ashsilk_cape", "artificers_drape"), "neck": ("opal_locket", "artificers_lens"),
        "finger": ("opal_ring", "artificers_loupe"), "hands": ("furnace_leather_gloves", "artificers_gauntlets"),
        "feet": ("furnace_leather_boots", "artificers_greatboots")}),
    "flood": ("Arkwright", {
        "blade": ("deep_silver_saber", "arkwrights_adze"), "staff": ("driftwood_staff", "arkwrights_mast"),
        "chest": ("pitch_cured_brigandine", "arkwrights_plate"), "legs": ("pitch_cured_waders", "arkwrights_legplates"),
        "head": ("deep_silver_helm", "arkwrights_crown"), "wrist": ("stormweave_wraps", "arkwrights_bracers"),
        "back": ("stormweave_cloak", "arkwrights_greatcloak"), "neck": ("pearl_strand", "arkwrights_compass"),
        "finger": ("pearl_ring", "arkwrights_covenant_ring"), "hands": ("pitch_cured_gloves", "arkwrights_grips"),
        "feet": ("pitch_cured_boots", "arkwrights_seaboots")}),
}
POTIONS = {
    "eden": ["minor", "Minor"], "hermon": ["lesser", "Lesser"], "nephilim": ["strong", "Strong"],
    "enoch": ["greater", "Greater"], "flood": ["grand", "Grand"],
}
DISHES = {
    "eden": ["grilled_barbel", "carp_and_herb_broth", "honeyed_haunch", "hearth_flatbread"],
    "hermon": ["smoked_trout", "char_chowder", "venison_skewers", "barley_cakes"],
    "nephilim": ["blackened_catfish", "eel_hotpot", "braised_brisket", "date_loaf"],
    "enoch": ["canal_fry", "brassgill_soup", "peppered_shank", "city_rye"],
    "flood": ["candied_eel", "sturgeon_stew", "sailors_roast", "ships_biscuit"],
}

# name, species word to look for in the bestiary, relic id, relic kind
# The dungeons' bosses leave these, two each (crates/sim/src/dungeons.rs).
# relic id, relic kind, level
HALL_RELICS = {
    "eden": [("shemvets_flensing_hook", "blade", 12), ("cloak_of_many_skins", "back", 12), ("choir_scale_leggings", "legs", 13),
             ("band_of_the_hundredth_voice", "finger", 13), ("whisperwood_crook", "staff", 14), ("crown_of_the_first_whisper", "head", 14)],
    "hermon": [("chainwardens_grips", "hands", 24), ("baraqs_broken_link", "wrist", 24), ("vaultstone_cuirass", "chest", 25),
               ("keystone_pendant", "neck", 25), ("oathbreakers_edge", "blade", 26), ("mantle_of_two_hundred", "back", 26)],
    "nephilim": [("gibbors_grave_boots", "feet", 36), ("shroudpin_of_the_unburied", "neck", 36), ("matrons_marrow_ladle", "staff", 37),
                 ("apron_of_cured_hide", "chest", 37), ("star_begotten_axe", "blade", 38), ("helm_of_the_first_slain", "head", 38)],
    "enoch": [("overseers_tally_ring", "finger", 48), ("irads_iron_gauntlets", "hands", 48), ("bellowhide_treads", "feet", 49),
              ("breath_of_the_furnace", "staff", 49), ("the_necessary_blade", "blade", 50), ("masterwork_heartplate", "chest", 50)],
    "flood": [("archivists_long_sleeves", "wrist", 60), ("methuels_last_index", "neck", 60), ("inktide_greaves", "legs", 60),
              ("a_name_written_twice", "finger", 60), ("rahavs_swallowed_verse", "staff", 60), ("robe_of_running_ink", "chest", 60)],
}
RARES = {
    "eden": [
        ("Old Thornhide", "razor_boar", "thornhide_tusk_ring", "finger"),
        ("Pale Nahash", "serpent", "shed_skin_of_nahash", "back"),
        ("Rootmother Ashvat", "megatherium", "rootmothers_heartwood", "staff"),
        ("Ganzir the Gate-Gnawer", "smilodon", "gatebreaker_fang", "blade"),
        ("Two-Shadow", "dire_wolf", "twin_shadow_boots", "feet"),
        ("Sister Mudback", "crocodile", "mudback_waders", "legs"),
        ("Hollow Antler", "elasmotherium", "crown_of_hollow_antler", "head"),
        ("The Orchard Glutton", "cave_bear", "gluttons_paw_mitts", "hands")],
    "hermon": [
        ("Whitemaw", "dire_wolf", "whitemaw_pelt", "back"),
        ("Icecrown Tarshish", "mammoth", "icecrown_helm", "head"),
        ("The Bell-Voiced Crag", "tortoise", "bell_of_the_crag", "neck"),
        ("Kesil Star-Eater", "giant_eagle", "star_eaters_talon", "blade"),
        ("Grandmother Rime", "cave_bear", "rimeclaw_gloves", "hands"),
        ("Tatter-Wing", "pterosaur", "tatterwing_leggings", "legs"),
        ("Azal's Forgotten Hound", "cave_lion", "hound_collar_of_azal", "neck"),
        ("Glacier Worm Lahmu", "deep_crawler", "lahmus_spine", "staff")],
    "nephilim": [
        ("Bonebreaker Gath", "behemoth", "gaths_knucklebones", "finger"),
        ("Dune-Mother Tiamet", "serpent", "dune_mothers_coil", "wrist"),
        ("Red Marrow", "smilodon", "red_marrow_glaive", "blade"),
        ("Mahawai's Lost Mount", "giant_eagle", "saddlecloth_of_mahawai", "back"),
        ("The Trampler of Seven Camps", "mastodon", "seven_camps_greaves", "legs"),
        ("Saltjaw", "crocodile", "saltjaw_hauberk", "chest"),
        ("Burning Ibex", "elasmotherium", "burning_ibex_crown", "head"),
        ("Pit Champion Arba", "cave_bear", "pit_champions_wraps", "hands")],
    "enoch": [
        ("The Clockless Ox", "aurochs", "clockless_heart", "neck"),
        ("Sewer Queen Naamath", "crocodile", "sewer_queens_slippers", "feet"),
        ("Cinder Jackal", "dire_wolf", "cinder_jackal_muzzle", "head"),
        ("Ninth Furnace", "salamander", "ninth_furnace_brand", "blade"),
        ("Brass-Eyed Lurker", "deep_crawler", "brass_eye_monocle", "finger"),
        ("The Tollkeeper", "tortoise", "tollkeepers_shell", "chest"),
        ("Lamech's Blind Hunter", "smilodon", "blind_hunters_bracers", "wrist"),
        ("Soot Widow", "chimera", "soot_widows_distaff", "staff")],
    "flood": [
        ("Drowned Bull of Heaven", "aurochs", "bull_of_heaven_horn", "staff"),
        ("Mother of Undertow", "leviathan", "undertow_mantle", "back"),
        ("Last of the Ravens", "pterosaur", "last_ravens_claw", "blade"),
        ("The Hundred-Day Hunger", "behemoth", "hundred_day_girdle", "legs"),
        ("Pitch-Black Pike", "crocodile", "pike_scale_corselet", "chest"),
        ("Rahab the Lesser", "serpent", "rahabs_eyelid", "neck"),
        ("Stormhorn", "elasmotherium", "stormhorn_helm", "head"),
        ("The Ark-Gnawer", "deep_crawler", "ark_gnawers_teeth", "finger")],
}

# Rare materials each act's masterworks ask for (from its caves' Dwellers
# and ore veins, and from its bestiary).
CAVE = {"eden": ["orichalcum_ore", "luminous_quartz"], "hermon": ["watcher_steel_scraps", "celestial_copper"],
        "nephilim": ["blood_iron", "nephilim_bone_fragments"], "enoch": ["celestial_copper", "mithril_like_edenium"],
        "flood": ["mithril_like_edenium", "abyssal_coal"]}


def main():
    items, recipes = [], []

    def item(id, kind, icon, price, act=None, **kw):
        assert id not in {i["id"] for i in items}, id
        items.append({"id": id, "kind": kind, "icon": icon, "price": price, "act": act, **kw})

    def recipe(id, skill, level, inputs, count=1):
        recipes.append({"id": id, "skill": skill, "level": level, "inputs": inputs, "count": count})

    # What the innkeeper stocks for craftspeople: gold leaves the game here.
    item("glass_vial", "reagent", "vial", 3)
    item("waxed_thread", "reagent", "thread", 3)
    item("rock_salt", "reagent", "salt", 2)
    item("polishing_sand", "reagent", "sand", 4)

    for t, act in enumerate(ACTS):
        lo, hi = BAND[act]
        sk = t * 60  # skill needed at the bottom of this tier
        ore, ingot, hide, leather, fibre, cloth, gem, essence = MATS[act]
        p = [3, 7, 13, 20, 29][t]  # price of one gathered material
        item(ore, "ore", "ore", p, act)
        item(hide, "hide", "hide", p, act)
        item(fibre, "fibre", "fibre", p, act)
        item(gem, "gem", "gem", p * 3, act)
        item(MEAT[act], "meat", "meat", p, act)
        item(essence, "essence", "essence", p * 12, act)
        item(ingot, "ingot", "ingot", p * 2 + 2, act)
        item(leather, "leather", "leather", p * 2 + 2, act)
        item(cloth, "cloth", "cloth", p * 2 + 2, act)
        recipe(ingot, "smithing", max(1, sk), [[ore, 2]])
        recipe(leather, "leatherworking", max(1, sk), [[hide, 2], ["rock_salt", 1]])
        recipe(cloth, "tailoring", max(1, sk), [[fibre, 2]])
        for h, herb in enumerate(HERBS[act]):
            item(herb, "herb", f"herb{h + 1}", p, act)
        for f, fish in enumerate(FISH[act]):
            item(fish, "fish", f"fish{f + 1}", p, act)

        # Potions and elixirs.
        small, _ = POTIONS[act]
        h1, h2, h3 = HERBS[act]
        amount = [90, 200, 340, 500, 680][t]
        pct = [5, 7, 9, 11, 13][t]
        level = max(1, lo)
        item(f"{small}_healing_draught", "potion", "potion_heal", p * 3 + 4, act, level=level, heal=amount)
        item(f"{small}_spirit_draught", "potion", "potion_mana", p * 3 + 4, act, level=level, mana=int(amount * 0.6), stamina=int(amount * 0.6))
        item(f"{small}_elixir_of_might", "elixir", "elixir_might", p * 4 + 6, act, level=level, aura="might", mag=pct / 100, secs=900)
        item(f"{small}_elixir_of_stone", "elixir", "elixir_guard", p * 4 + 6, act, level=level, aura="guard", mag=pct / 100, secs=900)
        item(f"{small}_elixir_of_swiftness", "elixir", "elixir_haste", p * 4 + 6, act, level=level, aura="haste", mag=(pct + 3) / 100, secs=600)
        item(f"{small}_warding_oil", "elixir", "elixir_shield", p * 4 + 6, act, level=level, aura="shield", mag=int(amount * 0.8), secs=120)
        recipe(f"{small}_healing_draught", "alchemy", max(1, sk), [[h1, 2], ["glass_vial", 1]], 2)
        recipe(f"{small}_spirit_draught", "alchemy", sk + 10, [[h2, 2], ["glass_vial", 1]], 2)
        recipe(f"{small}_elixir_of_might", "alchemy", sk + 20, [[h3, 2], [h1, 1], ["glass_vial", 1]])
        recipe(f"{small}_elixir_of_stone", "alchemy", sk + 25, [[h3, 1], [h2, 2], ["glass_vial", 1]])
        recipe(f"{small}_elixir_of_swiftness", "alchemy", sk + 35, [[h2, 1], [h3, 2], ["glass_vial", 1]])
        recipe(f"{small}_warding_oil", "alchemy", sk + 45, [[h1, 2], [h2, 2], [FISH[act][1], 1], ["glass_vial", 1]])

        # Dishes: mend over half a minute, and the better ones keep a buff.
        d = DISHES[act]
        mend = [6, 13, 22, 32, 44][t]
        item(d[0], "food", "dish_fish", p + 3, act, level=level, aura="hot", mag=mend, secs=20)
        item(d[1], "food", "dish_soup", p * 2 + 4, act, level=level, aura="hot", mag=mend, secs=20, stamina=int(amount * 0.4), mana=int(amount * 0.4))
        item(d[2], "food", "dish_roast", p * 2 + 4, act, level=level, aura="hot", mag=round(mend * 1.4), secs=20)
        item(d[3], "food", "dish_bread", p + 3, act, level=level, aura="hot", mag=round(mend * 0.7), secs=30, wake=25)
        recipe(d[0], "cooking", max(1, sk), [[FISH[act][0], 1]])
        recipe(d[1], "cooking", sk + 15, [[FISH[act][1], 1], [h1, 1], ["rock_salt", 1]])
        recipe(d[2], "cooking", sk + 25, [[MEAT[act], 2], ["rock_salt", 1]])
        recipe(d[3], "cooking", sk + 35, [[MEAT[act], 1], [h2, 1], ["rock_salt", 2]], 2)

        # Crafted gear in two qualities.
        nth = {}
        main_mat = {"smithing": ingot, "carving": "wood", "leatherworking": leather, "tailoring": cloth, "jewelry": gem}
        for k, kind in enumerate(KINDS):
            fine, master = SUIT[act][1][kind]
            skill = SKILL[kind]
            mat = main_mat[skill]
            n = {"chest": 6, "legs": 5, "blade": 5, "staff": 5}.get(kind, 4) if skill != "jewelry" else 2
            side = {"smithing": ["polishing_sand", 2], "carving": [ingot, 1], "leatherworking": ["waxed_thread", 2],
                    "tailoring": ["waxed_thread", 2], "jewelry": [ingot, 1]}[skill]
            base = [12, 40, 80, 118, 155][t]
            item(fine, "gear", kind, base, act, level=lo + 3, tier=1, gear=kind)
            item(master, "gear", kind, base * 3, act, level=lo + 9, tier=3, gear=kind, set=SUIT[act][0].lower())
            i = nth.get(skill, 0)  # a skill's first piece opens with the tier
            nth[skill] = i + 1
            recipe(fine, skill, max(1, sk + i * 5), [[mat, n], side])
            recipe(master, skill, sk + 35 + i * 5, [[mat, n * 2], side, [CAVE[act][k % 2], 2], [essence, 1]])

    # Named rares.
    rng = random.Random(20270101)
    mobs = json.load(open("assets/data/mobs.json"))
    rares = []
    for t, act in enumerate(ACTS):
        lo, hi = BAND[act]
        for relic, kind, level in HALL_RELICS[act]:
            item(relic, "gear", kind, [120, 240, 360, 480, 600][t], act, level=level, tier=4, gear=kind)
        for i, (name, word, relic, kind) in enumerate(RARES[act]):
            pool = sorted({m["tag"] for m in mobs if m["act"] == act and word in m["tag"]})
            assert pool, (act, word)
            tag = pool[rng.randrange(len(pool))]
            level = lo + 2 + round(i * (hi - lo - 3) / 7)
            a = math.tau * (i * 0.382 + t * 0.17) + rng.uniform(-0.2, 0.2)
            r = 1000 + (level - lo) / (hi - lo) * 2100
            x, y = r * math.cos(a), r * math.sin(a)
            x, y = max(-3300, min(3300, x)), max(-3300, min(3300, y))
            # Eden's rares keep out of the country where new characters learn.
            while act == "eden" and (math.hypot(x, y) < 1600 or math.hypot(x - 2950, y) < 1350):
                x, y = x - 120, y + math.copysign(60, y)
            rares.append({"name": name, "act": act, "tag": tag, "level": level, "x": round(x), "y": round(y), "relic": relic})
            item(relic, "gear", kind, [90, 190, 290, 390, 480][t], act, level=level, tier=3, gear=kind)

    # Each suit in full: worn pieces of a set add up.
    sets = [{"id": SUIT[a][0].lower(), "name": f"{SUIT[a][0]}'s Regalia" if a in ("eden", "enoch", "flood") else f"{SUIT[a][0]} Regalia", "act": a} for a in ACTS]

    ids = {i["id"] for i in items}
    known = {"wood", "stone", "orichalcum_ore", "luminous_quartz", "watcher_steel_scraps", "celestial_copper", "blood_iron",
             "nephilim_bone_fragments", "mithril_like_edenium", "abyssal_coal"}
    for r in recipes:
        assert r["id"] in ids
        for i, n in r["inputs"]:
            assert i in ids or i in known, i
    out = {"items": items, "recipes": recipes, "sets": sets}
    with open("assets/data/crafting.json", "w") as f:
        f.write("{\n" + ",\n".join(f' "{k}": [\n' + ",\n".join("  " + json.dumps(x) for x in v) + "\n ]" for k, v in out.items()) + "\n}\n")
    with open("assets/data/rares.json", "w") as f:
        f.write("[\n" + ",\n".join(" " + json.dumps(x) for x in rares) + "\n]\n")
    print(len(items), "items,", len(recipes), "recipes,", len(rares), "rares,", sum(i["kind"] == "gear" for i in items), "gear pieces")


if __name__ == "__main__":
    main()
