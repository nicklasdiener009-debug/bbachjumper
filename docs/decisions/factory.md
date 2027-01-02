# Decisions: factory

**2026-12-22, shaft networks are settled once a tick.** Adding a shaft joins the smaller network to the larger one at once. Removing one only marks the network. At the start of the next tick, marked networks are found anew and weighed, so any number of changes costs one look at each. Until then the percent shown is the old one. A save made in between leaves these networks out, and loading marks them again. The other way, weighing at every change, cost 15 ms per shaft at 40,000 machines.

**2026-12-22, an update of the content never takes items away.** If something inside a machine no longer fits its recipe, or the recipe has moved or is gone, the machine loses the recipe and everything inside is parked. Parked items can be taken by hand, come back with a new recipe or on removal, and hinder nothing. A generator parks only what is no fuel any more. A run goes on with the inputs it took, so these are saved with it. Refusing the save, as before, would have cost the player the whole site.

**2026-12-22, a belt keeps the speed it was built with.** A new belt must have the speed of its kind. One from a save may differ, because the content has changed since. Changing it on loading would move its goods.

**2026-12-22, what can't work yet is refused.** Machines with a second supply and mergers with a priority can't be built. In a save, the machine stands still and the merger works as a plain one.

**2026-12-22, a pin breaks after 15 seconds of too little power.** The seconds are counted when the network is weighed, once a second; one weighing with enough power starts the count anew. Networks that are joined share the longest count and a broken pin, and both parts of one that is cut keep it. Putting the pin back weighs the network with the next tick, so with a load that is still far too high it breaks again at once. A machine that hangs on no shaft has no pin.

**2026-12-22, a factory knows whose things are and who is online.** Machines and junctions carry their team, and shafts join only one team's. The world tells every site when the first player of a team comes and the last one leaves. Mirrors get this like any other change. The other way, asking the world while weighing, would have made mirrors guess.

**2026-12-22, speed goes into the pace, not into the work.** A tick does speed times power times rate, and the work of a run is the same at every speed. So a change in the middle of a run loses nothing, and what is left over at the end counts for the next run. The limit is 100% until there are speed parts: `PARTS` in `node.rs` is the number that will come from the machine then.

**2026-12-22, every exit of a junction has a place for one item.** Without it a slow exit got only what arrived while its belt was free: 50 a minute instead of 60 behind a belt of 150. An arriving item goes to the exit that has waited longest. Exits that would be empty before the next item can come go first; without this, a few mixes of belts lost 2.5%. Mergers have the place too: belts of 60 and 100 into one of 150 carried only 120 before. What waits there keeps its exit when the filter or the belt changes, as if it were on the belt already.

**2026-12-22, five filters for the exits of a sorter.** Nothing, anything, named items, what no exit names, and overflow: what no other exit has room for at this moment. "Whatever fits nowhere else" can mean either of the last two, and players need both. `Unnamed` goes by the filters alone, also when a named exit is full or has no belt, so a product never shows up where nobody expects it.

**2026-12-22, a network taken apart lets go only of its own nodes.** Its list can still name the place of a machine that has gone, and a new machine there can hang on another network already. Until now it lost that network and stood still, but only until the next load, so a mirror could differ from the server.

**2026-12-22, a junction has at most eight exits.** What waits at them lies inside the junction and not in lists of its own, because each list elsewhere in memory costs time in every tick. No content has more than three. The full world of 40,040 machines takes 8% more instructions than before pins, speeds and sorters.

**2026-12-22, how pipes work.** Pipes, tanks and openings of machines that hang together share out one liquid once a second. Pipes themselves hold nothing: liquid is only in tanks and machines, which have room for at least two runs and two seconds of work. So a save needs only the pipes and what is inside, and cost depends on machines and tanks, not on the length of pipes. What is in the tanks decides which liquid flows; if they are empty, the first liquid that a machine has ready and that somebody wants or a tank can keep. An independent review showed that a machine that only could make something must not count: an idle kiln blocked the water of everybody else. Everything else waits where it is, so two liquids never mix, and joining two tanks with different liquids is refused. By-products go first, then water from the ground, then tanks; where machines give liquid back, a spring fills tanks only to half, and fuller tanks are used before the spring, or everything would jam. Amounts are whole litres, not millilitres as planned: recipes and extractors count in whole litres, and what division leaves over goes to the first ones.

