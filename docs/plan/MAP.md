# Project map

Short on purpose. Look here before searching; fix it when it is wrong.

## Flow

The engine (`unreal/`, older `client/`) loads one library, `crates/client-lib`, and only draws and takes input. It talks
through `crates/client-core` to the server (`crates/server`), which holds one `crates/world`. The world changes only by
commands (`crates/api`), in fixed steps.

## Entry points

| What | Where |
|---|---|
| All fast checks | `tools/ci/check.py` (which crates may use which: `tools/ci/dependencies.toml`) |
| Budgets for tick, traffic, save, memory | `tools/budget/limits.json`; step `speed` of `check.py` against main, the whole test world in `.github/workflows/nightly.yml` |
| Commands and what they do | `crates/api/src/command.rs`, `crates/world/src/commands.rs` |
| Gear: weapons made by hand (`forge`), owned pieces, wear, loot, mending; crossing to other worlds | `crates/world/src/gear.rs`, `carried.rs`; lists for the ledger in `crates/server/src/rounds.rs` |
| Gear with parts fitted to it: traits, reactions, habits, springs, tool arm, flasks | design and packages [GEAR.md](GEAR.md); plates, habits, tools and scars `world/src/kit/keep.rs`; words and sum `crates/content/src/works.rs`, data `content/source/gear/`, commands `crates/api/src/gear/`, world `crates/world/src/kit/`, messages `crates/protocol/src/gear.rs`, told by `crates/server/src/gear_news.rs`, known to the client in `crates/client-core/src/gear.rs`; which pieces have springs `crates/content/src/springs.rs`, keys `crates/client-core/src/gear_hands.rs` |
| Brewed flasks and bombs: the team's recipes, the Blending Vat, throwing, clouds, traps | `crates/world/src/kit/brews.rs`, data `content/source/gear/brews.json` and `content/source/brews.json`, client `crates/client-core/src/flasks.rs`, screen `crates/menus/src/screens/vat.rs` with `crates/client-lib/src/vat.rs`, clouds drawn by `unreal/Make/effects_parts/{cloud,blaze}.hlsl` and `FFEffects` (look without Unreal: `preview.py OUT flasks`), tests `crates/world/tests/brews.rs` |
| Market prices and automatic Hall belt sales | `crates/economy` (numbers: `market.json`), `crates/world/src/market.rs` |
| Gathering while the key is held, and what ends it | client `crates/client-core/src/grasp.rs`, key in `hands.rs`; server `StopGathering` in `crates/world/src/commands.rs`, strokes `crates/players/src/lib.rs`; two players `crates/server/tests/woods.rs` |
| How a piece snaps to what stands (foundations, walls, roofs, stairs) | `crates/hands/src/snap.rs`, tests `crates/hands/tests/hands.rs`, two players `crates/server/tests/snapping.rs` |
| Feet under what hangs over uneven land, and why a place is too steep | sums `crates/building/src/footing.rs`; drawn by `crates/client-lib/src/feet.rs`, in the outline by `crates/client-core/src/feet.rs` and `DrawFooting` in `FFHands.cpp`; models `machine_foot`, `machine_post` in `assets/source/models/fine/pieces.py` |
| Raising machines and houses by hand, the Raising Crane | `crates/world/src/raising.rs`, `crates/building/src/outline.rs`, the hand in `crates/client-core/src/hands.rs`, numbers `raise_*` in `content/source/players.json`; what lifts along at something heavy is `help_at`. How it builds itself in the picture: `stands_up` in `crates/drawing/src/scene.rs`, `rises` in `unreal/Make/factory_parts/bake.py`, `motion.hlsl`; the outline: `M_Outline` in `unreal/Make/player.py`, `PutModels` in `FFHands.cpp` |
| The clockwork hound (follows, carries, fetches, growls) | rules `crates/world/src/clockhound.rs`, how it runs `crates/animals`, numbers `clock_hound_*` in animals.json, drawn by `DrawClockworks` in `FFAnimals.cpp` on the bones of `beast_clockhound.glb` (pack `people-1`) |
| Surplus goods become keepsakes (Keepsake House) | `crates/world/src/keepsakes.rs`, number `keepsake_worth`, field `gives_for_worth` of a machine |
| Mines under the homes: levels, shaft, veins, what can dig where; the cage | `crates/terrain/src/mine.rs`, `crates/world/src/mines.rs`, lines through the shaft `by_the_shaft` in `crates/building/src/lib.rs`, two players in `crates/world/tests/mines.rs` |
| Noisy factories: how far a site is heard, muffling, what the noise draws | `crates/world/src/noise.rs`, loudness in `content/source/build.py`, `crates/content/src/noise.rs` |
| Clockwork apprentice: learns a round of work by watching a player and repeats it | `crates/world/src/apprentice.rs` (rules), numbers `apprentice_*` in `content/source/players.json`, `crates/client-core/src/apprentices.rs` (where it is drawn), message 69, tests `crates/world/tests/apprentice.rs` and `crates/server/tests/apprentice.rs`; its body is `player_apprentice.glb` in the pack `people-1`, drawn by `unreal/Source/FFPeople` |
| Working a vein by hand: fire and water, the heart of a vein | `crates/world/src/veins.rs`, numbers `crack_*`, `fire_*`, `pocket_*` in `content/source/players.json` |
| Flood Gate (washing out soft veins) | `crates/world/src/veins.rs` (`flood`), numbers `wash_*`, `flood_*` |
| Log Slide and Log Boom (logs down a river) | `crates/world/src/river.rs`, the way of the water `down_river` in `crates/terrain/src/lib.rs`, floating logs `crates/client-core/src/floating.rs`, numbers `drift_*`, save section 53 |
| Mill Dam (one river for all its wheels) | `crates/world/src/dams.rs`, what a wheel gets `SiteChange::Flow` in `crates/factory`, ways of the water in `crates/terrain/src/lib.rs`, message 67, tests `crates/world/tests/dams.rs` and `crates/server/tests/dams.rs` |
| Felling trees, breaking rocks and picking bushes | `crates/world/src/woods.rs`, pieces per tree in `FELLED` and `WOODS` of `content/source/build.py`, numbers `felled_*` in `content/source/players.json`; bushes: `PICKED` there too, aimed at in `tree_at` of `crates/client-core/src/hands.rs`; trunks, stumps and public ground in `crates/terrain/src/trees.rs`; what the look meets and what an outline leans on in `crates/client-core/src/trees.rs`; how trees fall: `unreal/Source/FFWorld/Public/FFFall.h`, drawn by `FFFelled.cpp` |
| Third person: camera behind the own body, aim stays with the eyes | `crates/client-core/src/camera.rs` (never through walls or land), `ff_camera`; keys and the camera in `unreal/Source/FFPlayer`, the own body `AddSelf` in `FFPeople.cpp` |
| Bandages and other treatments | `crates/world/src/tend.rs`, `content/source/treatments.json`; treating a mate: `crates/world/src/nursing.rs`, `wounded_at` in `crates/client-core/src/hands.rs`, numbers `treat_mate_*` |
| Bleeding, broken limbs, limping, dizziness | `crates/world/src/wounds.rs` with its tests, numbers `wound_*` in `content/source/fights.json`; told by `health` in `crates/server/src/fights.rs`, walked by `Limp` in `crates/client-core/src/walker.rs`, shown by `wounds` and `darkens` in `crates/menus/src/screens/hud.rs` and `dizzy` in `crates/hands/src/eyes.rs` |
| What guild clocks, raids and hot neighbours give machines | `crates/world/src/aid.rs`, `crates/progress/src/clocks.rs` |
| Public works: goods in stages that villages want built, paid by the wharf | `crates/economy/works.json` and `src/works.rs`, `crates/world/src/works.rs` (save section 88), message 84 `Works`, screens get `ask: works` and `work_give`; test `crates/server/tests/works.rs` |
| Contract chains, regional freight and call honours | `crates/world/src/wharf.rs`, `crates/economy/market.json`, two clients in `crates/server/tests/wharf.rs` |
| Trading face to face with another team at a Market Hall | rules `crates/world/src/deals.rs` (save section 72), screen `menus/src/screens/deals.rs` (tab "Trade" of the team page), told by `Deals` messages in `crates/server/src/guest.rs`; tests `crates/world/tests/cheats.rs`, `crates/server/tests/deals.rs` |
| Trade contracts | `crates/economy/src/orders.rs` (numbers: `content/source/orders.json`), `crates/world/src/orders.rs`, screen `menus/src/screens/contract.rs` |
| The Millcap and its bite, which makes small | `FORAGE` and `HAND` in `content/source/build.py`, `content/source/recipes.txt`, find `millcaps` in `content/source/caches.json`; way from each start: `content/millcap_walk.py` |
| Trades, meals and drinks | `crates/world/src/folk.rs`, `content/source/trades.json` |
| Food and water: draining, hunger, drinking by hand, the Trencher Table | `crates/world/src/needs.rs`, numbers `needs_*` and `table_*` in `content/source/players.json`, amounts per meal in `trades.json`, tests `crates/world/tests/needs.rs`, two players `crates/server/tests/needs.rs` |
| Making by hand: the one screen (key `craft`, from the bag and every bench), progress during play | `crates/menus/src/screens/craft.rs` (`Held`: one after the other while the key is down), which benches are in reach `Client::bench_near`; what puts a weapon away by itself: `PlayerCommand::from_menu` |
| Making from the chests in reach | `crates/world/src/stores.rs` (`can_pay`, `pay`, `work_from_chests`), which chests `crates/building/src/stores.rs`, shown by `goods_in_reach` in `crates/client-core/src/stores.rs`; tests `crates/world/tests/stores.rs`, two players `crates/server/tests/by_hand.rs` |
| Skills learned by doing: a web of 92, how they grow, abilities, the skill key and page. How it hangs together: [SKILLS.md](SKILLS.md) | `crates/world/src/skills.rs`, `crates/world/src/grown.rs`, `crates/world/src/abilities.rs`, `content/source/skills.json`, `crates/screens/src/skills.rs`, `crates/menus/src/screens/skills.rs` |
| The road through the stages: the page, the team's goal, what stands for an unlock, pictures of the growing clock house | `crates/menus/src/screens/road.rs` and `stage.rs`, `crates/screens/src/road.rs`, `crates/world/src/aims.rs`, `like` in `content/source/charters.txt`, `assets/source/models/fine/clock_pictures.py` |
| Home trips | `crates/world/src/travel.rs`, `crates/trips` |
| Expedition rounds | `crates/world/src/round.rs`, `crates/expeditions` |
| Setting off from the game | `crates/menus/src/screens/gate.rs`, the use key in `crates/client-core/src/hands.rs`, two teams in `crates/server/tests/expedition.rs` and `crates/server/tests/destinations.rs` |

