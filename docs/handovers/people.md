# Handover: people and animals (2026-12-27)

Bodies, own arms, fighters with weapon, armour and team cloth, villagers and animals are in `unreal/Source/FFPeople` and
`unreal/Make/people.py`. The pack `people-1` (shared folder `packs/people-1/`) holds all models. The scripts that make armour
and weapons are in `characters/person/src/gear/`, those for animals in `characters/person/src/beasts/` (`beasts.py` makes
the models and with `--bones` the test's `beasts.txt`; `flesh.py` holds legs, eyes and locks; `look.py` pictures of them). After changing the pack run `builds/art/publish.py`.

Animals: `FFBeast` moves the bones (walk, trot, gallop, hop, graze, look up, fall), `FFAnimals` decides which animal does
what, in the wild and in the yards. `beasts.txt` in `unreal/Make/people_test/` holds the bones of the models for the test;
renew it when a model's joints move. Without the models the animals are plain shapes.

Swimming: `walk.rs` carries who is in more than 1.4 m of water, `FF_SWIMS` in `FfBody.moving` tells the picture, and
`PersonPose::Swim` moves them: breaststroke when they go ahead, treading water otherwise. `FFRipples.cpp` lays rings on the
water around them (`ripple` in `effects_parts`), one with each stroke.

Own arms: `FFOwnArms.cpp` draws them. While nothing else needs the hands, `Ready` (in `FFPersonPose.h`) tells and
`PersonPose::Wait` shows them: empty ones hang low and swing with the steps, a tool that waits (`FfFrame.waits_in_hand`) is
held up. `Strike` is a blow at nothing, for everybody; `WorkSeen` is gathering, chopping, mining, picking up and crafting for
the own eyes only (others see the clips). Both are a few places for each hand in a table (`Stop`), beside the eyes: change
those. `characters/person/src/moves-film/own_film.py` draws them without Unreal. On a horse both hands hold the reins
(`TakeReins`), in a skiff the oars (`Row`, drawn in the world and not before the eyes); lying on the ground has no own hands.

Crouching: `PlayerCommand::Creep` (left Alt, or the right stick pressed), `Input::crouch`, `FF_CROUCHES` in `FfBody.moving`,
`Seen::bCrouches` for the pose, `CROUCH_M` for the own eyes. A crouched body is as tall as before for walls and blows.

Acts: every single act has its own clip (`ACTS` in `characters/person/src/moves.py`, `motion.py` writes them); how long each
takes and how far the own arms are lifted stands in `FFMoves.h` (`Takes`, `ActBelow`), as `Doing::takes` of the protocol.
Getting on and off a horse is made by `PersonPose::Swung`, not by a clip. `people_test/run.cpp` in mode `acts` measures feet,
knees and jumps of the hands. Not yet seen in Unreal. Open: the own camera still jumps on getting on and off; bread and mug
stand for all food and drink; there is no anvil of its own.

Horses: `horse.py` makes both models, the mane as one closed body of hair (`mane`). `FFHorses.h` in `FFLink` passes their places from `FFFactory` to `FFAnimals` and the
height of the saddle on to the rider in `FFPeople`.

Not yet seen in Unreal: the animals and horses on bones. After taking them over, the people's models have to be imported anew.
The old parts in the pack (`sheep_*`, `goose_*`, `dog_*`) can go once no version in use reads them.

Heads and bodies: `characters/person/src/folk/` (`human.py` and `faces.py` the shapes, `skinned.py` paint and locks, `hairs.py` hair
and beards, `bodies.py` writes the bodies). Clothes: `folk_*`, made by `gear/folk.py` on those bodies and fitted by `gear/fit.py`
to the clips; order and choice in `FFVillagers.h`, dyes in `AFFPeople::Wear`. A new piece goes at the end of `Folk` and of the
list in `AFFPeople::Load`. A villager's shirt is cut away under the tunic, so it never goes without one. `armour.py` takes the
cap off the farther bodies. Not yet seen in Unreal.

How a player chose to look: `FFLook.h` reads the choices, `AFFPeople::Dress` puts them on. Faces are bodies of their own
(`player_*`, `folk/bodies.py`), hair and beards are `folk_*` in one of the colours of hair, and `folk_workcap` is the cap with
hair under it. The pictures of the character page come from `figure_pictures.py`, once as it is and once with `FF_BUST=1`:
make them anew after changing a head. Not yet seen in Unreal.
The Smith and the Millwright (`guild_*`) are whole figures of their own: `GuildNames` in `FFPeople.cpp` has the order of their pieces.

Villagers walk the villages and the town (`FFVillagers.h`, drawn by `AFFPeople::AddVillagers`, places from
`ff_settlements`).

Two sizes: `FFSize.h` (`SizeOf`, `BodySpace`), `UFFEyes` in `FFPlayer` (near plane), `eyes.rs`, `Walker::size` in `ear.rs`. Whatever is added to a body
or to the own hands counts in own metres and is multiplied by the size once. Tests: `sizes` and `routes` in `people_test/run.cpp`.
Open: the act `bite` needs the new `motion.bin` of the pack; without it the clip for eating stands in. In a world with a scale the
hearing ranges and the places of sounds outside still count steps of a small builder (`crates/client-lib/src/sound.rs`, `FFSound.cpp`).
