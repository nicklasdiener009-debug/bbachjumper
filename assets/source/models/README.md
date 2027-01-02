# Machine and building models

There are two sets of scripts. `fine/` is the new way of making: real proportions, exact joints, scanned surfaces. The Smelting Hearth, the belts, the drive shaft and the building pieces are made with it. `defs/` with `kit/` holds the first, simpler models; the game uses them until each is made again in `fine/`.

## The fine way (`fine/`)

    cd fine
    export FF_SURFACES=FOLDER                                        the pictures named in surfaces.json
    python make.py build OUT hearth/furnace parts/belt_1             builds areas, says what they weigh
    python make.py look OUT picture.jpg hearth/furnace --eye 4 -6 3 --on 0 0 2     a picture
    python make.py look OUT FOLDER hearth/... --film 0 144 6         pictures of a film: first, last, turns of the shaft
    python make.py job OUT FOLDER hearth hearth/...                  a job for the picture run in Unreal
    python clash.py OUT 12 hearth/...                                parts that run through each other in 12 turns
    python far.py OUT hearth/... --name hearth --to FOLDER --surfaces     the files for the game, four levels

| File | Holds |
|---|---|
| `kit.py` | timbers, plates, lathe shapes, gears, chains, bolts, all with small even bevels |
| `parts/` | pieces that many models share: belts, shaft, walls, roof edge, railing, walkway |
| `parts/machine.py` | what every machine needs: shaft, couplings, bearing stands, belt ends, joints, straps |
| `hearth/` | the Smelting Hearth, one file per area |
| `melt.py` | the glow of iron that sets, coloured by its temperature |
| `moves.py`, `*/moves.py` | where each moving part is at a given turn of the drive shaft |
| `far.py`, `*/far_shapes.py` | the four levels: simple shapes, hand-written or a closed skin found in the model, and small parts chosen by how much they show. `far.py` refuses levels 1 and 2 with holes in such a skin |
| `surfaces.json` | source and licence of every surface (all CC0 from ambientCG and Poly Haven). The pictures are not in the repository |
| `layers.json` | how each surface wears, rusts and gets dirty in the game |

- Triangles: the limits are in `docs/plan/DRAWING.md`. A machine near by has 60,000 to 80,000, at most 150,000.
- The drive shaft turns -1 round its way: a shaft that runs from west to east turns -1 round +x, so its top moves north, the way the goods go. Every new model keeps to this.
- Pieces that are laid one after the other (`belt_1`, `shaft_1`) reach from -0.5 to 0.5 along y. `belt_end` starts at 0. The sharp corner (`belt_corner_right`, `belt_corner_left`) has its rollers from half a metre before the corner point to half a metre behind it; a `belt_end` closes the belt on each side.
- `belt_end` is where a belt stops. Where one begins lies `belt_start`, turned half round and driven forwards like everything else. An end that runs backwards leaves out one slat at the joint.
- `splitter` and `merger` are 2 x 2 m with their middle at 0. T counts belt lengths as for the belts. Their table always turns clockwise and is as fast as the belt .34 m from its middle, where the goods run; the marks `way_in_...` and `way_out_...` follow that round. Openings are numbered in the order of the game's content: west, north, east for the ways out of a splitter, west, south, east for the ways into a merger.
- A lift is `lift_1_foot` (2 m), as many `lift_1` as metres are missing, and `lift_1_head`, whose zero stands on them; its opening lies 1 m above that. `lift_1` lies like a metre of belt, its south side looks up. One tray hangs on each metre of chain, so four pass in 4 m; the chain has to run 1.25 times as fast as the belts, whose goods come .8 m apart. The chain goes up in the south, over the top and down in the north, so the head can't be turned against the foot.
- `chest` has a lid that opens (`motion = "open"`) and a pointer on its brass scale that rises with what is inside (`motion = "level"`). Goods pass through leather strips in the arches.
- The masks of a level are fitted to the full model, weighed by area (`levels.fitted`). With the value of the nearest point instead, a plank whose round edges are gone would look worn all over.
- Pipes: `pipe_1` is laid like a belt, `pipe_1_joint` covers a bend in any direction, `pipe_leg` carries a pipe at height 2.5. The surface `liquid` in their windows has no pictures: the game gives it its colour and lets it run. `far_shapes.LIQUID` puts it into the levels too.
- `pump_1` takes in at the south and gives out at the north, both at height 2.5. Its drive shaft runs through from west to east at height 1.5 (`port_drive`, `port_drive_2`), so one shaft serves a row of pumps. A round of its crank lasts three turns of the shaft.
- `copper_old` is made from the scanned `copper` by `old_copper.py`.
- Plain turning is `motion = "spin"`, as in the table below. Everything else is `motion = "table"` with `row` and `phase`: the part reads its place from `<id>_moves.bin`, 1024 steps of 8 numbers a row (place, stretch, quaternion x y z w, in the directions of the file). `<id>_moves.json` says how many turns of the shaft a row lasts. For belts a turn is 4 m of travel.
- The film and the table come from the same functions, so what you see in the film is what the game gets.

