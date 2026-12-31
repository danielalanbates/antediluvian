# Antediluvia Quest Database

This folder contains the complete quest designs for all five Acts of Antediluvia. These quests translate the deep mythological lore of the antediluvian period (the Book of Enoch, Genesis, the Book of Giants) into actionable MMO gameplay loops.

## Quest Structure

The game features two tiers of quests in each zone:
*   **Main Storyline Quests:** These advance the narrative of the zone. In the server, they represent the critical path (e.g., the primary kill/gather objectives).
*   **Side Quests:** Optional objectives that explore the wider lore (e.g., the corrupted teachings of the Watchers, the fallout of the Nephilim expansion).

## Index by Act

1.  [Act I: Eden](act1_eden.md) - The remnant of paradise, early strife, and the edge of the flaming sword.
2.  [Act II: Hermon](act2_hermon.md) - The high-altitude descent point of the 200 Watchers and the origins of forbidden sorcery.
3.  [Act III: Nephilim](act3_nephilim.md) - The red wasteland ravaged by the insatiable, violent giant offspring.
4.  [Act IV: Enoch](act4_enoch.md) - The massive, smog-choked first city built by Cain, fueled by Watcher metallurgy and dominated by warlords.
5.  [Act V: Flood](act5_flood.md) - The apocalyptic final days, hunting leviathans, capping geysers, and defending the Ark.

## In the game (beta 0.8)

* Authored quests: the `QUESTS` table in `crates/sim/src/quests.rs` (the six doc quests per act, five side quests per act, the Gate of Eden prologue, the mount questline, the Forbidden Arts pillar and two lineage variants: 72) plus 30 story quests and 10 dungeon quests in `assets/data/quests.json` - 112 authored quests in all.
* Generated notice-board quests: 950 (`crates/sim/src/questgen.rs`; 4 per POI, 5 per cave).
* Each act's main story is one 9-quest chain whose finale opens the next act: see [story_main_chains.md](story_main_chains.md).
* Quest givers are the Elder, Wanderer and Seer at every inn (doc givers such as Elder Adamah or Enoch the Prophet are played by them), the Sentinel at the Gate of Eden and Jabal in Enoch.
