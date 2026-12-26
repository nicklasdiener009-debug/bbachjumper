# Products, recipes and stages: fifth draft

2026-12-21. Numbers are starting values. Every step is in [STAGES-1-2.md](STAGES-1-2.md) and [STAGES-3-5.md](STAGES-3-5.md), the opening in [FIRST-HOURS.md](FIRST-HOURS.md). The data is in `data/`, and is made from the short text tables in `source/`.

## Satisfactory, counted, and our draft

| | Satisfactory 1.0 | Our draft |
|---|---|---|
| Items in machine recipes | 152 (15 liquids or gases) | 340 (21 liquids) |
| Raw resources | 13 | 29 (some grow: oak, flax, wool) |
| Normal recipes | 165, of which 24 only pack or unpack liquids and 23 are converter recipes | 322, of which 30 fill or empty barrels |
| Alternative recipes, found by exploring | 111 (its wiki says 106) | 115 |
| Kinds of production machine | 11 | 15, most with better tiers |
| Most inputs in one recipe | 4 | 5 |
| Recipes with a second output | 37 | 80 |
| Belt speeds | 6: 60 to 1,200 a minute | 6: 60, 100, 150, 300, 400 and 600 a minute |
| Splitting and joining | splitter, smart, programmable, merger, priority merger | the same five functions |
| Power sources | 5, plus an augmenter | 6: horse mill, water wheel, windmill, coal, oil and blackfire engines |
| Speed setting | 1% to 250%, costs extra power | 25% to 250%, costs extra power |
| Unlock steps | 6 at the start + 42 | 79, often two or more to choose from |
| Big deliveries | 5 | 5 |
| Longest chain, in recipes | 9 | 11 |

