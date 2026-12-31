# Improvements ledger

Copyright (c) 2026 Daniel Bates / Bates LLC. All rights reserved.
https://batesai.org · help@batesai.org

The brief asked for "the next 1000 improvements". This is the count, with a
state for each one. It has two halves:

| Half | Where | Rows | State |
|---|---|---|---|
| Content: items, recipes, rares, deeds, dungeons, bosses, quests, pictures, music | [IMPROVEMENTS_CONTENT.md](IMPROVEMENTS_CONTENT.md), written from the game's own data | 791 | all done |
| Features and fixes | this file | 259 | 217 done, 16 partly, 26 planned |

So 1008 are done, 16 are partly done and 26 are planned. Most of the
thousand are pieces of content; the features and fixes are the ones that change
how the game plays. "Done" means the code is in the game and a test, a scripted
run or a picture showed it working in the build container. It does not mean a
person has played it; what only a person or a real Mac can judge is listed in
`V0_13_NOTES.md`.

## Playing together

| # | Improvement | State | Note |
|---|---|---|---|
| 792 | A two-sided trade window: items and gold on both sides, nothing moves until both agree | Done |  |
| 793 | Any change to an offer takes back both agreements | Done |  |
| 794 | A trade ends when someone walks off, logs out or falls | Done |  |
| 795 | Full bags can still trade like for like | Done |  |
| 796 | Trade partners must stand near each other, checked by the server | Done |  |
| 797 | Eight target marks (star, skull and others) drawn as shapes over heads | Done |  |
| 798 | Marks show to the party or raid and nobody else | Done |  |
| 799 | One key puts the next free mark on a target and takes it off again | Done |  |
| 800 | Marks can be set by name or number with /mark | Done |  |
| 801 | Ready checks for parties and raids with a countdown | Done |  |
| 802 | Someone who disconnects during a ready check is reported as gone, not ready | Done |  |
| 803 | Need, greed or pass rolls when a party finds gear | Done |  |
| 804 | A roll window with a countdown per item | Done |  |
| 805 | Unanswered rolls count as a pass and the piece is still given to someone | Done |  |
| 806 | Player cards: click a player to see level, calling, gear, guild and deeds | Done |  |
| 807 | Trade, invite, whisper, follow and more from the player card | Done |  |
| 808 | /inspect NAME opens the same card | Done |  |
| 809 | /follow NAME walks after someone and gives up when they are out of sight | Done |  |
| 810 | /assist NAME turns you to what a group mate is fighting | Done |  |
| 811 | /dice throws a number everyone nearby sees | Done |  |
| 812 | Target-of-target line: who your target is fighting | Done |  |
| 813 | Priests can raise a fallen party member with Intercession | Done |  |
| 814 | Player reports with /report, kept once each and shown to the owner by `--reports` | Done |  |
| 815 | Parcels window: mail items or gold to people you know or can see | Done |  |
| 816 | Hand an item straight to someone standing next to you | Done |  |
| 817 | A line at login says how many parcels wait at the inn | Done |  |
| 818 | Bell and badge when mail is waiting | Partly | the login line exists; there is no badge on the main screen |
| 819 | Group finder window | Planned | the LFG channel exists; a listing window does not |
| 820 | Guild bank | Planned |  |
| 821 | Guild calendar and events | Planned |  |
| 822 | Raid frames for 40 | Partly | party frames draw; the raid list is text in the social window |
| 823 | Voice chat | Planned |  |
| 824 | Mentor system for new players | Planned |  |
| 825 | Shared party quest credit window | Partly | kills credit the whole party; there is no share-quest button |
| 826 | Duels are counted in: 3, 2, 1, fight | Done |  |
| 827 | Nobody can strike before the count is over | Done |  |
| 828 | Walking away ends a duel | Done |  |
| 829 | A third person cannot cut into a running duel | Done |  |
| 830 | You cannot challenge yourself | Done |  |
| 831 | A countdown banner for duels | Partly | the count shows as chat notices, not as a banner |

## Rest, travel and second thoughts

