# Decisions: people in Unreal

What `unreal/Source/FFPeople` does: other players' bodies and the player's own arms. The pack is `people-1`.

**2026-12-22, bones are worked out in plain C++, not in an animation blueprint.** `FFMoves`, `FFPersonPose` and `FFBetween` know nothing of Unreal, so feet, blows and cost are tested on every computer without the engine, and everything stays text. Unreal only gets every bone as it is, the same way as for the fighters. Other way: Unreal's own graph, which can't be read, merged or tested here.

**2026-12-22, all walks share one step phase, and a standing foot belongs to the ground.** Clips are blended by speed at the same phase. While the clip has a foot on the ground it keeps its place in the world, and the leg follows. When the leg doesn't reach any more, the heel rises first, then the foot lets go and lifts, and stays off the ground until its next step. It is never dragged. The last centimetres to a straight leg are only approached, or the knee would snap.

**2026-12-22, 30 poses a second up to 30 m, 10 beyond, and a way in between.** Every picture shows something between the last two poses, place and bones together, so that a standing foot stands in between, too. The price is one pose of delay: 33 ms near, 100 ms far. Work is worked out ahead by the same time, so a blow still lands when it should. A rider is drawn at the place of the horse without delay. Other way: Unreal's own saving of updates, which knows nothing of feet on the ground.

**2026-12-22, everybody works out the moment of a blow from `doing_since`.** The mark in the clip is the moment; no message says "now". Whoever comes late or has few pictures a second sees the hammer land at the same tick as the others.

**2026-12-22, one file turns what the library says into what is drawn.** `FFDoings.h` reads `doing`, `doing_since`, `at`, `in_hand` and `look_up` (degrees) of a body. The first version guessed building from the notes of the frame; that went when the library began to say it.

**2026-12-22, jointed stand-ins until the pack is in the build.** `FFStandIns` moves plain figures from the same data and steps aside as soon as `FFPeople` has bodies to draw. Sword fighters are drawn from `FfFrame.fights`, hand and blade where the fight rules have them.

**2026-12-22, hands go to the nearest side of the thing, at most 45 cm away from the clip.** Both together, so that a crank stays a crank. What is behind the back or farther than 1.3 m doesn't pull. `at` is an entity; its box comes from what was built and the size in the catalogue.

**2026-12-22, climbing follows from the height alone.** Rungs are 30 cm apart, the first 30 cm above the ladder's foot, and 35 cm in front of the body's middle. A hand and the foot of the other side go on by two rungs while the others hold. So nobody slips who stops halfway, and nothing has to be sent. Repairing is the hammer blow of building.

**2026-12-22, whoever stands idle has a life of their own.** The weight goes from foot to foot and the eyes wander, by numbers made from the player's number. It is only for the look: it differs a little between those who watch.

**2026-12-22, the own arms hang on the camera that Unreal shows, and are only there while they do something.** The module looks for the camera of the pawn that is seen through, so it needs nothing of `FFPlayer`. The camera moves with each step already; the arms add only that they hang behind a turning view by up to 3 degrees. Without a running game there are none, so none in the main menu.

**2026-12-22, without the pack there are no people, and one line in the log says so.** A pack with other bones than `motion.bin` is refused while preparing, before Unreal starts.

2026-12-23: Farm and guard animals (sheep in the pasture, geese, kennel dogs) are only drawn: `FFAnimals` places them
by the building, and their way is worked out from the building, their number and the shared clock, so everybody sees
the same and nothing is sent or saved. A rule that needs them (geese that call, dogs that follow) has to put them in
the simulation first. Horses and carts are not theirs: the library's drawing already moves those.

