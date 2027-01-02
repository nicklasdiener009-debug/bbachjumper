# World and terrain

**2026-12-21, one height every 2 m, the whole map in memory.** 4,096 by 4,096 heights take 34 MB, less than the trouble of loading them in pieces. So a server knows all land at any moment, and only what stands on it is put up around the player. Other way: tiles from disk; needed only for a much larger map.

**2026-12-21, two flat triangles per square, the same in the simulation and in the picture.** The simulation answers in whole millimetres. `ride.gd --check` lays a sheet 3 cm below and one 3 cm above to show that the drawn land lies between them.

**2026-12-21, no mesh is built while riding.** A few hundred copies of one flat square read the heights on the graphics card, finer near the eye. Building a mesh per tile took 7 to 12 ms on the main thread in an earlier test, this takes 0.04 ms a frame.

**2026-12-21, trees and rocks are part of the map pack.** They stop a body, so the server must know them. Their look is the client's own business. Felled trees will be changes on top of the pack, kept in the save.

**2026-12-21, roads cross rivers through fords** 35 cm deep, until bridges can be built.

**2026-12-21, grass, bushes and small stones are placed by the graphics card.** They sit on a grid that follows the eye, and the shader looks up what the ground is. Nobody can bump into them, so the simulation doesn't know them.

**2026-12-21, one ore valley is shaped by hand** for the first yard: a level place, a brook that drives the water wheel, a wood behind the wall. `world/shaped.json` says where; heights stay in the same pack.

**2026-12-21, all pictures of ground and plants are made by our own script** and lie next to the map, outside git. The style can change there without touching the land.

**2026-12-21, the land is painted, not photographed.** `make_textures.py` goes over every picture with a flat brush, in the colour and in the height, so that light catches the strokes. Few large leaves, deep earthy colours, shapes a little stronger than real.

**2026-12-21, hills break into crags, and footpaths lead through them.** Roads and brooks keep their gentle ground. `build_map.py` cuts a path to every camp and place that would be out of reach. Eight on the coast stay out of reach on foot, and the town is on an island.

**2026-12-22, one rule for all land instead of places dressed by hand.** The piece by the brook showed the level of detail; dressing 67 square kilometres like it by hand is out of the question. So cover and plants follow from the map alone (`FFCover.h`, `FFGrowth.h`). They are plain C++: the game runs them, the tests run them, and the test pictures run them, so a picture made without Unreal shows what the game will place. Other way: Unreal's own tools for scattering plants; they can't be tested or seen without the engine.

**2026-12-22, three bands of plants.** 1 in 7 is seen up to 125 m, half up to 62 m, all up to 30 m. Each band has squares of its own size, so walking changes few of them. Turf comes in pieces of some twenty tufts: 8,000 to 24,000 copies stand around a player instead of 130,000.

**2026-12-22, a tree differs by its shape, not only by its size.** Five oaks (one low and broad, one that lost half its crown), three firs, two birches with a skin of their own, two dead oaks. `trees.py` grows each from one line of numbers. Pools of tar are a plant like any other in `FFGrowth.h`: they lie only where the marsh is nearly level, and the ground itself draws their shore. In the tar marsh half of the trees that shed their leaves are dead; that is in the map, because they stop a body.

**2026-12-22, ore is seen on the ground, not on a sign.** Around each ore place the soil is bare and has the colour of its ore, and flat ledges show it in their cracks (`FFOre.h`, one line for each of the 17 ores). They stay below the knee, because the simulation knows no body there and a mine is built on top. A test fails when a new ore has no look.

**2026-12-22, six layers of ground with two pictures each.** Colour with its hollows darkened, and relief with height. Four layers with four pictures cost more and had no rock and no snow.

**2026-12-22, the bed of a brook follows the water as it is drawn.** Water has a level every 8 m; where a brook fell steeply its bed came out of the water between two levels.

**2026-12-22, the great wood is great.** Its trees are 1.6 times as tall and half as many, or no light reaches the ground.

**2026-12-22, a site belongs to the first team that puts a machine, junction or line there,** until the last such thing is gone. Before, a stranger's chest on a site was enough to take the picture of the factory away from its owners. Walls and floors claim nothing, and anybody may put them anywhere. Whose site it is follows from what stands there, so it is not saved, and a save with two teams on one site is refused. A line must not lead over the site of another team either; one that was there before that team came stays.

**2026-12-22, only an empty start site can lapse.** A site where something of its team stands stays theirs, however long nothing works there: otherwise two teams would share it, and somebody would see into the other's chests. So the 24 hours matter only where nothing stands, and that is the start site. It is kept that long after a machine last worked there, or after the team began. Then anybody may build there, the old team too. The last tick with a working machine, looked for every 10 s, is in the save. For a team that nobody has joined yet, its place is kept. Not solved: one chest holds a site for ever. Other way: let what stands idle be taken down by others, which is a rule for raids.

**2026-12-22, five sites a team, the start among them.** `sites_per_team` and `site_lapse_hours` are balance numbers. Once an empty start has lapsed it doesn't count any more.
**2026-12-22, nobody gets stuck in the land.** The finished map had 807 places that a body could fall into and not walk out of, and 50 ore places too steep for a mine. The builder now walks the map by the simulation's own rule (down everywhere, up below 45 degrees), cuts paths until none is left, and refuses to write a map that fails. `crates/terrain/tests/playable.rs` checks the result with separate code. Under water the ground rises gently to the shore, because bodies walk on the bottom today. The town on its island is the one place without a dry way; it needs boats or bridges.

**2026-12-22, the first walk on the Mac looked bare, for reasons of order.** Trees were put up one group per picture, so most of 2,000 groups never came within the film. While the game opens, the land now takes 0.4 s of each picture until everything near stands, the nearest first, and says so to `FFReady`; after that 4 ms. Nothing grows where a floor lies less than 1.5 m above the ground. Kinds of ground run into each other over 2 m, and beyond 30 m the meadow takes the colour of its blades. The brook was black because Unreal's water counts as opaque unless told otherwise.

**2026-12-22, the extraction map is a second land.** The Sunken Abbey gets its own map pack from its plan, built and read by the same code as the big world, so walking, drawing and checks need nothing new. Cliffs close the valley instead of an invisible wall. The land has one height at a place, so the crypt lies as a hall beside the valley and stairs carry a body over; the raiding code has to do that, and send nobody the crypt's goods while they are above. The test holds the plan's own promises on the finished ground: 52 to 61 s from any start to the church, two ways out within 57 s, nobody stuck, nobody over the rim. How dark, wet and ruined it looks is not decided here.

