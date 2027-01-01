# The game in Unreal

Unreal 5.9. It draws the world and takes input; every rule is in the Rust library (`crates/client-lib`).
**State: written as text, not compiled yet.**

    python3 unreal/make.py            # models, library, compile, assets
    python3 unreal/make.py play                 # the game, for a person: main menu, own worlds, the big map
    python3 unreal/make.py menu                 # the main menu, with a running factory behind it (Data/menu.json)
    python3 unreal/make.py walk --out=FOLDER    # the fixed walk, to film
    python3 unreal/make.py act --out=FOLDER     # the player walks and builds by itself (Data/act.json); --map=FILE for real land,
                                                # --script=unreal/Data/factory.json for a running factory that stands there from the beginning
    python3 unreal/make.py duel --out=FOLDER    # two fighters fight the recorded duel (Data/duel.txt); needs the pack `fighters`

`make.py` says what each step does. Tests without Unreal: `python3 -m unittest -q test_make` in `unreal/Make`.

## Everything is text

- **Modules** are in `Source/`, one for every area, each with one owner. An area uses only `FFLink`, never another area.
  What an area draws is one actor, named in `Config/DefaultGame.ini`; the main module starts it.
- **Assets** are made by one script per area, `Make/<area>.py` with `make()`, listed in `Make/assets.py`. They go to
  `Content/Made/<Area>` and never into git. Nothing in `Content/Made` is edited by hand.
- **Numbers** to tune are in `Data/`, such as the light and the fixed walk.
- New files start with our own line, not with Epic's. No content from Epic or Fab.

| Module | Holds |
| --- | --- |
| `FactoryFighter` | Starts the game |
| `FFLink` | The Rust library: loaded while running, asked once a frame |
| `FFPlayer` | Input, eyes, building, the fixed walk, the other players as plain shapes |
| `FFYard` | The forge yard |
| `FFLook` | Sun, sky, air and picture |
| `FFFactory` | Machines, belts and goods, and what hangs on machines: fire, smoke, steam, sparks, dust |
| `FFEffects` | Rain, falling leaves, and the wind and light that all effects need |
| `FFWorld`, `FFWorldEditor` | Land, trees, water |
| `FFMenus` | Screens and the display during play |
| `FFSound` | Plays what `crates/sound` mixes; silent in runs without a person |
| `FFCombat` | Fighting |
| `FFPeople` | Everybody who isn't fighting, and the own arms; needs the pack `people-1` in `assets/packs`, or the folder `FF_PEOPLE` |
| `FFTests` | Tests named `FactoryFighter.*` |

## Directions

X north, Y east, Z up, centimetres, from the middle of the map. A turn in the simulation is the yaw.
`Source/FFLink/Public/FFPlace.h` is the only place that converts.
Our models have x east, y up, z south. `Make/turn.py` turns them before Unreal reads them, so north is +X in every mesh.

## Machines, belts and goods

`crates/drawing` works out where everything is; the client core hands its lists to `FFFactory` (`crates/drawing/include/ff_draw.h`),
which copies them into instanced meshes, one per model and square of land of 64 m. Models named `<id>_2`, `<id>_3` are other looks of a building piece, and the place decides which one is shown. Machines and belts are moved by their
material alone (`Make/factory_parts/motion.hlsl`), from four numbers per copy, so they cost the processor nothing until they change.

- Models: a folder with the finished `.glb` files, named by `FF_MODELS` or in `assets/packs/models`, before `make.py models`.
- The import keeps what hasn't changed. `FF_ONLY=hearth,belt_*,plank` makes only those new; what was never made is then not drawn, and is named in the log.
- `-FFFactorySample` shows a made-up line of hearths south of the yard, without the client core; `-FFFactorySample=40000` so many of them, to measure.
- `ff.Quality` 0, 1 or 2 on the console: low, middle or high, see `Data/quality.json`. `make.py costs --place=yard --out=FOLDER --levels` measures all three and says which one reaches 60 on this computer.
- `make.py route --out=FOLDER` times every picture on fixed ways (`Data/routes.json`): field, riverside, and the same factory with 1, 20 and 100 running hearths. It gives the middle, the slowest 5 and 1 in 100 and the worst, for standing, walking, turning fast, opening the bag and building a belt.
- `stat FFFactory` on the console shows what it costs.
- Tests without Unreal: `python3 -m unittest -q test_factory` in `Make`.

## Fire, smoke and weather

Every effect is a mesh of loose squares that its material puts in their place from the clock alone, so a thousand
chimneys cost the processor nothing. How they look is text in `Make/effects_parts`: numbers in `looks.py`, shader code in
the `.hlsl` files. `python3 Make/effects_parts/preview.py FOLDER [--film] [day|late|against|night|forge|chimney|rain|snow|autumn]`
draws them without Unreal. The moments of smoke and fire come from a small simulation in `assets/effects/source`.

A model says where it gives off what, with empty nodes: `fire_1`, `smoke_1`, `steam_1`, `sparks_1`, `dust_1`. Extras:
`size` makes one larger or smaller (1). For sparks `per` is how many strokes fall in one cycle of 24 turns of the shaft, a
whole number, and `at` at which share of a stroke it strikes. They only show while the machine works. A plain piece, which stands in for a machine without a finished model, takes its
marks and chimneys from `WORKS` in `Make/factory_parts/standin.py`.

Rain and leaves follow `ff_weather`, the same for every player. While snow lies on the land the same pieces fall as
flakes and no leaves drop; `-FFWeather=rain=0.8,snow=1` shows it. `-FFWeather=hour=18.5,rain=0.6` holds the weather still (`dry=1`, `turned=1` or `snow=1` the season)
for a film; `wet=1` shows the soaked ground of the brook (`make.py act --weather=hour=0` passes it on); without it, runs without a person have none.

## Light and colours

`Data/light.json` holds the whole look: the late afternoon of films at the top, then the running game's light for eight
hours of the day and for a closed sky. `FFSky.cpp` goes smoothly from one to the next (`FFMood.h`, no engine in it) and
moves sun and moon; `FFMood::Season` adds the year: warm haze in autumn, a pale cold sun while snow lies. The palette of the picture is `Make/grade.py`, the sky with its clouds, stars and moon dial `Make/sky.py`.
`python3 Make/look_preview.py FOLDER [picture ...]` shows every hour without Unreal, and what the colours do to pictures
of the game. In the game: `-FFWeather=hour=20`.

## Looking at a model

    python3 unreal/make.py look --job=FOLDER --out=FOLDER

brings the `.glb` files of a folder into Unreal and takes five pictures in the light of the game, without the
rest of the game. What else the folder may hold (places, views, light, lamps, pictures, a style from another
branch) stands at the top of `Make/stage.py`. On the shared Mac `make.py looks` waits for such folders in
`FF_HOME/looks/in/NAME/` and starts when a file called `ready` is there, so copy that one last. The pictures,
`log.txt` and `times.txt` land in `FF_HOME/looks/out/NAME/`, and `done` comes last. Only the newest 20 are kept.
