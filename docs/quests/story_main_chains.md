# Main story chains (beta 0.8 content batch)

Each act's story is now one chain of nine quests: the three original opening quests (`crates/sim/src/quests.rs`), then six story quests loaded from `assets/data/quests.json`. The last quest of the chain is the act's **finale**: turning it in puts the next act's inn on the flight map (`travel::grant_act_unlocks`), and the next act's opening quest requires it. Notice boards still open after the third quest (`questgen::board_gate`), so the boards and the story run side by side through the band.

Rules the data file keeps (checked by `quests::tests::story_chains_are_whole_and_completable`):

* every data quest is a main quest with a prerequisite, so `talk()` never offers it out of order (and `talk()` offers a giver's story quest before its side quests);
* `min_level` climbs inside the act's band, and the finale sits in the band's last few levels;
* kill and collect targets are tags the act really spawns; collect items are quest-only (no price, not wearable); explore places are POIs of the same act named in the offer text;
* XP is about 45% of a level at the quest's `min_level` (x1.5 for the finale); gold is 5 + 2 x level.

Givers are the three NPCs every inn spawns (Elder, Wanderer, Seer). Turn-in notices name the next giver and inn (`quests::quest_next_hint`).

## Act I - Eden (levels 1-12)

Opening chain: serpents_in_the_garden -> altar_of_the_firstborn -> the_flaming_sword (levels 1/2/3). Boards open after `the_flaming_sword`.

| # | Quest | Giver | Lvl | Objective | XP | Gold |
|---|---|---|---|---|---|---|
| 4 | The Sons of Nod | Wanderer | 4 | Slay 10 cainite | 250 | 13 |
| 5 | The Voice of the Blood | Seer | 5 | Walk to The Corrupted Lone Baobab | 270 | 15 |
| 6 | Calling Upon the Name | Elder | 6 | Slay 8 azazel_cultist | 300 | 17 |
| 7 | The Boast of Lamech | Wanderer | 7 | Slay 8 sethite_zealot | 320 | 19 |
| 8 | Ashes of the Cherubim | Elder | 8 | Collect 6 cherub_ash from elemental | 360 | 21 |
| 9 | Watchers at the Gate (finale) | Seer | 10 | Slay 5 watcher | 640 | 35 |

## Act II - Hermon (levels 13-24)

Opening chain: watchers_on_the_mount -> oath_of_imprecation -> stargazers_fall (11/13/14). Boards open after `stargazers_fall`.

| # | Quest | Giver | Lvl | Objective | XP | Gold |
|---|---|---|---|---|---|---|
| 4 | The Teachers of Secrets | Wanderer | 15 | Collect 6 forbidden_tablet from cultist | 650 | 35 |
| 5 | The Cry of the Earth | Elder | 16 | Slay 10 watcher | 700 | 37 |
| 6 | The Vigil of Enoch | Seer | 18 | Walk to The Desolate Celestial Impact Crater | 810 | 41 |
| 7 | The Petition Torn | Seer | 19 | Collect 5 petition_fragment from chasm_fiend | 880 | 43 |
| 8 | The Mourners of Abel-Main | Wanderer | 21 | Slay 10 cultist | 1000 | 47 |
| 9 | No Peace for the Two Hundred (finale) | Elder | 22 | Collect 6 oath_sigil from watcher | 1610 | 59 |

## Act III - Nephilim (levels 25-36)

Opening chain: giants_in_the_land -> blood_and_iron -> ohyahs_dream (23/25/26). Boards open after `ohyahs_dream`.

| # | Quest | Giver | Lvl | Objective | XP | Gold |
|---|---|---|---|---|---|---|
| 4 | They Devoured the Labour | Elder | 27 | Slay 10 giant | 1460 | 59 |
| 5 | The Blood of Beasts | Wanderer | 28 | Collect 6 blood_vial from blood_drinker | 1540 | 61 |
| 6 | The Flight of Mahaway | Seer | 30 | Walk to The Pristine Giant's Footprint Lake | 1720 | 65 |
| 7 | The Uprooted Garden | Seer | 31 | Collect 4 dream_fragment from giant | 1820 | 67 |
| 8 | The War-Bands of Gilgamesh | Wanderer | 32 | Slay 6 weapon_cache | 1910 | 69 |
| 9 | They Shall Destroy One Another (finale) | Elder | 33 | Slay 10 blood_drinker | 3010 | 81 |

## Act IV - Enoch (levels 37-48)

Opening chain: shades_of_enoch -> azazels_armory -> smog_of_industry (35/37/38). Boards open after `smog_of_industry`.

| # | Quest | Giver | Lvl | Objective | XP | Gold |
|---|---|---|---|---|---|---|
| 4 | The City of Cain | Elder | 39 | Slay 10 shade | 2660 | 83 |
| 5 | The Ink of Penemue | Wanderer | 40 | Collect 6 debt_tablet from citadel_guard | 2770 | 85 |
| 6 | He Was Not | Seer | 42 | Walk to The Smoldering Ziggurat Tier | 3020 | 89 |
| 7 | The Books of Methuselah | Seer | 43 | Collect 5 enochs_page from shade | 3140 | 91 |
| 8 | The Forges of Tubal-Cain | Wanderer | 44 | Slay 8 enchanter_smith | 3270 | 93 |
| 9 | A Hundred and Twenty Years (finale) | Elder | 45 | Slay 10 citadel_guard | 5100 | 105 |

## Act V - Flood (levels 49-60)

Opening chain: leviathan_hunt -> fountains_of_the_deep -> boarding_the_ark (47/49/50). Boards open after `boarding_the_ark`.

| # | Quest | Giver | Lvl | Objective | XP | Gold |
|---|---|---|---|---|---|---|
| 4 | The Earth Filled with Violence | Elder | 51 | Slay 10 nephilim_raider | 4240 | 107 |
| 5 | Pitch Within and Without | Wanderer | 52 | Collect 6 ark_pitch from drowned_beast | 4390 | 109 |
| 6 | Two of Every Sort | Seer | 54 | Walk to The Desolate Ark Construction Yard | 4700 | 113 |
| 7 | Gopher Wood | Elder | 55 | Collect 5 gopher_timber from tree | 4860 | 115 |
| 8 | The Waters Prevailed | Wanderer | 56 | Slay 12 drowned_beast | 5020 | 117 |
| 9 | The LORD Shut Him In (finale) | Elder | 57 | Slay 10 leviathan | 7780 | 129 |

## Sources

Genesis 4-7 (Cain and Nod, Enosh, Lamech's boast, Tubal-cain, the 120 years, the Ark); 1 Enoch 6-16 (the descent on Hermon in the days of Jared, the teachings of Semjaza, Penemue and Azazel, the petition and Enoch's vigil, the verdict "you shall have no peace", Gabriel sent against the giants); the Book of Giants (Ohyah and Hahyah's dreams, Mahaway's flight, Gilgamesh); 1 Enoch 82 (Methuselah and his father's books). See `docs/lore/`.
