# Depth: factory, weapons, character, armour

Design, 2026-12-22. Working choices, open to change. All numbers become data in `content/`.

Two goals: teams and players don't all play the same, and the factory is at least as deep as the fighting.

## Rules for every new choice
- It gives something and takes something. Nothing is best everywhere, and `content/` checks it.
- No character levels, no experience, no extra hours. The 100-hour target stays.
- The fight promises stay: a right guard always holds, strikes are readable, no kill from one blow (at most 45 of 100 life per blow, checked).
- Plain weapons and work clothes are free. The factory makes armour, fine weapons, ammunition and what keeps them and you going (changed 2026-12-23).
- Nothing chosen = today's game. Old saves load and old replays give the same result.

## Factory (the main thing)
Two factories at the same stage should look and run differently.
- **A guild per player.** Picked at stage 2, changed only for a large delivery. It helps what that player makes by hand and the machines that player builds or tunes. A machine shows whose craft it carries and keeps it when they are away. Outside your own craft there is no bonus and no penalty, so every player can still build everything.

| Guild | Its machines and hand work |
|---|---|
| Smiths | furnaces faster |
| Weavers | looms and vats need fewer inputs |
| Millwrights | wheels and engines give more force |
| Carters | carts and belts carry more |
| Alchemists | more out of recipes that leave something over |

- **Machine slots:** tool, drive and mount (28 parts, `source/parts.txt`). Fast and hungry, slow and thrifty, more buffer, harder to steal from. In the game except the sails, which wait for wind that swings.
- **Recipes:** alternates found on expeditions (`source/alternates.txt`): short chain with more ore, or long chain with less. A team can't find them all quickly, so trade and travel matter.
- **Power:** brook wheels (free, only by water), windmills, horse mill (eats fodder), coal engine (water in, tar out). Each shapes where and how you build.
- **Moving goods:** belts, lifts, horse carts, pipes; later flow limits and pumps, so liquids need planning.
- **Already there:** speed setting, tiers with key parts, by-products.

## New machines
Each does its job in a way no machine does yet. They are other ways to make things, never a required step, so hours stay the same.

| Machine | What it does differently | Stage | Model by |
|---|---|---|---|
| Charcoal Clamp | huge slow batches, needs no force | 1 | Workshop machines |
| Ore Washer | more metal from the same ore, needs water, leaves mud | 2 | Power and liquid machines |
| Tunnel Oven | warms up: gets faster while fed, cools when starved | 2 | Workshop machines |
| Waste-Heat Forge | faster when built against a burning furnace | 2 | Workshop machines |
| Rendering Vat | turns slag, tar and dirty water into useful goods | 2 | Power and liquid machines |
| Millpond Wheel | saves water and gives a surge when the line needs it | 2 | Power and liquid machines |
| Treadwheel Crane | a player or ox drives it; moves whole loads at once | 1 | Farm and storage buildings |
| Glasshouse | grows crops anywhere if it gets water and heat | 3 | Farm and storage buildings |
| Deep Shaft | richer ore, but stops unless water is pumped out | 3 | Power and liquid machines |
| Fractionating Tower | you choose which of its products it makes more of | 3 | Late-stage machines |
| Pattern Loom | works through up to three recipes in turn | 4 | Late-stage machines |
| Clockwork Assembler | many parts at once, only as fast as the slowest one arrives | 4 | Late-stage machines |

## As deep as Satisfactory
The bar for the factory, checked against what the game has now.

**Has:** six belt speeds, lifts, splitters, mergers, sorters with filters, shafts and gearboxes, pipes and tanks, many floors, building pieces, blueprints and copy and paste, a planner, speed settings down from normal, machine tiers, horse carts.

| Gap | What it gives | Owner |
|---|---|---|
| Splitter ratios | exact shares, such as 3 to 1 | Content (factory) |
| Priority merger | one line goes first | Content (factory) |
| Speed above normal, at much more power | squeeze a machine, pay for it | Content (factory) |
| Alternate recipes, found and switchable | real choices per product | Content (factory), Raids and expeditions |
| Pumps, valves, flow limits | liquids need planning | Content (factory) |
| Power grid: switches, priority switch, storage tower | decide what stops first | Content (factory), Menus |
| Rail carts and river barges with timetables | long-distance networks | Content (factory) |
| Factory overview: every machine, rates, bottlenecks | run a big factory from one book | Menus |
| Market sink for surplus | overflow is worth something | Content |
| Paint, signs, lamps, walkways, railings | make it yours | Walking and building, Models |

Order: speed above normal, ratios and priority merger, alternate recipes, power grid, overview, rail and barges, then the rest. All of it is stage B, except what the two-player loop needs.