**2026-12-22, liquids and hands.** Nobody can take out or pour in a liquid by hand; barrels are for that. Taking down a machine or tank, or changing a recipe, loses the liquid inside. It counts as used, so the books still balance. Belts carry only solids.

**2026-12-22, a better tier is bought first and gets its key part second.** `Upgrade` pays the tier's goods and `PlacePart` puts the part in; between the two the machine works like the tier before. A machine without its part can't get the next tier, so at most one part per machine is missing, and it is always clear which. The parts of the tiers below are built in for good: a thief gets only the last one. Speed and power change with the next tick, and the run that has begun goes on. For a generator the speed is what it makes and the power what it burns, both from the same tick on.

**2026-12-22, removing a machine gives back all its tiers.** The goods of every tier and the key parts that are in come back with the rest, like the building costs do. So moving a machine costs nothing, which the players of such games are used to.

**2026-12-22, how pipes branch.** A pipe cross has four openings, and each works as an entrance or an exit, so players never have to think about which side is which. To the simulation it is a tank without room: everything on its pipes hangs together and shares as described above, whoever lacks more gets more. It holds nothing, so there is nothing to lose when it is taken away. The other way, separate splitters and mergers as for belts, would have needed two buildings for one job. A review measured that large networks without any tank took time that grew with their square, when all had enough; each liquid is now looked at once. Two makers of different liquids on one cross without a tank: the first one that somebody needs flows, the other waits. That is the player's to solve, with a second line of pipes.

**2026-12-22, a better tier is bought first and gets its key part second.** `Upgrade` pays the tier's goods and `PlacePart` puts the part in; between the two the machine works like the tier before. A machine without its part can't get the next tier, so at most one part per machine is missing, and it is always clear which. The parts of the tiers below are built in for good: a thief gets only the last one. What is noted is that a part is in, not that none is missing: when a later version of the content gives a tier a key part, it has to be bought. Speed and power change with the next tick, and the run that has begun goes on. For a generator the speed is what it makes and the power what it burns, both from the same tick on. Oil burns up in one or two ticks, so what a piece lacks to the end of a tick is taken from the next one, and a tick may burn several: a review found that better oil engines got a quarter of their oil for nothing.

**2026-12-22, removing a machine gives back all its tiers.** The goods of every tier and the key parts that are in come back with the rest, like the building costs do. So moving a machine costs nothing, which the players of such games are used to. From signing up for a raid until it is over, no key part moves: such a machine can't be taken down or raised, and no part is put in.

**2026-12-22, why a machine stands still, and how much it works.** `State` got two more reasons: not connected, and a generator without fuel; the numbers of the others stay. `View::about` names the first product that is missing, has no room or finds no exit. The share of working time is noted only when a machine starts or stops, in seven parts of 10 seconds, so it covers the last 60 to 70 seconds and a machine that goes on costs one comparison when it is woken. Slow work counts as work. It isn't saved or hashed: a loaded site and a mirror that was sent again start to count anew. The other way, saving it, would have made every site larger for a number that is right again after a minute. What a network gives and needs is added up when a window asks. The most its machines could use counts all of them at the speed that is set, also those switched off or without a recipe, because each of them can be started at any time. What they ask for is given behind a broken pin too, so that a player sees whether it would break again.

**2026-12-22, many things go at once, and a parcel holds the rest.** `RemoveMany` takes down up to 50 marked things or none. They are a set, written in rising order, so it can't matter which was marked first. What the bag can't hold waits in one parcel at the player's feet, for the whole team, and it falls when its floor goes. It is no body: people walk through it and build over it, and then reach it at the side of what covers it. A team has at most 20; after that a removal that needs one more is refused with `NoRoom`. `Remove` keeps its rule and is refused when the bag is full: a single thing can be left standing without harm, and nobody gets a parcel without asking for it. A client that wants one sends `RemoveMany` with one thing. Horses and hand carts can be among the marked things; carts on routes and routes can't, because a route has to be empty first and the order would matter. Parcels are section 11 of a save, written only when there are some, so older saves load and a world without parcels saves as before.