## A new machine, from start to handover

**1. Its numbers.** Take size, openings (`ports`) and what players should see from the game's data: `content/data/machines` (buildings: `structures`, belts and pipes: `transports`) and `content/source/watch.txt`. The data counts centimetres as x east, height, y north. Openings and size are binding, only trim may stick out, by 5 cm. If an opening makes no sense for the machine, ask the owner of the content first.

**2. Its folder.** `fine/<id>/`, with the id from the data, and one owner. Only files in there:

| File | Holds |
|---|---|
| `__init__.py` | one line: what it is |
| `body.py` | `make()` builds everything. A large machine has several such files, each an area that is built and looked at by itself |
| `moves.py` | `special(name, does, rest, film)` and `split(thing, film)`, see the top of `fine/moves.py` |
| `far_shapes.py` | the simple shapes for far away, see the top of `far.py` |

What several of your machines share goes into one file of `parts/` or one folder of your own (`fine/power/`, `fine/workshops/`), never into another machine. `kit.py`, `make.py`, `far.py`, `levels.py`, `moves.py`, `clash.py` and the existing `parts/` have one owner; ask there for what is missing. In `surfaces.json` and `layers.json` everyone may add lines, and only add.

**3. Start from this.** It gives a machine 5 m wide with a shaft through it and a belt in and out:

    from parts.machine import *

    BEARINGS = (-2.265, 2.265)

    def make():
        with moving("main_shaft", (0, 0, SHAFT), spin="x", ratio=-1.0):
            shaft(2.5, BEARINGS)
        for x in BEARINGS:
            stand(x, 0, braced=True)
        belt_in("belt_in_1", 0, -3.5, .85)
        belt_out("belt_out_1", 0, 3.5, .85)

    # moves.py
    from parts.machine import belt_moves

    def special(name, does, rest, film=True):
        return belt_moves(name, does, rest, film)

    def split(thing, film=True):
        return None

`parts/works.py` has the lever that shows a machine's state (`lever`, once on every machine, where people come by), parts that are only there while it runs (`while_runs`, a signal without an axis), falling water, troughs, streams of lumps and the dial that tells how full a store is (`fill_dial`).

`parts/machine.py` lists what else is there. Look at `pump/` for a small machine that is complete, at `hearth/` for a large one.

**4. The openings.** All of them end exactly at the edge that the data gives.

| Opening | Middle at height | Its end |
|---|---|---|
| belt | 1.0, the surface of the belt | `belt_in`, `belt_out` |
| drive shaft | 1.5 | `coupling`, already part of `shaft`. Turns -1 round the way from west to east |
| pipe | the height in the data, 2.5 for most | that of `parts/pipe_1.py`, same radius, ring and bolts, or it won't close |

**5. Names.** The game finds things by them.