| # | Improvement | State | Note |
|---|---|---|---|
| 832 | Sitting mends three times as fast and ends with a step or a blow | Done |  |
| 833 | Regeneration follows the size of the bar, so high levels do not wait for minutes | Done |  |
| 834 | Regeneration of mana and stamina while resting | Done |  |
| 835 | Buy back anything sold since you logged in, at the price you got | Done |  |
| 836 | Unlearn all talents at an inn and spend the points again | Done |  |
| 837 | /sell ITEM from the chat line | Done |  |
| 838 | /played tells time played in a sentence | Done |  |
| 839 | Autorun on R | Done |  |
| 840 | Any new player sees gathering spots close to the gate and the inn | Done |  |
| 841 | Hearth, flight masters and mounts from earlier versions kept working (checked by the quest bot) | Partly | hearth and flights are covered by unit tests, not by the bot |
| 842 | Swimming and diving | Planned | water slows nothing and has no swim animation |
| 843 | Boats between lands | Planned |  |
| 844 | Player housing | Planned |  |
| 845 | Riding is a tenth faster at level 40 and a fifth faster at 60 | Done |  |

## Dungeons

| # | Improvement | State | Note |
|---|---|---|---|
| 846 | Private halls for one to five players, one copy per party | Done |  |
| 847 | Join a party mate who is already inside | Done |  |
| 848 | Come back within ten minutes and the hall is as you left it | Done |  |
| 849 | A finished hall opens fresh next time | Done |  |
| 850 | Foes grow with the number of people inside | Done |  |
| 851 | Bosses go home and heal when nobody is left to fight | Done |  |
| 852 | The fallen wake at the threshold of the hall | Done |  |
| 853 | Boss blows around the boss with a drawn warning circle | Done |  |
| 854 | Boss circles under several players at once | Done |  |
| 855 | Rain of circles across the room | Done |  |
| 856 | Burning pools that stay on the floor | Done |  |
| 857 | Shelter circles: only the bright one is safe | Done |  |
| 858 | Bosses that mend unless stunned | Done |  |
| 859 | Helpers called at set health marks | Done |  |
| 860 | A frenzy below a set health | Done |  |
| 861 | Every boss speaks a line as the fight begins | Done |  |
| 862 | Two relics per boss | Done |  |
| 863 | Gates stand shut in their doorways until the boss is down | Done |  |
| 864 | Walls draw only from the inside, so the camera sees in from anywhere | Done |  |
| 865 | Torches light the halls | Done |  |
| 866 | Flagstone floors with a colour per dungeon | Done |  |
| 867 | Floor plans on the map and the minimap | Done |  |
| 868 | A place card with the dungeon's name and levels at the door | Done |  |
| 869 | Entrance porches on dry, level ground out in the world | Done |  |
| 870 | No scenery grows on a dungeon's doorstep | Done |  |
| 871 | A dungeon theme in the score | Done |  |
| 872 | Mobs find their way round corners inside halls | Done |  |
| 873 | Foes and projectiles cannot pass hall walls | Partly | bodies cannot; spells check distance only |
| 874 | Hard mode dungeons | Planned |  |
| 875 | Raid dungeons for ten or more | Planned |  |
| 876 | Boss names stand clear of the place card | Partly | they overlap for the first seconds in two halls |

## World and sky