**2026-12-22, how pipes branch.** A pipe cross has four openings, and each works as an entrance or an exit, so players never have to think about which side is which. To the simulation it is a tank without room: everything on its pipes hangs together and shares as described above, whoever lacks more gets more. It holds nothing, so there is nothing to lose when it is taken away. The other way, separate splitters and mergers as for belts, would have needed two buildings for one job. A review measured that large networks without any tank took time that grew with their square, when all had enough; each liquid is now looked at once. Two makers of different liquids on one cross without a tank: the first one that somebody needs flows, the other waits. That is the player's to solve, with a second line of pipes.

**2026-12-22, engines that need water.** An engine takes the water for a whole piece of fuel together with that piece, rounded up to whole litres, and doesn't start one without. So nothing has to be weighed in between, and an engine never stops halfway. Fuel counts as burnt, the water as used. It waits when either is missing, and its network then has less force: whoever drives a water intake only with the engine that it feeds has to start it again with a wheel or a mill, as in reality. Engines that leave something behind, such as clinker, are still refused. A switch weighs its network anew in the next tick; when that waited for the second, an engine switched on for that one tick gave force all the time for a twentieth of the fuel (found by review).

**2026-12-22, where wheels and windmills stand.** A water wheel stands where the water in its middle reaches above its floor and its axle stays dry; the map says so to the server and to the client alike. Whether the water runs isn't asked yet: the map doesn't know. The real map has some hundred thousand such places, the nearest 400 m from a start, so force comes home through a long shaft, or the machines go to the brook. Windmills stand anywhere and give their average all the time, until wind that swings is built.

**2026-12-22, far-away factories stay computed every tick.** Measured with 40,040 machines and 54,340 belts on 20 sites
(release build, one thread): 1.2 ms a tick on average, 99% under 1.5 ms, worst 4.3 ms, against a budget of 3 ms; saving
all sites takes 4 MB. Long batches for far sites would save about three quarters of that, at the price of sites that
lag and must catch up before anybody looks, saves or enters. Not worth it now. Build it when the speed test goes over
half its budget again with bigger factories.

**2026-12-22, faster machines cost Winding Springs.** A machine takes up to three; each raises the highest setting by 50%, to 250% with three, and the speed curve makes the force grow faster than the speed. They have slots of their own next to tool, drive and mount, so nobody gives up a part for speed. They work at every tier. In a save they stand in a block of their own after the others, so older saves load as before. A setting above what the springs allow comes down when one is taken out, or on loading after the content changed.

**2026-12-22, the priority merger.** Its entrances don't take turns: the first in the order of its ports goes first, the next only when the first has nothing. So the player sets priority by where each belt comes in, with no setting to save or send. A priority merger in an older save now works this way. It holds one item for its exit like every junction, so a later entrance can slip one item through while the first belt moves up.

**2026-12-22, splitter shares.** An exit of a splitter can have a share of 1 to 8, the others have 1. In each round every exit gets its share; when nothing that is open still has something to get, the next round begins, so a full belt never stops the rest. It is a new kind of filter (`Share`) with the same command, so only a splitter with shares saves anything new and older saves load as before. Filtering stays with sorters.

**2026-12-23, how much a pipe carries.** A main is shared out as before, then cut to what fits: its pipes are read as a tree from the spot where most of them meet, pipes side by side add up, and a pipe that closes a ring adds nothing. What is near is served first and what shares a pipe shares it by what each could do. The tree is made only when pipes change and used only when more wants to move than the narrowest pipe takes, so most mains cost nothing extra. With pumps in the body, or openings higher than somebody who gives can reach, what does not fit stays where it is for that second and pumps lift no more than gets on; only a flat main without pumps makes it up from elsewhere, so elsewhere a source behind a thin pipe can leave a taker short for good. A true flow through rings was not chosen: it costs far more in large mains, and a second pipe beside the first already doubles what goes through. Barrels and tanks are as before.

