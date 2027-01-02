# The land

- `build_map.py` turns the planning map of 16 m squares (`docs/plan/world-art/map/tools`) into real land: a height every 2 m, rivers with banks and fords, roads, forests, rocks. About 4 minutes; needs `numpy` and `scipy`. It cuts paths until nobody can get stuck and every site, ore place and camp can be reached on foot, or it stops.
- `shaped.json` holds what is shaped by hand on top of that: the brook and the level yard in the ore valley.
- `mountains.py` shapes the rim of the land as water would: valleys that branch, ridges between them, bare peaks, and shelves for whatever has its place up there.
- `yard_blocks.py` puts what stands about the team's start and stops a body (woodshed, carts, casks, fences) round the edge of the yard, clear of the building ground. `build_map.py` adds it to the pack and writes it alone as `world.ffblocks`, which goes beside the map for drawing.
- `places_blocks.py` puts up what stands at the places of the map (ruins to villages, the town and its clock) with their chests; `build_map.py` also chooses where the villages lie.
- `small_places.py` adds the smaller places between those, what stands beside the roads, and the small finds all over the land.
- `pack.py` writes the map pack. The layout is in [crates/terrain/PACK.md](../crates/terrain/PACK.md); `crates/terrain` reads it for the simulation, `client/world/native` for drawing.
- `map.json` names the map everybody uses, by its hash. The pack is 18 MB and stays out of git. Your own build can differ in single centimetres on another processor, so for playing together take the file with that hash.
- `make_test_pack.py` writes the tiny map in the tests of `crates/terrain`.

After every build, and every night, a second check with its own code looks at the finished map: ways in and out everywhere, room for a machine on every ore place, and ore, fresh water and level ground at every start.

    FF_MAP=client/world/maps/world.ffmap cargo test --release -p ff-terrain --test playable -- --ignored

## The extraction map

`build_abbey.py` makes the land of the Sunken Abbey from its plan, `docs/plan/world-art/map/expedition.json`, in a few seconds and in the same map pack: 1,536 m square, 1 MB, not in git. The valley is 600 m wide and closed by cliffs. The crypt is an open hall in the rock south of it, because land has only one height at a place: a stair takes a body from the n-th place `stairs` to the n-th `stairs_down` and back, and the roof has to be built. Ways in and out are the places `entrance`, `exit` and `deep_exit`. Its buildings are in the pack, and alone in `abbey.ffblocks` for drawing: stand-ins of plain boxes from `abbey_blocks.py`, with the right sizes, doors, stairs and cover, and spots for chests and guards.

    python3 world/build_abbey.py abbey.ffmap
    FF_ABBEY=$PWD/abbey.ffmap cargo test --release -p ff-terrain --test playable -- --ignored abbey

`build_extraction.py OUT_FOLDER` drafts the land of the three extraction maps at 2 x 2 km, with places, paths, cover and loot, draws them from above and checks that all of it is reached on foot. Names, positions and ways out come from the lists in `extraction/`; for the salt mine it also draws the three tunnel levels and checks them. With `--pack` it also writes each map as `KEY.ffmap` and `KEY.ffblocks`, which the game loads like the abbey's: the starts are the `entrance` places, the ways out the `exit` places and the loot spots `chest` spots. Turned walls and fences become rows of upright boxes. The tunnels of the salt mine are not in its pack. All three are checked and walked every night, one at a time:

    python3 world/build_extraction.py OUT_FOLDER --pack
    FF_EXTRACTION=$PWD/OUT_FOLDER/abbey.ffmap cargo test --release -p ff-terrain --test playable -- --ignored the_extraction_map
    FF_EXTRACTION=$PWD/OUT_FOLDER/abbey.ffmap cargo test --release -p ff-world --test extraction -- --ignored

The abbey's finished buildings are models beside those boxes: `world/abbey/gamemodels.py` writes `abbey.ffmodels` and `meshes/*.glb`, which are not in git. `abbey.ffmodels` goes beside the map, both go into `unreal/Data/Made/abbey/` before `make.py assets`. Unreal then draws them in place of the boxes; what stops a body stays the boxes.

## The land in Unreal

What a player sees is made from four things, and only the first is stored:

1. **The map** (`world.ffmap`): heights, kinds of ground, water, trees and rocks. The simulation walks on it, and `AFFLand` in `unreal/Source/FFWorld` draws exactly its triangles.
2. **What lies on it**: `FFCover.h` works out for every 2 m how much litter, mud, stone, rock or snow shows, how damp it is, and in which colours, from the slope, the trees, the water and the region.
3. **What grows on it**: `FFGrowth.h` has one line for each plant: where it likes to be, how many, how big, in which region. Change a number there and the whole world follows. Bushes to pick (hazel, bramble, shrub) are placed by the map: `BUSHES` in `build_map.py`.
4. **How it looks**: `unreal/Make/land_numbers.py` has the tints and sizes, `world/unreal/trees.py`, `sprays.py`, `undergrowth.py`, `plants.py`, `rocks.py`, `wild.py` and `gear.py` make the shapes, `surfaces.py` paints what they and the ground wear, `unreal/Make/breeze.py` moves them in the wind. All of it is our own: nothing is scanned.

None of it needs Unreal to be tried out. `valley.py` draws any place from the same rules and the same files:

    python3 world/unreal/make_files.py          the map as plain files, 10 seconds
    python3 world/unreal/brook_files.py         shapes and pictures for Unreal, five minutes
    <python with bpy> world/unreal/valley.py greatwood picture.png

The places are in `preview_views.py`. Light, haze and water differ from Unreal's, shapes and colours don't.

## Look at it in the old Godot client

    python3 world/build_map.py client/world/maps/world.ffmap
    python3 client/world/make_textures.py
    python3 client/tools/build.py
    godot --path client res://world/ride.tscn

The ride follows a road at the speed of a horse. More in `client/world/ride.gd`: another road, standing still, measuring, counting triangles, and a check that the drawn land is the land of the simulation.

    cargo run --release -p ff-terrain --example map_info -- client/world/maps/world.ffmap

The ore valley with the yard: `-- --yard --at=1768,-2026.4 --look=0,3 --height=1.66`.
