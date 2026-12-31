# Improvements ledger: content of v0.13

Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.

Written by `crates/sim/examples/ledger.rs` from the game's data. Every row is in the
game and none was there in v0.12. Hand-made features and fixes are in `IMPROVEMENTS.md`.

| # | Kind | Id | What it is |
|---|---|---|---|
| 1 | item | `glass_vial` | reagent |
| 2 | item | `waxed_thread` | reagent |
| 3 | item | `rock_salt` | reagent |
| 4 | item | `polishing_sand` | reagent |
| 5 | item | `havilah_copper_ore` | ore |
| 6 | item | `supple_hide` | hide |
| 7 | item | `pishon_flax` | fibre |
| 8 | item | `river_agate` | gem |
| 9 | item | `tender_haunch` | meat |
| 10 | item | `ember_of_the_cherubim` | essence |
| 11 | item | `copper_ingot` | ingot |
| 12 | item | `garden_leather` | leather |
| 13 | item | `linen_bolt` | cloth |
| 14 | item | `healers_hyssop` | herb |
| 15 | item | `gihon_lotus` | herb |
| 16 | item | `sunroot` | herb |
| 17 | item | `silver_barbel` | fish |
| 18 | item | `tigris_carp` | fish |
| 19 | item | `minor_healing_draught` | potion |
| 20 | item | `minor_spirit_draught` | potion |
| 21 | item | `minor_elixir_of_might` | elixir: You deal 5% more damage for 15 minutes. |
| 22 | item | `minor_elixir_of_stone` | elixir: You take 5% less damage for 15 minutes. |
| 23 | item | `minor_elixir_of_swiftness` | elixir: You move 8% faster for 10 minutes. |
| 24 | item | `minor_warding_oil` | elixir: Absorbs 72 damage within 2 minutes. |
| 25 | item | `grilled_barbel` | food: Mends 6 health a second for 20 seconds. |
| 26 | item | `carp_and_herb_broth` | food: Mends 6 health a second for 20 seconds. |
| 27 | item | `honeyed_haunch` | food: Mends 8 health a second for 20 seconds. |
| 28 | item | `hearth_flatbread` | food: Mends 4 health a second for 30 seconds. |
| 29 | item | `copper_pruning_blade` | gear |
| 30 | item | `gardeners_falcata` | gear |
| 31 | item | `carved_fig_staff` | gear |
| 32 | item | `gardeners_crook` | gear |
| 33 | item | `stitched_garden_vest` | gear |
| 34 | item | `gardeners_jack` | gear |
| 35 | item | `stitched_garden_trousers` | gear |
| 36 | item | `gardeners_breeks` | gear |
| 37 | item | `beaten_copper_cap` | gear |
| 38 | item | `gardeners_helm` | gear |
| 39 | item | `linen_wrist_wraps` | gear |
| 40 | item | `gardeners_vambraces` | gear |
| 41 | item | `linen_travel_cloak` | gear |
| 42 | item | `gardeners_mantle` | gear |
| 43 | item | `agate_pendant` | gear |
| 44 | item | `gardeners_amulet` | gear |
| 45 | item | `agate_ring` | gear |
| 46 | item | `gardeners_seal` | gear |
| 47 | item | `stitched_garden_gloves` | gear |
| 48 | item | `gardeners_gauntlets` | gear |
| 49 | item | `stitched_garden_boots` | gear |
| 50 | item | `gardeners_treads` | gear |
| 51 | item | `summit_iron_ore` | ore |
| 52 | item | `shaggy_hide` | hide |
| 53 | item | `mountain_nettle` | fibre |
| 54 | item | `ice_garnet` | gem |
| 55 | item | `mountain_venison` | meat |
| 56 | item | `oath_stone_shard` | essence |
| 57 | item | `iron_ingot` | ingot |
| 58 | item | `frostbound_leather` | leather |
| 59 | item | `nettlecloth_bolt` | cloth |
| 60 | item | `frostmint` | herb |
| 61 | item | `cedar_moss` | herb |
| 62 | item | `giants_thistle` | herb |
| 63 | item | `snowmelt_trout` | fish |
| 64 | item | `blind_char` | fish |
| 65 | item | `lesser_healing_draught` | potion |
| 66 | item | `lesser_spirit_draught` | potion |
| 67 | item | `lesser_elixir_of_might` | elixir: You deal 7% more damage for 15 minutes. |
| 68 | item | `lesser_elixir_of_stone` | elixir: You take 7% less damage for 15 minutes. |
| 69 | item | `lesser_elixir_of_swiftness` | elixir: You move 10% faster for 10 minutes. |
| 70 | item | `lesser_warding_oil` | elixir: Absorbs 160 damage within 2 minutes. |
| 71 | item | `smoked_trout` | food: Mends 13 health a second for 20 seconds. |
| 72 | item | `char_chowder` | food: Mends 13 health a second for 20 seconds. |
| 73 | item | `venison_skewers` | food: Mends 18 health a second for 20 seconds. |
| 74 | item | `barley_cakes` | food: Mends 9 health a second for 30 seconds. |
| 75 | item | `summit_iron_sword` | gear |
| 76 | item | `oathbound_longblade` | gear |
| 77 | item | `frosted_cedar_staff` | gear |
| 78 | item | `oathbound_warstaff` | gear |
| 79 | item | `frosthide_brigandine` | gear |
| 80 | item | `oathbound_hauberk` | gear |
| 81 | item | `frosthide_leggings` | gear |
| 82 | item | `oathbound_legplates` | gear |
| 83 | item | `ridged_iron_helm` | gear |
| 84 | item | `oathbound_greathelm` | gear |
| 85 | item | `nettlecloth_cuffs` | gear |
| 86 | item | `oathbound_bracers` | gear |
| 87 | item | `nettlecloth_shawl` | gear |
| 88 | item | `oathbound_cape` | gear |
| 89 | item | `garnet_choker` | gear |
| 90 | item | `oathbound_torc` | gear |
| 91 | item | `garnet_band` | gear |
| 92 | item | `oathbound_signet` | gear |
| 93 | item | `frosthide_mitts` | gear |
| 94 | item | `oathbound_grips` | gear |
| 95 | item | `frosthide_boots` | gear |
| 96 | item | `oathbound_sabatons` | gear |
| 97 | item | `red_waste_ore` | ore |
| 98 | item | `cracked_hide` | hide |
| 99 | item | `desert_cotton` | fibre |
| 100 | item | `sun_jasper` | gem |
| 101 | item | `tough_brisket` | meat |
| 102 | item | `titans_marrow` | essence |
| 103 | item | `red_iron_ingot` | ingot |
| 104 | item | `wasteland_leather` | leather |
| 105 | item | `duskcotton_bolt` | cloth |
| 106 | item | `blood_aloe` | herb |
| 107 | item | `bitter_wormwood` | herb |
| 108 | item | `camel_thorn` | herb |
| 109 | item | `mudskin_catfish` | fish |
| 110 | item | `wadi_eel` | fish |
| 111 | item | `strong_healing_draught` | potion |
| 112 | item | `strong_spirit_draught` | potion |
| 113 | item | `strong_elixir_of_might` | elixir: You deal 9% more damage for 15 minutes. |
| 114 | item | `strong_elixir_of_stone` | elixir: You take 9% less damage for 15 minutes. |
| 115 | item | `strong_elixir_of_swiftness` | elixir: You move 12% faster for 10 minutes. |
| 116 | item | `strong_warding_oil` | elixir: Absorbs 272 damage within 2 minutes. |
| 117 | item | `blackened_catfish` | food: Mends 22 health a second for 20 seconds. |
| 118 | item | `eel_hotpot` | food: Mends 22 health a second for 20 seconds. |
| 119 | item | `braised_brisket` | food: Mends 31 health a second for 20 seconds. |
| 120 | item | `date_loaf` | food: Mends 15 health a second for 30 seconds. |
| 121 | item | `red_iron_scimitar` | gear |
| 122 | item | `giantbane_cleaver` | gear |
| 123 | item | `ironwood_stave` | gear |
| 124 | item | `giantbane_totem` | gear |
| 125 | item | `wasteland_cuirass` | gear |
| 126 | item | `giantbane_cuirass` | gear |
| 127 | item | `wasteland_leggings` | gear |
| 128 | item | `giantbane_greaves` | gear |
| 129 | item | `red_iron_visor` | gear |
| 130 | item | `giantbane_warhelm` | gear |
| 131 | item | `duskcotton_bindings` | gear |
| 132 | item | `giantbane_armguards` | gear |
| 133 | item | `duskcotton_burnoose` | gear |
| 134 | item | `giantbane_warcloak` | gear |
| 135 | item | `jasper_beads` | gear |
| 136 | item | `giantbane_gorget` | gear |
| 137 | item | `jasper_ring` | gear |
| 138 | item | `giantbane_loop` | gear |
| 139 | item | `wasteland_gloves` | gear |
| 140 | item | `giantbane_fists` | gear |
| 141 | item | `wasteland_boots` | gear |
| 142 | item | `giantbane_stompers` | gear |
| 143 | item | `foundry_slag_ore` | ore |
| 144 | item | `sooted_hide` | hide |
| 145 | item | `ashworm_silk` | fibre |
| 146 | item | `smoke_opal` | gem |
| 147 | item | `smoked_shank` | meat |
| 148 | item | `everburning_coal` | essence |
| 149 | item | `city_steel_ingot` | ingot |
| 150 | item | `furnace_leather` | leather |
| 151 | item | `ashsilk_bolt` | cloth |
| 152 | item | `smelters_sage` | herb |
| 153 | item | `gutter_poppy` | herb |
| 154 | item | `brass_fern` | herb |
| 155 | item | `canal_perch` | fish |
| 156 | item | `brassgill` | fish |
| 157 | item | `greater_healing_draught` | potion |
| 158 | item | `greater_spirit_draught` | potion |
| 159 | item | `greater_elixir_of_might` | elixir: You deal 11% more damage for 15 minutes. |
| 160 | item | `greater_elixir_of_stone` | elixir: You take 11% less damage for 15 minutes. |
| 161 | item | `greater_elixir_of_swiftness` | elixir: You move 14% faster for 10 minutes. |
| 162 | item | `greater_warding_oil` | elixir: Absorbs 400 damage within 2 minutes. |
| 163 | item | `canal_fry` | food: Mends 32 health a second for 20 seconds. |
| 164 | item | `brassgill_soup` | food: Mends 32 health a second for 20 seconds. |
| 165 | item | `peppered_shank` | food: Mends 45 health a second for 20 seconds. |
| 166 | item | `city_rye` | food: Mends 22 health a second for 30 seconds. |
| 167 | item | `city_steel_gladius` | gear |
| 168 | item | `artificers_edge` | gear |
| 169 | item | `brass_shod_staff` | gear |
| 170 | item | `artificers_conductor` | gear |
| 171 | item | `furnace_leather_coat` | gear |
| 172 | item | `artificers_warcoat` | gear |
| 173 | item | `furnace_leather_kilt` | gear |
| 174 | item | `artificers_legguards` | gear |
| 175 | item | `riveted_steel_mask` | gear |
| 176 | item | `artificers_visor` | gear |
| 177 | item | `ashsilk_sleeves` | gear |
| 178 | item | `artificers_manacles` | gear |
| 179 | item | `ashsilk_cape` | gear |
| 180 | item | `artificers_drape` | gear |
| 181 | item | `opal_locket` | gear |
| 182 | item | `artificers_lens` | gear |
| 183 | item | `opal_ring` | gear |
| 184 | item | `artificers_loupe` | gear |
| 185 | item | `furnace_leather_gloves` | gear |
| 186 | item | `artificers_gauntlets` | gear |
| 187 | item | `furnace_leather_boots` | gear |
| 188 | item | `artificers_greatboots` | gear |
| 189 | item | `deep_silver_ore` | ore |
| 190 | item | `drowned_hide` | hide |
| 191 | item | `tide_hemp` | fibre |
| 192 | item | `abyss_pearl` | gem |
| 193 | item | `salted_flank` | meat |
| 194 | item | `heart_of_the_fountains` | essence |
| 195 | item | `deep_silver_ingot` | ingot |
| 196 | item | `pitch_cured_leather` | leather |
| 197 | item | `stormweave_bolt` | cloth |
| 198 | item | `drowned_lily` | herb |
| 199 | item | `stormwort` | herb |
| 200 | item | `black_kelp` | herb |
| 201 | item | `lantern_eel` | fish |
| 202 | item | `deluge_sturgeon` | fish |
| 203 | item | `grand_healing_draught` | potion |
| 204 | item | `grand_spirit_draught` | potion |
| 205 | item | `grand_elixir_of_might` | elixir: You deal 13% more damage for 15 minutes. |
| 206 | item | `grand_elixir_of_stone` | elixir: You take 13% less damage for 15 minutes. |
| 207 | item | `grand_elixir_of_swiftness` | elixir: You move 16% faster for 10 minutes. |
| 208 | item | `grand_warding_oil` | elixir: Absorbs 544 damage within 2 minutes. |
| 209 | item | `candied_eel` | food: Mends 44 health a second for 20 seconds. |
| 210 | item | `sturgeon_stew` | food: Mends 44 health a second for 20 seconds. |
| 211 | item | `sailors_roast` | food: Mends 62 health a second for 20 seconds. |
| 212 | item | `ships_biscuit` | food: Mends 31 health a second for 30 seconds. |
| 213 | item | `deep_silver_saber` | gear |
| 214 | item | `arkwrights_adze` | gear |
| 215 | item | `driftwood_staff` | gear |
| 216 | item | `arkwrights_mast` | gear |
| 217 | item | `pitch_cured_brigandine` | gear |
| 218 | item | `arkwrights_plate` | gear |
| 219 | item | `pitch_cured_waders` | gear |
| 220 | item | `arkwrights_legplates` | gear |
| 221 | item | `deep_silver_helm` | gear |
| 222 | item | `arkwrights_crown` | gear |
| 223 | item | `stormweave_wraps` | gear |
| 224 | item | `arkwrights_bracers` | gear |
| 225 | item | `stormweave_cloak` | gear |
| 226 | item | `arkwrights_greatcloak` | gear |
| 227 | item | `pearl_strand` | gear |
| 228 | item | `arkwrights_compass` | gear |
| 229 | item | `pearl_ring` | gear |
| 230 | item | `arkwrights_covenant_ring` | gear |
| 231 | item | `pitch_cured_gloves` | gear |
| 232 | item | `arkwrights_grips` | gear |
| 233 | item | `pitch_cured_boots` | gear |
| 234 | item | `arkwrights_seaboots` | gear |
| 235 | item | `shemvets_flensing_hook` | gear |
| 236 | item | `cloak_of_many_skins` | gear |
| 237 | item | `choir_scale_leggings` | gear |
| 238 | item | `band_of_the_hundredth_voice` | gear |
| 239 | item | `whisperwood_crook` | gear |
| 240 | item | `crown_of_the_first_whisper` | gear |
| 241 | item | `thornhide_tusk_ring` | gear |
| 242 | item | `shed_skin_of_nahash` | gear |
| 243 | item | `rootmothers_heartwood` | gear |
| 244 | item | `gatebreaker_fang` | gear |
| 245 | item | `twin_shadow_boots` | gear |
| 246 | item | `mudback_waders` | gear |
| 247 | item | `crown_of_hollow_antler` | gear |
| 248 | item | `gluttons_paw_mitts` | gear |
| 249 | item | `chainwardens_grips` | gear |
| 250 | item | `baraqs_broken_link` | gear |
| 251 | item | `vaultstone_cuirass` | gear |
| 252 | item | `keystone_pendant` | gear |
| 253 | item | `oathbreakers_edge` | gear |
| 254 | item | `mantle_of_two_hundred` | gear |
| 255 | item | `whitemaw_pelt` | gear |
| 256 | item | `icecrown_helm` | gear |
| 257 | item | `bell_of_the_crag` | gear |
| 258 | item | `star_eaters_talon` | gear |
| 259 | item | `rimeclaw_gloves` | gear |
| 260 | item | `tatterwing_leggings` | gear |
| 261 | item | `hound_collar_of_azal` | gear |
| 262 | item | `lahmus_spine` | gear |
| 263 | item | `gibbors_grave_boots` | gear |
| 264 | item | `shroudpin_of_the_unburied` | gear |
| 265 | item | `matrons_marrow_ladle` | gear |
| 266 | item | `apron_of_cured_hide` | gear |
| 267 | item | `star_begotten_axe` | gear |
| 268 | item | `helm_of_the_first_slain` | gear |
| 269 | item | `gaths_knucklebones` | gear |
| 270 | item | `dune_mothers_coil` | gear |
| 271 | item | `red_marrow_glaive` | gear |
| 272 | item | `saddlecloth_of_mahawai` | gear |
| 273 | item | `seven_camps_greaves` | gear |
| 274 | item | `saltjaw_hauberk` | gear |
| 275 | item | `burning_ibex_crown` | gear |
| 276 | item | `pit_champions_wraps` | gear |
| 277 | item | `overseers_tally_ring` | gear |
| 278 | item | `irads_iron_gauntlets` | gear |
| 279 | item | `bellowhide_treads` | gear |
| 280 | item | `breath_of_the_furnace` | gear |
| 281 | item | `the_necessary_blade` | gear |
| 282 | item | `masterwork_heartplate` | gear |
| 283 | item | `clockless_heart` | gear |
| 284 | item | `sewer_queens_slippers` | gear |
| 285 | item | `cinder_jackal_muzzle` | gear |
| 286 | item | `ninth_furnace_brand` | gear |
| 287 | item | `brass_eye_monocle` | gear |
| 288 | item | `tollkeepers_shell` | gear |
| 289 | item | `blind_hunters_bracers` | gear |
| 290 | item | `soot_widows_distaff` | gear |
| 291 | item | `archivists_long_sleeves` | gear |
| 292 | item | `methuels_last_index` | gear |
| 293 | item | `inktide_greaves` | gear |
| 294 | item | `a_name_written_twice` | gear |
| 295 | item | `rahavs_swallowed_verse` | gear |
| 296 | item | `robe_of_running_ink` | gear |
| 297 | item | `bull_of_heaven_horn` | gear |
| 298 | item | `undertow_mantle` | gear |
| 299 | item | `last_ravens_claw` | gear |
| 300 | item | `hundred_day_girdle` | gear |
| 301 | item | `pike_scale_corselet` | gear |
| 302 | item | `rahabs_eyelid` | gear |
| 303 | item | `stormhorn_helm` | gear |
| 304 | item | `ark_gnawers_teeth` | gear |
| 305 | recipe | `copper_ingot` | smithing 1: 2 havilah copper ore |
| 306 | recipe | `garden_leather` | leatherworking 1: 2 supple hide, 1 rock salt |
| 307 | recipe | `linen_bolt` | tailoring 1: 2 pishon flax |
| 308 | recipe | `minor_healing_draught` | alchemy 1: 2 healers hyssop, 1 glass vial |
| 309 | recipe | `minor_spirit_draught` | alchemy 10: 2 gihon lotus, 1 glass vial |
| 310 | recipe | `minor_elixir_of_might` | alchemy 20: 2 sunroot, 1 healers hyssop, 1 glass vial |
| 311 | recipe | `minor_elixir_of_stone` | alchemy 25: 1 sunroot, 2 gihon lotus, 1 glass vial |
| 312 | recipe | `minor_elixir_of_swiftness` | alchemy 35: 1 gihon lotus, 2 sunroot, 1 glass vial |
| 313 | recipe | `minor_warding_oil` | alchemy 45: 2 healers hyssop, 2 gihon lotus, 1 tigris carp, 1 glass vial |
| 314 | recipe | `grilled_barbel` | cooking 1: 1 silver barbel |
| 315 | recipe | `carp_and_herb_broth` | cooking 15: 1 tigris carp, 1 healers hyssop, 1 rock salt |
| 316 | recipe | `honeyed_haunch` | cooking 25: 2 tender haunch, 1 rock salt |
| 317 | recipe | `hearth_flatbread` | cooking 35: 1 tender haunch, 1 gihon lotus, 2 rock salt |
| 318 | recipe | `copper_pruning_blade` | smithing 1: 5 copper ingot, 2 polishing sand |
| 319 | recipe | `gardeners_falcata` | smithing 35: 10 copper ingot, 2 polishing sand, 2 orichalcum ore, 1 ember of the cherubim |
| 320 | recipe | `carved_fig_staff` | carving 1: 5 wood, 1 copper ingot |
| 321 | recipe | `gardeners_crook` | carving 35: 10 wood, 1 copper ingot, 2 luminous quartz, 1 ember of the cherubim |
| 322 | recipe | `stitched_garden_vest` | leatherworking 1: 6 garden leather, 2 waxed thread |
| 323 | recipe | `gardeners_jack` | leatherworking 35: 12 garden leather, 2 waxed thread, 2 orichalcum ore, 1 ember of the cherubim |
| 324 | recipe | `stitched_garden_trousers` | leatherworking 5: 5 garden leather, 2 waxed thread |
| 325 | recipe | `gardeners_breeks` | leatherworking 40: 10 garden leather, 2 waxed thread, 2 luminous quartz, 1 ember of the cherubim |
| 326 | recipe | `beaten_copper_cap` | smithing 5: 4 copper ingot, 2 polishing sand |
| 327 | recipe | `gardeners_helm` | smithing 40: 8 copper ingot, 2 polishing sand, 2 orichalcum ore, 1 ember of the cherubim |
| 328 | recipe | `linen_wrist_wraps` | tailoring 1: 4 linen bolt, 2 waxed thread |
| 329 | recipe | `gardeners_vambraces` | tailoring 35: 8 linen bolt, 2 waxed thread, 2 luminous quartz, 1 ember of the cherubim |
| 330 | recipe | `linen_travel_cloak` | tailoring 5: 4 linen bolt, 2 waxed thread |
| 331 | recipe | `gardeners_mantle` | tailoring 40: 8 linen bolt, 2 waxed thread, 2 orichalcum ore, 1 ember of the cherubim |
| 332 | recipe | `agate_pendant` | jewelry 1: 2 river agate, 1 copper ingot |
| 333 | recipe | `gardeners_amulet` | jewelry 35: 4 river agate, 1 copper ingot, 2 luminous quartz, 1 ember of the cherubim |
| 334 | recipe | `agate_ring` | jewelry 5: 2 river agate, 1 copper ingot |
| 335 | recipe | `gardeners_seal` | jewelry 40: 4 river agate, 1 copper ingot, 2 orichalcum ore, 1 ember of the cherubim |
| 336 | recipe | `stitched_garden_gloves` | leatherworking 10: 4 garden leather, 2 waxed thread |
| 337 | recipe | `gardeners_gauntlets` | leatherworking 45: 8 garden leather, 2 waxed thread, 2 luminous quartz, 1 ember of the cherubim |
| 338 | recipe | `stitched_garden_boots` | leatherworking 15: 4 garden leather, 2 waxed thread |
| 339 | recipe | `gardeners_treads` | leatherworking 50: 8 garden leather, 2 waxed thread, 2 orichalcum ore, 1 ember of the cherubim |
| 340 | recipe | `iron_ingot` | smithing 60: 2 summit iron ore |
| 341 | recipe | `frostbound_leather` | leatherworking 60: 2 shaggy hide, 1 rock salt |
| 342 | recipe | `nettlecloth_bolt` | tailoring 60: 2 mountain nettle |
| 343 | recipe | `lesser_healing_draught` | alchemy 60: 2 frostmint, 1 glass vial |
| 344 | recipe | `lesser_spirit_draught` | alchemy 70: 2 cedar moss, 1 glass vial |
| 345 | recipe | `lesser_elixir_of_might` | alchemy 80: 2 giants thistle, 1 frostmint, 1 glass vial |
| 346 | recipe | `lesser_elixir_of_stone` | alchemy 85: 1 giants thistle, 2 cedar moss, 1 glass vial |
| 347 | recipe | `lesser_elixir_of_swiftness` | alchemy 95: 1 cedar moss, 2 giants thistle, 1 glass vial |
| 348 | recipe | `lesser_warding_oil` | alchemy 105: 2 frostmint, 2 cedar moss, 1 blind char, 1 glass vial |
| 349 | recipe | `smoked_trout` | cooking 60: 1 snowmelt trout |
| 350 | recipe | `char_chowder` | cooking 75: 1 blind char, 1 frostmint, 1 rock salt |
| 351 | recipe | `venison_skewers` | cooking 85: 2 mountain venison, 1 rock salt |
| 352 | recipe | `barley_cakes` | cooking 95: 1 mountain venison, 1 cedar moss, 2 rock salt |
| 353 | recipe | `summit_iron_sword` | smithing 60: 5 iron ingot, 2 polishing sand |
| 354 | recipe | `oathbound_longblade` | smithing 95: 10 iron ingot, 2 polishing sand, 2 watcher steel scraps, 1 oath stone shard |
| 355 | recipe | `frosted_cedar_staff` | carving 60: 5 wood, 1 iron ingot |
| 356 | recipe | `oathbound_warstaff` | carving 95: 10 wood, 1 iron ingot, 2 celestial copper, 1 oath stone shard |
| 357 | recipe | `frosthide_brigandine` | leatherworking 60: 6 frostbound leather, 2 waxed thread |
| 358 | recipe | `oathbound_hauberk` | leatherworking 95: 12 frostbound leather, 2 waxed thread, 2 watcher steel scraps, 1 oath stone shard |
| 359 | recipe | `frosthide_leggings` | leatherworking 65: 5 frostbound leather, 2 waxed thread |
| 360 | recipe | `oathbound_legplates` | leatherworking 100: 10 frostbound leather, 2 waxed thread, 2 celestial copper, 1 oath stone shard |
| 361 | recipe | `ridged_iron_helm` | smithing 65: 4 iron ingot, 2 polishing sand |
| 362 | recipe | `oathbound_greathelm` | smithing 100: 8 iron ingot, 2 polishing sand, 2 watcher steel scraps, 1 oath stone shard |
| 363 | recipe | `nettlecloth_cuffs` | tailoring 60: 4 nettlecloth bolt, 2 waxed thread |
| 364 | recipe | `oathbound_bracers` | tailoring 95: 8 nettlecloth bolt, 2 waxed thread, 2 celestial copper, 1 oath stone shard |
| 365 | recipe | `nettlecloth_shawl` | tailoring 65: 4 nettlecloth bolt, 2 waxed thread |
| 366 | recipe | `oathbound_cape` | tailoring 100: 8 nettlecloth bolt, 2 waxed thread, 2 watcher steel scraps, 1 oath stone shard |
| 367 | recipe | `garnet_choker` | jewelry 60: 2 ice garnet, 1 iron ingot |
| 368 | recipe | `oathbound_torc` | jewelry 95: 4 ice garnet, 1 iron ingot, 2 celestial copper, 1 oath stone shard |
| 369 | recipe | `garnet_band` | jewelry 65: 2 ice garnet, 1 iron ingot |
| 370 | recipe | `oathbound_signet` | jewelry 100: 4 ice garnet, 1 iron ingot, 2 watcher steel scraps, 1 oath stone shard |
| 371 | recipe | `frosthide_mitts` | leatherworking 70: 4 frostbound leather, 2 waxed thread |
| 372 | recipe | `oathbound_grips` | leatherworking 105: 8 frostbound leather, 2 waxed thread, 2 celestial copper, 1 oath stone shard |
| 373 | recipe | `frosthide_boots` | leatherworking 75: 4 frostbound leather, 2 waxed thread |
| 374 | recipe | `oathbound_sabatons` | leatherworking 110: 8 frostbound leather, 2 waxed thread, 2 watcher steel scraps, 1 oath stone shard |
| 375 | recipe | `red_iron_ingot` | smithing 120: 2 red waste ore |
| 376 | recipe | `wasteland_leather` | leatherworking 120: 2 cracked hide, 1 rock salt |
| 377 | recipe | `duskcotton_bolt` | tailoring 120: 2 desert cotton |
| 378 | recipe | `strong_healing_draught` | alchemy 120: 2 blood aloe, 1 glass vial |
| 379 | recipe | `strong_spirit_draught` | alchemy 130: 2 bitter wormwood, 1 glass vial |
| 380 | recipe | `strong_elixir_of_might` | alchemy 140: 2 camel thorn, 1 blood aloe, 1 glass vial |
| 381 | recipe | `strong_elixir_of_stone` | alchemy 145: 1 camel thorn, 2 bitter wormwood, 1 glass vial |
| 382 | recipe | `strong_elixir_of_swiftness` | alchemy 155: 1 bitter wormwood, 2 camel thorn, 1 glass vial |
| 383 | recipe | `strong_warding_oil` | alchemy 165: 2 blood aloe, 2 bitter wormwood, 1 wadi eel, 1 glass vial |
| 384 | recipe | `blackened_catfish` | cooking 120: 1 mudskin catfish |
| 385 | recipe | `eel_hotpot` | cooking 135: 1 wadi eel, 1 blood aloe, 1 rock salt |
| 386 | recipe | `braised_brisket` | cooking 145: 2 tough brisket, 1 rock salt |
| 387 | recipe | `date_loaf` | cooking 155: 1 tough brisket, 1 bitter wormwood, 2 rock salt |
| 388 | recipe | `red_iron_scimitar` | smithing 120: 5 red iron ingot, 2 polishing sand |
| 389 | recipe | `giantbane_cleaver` | smithing 155: 10 red iron ingot, 2 polishing sand, 2 blood iron, 1 titans marrow |
| 390 | recipe | `ironwood_stave` | carving 120: 5 wood, 1 red iron ingot |
| 391 | recipe | `giantbane_totem` | carving 155: 10 wood, 1 red iron ingot, 2 nephilim bone fragments, 1 titans marrow |
| 392 | recipe | `wasteland_cuirass` | leatherworking 120: 6 wasteland leather, 2 waxed thread |
| 393 | recipe | `giantbane_cuirass` | leatherworking 155: 12 wasteland leather, 2 waxed thread, 2 blood iron, 1 titans marrow |
| 394 | recipe | `wasteland_leggings` | leatherworking 125: 5 wasteland leather, 2 waxed thread |
| 395 | recipe | `giantbane_greaves` | leatherworking 160: 10 wasteland leather, 2 waxed thread, 2 nephilim bone fragments, 1 titans marrow |
| 396 | recipe | `red_iron_visor` | smithing 125: 4 red iron ingot, 2 polishing sand |
| 397 | recipe | `giantbane_warhelm` | smithing 160: 8 red iron ingot, 2 polishing sand, 2 blood iron, 1 titans marrow |
| 398 | recipe | `duskcotton_bindings` | tailoring 120: 4 duskcotton bolt, 2 waxed thread |
| 399 | recipe | `giantbane_armguards` | tailoring 155: 8 duskcotton bolt, 2 waxed thread, 2 nephilim bone fragments, 1 titans marrow |
| 400 | recipe | `duskcotton_burnoose` | tailoring 125: 4 duskcotton bolt, 2 waxed thread |
| 401 | recipe | `giantbane_warcloak` | tailoring 160: 8 duskcotton bolt, 2 waxed thread, 2 blood iron, 1 titans marrow |
| 402 | recipe | `jasper_beads` | jewelry 120: 2 sun jasper, 1 red iron ingot |
| 403 | recipe | `giantbane_gorget` | jewelry 155: 4 sun jasper, 1 red iron ingot, 2 nephilim bone fragments, 1 titans marrow |
| 404 | recipe | `jasper_ring` | jewelry 125: 2 sun jasper, 1 red iron ingot |
| 405 | recipe | `giantbane_loop` | jewelry 160: 4 sun jasper, 1 red iron ingot, 2 blood iron, 1 titans marrow |
| 406 | recipe | `wasteland_gloves` | leatherworking 130: 4 wasteland leather, 2 waxed thread |
| 407 | recipe | `giantbane_fists` | leatherworking 165: 8 wasteland leather, 2 waxed thread, 2 nephilim bone fragments, 1 titans marrow |
| 408 | recipe | `wasteland_boots` | leatherworking 135: 4 wasteland leather, 2 waxed thread |
| 409 | recipe | `giantbane_stompers` | leatherworking 170: 8 wasteland leather, 2 waxed thread, 2 blood iron, 1 titans marrow |
| 410 | recipe | `city_steel_ingot` | smithing 180: 2 foundry slag ore |
| 411 | recipe | `furnace_leather` | leatherworking 180: 2 sooted hide, 1 rock salt |
| 412 | recipe | `ashsilk_bolt` | tailoring 180: 2 ashworm silk |
| 413 | recipe | `greater_healing_draught` | alchemy 180: 2 smelters sage, 1 glass vial |
| 414 | recipe | `greater_spirit_draught` | alchemy 190: 2 gutter poppy, 1 glass vial |
| 415 | recipe | `greater_elixir_of_might` | alchemy 200: 2 brass fern, 1 smelters sage, 1 glass vial |
| 416 | recipe | `greater_elixir_of_stone` | alchemy 205: 1 brass fern, 2 gutter poppy, 1 glass vial |
| 417 | recipe | `greater_elixir_of_swiftness` | alchemy 215: 1 gutter poppy, 2 brass fern, 1 glass vial |
| 418 | recipe | `greater_warding_oil` | alchemy 225: 2 smelters sage, 2 gutter poppy, 1 brassgill, 1 glass vial |
| 419 | recipe | `canal_fry` | cooking 180: 1 canal perch |
| 420 | recipe | `brassgill_soup` | cooking 195: 1 brassgill, 1 smelters sage, 1 rock salt |
| 421 | recipe | `peppered_shank` | cooking 205: 2 smoked shank, 1 rock salt |
| 422 | recipe | `city_rye` | cooking 215: 1 smoked shank, 1 gutter poppy, 2 rock salt |
| 423 | recipe | `city_steel_gladius` | smithing 180: 5 city steel ingot, 2 polishing sand |
| 424 | recipe | `artificers_edge` | smithing 215: 10 city steel ingot, 2 polishing sand, 2 celestial copper, 1 everburning coal |
| 425 | recipe | `brass_shod_staff` | carving 180: 5 wood, 1 city steel ingot |
| 426 | recipe | `artificers_conductor` | carving 215: 10 wood, 1 city steel ingot, 2 mithril like edenium, 1 everburning coal |
| 427 | recipe | `furnace_leather_coat` | leatherworking 180: 6 furnace leather, 2 waxed thread |
| 428 | recipe | `artificers_warcoat` | leatherworking 215: 12 furnace leather, 2 waxed thread, 2 celestial copper, 1 everburning coal |
| 429 | recipe | `furnace_leather_kilt` | leatherworking 185: 5 furnace leather, 2 waxed thread |
| 430 | recipe | `artificers_legguards` | leatherworking 220: 10 furnace leather, 2 waxed thread, 2 mithril like edenium, 1 everburning coal |
| 431 | recipe | `riveted_steel_mask` | smithing 185: 4 city steel ingot, 2 polishing sand |
| 432 | recipe | `artificers_visor` | smithing 220: 8 city steel ingot, 2 polishing sand, 2 celestial copper, 1 everburning coal |
| 433 | recipe | `ashsilk_sleeves` | tailoring 180: 4 ashsilk bolt, 2 waxed thread |
| 434 | recipe | `artificers_manacles` | tailoring 215: 8 ashsilk bolt, 2 waxed thread, 2 mithril like edenium, 1 everburning coal |
| 435 | recipe | `ashsilk_cape` | tailoring 185: 4 ashsilk bolt, 2 waxed thread |
| 436 | recipe | `artificers_drape` | tailoring 220: 8 ashsilk bolt, 2 waxed thread, 2 celestial copper, 1 everburning coal |
| 437 | recipe | `opal_locket` | jewelry 180: 2 smoke opal, 1 city steel ingot |
| 438 | recipe | `artificers_lens` | jewelry 215: 4 smoke opal, 1 city steel ingot, 2 mithril like edenium, 1 everburning coal |
| 439 | recipe | `opal_ring` | jewelry 185: 2 smoke opal, 1 city steel ingot |
| 440 | recipe | `artificers_loupe` | jewelry 220: 4 smoke opal, 1 city steel ingot, 2 celestial copper, 1 everburning coal |
| 441 | recipe | `furnace_leather_gloves` | leatherworking 190: 4 furnace leather, 2 waxed thread |
| 442 | recipe | `artificers_gauntlets` | leatherworking 225: 8 furnace leather, 2 waxed thread, 2 mithril like edenium, 1 everburning coal |
| 443 | recipe | `furnace_leather_boots` | leatherworking 195: 4 furnace leather, 2 waxed thread |
| 444 | recipe | `artificers_greatboots` | leatherworking 230: 8 furnace leather, 2 waxed thread, 2 celestial copper, 1 everburning coal |
| 445 | recipe | `deep_silver_ingot` | smithing 240: 2 deep silver ore |
| 446 | recipe | `pitch_cured_leather` | leatherworking 240: 2 drowned hide, 1 rock salt |
| 447 | recipe | `stormweave_bolt` | tailoring 240: 2 tide hemp |
| 448 | recipe | `grand_healing_draught` | alchemy 240: 2 drowned lily, 1 glass vial |
| 449 | recipe | `grand_spirit_draught` | alchemy 250: 2 stormwort, 1 glass vial |
| 450 | recipe | `grand_elixir_of_might` | alchemy 260: 2 black kelp, 1 drowned lily, 1 glass vial |
| 451 | recipe | `grand_elixir_of_stone` | alchemy 265: 1 black kelp, 2 stormwort, 1 glass vial |
| 452 | recipe | `grand_elixir_of_swiftness` | alchemy 275: 1 stormwort, 2 black kelp, 1 glass vial |
| 453 | recipe | `grand_warding_oil` | alchemy 285: 2 drowned lily, 2 stormwort, 1 deluge sturgeon, 1 glass vial |
| 454 | recipe | `candied_eel` | cooking 240: 1 lantern eel |
| 455 | recipe | `sturgeon_stew` | cooking 255: 1 deluge sturgeon, 1 drowned lily, 1 rock salt |
| 456 | recipe | `sailors_roast` | cooking 265: 2 salted flank, 1 rock salt |
| 457 | recipe | `ships_biscuit` | cooking 275: 1 salted flank, 1 stormwort, 2 rock salt |
| 458 | recipe | `deep_silver_saber` | smithing 240: 5 deep silver ingot, 2 polishing sand |
| 459 | recipe | `arkwrights_adze` | smithing 275: 10 deep silver ingot, 2 polishing sand, 2 mithril like edenium, 1 heart of the fountains |
| 460 | recipe | `driftwood_staff` | carving 240: 5 wood, 1 deep silver ingot |
| 461 | recipe | `arkwrights_mast` | carving 275: 10 wood, 1 deep silver ingot, 2 abyssal coal, 1 heart of the fountains |
| 462 | recipe | `pitch_cured_brigandine` | leatherworking 240: 6 pitch cured leather, 2 waxed thread |
| 463 | recipe | `arkwrights_plate` | leatherworking 275: 12 pitch cured leather, 2 waxed thread, 2 mithril like edenium, 1 heart of the fountains |
| 464 | recipe | `pitch_cured_waders` | leatherworking 245: 5 pitch cured leather, 2 waxed thread |
| 465 | recipe | `arkwrights_legplates` | leatherworking 280: 10 pitch cured leather, 2 waxed thread, 2 abyssal coal, 1 heart of the fountains |
| 466 | recipe | `deep_silver_helm` | smithing 245: 4 deep silver ingot, 2 polishing sand |
| 467 | recipe | `arkwrights_crown` | smithing 280: 8 deep silver ingot, 2 polishing sand, 2 mithril like edenium, 1 heart of the fountains |
| 468 | recipe | `stormweave_wraps` | tailoring 240: 4 stormweave bolt, 2 waxed thread |
| 469 | recipe | `arkwrights_bracers` | tailoring 275: 8 stormweave bolt, 2 waxed thread, 2 abyssal coal, 1 heart of the fountains |
| 470 | recipe | `stormweave_cloak` | tailoring 245: 4 stormweave bolt, 2 waxed thread |
| 471 | recipe | `arkwrights_greatcloak` | tailoring 280: 8 stormweave bolt, 2 waxed thread, 2 mithril like edenium, 1 heart of the fountains |
| 472 | recipe | `pearl_strand` | jewelry 240: 2 abyss pearl, 1 deep silver ingot |
| 473 | recipe | `arkwrights_compass` | jewelry 275: 4 abyss pearl, 1 deep silver ingot, 2 abyssal coal, 1 heart of the fountains |
| 474 | recipe | `pearl_ring` | jewelry 245: 2 abyss pearl, 1 deep silver ingot |
| 475 | recipe | `arkwrights_covenant_ring` | jewelry 280: 4 abyss pearl, 1 deep silver ingot, 2 mithril like edenium, 1 heart of the fountains |
| 476 | recipe | `pitch_cured_gloves` | leatherworking 250: 4 pitch cured leather, 2 waxed thread |
| 477 | recipe | `arkwrights_grips` | leatherworking 285: 8 pitch cured leather, 2 waxed thread, 2 abyssal coal, 1 heart of the fountains |
| 478 | recipe | `pitch_cured_boots` | leatherworking 255: 4 pitch cured leather, 2 waxed thread |
| 479 | recipe | `arkwrights_seaboots` | leatherworking 290: 8 pitch cured leather, 2 waxed thread, 2 mithril like edenium, 1 heart of the fountains |
| 480 | rare beast | `venomous_razor_boar` | Old Thornhide, level 3, carries thornhide tusk ring |
| 481 | rare beast | `serpent_hunter` | Pale Nahash, level 4, carries shed skin of nahash |
| 482 | rare beast | `abyssal_megatherium` | Rootmother Ashvat, level 5, carries rootmothers heartwood |
| 483 | rare beast | `giant_smilodon_stalker` | Ganzir the Gate-Gnawer, level 6, carries gatebreaker fang |
| 484 | rare beast | `corrupted_dire_wolf_brute` | Two-Shadow, level 8, carries twin shadow boots |
| 485 | rare beast | `venomous_abyssal_crocodile_grazer` | Sister Mudback, level 9, carries mudback waders |
| 486 | rare beast | `mutated_elasmotherium_goliath` | Hollow Antler, level 10, carries crown of hollow antler |
| 487 | rare beast | `shadow_cursed_cave_bear_stalker` | The Orchard Glutton, level 11, carries gluttons paw mitts |
| 488 | rare beast | `corrupted_dire_wolf_calf` | Whitemaw, level 15, carries whitemaw pelt |
| 489 | rare beast | `enraged_mammoth_scavenger` | Icecrown Tarshish, level 16, carries icecrown helm |
| 490 | rare beast | `ash_covered_giant_tortoise_brute` | The Bell-Voiced Crag, level 17, carries bell of the crag |
| 491 | rare beast | `gilded_giant_eagle_hunter` | Kesil Star-Eater, level 18, carries star eaters talon |
| 492 | rare beast | `iron_scaled_cave_bear_cub` | Grandmother Rime, level 20, carries rimeclaw gloves |
| 493 | rare beast | `dire_pterosaur_watcher_pet` | Tatter-Wing, level 21, carries tatterwing leggings |
| 494 | rare beast | `starving_cave_lion_grazer` | Azal's Forgotten Hound, level 22, carries hound collar of azal |
| 495 | rare beast | `shadow_cursed_deep_crawler_behemoth_rider_mount` | Glacier Worm Lahmu, level 23, carries lahmus spine |
| 496 | rare beast | `slag_salamander_behemoth_rider_mount` | Bonebreaker Gath, level 27, carries gaths knucklebones |
| 497 | rare beast | `serpent_matriarch` | Dune-Mother Tiamet, level 28, carries dune mothers coil |
| 498 | rare beast | `starving_smilodon_scavenger` | Red Marrow, level 29, carries red marrow glaive |
| 499 | rare beast | `venomous_giant_eagle_cub` | Mahawai's Lost Mount, level 30, carries saddlecloth of mahawai |
| 500 | rare beast | `mastodon_cub` | The Trampler of Seven Camps, level 32, carries seven camps greaves |
| 501 | rare beast | `iron_scaled_abyssal_crocodile_alpha` | Saltjaw, level 33, carries saltjaw hauberk |
| 502 | rare beast | `star_touched_elasmotherium_scavenger` | Burning Ibex, level 34, carries burning ibex crown |
| 503 | rare beast | `primordial_cave_bear_alpha` | Pit Champion Arba, level 35, carries pit champions wraps |
| 504 | rare beast | `aurochs_goliath` | The Clockless Ox, level 39, carries clockless heart |
| 505 | rare beast | `mutated_abyssal_crocodile_grazer` | Sewer Queen Naamath, level 40, carries sewer queens slippers |
| 506 | rare beast | `mutated_dire_wolf_grazer` | Cinder Jackal, level 41, carries cinder jackal muzzle |
| 507 | rare beast | `dire_slag_salamander_matriarch` | Ninth Furnace, level 42, carries ninth furnace brand |
| 508 | rare beast | `dire_deep_crawler_behemoth_rider_mount` | Brass-Eyed Lurker, level 44, carries brass eye monocle |
| 509 | rare beast | `giant_tortoise_calf` | The Tollkeeper, level 45, carries tollkeepers shell |
| 510 | rare beast | `enraged_smilodon_alpha` | Lamech's Blind Hunter, level 46, carries blind hunters bracers |
| 511 | rare beast | `primordial_chimera_scavenger` | Soot Widow, level 47, carries soot widows distaff |
| 512 | rare beast | `gilded_aurochs_brute` | Drowned Bull of Heaven, level 51, carries bull of heaven horn |
| 513 | rare beast | `dire_leviathan_stalker` | Mother of Undertow, level 52, carries undertow mantle |
| 514 | rare beast | `rabid_pterosaur_stalker` | Last of the Ravens, level 53, carries last ravens claw |
| 515 | rare beast | `gilded_behemoth_matriarch` | The Hundred-Day Hunger, level 54, carries hundred day girdle |
| 516 | rare beast | `abyssal_crocodile_calf` | Pitch-Black Pike, level 56, carries pike scale corselet |
| 517 | rare beast | `serpent_watcher_pet` | Rahab the Lesser, level 57, carries rahabs eyelid |
| 518 | rare beast | `bioluminescent_elasmotherium_cub` | Stormhorn, level 58, carries stormhorn helm |
| 519 | rare beast | `deep_crawler_matriarch` | The Ark-Gnawer, level 59, carries ark gnawers teeth |
| 520 | deed | `level_5` | First Steps East: Reach level 5. |
| 521 | deed | `level_10` | No Longer a Stranger: Reach level 10. |
| 522 | deed | `level_20` | Hardened by the Road: Reach level 20. (title: the Wayfarer) |
| 523 | deed | `level_30` | Known at Every Fire: Reach level 30. |
| 524 | deed | `level_40` | Older Than the Cities: Reach level 40. (title: the Venerable) |
| 525 | deed | `level_50` | A Name the Giants Know: Reach level 50. |
| 526 | deed | `level_60` | Full of Years: Reach level 60. (title: the Patriarch's Heir) |
| 527 | deed | `quests_1` | An Errand Done: Finish 1 quests. |
| 528 | deed | `quests_25` | Dependable: Finish 25 quests. |
| 529 | deed | `quests_100` | Everyone's Friend: Finish 100 quests. (title: the Helpful) |
| 530 | deed | `quests_250` | Keeper of Promises: Finish 250 quests. |
| 531 | deed | `quests_500` | The Board Is Bare: Finish 500 quests. (title: Oathkeeper) |
| 532 | deed | `quests_1000` | Nothing Left Undone: Finish 1000 quests. (title: the Tireless) |
| 533 | deed | `places_5` | Curious: Discover 5 places. |
| 534 | deed | `places_25` | Off the Path: Discover 25 places. |
| 535 | deed | `places_75` | Mapmaker's Apprentice: Discover 75 places. (title: the Pathfinder) |
| 536 | deed | `places_150` | Few Stones Unturned: Discover 150 places. |
| 537 | deed | `places_200` | The Whole Earth Before the Rain: Discover 200 places. (title: Who Walked With the World) |
| 538 | deed | `mounts_1` | Better Than Walking: Own 1 mounts. |
| 539 | deed | `mounts_3` | A Small Stable: Own 3 mounts. |
| 540 | deed | `mounts_8` | Master of the Paddock: Own 8 mounts. (title: Beast-Friend) |
| 541 | deed | `deaths_1` | Dust to Dust: Fall in battle 1 times. |
| 542 | deed | `deaths_25` | On First-Name Terms With the Shrine: Fall in battle 25 times. |
| 543 | deed | `kills_10` | First Blood: Slay 10 foes. |
| 544 | deed | `kills_100` | Trouble Finds You: Slay 100 foes. |
| 545 | deed | `kills_1000` | Scourge of the Wilds: Slay 1000 foes. (title: the Slayer) |
| 546 | deed | `kills_5000` | A River of Trophies: Slay 5000 foes. |
| 547 | deed | `kills_20000` | The Earth Was Filled With Violence: Slay 20000 foes. (title: the Relentless) |
| 548 | deed | `act_kills_eden` | Clearing the Garden Road: Slay 250 foes in the lands of Eden. |
| 549 | deed | `act_kills_hermon` | The Mountain Remembers: Slay 250 foes in Mount Hermon. |
| 550 | deed | `act_kills_nephilim` | Shorter Than They Look: Slay 250 foes in the Nephilim wastes. (title: Giantsbane) |
| 551 | deed | `act_kills_enoch` | Riot in the First City: Slay 250 foes in the City of Enoch. |
| 552 | deed | `act_kills_flood` | Against the Tide: Slay 250 foes in the drowning world. |
| 553 | deed | `bosses_1` | Bigger Than You: Bring down 1 alphas or cave Dwellers. |
| 554 | deed | `bosses_10` | Dweller-Hunter: Bring down 10 alphas or cave Dwellers. |
| 555 | deed | `bosses_50` | Terror of the Deep Places: Bring down 50 alphas or cave Dwellers. (title: the Undaunted) |
| 556 | deed | `omens_1` | Portent Answered: Help bring down 1 Omens. |
| 557 | deed | `omens_10` | Reader of Omens: Help bring down 10 Omens. (title: Omen-Breaker) |
| 558 | deed | `omens_50` | The Sky Holds No Fear: Help bring down 50 Omens. |
| 559 | deed | `honor_1` | Mark of the Rival: Defeat 1 rival players. |
| 560 | deed | `honor_25` | Blood Feud: Defeat 25 rival players. |
| 561 | deed | `honor_100` | Sevenfold: Defeat 100 rival players. (title: the Avenger) |
| 562 | deed | `rares_eden` | Beasts of the East Gate: Bring down all eight named beasts of the lands of Eden. |
| 563 | deed | `rares_hermon` | Shadows on the Snow: Bring down all eight named beasts of Mount Hermon. |
| 564 | deed | `rares_nephilim` | Bones Beneath the Dust: Bring down all eight named beasts of the Nephilim wastes. |
| 565 | deed | `rares_enoch` | Vermin of the First City: Bring down all eight named beasts of the City of Enoch. |
| 566 | deed | `rares_flood` | What the Water Hid: Bring down all eight named beasts of the drowning world. |
| 567 | deed | `rares_all_1` | It Had a Name: Bring down 1 different named beasts. |
| 568 | deed | `rares_all_20` | Trophy Wall: Bring down 20 different named beasts. (title: the Huntmaster) |
| 569 | deed | `rares_all_40` | The Last of Their Kind: Bring down 40 different named beasts. (title: Nimrod's Rival) |
| 570 | deed | `smithing_75` | Apprentice Smith: Become an apprentice: 75 smithing. |
| 571 | deed | `smithing_150` | Journeyman Smith: Become a journeyman: 150 smithing. |
| 572 | deed | `smithing_225` | Expert Smith: Become an expert: 225 smithing. |
| 573 | deed | `smithing_300` | Master Smith: Become a master: 300 smithing. (title: Heir of Tubal-Cain) |
| 574 | deed | `carving_75` | Apprentice Carver: Become an apprentice: 75 carving. |
| 575 | deed | `carving_150` | Journeyman Carver: Become a journeyman: 150 carving. |
| 576 | deed | `carving_225` | Expert Carver: Become an expert: 225 carving. |
| 577 | deed | `carving_300` | Master Carver: Become a master: 300 carving. (title: the Staffwright) |
| 578 | deed | `leatherworking_75` | Apprentice Leatherworker: Become an apprentice: 75 leatherworking. |
| 579 | deed | `leatherworking_150` | Journeyman Leatherworker: Become a journeyman: 150 leatherworking. |
| 580 | deed | `leatherworking_225` | Expert Leatherworker: Become an expert: 225 leatherworking. |
| 581 | deed | `leatherworking_300` | Master Leatherworker: Become a master: 300 leatherworking. (title: the Tanner) |
| 582 | deed | `tailoring_75` | Apprentice Tailor: Become an apprentice: 75 tailoring. |
| 583 | deed | `tailoring_150` | Journeyman Tailor: Become a journeyman: 150 tailoring. |
| 584 | deed | `tailoring_225` | Expert Tailor: Become an expert: 225 tailoring. |
| 585 | deed | `tailoring_300` | Master Tailor: Become a master: 300 tailoring. (title: Heir of Naamah) |
| 586 | deed | `jewelry_75` | Apprentice Jeweller: Become an apprentice: 75 jewelry. |
| 587 | deed | `jewelry_150` | Journeyman Jeweller: Become a journeyman: 150 jewelry. |
| 588 | deed | `jewelry_225` | Expert Jeweller: Become an expert: 225 jewelry. |
| 589 | deed | `jewelry_300` | Master Jeweller: Become a master: 300 jewelry. (title: the Gemcutter) |
| 590 | deed | `alchemy_75` | Apprentice Alchemist: Become an apprentice: 75 alchemy. |
| 591 | deed | `alchemy_150` | Journeyman Alchemist: Become a journeyman: 150 alchemy. |
| 592 | deed | `alchemy_225` | Expert Alchemist: Become an expert: 225 alchemy. |
| 593 | deed | `alchemy_300` | Master Alchemist: Become a master: 300 alchemy. (title: the Apothecary) |
| 594 | deed | `cooking_75` | Apprentice Cook: Become an apprentice: 75 cooking. |
| 595 | deed | `cooking_150` | Journeyman Cook: Become a journeyman: 150 cooking. |
| 596 | deed | `cooking_225` | Expert Cook: Become an expert: 225 cooking. |
| 597 | deed | `cooking_300` | Master Cook: Become a master: 300 cooking. (title: the Hearthkeeper) |
| 598 | deed | `mining_75` | Apprentice Miner: Become an apprentice: 75 mining. |
| 599 | deed | `mining_150` | Journeyman Miner: Become a journeyman: 150 mining. |
| 600 | deed | `mining_225` | Expert Miner: Become an expert: 225 mining. |
| 601 | deed | `mining_300` | Master Miner: Become a master: 300 mining. (title: the Delver) |
| 602 | deed | `woodcutting_75` | Apprentice Woodcutter: Become an apprentice: 75 woodcutting. |
| 603 | deed | `woodcutting_150` | Journeyman Woodcutter: Become a journeyman: 150 woodcutting. |
| 604 | deed | `woodcutting_225` | Expert Woodcutter: Become an expert: 225 woodcutting. |
| 605 | deed | `woodcutting_300` | Master Woodcutter: Become a master: 300 woodcutting. (title: the Feller) |
| 606 | deed | `herbalism_75` | Apprentice Herbalist: Become an apprentice: 75 herbalism. |
| 607 | deed | `herbalism_150` | Journeyman Herbalist: Become a journeyman: 150 herbalism. |
| 608 | deed | `herbalism_225` | Expert Herbalist: Become an expert: 225 herbalism. |
| 609 | deed | `herbalism_300` | Master Herbalist: Become a master: 300 herbalism. (title: the Green-Fingered) |
| 610 | deed | `fishing_75` | Apprentice Fisher: Become an apprentice: 75 fishing. |
| 611 | deed | `fishing_150` | Journeyman Fisher: Become a journeyman: 150 fishing. |
| 612 | deed | `fishing_225` | Expert Fisher: Become an expert: 225 fishing. |
| 613 | deed | `fishing_300` | Master Fisher: Become a master: 300 fishing. (title: the Patient) |
| 614 | deed | `skinning_75` | Apprentice Skinner: Become an apprentice: 75 skinning. |
| 615 | deed | `skinning_150` | Journeyman Skinner: Become a journeyman: 150 skinning. |
| 616 | deed | `skinning_225` | Expert Skinner: Become an expert: 225 skinning. |
| 617 | deed | `skinning_300` | Master Skinner: Become a master: 300 skinning. (title: the Trapper) |
| 618 | deed | `trades_3` | Three Good Trades: Raise three crafting or gathering skills to 150. |
| 619 | deed | `trades_12` | Jack of Every Trade: Raise all twelve skills to 150. (title: the Many-Handed) |
| 620 | deed | `crafted_1` | Made by Hand: Make 1 things. |
| 621 | deed | `crafted_100` | Busy Hands: Make 100 things. |
| 622 | deed | `crafted_1000` | A Workshop on Two Legs: Make 1000 things. |
| 623 | deed | `suit_eden` | Gardener's Regalia: Wear six pieces of the Gardener's Regalia. |
| 624 | deed | `suit_hermon` | Oathbound Regalia: Wear six pieces of the Oathbound Regalia. |
| 625 | deed | `suit_nephilim` | Giantbane Regalia: Wear six pieces of the Giantbane Regalia. |
| 626 | deed | `suit_enoch` | Artificer's Regalia: Wear six pieces of the Artificer's Regalia. |
| 627 | deed | `suit_flood` | Arkwright's Regalia: Wear six pieces of the Arkwright's Regalia. |
| 628 | deed | `harvests_10` | Something for the Pot: Work 10 veins, trees, plants or pools. |
| 629 | deed | `harvests_100` | Full Baskets: Work 100 veins, trees, plants or pools. |
| 630 | deed | `harvests_1000` | The Land Provides: Work 1000 veins, trees, plants or pools. |
| 631 | deed | `harvests_5000` | Gleaner of the Whole Earth: Work 5000 veins, trees, plants or pools. |
| 632 | deed | `standing_3000` | A Friend of the Line: Earn 3000 standing with a lineage. |
| 633 | deed | `standing_9000` | Honoured Kin: Earn 9000 standing with a lineage. |
| 634 | deed | `standing_21000` | Voice of the Lineage: Earn 21000 standing with a lineage. (title: the Revered) |
| 635 | deed | `shared_10` | Better Together: Share 10 kills with a party. |
| 636 | deed | `shared_250` | Sworn Company: Share 250 kills with a party. (title: the Steadfast) |
| 637 | deed | `shared_2500` | One Heart, Many Hands: Share 2500 kills with a party. |
| 638 | deed | `hall_cloister` | The Fountain Runs Right: Bring down all three bosses of The Serpent's Cloister. (title: Serpent-Bane) |
| 639 | deed | `hall_cloister_10` | Groundskeeper: Clear The Serpent's Cloister ten times. |
| 640 | deed | `hall_vaults` | A Promise Broken: Bring down all three bosses of The Oath Vaults. (title: the Unsworn) |
| 641 | deed | `hall_vaults_10` | Two Hundred and One: Clear The Oath Vaults ten times. |
| 642 | deed | `hall_barrow` | Dug Deep Enough: Bring down all three bosses of Barrow of the First Giants. (title: the Barrow-Wight) |
| 643 | deed | `hall_barrow_10` | Regular Mourner: Clear Barrow of the First Giants ten times. |
| 644 | deed | `hall_underforge` | The Last Shift: Bring down all three bosses of The Underforge. (title: Forgebreaker) |
| 645 | deed | `hall_underforge_10` | Union Business: Clear The Underforge ten times. |
| 646 | deed | `hall_archive` | Overdue: Bring down all three bosses of The Drowned Archive. (title: the Well-Read) |
| 647 | deed | `hall_archive_10` | Library Card: Clear The Drowned Archive ten times. |
| 648 | deed | `hall_bosses_1` | Mind the Circle: Bring down 1 dungeon bosses. |
| 649 | deed | `hall_bosses_15` | Every Last Door: Bring down 15 dungeon bosses. |
| 650 | deed | `hall_bosses_60` | Hall After Hall: Bring down 60 dungeon bosses. |
| 651 | deed | `hall_bosses_200` | They Know Your Step: Bring down 200 dungeon bosses. (title: Hallwalker) |
| 652 | deed | `hall_unbroken_1` | Nobody Left Behind: Clear 1 dungeons without anyone falling. |
| 653 | deed | `hall_unbroken_10` | Not a Scratch That Mattered: Clear 10 dungeons without anyone falling. (title: the Unbroken) |
| 654 | deed | `consumed_1` | Good Medicine: Eat or drink 1 crafted meals and draughts. |
| 655 | deed | `consumed_100` | The Table Is Set: Eat or drink 100 crafted meals and draughts. |
| 656 | dungeon | `cloister` | The Serpent's Cloister, levels 10-14 |
| 657 | boss | `hall_shemvet` | Shemvet, Keeper of the Skins in The Serpent's Cloister, 2 special moves |
| 658 | boss | `hall_choir` | The Coiled Choir in The Serpent's Cloister, 2 special moves |
| 659 | boss | `hall_nachal` | Nachal-Ur, the First Whisper in The Serpent's Cloister, 4 special moves |
| 660 | dungeon | `vaults` | The Oath Vaults, levels 22-26 |
| 661 | boss | `hall_baraq` | Baraq the Chainwarden in The Oath Vaults, 2 special moves |
| 662 | boss | `hall_vaultstone` | The Vault That Walks in The Oath Vaults, 2 special moves |
| 663 | boss | `hall_shadow` | The Shadow of Shemyaza in The Oath Vaults, 4 special moves |
| 664 | dungeon | `barrow` | Barrow of the First Giants, levels 34-38 |
| 665 | boss | `hall_gibbor` | Gibbor the Unburied in Barrow of the First Giants, 2 special moves |
| 666 | boss | `hall_matron` | The Marrow Matron in Barrow of the First Giants, 3 special moves |
| 667 | boss | `hall_ognasur` | Og-Nasur, First of the Slain in Barrow of the First Giants, 4 special moves |
| 668 | dungeon | `underforge` | The Underforge, levels 46-50 |
| 669 | boss | `hall_irad` | Overseer Irad in The Underforge, 2 special moves |
| 670 | boss | `hall_bellows` | The Bellows-Beast in The Underforge, 3 special moves |
| 671 | boss | `hall_masterwork` | Tubal's Masterwork in The Underforge, 5 special moves |
| 672 | dungeon | `archive` | The Drowned Archive, levels 58-60 |
| 673 | boss | `hall_methuel` | Archivist Methuel in The Drowned Archive, 3 special moves |
| 674 | boss | `hall_inktide` | The Ink-Black Tide in The Drowned Archive, 2 special moves |
| 675 | boss | `hall_rahav` | Rahav, Who Swallowed the Library in The Drowned Archive, 5 special moves |
| 676 | quest | `eden_voices_below_the_garden` | The shepherds west of the river hear singing at night where there is no camp and no fold. Go down into the Serpent's Cloister, find the Coiled Choir, and let the hills be quiet again. |
| 677 | quest | `eden_the_first_whisper` | The Choir only repeated what it was taught. Something older sits past the sealed walk and it still asks the first question ever asked wrongly. Give Nachal-Ur an answer it will remember. |
| 678 | quest | `hermon_what_was_sworn_on` | An oath needs something to rest on, and two hundred of them rested on one stone. It has learned to walk. Go into the Oath Vaults and break the Vault That Walks before it finds its way to the road. |
| 679 | quest | `hermon_the_shadow_he_left` | Shemyaza is bound where no lamp reaches, but his shadow stayed behind to keep the others to their word. End it, and there will be nobody left to hold them to the oath. |
| 680 | quest | `nephilim_the_kitchen_in_the_barrow` | Smoke comes up through the Barrow of the First Giants, and it smells of supper. My brother's camp stopped answering three nights ago. Find who is cooking down there and put out the fire. |
| 681 | quest | `nephilim_the_first_of_the_slain` | The giants bury their dead facing down so they will not climb out. They buried Og-Nasur facing down, and he dug the whole hall trying to come up. Meet him before he finds the sky. |
| 682 | quest | `enoch_the_breath_under_the_city` | The foundries burn all night and nobody carries wood to them. Under the city something is breathing for them. Go down into the Underforge and still the Bellows-Beast. |
| 683 | quest | `enoch_the_smiths_last_order` | Tubal's best work never left the shop. It was made to win any fight it was put in, and it has started choosing the fights itself. Unmake the Masterwork while it is still under the floor. |
| 684 | quest | `flood_the_ink_is_rising` | In the Drowned Archive the names of the living are running off the page, and the ink has gone looking for them. Drive back the Ink-Black Tide. I would like to keep my name a while longer. |
| 685 | quest | `flood_who_swallowed_the_library` | Rahav came for the fish and stayed for the books. Every song that will not be sung after the rain is in its belly. Open it, and bring back whatever still has a tune. |
| 686 | suit | `gardener` | Gardener's Regalia: bonuses for two, four and six pieces |
| 687 | suit | `oathbound` | Oathbound Regalia: bonuses for two, four and six pieces |
| 688 | suit | `giantbane` | Giantbane Regalia: bonuses for two, four and six pieces |
| 689 | suit | `artificer` | Artificer's Regalia: bonuses for two, four and six pieces |
| 690 | suit | `arkwright` | Arkwright's Regalia: bonuses for two, four and six pieces |
| 691 | item picture | `apple.png` | assets/sprites/items/apple.png |
| 692 | item picture | `axe_1.png` | assets/sprites/items/axe_1.png |
| 693 | item picture | `axe_2.png` | assets/sprites/items/axe_2.png |
| 694 | item picture | `axe_3.png` | assets/sprites/items/axe_3.png |
| 695 | item picture | `back_1.png` | assets/sprites/items/back_1.png |
| 696 | item picture | `back_2.png` | assets/sprites/items/back_2.png |
| 697 | item picture | `back_3.png` | assets/sprites/items/back_3.png |
| 698 | item picture | `blade_1.png` | assets/sprites/items/blade_1.png |
| 699 | item picture | `blade_2.png` | assets/sprites/items/blade_2.png |
| 700 | item picture | `blade_3.png` | assets/sprites/items/blade_3.png |
| 701 | item picture | `bone.png` | assets/sprites/items/bone.png |
| 702 | item picture | `chest_1.png` | assets/sprites/items/chest_1.png |
| 703 | item picture | `chest_2.png` | assets/sprites/items/chest_2.png |
| 704 | item picture | `chest_3.png` | assets/sprites/items/chest_3.png |
| 705 | item picture | `cloth.png` | assets/sprites/items/cloth.png |
| 706 | item picture | `core.png` | assets/sprites/items/core.png |
| 707 | item picture | `dagger_1.png` | assets/sprites/items/dagger_1.png |
| 708 | item picture | `dagger_2.png` | assets/sprites/items/dagger_2.png |
| 709 | item picture | `dagger_3.png` | assets/sprites/items/dagger_3.png |
| 710 | item picture | `dish_bread.png` | assets/sprites/items/dish_bread.png |
| 711 | item picture | `dish_fish.png` | assets/sprites/items/dish_fish.png |
| 712 | item picture | `dish_roast.png` | assets/sprites/items/dish_roast.png |
| 713 | item picture | `dish_soup.png` | assets/sprites/items/dish_soup.png |
| 714 | item picture | `dust.png` | assets/sprites/items/dust.png |
| 715 | item picture | `elixir_guard.png` | assets/sprites/items/elixir_guard.png |
| 716 | item picture | `elixir_haste.png` | assets/sprites/items/elixir_haste.png |
| 717 | item picture | `elixir_might.png` | assets/sprites/items/elixir_might.png |
| 718 | item picture | `elixir_shield.png` | assets/sprites/items/elixir_shield.png |
| 719 | item picture | `essence.png` | assets/sprites/items/essence.png |
| 720 | item picture | `fang.png` | assets/sprites/items/fang.png |
| 721 | item picture | `feet_1.png` | assets/sprites/items/feet_1.png |
| 722 | item picture | `feet_2.png` | assets/sprites/items/feet_2.png |
| 723 | item picture | `feet_3.png` | assets/sprites/items/feet_3.png |
| 724 | item picture | `fibre.png` | assets/sprites/items/fibre.png |
| 725 | item picture | `finger_1.png` | assets/sprites/items/finger_1.png |
| 726 | item picture | `finger_2.png` | assets/sprites/items/finger_2.png |
| 727 | item picture | `finger_3.png` | assets/sprites/items/finger_3.png |
| 728 | item picture | `fish1.png` | assets/sprites/items/fish1.png |
| 729 | item picture | `fish2.png` | assets/sprites/items/fish2.png |
| 730 | item picture | `fruit.png` | assets/sprites/items/fruit.png |
| 731 | item picture | `gem.png` | assets/sprites/items/gem.png |
| 732 | item picture | `glaive_1.png` | assets/sprites/items/glaive_1.png |
| 733 | item picture | `glaive_2.png` | assets/sprites/items/glaive_2.png |
| 734 | item picture | `glaive_3.png` | assets/sprites/items/glaive_3.png |
| 735 | item picture | `gland.png` | assets/sprites/items/gland.png |
| 736 | item picture | `hands_1.png` | assets/sprites/items/hands_1.png |
| 737 | item picture | `hands_2.png` | assets/sprites/items/hands_2.png |
| 738 | item picture | `hands_3.png` | assets/sprites/items/hands_3.png |
| 739 | item picture | `head_1.png` | assets/sprites/items/head_1.png |
| 740 | item picture | `head_2.png` | assets/sprites/items/head_2.png |
| 741 | item picture | `head_3.png` | assets/sprites/items/head_3.png |
| 742 | item picture | `hearthstone.png` | assets/sprites/items/hearthstone.png |
| 743 | item picture | `herb1.png` | assets/sprites/items/herb1.png |
| 744 | item picture | `herb2.png` | assets/sprites/items/herb2.png |
| 745 | item picture | `herb3.png` | assets/sprites/items/herb3.png |
| 746 | item picture | `hide.png` | assets/sprites/items/hide.png |
| 747 | item picture | `horn.png` | assets/sprites/items/horn.png |
| 748 | item picture | `ingot.png` | assets/sprites/items/ingot.png |
| 749 | item picture | `lasso.png` | assets/sprites/items/lasso.png |
| 750 | item picture | `leather.png` | assets/sprites/items/leather.png |
| 751 | item picture | `legs_1.png` | assets/sprites/items/legs_1.png |
| 752 | item picture | `legs_2.png` | assets/sprites/items/legs_2.png |
| 753 | item picture | `legs_3.png` | assets/sprites/items/legs_3.png |
| 754 | item picture | `meat.png` | assets/sprites/items/meat.png |
| 755 | item picture | `neck_1.png` | assets/sprites/items/neck_1.png |
| 756 | item picture | `neck_2.png` | assets/sprites/items/neck_2.png |
| 757 | item picture | `neck_3.png` | assets/sprites/items/neck_3.png |
| 758 | item picture | `ore.png` | assets/sprites/items/ore.png |
| 759 | item picture | `pelt.png` | assets/sprites/items/pelt.png |
| 760 | item picture | `potion_heal.png` | assets/sprites/items/potion_heal.png |
| 761 | item picture | `potion_mana.png` | assets/sprites/items/potion_mana.png |
| 762 | item picture | `pouch.png` | assets/sprites/items/pouch.png |
| 763 | item picture | `saddle.png` | assets/sprites/items/saddle.png |
| 764 | item picture | `salt.png` | assets/sprites/items/salt.png |
| 765 | item picture | `sand.png` | assets/sprites/items/sand.png |
| 766 | item picture | `scales.png` | assets/sprites/items/scales.png |
| 767 | item picture | `scroll.png` | assets/sprites/items/scroll.png |
| 768 | item picture | `sickle_1.png` | assets/sprites/items/sickle_1.png |
| 769 | item picture | `sickle_2.png` | assets/sprites/items/sickle_2.png |
| 770 | item picture | `sickle_3.png` | assets/sprites/items/sickle_3.png |
| 771 | item picture | `slime.png` | assets/sprites/items/slime.png |
| 772 | item picture | `staff_1.png` | assets/sprites/items/staff_1.png |
| 773 | item picture | `staff_2.png` | assets/sprites/items/staff_2.png |
| 774 | item picture | `staff_3.png` | assets/sprites/items/staff_3.png |
| 775 | item picture | `thread.png` | assets/sprites/items/thread.png |
| 776 | item picture | `token.png` | assets/sprites/items/token.png |
| 777 | item picture | `trophy.png` | assets/sprites/items/trophy.png |
| 778 | item picture | `tusk.png` | assets/sprites/items/tusk.png |
| 779 | item picture | `vial.png` | assets/sprites/items/vial.png |
| 780 | item picture | `wrist_1.png` | assets/sprites/items/wrist_1.png |
| 781 | item picture | `wrist_2.png` | assets/sprites/items/wrist_2.png |
| 782 | item picture | `wrist_3.png` | assets/sprites/items/wrist_3.png |
| 783 | music | `battle.ogg` | assets/audio/music/battle.ogg |
| 784 | music | `dungeon.ogg` | assets/audio/music/dungeon.ogg |
| 785 | music | `eden.ogg` | assets/audio/music/eden.ogg |
| 786 | music | `enoch.ogg` | assets/audio/music/enoch.ogg |
| 787 | music | `flood.ogg` | assets/audio/music/flood.ogg |
| 788 | music | `hermon.ogg` | assets/audio/music/hermon.ogg |
| 789 | music | `nephilim.ogg` | assets/audio/music/nephilim.ogg |
| 790 | music | `title.ogg` | assets/audio/music/title.ogg |
| 791 | music | `town.ogg` | assets/audio/music/town.ogg |