**2026-12-23, the power grid.** A weight tower or millpond wheel holds its charge in watt-ticks, fills from what a net has left over (the millpond wheel also from its river) and gives it back up to its limit before anything slows. A shaft clutch is a gearbox that can be open. It has a rank from never to third: a net that is short opens its lowest ranked clutch before the pin strains, and only a player closes it again. Wind that swings is not built.

**2026-12-23, seasons.** The year has four seasons of 192 minutes (four game days), spring first, the same in the whole world. A season follows from the factory tick alone, so nothing new is sent or saved and it is known in advance. It changes how fast fields grow and how much force water wheels and windmills give: spring 100/100/100, summer 125/75/80, autumn 110/110/115, winter 50/90/130 percent (fields, water, wind). The numbers are balance data (`season_*`); `season_minutes` 0 turns seasons off. Raids and fights are not changed: night, mist and rain already act there. The land shows it too, see below.

**2026-12-23, regions' own materials.** The map and recipes already give each region materials of its own; the map screen now names them under each region, read from the ore places themselves.

**2026-12-23, the land through the year.** In Unreal the meadow dries in summer, leaves and low growth turn in autumn and stay brown through winter, and snow lies on flat ground, roofs, rocks and crowns in winter. Each comes and goes over the first quarter of a season. `Content::season_look` gives the three shares, they reach the engine with the weather (`FfWeather.dry`, `turned`, `snow`) and `AFFLand` passes them to the materials of `Make/brook.py`; colours are in `Make/land_numbers.py`. Films hold them with `-FFWeather=snow=1`. Snow only changes the look: it stops nobody.

**2026-12-23, openings for belts and floors that reach out.** An opening is a building piece of its own (a wall or floor with a hole), not a setting on a wall: a raider sees it and nothing new is saved or sent. The wall's hole is 1.2 m wide from 0.6 to 2.2 m, lower than a player is tall, so nobody gets through. The floor's hole is 1.1 m square; a player can drop through it. A floor holds on to a floor at its height that shares part of a side, without a limit on how far it reaches.

**2026-12-23, the power grid.** A weight tower or millpond wheel holds its charge in watt-ticks, fills from what a net has left over (the millpond wheel also from its river) and gives it back up to its limit before anything slows. A shaft clutch is a gearbox that can be open. It has a rank from never to third: a net that is short opens its lowest ranked clutch before the pin strains, and only a player closes it again. Wind that swings is not built.

**2026-12-23, pumps and height.** A machine or tank pushes its liquid 6 m above its opening (`pipe_push_cm`). A pump draws its force from a shaft, sucks from up to 7 m below itself and lifts to its own height plus `lift_cm`; without force liquid only runs through it, one way. Mains joined by pumps are shared out as one body, so a pump never takes what nobody behind it wants. The Deep Shaft is a stage 3 mine whose water stands below ground: it stops unless a pump takes the water away. Sites save pipe heights as a list after all others, so older saves load as before.

**2026-12-23, walking on belts.** A belt is a floor only from above: whoever lands on it, or finds it a small step up, stands on it and moves with its goods. From below and from the side it stops nobody. Solid belts would have walled players in at every machine, and nothing new has to be checked against bodies when a belt is laid. It carries also while it has nothing to carry. Raids: a belt is a way up and in.
**2026-12-23, the guild of each player.** Free the first time from stage 2, later for a large price from the bag. A machine takes the craft of the last one who builds or sets it up and whose guild has that machine; others never take it away. Smiths: 25% faster furnaces. Weavers: every 8th run takes nothing. Millwrights: 25% more force. Carters: 25% more room in carts and saddlebags, belts carry 25% more (the fastest belt is already at its limit). Alchemists: every 8th run of a recipe with a by-product gives the main product twice, so no wiring changes. Each also works 50% faster by hand on its own goods. The numbers are in `content/source/guilds.json`. A check that no guild wins everywhere is still to be written.

