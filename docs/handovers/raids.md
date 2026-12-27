# Handover: raiding and defence (2026-12-23)

**On main:** raid hours, raids inside one world (walls, sacks), fight rules in raids, trips and ledger as rules, expeditions of 24 players and 40 minutes.

**Fixed 2026-12-23:** raiders (also from other worlds) empty chests and machines (`RobStore`), nobody reaches through a wall, guests rob carts and choose plain weapons, cross-world loot earns the full bonus.

**Wall stores** (`crates/world/src/walls.rs`): walls with upkeep are fed by the nearest wall store of their team, which loses the goods; hungry walls break sooner. Save section 9 version 3 holds both. The Wall Store screen shows what they feed, how strong the walls are and which tools work (`World::store_looks`, message 54). The guild clock of the long watch lowers the upkeep.

**Clockwork guard** (`crates/world/src/watch.rs`): told of as a player from `ff_api::BASE_GUARDS` on. While it is out the client doesn't draw its post (`Drawing::step_off`), but the post stays solid.

**Strays** (`crates/world/src/strays.rs`, numbers `stray_*` in `content/source/raids.json`): old clockwork guards that walk the home world at night, told of as players from `ff_api::STRAYS` up to `BASE_GUARDS`. Nothing new is saved: one is where its fight has it, and one without a fight is gone (`sweep_strays`). `stray_dark_permille` 0 makes them come by day, for tests.

**Waking** (`crates/world/src/waking.rs`): command 84 `WakeAt`, message 58 `Waking`, save section 47. The screen `Fallen` opens and closes by itself in `Menus::lie_down`; what it asks is `crates/client-lib/src/fallen.rs`. An animal or anything else that strikes players down needs its word there (`by`) and in `fallen.json`.

**Grappling hook** (`World::over_the_wall` in `defences.rs`): the use key looking up at a wall climbs, looking level strikes.

**A raid on the screen** (`crates/world/src/raid_sight.rs`, message 56): worked out from the raids for each player, in no save. Alarms, struck walls and robbed machines are signs in the world for 25 s (`Talk::alarms` in `crates/client-core/src/view.rs`). When the hour is over, the display says for 25 s what was won and lost.

**The feel of the hour** (client only): a team bound to the hour sees it counted down (`raid::starts_in`), the last minute turns the clock red, and `raid::Moments` in `crates/client-lib/src/raid.rs` gives the sounds that are only heard (bell at one minute, ten ticks, a key part in the hands). All of it is from what the player is told already. The sounds are first versions that nobody has listened to in the game.

**Rare finds and great events on the screen**: news lines, signs over the place while one looks that way, and "fought over" when somebody of another team stands there with the player. All of it is worked out by the client (`finds`, `calls`, `rare_signs` in `crates/client-lib/src/real.rs`) from what the server told already.

**Raid report** (`crates/world/src/reports.rs`): save section 42, message 55. Who took what (`Taker`) is in save section 60.

**Hidden cellar and wound-up guard** (`crates/world/src/cellars.rs`, `wind_up` in `watch.rs`): save section 60 `hidden`, message 66 `Hidden` to the own team alone, command 93 `DigCellar`, events 113 `FloorTried` and 114 `GuardRises`. Which floor may have a cellar says `ff_building::may_hide_cellar`, for the world and the client alike. The use key does it all (`Use::Knock`, `Dig`, `Wind` in `crates/client-core/src/hands.rs`). Whatever is added to the server that tells others about somebody's hands or place must leave cellars out, as `crates/server/src/doing.rs` does. Test over the network: `a_hidden_cellar_and_a_wound_guard` in `crates/server/tests/raid_hour.rs`. Unreal: opening a cellar and the three hints are written in `FFHands.cpp`, but not compiled or seen; there is no movement for knocking, digging and winding, and no wound-up key to be seen in the own post.

**Marks on stolen goods** (`crates/world/src/signs.rs`): save section 69 `signs`, message 72 `Signs`, events 120 `SignSeen`, 121 `SignBack` and 124 `SignSold`. Whatever moves goods by hand, by cart or by caravan has to move their marks too (`signs_go` and its neighbours), before the goods move; one that forgets loses the mark, never makes one up, because `tick_signs` cuts the table back to what is there. Belts carry none.

**Clockwork spiders** (`crates/world/src/spiders.rs`): save section 70 `spiders`, commands 101 `SteerSpider` and 102 `TakeSpider`, events 122 `SpiderStopped` and 123 `SpiderApart`, message 73 `Spider`; told of as bodies from `ff_api::SPIDERS` on. Set down from the bag (screen `spider.rs`), let go, caught, taken apart and picked up with the use key. Whoever adds something the server tells by the player's place gives it the place in `me` of `Guest::tell`, which is that of the spider, or `World::eyes_of` in the world; what the hands do goes by the body. Raiders from another world and expeditions have none. Unreal: `FFSpiders` draws them out of plain shapes and `FFHands.cpp` has the hints; checked against stand-ins for the engine only, never built or seen. Missing there: a model and an icon of its own (the icon falls back to that of its kind, as for the winding key), a pose for the body that stands and steers, and a look at the picture through the lens. The numbers are first guesses that nobody has played.

**News from another world** (`crates/world/src/deeds.rs`, save section 55): what a guest does here waits by trip (`Deeds`: attacked, fell, walls) and goes to the ledger with `CloseRaid`; at home it comes as `RaidedThere` before `TripEnded`. `Late` in `crates/raids/src/state.rs` raises the bonus of a raid that is over already. Start a new lobby before new servers, because an older one doesn't know `CloseRaid`. The report tells how many pieces of wall the own team broke (`walls_there`).

**Parked:** branch `expeditions/server`, a stand-in expedition inside the home world. Do not merge: the separate expedition world is built elsewhere and has the departure and the abbey map. `crates/raids` and `crates/world/src/raids.rs`, `raiders.rs`, `defences.rs` stay ours.

**Next**
- A false key part is a hollow heart put (`PlacePart`) into an own machine of tier 3 or more whose key part is missing and that is switched off; switching it on gives the heart back. The game control for it (the use key) comes with the hands work. The old `false_heart` machine is gone from the content; the found plan keeps its id `plan_false_heart` and gives the hollow heart.
- Unreal: the gleam of a key part carrier and the hint for the hook (`FFPeople.cpp`, `FFHands.cpp`) are written but not compiled or seen yet.
- Traps and the clockwork guard work against strays (decision of 2026-12-26). Not tested: the guard ignoring a stray that is near it while its own team is raided. No person has seen any of it in an engine.
- The numbers of the guard, the strays, the hook and the cellar are first guesses that no person has played.
- For a raid in another world the report can't say whose base it was, nor what was lost on the way. It says how many walls they broke there.
- Guests take no armour, guild or trade with them, and cannot eat over there.

The rules to keep are in `docs/decisions/raids.md`; what the world owes `ff-raids` is in the doc comments of the crate.

**2026-12-26:** traps and the guard against strays, wall breaking on another world counting, raid-hour feedback and a bedroll model are in one pull request. Nothing of it is seen or heard in Unreal yet.