**2026-12-22, the land can leave things away while the game runs.** `ff.Land.Plants` (share), `ff.Land.Reach`, `ff.Land.PlantShadows`, `ff.Land.SimpleShades` and `ff.Land.PlainWater`, together with Unreal's own settings for lighter trees, make three versions beside the full one: light, lighter and lightest, in `unreal/Data/costs.json` under the brook. `make.py costs --place=brook --compare` measures them and what trees, plants and water cost alone. In test pictures light is hard to tell from the full one, lighter shows bare earth between the tufts beyond some ten metres, and lightest coarser far trees and water without a bed. They become the game's quality steps once the Mac has said what each saves. With `SimpleShades` each tree carries a hidden shape of a tenth of the triangles, with Nanite, that throws its shadow. Trees got a fifth step of 400 to 1,800 triangles from 260 m on.

**2026-12-22, the abbey can be played before it is modelled.** Its twelve buildings and the crypt stand as 1,376 boxes with real measures: doors at least 1.6 m wide, stairs of 0.3 by 0.5 m, low walls of 1.1 m to jump over, cover of 1.2 m to crouch behind, and more than one way out of nearly every big room. They follow the land in the same map pack, so server, players and bots walk in them without new code. A test walks every half metre: all 113 spots for chests and guards are reached without a jump, and there is a way back from every place that a jump reaches. The finished models have to keep these openings; the boxes then stay as what stops a body, or are replaced together with them.

**2026-12-22, nobody walks through a big rock.** The plants and stones that the game adds around a player stop nobody, because the simulation doesn't know them. Among them were rocks up to 3 m high. Those now stand only on slopes over 45 degrees, where nobody walks; everything else of that kind is lower than a step or soft. Big rocks on open land come from the map, which every player and bot bumps into.

**2026-12-22, one sees from afar what a place gives.** All 28 resources that are not trees have their own ground in `FFOre.h`, and fields, pastures, springs and seeps have plants in `FFGrowth.h` that grow only there: barley, flax, herbs, poppies, woad and madder in stands of 13 m around the middle, dropped antlers on hide pastures, tufts of wool, mulberry bushes with cocoons, small pools with reeds, and pools of oil. Nobody bumps into them, so a machine can be built there. A test keeps a look for every resource that a machine digs or gathers.

**2026-12-23, a team's first places lie where it appears.** Every ore place was 210 to 330 m from the start, so a first line needed hundreds of metres of shaft and belt. The best iron, oak and barley of each home site now lie at 55 m, and the best copper, limestone, clay and flax at 120 m, the same for every team; the rest is where it was. The distances are data (`first_places` in the planning map's config), `playable.rs` checks them on the finished map, and `crates/world/tests/first_minute.rs` has two players of every team walk there and gather.

**2026-12-23, the abbey's models stand where its boxes are, and the boxes stay.** A building that has models is not drawn as boxes, but stops a body exactly as before, so play doesn't change. The models wear the two scans of the boxes with a tint for each material, and plain metal and glow: their own surfaces wait for the finish. Without the model files, which are not in git, the boxes are drawn.

**2026-12-23, a causeway leads to the island town.** It was the one place without a dry way. A road on raised ground runs from the shore on the side of the first start; the lake bed beside it rises gently, so nobody who falls in is caught. Land that the simulation knows needs no new rule, unlike a bridge or boats, which may come later. The dry-feet test no longer excuses the town.

**2026-12-23, the three extraction maps of 2 km are maps the game loads.** Each draft's land, paths, cover and loot go into the same map pack as the abbey's, so an expedition world runs on it without new code. The game's boxes stand upright, so a turned wall is a row of small squares; trees and rocks are the pack's own. Nightly, a body gets on each from a way in to every way out and chest, and two players loot it and leave. The tunnels under the salt mine are not in it yet.

**2026-12-23, the use of a way out also takes the stairs.** A land has one height at a place, so the crypt and the mine's lower levels lie beside the map. `Exit` within reach of `stairs` number n puts a body at `stairs_down` number n, and back. Other way: a command of its own; needed only if a way out and stairs ever lie together.

**2026-12-25, open land is filled with things that stop nobody.** Measured on the map: 7 trees a hectare in the open, 107 in the woods, and half of the open land had no tree within 25 m. Bushes, brambles, young trees and firs (`world/unreal/undergrowth.py`) are plants of `FFGrowth.h`, not things of the map: a body walks through them and they give way to what is built, so a full land costs a builder nothing and the server knows nothing of it. Each is one material in three steps (8,800, 960 and 220 triangles from 0, 25 and 60 m), with rounded leaves and toothed fir twigs close by, and grows only in the widest band, so that few groups are drawn. Turf became larger instead of more: a piece half as wide again covers twice the ground for the same triangles. To pay for it most trees close by went from up to 99,000 to about 60,000 triangles.

**2026-12-25, the wind is worked out on the graphics chip.** `FFLand` tells the land's materials once a picture how the wind of the game's weather blows and how far its gusts have come (`Blow` in the collection Year); `unreal/Make/breeze.py` has the shader text. Gusts roll over the meadow as light and shade at any distance, which costs nothing but a few sums; only what is near really bends (`SWAY` in `land_numbers.py`, metres for each plant), everything else is drawn the cheaper way without movement. Kept shadows are not drawn anew for it. `ff.Land.Wind` scales these distances, 0 switches the movement off; "no wind" in `Data/costs.json` measures it. Butterflies, dragonflies and fireflies are plants of `FFGrowth.h` too, moved by the same means; they come out by day, by the water and at night. Leaves within a metre of the eye part before it, because nobody is stopped by a bush.

**2026-12-25, the map has twice as many trees and rocks.** 268,000 trees instead of 119,000 (`world/build_map.py`): groves and boulder heaps in the open, a second, younger tree between those of a wood at least 3.2 m from the next, and trees right behind the building land of every start, where a ring of 60 m had been bare. The building land itself, roads, ore, villages and gates stay clear. Trees stop bodies, so server and game need the same new map (`world/map.json`); saves hold no trees and keep loading.

**2026-12-25, no stone or wood of the land is darker than in nature.** In the running game stones and logs were nearly black on their shaded side. Not the light was wrong: their tints left 7 of a hundred of the light on stone and 5 on dead wood. Now stone gives back 12 to 15, dead wood 10 to 15, and needles about half as much again as before (`TINT` and `TONES` in `land_numbers.py`). By day the sky gives a fifth more light, so that shade is soft. The trodden ground of the first start reaches 24 m instead of 34, so that the meadow begins sooner. The haze is a quarter thinner and glows less towards the sun, where it had washed out the open land. To be judged on pictures from the game.