## Ways to play
Each is a full way to help the team; nobody is locked into one.
- **Builder:** designs lines, picks parts and recipes. Most progress comes from here.
- **Carter and trader:** routes, horses, market.
- **Explorer:** brings back recipes, parts and fittings.
- **Raider or defender:** takes and protects key parts and sacks.

## Fighting styles
Every style can win, and each has a clear answer to it.

| Style | Wins by | Beaten by | From the factory | Ships |
|---|---|---|---|---|
| Longsword (today), axe, mace, dagger | cut, thrust or blunt to fit the armour | reach, a fitting armour | repair kits, fittings | 1st |
| Fists and grappling | fast, throws, takes a weapon away up close | keeping distance | wraps, gauntlets | 1st |
| Sword and shield | wide guard, stops arrows | axe hook, grappling | shields, boards | 2nd |
| Spear, great weapons | reach or heavy stagger | getting inside, dodging | shafts, heads | 2nd |
| Bow, crossbow, thrown | from far, before the other arrives | shield, cover, rushing the slow reload | arrows, bolts, strings | 3rd |
| Alchemy and traps | holds ground: fire, smoke, snares | spotting them, going round | flasks, powders, springs | 4th |
| Sorcery | area, push, slow | hitting the caster: casts are slow, seen and broken by any blow | reagents used up per cast | 5th |
| Mounted | speed and weight of the charge | spears, walls, narrow places | saddles, barding | 5th |

- The basic weapons stay free for every team, so nobody is left without a fight. The factory makes what they use up and the better gear.
- Ammunition and reagents are ordinary goods, so the server counts them like any other item.
- No kill from one blow, arrow or spell. A spell or shot can always be seen coming.
- Fittings (blade or head, grip, counterweight) trade one number for another. Colour is at most +10% damage.
- You carry two styles at most, chosen at home.

## Armour
- Three parts: head, body (chest and belly), limbs. Each takes its own piece.
- Four makes: work clothes (nothing, fast), padded (good against blunt), riveted (good against cut), plate (good against cut and thrust, weak to blunt).
- Weight costs walking speed and breath. So does carried loot.
- Every make but work clothes has gaps that a precise thrust hits.
- Pieces dent and lose protection. Repair takes rivets, leather and padding from the factory.