- Everything that moves is a node of its own: `with moving("name", place, spin="x", ratio=...)`. What stands still has no name. No number at the end unless there are several.
- `ratio` is turns for one turn of the drive shaft. Wheels that mesh have ratios that fit their teeth, and stand so that a tooth meets a gap.
- Waiting for the game, not for the shaft: `motion="open"` (doors, lids) and `motion="level"` (how full), see the table below.
- `port_belt_in_1`, `port_belt_out_1`, `port_pipe_in_1`, `port_drive`; `way_in_1_1` and so on for the way of the goods; `slot_drive`, `slot_tool`, `slot_mount`, `slot_key_part`; `fire_1`, `smoke_1`, `light_1`; for effects also `steam_1`, `dust_1`, `sparks_1` with the extra `size` (1 is normal), and on sparks `per` (strokes in 24 turns) and `at` (share of a stroke at which the hammer lands). They stand in `POINTS` of `far_shapes.py`, in metres of the script (x east, y north, z up).

**6. Limits.**

| Level | Triangles | Surfaces |
|---|---|---|
| 0, near | 60,000 to 80,000, at most 150,000; small machines far less | at most 8 |
| 1 | under 8,000 is the aim, at most 12,000 | at most 4, the baked picture is one of them |
| 2 | 2,000 | 1 |
| 3 | 200 | 1 |

They hold for machines of 40 m too. A moving part costs no more than a still one, because the whole machine is drawn as one mesh; a surface does cost. The full model that `make.py` builds may have several hundred thousand triangles, `far.py` makes level 0 from it.

**7. The order of work.** Force first: how it goes from the shaft to the tool. Then the goods: where they come in, where they change, where they leave, always in sight. Then what carries all that. Then full shape and movement, then a look from four sides and at three moments, then trim, wear and the far levels.

**8. Checks before handover.**

- `clash.py`: only teeth, bearings, pins and straps that belong together may cross.
- A film over one whole round: the last picture goes over into the first.
- Nothing floats, nothing is there without a purpose, and from 20 m its outline tells which machine it is.
- `far.py` prints the triangles of each level. Load the `.glb` in Blender and look at levels 1 to 3 from 25, 70 and 200 m.
- The importer takes it: `python unreal/Make/factory_parts/bake.py IN OUT content/data`, with the `.glb`, `_moves.bin` and `_moves.json` in the folder IN.
- `python3 tools/ci/check.py` for the whole repository.

**9. Handover.** `far.py ... --to FOLDER --surfaces` writes the `.glb`, its table of movements, the pictures and `layers.json`. That folder, named by the id, goes to the shared store, since the repository holds no model files. Then tell the owner of the drawing which ids are new. The scripts come by pull request.