| # | Improvement | State | Note |
|---|---|---|---|
| 877 | A painted sky dome per land with real cloud shapes | Done |  |
| 878 | Clouds shrink toward the horizon | Done |  |
| 879 | The horizon fades into the land's fog colour with no seam | Done |  |
| 880 | Sun, moon and stars follow the time of day | Done |  |
| 881 | The moon casts the light and the shadows at night, so night is dark but readable | Done |  |
| 882 | A smoother curve of daylight from dawn to dusk | Done |  |
| 883 | A 48-minute day | Done |  |
| 884 | Shingled roofs on village houses | Done |  |
| 885 | Village squares are open ground of packed earth, free of tall grass | Done |  |
| 886 | Tall grass keeps off roads | Done |  |
| 887 | Leaves of every tree and hedge moved from turquoise to natural greens | Done |  |
| 888 | Scenery materials no longer shine like metal | Done |  |
| 889 | Trees no longer stand on lake beds | Done |  |
| 890 | Butterflies and birds redrawn | Done |  |
| 891 | Ore seams drawn in code, one metal per land | Done |  |
| 892 | Herbs, fibre plants and fishing springs drawn in code | Done |  |
| 893 | Name labels over gathering spots | Done |  |
| 894 | Story foes have bodies that match their names | Done |  |
| 895 | Quest objects are shown as what they are: wagons, altars and so on | Done |  |
| 896 | Wisps and elementals built in code | Done |  |
| 897 | Humanoid and herd figures have proper colours again instead of plain white | Done |  |
| 898 | Scenery swaps no longer crash the client when a thing is replaced early | Done |  |
| 899 | Weather by land: every land has its own mix of skies | Done |  |
| 900 | Everyone in a land sees the same weather at the same time, with nothing sent over the wire | Done |  |
| 901 | Rain | Done |  |
| 902 | Snow on the Hermon heights | Done |  |
| 903 | Falling ash in the Nephilim lands | Done |  |
| 904 | Blown dust in the city of Enoch | Partly | the haze and colour show; the grains are hard to see |
| 905 | Morning mist | Done |  |
| 906 | It always rains in the Flood | Done |  |
| 907 | Weather fades in and out rather than switching | Done |  |
| 908 | Weather dims the sun and greys the sky | Done |  |
| 909 | Clouds hide the sun, moon and stars in bad weather | Done |  |
| 910 | Haze thickens with the weather | Done |  |
| 911 | No falling weather on the plain detail setting, for slow machines | Done |  |
| 912 | A developer line to try any weather | Done |  |
| 913 | Rain that stops at a roof | Planned | drops fall through roofs |
| 914 | The view on arrival at every inn is kept clear of houses | Done |  |
| 915 | The Enoch inn is dressed with old-world things, no hydrant or street lamp | Done |  |
| 916 | Omens: a great beast rises in one of the lands about every eight minutes | Done |  |
| 917 | Each Omen is announced to everyone with its bearing | Done |  |
| 918 | Omens grow with the crowd that fights them | Done |  |
| 919 | Everyone who takes part in an Omen is rewarded | Done |  |
| 920 | An Omen leaves after fifteen minutes if nobody comes | Done |  |
| 921 | Named rares patrol set grounds and come back under the same name | Done |  |
| 922 | Rares carry a relic of their own | Done |  |
| 923 | Seasons and holidays | Planned |  |
| 924 | Pavilion roofs with shingles | Planned | plain colour today |
| 925 | Camera never ends up inside a tree or rock | Partly | buildings are handled; single trees and rocks are not |
| 926 | Interiors you can walk into | Partly | temples and gatehouses are open; houses are shut |

## Crafts and gathering

| # | Improvement | State | Note |
|---|---|---|---|
| 927 | Seven crafts: smithing, carving, leatherworking, tailoring, jewelry, alchemy and cooking | Done |  |
| 928 | Five gathering skills: mining, woodcutting, herbalism, fishing and skinning | Done |  |
| 929 | Skills rise with use, and a recipe's colour says what it still teaches | Done |  |
| 930 | A crafting window with a tab per craft and Make buttons | Done |  |
| 931 | Makings show what you hold against what is asked | Done |  |
| 932 | No recipe earns gold by being made and sold (tested) | Done |  |
| 933 | No skill can get stuck without a next recipe (tested) | Done |  |
| 934 | Full bags never swallow a craft | Done |  |
| 935 | Hides, cloth, meat and essences drop from ordinary foes | Done |  |
| 936 | Draughts share a cooldown | Done |  |
| 937 | Meals are eaten out of combat and mend over time | Done |  |
| 938 | Elixirs raise your numbers for a while | Done |  |
| 939 | Suit bonuses for two, four and six pieces | Done |  |
| 940 | Suit bonuses come off cleanly when a piece is changed | Done |  |
| 941 | Masterwork pieces | Done |  |
| 942 | Tooltips explain what crafted goods do | Done |  |
| 943 | Finding better nodes with a higher skill | Partly | skill changes the yield, not the place |
| 944 | Enchanting of gear | Planned |  |
| 945 | Work orders between players | Planned |  |