**2026-12-23, whoever fights is a person like everybody else.** The same body and legs; the hands are put where the fight rules have the weapon (`FFDoings.h` holds the rules' numbers, a test holds them to `content/data/balance/fights.json`), and the own arms are drawn at that place, not before the eyes. Weapon and armour are read from the library's `FfSword`; while it doesn't say them, everybody has a longsword and work clothes.

**2026-12-23, the team is a cloth.** A red-to-purple kerchief with work clothes, and the cloth on the left hip over armour, both from the clothes models. Armour is one skinned mesh for each kind and each of head, body and limbs, decimated from the clothes models, and follows the body's bones. Under a helmet the worker's cap is left off.

**2026-12-25, every animal is one skin on bones.** Replaces the animals in parts and the plain game: deer, boar, hares, sheep,
dogs and geese are whole models (`beast_*.glb`), and `FFBeast` works out all their bones from where they are, how fast they go
and the ground. The gait follows from speed and leg length, a foot that stands stays where it is on the ground, and the legs
are solved from it. There are no clips, so any speed, turn and slope fits. It is plain C++ and tested without the engine.
Looks only: where an animal is, and whether it flees or is dead, stays with the server.

**2026-12-25, horses near the eyes have bones.** Within 120 m `FFAnimals` draws them, one with a saddle and one with a collar
for carts; further off they stay copies of the plain model. Where they are comes from `FFFactory`, which places them with
their carts; both meet in `FFHorses.h` in `FFLink`. The rider's hips follow the height of the saddle, which moves with the gait.

2026-12-23. The guards of a ruin are clockwork machines, not people: a body of their own (`guard.glb` in the pack `people-1`,
made by `characters/person/src/gear/guard.py` in the shared folder), stiff parts on the same skeleton, so every movement
fits. They wear no armour and no team cloth; without the model the stand-ins show them in brass.

**2026-12-23, one chooses how to look: skin, clothes dye, cap or bare head.** `SetLook`, saved in its own optional
section, checked by the server, told with `BodyNews` to all who see the player. No rule reads it. Only what the body
we have can show: hair and beard are painted into the face and the cap, so their colour can't be chosen yet. Strength
is not picked there: the character screen shows life and armour, which gear, wounds and later food and trades decide.

**2026-12-23, villagers are only drawn.** The ten villages and the town are peopled by the engine, out of the place and
the shared clock, like the animals in their yards: everybody sees the same, nothing is kept or sent and no rule knows
them. They walk fixed rounds between what `world/places_blocks.py` puts there; `test_people.py` holds the rounds
against those walls, so whoever moves a house there moves a round in `FFVillagers.h`.

**2026-12-23, villagers walk round what players build.** Their rounds stay as they were. Where something built lies across
a leg, the library gives a way round (`ff_way`, the same search as wild game uses) and they walk it in the same time, so
the rounds stay in step for everybody. Where there is no way, the villager is not drawn for that leg.

**2026-12-23, villages live by the hour.** By day everybody walks a round; before dusk they come together in the middle and
talk; at night they go into the houses, and one keeps watch. All of it still comes from the place, the shared clock and
the hour of the sky, so nothing is sent. They leave and join a round only where it begins, so nobody jumps. Villages, town
and farmsteads have geese, sheep and dogs that belong to nobody. `test_people.py` holds the evening ways and the pens
against the walls. Birds (`FFFlocks.h`) are made the same way, but whether crows were frightened is each player's own.

**2026-12-25, villagers have clothes of their own.** Over the worker's body they wear hats, headcloths, coifs, hoods,
capes, shawls, skirts, baskets and bundles in eight dyes, or short hair or a knot in five colours, and they are of different height
and breadth. There are two faces, and beards short and long for one of them. `FFVillage::ClothesOf` chooses by the place and the number, so that no two of one place are alike and
everybody sees the same. The pieces are fitted to the body in every step of the walk, not only at rest. Nobody crouches in
a skirt. Who chose to go without a cap has hair, near and far. Threads and hairs are worked out in the material from where a
point lies on the body at rest: no picture to load, and they fade before they get finer than a pixel.

**2026-12-25, villagers look at who comes near.** The head goes first, then neck and chest, for a while and then back to
what they were at; less often at work, and never at who is behind them. Each player's own picture, no rule knows it.

**2026-12-25, who isn't in the newest list of wild game is gone.** The server sends one empty list after the last one left,
so a shot animal falls at once and not half a second later. Who was told of may go 20 m farther before they leave the list.

**2026-12-25, villagers talk with their hands and wave.** In the evening one after the other speaks, the same one for everybody
who watches, and the others nod. Two in three wave to who comes near, at most once in 45 seconds. Both are made on top of the
clips (`PersonPose::Gesture`), so they fit any pose.

**2026-12-25, nobody jumps aside for a new wall.** The rounds and the server still put an animal or a villager on the new
way at once, which keeps them the same for everybody; the picture lets them walk over there (`FFAnimal::Aside`).

2026-12-26: Animals in yards rest. Out of the number and the clock, as with their walks, one stays where it is for five
rounds and lies down: a sheep on its knees first, a goose straight down, a dog sits, then lies and lays its head down. A dog
that lies sits up when somebody comes near. `FFBeast::Seen::Rest` is 0 on its feet, 0.5 halfway and 1 down; `LiesOf` holds
the two poses of each kind, and getting up is the same way back. Up again, sheep and dogs shake themselves.

2026-12-26: Animals are sculpted, not haired. Measured on photographs (trunk, neck, legs, head), then drawn in few clean
forms in the style of the rest of the game: long hair is carved locks, wool is round knots, colours lie in broad zones on the
points. Strips with hair pictures were tried and dropped: neither real nor ours. One model has 17,000 to 51,000 triangles close
by; Unreal makes three simpler ones of it for afar.

2026-12-26: People have the same style as the animals. Heads are shaped from the CC0 base mesh of MakeHuman (a man, a woman,
an old man), with eyes a little larger, skin in broad clean zones, and brows, hair and beards as carved locks. All three share
one skull above the brow, so every hat and every head of hair fits. Villagers have bodies of their own (`villager*`) without
the worker's leather apron, and wear a tunic or a long dress; bodies and clothes of villagers have their simpler models made
by Unreal, the worker keeps `worker_1` and `worker_2`. The long beard belongs to the old face and only the old are grey.

**2026-12-26, swimming and falls.** Water deeper than 1.4 m carries people with head and neck out, at 45 % of the usual speed;
below that they wade, slower the deeper it is. There is no breath to run out of: crossing a river costs time and a drawn
weapon, not life. Nobody holds a weapon in the water, and a weapon can't be drawn while falling, because that would begin
the fall anew. A landing above 11 m a second (a fall of more than 4 m) takes life in proportion, about 26 m take all of
it, and water breaks every fall. Both numbers are in the balance (`fall_safe_mm_per_s`, `fall_wound_pct`). Client and server walk by the same
code, so nothing new goes over the network and the save stays as it is.

**2026-12-26, crouching.** Who holds the key walks bent low at 1.7 m a second and makes no sound. Guards see them from 55 % of
the usual distance (`creep_notice_pct`) and hear nothing, game lets them as near as somebody who stands still. Nobody runs
or fights like that; a jump or a drawn weapon ends it. It is a command of its own, so old logs and saves keep their bytes:
a save has 2 where it had 0 or 1 for running. The body keeps its full height for walls and blows: low gaps would need a
rule for who can't stand up again.

**2026-12-26, own hands.** The own arms are always in view, the hammer in the right hand, not only at work: an empty picture
made the player feel like a camera. They hang low at both sides, clear of the middle where the player aims, and go with the
same step as the sway of the head. In the water the hammer is away and the hands swim. On a horse, in a boat and on the
ground they are hidden, because the view has no hands for reins and oars. The frame's spare field after `riding` became
`moving`, so the layout of the frame stays the same.

**2026-12-26, rings on the water.** One ring for each stroke, a large one where somebody comes in, 64 at most, 60 m far. The
effect is one flat square with waves worked out in the material, so the game only says where and when. The rings lie flat
on the resting height of the water: small waves of the water's own material may cross them.

**2026-12-26, making a character.** Skin, face (5), build (3), hair (5), its colour, beard (3 or none), cap and the dye of the
clothes. All of it fits in the three bytes that a look always had, so old saves and logs keep their bytes and their meaning.
The server refuses what no choice gives. The page shows head and shoulders large, and each face, hair and beard as the own
head with it. Beards are for the three male faces; hair is free for all. The build changes only the width, by 5 or 6 %, and
goes back to the usual one in a fight, because the rules say where a weapon is. A braid becomes a knot under body armour, and
an iron helmet hides hair and beard. Dyes are now laid over grey instead of beige: blue was far brighter than its button.

**2026-12-26, a wolf of its own.** The wolf is made like the other animals (`beast_wolf.glb` in the pack `people-1`): longer in the leg than the dog, with a ruff of carved locks, pale cheeks and legs, a dark back and yellow eyes. It carries its tail low, never wags it, and does not graze while it stands. Hounds are the dog of the kennel.

2026-12-26, chopping and mining have their tools. Both used the movement of picking something up, with empty hands. Now a tree or grove is felled with an axe and a vein, clay, sand or a rock is broken with a pickaxe, each with its own swing, both hands on the handle, in the own view and on others. The server still says only that somebody gathers: `Client::gathers_with` (`crates/client-core/src/gathers.rs`) works out the tool from what is nearest, as the sounds did before, and the library tells the engine `FF_CHOPPING` or `FF_MINING`. So there is no new protocol. Plants, wool and water keep the old movement. The clips `chop` and `mine` and the models `tool_axe` and `tool_pick` are in the pack `people-1`, which must be this new or newer.

2026-12-26, bones are compared in small letters. In the packaged Windows game everybody was a grey plain shape and the own hands were missing, though the import had gone well. A packaged game keeps one spelling of a name for the whole engine: our bone `head` came back as `Head`, and our check, which looks at capitals, refused every body and animal. `FFBoneName` now gives every bone in small letters, a refused model says in the log which bones it lacks, and `test_people.py` refuses the raw name.

2026-12-26, armour shows how worn it is. `FfSword.plates` gives two bits for head, body and limbs: whole, dented, some plates gone, most gone. Dents, scratches and dirt come from one material (`M_worn`). What can come off has material slots of its own in the armour (`black_loose1` goes at "some", `black_loose2` at "most"), so losing a plate only hides a slot, and the same piece lies ready as `shed_{tier}_{part}_{1,2}_{bone}` to fall from where it was worn (`FFShed.h`, `FFPlates.cpp`). One side goes first, so nobody comes apart evenly. Plates that lie about are only a picture: each computer reckons its own, nobody can pick them up, and nothing is sent. Whoever comes into sight with worn armour drops nothing. The armour has two to three times the triangles it had, with simpler ones for afar. A library without the field draws whole armour.

**2026-12-26, every action is seen.** Whatever a player does with their body moves their hands and body, in the own view and on others: every case of `PlayerCommand` is decided in `Doing::of`, and each single act lasts `Doing::takes`, as long as its movement. Building: `Place`, `PlaceLine`, `Repair`, `Damage`, `Raise`, `Upgrade`, `Replace`, `Refit`, `PlacePart`, `SetPart`. Taking away: `Remove`, `RemoveMany`, `Steal`. The crank: `SetRecipe`, `SetSpeed`, `SetRank`, `SetFilter`, `ResetPin`. Door or gate: `SetDoor`. Lever: `SetSwitch`, `Release`. Both hands into a chest, cart or stall and back: `Take`, `Put`, `Sell`, `Buy`, `DeliverOrder`, `RobCart`, `RobStore`, `Quench`, `GiveForClock`. Gathering, chopping, mining: `Mine`, `Chop`. Crafting: `CraftByHand`. Eating or drinking, the thing in the hand: `Eat`. A bandage: `Treat`. Swinging up and down: `Mount`, `Dismount`. A whistle on two fingers: `CallHorse`. Down to the ground: `DropItems`, `DropPart`, `PickUpPart`, and `Take` of a parcel. At the belt and chest: `Equip`, `Pocket`. A weapon over the shoulder: `Draw`, `Sheathe`. The anvil: `Forge`, `Mend`, `BeatTool`. Climbing a ladder is no command: the library says `FF_CLIMBING` from where somebody is. Nothing moves for `Move`, `Creep`, `Fight` and `Cross` (they are movements already), `StopCrafting`, `Exit`, `UseHomingStone`, `WakeAt`, and what is done with a word or on paper: `SetCrest`, `SetLook`, `ChooseTrades`, `ChooseGuild`, `SetSkill`, `UseSkill`, `GiveForUnlock`, `GiveForStage`, `KeepDrawing`, `SetRoute`, `AssignCart`, `OfferTrade`, `AcceptOrder`, `AskVillage`, `Mark`, `Unmark`, `SignUp`, `CancelSignUp`. Placing a crop is building. The clips are new in `motion.bin` and the pack `people-1` needs `food_bread`, `food_mug` and `bandage_roll`; with an older file the nearest old movement stands in and the hand is empty.

**2026-12-26, the tool arm.** A frame on the back carries an arm of two stiff links that ends in a hook, a claw or a drill. It is worked out, not animated: folded behind the shoulder at rest, over the outside of the right shoulder to the thing when the library says so, back again by the same way, never through the head and never quite straight. It doesn't cross in front of the neck: what is on the left it only points at. The hook leaves when the arm is up, at 14 m/s, and the arm folds only when it is in again. In the own view the frame isn't drawn and the arm comes past the right side; the body looks ahead there whatever the eyes do. The models are nine stiff pieces (`arm_*`), so everybody nearer than 60 m gets nine plain meshes and no bones. The fields come from the library; with one that has none nothing is drawn.

2026-12-26, a wolf crouches before it bites. The library doesn't say that a bite is coming, but a wolf only stops beside somebody for that, so `AFFAnimals::DrawWild` takes it from there: a wolf that stands within 2.1 m of a person turns to them and goes down with its head low and its ears back, as good as fully after a third of a second (`Threat` in `FFBeast.cpp`).

2026-12-26, a wolf crouches before it bites. The library doesn't say that a bite is coming, but a wolf only stops beside somebody for that, so `AFFAnimals::DrawWild` takes it from there: a wolf that stands within 2.1 m of a person turns to them and goes down with its head low and its ears back, as good as fully after a third of a second (`Threat` in `FFBeast.cpp`).
**2026-12-26, every action is seen.** Whatever a player does with their body moves their hands and body, in the own view and on others: every case of `PlayerCommand` is decided in `Doing::of`, and each single act lasts `Doing::takes`, as long as its movement. Building: `Place`, `PlaceLine`, `Repair`, `Damage`, `Raise`, `Upgrade`, `Replace`, `Refit`, `PlacePart`, `SetPart`. Taking away: `Remove`, `RemoveMany`, `Steal`. The crank: `SetRecipe`, `SetSpeed`, `SetRank`, `SetFilter`, `ResetPin`. Door or gate: `SetDoor`. Lever: `SetSwitch`, `Release`. Both hands into a chest, cart or stall and back: `Take`, `Put`, `Sell`, `Buy`, `DeliverOrder`, `RobCart`, `RobStore`, `Quench`, `GiveForClock`. Gathering, chopping, mining: `Mine`, `Chop`. Crafting: `CraftByHand`. Eating or drinking, the thing in the hand: `Eat`. A bandage: `Treat`. Swinging up and down: `Mount`, `Dismount`. A whistle on two fingers: `CallHorse`. Down to the ground: `DropItems`, `DropPart`, `PickUpPart`, and `Take` of a parcel. At the belt and chest: `Equip`, `Pocket`. A weapon over the shoulder: `Draw`, `Sheathe`. The anvil: `Forge`, `Mend`, `BeatTool`. Climbing a ladder is no command: the library says `FF_CLIMBING` from where somebody is. Nothing moves for `Move`, `Creep`, `Fight` and `Cross` (they are movements already), `StopCrafting`, `Exit`, `UseHomingStone`, `WakeAt`, and what is done with a word or on paper: `SetCrest`, `SetLook`, `ChooseTrades`, `ChooseGuild`, `SetSkill`, `UseSkill`, `GiveForUnlock`, `GiveForStage`, `KeepDrawing`, `SetRoute`, `AssignCart`, `OfferTrade`, `AcceptOrder`, `AskVillage`, `Mark`, `Unmark`, `SignUp`, `CancelSignUp`. Placing a crop is building. The clips are new in `motion.bin` and the pack `people-1` needs `food_bread`, `food_mug` and `bandage_roll`; with an older file the nearest old movement stands in and the hand is empty.

**2026-12-26, the tool arm.** A frame on the back carries an arm of two stiff links that ends in a hook, a claw or a drill. It is worked out, not animated: folded behind the shoulder at rest, over the outside of the right shoulder to the thing when the library says so, back again by the same way, never through the head and never quite straight. It doesn't cross in front of the neck: what is on the left it only points at. The hook leaves when the arm is up, at 14 m/s, and the arm folds only when it is in again. In the own view the frame isn't drawn and the arm comes past the right side; the body looks ahead there whatever the eyes do. The models are nine stiff pieces (`arm_*`), so everybody nearer than 60 m gets nine plain meshes and no bones. The fields come from the library; with one that has none nothing is drawn.

**2026-12-26, tools in the hand.** While a player gathers, the hand holds the tool that does the work, and everyone sees which. Stone and steel tools are their own meshes (`tool_<item>`), iron ones the axe and pick there were. The server says which tool it is, so the picture never claims a better one than the player has.

**2026-12-27, empty hands are empty.** The own right hand no longer holds a hammer all the time: a new player starts without
tools, and a picture that shows one says otherwise. Now it holds the hammer only while something to build is in hand, else the
tool that worked last or the first one in the bag, else nothing. To change it the hand goes down and comes up again. The client
core says which (`FfFrame.waits_in_hand`, in place of the spare field after `steers`).

**2026-12-27, a rider holds the reins.** Before, the own eyes saw a horse and no hands at all. Now both fists close where the reins of the model end, for everybody else low over the withers. The own hands are a little higher and stay over the neck of the horse when the rider looks around, and two straps go from them to the bit, wherever the head of the horse is. The hands are drawn through a lens of their own, so a strap begins where the hand is *seen*, not where it is. Oars and levers still have no own hands. Also found in pictures from the game: the right hand of everybody had the picture of the skin scrambled in every triangle (it is the left one mirrored, but its picture was not; mended in the models), and a closed left hand stayed half open.

**2026-12-27, a click always strikes, and empty arms swing.** Where a click with empty hands does nothing else, the hand strikes at nothing, and goes on as long as the button is held: with the tool that waits in the hand, or with the fists in turn. It changes nothing in the world. It is shown at once and told to the server as an `Emote` with the number `SWINGS_AT_NOTHING`, which the server shows to everybody else as `Doing::Swinging` (protocol 221). Hands that are at something else go on with that. Content says which tool is at hand (`tool_at_hand`: the last one used, else the first in the bag), the same for the server, the blow and the picture. Only the arms do the blow (`PersonPose::Strike`), so legs walk on. Hands without a tool hang low at the edges of the picture, swing like pendulums while walking and come up as loose fists in a run.

**2026-12-27, work before the own eyes.** A film of the own view showed that nobody saw their own hands at work: the movements that others see happen at the belt, behind the knees or over the shoulder. Gathering, chopping, mining, picking up and crafting have movements of their own for the own eyes now (`PersonPose::WorkSeen`): a few places for each hand, beside the eyes, in the same time as the clip and with the blow in the same moment. Axe and pick are held with both hands. Empty hands open to reach, close and put it away. What somebody picks up or makes is in the hands, for others too: the server says which item (`BodyNews.in_hand`), and it is drawn small enough to hold (`ThingInHand`). Look at it without Unreal: `characters/person/src/moves-film/own_film.py`.

**2026-12-27, a rower rows.** The oars of the skiff were fixed, the rower sat still, and the own eyes were as high as on foot and saw no hands. Each oar goes round a slanted axis through its pin now, with the same movement as the wheels of a cart (part 7), so the blade goes back through the water and forward over it, once in 3.46 m. `FFFactory` tells how far they are (`FFFHorses::Skiffs`), and the hands of everybody who rows are there in that moment (`OarAt`); the back goes with them. The own eyes sit (`BENCH_M`), and the own arms are drawn in the boat through the lens of the world, not through their own, or they would miss the oars. The boat got boards to stand on above the water outside, and its sides, bench and pins are 17 cm higher for that. Whoever changes a number in `skiff` (standin.py) changes `Row` and `OarAt`, too.

**2027-01-02, feet stay where they stand.** The rules change a player's speed at once, but the drawn weight of the body follows with a lag. The legs followed that lag too, so feet slid at every start and stop, and downhill no foot stood at all. Now the legs take the real speed and only the trunk takes its time. Where the clips have no fitting cadence the stride itself gets longer or shorter. At a stop the standing foot stays and the other one comes down; with both in the air the lower one lands at once. A foot in the air has a greatest acceleration and speed, so it can't be anywhere in one picture. On a slope the hips go up and down with the ground. A swimmer's feet point back and turn from there as they find the ground. `test_people.py` walks ten routes at 30, 60 and 144 pictures a second (`routes` in `people_test/run.cpp`). Known and left: changing at once from left to right moves the knees fast for one picture, because the body itself turns at once.

**2027-01-02, the Smith and the Millwright.** Two finished figures with their own face, hair, cap and armour are a choice of their own, `figure`, the ninth of a `Look`, in the two free bits of its first byte; zero is the worker, so every look and save from before stays the same. For these two the choices of face, hair and beard only wait and the page hides them; skin, build, cap and dye go on. Their armour goes over clothes made for it, which also fill what has no armour. It shows metal and scratches like the other armour, but no plates fall off: their armour is one piece. Without their models in the pack they look like the worker with the same choices. The pictures of both pages come from `figure_pictures.py`.

**2027-01-02, one body, two sizes.** A pose knows only the body's own metres. `FFSize.h` turns the world into them and back, about the point of the feet, so somebody small walks with the same steps in a world that is twelve times larger, and a change of size moves neither foot. How large somebody is in a picture comes eased from the client core (`body` of `FfMe` and `FfBody`, `SizeSeen::drawn`); nothing in the engine has a curve of its own, so eyes, own arms and bodies change together. The head's lag, sway and lean (`eyes.rs`) are in own metres, too. The camera is a component of ours (`UFFEyes`), because the near plane has to shrink with the eyes: ten centimetres of the land would be more than a metre for somebody small. Steps are as long as the legs, so a tall body steps and is heard in its own pace (`ear.rs`). Eating a Millcap Bite is a movement of 1.3 s (`FF_SHRINKING`); the size changes 0.8 s into it, and the bite is gone from the hand at 0.5 s. Horses are of the land, everything else one sits on is built, which is why only the saddle grows with the scale.

**2027-01-02, routes to film.** `-FFRoutes=eight`, `taps` or `sizes` lets two made-up players go the same way every time before the camera (`FFRoutes.h`, scripts `unreal/Data/routes_*.json`), as `-FFLineup` does for looks. The test checks that they stay in the picture.

**2027-01-02, spade and sickle have movements of their own.** The library tells only felling and mining apart, so the drawing makes digging and reaping out of gathering by the name of the tool in the hand (a test holds the names to the content). That keeps the C interface and the hands code as they are. Clips `dig` and `reap` in `motion.bin`; an older file falls back to the mining and gathering movements. Shearing and drawing water stay with the picking hands, and planting waits for a command to plant.