Sources: wiki pages [Milestones](https://satisfactory.wiki.gg/wiki/Milestones), [Project Assembly](https://satisfactory.wiki.gg/wiki/Project_Assembly), [Hard Drive](https://satisfactory.wiki.gg/wiki/Hard_Drive), [Conveyor Belts](https://satisfactory.wiki.gg/wiki/Conveyor_Belts), [Splitter](https://satisfactory.wiki.gg/wiki/Conveyor_Splitter), [Merger](https://satisfactory.wiki.gg/wiki/Conveyor_Merger), [Clock speed](https://satisfactory.wiki.gg/wiki/Clock_speed), [Electricity](https://satisfactory.wiki.gg/wiki/Electricity). Items, recipes, machines, chain length and the 42 milestones are counted from the community's copy of the version 1.0 game data ([SatisfactoryTools](https://github.com/greeny/SatisfactoryTools), `data/data1.0.json`). Later versions may differ slightly.

## Does it play like it?

`reference/choices.py` makes the goods of each stage in a quarter of its planned hours, in both games, and compares what that asks of a player.

| | Satisfactory 1.0 | We had | We have |
|---|---|---|---|
| Products that feed only one recipe | 29% | 44% | 35% |
| Products used again in a later stage | 36% | 31% | 37% |
| Products that outgrow the best belt, stages 2 / 3 / 4 / 5 | 3 / 3 / 6 / 6 | 0 / 3 / 6 / 2 | 3 / 7 / 13 / 7 |
| Engines of the best kind and tier needed, stages 2 / 3 / 4 / 5 | 6 / 5 / 2 / 2 | 6 / 20 / 21 / 56 | 6 / 20 / 21 / 16 |
| Older products of which you need twice as much, stages 2 / 3 / 4 / 5 | 86 / 62 / 62 / 27% | 71 / 71 / 29 / 10% | 71 / 71 / 32 / 9% |
| Found recipes that save a quarter of the raw material | 54% | 56% | 56% |

What changed for it:

- **Belts fill up sooner.** Slower belts of our own mean more moments when a line has to be split or upgraded.
- **Engines can be rebuilt.** Coal, oil and blackfire engines get better tiers from better materials: up to 3.4 times the force for 2.7 times the fuel. They have no key part, so a raid can never stop a whole factory.
- **More products have several uses,** and later recipes ask for older ones again: cut gears and barrel staves come back in stage 5, soot goes into enamel, ink into dials.
- **Stopped guild clocks in the home world.** 30 places to find, 6 in each region. Each has its own name, spot and price: the goods of its grade plus one local product. It then runs again, gives one of three drawings and helps everything within 350 to 700 m, with a bonus the team picks: more ore, less force, faster carts or cheaper walls. The better clocks stand further out. Every spot has ore in reach, and the five regions gain equally within 4%. Spots in `source/guild_clocks.txt`. `ff-progress` knows who mended which clock and what it helps with; machines, vehicles and walls don't use that yet.

Still weaker than there: in stage 5 you rarely need much more of an older product, because most of what it asks is new. Growing the old lines there would add hours, and the estimate is above the plan already, so this waits for playtests.

## What you see in the machines
`extra/watch.json` says for every recipe what happens between the belt going in and the belt coming out, and with which motion. A machine needs one moving tool per motion. Every stage builds on the one before: in stages 2 to 5, a third to just over half of the recipes take a product of the stage just finished.

## The first hour

`extra/first_hour.json` has the first nine steps with everything the first playable factory needs: machines, recipes, items, the resources that have to lie near the camp, the lessons, and for each task when it counts as done. `extras.py` checks that every step can really be done with what the player has by then.

## The five stages

| Stage | You learn to make | Ends with delivering |
|---|---|---|
| 1 Settlement | planks, bricks, iron, rope, cloth, frames | foundation courses, builder's hoists |
| 2 Walls and Workshops | coke, steel, bronze, barrels, leather, glass, paper, carts, gearboxes | vault ribs, roof trusses, tower cranes |
| 3 Windows and Books | oil, acid, dyes, tapestries, stained glass, silk, lanterns, printing presses, books, pumps | rose windows, libraries, fountains |
| 4 Bells and Clocks | gold leaf, brass, quicksilver, marble, bells, organs, clockwork, blackfire | printed books, church organs, tower clocks, choir screens |
| 5 The Clock of Heavens | damask steel, sky iron, lenses, astrolabes, planets, automata | four modules of the astronomical clock |

By-products you must deal with: chaff, slag, sawdust, coal tar, foul water, lime sludge, heavy oil, marble dust, glass dust, garnet grit, blackfire clinker.

## Machine tiers

Production machines and most extractors get up to four better tiers: Geared (130%), Pumped (170%), Striking (220%) and Star (300%). Each needs a key part, a "heart" that is itself a long factory product. If the key part is stolen, the machine drops one tier. A found plan still needs the heart, so expeditions help but never replace the factory. Weapons are not in this data.

Each tier is paid in the materials it shows:

| Tier | You see | It costs, besides the key part |
|---|---|---|
| Plain | rough timber and rope, or the materials of the stage it opens in | the machine itself |
| Geared | iron-bound oak and brick | steel-bound frames, iron straps, brick panels |
| Pumped | carved stone and bronze | steel-bound frames, vault ribs, bronze valves |
| Striking | gilding and stained glass | crucible steel, clock gearing, gilded and stained panels |
| Star | dark blue enamel, gold, moving planets | damask steel, jewel bearings, enamel, planet arms |

Bronze and not brass for the third tier, because brass is first made in stage 4.

## Texts

The game tells no story. Every unlock of the path has a lesson and tasks, and every stage one plain line saying what it is for; `extras.py` fails when one is missing or too long.

## Machine parts you choose (details not confirmed)

Every production machine has up to three slots, and engines and windmills have one of their own.

| Slot | When | Examples |
|---|---|---|
| Tool | From about 10 hours, on every machine | Broad Cutter: faster, more force. Fine Cutter: every 10th run is free, but slow. Catch Tray: twice the left-overs. |
| Gears | Stage 2 machines at once, older ones with their first better tier | Patient Gears: light on force, slow. Greased Drive: fast, needs grease all the time. Racing Gears: very fast, very hungry, and raiders pull the key part out faster. |
| Hub | With the second key part, around 30 hours | Locked Hub: twice as long to steal the key part. Open Hub: faster, but easy to steal from. Deep Hopper: keeps going between two carts. |
| Engine or sails | Stage 2 and 3 | Choke Plate: saves fuel, gives less. Storm Sails: great in a gale, nearly nothing in a calm. |

- 28 parts, all made by the factory. The plans for five of them also turn up on expeditions long before the milestone.
- **With tiers and the speed setting:** the three multiply. Some gears limit how far a machine can be sped up.
- **With raids:** only the key part can be stolen. The machine drops one tier, and a slot that came with that tier sleeps until a new key part is in. Chosen parts are never lost.
- **Proof:** `setups.py` compares about 900,000 setups for players who are short of space, force, ore, hands or safety. No part wins more than 75% of the time in its slot, none is without a downside, and no loop gives something for nothing. How strongly each kind of player cares is my own guess.

## Treating wounds

Eight treatments, made next to the main lines: linen bandage, splint and tourniquet (stage 1), boiled bandage and herbal salve (stage 2), strong barley wine and poppy brew (stage 3), surgeon's kit (stage 4, the end of a long chain). The combat area decides what each heals. Herbs and poppies are two new crops that grow in every region.

## Expedition rewards and small teams (not confirmed)

- **Rewards:** goods in crates are worth about a fifth of the same time in the factory. Maps and drawings, planned by the world area, bring most of the rest, so a typical team gets back about three quarters of its time, plus the fun. A skilled group can come out slightly ahead. Crates also hold treatments, machine parts, recipes and plans. Each expedition map has its own strength.
- **What a bag brings:** on a usual run with six crates in the bag at most, at least 9 of 10 bags that get out hold more than goods. The abbey is best for recipes and treatments, the salt mine for key parts and machine parts, the king's road for weapons, rare materials and plans. Before leaving, each player picks one kind that becomes half as likely again.
- **Weapons** come in five colours: worn, forged, fine, masterwork, royal. The edge of a map gives worn and forged ones; royal ones lie only in the two best kinds of place, about one in 40 to 100 deep trips. How much a colour helps in a fight belongs to the combat rules.
- **The factory stays first:** goods, key parts and machine parts never pay back more than half the time away. Crates belong to the stage of the team that opens them. `trips.py` checks all of this by calculation; nobody has played it.
- **Small teams:** one player delivers 30% of the full amount, two 55%, three 80%. They also build faster and pay less for ready-made plans. One switch turns it off.
- **Ready-made plans:** 235 small ones, each a product and the machines that make its direct parts.
- **Texts:** every item, machine, belt and lesson of all five stages has its English text in `source/texts_en.txt` and `source/texts_en_3_5.txt`. Later languages are extra files.

## Checked

- `structure/content-format/check_content.py`: 0 problems.
- `verify.py`: 0 problems. Every item can be made without found recipes, every unlock can be paid when it comes up, every by-product has a use from the stage it appears in, and no recipe needs more than 240 pieces a minute of one product.
- The test tools' content checker, for a team of 4: 0 errors, 0 warnings.
- Names shared with Satisfactory: only Charcoal, Coal, Copper Ore, Iron Ore, Iron Wire, Limestone and Water.

## Playtime: about 100 hours for a team of 4

| Stage | Planned | Estimated |
|---|---|---|
| 1 | 10 h | 11 h |
| 2 | 13 h | 15 h |
| 3 | 18 h | 20 h |
| 4 | 24 h | 26 h |
| 5 | 35 h | 36 h |
| Total | 100 h | 108 h |

The estimate comes from the content checker, and every change is checked: a stage may be at most 15% off its plan, an unlock takes at most 3.5 hours, and a great delivery at most 35% of its stage. The Expedition Gate opens after about 10 hours, the Raid Gate after 30. The same checker gives Satisfactory 101 hours for one player, where its director says [80 to 100](https://www.pcgamesn.com/satisfactory/satisfactory-game-length), so it may run about a tenth too long. A quick team gets 81 hours and a slow one 181. Teams of three, two and one need about 133, 174 and 282 hours. Only playtests can confirm this. Raids, travel and machine tiers are not counted.

`supply.py` checks the real world map: with the five sites a team may hold, every region can dig all it needs in at most a third of a stage's hours.

## Regions (a suggestion, not confirmed)

Every region has the 15 raw materials that stages 1 and 2 need, some in larger amounts. The other 14 are each found in one region only, so trade starts early in stage 3.

| Region | Rich in | Only here |
|---|---|---|
| Greatwood | oak, hides | silk, calamine, amber |
| Tar Marsh | sand, water | rock oil, rock salt |
| Iron Hills | iron, coal | brimstone, gold, sky iron |
| Stonevale | limestone, clay | wool, marble, garnet |
| Dyers' Meadow | flax, barley | madder, woad, cinnabar |

Three things keep a team from getting stuck: the Market Hall always sells every special material at four times its value, with a daily limit that grows from 3,000 to 20,000 by stage, expeditions can bring back crates of 200, and the world map has veins of each at that region's borders. All numbers are starting values. The switch `trade_needed` in `source/regions.json` turns the requirement off: then 60% lies in one region and 10% in each other one.

## Walls, raids and defence (the details are not confirmed)

- **Walls** come in four strengths: timber, mortared, iron-bound and bastion. Belts or players fill a Wall Store, the walls near it use it up, and an unfed wall crumbles. Each 4 m piece eats a few pieces a day: timber beams, then brick and iron, then brick and steel, then stone and crucible steel. The combat and raiding thread sets the final amounts.
- **Expedition Gate** at the end of stage 1, about 10 hours in. **Raid Gate** early in stage 3, about 32 hours in, right after the first machines whose key part is worth stealing.
- **Defence tools come late or are found.** Middle: tripwire with bells, goose pen, gravel path. Late: great alarm bell, mirror watchtower, portcullis, guard kennel. Very late: clockwork guard, homing stone, false key part. Except for the gravel path, an expedition can bring the plan earlier, but the factory still makes the parts.
- The World Portal at the very end stays in the list, but the Raid Gate now does most of its job. Its role is open.

## Building pieces

Floor, stairs, post, wall and door in timber from the first unlock and in stone from stage 2. They share a 4 m storey and a 50 cm grid, and every machine opening sits on that grid too, so belts line up over several floors.

## After an independent review

- Machine sizes, speeds, power and storage matched Satisfactory's almost one to one. They now have our own numbers, and so do the oil and frame chains.
- Five filler parts are gone, about 30 confusing names are clearer, and found recipes that were better in every way now cost something, usually time.
- The final deliveries ask for hundreds of masterworks instead of thousands. Each one is now a much larger job.
- One blackfire still ran four engines, and a free water wheel beat every early engine. Both are fixed.
- Every found recipe now has a price: more power, more time, a rarer input or an awkward left-over. `finds.py` compares all 115 with the normal recipe; each wins somewhere and loses somewhere.

## After writing every step of stages 3 to 5

- Printing presses now print: they stand in a Printing House. A Carving Shop cuts oak, marble, garnets and lenses, which a trip hammer did before.
- The Fountain Works asks for more than two products, and planets are assembled in a workshop instead of a blast furnace.
- Parts now unlock where they fit: sails with the Weight Tower, the Open Hub with the first alarms.
- Still weak: the last stage opens with two small steps, and three steps about planets follow each other closely.

## Easy to change

- Playtime: `source/scale.json`.
- Regions and trade: `source/regions.json`.
- Machine parts: `source/parts.txt`. Expedition rewards: `source/loot.json`. Guild clocks: `source/guild_clocks.json` and `source/guild_clocks.txt`. Small teams: `source/team_sizes.json`. English texts: `source/texts_en.txt`, `source/texts_en_3_5.txt` and `source/story_en.txt`.
- After a change, run `check_all.sh` (builds and checks everything in about 25 seconds) and `guide.py`. Never edit `data/` by hand; the tables in `source/` are the original.