## Character
- **Attributes** (all visible in how you move): life per body part, breath, balance, footing, carry weight. Only gear, food, wounds and trades change them.
- **Trades:** choose 2 of 8, change them at home. Porter (carry), Scout (quiet, sees alarms), Surgeon (treats others fast), Mason (mends walls), Smith (repairs gear in the field), Rider (horse handling), Duellist (breath back), Warden (balance). Each has a drawback. More unlock with stages.
- **One meal and one drink**, made by the factory, for 30 minutes: e.g. rye bread = more breath, slower healing; strong ale = steadier, slower turn.
- Wounds and treatments stay as planned (bandages, splints, surgeon's kit).

## Game first
Decided 2026-12-22: the game is made complete and playable with plain stand-in shapes before the final art.

1. **The loop works end to end for two players:** build and automate, fight, raid, go on an expedition, come home, save, rejoin.
2. **Depth:** the build tasks below and the factory gaps above.
3. **Wider world.**

New machines need only a stand-in shape for now.

## Build tasks, in order
Each is one small pull request with a two-player check.

| # | Owner | Task | Done when |
|---|---|---|---|
| 1 | Content (factory) | Machine slots: put in, take out, effects in whole numbers | two players see one part change a line; old saves load |
| 2 | Content | Guild, weapon, armour, fitting, meal and trade tables; loader; balance checks | `check.py` green; no choice wins everywhere; each guild alone finishes within 10% of the same hours |
| 3 | Content (factory) | Guild effects in the simulation; alternate recipes switchable once found | same result with no guild; two players' machines differ |
| 4 | Sword fighting | Weapon profile per fighter (axe, mace, dagger, fists striking); damage kinds; armour per part (a fast thrust gets past some of it) | same replay with no gear; duel table from fight bots |
| 5 | Server and saving | Gear and each player's guild in the save: new section, commands, server checks | a cheater can't make gear; rejoin keeps it |
| 6 | Menus | Machine parts, recipe choice, guild and loadout screens | both players can change everything |
| 7 | Sword fighting | Second wave: shield, spear, great weapons | each beats something in the duel table |
| 7b | Sword fighting | Third wave: arrows and bolts in the fight, predicted and server-checked; a shield stops them, a sword guard does not | two players, on a slow line |
| 8 | Raids and expeditions | Recipes, parts and gear drop; what is lost on death; trades outside fights | counted in the playtime check |
| 9 | Models and characters | Fitted parts on machines; weapons and armour on the body | clip |
| 10 | Content (factory) | Pumps and flow limits | a line that needs them runs for two players |
| 12 | Content | New machines, one at a time: data, then the rule it needs; models follow from the table | each runs for two players; playtime check unchanged |
| 11 | Sword fighting | Bind and wind, shove, half-swording, kick, grappling; later alchemy, sorcery, mounted | judged on a clip |

1, 2 and 4 can start now and in parallel.

## One game: factory, world, raids, extraction
The factory feeds everything, the world is where it stands, raids risk what it made, expeditions risk what you carry.

| Addition | Factory | Main world | Raids | Extraction map |
|---|---|---|---|---|
| Guild | better machines and hand work | visible on machines | theft never takes it | does not act there |
| Machine slots and new machines | more ways to build | take room and power | parts stay; only key parts go | parts and plans are found there |
| Gear and styles | makes ammunition, reagents, repairs | carried and worn | what you carry can drop | what you carry is lost unless you get out |
| Seasons and weather | change water, wind, crops | the same for everybody | smoke, night and mud help either side | change visibility and routes |
| Regions | different materials | reason to travel and trade | different things worth taking | maps lie in regions |
| Contracts | more demand for the lines | traded at the market | rewards can be taken on the way | some ask for a find |
| Blueprint hunting | new machines | ruins to visit | a found plan is safe once learned | the main source |
| Caravans | move goods | on the road | a raid on the road, with the same rules | none |
| Animals | fodder is a product | mounts and carry | hounds guard | none are taken in |
| Designed defences | made from products | built around the factory | slow raiders | none |
| Maker's marks | your name on what you finish | shown to others | marked gear is worth taking | found marked gear counts once home |
| Rare events | sudden demand | a great sight | raids pause during a plague | a one-off prize |

Rules that keep it whole:
- **Nothing learned is ever lost.** Recipes, plans and guild stay. Only things can be taken.
- **A factory never stops because of one theft.** A stolen key part drops one tier.
- **What is safe:** goods in your base outside raid hours. **What is at risk:** what you carry, sacks in raid hours, everything taken into an expedition. The free basic gear is always replaceable.
- **One source of truth for ownership:** gear and finds move between world, raid and expedition only through the server's ledger, so nothing exists twice.

Also decided:
- A caravan ambush is a raid: it obeys raid sign-up and hours.
- Hounds and traps only delay. With no defender present they can never win or lose a raid alone.
- A rare event's prize is strong, but cannot decide the race between teams by itself.

## Wider world (after everything above)
In this order. Each is built only when the one before works with two players.

1. **Seasons and weather:** change crops, brook and wind power, and how raids go. Known in advance, so factories are planned around them.
2. **Regions:** each has materials of its own, so factories differ and trade routes matter.
3. **Markets and contracts:** deliver goods for rare parts and blueprints.
4. **Blueprint hunting:** find old machines in ruins and rebuild them.
5. **Caravans** that you run and others can ambush.
6. **Animals:** breed horses, train hounds, hunt.
7. **Defences you design:** traps, alarms, hidden rooms.
8. **Quality and maker's marks:** a famous smith's sword is worth stealing.

**World events** (a great fair, a plague, a siege) are very rare. Seeing or finding one is extraordinarily rewarding. They stand alone and can be left out without touching the rest.

Seasons and events come from the world's seed and time, so every player and the server agree. Caravans and maker's marks use the same checked ownership as gear.

## Architecture
No rebuild needed. Flying things (arrows, flasks, spells) and fighting from horseback are new parts of the fight code, the largest work here. Two new things. Each player has a guild, and each machine remembers the guild it was tuned with (one small number in the save). **Gear is owned piece by piece** (kind, colour, fittings, wear), while goods stay plain counts. It lives with the player on the server and needs a new save section and new commands (take numbers first). Before gear travels between worlds or is stolen, it goes through the same checked transfer as items.

**2026-12-23, maker's marks, first part.** Every team has one of 12 marks, by its number until it chooses another on the stage screen (a team's own choice, no two teams alike). It stands on a sign by each of the team's machines, so visitors and raiders see whose work it is. Told to clients in `TeamNews`, saved in section 22, written only once a team has chosen (old saves load). Goods are plain counts and gear is not yet owned piece by piece, so marks on single pieces come with that. The shapes are `content/crests.json`, read by the menus and by the stand-in signs.

**2026-12-27, the sign with the maker's mark.** Bronze nails on a round of oak with a bronze rim, 1.3 m high. The board of
square blocks before it looked like a missing picture.