**2026-12-23, nothing that runs all the time goes through everything that stands.** The buildings keep what each team has of
each kind (`Building::of_team`, `of_kinds`, computed, not saved). The lessons, the wall stores, the alarms and gates of a raid
and the pens ask that instead. Whether two machines are joined (`Building::leads`) is searched from both ends in turns, so a
new machine beside a large factory is answered at once. Measured with 39,200 machines: 5 teams, step with a factory tick,
99% 17.5 ms before, 1.4 ms after; server with 40 players (`ff-endure --serve 30 --players 40 --modules 196`), middle tick
8.8 to 5.1 ms, 99% 12.3 to 7.6 ms, worst 31 to 20 ms. The worst one left is the tick every 10 seconds that writes the whole
state for the hash. Traffic (8 kbit/s a player) and the save (3.6 MB) are far below their limits, so far sites still need no
simulation of their own.

**2026-12-23, the server tick with 40 teams.** Two walks through everything that stands were left: the squares of each
team's map, every 5 seconds and once per team, and the search for a Market Hall, once a second per team without orders. The
buildings now count the squares as things come and go (`Building::marks`), and the search asks by kind. Nothing anybody is
told or saves changes. Server with 40 players and 39,200 machines on a 4-core cloud machine, same run before and after:
tick 99% 58 to 17 ms, middle 12.6 to 8.6 ms. The check machines are about twice as fast (30 ms there before).

**2026-12-23, machines that ask for care.** Every machine part except the two sails now does what it says; the sails wait
for wind that swings. A part with a `supply` takes its goods over any belt into the machine or from a hand, up to ten pieces
by belt and a stack by hand. What a run needs is taken when it begins, in thousandths of a piece, so short runs waste
nothing. A run that begins without it has neither the part's extra speed nor its free runs, but still its price: the part
never stops the machine. Goods of a part that was taken out wait to be taken by hand. Trays count runs, so half a by-product
is given every second run. Engine parts sit in the first slot. The Tunnel Oven is timed cold: 80% when cold, 300% after four
minutes of work, and it cools as fast as it warmed. The pace of a run is set when it begins. The state stands in a list at
the end of a site, so older saves load, and nothing is written for machines that need no care.

**2026-12-23, heat from the neighbours.** A Waste-Heat Forge is 30% faster for each furnace of its own team that works within
1.5 m, up to three. The world looks once a second and tells the factory with the same change as guild clocks do, so there is
no new message. It does so half a second away from the moment players compare their copy of a site: a change after the
factories in that very tick made a right copy seem wrong, and it was sent anew.

**2026-12-26, surplus goods become keepsakes.** A Keepsake House takes any goods by belt or hand and once a minute turns
them into keepsakes, one for every 500 worth of goods (`keepsake_worth`). They pay for eight decorations and for nothing
else, so a team that makes none falls behind in nothing. The cheapest goods go first, never more than needed, and what
is worth less than one keepsake waits. It is a store like any other, so it needs no new command, message or part of a
save. For a raider's sack a keepsake weighs what was given for it; at its price of 1 a single raider would have carried
off a full house. A site's houses work half a second away from the tick in which players compare their copy of that site.
The help that machines get from their neighbours had the same fault on every twentieth site and now waits one tick there.

2026-12-26, brewed flasks and bombs: a recipe is the team's own list of parts, not a list we wrote, so the Blending Vat
takes one ready flask and the parts' costs from its store and makes what the page says. A full flask is one piece with a
few throws left. It is not worn and no workshop mends it. A cloud acts on both teams, and only the Sure Brew skill spares
mates. One flask takes at most a quarter of a life from each person it meets.

**2026-12-26, one page for the whole factory.** The page "Our factory" (F3) tells the team what is short, how many machines
wait for it and how much lies in the stores, and where trouble begins, each with its distance and direction. The server works
it out, because a client only knows the factory near its player. `Survey` in `crates/factory/src/why.rs` follows every machine
that stands still to its first cause, with the same steps as the card at a single machine (that code moved there from the
client core). It runs only while somebody asks, looks at 2,000 things a tick for all teams together, so that a very large
factory takes some seconds and no tick gets long, and its answer serves the whole team for two seconds. It changes nothing in
the world and is in no save. A machine that has worked nine tenths of the last minute counts as well fed, and one that
somebody switched off is no trouble by itself, only when others wait for it.

