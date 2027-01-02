# Sound

**2026-12-22, struck things are many pitches at once.** Measured beside free recordings from four sources, our first sounds had up to 90% of their energy under 150 Hz, almost nothing from 150 to 2,000 Hz, and rang too long on few pitches: a boop, not a beam. Small speakers would have played hardly any of it. A blow is now 14 to 60 pitches of one body, the high ones gone first. `blows_have_a_middle_and_vary` keeps it so. The recordings served for measuring only; none of them is in the game.

**2026-12-22, a factory gets denser, not louder.** Everything that runs is held back over a fixed loudness, looking back two seconds. 2,000 machines are within 3 dB of ten.

**2026-12-22, bad news is short.** A stopped machine is heard clearly when it stops, then ever more rarely. Six at once at most. A whole net without power is one sound.

**2026-12-22, alarms have voices of their own.** Bell, wire, geese and horn use pitches and rhythms that nothing in the factory has. Who triggers them is decided by the raid rules, not here.

**Open.** Nobody has listened to it yet. What ears must judge: whether wood, iron and stone are believed, whether a hall is pleasant after an hour, whether the animals sound like animals.

**2026-12-22, music and rain stay behind the yard.** Music is played live behind the factory and footsteps, and is silent while blades meet. Rain is heard outside, duller on a roof, not in a cave, and quiets the calm animals. The instruments are FluidR3 GM (MIT): the game has to show their notice.

**2026-12-22, the rest of the machines and the places outside the home land.** Every machine has an entry; chests, wall stores and the false heart are silent on purpose. The sunken abbey, the drowned salt mine and the king's road have their own sound, and there is music for the main menu, expeditions, a finished stage and a raid won or lost. The game does not choose any of these yet.

**2026-12-22, every way of fighting warns before it hits.** Fists, bow, sorcery and alchemy each have a warning a defender can hear, then the hit or the block. The fair, the plague and the siege are announced from far off and have a sound while they last. Nothing in the game plays these yet.

**2026-12-22, speed and level are heard, gently.** A faster machine beats more often, softer and a little higher; a higher level sounds lower, more even and more of iron. The game passes level 0 until it is wired to the tiers. The inn, the toll bridge, a writing room and four mine rooms (names chosen here: winding hall, pump room, salt cathedral, drowned gallery) have their own ambience, Ear::land 9 to 15.

**2026-12-22, every sound measured, footsteps by ground and weight.** The fifteen weakest (takes too alike, harsh, mostly boom, or cut off) were remade. Grounds sound clearly different, heavier armour steps lower and louder, and there are jumping, landing and wading sounds. The game still passes armour 0. Nobody has listened yet.

**2026-12-22, more life in each region, sounds kept as 16 bits.** Every region has more animals and small events that fit its one season; seasons don't change, since the clock is stopped. The made sounds had grown to 256 MB, so they are kept as whole numbers now, about 128 MB.

**2026-12-22, every game event has a sound or says why not.** The list is `crates/sound/data/events.json`; a test reads the event lists in the other crates and fails when one is missing. Whoever adds an event may add its line there. Nothing plays from the list yet.

**2026-12-22, the game plays what the client knows.** Events are played from what the client is told, by their name in `events.json`. What the client isn't told (fights, raids, expedition places, menu clicks) stays silent until it is.
**2026-12-22, two pieces for each region.** They alternate, so the same one doesn't come twice in a row and long sessions repeat less.

**2026-12-23, sounds follow the names, not the notes.** The client core passes on every event and every own wish that was carried out, and `events.json` alone says what is heard. So a new feature is audible as soon as it has its line there.

**2026-12-23, a place is heard over its region.** Standing at a town, village, ruin or another place of the big map, its own surroundings replace the region's. A raid's cue is worked out from what the raided team is told: a key part pulled and not back when the raid ends means lost.

**2026-12-23, inside sounds inside.** A solid thing above the head (roof, upper floor, rock) makes a hall or a cave. The inn, the salt mine and the mine rooms keep their own beds and calls under it; the lands of outside fall quiet.

**2026-12-23, the body, the weather and the clock are heard.** Whatever a player must know without looking has a sound of its own: little life left, an arrow that passes, exits that open, the last minutes of an expedition or before a raid. Thunder comes from the tick, so everybody hears the same one. Snow silences insects, frogs and summer birds.

**2026-12-23, a sound comes from where it happens, once.** Spells were heard twice and arrows of others as if beside the ear; plague and siege sounded like the fair. What is announced to everybody is now heard from its side, at most 55 m away, so that it can't be missed.

**2026-12-23, more music for special moments, not more often.** Each extraction map has its own piece, the menu and the night a second one. New cues mark the way home with or without the haul and something rare that is ours. When the great clock runs, a piece of 46 seconds plays with its twelve strokes, once in a world. Guards that hunt bring the drums of a raid.

**2026-12-24, every defence rings its own alarm.** Geese, dogs and the clockwork guard had rung the hub bell, and spike bed, snare and portcullis a tripwire. Each is now told apart by what stands there, another's bare hands are heard winding up, and rain that falls as snow is silent.

**2026-12-26, raiders hear how their raid went.** The won or lost cue plays when the raid's report comes in: won if anything came home. A team that was raided in the same hour keeps the defender's cue only.

**2026-12-26, no beeping.** The person heard "weird beeping". Signals made of pure sine tones are now played by the recorded instruments (psaltery, dulcimer, lute, bell), and the whistling birds, which are nearly pure tones too, are quieter and half as frequent until recorded animals replace them.

**2026-12-26, real animals where we have them.** The person allows free, properly licensed recordings. Sheep, lambs, crows, songbirds, dogs and the growl and snarl of wolves are CC0 recordings now; the other animals are made from a model of throat and mouth.

**2026-12-26, public domain.** The person allowed recordings in the public domain beside CC0 and CC-BY, so the licence check accepts "public domain (US government work)". The wolf howl is a recording of the US Fish and Wildlife Service.

**2026-12-27, choosing microphone and speakers.** The settings page offers both, each with "System default" first; the choice is kept by the device's name, and one that is unplugged falls back to the default. The microphone test plays the own voice back through the same coding the others hear, and sends nothing; it ends when the page is left. The lists and the switching are the engine's, the test is `Listening::try_out`.

**2027-01-02, everything is heard at its own size.** In a world with a scale the ear counts places in metres of what is built, and each sound carries how large its source is: how far it reaches, where it is at full strength and how the air dulls it are in metres of that source. Machines, doors, alarms and trains are of size 1, the land, animals and weather have the scale of the world, a player the size of their body. So a tall player hears birds, steps and storms as in any world and a small factory only from close by, while a small builder hears that factory as before. The engine hands over the camera and its own sounds in metres of the land. At scale 1 nothing changes.
