# Interfaces, version 1 (draft 2)

Draft 2 follows an independent review with 20 findings; [REVIEW.md](REVIEW.md) says what became of each. It is frozen at the end of the foundation (task F14).

| Interface | Owner area | Where | Version |
|---|---|---|---|
| Content data | project structure now, content data later | [content-format/](../../tools/content-format/FORMAT.md) | 1 |
| Commands, events, letters | simulation core | `crates/api/` | 2 |
| Messages | networking and server | `crates/protocol/` | 218 |
| Save file and action log | saving and loading | `crates/save/` | 1 |
| Trips and ledger | raiding and defence | `crates/trips/`, `crates/ledger/` | 1 |
| Lobby | networking and server | `crates/lobby/` | 1 |
| Client core to engine | networking and server | `crates/client-core/include/` | 2 |
| Map pack | world and terrain | `crates/terrain/` | 1 |

**Changing one:** the owner opens a pull request that changes the version, the golden files and this table, and names every area that uses it. Each of those areas confirms before the merge. A golden file is a recorded example in bytes; a test fails when today's code writes or reads it differently, so nobody changes a format by accident.

**Ids.** Inside a running world, items and machines have short numbers. Anything that leaves the world (saves, ledger, lobby) uses the text ids of the content.

## 1. Commands: what goes into the simulation

**One rule: everything that comes from outside is a logged command.** Players, the clock, the ledger, the lobby, a restart. Start state plus log is therefore the whole truth, and a replay cannot differ.