## Deeds

| # | Improvement | State | Note |
|---|---|---|---|
| 946 | A deeds window with seven pages | Done |  |
| 947 | Progress bars toward every deed | Done |  |
| 948 | Points for deeds | Done |  |
| 949 | Titles earned by deeds, shown after the name | Done |  |
| 950 | Choose which title to wear | Done |  |
| 951 | A banner when a deed is done | Done |  |
| 952 | Deeds, tallies and titles survive logout | Done |  |
| 953 | Deed totals on the player card | Done |  |
| 954 | Account-wide deeds | Planned |  |

## Windows and lettering

| # | Improvement | State | Note |
|---|---|---|---|
| 955 | A legible humanist face for all text in place of a terminal font | Done |  |
| 956 | Headings use a bold cut | Done |  |
| 957 | Text sizes scaled once, so small print is readable | Done |  |
| 958 | Bank window: vault beside bags, gold in and out, stable for mounts | Done |  |
| 959 | Pictures for every item in bags, bank, vendor, mail, trade and rolls | Done |  |
| 960 | Material pictures tinted by the land they come from | Done |  |
| 961 | Rarity shown by the frame of a picture | Done |  |
| 962 | News banner for things everyone should hear | Done |  |
| 963 | Lines of news queue, so two at once are both read | Done |  |
| 964 | Bags sort by kind | Done |  |
| 965 | Trade window lays out a grid of your bags to click from | Done |  |
| 966 | Vendor window lists what you sold lately | Done |  |
| 967 | Click to choose a calling at the start, no typing | Done |  |
| 968 | Ready and roll windows always stay on top | Done |  |
| 969 | Spellbook lines no longer run over their row | Done |  |
| 970 | Health bars over foes | Done |  |
| 971 | Nameplates for players, foes and keepers of shops in their own colours | Done |  |
| 972 | Options window | Done |  |
| 973 | Three levels of picture detail | Done |  |
| 974 | Interface size from 70 to 160 percent | Done |  |
| 975 | Camera speed | Done |  |
| 976 | Camera up and down can be flipped | Done |  |
| 977 | Names over heads can be hidden | Done |  |
| 978 | Damage numbers can be hidden | Done |  |
| 979 | Frame counter | Done |  |
| 980 | Any action can move to another key | Done |  |
| 981 | Taking a key that is in use swaps the two actions | Done |  |
| 982 | Labels follow the keys you chose | Done |  |
| 983 | Options kept between sessions in the app and the browser | Done |  |
| 984 | Controller support | Planned |  |
| 985 | Buttons all checked by a real mouse | Partly | keys are driven by scripts; many buttons were pressed only through the same code path |
| 986 | Colour-blind palettes | Planned |  |
| 987 | Languages besides English | Planned |  |

## Movement and feel

| # | Improvement | State | Note |
|---|---|---|---|
| 988 | Your own steps start in the frame you press the key | Done |  |
| 989 | The server's answer is laid against the path you walked, so there is no rubber-banding on a slow link | Done |  |
| 990 | Walls stop you at once on your own screen | Done |  |
| 991 | A snare or a mount changes your pace after the server says so, without a jump | Done |  |
| 992 | A teleport is a cut, not a slide | Done |  |
| 993 | Other people walk at an even speed between updates | Done |  |
| 994 | Turning follows walls every frame | Done |  |
| 995 | Emotes play on the body: cheer, wave, sit and more | Done |  |
| 996 | The fallen lie where they fell until they wake | Done |  |
| 997 | A quick cut, a heavy chop and a spell each have their own motion | Done |  |
| 998 | Animation clips load only when a body first needs them | Done |  |
| 999 | Jumping onto things | Partly | jumping exists; ledges are not solid |
| 1000 | Dodge and block as player actions | Planned |  |
| 1001 | Stealth | Planned |  |
| 1002 | Combat pets that fight for hunters | Planned | tamed beasts follow |