## 2026-12-23: the three late-stage machines
The Fractionating Tower has one recipe for each product of rock oil that it favours, so choosing the product is choosing the recipe. The Clockwork Assembler makes four of a fine work at once from four inputs, more slowly than the Grand Workshop. The Pattern Loom holds up to three of the weaving recipes (`pattern` in its data) and takes them in turn: choosing a recipe adds it, choosing it again takes it out, so no new command or screen was needed. It waits on the recipe whose turn it is. Only a machine with `pattern` writes the further recipes into the save, so older saves load unchanged.

## 2026-12-26: skills learned by doing
There are now skills, which replaces "no levels" above. Whoever does a thing gets practice in one of five branches: fighting, farming, building, defending, exploring. Enough practice gives a rank (up to five in each branch), and each rank one skill of that branch, from a tree of seven. Nobody is locked out: everybody can learn all 35, but keeps at most five in a branch and ten in all, so players end up different, and one is given back at home for nothing.

**Most skills give something new to do, not a percentage** (25 of 35). A team is stronger for having different ones: one shares every meal, one senses raiders, one raises broken walls, one cooks in the field. Those that need a word all use one key, and the server picks the one that fits: with a weapon in the hand it is thrown at whom the player aims at, or else it is a war cry; during a raid broken walls near by stand again, or the walls are braced; else the player looks around for an old machine. So there is no bar of skills to learn by heart. Strong ones rest for a while after use; the rest is saved, and giving a skill back does not end it. What costs goods costs them still: raised and mended walls are paid for, piece by piece. The percentages that are left are worth about one trade together, and a test in `crates/world/tests/skills.rs` keeps it so. Like trades, skills hold in the own world, also during raids there, but not on expeditions.

Practice comes only from what the server itself sees happen, and a minute gives at most ten points in a branch, so building and removing the same wall leads nowhere faster. In other worlds nobody practises; a trip counts once, when it ends, and in full only after 15 minutes, so going in and out leads nowhere. All numbers are in `content/source/skills.json`, the rules in `crates/world/src/skills.rs` and `abilities.rs`. A new kind of ability is an entry of `Ability` in `crates/content/src/types.rs`. Commands 79 and 86, events 101 and 107, save section 44, protocol 130.

## 2026-12-27: food and water
Every player has food and water, 100 each, full at the start and in older saves. They drain only for who is here in the own world (not on expeditions, not as a visiting raider): food in about 60 minutes, water in about 40, twice as fast while sprinting, with a weapon out, gathering, felling or carrying a key part. Below 25 of either, breath comes back at 70%. With none left, rest heals nothing and health sinks to 30% over some minutes, never lower, without dice. Every meal and drink of `trades.json` gives some back, little if raw, much if cooked, and keeps its bonus. Open water gives 25 a time with the use key. The Trencher Table (with the first chest) is a small store that belts or hands fill; who of its team has less than 60 and is within 4 m takes a serving by themselves, at most one in 5 s, a quarter more with somebody of the team beside them. A served meal or drink gives its bonus only to who has none. All numbers are `needs_*` and `table_*` in `content/source/players.json`. Command 113, message 78, events 134 and 135, save section 76, protocol 222. The gauges on screen are not drawn yet: `food` and `water` are in the `health` answer.

## 2026-12-28: ore has to be found, and only prospectors hear it
The map showed every vein to everybody from the first minute, so there was nothing to look for. Now it shows what the own team has found, and for the rest an outline: people say that tin is dug somewhere around there. Walking finds a vein from 35 m, so nobody is ever stuck and nobody needs a guild. A prospector finds it from afar, by listening in three places: every answer is a ring on the map of the whole team, and the vein is where the rings cross. The first ring says which way is worth walking, the last ones are drawn close by, so it is a small riddle on real ground and no bar that fills up. The same place always gives the same answer, or standing still and asking again would be the best way.

Four rods go with the four ages, and the master works of the guild make a prospector's own: hear further, hear finer, know the quarter of the sky, know at once how rich a vein is, or hear the lodes. Those lie deep, are three to four times as rich as a vein, and are on nobody's map: every world draws its own. They want a strong mine head, so they are a goal for later and no shortcut. The home region only holds lodes of ores that every region has, which keeps the reason to leave home.

Old worlds keep all their veins on the map. On an expedition everything is seen, because there the clock is short.

