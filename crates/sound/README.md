# Sound

What a player hears, without an engine. The plan is [SOUND.md](../../docs/plan/world-art/SOUND.md).

- `data/sounds.json`: every sound as text. `src/synth.rs` makes the samples from it when the game starts, in about a second. Own work. The one layer that is recorded is `play`: an instrument of the music plays notes (`[MIDI number, start, loudness]`), so that signals ring like wood and string and not like a beeper. Layers: `body` (something struck: from which pitch to which, how many, and `loss`: how fast it falls silent, which is what tells wood from iron from stone), `call` (gliding notes: animals, horns, a wheel that runs down), `ring` (pitch, seconds, loudness), `noise`, `grains`, `whoosh`, `creak`; `level` in decibels. Takes of a `body` are the same thing struck somewhere else.
- Other layers: `throat` (`src/throat.rs`: an animal's voice from a buzzing source and the ringing of its mouth), `record` (a recorded call from `data/recordings/`, cut by `source/recordings.py` from free recordings listed in `assets/assets.json`). `air` on a sound lets it come back from trunks and slopes.
- `data/machines.json`: the bed and the strikes of each machine, in turns of its drive shaft; 24 turns are a round, as in `motion.hlsl`. A chest or a wall store has an empty entry: it is silent and takes no place among the machines heard. Whatever falls lands at 0.84 of its stroke. Also the ground kinds by their number, and how far steps carry on each.
- `data/lands.json`: what each region, after them each expedition place (abbey, salt mine, king's road) and house, and last each place of the big map, sounds like without anybody in it: beds, and calls with how often a minute, from where to where, and what they depend on (`wind`, `calm`, `trees`, `day`, `night`; `warm`: gone under snow).
- `src/ear.rs` decides once a picture what is heard. `src/mixer.rs` mixes on the thread of the sound card. `src/desk.rs` stands between them, and neither waits for the other.

At most 48 sounds at once: 16 strikes of machines, 14 of people, 4 others, 14 beds. The 24 nearest machines sound by themselves, all others as one murmur.

## So that it stays pleasant for hours

- The factory as a whole is held back over a fixed loudness: 2,000 machines are denser than ten, not louder.
- A blow never uses the same take twice running, and is never quite as hard or as high.
- A faster machine strikes more often, each blow softer, and a little higher. A higher `level` sounds a little lower and more even, with iron instead of wood. `client-lib` passes level 0 until the client tells the tier.
- A machine that stops makes a hole in the noise of the others for a moment. It repeats itself ever more rarely, and at most six stopped machines speak at once. A net that fails is one sound, `blackout`, and one, `power_back`, when it returns.

`cargo run --release -p ff-sound --example hear -- FOLDER` writes scenes: a walk, factories of 1 to 2,000 machines, every land by day and night, signals, a raid, a fight and tools, steps on every ground. It also measures the cost with 40,000 machines.

Unreal gets it through `crates/client-lib` (`ff_sound_open` and on), and `unreal/Source/FFSound` plays it.

## Music

`Band` (`src/music.rs`) plays `data/music.json` on short recordings of instruments in `data/instruments/`, which `source/instruments.py` makes out of a free sound font (MIT, see NOTICE.txt there). `Mood` says what is going on: region, stage, night, tension, a fight.

- **At home** a piece of two to three minutes, then three to six minutes of nothing. Each region has its own mode and two pieces that take turns, told apart by pace, metre and leading instrument; night has two pieces of its own. No piece comes twice in a row. Each stage adds an instrument: drum, viol, voices, dulcimer.
- **The main menu** (`scene` 1) has two pieces and each **extraction map** (`scene` 2; `region` 0 abbey, 1 salt mine, 2 king's road) one, with short pauses.
- **Cues** (`cue` 1 stage finished, 2 raid won, 3 raid lost, 4 home with what was found, 5 not home, 6 the great clock runs, 7 something rare is ours) play once when `Mood::cue` changes to them, after a fight if one is on. They take the place of the piece and have no clock call; the stage cue quotes it and stops before its end.
- **The great clock** ends every piece with twelve strokes, one a second, and stops after the eleventh. Only in the fifth stage does the twelfth sound.
- **Danger** brings a drone and a slow heartbeat, **a raid** drums and low strings, always from a bar line on. Both lie below 600 Hz, so that footsteps stay free. During a fight there is no music.
- In the score a line reads `d5:1.5 e5:.5 | r:2`: note and beats, `r` rests, `|` ends a bar. The rest is worked out from the chords. Reading it fails with the place of the mistake.

`cargo run --release -p ff-sound --example band -- folder` writes every piece, a raid that rises, and both endings as sound files.