**All in one go.** `game.py WORK TO ID...` does steps 7 to 9 for finished scripts: builds the areas, merges surfaces down to eight, makes the four levels (from the machine's size where it has no `far_shapes.py`), coarser near by until level 0 has at most 150,000 triangles or eight times the first error, and writes `TO/<id>/`. The largest halls need 8 GB and half an hour, so run those one at a time. Before delivering, shrink the far pictures to 512 wide: `make.py` pictures of all machines together are otherwise about 1 GB.

**Small pieces** (decorations, belt walls and floors, sorting gates, clutch, belt post, and also the rail track, the stock pen and the seven parts of the great clock house): `pieces.py WORK TO ID...`, one function each. **Better belts, lifts, shafts, gearboxes, pipes and pump:** `tiers.py SET TO` makes them from the first one's game files in other materials.

## The first way (`defs/`, `kit/`)

Every model is a short Python file that adds beams, stones, gears and roofs to a `Model`. One command makes all of them again, so a change of style, size or texture reaches every model at once. Nothing comes from outside: shapes and textures are made by these scripts (licence: own).

    pip install -r requirements.txt               Python 3.13, Blender comes with it
    python build.py OUT --content ../../../content/data [--only hearth]     models + the texture sheet

`build.py` fails when a model leaves the size in the game data, does not reach a port or has too many triangles.

| File | Holds |
|---|---|
| `kit/textures.py` | the shared texture sheet, 2048 x 4096, 512 pixels a metre, one strip per material |
| `kit/shapes.py` | beams, tubes, rings, arches, gears, bearings, roofs, the signal arm |
| `kit/export.py` | baked shading, .glb export, checks |
| `defs/*.py` | the models |

## What a finished .glb holds

- Metres, origin in the middle of the floor. In the scripts x = east, y = north, z = up. In the file and in Godot east = +X, up = +Y, north = **-Z**. The game data counts z towards the north, so Godot's z is minus the data's z.
- `<id>_lod0` to `<id>_lod3`: up to 25 m, 70 m, 200 m and beyond. At most 12,000 / 2,500 / 400 / 240 triangles for a normal machine, up to twice that for a very large one.
- Moving parts are child nodes with their pivot at the origin and these extras. `turns` = turns per turn of the drive shaft, negative for the other way. `axis` = a direction in the axes of the file.

| motion | extras | position at drive turn t |
|---|---|---|
| spin | axis, turns | angle = 360 x turns x t |
| swing | axis, turns, amplitude (degrees), phase (degrees), even | angle = amplitude x stroke(turns x t + phase / 360) |
| slide | axis, turns, amplitude (metres), phase, even | the same stroke, as a distance along the axis |
| scroll | axis, sign | the surface moves along U; U 1.0 = 4 m |
| signal | axis, side | an arm, drawn level. The game moves and paints it: up = working, half up and trembling = too little power, level = nobody needs it, nodding = hungry, down = full, limp = no power, jerking = pin broken, waving = choose something, folded away = switched off |

| level | axis, amplitude (degrees) or rise (metres) | how full a store is, 0 to 1, times the amplitude as a turn, or times the rise as a way along the axis |
| open | axis, amplitude (degrees) or rise (metres) | how far a door, lid or portcullis stands open, 0 to 1, times the amplitude or the rise |

- The stroke is heavy: slowly up in the first 68% of a turn, falling until 84%, then at rest. With `even` = true it is 0.5 + 0.5 sin(360 x turn): for parts on a crank or a rigid rod, which must stay together.
- Empty nodes: `port_<id>` (-Z looks outwards), `slot_tool`, `slot_drive`, `slot_mount`, `slot_key_part`, `smoke_1`, `fire_1`, `light_1` (a lamp; at most two).
- The way of the goods: `way_in_1_1`, `way_in_1_2` ... from `port_belt_in_1` to the place where the good changes, then `way_out_1_1` ... to `port_belt_out_1`. The change is out of sight: in the fire, under the hammer, in a hood. Extras: `wait` (goods queue here, .4 m apart), `at` (share of the work time, 0 to 1), `hot` (glow, 0 to 1).
- One material. The pictures are not in the .glb but beside it: `kit_colour`, `kit_normal` (+Y up), `kit_orm` (shade, roughness, metal), `kit_glow`. The strip `ember` glows, the strip `cloth` is pale and takes the team colour. Vertex colour is linear and multiplies the colour.

## Making a new model the first way

Read `defs/hearth.py` first. Then:

1. A new file in `defs/` with `make(m)` and `MODELS = {"id": (make, "id in the data")}`.
2. Keep to the size in the data. Goods arrive in the south and leave in the north, belt surface at 1 m (`m.belt_stub`), shaft centre at 1.5 m in the middle of the west side, passed on to the east side. Pipes connect at 2.5 m.
3. At least the south side is open. You must see goods, gears and work. What moves must work like a real machine: teeth meet, cams touch what they push, ratios fit the number of teeth, nothing passes through anything else.
4. Roof colour shows the kind: `dig` straw (digs or drives), `fire` slate (fire and metal), `wood` green (wood and cloth), `store` clay tile (assembles or stores).
5. Every machine has `m.signal`, visible places for its slots, and its own outline.
6. `m.near(1)` = only in the nearest level, `m.near(2)` = the two nearest. Small shapes drop out by themselves. Write level 3 by hand from two to four boxes and a one-row roof.
7. Look at it from the south-west, the south-east and close to the moving parts, at two positions of the shaft, before calling it done.