**2026-12-26: Machines react to each other through signals that work their switch.** A lever, a watcher and a signal gate
are placed like a clutch and joined by signal ropes. A rope is a setting between two things and not a line with ports: it
takes no room, needs no free opening, and any machine can hang on one. A signal does nothing but what a hand could do at the
switch, so there is no second way in which a machine stands still, and everything that knows a switched off machine knows
this too. All that is tied to one switch must be on; everything else (any, none) is said with a gate. Four times a second all
signals of a site move on one step at once, from what they were before: no order matters, a circle of gates blinks instead of
hanging, and each device adds a quarter of a second. A site without ropes pays nothing, and twelve thousand ropes on one site
cost about 0.2 ms in the ticks with a step. A clutch with a rank is only opened by a signal, because after a shortage only
a player closes it. When a rope is cut the switch stays as it was, and a watcher or gate without an input is off. Watched
belts may be replaced or split: the new belt is watched on. Not there: ropes are not drawn in the world and not part of a
blueprint, and a watcher counts nothing, it only says full, empty, carries or works.

**2026-12-27, all belts show from the start.** There are six belts and six lifts (60 to 600 goods a minute, each with its own
look), but the build menu told only those of the stage a team is in, so a new team saw two. Belts, lifts, pipes and shafts now
show every tier, one behind the other, each with what it carries and what opens it. Other things of later stages stay hidden.

**2026-12-27. The clockwork apprentice.** It fills the time between work by hand and belts: a player shows it one round
with their own hands (walk, take, put, chop, mine, craft), and it repeats exactly that, with real goods out of real
chests. No list of orders and no screen: whoever can do the work can teach it. It never makes anything out of nothing and
never does what its teacher could not. A belt stays better: it walks at 1.8 m a second, gathers a piece in 3 seconds,
crafts at half the speed of hands, carries six stacks, has to be wound (5 minutes by hand, an hour with a Winding
Spring), and a team has at most four. What it lacks it waits for, shakes its head and says so to whoever looks at its
stand. It hides during a raid, so it neither feeds nor carries off anything then. Its way is the one its teacher walked, so it needs no
search for a path; if something is built across it, it stops and says so. Other teams see it work, but not what it waits
for or how long it still runs. After the review: from
signing up for a raid on it takes nothing out of a chest, or an apron would be a safe hiding place; what only a player's own
skill lets them make it doesn't learn; a tree gives it only what is left of the tree; and signs on stolen goods stay on them
in its apron.

**2026-12-27. Ropes are seen, copied, and a clutch closes again.** The team sees a thin rope from the top of one tied thing to
the top of the other (from the middle of a watched belt), bright and knotted while it says "on", within 100 m. Nothing new
is sent: a client already has the ropes in its copy of the team's sites, and it has no copy of anybody else's, so a rival
sees the buildings as before and no rope. A rope is one stretched piece, left out far away, and only those that changed are
given to the engine again. A copy, a moved set, a step back and a blueprint keep the ropes among their own pieces and what
watchers and gates wait for; a rope that leads out of the set stays behind. Blueprints with either are version 2, the others
are still written as version 1. For a pasted copy to wire itself, tying a rope and setting what is waited for reach as far as
building, like a recipe; cutting and the switches still take a hand. A clutch now remembers whether it opened by itself for
want of power: only then does a signal leave it open. One that a signal or a hand opened, the signal closes.

**2026-12-27, water in basins has its own material.** `M_Liquid` takes its colour from the fourth number of each copy. Only
pipes and the glass of a tank put a colour there; for a machine it is the time it last changed, for a keepsake nothing, so
the water of fountain, troughs, wells and washer was drawn black. It is `M_Water` now: dark and mirroring where it lies,
bright where it falls.