## Crowds and scale

| # | Improvement | State | Note |
|---|---|---|---|
| 1003 | Far players are walking people with their own skin, hair and outfit, no longer boxes | Done |  |
| 1004 | Six skin, six hair and four outfit families shared across the far crowd | Done |  |
| 1005 | Six head styles in the far crowd | Done |  |
| 1006 | Far figures stand on the ground and face where they walk | Done |  |
| 1007 | A far figure becomes a full one as it nears, and the other way round | Done |  |
| 1008 | Far crowd bodies share meshes, so a thousand stay cheap | Done |  |
| 1009 | Tested with 1,000 connected players around one real client | Done |  |
| 1010 | Server tick stays inside its 50 ms budget at 1,000 players (14.7 ms average here) | Done |  |
| 1011 | Old and new clients can share one server | Done |  |
| 1012 | Measured on a hosted server with 1,000 real links | Planned | needs a paid or larger machine |
| 1013 | Frame rate with this crowd on a real Mac | Partly | the box figures ran at 46-56 fps on an M1; the new figures are not measured there yet |

## Accounts and running the game

| # | Improvement | State | Note |
|---|---|---|---|
| 1014 | One-time codes carry a character between the app and the browser | Done |  |
| 1015 | Codes are read however they are typed | Done |  |
| 1016 | A code works once and for ten minutes | Done |  |
| 1017 | Sign in with Apple in the browser, checked on the server against Apple's published keys | Partly | works with test tokens; needs the owner's Services ID |
| 1018 | The Apple button hides when the server does not offer it | Done |  |
| 1019 | One Apple identity ties to one account | Done |  |
| 1020 | Play without any sign-in stays possible | Done |  |
| 1021 | Wrong codes close the connection after a few tries | Done |  |
| 1022 | Developer lines for dungeons, items, levels, time and spawning | Done |  |
| 1023 | Local test runs can press real keys and take pictures | Done |  |
| 1024 | `--reports` prints the last 200 player reports | Done |  |
| 1025 | Keepers see who is online, where, and at what level | Done |  |
| 1026 | Keepers can go to a player in any land | Done |  |
| 1027 | Keepers can bring a player to where they stand | Done |  |
| 1028 | Keepers can tell everyone something across the top of the screen | Done |  |
| 1029 | Keepers read player reports in the game | Done |  |
| 1030 | Timed mutes, with the time left shown to the muted player | Done |  |
| 1031 | Removing a player for a set time, with a reason | Done |  |
| 1032 | The reason and the time left are shown at the door | Done |  |
| 1033 | Mute, bring, go to and remove buttons on player cards for keepers | Done |  |
| 1034 | Keeper lines from anyone else are refused by the server | Done |  |
| 1035 | Shutting out a person rather than a character | Partly | a new account still gets in; there is no address or device check |
| 1036 | Database audit covers the new fields | Done |  |
| 1037 | E-mail or passkey sign-in | Planned |  |

## Sound

| # | Improvement | State | Note |
|---|---|---|---|
| 1038 | An original score made by the project's own code | Done |  |
| 1039 | A theme for each land | Done |  |
| 1040 | A battle piece that waits until a fight is real | Done |  |
| 1041 | A tune for inns and capitals | Done |  |
| 1042 | Themes rest so wind and birds are heard | Done |  |
| 1043 | Crossing a border back and forth does not restart the music | Done |  |
| 1044 | Separate levels for music and effects | Done |  |
| 1045 | Music loads only when it is first needed | Done |  |
| 1046 | Voices for the main story | Planned |  |
| 1047 | Footsteps on grass, earth, stone, water and snow | Done |  |
| 1048 | Footsteps keep pace with your stride, and with the hooves when you ride | Done |  |
| 1049 | Rain and wind you can hear, louder as the weather worsens | Done |  |
| 1050 | Footsteps of other players | Planned | only your own are heard |
