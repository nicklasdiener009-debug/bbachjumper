# World and overall picture: handover, 2026-12-27

**In main:** the regions that play differently (seven steps), the leading team turning the world's hour, caves, and with this change the reworked mountains with their new stone, and the bushes that can be picked and the Millcap patches (map 844d0f5c). Why and how: `docs/decisions/world.md`.

**Seen in Unreal on Windows:** the mountains and their stone from the start yard of the Iron Hills; 16 views on an RTX 4060 Ti at 1920 by 1080 take 8.6 to 13.6 ms on high (measured with the stone before this one).

**Not seen in Unreal yet:** the Weathering Yard, geese, goats, stags, the lost flock, wild horses, grass fire, falling trees and rocks, the early night and the called storm. The shade of the woods (eyes that get used to it at once after a jump) waits on the branch `claude/iron-mountains` until it has been compiled there.

**Also not seen in Unreal yet (2027-01-02):** the great oak with its brook, the turf for a small eye, the Millcap patches, the clear warm day. Look whether the oak is found at `/Game/Made/Brook/Stand/great_oak` (else its boxes stand bare and the log says so), whether its crown keeps its leaves from afar, and whether the small turf moves too much in the wind.

**Nor these (map a6296cd6):** the fallen trunk, the old wall, the stump's steps and the saw shed (`/Game/Made/Brook/Stand/<name>`), flax tufts and dew near each home. Look whether the dew reads as water at .45 of a spring's size, and whether the trunk's hollow is light enough to build in.

**Nor this (map 27d21c9e):** the Iron Hills' ridge (`iron_ridge`). Look whether the dark rock reads against the red ground, and whether its shape (605,000 triangles) costs too much from near.

**Nor this (map e0c9aac4):** Stonevale's viaduct (`stone_viaduct`). Look whether the pale stone reads as pale and the cistern's water shows.

**Nor these (map 0b1c1cdc):** `dye_terraces` and `tar_landing`. Look whether the cloth lengths can be told apart (they differ only in light and dark), and whether the black pools and the pond show.

**Test pictures without Unreal:** `world/unreal/valley.py VIEW OUT [width] [samples]`, places in `preview_views.py`; `iron_peak` and `iron_range` show the mountains. Judge shapes, colours and stone by them, not the light; the haze there hides far mountains.

**Changing the map:** build it with `world/build_map.py`, put the new checksum into `world/map.json`, run `playable`, `caves`, `first_minute` and `caches` with `FF_MAP`. The map must be with both the server and the game. Old worlds open on the new land; what was built where the ground changed can float or be buried, so leave the ground at building places alone.

**Goods, how to build them:** `FF_SURFACES` names the folder with the surfaces. From `assets/source/models/fine`: `python goods/export.py OUT --menu MENU --part N/4` for N = 1 to 4 at once, and only when all four have ended `--sheet`. One new good: add it to `small_goods.py`, put the `goods_cells.txt` of the last time into OUT, export with `--only ID`, then `--sheet`.