**2026-12-26, crowns are made of leafy branches, not of single leaves.** Trees had one or two triangles for a leaf: thin and bald close by, a handful of large triangles from 25 m on, and firs like piles of plates. `world/unreal/sprays.py` now draws branch ends leaf by leaf on one picture for each kind (fir, oak, birch, hazel), all of our own making, and a crown is a few thousand bent strips that show it, at every step with the same strips, only fewer and larger. Every other strip of a fir hangs from its bough, or all would be seen from the edge. The colours stay those of `TONES`, so seasons and regions work as before. A tree has 20,000 to 24,000 triangles close by instead of up to 60,000 and at most 6,400 instead of 9,800 from 25 m; a young tree 1,200 to 2,700 and a bush 6,000 instead of 8,800, because one stands with the face in a bush: close by it keeps single leaves. The pictures are cut out, which costs in another place than triangles do; the frame time is not measured yet. Shadows come from single leaves without holes. Under trees the picture is up to 0.6 stops lighter (`under_leaves` in `light.json`), as eyes get used to it.

**2026-12-26, rock is seen from the side it faces.** The ground's pictures lie flat from above, so on cliffs the rock was drawn out into stripes, and from afar its picture of 5.4 m repeated like scales over whole mountains. Rock now takes its picture from the two upright sides, and between 35 and 200 m gives way to the same relief 14 times larger (`ROCK` in `land_numbers.py`), with faint bands of harder stone and streaks where water runs. That is six more looks at a picture in the ground's material; its cost is not measured yet.

## Measured on 2026-12-21

4 shared cores at 2.1 GHz, no graphics card. The first map, 147,000 trees and rocks.

| | |
|---|---|
| Reading the pack (18 MB), making the pictures for the graphics card | 0.3 s |
| Until the land stands | 0.45 to 0.65 s |
| Memory of the whole client, without drawing | 347 MB at most |
| Following a rider at 10 m/s, with the detailed plants, per frame | 0.19 ms in the middle, 99% under 0.36, worst 1.7 |
| The same over 2 km with the first simple shapes | 0.04 ms, 99% under 0.08, worst 1.6 |
| Simple shapes at 40 m/s | 0.05 ms, 99% under 0.13, worst 0.7 |
| Drawn in the yard of the ore valley, full renderer | 1.3 million triangles in 165 draw calls, and 0.6 million in 51 for the shadows |
| Pictures on the graphics card in that view | 344 MB, not compressed yet |
| Height at a place, for the simulation | 0.1 µs |
| Trees and rocks around a body | 0.5 µs |

**Not measured:** anything on a real graphics card: pictures a second, and hitches from sending new trees to the card.

**2026-12-23, every place of the big map has something standing and something to take.** Ruins, caves, shrines, wrecks, watchtowers, old workshops, raid camps and visitor gates are built of the same upright boxes as the abbey, and ten villages and the town with its great clock are new. Every clock stands at seven minutes to twelve. Boxes need no new engine code, the server already knows them, and finished models can replace them like the abbey's. All but the gates hold a chest: whoever walks up takes it, and it fills again after two hours of play, so there is a reason to go and no key to learn. Places are moved off roads and rivers, their ledges are levelled again after paths are cut, and `the_places_of_the_real_map_can_be_walked` checks that every chest is reached on foot.

2026-12-23. **What stands on a land comes from the running game, not from a file beside the map.** The engine drew the buildings once, from the map named on the command line. On an expedition the abbey's walls were therefore solid but not to be seen, and home's walls stayed standing there. Now `ff_buildings` gives the boxes of the land where the player is, and Unreal draws them anew when `FfFrame.land` changes, so every new expedition map works by itself. The finished models of a land are found by its `.ffblocks` file having the same bytes. A game from the main menu plays on the real land: `make.py library` puts it into `unreal/Data/Made`. Two more things came to light on the way: the picture of a factory stood still on an expedition, because a round counts its ticks from nought and the drawing only went forwards; and rain fell through the roofs of the land's own buildings.

**2026-12-23, the mine in the game uses the chamber plan.** The three halls of `world/abbey/mine_galleries.json` lie south of the rim, on a level floor. Each of the eight adits has stairs back to daylight at the outer end and an extraction point at the chamber end. The ladders and ramps use the same paired stairs as the Abbey crypt. The cage is a deep exit. The larger tunnel drawing in the draft layout remains a separate study.

**2026-12-23, an emptied chest stands open.** The server tells each player where the empty chests in sight (80 m, as far as bodies are told, so that it gives nobody away from further off) stand (`EmptyChests`), and `FFBlocks` swings their lids. The chests stay the same boxes in the map, so the map and what stops a body don't change. The land also reads the map's roofs and floors, so that no grass grows inside the houses.

**2026-12-23, smaller places between the large ones, and something to find on every walk.** `world/small_places.py` adds
98 places of eight kinds (farmstead, windmill, stone circle, charcoal camp, hunting lodge, battlefield, fishing hut, camp
by the road), each turned one of four ways and each with a chest, and small things beside the roads. They keep off the
building land, the ore and the older places, and `the_places_of_the_real_map_can_be_walked` covers them. 3,600 small finds
are spots of the kind "forage": they work exactly like the chests (walk up and take it, no command, the same message and
save section), only with less in them and back after 45 minutes to 3 hours of play. They hold only goods of the first two
stages. `Blocks::finds_near` looks chests and finds up by squares of 64 m, so more of them cost the server nothing.

**2026-12-26. Veins are worked with fire and water, and have a heart to find.** Digging by hand was one key and one rhythm. Now a Fire Stack built within 24 m of a vein heats the rock: water thrown on it in the 20 s in which it glows bursts it (60 ore from a plain iron vein), too early or too late gives 40% (nothing cracks while the rock is cold, the first half of the heating), a forgotten fire 15%. And in each vein hides one rich pocket, 4 to 18 m from its middle: a Sounding Stake rings back how many metres away it is, so three of them find it. It holds two and a half fires' worth, every third one garnets too, and a new one comes after 20 minutes. Both are ordinary structures, so placing, showing and taking back needed nothing new; what comes loose lies there as a parcel of the team. No vein ever runs out or gets poorer, with or without a machine on it. Clay and sand don't crack. All of it is balance data (`content/source/players.json`); the state is save section 49, written only while there is any.