## 2026-12-28: ten guilds, master works and refined machines
A guild was one number. Now it is a calling: ten guilds, each with its own machines or its own work outside, and five ranks of three master works. A master work is made once from goods of its stage, at about the price of a small unlock, and changes how one plays: a faster engine, a quieter one, runs that take nothing, something new to make by hand, or an ability. One of the three is in use in each rank; the others that were made can be put in use again at no cost, so two smiths are rarely alike. What a work gives a machine sits in the machines its maker builds or tunes, and a new work reaches the ones that already stand. From the third stage, or from the start for somebody alone, a second guild goes along up to its third rank. Members also lend a hand: a machine of their craft runs 25% faster for a minute, then the hands rest.

Refining is for every machine and every player: seven lines, five steps each, two steps in all for a plain machine and two more with every tier. Nothing is best everywhere, because haste takes force and thrift takes speed; steps can be taken out again, without their goods.

Three rules keep it fair: nobody needs a guild for any step of the game; a team that plays together never loses anything to another craft (a better work is not displaced, and a warden's craft never takes the place of another); and a machine keeps the higher ranks it was built with when its maker goes over to another guild. `content/guilds.py` still proves that no guild saves the most in every stage.

## 2026-12-28: one web of skills that grow

There were 46 skills in six small trees, and with 14 of them everybody ended up much alike. Now there are 92 in one web: twelve crossings that need two branches, and in the last ring of each branch two keystones that exclude each other and take something for what they give. The number that can be worn stays at 14, so nobody has more than a seventh of the web, and who somebody is follows from the way they took through it.

A skill grows while its branch is practised, over three grades, and keeps what it has grown. So giving one back costs nothing for good, trying things out is free, and two players with the same skills still differ. Growth follows what one does anyway: there are no points to earn beside the game, and a player who plays alone reaches everything.

What skills change are percentages and balance numbers of one player, plus abilities. All of them together stay within bounds that a test checks (`the_skills_that_go_together_stay_within_bounds`), and in a fight they give breath, time and knowledge more than harder blows, so a right guard still holds against anybody.

## 2026-12-28: one road through all stages, with a goal

The page of the stages showed one stage as a list of steps with their prices. Nobody could see where a step leads, what waits two stages on, or why a delivery matters. Now all 81 unlocks stand on one road from left to right, each behind what it needs, and between two stages stands the great clock's own house, which every great delivery raises by one more part. What the team has is there; everything else is only its outline in light, and fills from the foot up with what was brought.

A team can set itself a goal anywhere on the road, however far away. The way there lights up on the page, and in the game stands what comes next and what is missing for it, so a group agrees without a word who brings what. A goal is only a sign: it changes no price and closes nothing.

The rules always took the price of an unlock in parts and from several, but the page only offered the whole. Now it shows what was brought and takes what one carries, like a great delivery: with others nobody has to carry everything.

## 2026-12-28: tools are made of parts

There were three axes and three picks, each simply better than the last, and hands did the rest. So everybody had the same tool, and a new one was only a larger number. Now a tool is a head, a metal, a haft and a binding, and the goods for them come from the factory: what one can hold in the hand shows what the factory can make by now.

A head is chosen for the work, not for its strength. The splitting head brings planks instead of logs and saves a saw at the beginning, the slane cuts bricks out of clay, the feather head finds what hides in a seam, a scythe rewards whoever stays in the swing. Metals pull against each other: gold finds, bronze lasts, copper learns, damask remembers, sky steel is fast and stays a stranger. Going over all makes, no part is the best one for everything.

Changing a part costs only that part, and the tool keeps what it has learned. So a favourite axe grows with its owner through the whole game instead of being thrown away with every tier, and nobody pays twice for trying out a haft.

Two things stay as they were: hands get everything without spade or sickle, and the axes and picks of stone, iron and steel keep their numbers, so nobody has to use any of this. Hatchet, pick and sickle of the time before are now the plain ones of their kind. They last for 3 pieces a blow instead of 5, because there are parts now for whoever wants more, and a sickle is for stalks: what grows on animals has a blade of its own.

What helps by being used belongs to the tool it was earned with: the swing of a scythe helps no axe, and who changes the rod while listening gets no answer. Otherwise the best way to play would be to change tools at the right moment.

## 2026-12-28: a hall does something

Walls and roofs around machines were only for looks and against raiders, so most factories stood in the open. Now a closed room gives its machines light, air and calm, and its pieces decide which. That makes the building a part of the factory to be planned: what stands together, which side gets the windows, whether the kiln gets its own house.

Two things keep it from being a duty. Nothing is worse without a hall, and no quality is good for every machine, so there is no one building that everybody has to copy. What an unfinished room will give is shown while one builds, because nobody should have to close a roof to find out that it was the wrong one.

The client works the room out by itself instead of being told: what stands there it knows already, and the plan can follow the piece in the hand at once. What counts is still only what the server found.