| What stands at the places of the big map, and their chests | `world/places_blocks.py`, `crates/world/src/caches.rs`, `content/source/caches.json`; drawn, lids too, by `unreal/Source/FFWorld/Private/FFBlocks.cpp` |
| The caves of the big map: plans of their passages, their rock and what is inside | `world/caves.py`; two players walk them in `crates/world/tests/caves.rs` |
| Models that stand in place of the boxes of places and yard | `world/specs.py` (what each must fit), `assets/source/models/fine/places/`; placed by `as_models` in `world/yard_blocks.py`, drawn by `FFBlocks.cpp` |
| Tools of the hands: what they can take without, with stone, iron and steel; how fast | `crates/world/src/tools.rs`, `Content::by_hand` in `crates/content/src/types.rs`, tables HARD, LOOSE and TOOLS in `content/source/build.py` (the gear's hatchet and pick are tools too, also once put on); hints in `FFHands.cpp`, meshes in the hand from `FFPeople.cpp` |
| Smaller places, things beside the roads, small finds ("forage"), Millcap patches | `world/small_places.py`, goods in `content/source/caches.json`, taken in `crates/world/src/caches.rs`, drawn by `FFBlocks.cpp` |
| Villagers by the hour, animals of the villages, birds | `unreal/Source/FFPeople/Private/`: `FFVillagers.h`, `FFAnimals.cpp` (`Settle`), `FFFlocks.h`; tests `unreal/Make/test_people.py` |
| What an import or a download may leave as it is | `unreal/Make/areas.py` (areas of `assets.py`, by what they read), `unreal/Make/factory_parts/kept.py` (factory), `tools/unreal/art.py` (packs of the branch `art`) |
| Chests on expeditions, what guards leave, old drawings | `crates/world/src/spoils.rs`, tables `crates/content/src/loot.rs`, numbers `content/source/loot.json`; spots `world/build_abbey.py` |
| The sparring guard at home | `crates/world/src/sparring.rs`, numbers in `content/source/expeditions.json` |
| Raiding and defence in the world: raids `crates/world/src/raids.rs`, sacks and key parts `raiders.rs`, tools `defences.rs`, wall stores `walls.rs`, what raiders do in another world `deeds.rs`, the clockwork guard and winding it up `watch.rs`, hidden cellars `cellars.rs`, the maker's marks on stolen goods `signs.rs` (what the screens show of them: `crates/client-lib/src/signs.rs`, `crates/menus/src/screens/signs.rs`), clockwork spiders `spiders.rs` (how one moves: `crawl` in `crates/players/src/walk.rs`; whose place is told: `tell` in `crates/server/src/guest.rs`; screens `crates/client-lib/src/spider.rs`, `crates/menus/src/screens/spider.rs`; Unreal stand-ins `FFSpiders`; tests `spiders.rs` in `crates/world/tests` and `crates/server/tests`), the strays of the night `strays.rs`, wolves and the charging boar `beasts.rs` (tests `crates/world/tests/beasts.rs`), the hounds of a kennel `hounds.rs` (tests in `crates/world/tests/raids.rs`), where somebody wakes `waking.rs` (screen `crates/menus/src/screens/fallen.rs`), the report `reports.rs`, what each player is told while it goes on `raid_sight.rs` (screen: `crates/client-lib/src/raid.rs`, `crates/menus/src/screens/raid_hud.rs`) | rules in `crates/raids`, numbers in `content/source/raids.json`. The coming rules without raid hours, not joined to the world yet: `crates/raids/src/incidents/` |
| The rising water of the salt mine | `crates/world/src/floods.rs`, how high it stands `crates/terrain/src/flood.rs`, its places `salt_mine` in `world/abbey/export.py` |
| The king's wagons on the king's road | `crates/world/src/wagons.rs`, what is on them `content/source/loot.json`, their way `wagon_way` in `world/build_extraction.py` |
| Expedition guards (kinds, senses, calling, falling back) | `crates/world/src/guards.rs`, how they walk round things `ways.rs`, numbers in `content/source/expeditions.json` |
| Danger that rises with what a group has found, and the hunters it sends | `crates/world/src/danger.rs`, shown by `crates/menus/src/screens/hud.rs` |
| Old machines that give plans (blueprint hunting) | `crates/world/src/blueprints.rs`, `Map::old_machines`, HUD in `crates/menus/src/screens/hud.rs` |
| Two-player ledger crossing | `crates/crossing-tests/tests/crossing.rs` (set `FF_ABBEY` to the generated pack) |
| Bedded fields, Stock Pen produce and Copper Kitchen | `content/source/recipes.txt`, `trades.json`, ground, neighbours and seed in `crates/factory/src/fields.rs`, who stands beside whom in `crates/world/src/aid.rs`, shown in `crates/menus/src/screens/machine.rs`, tracks in `crates/world/src/wild.rs`, two-player tests in `crates/server/tests/workshops.rs` |
| How animals look and move | `unreal/Source/FFPeople/Private/`: `FFBeast.cpp` (bones, gaits, feet), `FFAnimals.cpp` (which does what; horses come through `FFLink/Public/FFHorses.h`); tests `unreal/Make/people_test/beasts.cpp` |
| Game to hunt | `crates/animals/src/wild.rs`, `crates/world/src/wild.rs` (numbers: `wild_...` in `content/source/animals.json`) |
| Geese, goats and stags of one country | `LOCAL_HERDS` in `crates/world/src/wild.rs`, the stag's charge in `crates/world/src/beasts.rs`, numbers `wild_goose_*`, `wild_goat_*`, `wild_stag_*`, `stag_*`, tests `crates/world/tests/locals.rs`; flight in `FFBeast.cpp` (`Spread`) |
| Steam wagon | driven like a horse (`crates/animals/src/lib.rs`, fire and fuel in `step`), numbers `steam_wagon_*` in `content/source/animals.json`, fuels in `content/source/build.py`, model in `assets/source/models/fine/steam_wagon/` (game files `steam_wagon*` beside the machines', over the stand-in in `standin.py`), two players in `crates/world/tests/steam_wagon.rs` |
| Two sizes in the picture: land and builders | how large each player is `crates/client-core/src/sizes.rs`; places of the two lists `crates/client-lib/src/places.rs`, which thing is in which `of_land` in `draw.rs`; drawn by the two `FFFSizedView` of `FFFactory`; steps to Unreal only in `unreal/Source/FFLink/Public/FFPlace.h`, tested by `unreal/Tests/place.cpp` |
| Skiff, River Barge, Rail Cart | models in `assets/source/models/fine/skiff`, `boat`, `rail_cart` (hulls and covers shared in `fine/parts/craft.py`), game files beside the machines', over the stand-ins in `standin.py`; moved by `crates/drawing/src/moving.rs`, oars held by `OarAt` in `unreal/Source/FFPeople/Private/FFPersonPose.cpp` |
| Airship | flies as a mount (`fly` in `crates/animals/src/gait.rs`; no-fly and no getting off aloft in `crates/world/src/mounts.rs`), numbers `airship_*` in `content/source/animals.json`, model in `assets/source/models/fine/airship/` (game files `airship*` beside the machines', over the stand-in in `standin.py`), tests `crates/world/tests/airship.rs`, film `unreal/Data/airship.json` |
| Horse breeding | rules `crates/world/src/breeding.rs`, what is inherited `crates/animals/src/blood.rs`, numbers `breed_...` in `content/source/animals.json`, two-player tests `crates/world/tests/breeding.rs` |
| "While you were away" and the season contests after the great clock | `crates/world/src/seasons.rs` (numbers `away_*`, `contest_*`, save section 71), prizes are recipe drawings (`find_*`), tests `crates/world/tests/contests.rs` |
| Seasons (what they are and change) | `crates/content/src/season.rs`, numbers `season_*` in `content/source/factory.json`; the look of the land: `unreal/Make/brook.py` (colours in `land_numbers.py`), set by `FFLand` |
| What each country is good for, windmills on the hills | `content/source/regions.json`, `Land::country_of` in `crates/terrain/src/land.rs`, `crates/world/src/aid.rs`, build card `crates/menus/src/screens/build.rs` |
| Goods that ripen in one country only, the Weathering Yard | model `assets/source/models/fine/weathering_yard`, looks `crates/client-lib/src/looks.rs`; `RIPENS` in `content/source/build.py`, `ripens_here` in `crates/world/src/commands.rs`, `works_at` in `crates/screens/src/catalogue.rs`; test `crates/world/tests/clocks.rs` |
| Trees that a storm takes in the Greatwood, rockfall in the Iron Hills | rules `crates/world/src/falls.rs`, chutes `crates/terrain/src/chute.rs`, numbers `windfall_*` and `rockfall_*` in `content/source/players.json`; each rock for the eye `crates/client-lib/src/rocks.rs`, drawn by `unreal/Source/FFWorld/Private/FFRocks.cpp`; test `crates/world/tests/falls.rs` |
| How high the rivers run (low, usual, high) | `crates/weather/src/river.rs`, what the water wheels get `World::water_at` in `crates/world/src/dams.rs`, numbers `river_*`, for the eye `FfWeather.river` |
| Tracks that carts wear | rules `crates/world/src/tracks.rs`, numbers `track_*` in `content/source/players.json`, who is told `TracksTold` in `crates/server/src/guest.rs`, for the eye `ff_tracks` (not drawn yet), save section 87; tests in `crates/world/tests/carts.rs` and `crates/server/tests/tracks.rs` |
| Grass fire in the Dyers' Meadow | rules `crates/world/src/fires.rs`, numbers `grass_fire_*` in `content/source/players.json`; who is told `BurntTold` in `crates/server/src/guest.rs`; for the eye `ff_burnt`, drawn by `unreal/Source/FFWorld/Private/FFFire.cpp` (soot on the ground: `BLEND` in `unreal/Make/brook.py`); tests `crates/world/tests/fires.rs`, `crates/server/tests/grass_fire.rs` |
| Lost flock (Stonevale) and wild horses (Dyers' Meadow) | rules `crates/world/src/flocks.rs`, kinds and walking home `crates/animals/src/wild.rs`, a tamed horse `blood.rs`; numbers `flock_*`, `wild_horse_*` in `content/source/animals.json`; use key `Use::Lead`, `Use::Tame` in `crates/client-core/src/hands.rs`; tests `crates/world/tests/flocks.rs`, `crates/server/tests/flocks.rs`. A new kind of game raises `ff_api::GAME_KINDS` |
| The leading team turns the world's hour | the sky `crates/weather/src/turned.rs` (never ask `ff_weather::at` in the world or client: `World::sky`, `client-lib/src/weather.rs::turned`), rules `crates/world/src/hour.rs`, numbers `hour_*` in `content/source/players.json`; tests `hour.rs` in `crates/world/tests` and `crates/server/tests` |
| The great clock: what stands, its picture, its model | `crates/progress` `great_clock`, `crates/client-lib/src/clock.rs`, `unreal/Make/factory_parts/clock.py` (foundations: `crates/terrain`) |
| Seen from far: the clock sign over each team's home, everybody's tall buildings | what is told `skyline` in `crates/server/src/guest.rs` (`TALL_MM`), drawn by `crates/client-lib/src/far.rs`, sign models `sign` in `unreal/Make/factory_parts/clock.py`, map `clocks` in `crates/menus/src/screens/map.rs`; two teams in `crates/server/tests/great_clock.rs` |
| Guilds: ten of them with 150 master works, a second guild, lending a hand | rules `crates/world/src/guilds.rs`, what a member has `crates/content/src/craft.rs`, numbers `content/source/guilds.json` and `guild_works.txt`, prices `content/works.py`, page `crates/menus/src/screens/guild.rs`, how it hangs together `docs/plan/CALLINGS.md` |
| Finding ore: veins that a team has to find, dowsing rods, rings on the map, lodes deep down | rules `crates/world/src/ground.rs`, numbers `dowse_*` in `content/source/players.json`, `SEEN`, `LODES` and the rods in `content/source/build.py`, page `crates/menus/src/screens/map.rs`, how it hangs together `docs/plan/GROUND.md` |
| Tools of parts: 19 heads, 11 metals, 7 hafts, 7 bindings | rules `crates/world/src/tools.rs` and `kit/craft.rs`, what a make does `crates/content/src/tools.rs`, numbers `content/source/gear/tools.json`, page `crates/menus/src/screens/toolbench.rs`, shapes and pictures `assets/source/models/fine/tool_parts.py`, in the hand `unreal/Source/FFPeople/Private/FFTools.cpp`, how it hangs together and how to add a part `docs/plan/TOOLS.md` |
| Refining machines in seven lines | `content/source/refining.json`, `crates/content/src/craft.rs`, `World::refine` in `crates/world/src/guilds.rs`, page `crates/menus/src/screens/refine.rs` |
| Goods the villages make for a small team | `crates/world/src/village.rs` (numbers: `village_*` in `content/source/team_sizes.json`; what they make and how fast: `village_recipe` and `village_rate` in `crates/content/src/types.rs`), screen `menus/src/screens/village.rs`, answers `crates/client-lib/src/village.rs` |
| What stands of a kind, what is joined to what | `crates/building/src/ways.rs`; use it instead of `building.all()` in anything that runs every tick. Where each team has something, for its map: `marks.rs` |
| What a team has seen with its own eyes (traces at the stopped clocks, season it last saw a place) | `crates/world/src/traces.rs`, called once a second from `marks.rs`; told to the team as `ServerMessage::Discoveries`; client `clocks_seen`, `places_seen` |
| What belongs to one workshop, its ground, what it keeps from other teams | `crates/building/src/workshop.rs`; not yet asked by `crates/world/src/sites.rs`. The skin of a Hedgeweaver over it, as a field of heights, with the way out: `crates/building/src/cover.rs`; tests of both in `crates/building/tests/workshop.rs` |
| Factory simulation | `crates/factory/src/` (slow reference for tests: `tests/common/slow.rs`; what a thing made, sent and received lately: `Factory::counted`, `tally.rs`) |
| Own world, invitations, joining from the menu | `crates/client-lib/src/lobby.rs`, `crates/screens/src/start.rs` (the invitation), `crates/client-core/src/online.rs` (`Address`) |
| What a machine page says to do when it stands or gets too little | `crates/client-lib/src/steps.rs` (next steps), flows a minute `flows` in `crates/screens/src/answers.rs`, side `Flow` in `crates/menus/src/screens/machine.rs` |
| Friends while the world runs: who may come in, sending out, the router | `crates/server/src/owner.rs`, `crates/client-lib/src/host.rs`, `router.rs`, page `crates/menus/src/screens/friends.rs`; tests `crates/server/tests/owner.rs`, `crates/client-lib/tests/lobby.rs` |
| Friends through Steam: the way Steam carries the game, joining from the friends list | `crates/client-core/src/tunnel.rs` (a socket per friend), `ff_tunnel_*` and `ff_start_join` in `crates/client-lib`, the only calls of Steam in `unreal/Source/FFLink/Private/FFSteam.cpp`; app number `[FFSteam]` in `unreal/Config/DefaultGame.ini`; test `crates/client-lib/tests/steam.rs` |
| Putting the game on Steam (nothing published) | `tools/steam/` |
| Voices of players and gestures | `crates/voice` (sound to pieces and back), `crates/server/src/voice.rs` (who hears whom), `crates/client-lib/src/sound/voices.rs`, `crates/sound/src/lanes.rs`, `unreal/Source/FFSound/Private/FFMicrophone.cpp`, `crates/protocol/src/doing.rs` (gestures) |
| Voices of players and gestures | `crates/voice` (sound to pieces and back), `crates/server/src/voice.rs` (who hears whom), `crates/client-lib/src/sound/voices.rs`, `crates/sound/src/lanes.rs`, `unreal/Source/FFSound/Private/FFMicrophone.cpp`, `crates/protocol/src/doing.rs` (gestures). Choice of microphone and speakers: cvars `ff.Microphone`, `ff.Speaker`, `ff.MicTest` in `FFSound.cpp`, rows in `crates/menus/src/screens/settings.rs` |
| Lobby: matching across worlds, `ff-lobby` program | `crates/lobby/src/` (messages `crates/protocol/src/lobby.rs`) |
| Raids between two servers, the server's side | `crates/server/src/abroad.rs`, `matchmaking.rs`; test `crates/server/tests/other_worlds.rs` |
| A server that stays on by itself, ready to hand out | `crates/server/src/keep.rs` (`ff-server keep FOLDER`), `tools/server/` (`pack.py` makes the package, `README.txt` is for whoever runs it); test `a_kept_server_comes_back` in `crates/server/tests/program.rs` |
| Two houses behind real router software, does a friend get in | `tools/netsim/two_houses.py` (Linux, root), with `one_of_two_houses` in `crates/client-lib/tests/lobby.rs`; the asking is `crates/client-lib/src/router.rs` |
| Messages and their version | `crates/protocol/src/` |
| Team chat and pointing | `crates/server/src/talk.rs`, `crates/menus/src/screens/chat.rs`, signs over the world in `screens/hud.rs` |
| Strangers: muting (kept in `muted.txt`), `/report`, names that nobody gets | `crates/client-core/src/voices.rs`, `say` in `crates/client-lib/src/real.rs`, `crates/server/src/reports.rs`, `names.rs`; test `crates/server/tests/reports.rs` |
| Errors: panics noted in `errors.txt`, handed to the engine's log, copied by the player (settings, "Copy error report") | `crates/client-lib/src/crash.rs`, `ff_error_take`; `Next::Report` in `crates/menus/src/lib.rs` |
| Server program | `crates/server/src/program.rs`, `server.rs` |
| Shared rounds on the live server (gate availability, team admission, ledger, crossing) | `crates/server/src/rounds.rs`, one world each: `place.rs`; the ledger on its own thread: `clerk.rs`; test `crates/server/tests/expedition.rs` |
| How play feels on bad lines and slow disks (dead lines, rejoining, trips, traffic) | `crates/server/tests/feel.rs`, `crates/server/tests/slow_disk.rs`, `crates/server/tests/waits/`; lines of the tests: `crates/net/src/clockwork.rs`; their time of day: `with_its_own_day` in `crates/server/tests/common/clocked.rs` (without it a run on a bad line depends on how busy the machine is) |
| Private home: one team, invite only, no raids | `is_private` in `crates/server/src/game.rs` (save section 82), `Options::private`; tests `crates/server/tests/private_home.rs` |
| Saves: writing, recovery, older saves to go back to | `crates/save/src/store.rs` (explained at its top), upgrades `upgrade.rs`, kept old worlds `tests/saves/`, what the content must keep `tools/ci/old_worlds.py`; the player's list of worlds, "Rescue the world" and "Older saves": `crates/client-lib/src/lobby.rs` |
| Shape of the skin that hides a workshop, from its heights | `unreal/Source/FFLook/Public/FFSkinShape.h`, test `unreal/Tests/skin.cpp` (run by `Make/test_sky.py`) |
| What the game itself computes for a picture in a very large factory, measured | `crates/client-lib/tests/large.rs` (by hand, in release) |
| C interface for engines | `crates/client-core/include/ff_client.h`, `src/c.rs` |
| Everything with a key, for a controller (hold View) | `crates/menus/src/screens/pages.rs`, the holding in `AFFPlayerController::PlayerTick` |
| Which pages have keys, and their tabs | `crates/menus/src/screens/rail.rs` |
| The quick slots: tools, weapons and buildings on the number keys | drawn, dragged onto and chosen in `crates/menus/src/screens/quick.rs` (`Menus::use_slot`), kept by the engine in `AFFHands::ReadBar`/`Lay`; the tool that waits in the hand: `ClientMessage::Holds`, `Doings::holds` in `crates/server/src/doing.rs` |
| Windows over the running game (bag, chest, crafting, building) | `Kit::beside` (things at the left, the chosen one at the right) and `Kit::over` in `crates/menus/src/kit.rs`; whole pages are `Kit::window` |
| Things that put themselves together in the menus | `crates/menus/src/pieces.rs`, cut by `assets/source/models/fine/menu_parts.py` into `crates/menus/art/parts` |
| What can be done with a thing in the bag, what is being made by hand | `crates/menus/src/screens/actions.rs`, `making` in `screens/craft.rs` (counted in `lib.rs` from the `crafted` news; the server tells no queue) |
| Recipe book: what makes and uses a thing | `crates/menus/src/screens/book.rs`, a tab of the planner; answered by `book` in `crates/screens/src/answers.rs` |
| Up-time, force graph; achievements | `crates/menus/src/record.rs`, `crates/screens/src/awards.rs`, both shown in the notebook |
| Everything that has a look, with its states and what is missing | `tools/inventory/assets.py` (a table made from the content, the world and the finished models) |
| Credits | `crates/menus/src/screens/settings.rs` (`CREDITS`); the code of others and free assets in `crates/menus/text/third_party.txt`, written by `tools/credits/third_party.py` (run it after `Cargo.lock` or an asset list changes) |
| "Really?" before leaving or the main menu | `crates/menus/src/screens/leave.rs` |
| What a controller changes on the screens (button names, prompts, letters) | `crates/menus/src/screens/pad.rs`, `pad_button` in `lib.rs`; which button does what is in `FFKeys.cpp` (usual ones also in `pad.rs`), changed on the settings page, carried out by `PadDown`/`PadPressed` in `FFPlayerController.cpp`, device watch and right stick in `SFFMenus.cpp` |
| Photo mode | `SetPhoto` in `unreal/Source/FFPlayer/Private/FFPlayerController.cpp` |
| Made only at a bench | `at_its_bench` in `crates/world/src/abbey.rs`, `AT` in `content/source/build.py` |
| Order of the bag and chests | `Arrange` in `crates/world/src/commands.rs`, `Bag::arrange`, `SiteChange::Arrange` in `crates/factory`; test `crates/server/tests/chests.rs` |
| Limits on what a store takes | `PlayerCommand::SetStoreLimit`, `SiteChange::SetStoreLimit`, `Store::limits` in `crates/factory/src/node.rs`, wish `limit` in `crates/client-lib/src/real.rs` (no page shows it yet); two players: `crates/server/tests/chests.rs` |
| Splitting a stack of the bag, laying things down | `Bag::split`, `drop_from_bag` in `crates/world/src/parcels.rs` (at home a parcel of the team), `drop_items` in `round.rs` (expedition) |
| Subtitles | the ear keeps what was heard (`Ear::take_heard`), words `news.caption_<sound>` in `crates/menus/text/news.json` |
| Pictures in the menus, and the player's figure | `assets/source/models/fine/menu_pictures.py` and `figure_pictures.py`, shown by `crates/menus/src/look.rs` and `figure.rs` |
| How a player chose to look | `Look` in `crates/api/src/command.rs`; chosen in `crates/menus/src/screens/character.rs`; on the body `unreal/Source/FFPeople/Private/FFLook.h` and `AFFPeople::Dress` |
| Bodies, own arms, eyes and steps at both sizes | `unreal/Source/FFPeople/Private/FFSize.h`, `UFFEyes` in `unreal/Source/FFPlayer/Public/FFBody.h`, `crates/hands/src/eyes.rs`, `crates/sound/src/ear.rs`; tests `unreal/Make/people_test/run.cpp` (`sizes`), routes to film `FFRoutes.h` |
| News during play: raids, alarms, comings and goings | picked in `crates/client-lib/src/news.rs`, shown by `crates/menus/src/screens/news.rs`, words in `text/news.json`. Also rare finds, great events and traps |
| Team page | `crates/menus/src/screens/team.rs`, told by `team_here` in `crates/client-lib/src/real.rs` |
| Copy, undo, blueprints | `crates/hands` (`section.rs`, `blueprint.rs`), `crates/client-core/src/work.rs`, kept by `crates/client-lib/src/shelf.rs`, screen in `crates/menus` |
| Ways round walls and buildings for what walks by itself | `crates/animals/src/way.rs` (stairs and floors: `way/climb.rs`); wild game `animals/src/wild.rs` |
| Power: how a network is weighed, shafts that slip (lines and rings, `slip.rs`), one answer for a power page | `crates/factory/src/power.rs`, `slip.rs`, `network.rs`; ask `network` in `crates/client-lib/src/glance.rs`; two players: `both_read_how_the_shafts_stand` in `crates/client-lib/tests/two_players.rs` |
| Belts and shafts that come along by themselves, copies pulled into rows | `crates/hands/src/join.rs`, `repeated` in `tool.rs` |
| Materials for a plan out of a chest (use key) | `fetches` in `crates/client-core/src/hands.rs` |
| Junction into a belt, a whole line anew, a sample's settings | `crates/hands/src/onto.rs`, undone in `crates/client-core/src/work.rs` |
| Moving what stands, one belt for a whole row | `crates/hands/src/moving.rs`, `along_the_row` in `tool.rs`, carried out by `crates/client-core/src/work.rs` |
| The see-through preview | `PutModels` in `unreal/Source/FFPlayer/Private/FFHands.cpp`, `M_Ghost` in `unreal/Make/player.py` |
| Why something stands still, back to the first cause | `crates/factory/src/why.rs`, told by `crates/client-lib/src/glance.rs`, shown by `crates/menus/src/screens/glance.rs` |
| The page of the whole factory: what is short, what is stuck and why (F3) | worked out by `Survey` in `crates/factory/src/why.rs`, asked and sent by `crates/server/src/overview.rs`, page `crates/menus/src/screens/overview.rs`; two players: `both_read_where_the_trouble_begins` in `crates/client-lib/tests/two_players.rs` |
| Factory logic: levers, watchers, signal gates and their ropes | rules `crates/factory/src/signals.rs`, wishes `wire` in `crates/world/src/commands.rs`, window `crates/client-lib/src/signals.rs` and `signal` in `crates/menus/src/screens/machine.rs`, pieces `signaller` (stand-in) and `signal_rope` in `unreal/Make/factory_parts/standin.py`, finished models of the three posts in `assets/source/models/fine/signals/` (built by `pieces.py`); ropes in the world: `ropes` in `crates/client-core/src/near.rs` and `crates/client-lib/src/draw.rs`, in copies and blueprints `crates/hands` (`Rope`), tied again by `client-core/src/work.rs`; tests `crates/factory/tests/signals.rs`, two players: `crates/server/tests/signals.rs`, `crates/client-lib/tests/ropes.rs` |
| Horse carts, rail carts, barges and finding their way | `crates/animals/src/carts.rs`, `crates/world/src/carts.rs` |
| Sword fights online | `crates/server/src/fights.rs`, `crates/client-core/src/fights.rs`, `crates/protocol/src/fight.rs` |
| How moving and fighting feel | `crates/client-core/src/feel.rs`, `unreal/Source/FFPlayer/Public/FFAim.h`, `FFPeople/Private/FFHitStop.h`, `FFCombat/Private/FFBlows.cpp`; test `unreal/Tests/feel.cpp` |
| Tool arm on the back | `unreal/Source/FFPeople/Private/`: `FFToolArm.h` (how it folds, reaches, throws its hook, grabs and drills), `FFToolArms.cpp` (its pieces, on others and before the own eyes), `ArmOf` in `FFDoings.h` (the fields `arm`, `arm_does`, `arm_at`, `arm_carries`); test `unreal/Make/people_test/run.cpp` |
| Plates that come off armour | `unreal/Source/FFPeople/Private/`: `FFShed.h` (what comes off when, how it falls), `FFPlates.cpp`; the material `worn` in `unreal/Make/people.py`; test `unreal/Make/people_test/run.cpp` |
| What a fighter sees on the screen (ring, breath, blows) | `crates/menus/src/screens/fight.rs`, told each picture by `Door::fight` in `crates/client-lib/src/c.rs` |
| Game data | edit `content/source/`, then `python3 content/source/build.py` writes `content/data/` |
| The start of a real game, played by two on the real land | `crates/server/tests/whole_game.rs` (GitHub plays it on the real map after every change that can affect it; by hand it needs the map pack: `FF_MAP`) |
| What stands on a land from the start, drawn | `ff_buildings` in `ff_client.h`, `unreal/Source/FFWorld/Private/FFBlocks.cpp`; anew after each crossing |
| Which land a game from the main menu gets | `unreal/Data/Made/world.ffmap` (put there by `make.py library`), else a small made-up one: `FFLinkSubsystem.cpp` |
| Very rare finds | `crates/world/src/finds.rs`, numbers in `content/source/world_finds.json`; HUD `crates/menus/src/screens/hud.rs`, Unreal stand-ins `FFFinds` |
| What each guild saves, and that none is best all game long | `content/guilds.py` |
| Hours per stage, dead ends, enough ore | `tools/content-checker` (limits: `assumptions.json`), `content/supply.py`; all content checks: `sh content/check_all.sh python3` |
| Great fair, plague, siege, tidewheel and sky weavers | `crates/world/src/calls.rs`, numbers and kinds in `content/source/world_finds.json` (`calls`); HUD `hud.rs`, signs in the world `rare_signs` in `crates/client-lib/src/real.rs`, Unreal stand-ins `FFFinds` |
| Unreal build | `unreal/make.py`, assets from `unreal/Make/` |
| Scripted films of the game | `unreal/make.py`: `act` has no server (no weapons, guards or animals that fight), `play --script=` starts a real world |
| Free local model that writes tests overnight | `tools/local-ai/` (start in its README) |
| Land and maps | `world/build_map.py`, `crates/terrain`; solid things at the team start: `world/yard_blocks.py`; 2 km packs: `world/build_extraction.py --packs-only`, mine chambers: `world/abbey/export.py` |
| Knockdown, run-in, hold on the feet and on the ground | `crates/combat/src/hold.rs`, `on_ground` and `duck` in `strike.rs`, kicks and the shove in `kick.rs`; numbers `fight_ground_*`, `fight_hold_*`, `fight_punch_*`, `fight_duck_*`, `fight_kick_*` in `content/source/fights.json` |
| The fallen trunk, the old wall, the stump's steps, the saw shed by the oak brook, the Iron Hills' ridge, Stonevale's viaduct, the dyers' terraces, the tar landing | pieces `world/marks.py` (what stops a body and what is seen), models `world/unreal/marks_look.py`, places `marks` in `world/shaped.json`, put in by `stand_marks`; checked by `unreal/Make/test_marks.py` and `crates/world/tests/small_ground.rs` |
| The dry chambers under a quarry arch, one by each home, for who is small (room for a saw line) | `quarry_arch` in `world/marks.py`, its five places in `world/shaped.json` |
| What the finished land must pass: broken made-up maps that fail for their reason, both sizes at wells and chambers, the building check and cart turns by the game's rules, a drawing of each lost way (`FF_REPORT=folder`) | `crates/terrain/tests/playable.rs`, `crates/world/tests/atlas.rs` |
| The traces of the first mill beside the thirty stopped clocks, each with its district stamp | `traces` in `world/marks.py` (`trace_<clock>`), places in `world/shaped.json`; `unreal/Make/test_marks.py` keeps each within 8 m of its clock |
| Another land for a private world | `world/build_map.py OUT --variant N` (0 is the shared land); a shelf of variants is only what passes the map checks |
| First goods near each home | `first_goods` in `world/build_map.py`; flax tufts in `content/source/caches.json`, dew `Map::spring` in `crates/terrain/src/lib.rs` |
| What of the landscape carries buildings | blocks of the kind `ledge`: `Map::bearing` and `taken` in `crates/terrain/src/lib.rs` |
| The land at a finer scale, bodies of two sizes | `Map::at_scale`, `Map::scale` and `Map::far` in `crates/terrain/src/lib.rs`, `BodySize` in `crates/api/src/space.rs`, the factor of a body in `crates/players/src/walk.rs`, `crates/animals/src/gait.rs` and `crates/combat/src/place.rs`; why: `docs/decisions/world.md` (2027-01-02) |
| Shrinking, growing, who may build | `needs_small` in `crates/api/src/command.rs`, `crates/world/src/size.rs`, what others are told in `crates/server/src/guest.rs` (`Sizes`), `crates/client-core/src/sizes.rs` |
| The great oak and its brook | lines and blocks `world/great_oak.py`, model `world/unreal/old_oak.py`, place and brook `oak` in `world/shaped.json`, put in by `stand_oak` in `world/build_map.py` |
| Where a body may walk through a machine; the corner of a line that cannot be built | `walk_cm` from `tools/content-format/walk_boxes.py`, `walked_in` in `crates/building/src/lib.rs`; `nearest_end` in `crates/hands/src/route.rs` |
| Hand crank (force only while held) | `crates/world/src/crank.rs`, `Source::Hand` in `crates/factory/src/node.rs`, `Use::Crank` in `crates/client-core/src/hands.rs`, test `crates/server/tests/crank.rs`, numbers in `content/source/build.py` |
| Machine models and their game files | `assets/source/models/` (`fine/<id>/`, all in one go: `fine/game.py`) |

## Crates

- Base: `base`, `content`, `api`, `net`, `protocol`, `save`
- Simulation: `factory`, `building`, `players`, `animals`, `progress`, `economy`, `terrain`, `world`
- Fights and between worlds: `combat`, `raids`, `expeditions`, `lobby`, `trips`, `ledger`
- What players see and use: `client-core`, `client-lib`, `drawing`, `hands`, `screens`, `menus`, `sound`

## Where to find the rest

Design `docs/design.md`; interfaces `docs/plan/INTERFACES.md`; factory rules and their open tasks
`docs/plan/FACTORY-RULES.md`; decisions `docs/decisions/`; handovers `docs/handovers/`; work in progress: the open pull
requests.

## Known bugs and open points

Remove a line when it is fixed. These were seen in reviews and have not been rechecked since 2026-12-22.

- Saves made before speed and sorters no longer load and are reported as damaged (there are no players' saves yet).
- Factory: priority mergers are accepted by the content and work as plain mergers.