**2026-12-26. Trees fall and rocks break.** A tree or rock gives so many pieces (oak 9, pine 8, birch 6, dead tree 4;
boulder 10, stone 4 of limestone), and with the last one it is down for everybody: nobody bumps into it any more, and
whoever took the last piece gets half as much again for the walk to the next. After 90 minutes it stands again, unless
somebody is within 30 m or something was built there. What is built on goes down as well and gives nothing. The map
never changes: what is down is kept by its foot (save section 48) and told to players within 600 m (message 59). In
Unreal the copy is made nothing in its place, so no square is put up anew; near the eyes a tree tips over in 2.35 s,
the time its sound takes, leaves a stump and dust, and sinks in after 7 s; a rock bursts into six bits. What was down
already when somebody comes near doesn't fall again. Not seen in the running game yet.
**2026-12-26. Soft veins are washed out with a flood, and rivers carry logs home.** Clay, sand, tin, gold and amber don't crack, so they get their own way: a Flood Gate within 24 m of the vein fills by itself in four minutes. Opened, it gives with the square of how full it is (120 clay when full, a quarter of that half full, nothing below a quarter), so the choice is to wait or to take what is there. It is never used up and a team has at most four, which makes them a round to walk, not a machine. Its fill is kept with the fires in save section 49. Logs: at a Log Slide on a bank all logs in the bag go into the water and lie at the nearest own Log Boom downstream when the river has carried them there (2.5 m/s). Water never carries them up, told by the levels of the water in the land itself, on a grid of 4 m; on the real map a river carries them 0.5 to 3.8 km. They are in no bag and no parcel while they float, so they have their own save section (53) and count in the balance of goods. A raid hour or a full place lets them wait in the water. Both are opened with one command (89 `Release`). The floating logs can't be seen yet: the team is told when they go and when they land.

**2026-12-26. Driven logs are seen on the water.** The server tells a team each load of logs once, with the slide, the boom
and the step of arrival (`Drifts`, message 63). Every client works out the same way of the water on its own land and lets
up to eight pieces of a load float along it, so nothing is sent while they are under way. Late joiners see them too. They
are drawn as goods lying in the world, so no engine code was needed. Other teams are not told, as they would learn where a
team has its booms.

**2026-12-26, caves to explore.** The small mound at each cave on the planning map is now a hill of great rocks with passages, a chamber, side nooks with things to pick up, two chests and a richer one at the far end (`deepcave` in `content/source/caches.json`: silver, gold ore, garnets). There are twenty, from two plans and their mirror images (`world/caves.py`). The land has one height at a place, so a cave stands on level ground and its hill is built round it: no new rule in the simulation, no change to the map pack or to saves, no new engine code. Rock is a box of the kind `crag`, which `FFBlocks` already draws as one of the land's rocks; a plain stone box inside each closes the gaps between them, and a floor slab just under the ground keeps plants out. Roads stay 34 m away and trees 28 m. Rejected: holes in the land's surface, which would need a rule in `crates/terrain` and `FFLand` and a new map pack. Not seen in Unreal yet: how dark it is inside and what the many rocks cost are unmeasured.

**2026-12-26, noisy factories.** Every machine has a loudness in the data, worked out from its power with a few set by hand.
The working machines of a site add up, and the factory is heard 14 m times the root of that, at most 1200 m. Wool and grease
muffle a machine to a quarter of the noise at four fifths of the speed, so it is loud and fast or hidden. Noise draws more
strays at night, puts a team earlier in the raid matching among equals, shows raiders the way to the loudest site, and lets
neighbours hear a direction and a strength, never a place. In a ring of raids every team still raids once and is raided once.

**2026-12-26, laying things down at home.** Dropped goods lie in the team's parcels, which raiders cannot take. So that this is no safe store, a drop is refused when all the team's parcels together would hold more stacks than one bag has slots, and from signing up for a raid hour on. Parcels that a full bag leaves behind are made as before.

**2026-12-26, mountains are cut by water.** The rim was one smooth rise with noise on it: from the first yard a grey
bulge, and no picture on it could help. `world/mountains.py` now works out the land that rain would leave: each
square drains to its lowest neighbour, more water means a flatter bed, and bare rock holds steeper than grass. That
gives branching valleys, ridges, peaks up to 540 m and walls that break in layers. Roads, rivers and building land
keep their height; caves, camps and ore get a shelf where they come to lie. Walls split into blocks of 26, 10 and
5 m, in the land itself, so it costs nothing to draw. Every place is still reached on foot; on such broken ground the
builder now tells getting in (a little too easily) from getting out (a little too hard), and also takes away trees
that close the only way to a place.
Rock has stronger bands and two colours of stone, snow lies on the ledges from about 225 m (in the material, by height
and slope), and trees end between 225 and 285 m. Only sums, products and square roots, so that the land is the same
on every computer. Not taken: more noise on the old rise, and large single rocks to hide it.

**2026-12-26, land to the horizon.** `FFLand` drew tiles up to 18 off (2.3 km) and nothing beyond, so the mountains
around the land were cut off or missing from most places, while the trees on them hung in the air. Now tiles reach 16 off,
rounded to squares of 4 by 4 tiles (as many as before), and the rest of the map stands in such squares at the coarsest
step (a point every 16 m). A square is made once, while the game opens, throws no shadow, and is only hidden where its
tiles stand, so walking costs nothing more. What lies on ground at the coarsest step is worked out for every fourth point
only (`FFCover::Of`, 0.19 instead of 2.4 ms a tile), near tiles of that step included. Not taken: a finished model of the
far land from the import, which would fit only one map.

**2026-12-26, far trees are round.** From 150 m on a tree is a flat picture, and it stood on the tree's axis, in the
tree's own shadow: half of it light, half dark, with a line down the middle, and without any shape of its own. Now a
third picture (`card_*_facing.png`) says how each point of the crown faces, what is seen leans out of the shadow, and
upright quads on the axis, which only the light sees, throw the shadow. Its edge then falls where a round crown turns away
from the sun. 32 triangles instead of 16. Not taken: moving each point to its depth in the shader (`Pixel Depth Offset`),
which costs more for every pixel of a wood.

**2026-12-26, young trees have branches.** A young oak or birch was a trunk with sprays of leaves all around it, a solid
column with a black core. Now it has 21 or 24 branches with leaves on their outer part and sky between them
(`undergrowth.limbs`), a broader crown and smaller leaves, for at most 2600 triangles close by.

**2026-12-26, ground without stripes, leaves without sheen.** The first real pictures of Unreal showed three faults that
the test pictures hide. Rock has its picture from the side, so level rocky ground was drawn out into stripes: from a slope
of about 33 degrees down it now wears to earth and gravel, laid from above (`ROCK_WORN`). The ground is made while playing, so
the engine did not know how fine its pictures must be: they no longer stream. And leaves and needles mirrored the sky: a
crown is lit as one round thing, so that sheen lay over all of it, mint in the light and white against the sun
(`LEAF_SHINE`, `THROUGH`). Rock also keeps its cracks from afar (`ROCK_CRISP`).

**2026-12-26, the ground is trodden around what is built.** Machines and walls stood on an untouched meadow, and grass grew
through belts. `AFFLand` now paints a small picture of where something stands (512 x 512 points of 50 cm around the
eyes, only when something changed or the eyes went 12 m), and M_Soil lays bare earth and gravel there, dark at the feet,
with a ragged edge. One more picture read for each point of the ground, whatever stands there. Grass is thinner and
shorter towards it, and now and then a stone, straw or a chip lies in its place. Not taken: a decal for each machine, which
costs more with each machine, and laying the ground anew, which stops the game whenever somebody builds.