**2027-01-02, a first engine that works anywhere.** The Wood Fire Engine (stage 1, 5 x 5 x 6 m, 15 kW) comes with the first
machines: planks, pegs, hand-made bars and field stone to build, and logs or charcoal to burn. No water, crop, animal or wind.
Compared by numbers. A treadwheel needs a player in it all the time. Hoisted stones: a tonne falling ten metres is 98 kJ,
6.5 seconds of 15 kW. A horse mill on gathered feed keeps the field as a condition. So wood: an oak log burns 8 seconds at full
force, 120 kJ. The iron line of mine, hearth and nail bench (12 kW) leaves 3 kW spare and burns 6 logs a minute. The others
keep their reasons: a barley gives 144 kJ and the horse mill 24 kW, a wheel 40 kW for nothing, charcoal in the Coal Fire
Engine 420 kJ against 135 kJ here. It has no tiers. It has no warm-up either: while it gave less than is asked, the pin would
break after 15 seconds, and that for the very player it is there for. The horse mill went from 20 to 24 kW, because the first
five machines together ask for 21.

**2027-01-02, fires burn by what is asked.** Water and wind give first. The engines with fuel share the rest in proportion, and
burn by it in steps of 5 percent; before, 2 kW cost as much feed as 20. Steps, so that a large net doesn't set its engines anew
with every small machine. Saves keep the step of each net in a last list of the site; one without it starts at full fire
and is right within a second. Lessons ask for "a drive" (`drive`, `driven` in first_hour.txt), not for a kind: any engine, mill
or wheel counts.

**2027-01-02, shaft ratings are real.** A shaft that would have to carry more than it can slips: every machine of the network
goes only so fast that the weakest such shaft can carry what goes through it, the fires burn less with it, and no pin
suffers. A coupling or clutch at an end limits the shafts on it. Only a shaft that is the one way between two parts can
slip; where force can go round it does, so nothing depends on how force would split between two ways. Breaking something
instead was rejected: old factories keep running, only slower, and a second engine at the far end or a stronger shaft at the
root cures it. The clutch went to 20 MW so that it never is the weakest part of a line shaft.

**2027-01-02, one answer for a power page.** `{"ask":"network","entity":..,"with":..}` tells made, asked, free, fuel time,
drives, loads, what slips, what was built last and open clutches, and what a shaft to `with` would do before it is laid. It
is worked out on the client from its copy of the team's sites, so nothing new is sent and a rival learns nothing.

**2027-01-02, a flywheel.** Stage 2, with carts and roads: 60 kJ, 20 kW in and out, shafts on both sides. It is the weight
tower's rule in small, so nothing new in the simulation. 60 kJ instead of 30 so that the first iron line (12 kW) runs on for
5 seconds when its drive stops. A spring store was left out: it would be the same rule a third time.

**2027-01-02, limits of a store.** A store holds a number for single goods and one for all others; zero there keeps
everything else out, so one rule covers choosing goods and capping them. It is one check in the store's own room, so belts,
hands and wagons obey it alike. Goods already inside stay. No priorities between stores: belts decide where goods go, and
the sorter's overflow exit stays the way to send a surplus on.

**2027-01-02, doubled lines and rings.** This replaces "only a shaft that is the one way between two parts can slip": a
second way round let a line carry any load. Now every part of a network counts: what it asks and doesn't give itself has to
come through the shafts around it, and what flows into flywheels and towers gets only the room that is left. Ends of lines
are folded away in one pass; the flow is worked out only among rings of weak shafts. A very large grid of weak shafts full
of rings would be slow to weigh; nothing builds one yet.
2027-01-02: The hand crank is a generator without fuel that gives 3 kW, just what one Shaping Bench takes, for as long as somebody holds it. It is joined by a shaft like every drive, so a shaft from an engine replaces it without losing recipe, goods or work done. It comes with First Tools. A foot treadle would be a second machine with the same source and needs only data and a model; the human wheel is left out until the crank has been played.

**2027-01-02, liquid is not lost by accident.** Taking a thing down or changing its recipe first moves its liquid into
tanks joined by pipes, as far as they have room: never through a pump, not higher than pipes push, never into another
liquid. If some would still be lost the server refuses, and the same action has a second form that says yes. The yes
goes with the action itself, not as a step of its own, because a pump or intake refills between two steps. What a run
under way has taken is in the works and is not drained. Chests, as far as making by hand goes, work as one when they
stand side by side.