| From players | Commands |
|---|---|
| Movement | Move {right, forward, turn, jump, sprint}, one per step; right and forward from -127 to 127 |
| Building | Place {kind, position, 0 to 3 quarter turns}, PlaceLine {kind, from, to, path}, Replace {a belt or lift, another kind}: the goods stay on it, the old price comes back; Remove, RemoveMany {1 to 50 things}: all or none, and what the bag can't hold waits in a parcel, which Take empties; Upgrade, PlaceMany (blueprint) |
| Machines | PullWeaver {Hedgeweaver, weave or open}, Sluice {mill dam, percent held, in steps of 5; others than its team only 0}, SetRecipe, SetSpeed {entity, percent}, SetFilter {entity, exit, filter}, SetSwitch, SetRank {clutch, 0 to 3}, Wire {from, to, tie or cut}, SetSignal {watcher or signal gate, when it says yes}, ResetPin {generator or gearbox}, Upgrade {entity}, Refine {machine, steps in each of the seven lines}, PlacePart {machine, item} |
| Things | Take {from, slot, amount}, Put, Drop, PickUp, CraftByHand, StopCrafting, StopGathering, Mine, Chop: with the best tool in the bag, and without one only what comes loose by hand (`by_tool` of the item); PickUpFind {place}: a small find or a chest of the land |
| Gear | Gear {act}: one command for making and fitting, plates, springs, the tool arm and flasks, with an enum for each in `crates/api/src/gear/`; the event Gear {by, position, sign} mirrors it. See [GEAR.md](GEAR.md) |
| Routes | SetRoute {route or a new one, stops: yard, load or unload, only this item, points of the road}, AssignCart {route, cart}. OfferTrade {cart yard, give and want, or none}, RobCart {cart, by a raider}. RobStore {chest, machine or floor, by a raider: the world chooses what fits the sack; at a floor it is a knock for a cellar}. Remove takes away a cart or a route without carts |
| Progress | GiveForUnlock {unlock, item, amount}, GiveForStage {item, amount}, Sell {market, item, amount}, Buy, ChooseGuild {guild}, Guild {take or give back a second guild, make a master work or put one in use, lend a machine a hand}, Ground {seek an ore, or listen to the rod}, AskVillage {store, item or nothing} (a small team only) |
| Combat | Draw, Sheathe, Equip {weapon and armour on head, body and limbs; not while a sword is drawn nearby; armour not owned yet is made a piece of from its goods in the bag, else refused}, Forge {what: a weapon, or 16 and above for armour: 4 for each place, and its make; parts: head, handle and its material, wrap, fitting and its metal in 17 bits, or what armour is of and its lining, the low 7 bits as before; work: the heat it was taken out at and how far each of five blows was from its beat, 128 is on it; made of goods in the bag and in use at once, good work lasts longer}, Mend {item: the piece of it that is in use is made whole for a share of its materials; not in a fight, riding, raiding or on an expedition}, Fight {where the hand points, facing, reach, strike, guard, step aside, right and forward, step of the others on the player's screen}. Fight comes once a step in place of Move, for whoever has a sword in the hand |
| Raids | SignUp {hour}, CancelSignUp, WakeAt {bed}, Damage {structure}, Steal {machine}, DropPart, PickUpPart, PlacePart {machine, item}, Cross {raid}, Exit, BeatTool {structure, item}, DigCellar {floor}, UseHomingStone, Treat {item, part of the body 0 to 6} |
| Trips | Exit (at a way out, or at stairs, which lead to the matching stairs), Take {entity, item, amount} at a chest, or a whole pile on the ground (its number is 2^31 plus the pile's) |
| Noise | Muffle {machine, on}: wraps an own machine that makes noise in wool and grease, or takes it off again, from hand reach. Never a guest's |
| Team | SetCrest {1 to 12}: the maker's mark, never another team's |
| Riding | Mount {horse, skiff, hand cart, or a cart on its round to ride along}, Dismount, CallHorse (the nearest free one comes). From then on Move steers it. Take, Put and Remove work with its id, too, and Place puts a new one down |

| From the server | Commands |
|---|---|
| Session | Started {epoch}, Join {name, team}, Leave {player} |
| Clock | HourAhead {hour, in ticks}, RaidOpens {raid, hour, team, side, raiders}, NoRaid {team, hour}, RaidCloses {raid, called off}, MatchHere {hour}, RoundEnds |
| Trips | Depart {player, home, host}, TripOpened {trip}, TripEnded {trip, goods}, OpenRound {size}, Admit {group}, TurnAway {trip}, Settled {trip}, CarryPieces {trip, pieces}, RaidedThere {trip, what the raider did in the other world} |

`Started` carries only the epoch: build and content hash stand in the heads of save and log. A name has 1 to 24 characters. Player number 0 is never given out: in the log it stands for the server.

Commands say what a player wants, never what happens. There is none that names a result such as "I now have 5 bars" or "I hit player 3". Each is checked against reach, ownership, cost and room, and answered with done or a refusal code.

**Commands run one after another**, in log order, at the start of a step. Each sees what the one before it did, and changes all systems it needs in one go: a `Place` takes the planks from the bag and puts up the wall, or does neither. So two commands in the same step can never spend the same planks twice. A site that lags behind is brought up to date before a command touches it.

**Whose site it is.** The first team that puts a machine, junction or line on a site has it until its last such thing is gone; walls and floors claim nothing. The site where a team begins is its own also when empty, until no machine has worked there for 24 hours of world time*. Placing a machine, junction or line on a site of another team is refused with `NotYours`, also during raids. A sixth site* is refused with `TooManySites`, and the start site counts. The numbers with * are the balance numbers `site_lapse_hours` and `sites_per_team`.

**Limits per player:** one Move a step; 40 other commands a second; PlaceMany counts each part, and large ones are spread over several ticks.

## 2. Events and letters: what comes out

- **Events** tell clients and bots what happened: Placed, Removed, Refused, ItemsMoved, StageReached, SignedUp, RaidStarted, AlarmRang, ToolBeaten, WasFalse, WasReal, PartStolen, Struck, Blocked, Clashed, Fell, GotUp, NewBreath, HomingBegun, HomingBroken, CameHome, FindForetold, FindFell, FindOpened, FindGone, Loosed, ArrowStopped, Chanting, SpellAimed, SpellBurst, SpellBroken, Treating {until; 0: broken off}, Treated, Heard {level, metres} (116, to the team: its factory is heard further than ever). They never change the world. Each has an audience: one player, a team, everyone who can see the place, or the world.
- **Letters** go from one system or site to another and take effect at a stated later tick, at least one tick ahead: CartArrives, PowerChanged, PartRemoved, UnlockGranted. Letters under way are part of the state, so they are saved and hashed.

## 3. Client-server messages

The transport is replaceable: ordered and reliable, plus fast and lossy, over UDP and encrypted. The library is chosen in task F8 by a test on bad connections.

First message each way, never changed in any version: `magic "FFNW", protocol u16, content hash 32 bytes`. A mismatch ends the connection with a readable reason.

| From | Message | Channel | Contents |
|---|---|---|---|
| client | Hello | reliable | name, team, access token or ticket, the random number of this run of the program, and the join code of the team. The first use of a name claims it for that token; team and code count only then |
| server | Welcome | reliable | player id, team, current step, number of the last command that was carried out and whether this same run gave it, hash of the map, join code of the own team, number of the world, and how finely the land is built on (steps of `Pos` to its millimetre; the client makes its land that fine). Never the world seed: with it, loot could be calculated in advance |
| client | Commands | reliable | number, number of the last move made before it, and body, several at once. The numbers of a player rise by one across all connections |
| client | Moves | lossy | last 6 steps of movement, so one lost packet does no harm. With each how far up the player looks, in steps of 3 degrees from -30 to 30; anything else is refused. It is only for others to see and never gets into the simulation, the log or a save |
| client | Swings | lossy | in place of Moves for whoever has a sword in the hand, or is about to: the last 6 steps of where the hand points, buttons, way and the step the others were seen at. Counted together with Moves, so at most one of the two a step. Without a sword in the hand it is a step on foot |
| client | Ready (9) | reliable | yes or no to setting off into a round, and the hash of the chosen destination. Not saved. All online members at home must say yes to the same registered pack |
| server | Party (38) | reliable | who on the team is ready, what prevents departure and which destination hashes have room for the team, on change |
| server | Round (39) | reliable | in a round: the step at which the exits open and the one at which it ends, when the exit lets this player out, and the chests within 10 m; when it changes |
| server | EmptyChests (47) | reliable | where the empty chests of the big map stand within 80 m; the list replaces the one before; when it changes |
| server | Fallen (59) | reliable | felled trees and broken rocks within about 600 m, by their foot: those that went down or came into reach with where they fell to and whether the trunk lies there (`lies`, protocol 252; told again when that changes), and those that stand again or are out of reach; when it changes or the player crosses a square of 64 m |
| server | WallStores (54) | reliable | what each wall store of the own team feeds and eats, how strong its walls are, the key parts and defence tools it guards; the list replaces the one before; when it changes, at most every 10 s |
| server | RaidReport (55) | reliable | how the last raid hour went for the own team: names of the other team, lost, won, left behind, who of the raiders took what, walls broken, bonus; once the raid is over |
| server | Hidden (66) | reliable | the cellars of the own team with what is in them, and its guard posts that are wound up; no other team is ever told |
| server | Signs (72) | reliable | the maker's marks on stolen goods and gear that this player sees from where they stand, the last marked goods sold at the Market Halls and by whom, and the people of those teams |
| server | Spider (73) | reliable | the clockwork spider that runs or waits for this player: its number among the bodies, when its spring runs down or how much is left, and where the own body stands while it is steered. While one is steered, everything else is told as if the player stood where it is, `OwnBody.crawls` is set, and the own body is among the others |
| server | RaidSight (56) | reliable | the raid of the own team while it goes on, for one player: when it ends, whom it raids and where their nearest land is, whether one is inside, fell or has to wait, the sack, the pull at a key part, what was stolen, where a part lies, damaged walls within 30 m. `None` when it is over. Never where raiders are or what guards a base; when it changes |
| server | Dams (67) | reliable | the Mill Dams in sight, the own ones and those that touch a wheel of the own team, with whose they are and what they hold; and for those wheels how much of its river each has and by which dam; the lists replace the ones before; when it changes. A team learns nothing of the wheels of another |
| server | Noises (68) | reliable | the factories of other teams the player hears, at most 3, loudest first: from which eighth of the compass and how strong, 1 to 3. Never where or whose. The list replaces the one before |
| server | Apprentices (69) | reliable | the clockwork apprentices of the own team and those in sight, whenever one does something else: from where to where it walks and between which ticks, or where it stands and what it faces, what it does and holds. How long its round is, how long its spring lasts and what it waits for are told only to its own team. The list replaces the one before |
| server | Voice (60) | lossy | a piece of somebody's voice: to their team wherever it is on this server, and to others within 40 m on the same map if both sides let others in. At most 5 speakers at once, others only while fewer than 3 speak. The name comes with the first 3 pieces and then once a second |
| client | RequestSite | reliable | "my copy differs"; at most once per 10 s per site |
| client | Say (10), Point (11) | reliable | a line of chat for the own team (at most 480 bytes), or a place to show them (at most 500 m away). Five at once, then one a second, else dropped. No command: in no log and no save |
| client | Emote (12) | reliable | a gesture, counted from 1 as in `EMOTES`, 0 ends it. It counts with the lines of chat. Whoever sees the body learns of it as `Doing` 16 and on, with the tick it began; work of the hands goes first, and pointing (11) shows as one, too |
| client | Voice (13) | lossy | 40 ms of the own voice as Opus, at most 160 bytes, numbered; empty when they stop. 30 a second and 40 at once, the rest is dropped. In no log and no save |
| client | Hears (14) | reliable | whose voices to send: the own team, and others nearby. Until it comes only the own team |
| client | Holds (16) | reliable | the tool that waits in the hand from now on, an item number. Ignored when it is no tool or not in the bag. No command: it changes nothing in the world, only what others see. In no log and no save |
| server | Answers | reliable | command number, step at which it was carried out, done, refusal, or "forgotten" for a number too old to be known |
| server | SiteSnapshot | reliable, in parts | full state of one site at a tick |
| server | SiteChanges | reliable | what was really changed in a mirrored site from outside, each with its tick |
| server | SiteHash | reliable | hash of a mirrored site, once a second |
| server | SiteLeft | reliable | this site is no longer sent: out of sight, or no longer the team's |
| server | SiteView | reliable | only what is visible, for people who are not in the owning team |
| server | Bodies | lossy | step, last own movement used, own body with its exact motion and that of the horse it rides, then visible players: whose team, position, turn, how they move, how far up they look. In a list each body is told after the one before it (protocol 91). A guard that only turns is told every other tick |
| server | Doing (24) | reliable | what the players in Bodies do, the own one too: idle, building, taking away, working, carrying, gathering, crafting, a gesture or one of the single acts (11-15 and 25-33: a door, a lever, taking and putting, eating, drinking, treating a wound, mounting, dismounting, stooping, dressing, drawing and stowing a weapon, whistling, smithing), since which tick, at which thing, what is in the hand and what is worn. Once when a body comes into sight, also again, and once for each change; see below |
| server | Fighters | lossy | every tick while there is a drawn sword in sight and a second longer: the own fighter with everything the fight knows of it, and of the others what can be seen: place, blade and its speed, what they do and since when. Never how tired or hurt they are. A guard whose blade is at rest and who has not just changed is told every other tick, and the program carries a walking one on for up to 6 steps; speeds in whole degrees a second (protocol 91) |
| server | Gear | reliable | what the player has chosen to fight with and wear; when it is not the plain sword and clothes, and on every change. The high bit of the weapon says it is a fine one |
| server | Pieces | reliable | the pieces of gear the own player owns: goods, maker's team, blows left and what a weapon is put together from; on every change |
| server | Health | reliable | own life and parts of the body in hundredths, the wounds of each part, how fast the legs carry their owner and whether they run, and when somebody who fell gets up; only when it changes |
| server | Mounts | reliable | horses and hand carts that came into sight, whose luggage or rider changed, or that lay down or got up; those that are gone. Luggage only for those who may open it |
| server | Rides | lossy | step, then position, heading, speed and rider of those that moved; each of the others once a second |
| server | Carts | reliable | horse carts that came into sight, left a yard, arrived or changed their load: where they are at which ticks from now on. The own team gets the whole way to the next yard with route and load, everybody else 3 s before now and up to 6 s after, and nothing about route, load or waiting |
| server | Routes | reliable | routes of the own team, only when they change |
| server | Parcels (32) | reliable | parcels of the own team in sight: new ones, those that fell or had something taken out, and those that are gone |
| server | TradeOffers | reliable | barter offers of all teams with the place of their yards, the whole list when it changes |
| server | Events | reliable | what happened, by audience |
| server | OldMachines (40) | reliable | own team only, when it changes: the old machines it has learned from, and how far the search is at the one this player stands at |
| server | Team | reliable | own team only, when it changes: stage, coins, the big delivery with what is missing, unlocks that something was brought for, market offers, market prices with the next bell and the coins still paid in full, the team's trade contract |
| server | WayIn (53) | reliable | the code of the own team and up to 8 addresses where this world can be reached; after a welcome and when either changes. The program keeps them for coming back (protocol 101) |
| server | Said (41), Pointed (42) | reliable | to everybody of the sender's team who is in, the sender too: who, name, and the line or the place. Nobody else hears |
| server | GoTo | reliable | address of another server and a ticket |
| client | Ask | reliable | "what world is this?", at most once, before Hello |
| server | World | reliable | the answer: name of the world, and for each founded team how many members, online and places. No player names, because strangers can ask |
| both | Ping, Bye | lossy, reliable | time measurement; reason in words and as a number (`End`), and whether coming back makes sense |

**Two ways to show a factory**

- **Mirror**, for the team that has the site (see section 1): the client receives the site once and then only the changes that came from outside, already decided by the server ("10 bars left chest 7 at tick 812"), and computes the belts itself with the same code. Traffic does not grow with the size of the factory. If a hash differs, the client asks for the site again and the difference is logged as a bug.
- **View**, for everyone else: the server sends only what can be seen within 80 m (starting value). Contents of chests, routes and plans are never sent. Something built shows at once. What a player's own way brings into sight shows within half a second, because players take turns in looking around.
- Bodies and events of other teams follow the same rule as View, with a small margin so that nobody pops up at a corner. This limits, but cannot fully prevent, seeing through walls near an edge.

**What others do.** The server works it out beside the simulation, from commands that were carried out and from events, so it is in no log, save or hash. What was refused shows nothing. A single act shows for a second (20 ticks); the same kind again within that time keeps its beginning and only moves to the new thing. Gathering and crafting show while they go on. The thing is named only to those who were told of it before. Carrying, hand and clothes are always empty until there are raids and weapons; what is only in the bag is never told.

**Two connections during a raid hour.** A player in another world keeps a **home line** to their own world. It carries the team's events (alarm with the site and what set it off, team chat, who is where) and nothing else, about 1 kbit/s. So the alarm at home rings in the other world within a second, if the team has built an alarm.

**Crossing over.** One server holds the home world and the rounds, and a player is in one of them. To move them it sends `Bye` with `again` and the end `Crossing` (23). The client connects again at once with the same `Hello`; the server knows from the name where they belong. A `Welcome` with another world number than before means: nothing of the old world holds any more. The client takes the land with the hash of the `Welcome` (the home land or the round land, both of which it carries), forgets buildings, copies, bag, routes and wounds, and answers every open wish with "not known" without sending it again.

**Coming back.** The client repeats every command that was not answered, with its old number. A number that was carried out before gets its old answer (the last 128 are kept, and saved) and is not carried out again. So a wish is done once, also when the server was killed in between. A new connection of the same player ends the older one. A number that skips some ends the connection.

**Who comes in.** Only teams with a start on the map exist. The first player of an empty team founds it, and the server makes its join code: 8 letters, random, noted in the log together with the command that founds the team. All members see it. A new player of a team with members needs it. After a wrong code the address (IPv6: its /56 network) waits 1 s, then twice as long each time, up to 10 minutes; meanwhile no code from there is looked at. A team has at most `team_most_players` players. What is refused is not noted, so strangers leave no trace. A client that knows no team number says `ANY_TEAM`: the server takes the team of the code, or without a code the first one nobody has founded. With `--one-team` only the first player founds a team. A private home (`Options::private`, kept in save section 82) has one team for good, whatever the server is started with: signing up for raids, crossing and raiders are refused (`NotPossibleHere`), and it does not start with a lobby. `--open-teams` lets everybody into every team, up to 1000 players in all: for tests, bots and playing at home.

**Two programs of one player** continue the same row of numbers. Each picks a random number when it starts. If another run has given commands since, `Welcome` says so. Then the client doesn't repeat what was under way, but reports it as "not known whether done".

**A command after a move.** Commands and moves travel apart, and moves get lost. So the server holds a player's commands, in their order, until the body has made the move that the command names, or for half a second after it came, or until the player leaves. Move numbers begin at 1 on each connection; a command that is repeated on a new one names move 0.

**Lost connection.** The body stays where it is, can be attacked, and can be taken over again for 5 minutes (`away_body_seconds`). After that: on a host it counts as dying there; at home it is put safely away. Nobody sees it or bumps into it, and it comes back at the same place, or on top of what was built there. Once the world has raids, it stays while one is running at that place. A ticket belongs to one player and one trip and works again until the trip ends.

**Never trusted from a client**: positions beyond walking speed, reach, hits, amounts, time, ids.

**Rounds on one server.** A server started with `--round-map` (repeat once per pack) keeps the home world and each round as worlds of their own, on one listener, with the ledger inside the world folder (`rounds/<id>/`, `ledger/{a,b}/`). Home is the door: whoever says `Hello` with a name that is away joins that round if they are inside, and else waits for their `Welcome`. After each tick the server takes the next step of every trip from what is saved and what the ledger says, and flushes a world before it reads requests out of it. A group is let in when all of it waits; whoever is not there after 30 s of the round is turned away, and the group with them. Who got out or was lost is told by the event `TripOver {out}` before the `Bye`. A round is deleted once nobody is in it or on the way and the ledger, shut for it, has no open trip. A round that does not recover stops the server; only with `--recover-to` or `--accept-difference` is it renamed to `<id>.void` and its trips voided. With `--accept-difference` a round that only comes out differently goes on; if a trip to it has ended already, it is voided too. Without the ledger files nothing is started while there are trips.

## 4. Save file and action log

    offset size
    0      4   magic "FFSV"
    4      2   save version, starts at 1
    6      2   header length, 88 in version 1
    8      8   step (always a whole tick)
    16     8   world id
    24     32  content hash
    56     16  state hash
    72     4   number of sections
    76     4   CRC-32 of the section table
    80     4   zero
    84     4   CRC-32 of bytes 0 to 83
    88         section table, 40 bytes each:
               id u32, instance u32, version u16, flags u16 (0), CRC-32 of the stored bytes u32,
               offset u64, stored length u64, unpacked length u64
               then the sections, each compressed with zstd

Numbers are little-endian. In every version the version and the header length stay where they are, and the last 4 bytes of the header are its checksum: so a save of a later version is told from a damaged one. The **state hash** is not one hash over all bytes but the hash of a list with one entry per section: id u32, instance u32, version u16, length u64, 32 byte hash of its bytes. Sections: `core` (seed, epoch, id counters, random generators, waiting commands), `letters`, `names`, `players`, `teams`, `terrain`, `site` (one per site, told apart by `instance`), `progress`, `raids`, `animals`, `parcels` and `marks` (only when there are some), `caches` (27 v1, only when a chest at a place was taken from), `trips`, `folk` (25 v1, trades and meals, only when somebody has some), `skills` (44 v1, practice and skills of each player, only once somebody has practised), and `round` on an extraction map. Written today: `core`, `names`, `players`, `progress` (with the teams), `building`, `animals`, `carts`, `raids`, `fights`, `site`, `parcels`, `caches`, `trips` (12 v1, retained after first departure), `round` (14 v2, expedition only, with the guards), `hidden` (60 v1, cellars, wound-up guards and who took what, only when there are some), `market` (20 v1, once something was made or sold; with other content or tuning it starts anew), `guests` (30 v1, raiders from other worlds, from the first one on), `market` (20 v1, once something was made or sold; with other content or tuning it starts anew), `orders` (21 v1, once a team with a Market Hall got one), `gear` (15 v1, only when somebody has chosen), `arrows` (19 v1, only while some fly), `spells` (23 v1, only while some marks lie), `pieces` (28 v1, only when somebody owns one), `carried` (36 v1, pieces of gear between worlds, only while some are), `marks` (18), and `people` from the server (who plays, their last answers, the join codes). Each section has its own version. `names` lists the text ids behind the short numbers.

- **Written safely**: to a new file, flushed to disk, then renamed. Always between two ticks. If that fails, the new file is deleted and play goes on with the log alone.
- **Kept**: the newest 5 readable saves with different steps, and all logs from the oldest of them on. A save of a step that a newer save has, too, is deleted. So restarts without progress push nothing out. What falls out of these five is renamed to `NUMBER.STEP.older` and thinned: the newest four stay, and of those before them the oldest from half an hour of play, one from up to an hour, up to two, four, eight and so on. Older saves have no logs and serve only when somebody goes back and no newer save will do. Going back makes the saves of before that step older ones, so one can go back further. The home world is also saved just before six or more things are taken down at once and before somebody is sent out, unless a save is younger than a minute of play. On a full disk they are deleted first, the oldest before the others.
- **Loading, in this order**: check the file size (at most 1 GB and a sixteenth); check the CRCs; unpack, never more than the stated length and at most 1 GB; check the state hash over the unpacked sections as they were stored; upgrade old versions one step at a time; translate names; compute a new hash.
- **Versions**: each section has its own. The world and the server write the version to which `ff-save` brings old ones (`section_version`). Whoever changes the layout of a section raises its version and adds an upgrade step.
- **Old saves**: for every version of the file and of every section a save sits in `tests/saves/`, and a check loads all of them. The saves of the real world lie there with the content of their day. Read and written with that, a section must give the same bytes, or its version must be another one. Upgrades never get deleted.
- **Removed content**: an item that no longer exists needs a line in `content/renames.json` that says what it becomes. Otherwise the check fails. (The file is not read yet; until then no item can be removed.) The step `content` compares with main: no id that a save may hold goes away, and the openings of a machine keep their order.
- **Nothing forgotten**: a hash cannot notice what it leaves out. So a test saves, loads and runs on, at random ticks with letters and trips under way, and compares with a world that never stopped.

**Action log.** Header, 88 bytes:

    magic "FFLG", version u16, header length u16, build id 20 bytes, content hash 32,
    state hash of the save it starts from 16, secret u64, CRC u32

Then batches. Each flush writes exactly one:

    magic "FFLB"
    length u64   of the records
    CRC-32       of the records
    CRC-32       of the 16 bytes before
    records      kind u8     1 command, 2 state hash (every 10 s), 3 end
                 length u32
                 body        command: step u64, player u32 (0 = the server), command bytes
                             hash: step u64, hash 16 bytes

- **The first batch** is written together with the header and holds one record, the hash of the save with its step. A flush at a step for which nothing was noted writes a command of player 0 without bytes: it only says how far the world came.
- **Both checksums of a batch** start from the secret, a random number of this log, and the batch's place in the file (u64 each). Commands are bytes that players choose; without the secret nobody can put something into one that looks like a batch.
- **Damage.** A bad batch at the end is a cut-off end: a power cut may leave any of its parts. A bad batch with a good one behind it is an error, and so is a damaged header when the file is longer than its first write. A log without a readable header that is no longer than that was never started and is passed over.
- Every save starts a new log. If the new log can't be created, the old one goes on without a save; a new log that holds only a hash which the log before it holds, too, is passed over. A log has at most 1 GB.
- Falling back to an older save replays all logs from it on.

**Recovery refuses** when a log is damaged, when the replay comes to another hash than the log has, and when a log with work in it (a command, or a later step) was written by another build or with other content. An operator can accept the last two, or go back to a step or to the first damage. Then the server lists what is dropped, writes a new save, and renames all older files to `*.dropped`. A player who picks an older save in the menu gets that save itself, with nothing replayed (`only_that_save`); when it can't be read, nothing changes.

**Epoch.** The file `epoch` holds a number that rises at every start. It has two places, at bytes 0 and 4096, each `magic "FFEP", epoch u32, CRC-32`. The new number goes over the older one and is flushed, so one good place is always left. If only one can be read, one number is skipped.

**When is something on disk?** The log is flushed at least once a second. A crash can therefore take back up to one second of ordinary play, the same for everybody. **Nothing that is still only in memory may leave the server for the ledger**: such a message waits until the log up to that step is flushed (a few milliseconds; waiting messages share one flush). For the players the same holds for every reliable message. The lossy ones, which say where bodies and blades are, leave at once: after a crash everybody comes in anew.

**After a crash** the server restores with the build and content that wrote the log, and saves. Only then may it be updated.

## 5. Server program

    ff-server run --content DIR --world DIR [--new SEED] [--listen ADDR]
              [--ticks N] [--speed real|max] [--log FILE] [--metrics FILE] [--map FILE]
              [--hash-every TICKS] [--save-every TICKS] [--accept-difference]
              [--name NAME] [--one-team] [--open-teams] [--accept-other-build] [--recover-to STEP|damage] [--threads N] [--ledger ADDR --lobby ADDR --key FILE]
              [--found-at HOST:PORT[,HOST:PORT]...]
    ff-server replay SAVE LOG [--until STEP]     exit 0 when every hash matches
    ff-server hash SAVE                          prints the state hash, then one line per section
    ff-server check SAVE                         loads, checks and reports the version

It listens on 127.0.0.1 unless told otherwise. The first line it prints is `ready ADDRESS#FINGERPRINT`, which is what a client needs. Still missing: `--log`, `--threads`, `--ledger`, `--lobby`, `--key`, and in the metrics memory, times per system and items.

Exit codes: 0 good, 1 the check failed (the first differing step and section are printed), 2 wrong use, 3 unreadable file. `--metrics` writes one JSON line a second: step, tick time (middle, 99%, worst) per system, bytes per player, memory, and per item: made, used, delivered, destroyed, left on a trip, brought by a trip, in the world.

Test-only commands (give items, move, change time) exist only in builds made with the `cheats` feature. A check proves that the release build refuses them.

## 6. Client core to engine

A C header, so every engine can use it. No callbacks and no shared memory that both sides write.

    ff_open(version, how, ...) -> handle      ff_close(handle)
    ff_send(handle, wish) -> number           queue a player's wish; a note answers it
    ff_update(handle, microseconds)           network, mirror, prediction
    ff_frame(handle) -> read-only tables      valid until the next ff_update
    ff_near(handle, middle, metres)           the factories around a place, at one tick
    ff_look_up(handle, degrees) -> 1 or 0     where the player looks, for others to see
    ff_look, ff_click, ff_hold, ff_rotate     what the player points at, its ghost, building it
    ff_land, ff_tile, ff_catalogue            for the start: ground, ore, everything there is
    ff_buildings                             what stands on the land from the start, also on an expedition
    ff_can, ff_machine, ff_belt, ff_height    questions: "can I build here", what is in it
    ff_way(handle, from, to)                  a way round what is built, for those who are only drawn

The header is `crates/client-core/include/ff_client.h`. Without an address, `ff_open` gives a small made-up land without a server.

`ff_frame` holds plain tables: bodies, horses and carts, what was built and removed, events since the last frame, own parcels, own inventory, coins, stage and join code. `ff_near` holds state, progress and power of each machine, goods in its openings, and belts with each of their goods and its distance along the belt. Each body, and `me`, also says how far up it looks, what it does, since when and at what, and what it holds and wears. `ff_settlements` gives the middles of the villages and the town. That changes in step with the past moment in which others are drawn; only the own look is there at once. An engine draws between two ticks with `tick_part`. An engine loads one library, `ff_game`, with this, the menus (`crates/menus/include/ff_menus.h`), and the drawing and sound of the running game (`crates/client-lib/include/ff_game.h`) in it. It is built by `tools/client-core/build.py`, see `crates/client-lib/README.md`; `crates/client-core/README.md` shows a frame of use. Floating point is allowed from here on, because nothing flows back.

## 7. Map pack

Made by the world tools and read by simulation and client: `magic "FFMP", version`, then per 128 m tile: heights in centimetres, ground type, solid shapes (boxes and capsules), ore places with id and richness, region. Models and textures are not in it, so the server never loads them.

## 8. Trips: carrying items to another world and back

For raids on other worlds and for the extraction map.

**The rule: at every moment each item has exactly one rightful place, written on a disk.** A crash, a lost message or a pulled plug can only delay a step. It cannot repeat or undo one.

A trip has a player, a home, a host and a list of items. Its id is `home world, epoch, counter`. The epoch goes up, on disk, at every start of a server, so an id can never be given out twice after a crash. Every extraction round has its own world id, also never reused.

The ledger keeps one line per trip and never forgets what was brought:

    open ──► closed      with the items that come home
         ├─► cancelled   the host never let the player in; everything comes back
         ├─► raided      closed by a raided world, with what the raider did there as well
         └─► void        the host is lost for good; what the trip still owns comes back

A line leaves `open` once and never changes again. A known id with other contents is refused, and so is a known hand-over number.

1. **Depart.** The home world moves the items from the bag into the player's `departing` list. Once that is on disk, it asks the ledger to open the trip.
2. **Arrive.** The host lets the player in with what the ledger lists, once per trip. What the client says about its items is never used. A group arrives in one go, when the trips of all its members are open.
3. **Or not.** If the round is full, the hour is over, the group is incomplete or nobody connects within 30 s (starting value), the host first writes down that it will never admit this trip, and then has it cancelled.
4. **Hand over.** Until a trip ends, what it brought belongs to it. Somebody else picking it up, storing it, crafting with it or building it in is a hand-over: the ledger is told first and changes both trips in one write, only if every trip concerned is still open. Hand-overs carry a number that only rises per host, also across restarts (epoch, counter). It keeps the epoch in which it was made, also when it is sent again later: under a new number the goods would be handed over twice. The ledger keeps its last answer to each host on disk and gives it again when that number is repeated, or one lost answer would stop all hand-overs of the host. It ignores every lower number, so a late copy of an old message does nothing. So a host sends one hand-over at a time, and a player waits for one answer at most. Only the player who asked waits. Whoever gets out or dies meanwhile goes without it: the thing stays on the ground. What was found on the host needs no ledger.
5. **Get out.** The host moves everything the player carries into an `outbox`. Once that is on disk, it has the trip closed with that list. The player sees "you are out" when the ledger confirms.
6. **Die, or be left inside when time is up.** The same, with an empty list or whatever the rules let them keep. The things stay on the host and are its own from then on.
7. **Come home.** The home world adds the list once and marks the trip settled in the same step. If the bags are full, the rest waits in a parcel. The next trip can start right after.
8. **The host is gone.** Only an operator, after making sure that the machine is stopped and its disk unreadable, declares a host lost. All its open trips become void in one write. If it does return, it hears that its trips ended in another way, drops everything that visitors brought and keeps its own. A round of an extraction map is simply over then.

**Arranging.** Protocol 175. `Arrange` (command 94) puts the own bag, or a chest of the team in reach, in an order of items; a chest keeps it as `SiteChange` 30 and it is saved with its site. It moves stacks only.

**Splitting and laying down.** Protocol 184. `SplitStack` (command 103) takes `amount` off a stack of `item` in the own bag that has `stack` pieces, into a free slot. `DropItems` (82) at home takes them out of the bag into a parcel of the team at the feet, which `Take` empties. It is refused (`no_room`) when all the team's parcels together would hold more than one bag's stacks, or at the limit of parcels, and (`busy`) from signing up for a raid hour on.

**Pieces of gear.** The pieces a player has on go with them, and stand in the same list as the goods, each as `item@maker.left`: the maker is 65535 when it is the carrier's own team, for team numbers differ from world to world. Home takes them off their owner in the step the trip starts, and when it ends gives back those that the line says come home, in one step with the goods. Of one kind a player keeps the best three; a fourth that comes home is gone. On the way they are the host's: they wear, they can be taken from whoever is struck down, and whoever doesn't get out loses them. `CarryPieces` brings them to a world just before the command that moves the player.

**Overview of the factory.** Protocol 195. `LookOver` (client message 15) asks how the own factory stands; the server answers with `Overview` (75) as soon as it has looked through it, at home only: goods that machines wait for, and places where trouble begins, each at most 12, with kind and place, because they may be out of sight.

**Two sizes.** C interface version 8. `FfFrame.scale` says how many times larger the land is than what is built, 1 in most worlds. All places and lengths in `FfFrame`, `FfHands` and the questions stay in steps of the simulation, which are the millimetres of a small builder; `ff_land`, `ff_tile`, `ff_buildings` and `ff_cover` are in those of the land. `FfMe` and `FfBody` end with `body` (how large to draw them in this picture beside the land, already eased), `body_before` and `body_changed`. `FfDraw` gives the list of what is built with its `scale` and its nought (`east`, `north`, in squares of 64 m), and in `land` a second list of what is as large as the land; when the nought or the scale changes, everything comes anew. In Unreal only `FFPlace.h` divides by the scale.

**Feet and steep places.** `FfLook` has grown at its end: `feet` are those that a block or section would get on uneven land (place on the ground and height), and with `FF_TOO_STEEP` `steep`, `steep_mm` and `steep_most_mm` tell the worst place of the land, how far it lies above (or, negative, below) the underside, and how far it may. Older headers just do not see them. What stands gets its feet as rows of the kind `Leg` in `FfDraw`, with the models `machine_foot` and `machine_post`.

**Impossible corners.** With `FF_TURNS_BACK`, `FfLook` tells the corner that can't be built (`bend_at`) and, when there is one within 2 m of the aimed end, the nearest end that works (`bend` 2, `bend_end`).

**Clockwork hound.** Protocol 178. A hound is a mount of the transport kind `hound`, so `Mounts` and `Rides` carry it and `Take`, `Put` and `Remove` work on it; `Mount.hound` tells its keeper, whether it stays, follows or fetches, what is left of its spring in percent, and whether it growls; other teams get no keeper and only 0 or 100 for the spring. `Heel` (100) lets it follow, stay, or winds it up; `CallHorse` sets it down from the bag, sends it to fetch, or calls it back. The event `Hound` (119) tells its team of growls, goods brought, winding and running down. Save section 68. C interface version 5: `FfVehicle` ends with `hound, wound, growls, minder`, and `FF_USE_HEEL`, `FF_USE_STAY`, `FF_USE_WIND` are new.

**Trunks, stumps and public ground.** A tree, rock or bush gives its pieces by sort and size, the same to small and tall. The last blow on a rock or bush brings `felled_bonus_pct` more; a tree keeps that much in its trunk (save section 85, only while a trunk lies), which `Chop` at the same foot saws up, one piece a stroke when small and `trunk_load` when tall. `FfFallen.lies` (client-lib) says whether the trunk is there. `FfLook.leans`/`leans_at` (at its end): 1 the block or section stands where a tree or rock stands, 2 it leans against one (within `ff_api::LEANS_MM`). Where `scale` > 1 a stump stays solid (`ff_terrain::Cleared`) and nothing is built into a standing trunk, stump or rock; at scale 1 as before. `Map::public(x, z)` names road, water or a place from the start, and `Map::bridges(box)` says whether a floor there carries a way over water or a road, so that it is a bridge and no roof.

**Pocket, ground and homecoming.** Protocol 129. `Pocket` (81) moves things between the bag and the safe pocket, only in a round; `DropItems` (82) lays things at the feet, in a round or at home (see below); the `Round` message tells what is in the pocket. What lies on the ground comes as `Parcels`, to its owner alone while it still belongs to their trip. `BroughtHome` (event 102) tells a player once, at home, what the trip gained; until then it is in save section 45. `Ready` carries the kind of thing a player asks for, and `TeamWants` (server command 34) tells the round; it is in section 46. Protocol 137 adds event `WagonsSetOut` (105). The king's wagons come as `Carts` of nobody's team; `ff_api::wagon_of` tells which wagon a crate among the chests of `Round` is on. They are saved in section 50. A map has them when it has places `wagon_halt`; its last road is then their way. Protocol 142 adds event `FloodRises` (109). Places `flood_from` and `flood_to` are corners of a hall that floods; `Map::water_at` in `ff-terrain` works out the water on both sides, and `ff_floods` hands it to the engine.

**Noise.** Protocol 189. A site hears the sum of its working machines; how far is worked out from it. Site change `Muffle` (32) keeps copies equal, player command `Muffle` (96) asks for it, event `Heard` (116) tells the team, message `Noises` (68) tells neighbours. Which machines are muffled is saved with the site, and the sums in save section 62, only while there are any.

**Hedgeweaver.** Protocol 253. Player command `PullWeaver {entity, weave}` (121): the lever of an own loom, for somebody small within reach; refused while the team is raided, and with `NoWayOut {pos}` (19) if nobody would get out from under the skin. Event `WeaverGaveUp {loom, pos}` (143) to the team when somebody tall stood in the way of a growing skin for too long. Skins are save section 84.

**Skins told.** Protocol 254. `Cover {loom, at, low, width, first, more, mine, door, runs}` (87): the squares of a skin near the player (within the sight of buildings, by the nearest side of its rectangle), row by row as runs of `{count, kind, top}` (kind 0 none, 1 skin, 2 fringe); `door` is the passage square, only for the own team and raiders of a running raid. `CoverPart {loom, now, grown}` (88): how far it is. `CoverGone {loom}` (89). The client walks on them by `Skins::walks` of `ff-building`, as the server does. `ff_skin` in `ff_client.h` hands the drawing the arrays of `FFSkinShape::Field`. Strangers are not told what is under a closed skin: buildings, bodies, animals, parcels, events, noise, offers of a yard (`World::hides` and `World::veils`; every place in `guest.rs` goes through `sees` with them). In a world of a larger scale the skyline and the clock over a start are the own team's only, and the offer of another team is told near its yard.

**Clockwork apprentice.** Protocol 204. Player commands `Teach` (97: it watches the player, or has seen the whole round) and `Wind` (98: by hand, or with a Winding Spring), event `Apprentice` (117) for its team: learned, lost sight, run down. Save section 63. In the C interface the apprentices are among `FfFrame.bodies`, numbered from `FF_APPRENTICES` on by their stands, and `FfHands.use_would` has `FF_USE_TEACH` and `FF_USE_LEARNT`; `FF_KEY_RAISE` winds.

**How far a team is.** Before a group is admitted to a round, `TeamAhead` tells the round the stage of its team at home and which goods of the loot tables it can make. Without it a team counts as one of the first stage.

**Stacks.** Brought and own goods are not mixed in one stack until the hand-over is done, so a returning host knows which are which. Things used up during a trip, such as bandages, come back if the host is lost. That is accepted.

**Many quick crossings.** During a raid hour people go back and forth, and a team attacks and is attacked at the same time. A home world is then host and home at once. That is no special case: every crossing is its own trip, a body is in one world only, and a new trip can start only when the last one is settled. Because the client already holds both connections, a crossing costs a few disk writes. How often someone may cross is a balance number, so that a portal is no escape from a duel.

**The hour ends while someone is crossing.** Not yet admitted: refused, back home with everything. Already admitted: step 6.

**Restoring an old backup of a home world** is an operator's action. For each trip the backup does not know, in order: remove what was brought, add what came home. For trips it hosted: remove what visitors took out, add what they left. What does not match is listed.

**The ledger itself** (`crates/ledger/`) writes every change to two disks on different machines before it answers. Both copies are the same file; each entry proves everything before it. An entry goes to the second disk only when it is safe on the first. After a crash the copies mend each other, one entry that nobody heard of is cut off, and anything worse is refused and waits for an operator. After a failed write it answers nobody until it is opened again. If it cannot be reached, nobody can cross; players inside keep playing, those who got out wait in the outbox, and no round is deleted before all its trips are settled. Before it is deleted a round is shut in the ledger, which opens no trip to it from then on and says how many are still open. Without that, a trip whose opening came late would wait for a round that is gone. It keeps lines for as long as the oldest backup of any world that took part, and at least 90 days.

**Who may do what.** Every server has its own key. Only the home of a trip may open it, only its host may cancel or close it, only an operator may void it. This holds as long as all servers in the network are ours. A world that a player runs on their own computer can't take part in trips.

**Updates.** The ledger notes the content hash with each trip. A host accepts only its own. Before an update no new trips open and running ones end. Renames also apply to parcels.

**Unique things** (machine key parts, weapons with a tier) carry their own number, made like a trip id. A nightly check across saves and ledger reports any number that occurs twice.

**Checked:** [transfer-proof/](../proofs/transfer-proof/) tries every order of these steps, with crashes that lose what is not on disk, refused arrivals, and a host lost at any moment. Two searches: two players who meet and swap (104,584 states), and one player crossing twice in a row (36,345 states). In every state each item has exactly one place, and every state can still finish. Leaving out any of five rules is noticed. The test thread wrote an [independent second model](../proofs/crossing-model/README.md) with late, lost and repeated requests: 111,252 situations, no copy and no loss. Not covered: stacks and amounts, groups, old backups, the ledger's own failure. It checks the design; the real programs get the same test, killed at random moments (F15).

## 9. Lobby: raid hours and extraction rounds

Decided by the person: each team decides for itself. It signs up for the next full hour at any time of day, raids have a fixed length, and there are no fixed shares of attackers and defenders. Extraction rounds come as solo, duo and squad. **Everything marked * is a starting value or proposal, and lives in the balance files.**

**Raid hours**

- `SignUp {hour}` is one member's yes. When half of the active members* agree and are online as sign-up closes, 5 minutes* before the hour, the whole team is bound. Until then each can take their own yes back. A team that did not sign up can't be raided from another world.
- When sign-up closes, each world sends the lobby its teams: team id, stage, strength, players online, content hash. Nothing about bases or stocks.
- The lobby matches single teams of different worlds at the same stage and of similar strength*, not the same two again within a week*. No fitting partner: no raid this hour, and the team is told.
- **Similar connections.** Close combat is the one place where delay decides: in the fight code an honest player with 100 ms wins 36 to 38% against one with 30 ms, and 28 to 30% with 200 ms. No fight rule can cure that without paying those who fake a slow line, so the lobby has to. While it looks for a partner, the raiders' clients measure their delay to the servers that come into question. The *gap* is the middle delay of the raiders there minus that of the team at home there. The lobby widens its search every 45 s*, while there is time before the hour:

  | Step | Stage | Strength | Gap at most |
  |---|---|---|---|
  | 1 | same | similar | 40 ms* |
  | 2 | same | similar | 70 ms* |
  | 3 | same | any | 70 ms* |
  | 4 | one apart | any | 70 ms* |
  | 5 | one apart | any | 120 ms* |

  Beyond that there is no raid rather than an unfair one. Two teams that are both slow fit each other. A delay counts as the lowest quarter of what was measured in the last 7 days*, so adding delay for one evening changes nothing. The chances at 40 and 120 ms are not measured; between the measured ones they come to about 43 and 33%.
- For extraction rounds the same holds between groups, with 70 ms* and then 120 ms*. A new team is offered worlds in the order of their delay.
- A match has an id and both worlds must confirm it; otherwise both teams go back to waiting for another match. Repeating a message changes nothing. The lobby states start and end in real time, and each server turns them into the logged commands RaidOpens and RaidCloses. A server that is down at the start has the raid called off. One that goes down in between comes back within the same hour or the raid ends for both.
- A match has a direction: this team may raid that one. In the same hour a team can be the raider in one match and the defender in another, against the same team or a different one*. So it can attack and be attacked at the same time. Players cross freely in both directions, as often as the balance allows*.
- Until the lobby exists the server gives `MatchHere {hour}` at the full hour, and the world matches its own teams. Such raids need no trip and no ledger: the raided team's land is "the other side". Broken walls reach clients in the message `Doors`: something without a leaf that is open is broken, and shut means it stands again.
- What happens to someone who is still on the other side at the end is a rule of the raids crate, not of the lobby.
- Length: one hour*.

**Extraction rounds.** Three queues: solo (1), duo (2), squad (up to 4*). They never mix. Every member of a group has to accept. Each player has their own trip, so one death never costs a friend's bags.

**If the lobby is down**, running raids and rounds go on. Only new matches wait. Trips between two servers wait too: the lobby keeps their ledger.

**Raids between servers** (`ff-server --lobby ADDRESS#FINGERPRINT`, `ff-lobby DIR`; the server prints its line for `DIR/worlds`). The raider's `Cross` in the home world, then `Depart`. The home server tells the lobby who crosses (`Cross {trip, raid, name, ticket hash}`), opens the trip in the lobby's ledger (`Ledger {request}`), and gives the raider at its door the message `Abroad {address, ticket}`. The other server asks `Visitors`, lets in who shows the ticket (log entry `Visit`, with the ledger's goods), and closes the trip when they leave; home then takes what the ledger says. When they attacked, fell or broke a wall, it closes it with `CloseRaid` instead, and home hears of that in `RaidedThere` just before `TripEnded`. Update the lobby before the servers. The address handed on is where the server listens, or what `--found-at` says: needed when it listens on 0.0.0.0 or behind a router. A visitor who can't come in any more has the trip cancelled. A raider whom the other server never gets comes home when that raid is over.

**Stolen part.** `Steal` takes the key part out of a machine's highest tier. The machine keeps running one tier lower from the next tick on, and what it had inside stays inside. At most one part per machine is missing at a time*. `PlacePart` restores the tier.

**Walls** have health and cost upkeep, paid from a storage in range that belts can fill (`structures` and `upkeep_range_cm` in the content format). Without upkeep they lose health slowly*.

**Messages** of ledger and lobby, all with `version, server id, request number` and signed by the server's key:

| To | Message | Answer |
|---|---|---|
| ledger | Open {trip, player, host, items, content hash}, Cancel {trip}, HandOver {epoch, number, from, to or host, items}, Close {trip, items}, CloseRaid {trip, items, attacked, fell, walls broken}, Shut {} (nobody comes here any more), Void {host} (operator) | the line as it now stands, or for a hand-over yes or no; a refusal: unknown, not yours, ended otherwise or other contents, too old, invalid, host lost (`crates/protocol/src/ledger.rs`) |
| ledger | Get {trip}, ListFor {world, since} | lines |
| lobby | Teams {hour, list}, Confirm {match}, Queue {size, group, content hash}, Unqueue | match, round address, or "nobody found" |

Every request can be repeated safely.

### Expedition world commands (simulation core, v2)

The server starts a fresh world with the map pack and opens one round before the first step. Join gives each connection a local player number. Until Admit succeeds the player has no body in the round. The server translates the ledger's item names into local numbers after checking the content hash. Admit takes the whole group with those numbers and trip ids. After refusal the server sends TurnAway for each unadmitted trip. Entrance order follows group order in the pack.

Take names a chest by its one-based index among all pack spots. The round saves its remaining contents. Take names a pile by 2^31 plus its number; a pile of a trip the ledger has not closed yet is refused as busy. Guards fight as players number 2^31 plus their spot's index. Settlement and departure requests may leave the server only after the log is flushed. Settled acknowledges a persisted close or cancellation. TripEnded collects the ledger's final list at home, where Join brings the player back. These commands affect simulation, server replay, saves and ledger integration. The player command bytes are unchanged.

**Factory logic.** Protocol 195. `Wire` (command 107) ties a signal rope between two things of the team or cuts it: from a store, tank, belt or machine to a watcher, or from a lever, watcher or signal gate to a gate or to something with a switch. The player stands within reach of one end, and the ends are at most `signal_reach` metres apart. `SetSignal` (108) says when a watcher (full, empty, carries an item, works) or a gate (all, any, neither) is on. In a mirrored site they are `SiteChange` 33 and 34; the ropes stand at the very end of a saved site, so older saves load. What the signals do with switches is worked out by each mirror itself and never sent.

**Guilds, master works, refining.** Protocol 224. `TeamNews.guilds` tells each member's `Calling`: main guild, guild at the side, and which master works they have ever made and have in use, so that a client knows all their gifts by itself; `TeamNews.members` counts the team, because somebody alone may take a second guild from the start. `Guild` (command 114) and `Refine` (115) are asked of the server; `SideChosen` (event 138), `WorkMade` (136) and `HandLent` (137) are told. What a machine gains runs inside the factory as `SiteChange`s of the same tick for everybody: `Learnt` (36) carries the crafts that a new master work changes on all machines of its maker, `Refine` (37) the steps of one machine. Save section 77 holds what goes beyond the main guild; a save without it has none.

**What lies under the ground.** Protocol 225. `GroundSeen` (server message 79) tells what a team knows: its veins and whether it knows how rich they are, the lodes it has found, and what rods have said; `Rod` (80) tells a prospector what their own rod looks for and until when they listen. `Ground` (command 116) asks to seek an ore or to listen; `Listened` (event 139) and `VeinFound` (140) are told to the whole team, and somebody who listens is seen doing so (`Doing::Listening`, 35). A client only knows a vein of its map as found once `GroundSeen` says so, and a lode not at all before. Save section 78 holds it; a save without it has every vein on every map. See [GROUND.md](GROUND.md).

**Skills that grow.** Protocol 226. The team news (`FolkNews`) carry `grown`: for every skill that somebody has ever worn its number and how far it has grown, ten times the grade and the tenths of the way to the next one. `SkillGrew` (event 141) tells the player alone that one of theirs has reached a grade. The client changes percentages and balance numbers for its own player by the same rule as the server (`Content::tuned`). Save section 79 holds the practice of each skill; in a save without it nothing has grown yet. The content of a skill has new optional fields, so the content kept with older saves still loads. See [SKILLS.md](SKILLS.md).

**Two scales.** Protocol 244. `Welcome` ends with the scale of the world. Save section 83 holds it together with who is small; a save without it has scale 1 and everybody tall, and the map pack is the same for every scale. Protocol 249: `Grow` (command 120), `Sizes` (message 85: who in sight is small and who just changed, only what is new to a player), the act `Shrinking` (36), refusals `OnlySmall` (18), `NoRoomToGrow` (20) and 21 to 24. Where the scale is above 1, what places, changes, loads, empties or takes away a built thing is refused to a full-size player (`PlayerCommand::needs_small`).

**A goal of the team.** Protocol 227. `Aim` (command 117) sets what the whole team works for: an unlock, a great delivery, or nothing; any member may. `AimSet` (event 142) tells the team who set it, and the team news carry it as `aim`. What is done or can only be found is refused. The server takes a goal away when it is reached, also when a save is read. Save section 80 holds the goals and is only there while some team has one. The screens have a new question, `goal`: what the goal is, the next step of the way there and what is missing for it. An unlock in the content has the new optional field `like`: the thing it gives that stands for it in a picture. The wish `buy_unlock` now brings whatever the player carries of what is missing, so several can pay for one unlock.

**Tools of parts.** Protocol 228. A `PieceLook` (what others see of worn gear) carries `parts`, the first parts of the tool in the hand, packed as in `Piece::parts`; it is 0 for everything else. `CraftAct::Refit` changes the first parts of an own tool. In `GearNews::Kit` a place from `CHOSEN_TOOLS` (16) on names the tool of each kind that goes before others. The content has a new kind, `tool_parts`, and gathering by hand takes `spade` and `sickle` as tools. The screens have a new question, `tools`, and the wishes `parts_make` (now also for tools), `parts_refit` and `parts_wear`. `FfFrame` grew at its end: `tools` and `tool_count` say for each player in sight with a tool of parts in the hand which head, metal, haft and binding it has (each number plus one, 0: none), and `own_tool` is the own one, there at once. See [TOOLS.md](TOOLS.md).

**Gathering while a key is held.** Protocol 230. `StopGathering` (command 118) ends `Mine` and `Chop`; the client sends it when the key is let go, the look leaves the thing, a menu opens or the window loses focus. `Mine` and `Chop` are refused with `NoRoom` when the bag has no place for one more piece. Others see `Doing::Gathering` end in the same tick. Finds and chests of the land come only through `PickUpFind`; nobody gets one by walking past.

**A private home says so.** Protocol 233. The answer to `Ask` (server message 16, `World`) ends with `private`: the home of one team for good (save section 82). `Client::is_private` gives it. The start menu keeps it for each world, and the save wins over what the list of worlds says. `{"ask":"saved","world":id}` answers `{"minutes": n}` since the newest save of a world of one's own, or null.

**Invitations to a private home.** Save section 89 (only when there is something in it): the invitations that wait, by name (code, rights, end in seconds since 1970), and the rights of those who have some. The rights are a byte: 1 stores, 2 taking down, 4 trade; who has no entry has all. Owner wishes `Invite`, `Revoke`, `SetRights`; menu wishes `invite` `{name, store, dismantle, trade, hours}`, `revoke` `{name}`, `set_rights`; `{"ask":"invite"}` also gives `private`, `invited` (name, store, dismantle, trade, hours_left, line) and for each person `store`, `dismantle`, `trade` and `out`. In a private home the answer to `Ask` holds no name and no teams, and the full `World` message comes before `Welcome`.

**The land of a private home.** Save section 90 (only private homes): the hash of the map pack it was begun on. `Server::land_changed` is true when the map of now is another; the menu then says `land_changed`.

**Giving at a great event.** Protocol 231. `GiveToCall {item, amount}` (command 119) hands goods from the player's own bag over for the team at the great event where they stand; before, they left every bag there by themselves. The server takes no more than is still asked for and refuses it from afar, outside the event's time, with another good and once the prize is won. The client works out from `Calls` and the bag what the use key would give and what stays: `Client::call_takes`, `FF_USE_GIVE`, and `gives` and `keeps` in the screens' `Call`. No change to saves.

**Figure.** Protocol 235. `Look` has a ninth choice, `figure` (0 the worker with the other choices, 1 the Smith, 2 the Millwright), in the two highest bits of its first byte, which were always 0: old looks and saves read the same. The menus and `ff_api::Look::of` take nine numbers.

**Knockdown, tackle and clinch.** Protocol 238. Also `Ducks` (10: how far they lean, and whether the guard is up) and `Kicks` (11), buttons 8 (duck) and 16 (kick) in `Fight` and swings, and in `ff_client.h` `FF_DUCKS` to `FF_DUCKS_GUARDING` (18 to 22). A blade that others see (`SwordDoing`) may be `Down` (8: knocked down, with what they do there) or `Holds` (9: joined to another one, with what they are in it and what they begin). In `ff_client.h` these are `FF_KNOCKED_DOWN` to `FF_IS_PINNED` (8 to 17); in a hold `spent` says what they begin. Fighters in a save carry the new numbers only when one of them is not zero, so older saves load and one without a hold or fall has the same bytes as before.
**Hand crank.** Protocol 256. `Crank {machine, on}` (command 126) takes hold of an own hand crank within reach, or lets it go; the client sends it off when the use key is let go or the eyes leave it. One player per crank and one crank per player. The server lets go for who walks off, falls, draws a weapon, steers a spider or leaves. A held crank is `SiteChange::Flow` with 101, a still one 100. Save section 95 holds who holds what and is only there while somebody does. `FF_USE_CRANK` is 49.