**2026-12-26, seed heads of grass are spikes.** The game draws scanned grass whole, without cutting what its picture leaves out,
because that costs half. A seed head is a flat piece that is nearly all cut, so over every meadow stood pale rags. The test
pictures cut them and hid it; now they draw like the game (`FILLED` in land_numbers.py). `brook_files.slender` finds the
pieces that are more than half empty and presses them to a sixth of their width.

**2026-12-26, what lies about is made of something.** Crates, pails, sacks, boards, logs, rope, the cart wheel and the camp were
shapes in plain colours beside scanned stones and ground, and looked like toys. `world/unreal/gear.py` lays them together
from scanned things (Poly Haven, CC0, in scans.json) and own shapes in scanned wood, cloth and iron; `log_end` draws the
rings of sawn wood. A shape may wear several scans now: its parts are named `Scan_<scan>`.

**2026-12-26, ground keeps its grain.** `calm.py` paints noise away, which suits machines; on the ground it ran blades and crumbs
into blotches, and close to the eye the floor looked smeared. Ground, cloth and raw wood lose hardly any now (`LESS`). The
earth is another scan (`brown_mud_dry`), loose and crumbly, in place of a smooth dark one. Molehills, burrows, the ash
heap, the ants' heap, roots and the millstone went to gear.py too and wear earth, ash, needles, bark and stone.

**2026-12-26, water runs, and ends in a soft shore.** Water was one flat sheet in squares of 8 m with the same waves in the same
direction everywhere, as shiny at the shore as in the middle. `FFTileShape::Water` now gives it the ground's own points
wherever it is shallow, and tells at each corner how deep it is and how fast it runs, from the fall of its level. The
material (`WATER` in brook.py) carries a picture of ripples along with the brook, lets the wind roughen open water in
patches, foams where it falls, shows rings of rain, and loses its shine towards the shore, so that no line stands there.
It costs four looks into one picture. Far water has the same skin over a plain colour. Around the lake the land lay lower
than the water in five places, where the lake broke off in steps: `build_map.py` puts a low rim there.

**2026-12-26, trees with Nanite on Windows, on trial.** In the wood the PC spent about 6 of 14 ms on trees without Nanite, 3 of them
on their shadows. On Windows `brook.py` now imports trees and bushes with Nanite and lets it turn far leaves into tiny
blocks (`VOXELIZE`, `r.Nanite.Foliage` in Config/Windows). Macs keep the steps measured on 2026-12-23. Stays only if the
measurement in the wood is faster and the picture no worse.

**2026-12-26, everything in the world is of our own design.** The scans (Poly Haven) are gone: next to machines and trees
of our own they looked like photographs, each lit by another sun. `surfaces.py` paints six grounds and ten materials with
numpy, all without seams and with one hand: large soft shapes, calm colours, relief that is cut and not noise. Each
keeps the mean colour that the land's tints were set for. `rocks.py` makes a stone from some fifteen broken faces with worn
edges, `wild.py` stumps, trunks, branches and bark, `gear.py` crates, a basket, pails, a barrel and an axe, `plants.py` turf,
ferns, nettles and celandine. A piece of meadow is 430 blades in 3,000 triangles where 27 scanned tufts had 25,000, and
its material reads no picture at all. `scans.py` stays with an empty list only until the PC's round (`tools/unreal/watch.py`)
no longer calls it. This replaces the notes above on seed heads and on scans for what lies about.

**2026-12-26, detail where the player looks.** In real pictures the ground was one blur and grass had its colour. Grass now goes
from dark at the root to light at the tip, turf is denser near by, and clover, moss, and twigs with dry leaves cover the
ground between, up to 30 m and never higher than a hand. All of it is drawn with Nanite and reads no picture.

2026-12-26, mines under the homes. Each home site has a mine truly below it: three levels of 60 by 44 m, 30, 56 and 82 m down, joined by one shaft (`crates/terrain/src/mine.rs`). Fixed galleries, no free digging. The land stays a height map; `Ground::floor`, `storey`, `hollow` and `shaft` tell walking, building, fights and the preview that somebody is below it. The use key at the shaft rides the cage (the `Exit` command, so no new message): from the land or the east half down, from the west half up. Nothing new is needed to carry things: a bucket elevator, shaft or pipe whose two ports stand at the shaft on different levels runs straight through it, at any depth up to 200 m; belts can't. Veins are balance data (`mine_vein_<level>_<resource>`): 150, 200 and 300 percent; level 2 wants a machine of at least `mine_level_2_rate` a minute, level 3 one that lifts its water (the Deep Shaft, so pumps). The veins come after those of the map pack, so old saves keep their numbers. Left out: air and bellows, a chore without a choice. Anybody can ride down, so raiders can too.

**2026-12-26. Rivers are shared: the Mill Dam.** A dam holds back up to 75 percent of its river. Every team's water wheels
below get that much less, fading to nothing 2500 m down as brooks flow in, and wheels within 250 m above it get more for
the still pond. Which way is "down" comes from the fall of the water's surface, so flat water has no below. Another team
may only open a dam to nothing, only while one of its own wheels loses by it, and then it stays open for 10 minutes;
raiders can also break it. While the walls of the dam's team may not be changed because of a raid, the owner can't raise
it, but opening is always allowed. A broken dam holds nothing and keeps its setting until it is repaired. It is set with
the keys that raise and lower what is in the hand, looked at with empty hands, so that no engine code was needed.

**2026-12-26, mountains are broad, grey and white.** Seen in the real game they were needles and level walls of sand with
splinters of snow. The cause of the needles: how steep the rock was hung on its height, so what was steep got higher and
steeper still. Now it hangs on how far the gentle land is (`BARE` in `world/mountains.py`). Rock is cut into planes of 64
and 22 m that lean each a little their own way, like a chisel's work, instead of blocks; a crest may not stand up thin
(`no_teeth`). About places up there slopes are easier, so that a path leads to them. The building land at the edge stood
up to 170 m high like tables and now lies among the mountains. The stone is grey with little banding, and snow lies in
closed fields by the lie of the whole slope (ground kind snow above about 262 m), no longer on each ledge by itself.
Not taken: more noise, and rock models set on the slopes.

