# Beta 0.8 content and progression batch

Branch `beta-0.8-content` (from beta-0.8 `a0c5f7e`). Sim and data only, plus
two small server changes; no protocol or client edits.

## What a player now sees

* **One story per act.** Each act's main story is a 9-quest chain (the three
  original opening quests + six from `assets/data/quests.json`), levels
  climbing through the band. The finale's turn-in says "The way to <land> is
  open - ask the flight master at the inn" and puts the next inn on the
  flight map. The next act's opening quest requires that finale. See
  `docs/quests/story_main_chains.md`.
* **Leaving Eden.** `ClientMsg::Travel` is dev-only on the server; everyone
  flies from a flight master. A cross-act flight is refused (free) below
  band low - 2: Hermon 11, Nephilim 23, Enoch 35, Flood 47.
* **Levels mean something.** Bestiary species are mapped from their own
  habitat ranges onto the act band (`mobs::level_in`); legacy quest mobs
  fight at the level of the land they stand in (`progression::zone_level`,
  band low at the inn and at Eden's Gate, band top at the map edge). Camps
  pick a species of their board's level. Every authored quest has a
  `min_level`; NPCs say "Come back at level N" instead of "Go with peace".
* **Gear.** Items have a level. 80 new pieces (5 acts x 8 kinds x 2 tiers,
  `assets/data/gear.json`) drop from foes (6%), always from alphas and cave
  Dwellers, and pay out from Dweller bounties, some POI bounties and the
  story.
* **Bags.** Trophies sell; full bags say what was left behind; a turn-in
  waits for room before taking anything; quest items always fit.
* **Fairness.** Single-spawn targets have a fixed named home ("Look near
  ..."), credit everyone within 300 units who holds the quest, and bosses
  respawn in 10-15 minutes. Outleveled kills and quests pay less XP (-20% a
  level past +3, floor 10%).

## Client work these changes want (not done here)

* Item tooltip (`win/bags.rs::item_tip`): show "Requires level N"
  (`ItemDef::level`) and grey or red the Equip action below it. The server
  already refuses with a notice.
* Weapon models (`equipment.rs::weapon_node`) map only bronze_sword,
  stone_axe and oak_staff; every other weapon (old quest rewards and the 10
  new blades/staffs) shows bare hands. Keyword mapping (blade, sword,
  sickle, knife, dagger, cutlass, cleaver, glaive, masterwork -> 1H_Sword /
  Knife; staff, rod -> 2H_Staff) would cover them.
* Map pins for single-spawn targets: `questgen::quest_home(act, tag)` gives
  the POI name and point; the quest log could pin it.
* The client links the sim crate, so new quests, items, prices, rarities and
  titles appear once it is rebuilt.

## Save compatibility

* Existing saves load unchanged; on spawn they gain the next inn for any act
  finale already done, and max health is raised to what level, class,
  talents and worn gear add up to (raise-only).
* Act finales moved (Eden's is now `eden_watchers_at_the_gate`, not
  `the_flaming_sword`). A save that finished only the old finale keeps its
  boards (boards stay behind the old 3-quest chain) but must finish the new
  story to open the next act. Production has five level 1-2 characters, so
  nobody is affected today.
* Board kill/collect targets near the inn and camp species changed with the
  level mapping; an active board quest keeps its id and progress counter,
  but a collect proof item id can change. No production character can hold
  a board quest yet (they all sit behind the opening chain).
