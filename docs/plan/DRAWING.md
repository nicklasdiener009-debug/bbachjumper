# What one picture may cost (draft, 2026-12-22)

Goal: 60 pictures a second on a MacBook Air M5 with 16 GB, at 1920 x 1080 drawn at 65% and scaled up, so 16.6 ms a picture, also when the computer is warm. Owner: rendering and performance.

**Measured in the game on 2026-12-23**, on the charger, 1920 x 1080 drawn at 65%, middle values of `make.py costs --levels` (one picture, ms; before is the same day's first run):

| Place | Low before, now | Middle before, now | High before, now |
|---|---|---|---|
| Land, by a hearth | 9.6 | 14.3, now 12.4 | 32.9 |
| Open land | 8.3 | 12.2, now 11.4 | 27.9 |
| Wood | 8.8 (plants were still loading) | 23.5 | 41.0 (plants were still loading) |
| Brook, all plants | 26.3, now 30.7 | 23.2, now 29.1 | 23.0, now 26.8 |
| Large factory, between the machines | 40.3, now 10.5 | 83.8, now 14.9 | 122.8, now 26.2 |
| Large factory, from above | 52.9, now 30.7 | 93.0, now 41.7 | 127.2, now 55.7 |

The same evening, with all the newest models and places in the game, low, middle and high: by a hearth 12.7, 17.9 and 39.8; open land 8.7, 14.5 and 32.0; wood 9.3, 20.6 and 38.8; yard 9.7, 15.7 and 29.6. The large factory had grown to 46 between and above the machines with the newest models; far squares drawn together bring it to **21** (`levels`; 20 and 17 with single settings).

In play the middle level eases what is seen least while a place is too slow (`ease` in `unreal/Data/quality.json`). Measured on 2026-12-24 with single settings, usual, simpler shapes, then also lower shadows: large factory between the machines 19.2, 13.4 and 13.1; from above 17.0, 13.3 and 12.8; the wood 21.4, 20.7 and 19.2, and 16.4 drawn at 55% as well. In the running game the wood settled at about 14.4 ms on the chip, without a frame over 32 ms.

The middle level now has the plants, materials and view distance of the high one. Not there yet: the wood and the brook. By the brook drawing the plants themselves takes 10 of 24 ms on the chip, and leaving out all shadows saves only 3 to 4.

**The limits below are a draft.** "Measured" there comes from one run of `make.py costs` in the forge yard, on a nearly empty battery, with a whole picture drifting between 43 and 62 ms; only differences above about 10 ms can be trusted. The limits are set by hand so that they add up. Both are replaced after the next run on a charged Mac.

## Time on the graphics chip

The graphics chip decides: the game itself needed 2.5 ms and works at the same time.

| Part | Measured in the yard | Limit | Owner |
|---|---|---|---|
| Shadows of the sun and lamps | about 25 ms the old way, 6 ms with virtual shadows | 3.5 ms | rendering |
| Sky | 10 to 12 ms with Unreal's clouds | 0.5 ms with our own | look |
| Smoothing of edges and scaling up | 8 to 11 ms more than the older kind | 2.0 ms | rendering |
| Bounced light and reflections | no difference that can be trusted | 3.0 ms | look, rendering |
| Machines, belts and goods | not known alone | 2.5 ms | models, rendering |
| Buildings and structures | not known alone | 1.0 ms | look, models |
| Land, grass, trees | not known in the yard; the brook as a whole 81 to 98 ms | 2.0 ms | terrain |
| Water, fire, smoke, haze | too small to trust | 0.6 ms | terrain, look |
| People and animals | nothing there yet | 0.3 ms | combat, animals |
| Menus | nothing measured | 0.2 ms | UI |
| Kept free for a warm computer and bad moments | | 1.0 ms | |
| **Together** | **43 to 62 ms** | **16.6 ms** | |

What that says so far: with virtual shadows, our own sky and the older smoothing about 20 ms should be left of the 58 (58 less 18, 11 and 9, if the savings add up). A run that did nearly the same took 25 and 29 ms. On an earlier, cooler moment dearer settings took 26 to 31 ms instead of 43 to 62. So 60 in the yard looks within reach on a charged Mac, is not shown yet, and is far away at the brook.

## The extraction map, 2 by 2 km

Draft, set by hand: the map does not exist as a map pack yet, so nothing here is measured. It is thrown away after a raid and has no factories, so their time goes to places and people. The counts come from the plan of Abbey Valley (24 places, 24 players): from any spot at most 3 places lie within 150 m and at most 8 within 400 m, measured from their edges.

| Part (middle level) | Limit |
|---|---|
| Shadows | 3.5 ms |
| Sky | 0.5 ms |
| Smoothing and scaling up | 2.0 ms |
| Bounced light and reflections | 3.0 ms |
| Places and buildings | 2.5 ms |
| Land, grass, trees | 2.0 ms |
| Players and animals (24 players) | 1.5 ms |
| Water, fire, effects | 0.6 ms |
| Menus | 0.2 ms |
| Kept free | 0.8 ms |
| **Together** | **16.6 ms** |

| A place, by the distance to its edge | Triangles at most | Drawn things at most |
|---|---|---|
| under 150 m (3 places at most) | 400,000 | 600 |
| 150 to 400 m (8 at most, these included) | 40,000 | 40 |
| farther | 4,000, only what makes its outline | 2 |

Players beyond 200 m are drawn without moving fingers and cloth; all 24 stay visible, since hiding one would change the game. What is measured first, when the pack exists: the view from the Tolling Tower, where the most lies in sight.

## Three quality levels

Low, middle and high stand in `unreal/Data/quality.json`; the game switches with `ff.Quality` 0, 1 and 2. All three aim at 16.6 ms, each on its own computer. The table above is the middle one. The limits below are a draft too, set by hand; nothing is measured with these levels yet, and nothing at all on an RTX 4060.

| Part | Low: MacBook Air M5, warm or on battery | Middle: MacBook Air M5 on its charger | High: RTX 4060 |
|---|---|---|---|
| Drawn at, then scaled up to 1920 x 1080 | 55% | 65% | 75% |
| Shadows | 2.5 ms | 3.5 ms | 3.5 ms |
| Sky | 0.5 ms | 0.5 ms | 0.5 ms |
| Smoothing and scaling up | 1.5 ms, older kind | 2.0 ms, older kind | 2.0 ms, newer kind |
| Bounced light and reflections | 0.5 ms, only the light of the sky | 3.0 ms | 4.0 ms |
| Machines, belts, goods, buildings | 3.0 ms, simpler from nearer | 3.5 ms | 3.0 ms, detailed for longer |
| Land, grass, trees | 1.5 ms | 2.0 ms | 2.0 ms |
| Water, fire, people, menus | 1.1 ms | 1.1 ms | 1.1 ms |
| Kept free | 6.0 ms, because a warm Mac is slower | 1.0 ms | 0.5 ms |
| **Together** | **16.6 ms** | **16.6 ms** | **16.6 ms** |

Whatever carries the look stays in all three: colours, our own sky, the light of lamps and forges, moving machines and goods. If a place looks wrong on low, that is a fault of the level, not of the place.

## Triangles

Per thing, for the levels 0 to 3. A level counts from the distance behind it.

| Thing | near | middle | far | farthest |
|---|---|---|---|---|
| Belt, per metre | 2,000 | 300 from 12 m | 60 from 25 m | 12 from 80 m |
| Trestle under a belt | 800 | 150 | 40 | 12 |
| End piece of a belt | 3,000 | 500 | 80 | 12 |
| Machine of the first stages | 60,000 to 80,000, at most 150,000 | 12,000 | 2,000 | 200 |
| Wall, floor, stairs | 4,000 | 300 | 60 | 12 |
| Door | 5,000 | 400 | 80 | 12 |
| A building of the map | 70,000 | made by `far.py` | made by `far.py` | made by `far.py` |
| Post | 400 | 80 | 24 | 12 |
| Tree | 100,000 | 10,000 from 25 m | 1,500 from 60 m | a flat picture from 150 m |

- As few materials per level as possible, on far levels one: every material is one more thing to draw for each square of land and each shadow.
- Grass and small plants cast no shadow of their own.
- See-through things, such as smoke, never fill the picture: they cost by the area they cover, several times over.
- Lamps cast no shadow unless they are one of the few that matter in the place.
- A picture on a surface is 2,048 wide at most, 1,024 for what is smaller than a person.

## Memory

The yard took 6 to 7 GB in Unreal's editor. The game shares 16 GB with everything else that runs: 8 GB for the whole program is the limit.

## How it is measured

`make.py costs --place=NAME --out=FOLDER` for single settings, `--compare` for whole sets while walking, `--levels` for low, middle and high; `parts.txt` next to the result says what each part of the picture took; that says at the end which of them reaches 60 on this computer, and names the graphics chip; places are the yard, the brook, the real land with a running factory (`game`), a sample factory with 40,000 machines, and new models before they are in the game (`--place=stage --job=FOLDER`). The result says whether the Mac was on its charger and warm. Whoever adds something large measures its place before and after.

## How far things are drawn

Squares of 64 m. From 200 m on, 4 by 4 squares are drawn together, because every group of copies costs about 3 microseconds for each level and material, also an empty one. The simpler shapes of machines come from about half the distance the models ask for (`LevelsWithin`); they are closed (`assets/source/models/fine/far.py`, `masses`). Beyond 260 m nothing built moves and eight belt pieces are one copy. Beyond 600 m belts, pipes, legs and effects are not given to the engine, only machines and buildings. Beyond 1,200 m nothing built is given. Coming back takes 40 m less than going away, so nobody walks to and fro over a border. In a test with 10,000 machines over 2 by 2 km, a corner gets 3,057 of them (`crates/drawing/tests/near.rs`). This limits what is drawn; what the game loads into memory is not changed by it.