**2026-12-26, a country favours its own craft.** Every spot of the map belongs to a country: its home land, or in the wild the nearest one (`Land::country_of`, grown once when the map is read, the same way the ground's colours are). Each country makes a few machines 10% faster (`favours` in `content/source/regions.json`), and a windmill gives 25% more force from 200 m up (`high`). Both reach the factory as `Aid`, as the guild clocks do, so saves and messages stay as they are. Only what works by itself can be favoured, no storage and no engine but wheels and sails. Small on purpose: a reason to build a second site out there, not a must for whoever starts elsewhere.

**2026-12-26, a marsh holds feet.** On marsh ground walking goes at 75%, running at 65% and horses, carts and wagons at half (`Ground::soft`, the same code on server and client). Boards, floors and roads carry, hopping does not help, and water slows by whichever is more. Inside the ring where a team begins the ground is drained, because one of the five starts lies in the marsh and would be slower from its first minute. The HUD says why once, on the first steps. Left out of the first plan: that machines need a floor there, a rule that would only annoy.

**2026-12-26, goods that ripen in one country.** The Weathering Yard needs no force, but each of its six goods comes out
right in one country only (`region` on the recipe) or only from 200 m up (`from_m`); elsewhere the server refuses the
recipe and the machine's page says where it works. Each good replaces a plain material in one recipe that gives more for
less, and works everywhere, so a team can do without all of them and has a reason to trade for the other countries'.
The content check proves both: nothing the game needs may come from a country alone. Teams of two get a few more goods
from the villages (72 instead of 70 a hundred goals), because one charter more had made playing alone the quicker way.
What lies in the yard's beds is a state of its model named after the recipe. For models with states `make.py` and `far.py`
no longer let the parts of one state shade, hide or paint those of another.

2026-12-26, what comes down in bad weather. The Greatwood and the Iron Hills each have a danger of their own that a team
can plan for. In hard wind old trees fall in the Greatwood, five seconds after they creak; a roof keeps whoever is under
it safe. In heavy rain rocks come down fixed chutes of the Iron Hills, twenty seconds after the first pebbles; a wall
as strong as masonry holds them. Both take a part of a life (25 and 35 of a hundred) and break the safety pin of the
machines they hit; they destroy nothing and leave a team that is away alone. The chutes follow from the shape of the
land, and what falls when follows from the time, so nothing is saved and every player's picture shows the same rocks.
Most roads lie beside the chutes: the short way over the hills is the one that costs something in the rain.

**2026-12-27, grass fire.** In a dry summer the grass of the Dyers' Meadow burns: a Fire Stack or an ember spell
sets it alight, and it runs with the wind, slower to the sides, never against it. Whatever is built on the ground, a
road, water or rain stops it, so a strip of floor is a firebreak. It hurts who stands in it (outside raids only the
team that lit it, as with weapons), breaks safety pins and blinds mirror towers, but destroys nothing, and goes onto the land of another team only while that is raided. It works
in squares of 8 m, which are cheap to save and to send, and at most 48 burn for one fire; the picture hides the
squares with flames that reach over the edges and soot with a ragged border. The grass is back after twenty minutes.

**2026-12-27, lost flock and wild horses.** Six sheep per building site graze in Stonevale, and five wild horses in the
Dyers' Meadow. Both flee, unless somebody creeps up with fodder in the bag and no weapon in hand; the use key offers
the fodder. The whole flock then follows whoever fed it last, so another team can lure it away, and gives wool beside
a Stock Pen of the leader's team before it walks home for two hours. A horse becomes a mount of the team, with one
trait a little better than a bought one, and counts towards its limit; it takes the unlocked saddle, and another comes
after three hours. Only sheep that are led are walked step by step. One that is left where no way leads home is back
there after five minutes. They keep to the same places by day and night.

**2026-12-27, stone of the mountains.** Seen in the game, the rock looked like rows of scales, and the far range like masonry: its broken faces lay flat and were round. They now stand higher than wide and are nearly plane, in three sizes, and the same relief covers 103 m from afar and is bent in long waves so that it doesn't repeat before the eye. The bend must stay gentle (bend times 2 pi times 103 m over the length of its wave below about a third), or the stone looks like marble. The rock of the Iron Hills is a rusty grey instead of brown earth. The shape of the mountains is unchanged, so the map is the same.
**2026-12-27, the world's hour.** The one team that is furthest with the great clock may turn it, standing at its
house: an early night, or a storm of ten minutes. It comes over everybody, itself included. A bell rings for all two
minutes before, so nobody is caught unawares, and the clock rests for two days of the game after it, whoever leads
then. At night the sun runs there in forty seconds and the days go on from it, so nothing jumps. Between equals nobody
leads, and a team alone in its world does after its first stage. Everything that asks for night, rain or wind (strays,
falling trees and rocks, fire, geese) goes by the turned sky. Expeditions have their own.

**2026-12-27, bushes that can be picked.** Hazel, bramble and shrub were plants of `FFGrowth.h`, which the server
doesn't know; now the map places them (`pack.BUSHES`, last step of `build_map.py`), as things with a box 0 wide. They
still stop nobody and give way to what is built. `Land::growing` finds them by their foot, `standing` and `solids` leave
them out, so felling, walking and arrows are as before. They keep off water, roads, ore and places, grow in the same
kind of drifts, and there are more of them right behind the edge of a team's building land. The engine draws them with
its far plants, so they cost what the old ones did: with blackberries, nuts or dry sticks on them until the list of
felled things names their foot, then bare. Maps without bushes, such as older ones and the expeditions, grow them for
the eye as before.

**2026-12-27, no land plants under water.** Bushes stood in the river, because stones on its bed counted as bare
ground, which they like a little. Bare ground under water is now a ground of its own (`Sunken`), for stones only.

2026-12-27: Bushes are picked like a tree is chopped, by the same command at the foot: hazel gives hazelnuts, bramble blackberries, shrub sticks, all with bare hands. A picked bush is on the same list as a felled tree, so it is bare for everybody and fills again after the same time. One with something built over it gives nothing.

**2026-12-27, what stone is made of shows from close by.** Stones, gravel, earth and rock had nothing finer than about 5 mm: their
pictures were blurred last, to be calm, and a player who stood before a stone saw a blur. Now they carry a sandy grain, pits, chips
and a few hairlines (`stonework` and `CLOSE` in `surfaces.py`), at the same mean colours and the same large faces, so nothing changes from afar.
It costs nothing per frame; the four pictures are about 7 MB larger together.

**2026-12-28, what grows on the bushes.** Seen in the game, the berries were blue and pink hexagons as thick as an egg, and the nuts paper lanterns: they had 20 faces, and light came through them as through leaves. They are now of 80 faces, smaller, solid, blackberries with beads and nuts brown in a green husk. The single leaves of a bush close by were darker than the same bush from afar, by almost half; they have tones of their own (`Hazel`). A player who stands in a bush no longer has a leaf across the view: pushed straight away from the eye a leaf looks no smaller, so leaves closer than about half a metre aren't drawn.
**2026-12-27, the shade of the woods.** Pictures of the cost measurement showed the woods almost black: they are taken 40 frames after the camera jumps, long before the eyes are used to the shade (`under_leaves`). `FFLand` now says when the eyes are suddenly elsewhere, and `FFSky` then takes the new brightness at once, for players who begin or travel too. Needles are a warmer green, which the blue light of the shade had turned to teal.

**2026-12-28, light under the trees.** What a player sees in the woods was still nearly black, a median of 11 of 255 against 30 to 45 in shade in the open. Lumen follows light through rough closed shapes, and a crown of single leaves is a solid lump there: it keeps the sky's light out and gives nothing back. What moves in the wind (trees, bushes, plants) is now left out of those shapes; it still throws the sun's shadow and darkens what is close behind it in the picture. Trunks go with their crowns, being one shape. The eyes then need less help, so `under_leaves` is 0.8, and sunny spots don't burn out.

**2026-12-28, night, rain and shade.** Pictures from a real machine showed three faults. By night the sky's light was multiplied by 1.0 where the day had 2.8, on top of a sky that is dark already: it is now about as much as by day, and clouds take a third of the moon's light instead of more than half. In rain the sky was as dark and blue as at dusk with hard sunlight below it, because Unreal's air takes its light from the sun, which `overcast` makes weak: the sky picture now has a closed lid (`Shut`) as bright as the haze, and the sun is weaker still (1.6 instead of 4.5). By day roofs and walls in the shade were nearly black even under open sky, so the sky's light is 4.2 instead of 2.8.

**2026-12-28, room to build in a meadow.** The trodden ground of 12-26 reached only 1.6 m and was half gone after 0.8 m, so buildings
still stood in tall grass, and the outline of the next one drowned in it. Now the earth is as good as bare for the first 1 to 1.5 m
around a building and ends after 2 to 4.5 m, farther for larger ones, so that what stands close together shares one yard; belts keep
a narrow strip. While something to build is in the hand, the grass lies flat under it and 70 cm around (`Site` in `breeze.py`, moved on the
graphics chip, no plant is put up anew). Taken down again, the meadow comes back as it was. Old plants now stay until the new ones
stand, so nothing blinks, and the picture of the ground is painted for at most 0.6 ms a frame, however large the factory. Not
taken: clearing a fixed square per building, which draws straight edges into the land.

**2027-01-02, one land, two scales.** A land has a whole number `scale`: how many steps of `Pos` make one millimetre of the landscape. Today's worlds and every expedition have 1, where nothing changes. At more, the land, its water, plants, rocks, roads and places, and everybody who is as large as the land (tall players, animals, villagers, guards) grow in steps, while everything built keeps its numbers: one step is then a millimetre as a small builder measures it. `Map::at_scale` makes the finer land from the same pack; the pack file is unchanged. Heights are worked out at the finer step, so a small body walks on slopes and not on stairs. Mines under homes are built things: only the place of their mouth and the height of the land there follow the scale. Walking, riding and fighting take a factor, the steps in one millimetre of the body that moves, and count in that body's own millimetres, so balance numbers hold for both sizes. The scale is at most 16, which keeps the largest land within the numbers.

**2027-01-02, looking is enough.** Somebody who comes within 8 m of landscape of a stopped clock has looked at it, once for a tall eye and once for a small one; nothing is marked, asked or paid for it. The team also keeps the season in which it last was at each place it had to find (not the town, gates and camps that everybody knows). Reaching a place now counts 80 m of landscape at every scale.

**2027-01-02, a clear warm day.** The land was to be calm and a little cool. The wish is now a friendly, sunny land where the far hills
invite one to go there. Shadows and black are those made for the small eye;
leaves and grass keep four fifths of their strength and their own hue, neither blue-green nor olive. The picture by day is a seventh of
a stop lighter, its colours are a little stronger, the sky's own light is a seventh stronger, the sky is bluer with fewer clouds and the
haze is a quarter thinner; under trees the eye opens more. Night, dawn and rain stay as they were. Tried on earlier pictures of the game
by turning the old grade back and putting the new one on; to be judged in the engine with the other pictures.

**2027-01-02, Millcap patches bring their own bough.** The homes' building land has no tree within 130 m, and the cap has to be found there in the first minute, in winter too. So each patch is a fallen mossy bough with pale, furrowed caps in its shade, in three rings around every home (12 patches within 146 m, none on a road, in water or in a building) and 2,600 more in woods, on heath, marsh and sand. They are drawn from numbers of their own, after all other finds, so no older find moved. The bough stays when the caps are taken. Other way: caps under real trees only; then the nearest would have been several minutes from some homes.

**2027-01-02, the great oak is a place.** In the Greatwood, at 2030 m west and 1285 m north of the middle, stands one oak of 27 m with a
hollow trunk, arched roots with a way through below them for somebody a hand high, a cellar between two roots and an old stump: three
kinds of room for a workshop. One new brook springs above it, runs along its level ground 17 m from the trunk and falls 15 m to the river.
`stand_oak` puts both into the finished map, after all else is laid out: so no place, road, chest, find or tree elsewhere moves, and what
counts finds by their number still fits. Only the land within 30 m of the trunk and along the brook changes, by 3.5 m at most. The
nearest thing of the map stands 66 m from the brook. A world saved on the map before loads and goes on with every byte the same; what
somebody had built where the brook now runs stays at its old height. Not taken: a brook in `brooks`, which would draw every later number at
random anew. What stops a body and what is seen come from the same lines (`world/great_oak.py`).

**2027-01-02, turf for a small eye.** Turf is a mat for an eye at 1.7 m; from a hand above the ground it was a green wall. In a world where
players are small other pieces take its place (`SMALL` in `plants.py`): single blades with a crease and a point, a few to a tuft, with room
to walk between, and a third fewer triangles. Grass keeps 90 cm away from what small players build. In all other worlds nothing changes.

2027-01-02: Carts wear tracks: patches of 2 m, only on the cart's own team ground or a road of the land, so no one can draw a way to another's home. Patches off the road are told only to the team that owns them. They grow over in hours of play, ten times faster in rain, and no rule reads them. Foot contact, dust and traces of work are left to the drawing side, which can work them out without saving anything.

2027-01-02: Rivers run low, as usual or high. It follows from the weather alone, so everyone sees the same and nothing is saved. Low (a summer without rain) gives water wheels three quarters, high (much rain of late) a little more; never nothing, and no route closes.

**2027-01-02, one land, two scales.** A land has a whole number `scale`: how many steps of `Pos` make one millimetre of the landscape. Today's worlds and every expedition have 1, where nothing changes. At more, the land, its water, plants, rocks, roads and places, and everybody who is as large as the land (tall players, animals, villagers, guards) grow in steps, while everything built keeps its numbers: one step is then a millimetre as a small builder measures it. `Map::at_scale` makes the finer land from the same pack; the pack file is unchanged. Heights are worked out at the finer step, so a small body walks on slopes and not on stairs. Mines under homes are built things: only the place of their mouth and the height of the land there follow the scale. Walking, riding and fighting take a factor, the steps in one millimetre of the body that moves, and count in that body's own millimetres, so balance numbers hold for both sizes. The scale is at most 16, which keeps the largest land within the numbers.

**2027-01-02, first goods for who is a hand high.** Ten metres of landscape are half a minute's walk for a small builder, so each of the five homes now has wood, stone, flax and water within 10 m, and nobody gets richer by it: the two nearest finds of branches and of stones of each home moved in (they keep their number, which is what saves count), two tufts of flax are new and grow back in 45 minutes, and a hollow with dew gives water and no goods. Flax tufts give raw flax, two at a time. Each home also has two different small meals (mushrooms, berries, nuts, a nest) within 35 m, about two minutes for a small builder: where fewer grow, the nearest find of another kind moved to 26 to 30 m. A spring is a spot of the pack (`Map::spring`), not water of the land: real water there would have cut into the start yards.

**2027-01-02, the landscape carries buildings.** Blocks of the map only stopped bodies, so nothing could stand on the great oak's stump. A block of the kind `ledge` now carries what players build and is not built through. It is a question of its own (`Ground::bearing`) and not part of `floor`, because bodies find their feet with `floor` and would have climbed every wall. Old maps have no such blocks, so nothing changes there.

**2027-01-02, places to build near the Greatwood's home.** A fallen trunk (a hollow street with a flat back), an old wall with a passage inside and a wide top, steps of bracket fungus up the oak's stump, and a saw shed on the oak brook with a jammed wheel, a spare takeoff and the old race as a street of timber. They are landmarks for who is tall and rooms for who is small. Their heights come in three classes for a small body, with nothing between: a step up to 4 cm, a lip of 5 to 9 cm to jump, a wall from 12.5 cm; a check holds every piece to it and walks a small body to each floor. What is seen is drawn from the very pieces that stop a body. They are stamped into the finished map as the oak was, so no other place, find or chest changes its number. The shed can't be worked yet: that is a rule and comes with its own change.

**2027-01-02, the Iron Hills' ridge.** 140 m west of the home a dark ridge is split to the ground, with a furnace under an arch in front, red spoil tipped in terraces, and a gravity incline with two carts and a drum. For somebody small there is a warm flue through the furnace's stonework with a sweeper's platform, and up the incline (it is the stair) the flat top of the east half: far more room than any other such place, and high, so that a windmill there has wind and everything it needs must be carried up. Working the incline and the counterweight is a rule and comes with its own change; the way round it is the plain ground.

**2027-01-02, Stonevale's viaduct.** By the pale quarry face 140 m west of the home a viaduct ends in the air over a span that was never built. For somebody small a stair runs up inside its buttress to the long deck, and a roofed cistern under the middle arch still holds water to drink. A roofed bay for unloading and a paved way round stand by it. The stone bypass and hoist work as rules later; the way without them is the plain ground.

**2027-01-02, Dyers' Meadow and Tar Marsh.** In Dyers' Meadow three terraces with their drying frames stand over a millpond with water to drink, a hollow reel shaft lies over a damp channel and a shed has a dry loft under its eaves. In Tar Marsh a causeway with lanterns runs past black pools, a sealed pitch barrel stands on trestles, and under the planks a barge landing is hidden from anybody who is tall. Both are about 140 to 165 m from their home. Raising the frames, lighting the chain of lanterns and moving freight by barge are rules for later; without them people go over land. With these every region has its place.

**2027-01-02, traces of the first mill.** Beside each of the thirty stopped clocks, three to six metres off its point, stands one thing for a tall eye (a measure, a bell frame, a water line, hung cloth or a drawn gate) with something fine at its foot for a small one (saw cuts, a sheared key, a stepped lid, a loom card, stained pegs or a tally) and the district's stamp: nested wedge in the Iron Hills, broken border in Stonevale, divided wheel in Dyers' Meadow, paired axle in Tar Marsh, hanging drop in Greatwood. The five named clocks have pairs of their own. Nothing on screen says anything. The clue by sound at the five is not built: it belongs with sound.

**2027-01-02, a tree is one yield, its trunk is sawn up, and ground that stays public.** A tree holds its pieces by sort and size, the same for small and tall, and no trunk goes into the bag when it falls: what used to be the felling bonus lies in the trunk and is sawn off. Where the land is larger than what is built on it, trees are landmarks: nothing is built into one, and its stump stays solid under a workshop as dead support that gives nothing. At scale 1 (old worlds and expeditions) building clears them as before. Nobody owns a tree, rock or bush; a team's claim is about its machines only, so a second team can always fell beside a first one's workshop. Road, water and what stands from the start are public ground; floor pieces over water, or over a road with headroom, are a bridge and hide nothing.

**2027-01-02, private lands.** A variant draws its hills, crags, villages, small places, plants and finds from `plan seed + 100003 x variant`; the rim, the start yard and all that the plan fixes (roads, home sites, deposits, waters) stay. Each place draws its own numbers, so one that moves moves no other. Deposits, brooks and village choices from several prepared sites are not varied yet. A variant whose build or map checks fail is not repaired but left out of the shelf: about two in three pass. The shelf starts with 1, 2, 5, 9, 10, 11, 12 and 14.
2027-01-02: What a felled tree or broken rock gives goes with its size on the map: the number in the content is for its usual size, and one grown half again as high gives half again as much. Bushes give what they gave. Birch and pine make planks and charcoal by hand, as oak does.

**2027-01-02, rules on a finer land.** Every distance and speed in the rules is read as what it measures. Between built things (belts, signals, cranes, upkeep stores) it keeps its number. Of the land, of wild things and of tall bodies (sight, noise, herds, villages, smoke, rivers, places the content names, such as clocks) it is multiplied by the scale. A reach of a player (hand, build, jumps of gear, steps of the body) follows that player's own size. A fault from this rule shows at scale 12 only, so tests for a rule of the land belong at both scales.

**2027-01-02, changing size.** One Millcap Bite from the bag makes small; `Grow` makes full size again, free, where a full body is clear of everything, and else names the nearest clear place. Neither in a saddle, hauling, on the ground or within `size_calm_s` (10) of a blow. At scale 1 nothing is refused for size. What raiders do to others is ruled with the raids.

**2027-01-02, wells are drunk over the rim.** A hand reaches 1.2 m as its body measures it, and the middle of a walled well was farther than that for both sizes without a jump, and out of the small's reach with one. The water's spot lies on the rim now, and the town's well moved out from under the great clock's old foundations.

**2027-01-02, the first underground room is built, not dug.** The land stores one height, so the dry workshop under the quarry arch is a roofed room of blocks on level ground, one by each home, low enough that only the small enter. Chambers below the land and digging wait until levels can be told apart by more than height.
