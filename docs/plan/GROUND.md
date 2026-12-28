# What lies under the ground

How finding ore hangs together. Why it is so stands in [decisions/depth.md](../decisions/depth.md).

| Word | Means | In the code |
| --- | --- | --- |
| vein | ore that the map holds, the same for everybody | `Map::deposits` |
| lode | rich ore deep down that no map holds; each world draws its own, two around every site, three to four times as rich | `World::draw_lodes`, weights `LODES` in `content/source/build.py` |
| rod | the tool of a prospector, four of them; a better one hears further and harder ore | tools of kind `rod` in `content/source/build.py`, `Content::rod_for`, `Content::best_rod` |
| reading | what a rod said in one place: between so and so far, or nothing within so far | `Reading` in `crates/api/src/ground.rs` |
| voice | all readings of one team about the same vein | `HeardSeen.voice` |

## How a team comes to know a vein

1. At the start it knows the veins around its home, and how rich they are.
2. Whoever walks by finds one: from 35 m, or from further off for what stands above the ground (`SEEN` in `build.py`). Standing on it shows how rich it is; whoever assays sees that from afar.
3. Only prospectors listen (`Ability::Dowse`): with a rod in the bag, standing still for three seconds, on foot and with no weapon out. Changing the rod meanwhile ends it. The answer is a ring around that place, narrower the closer the vein is. Three fine rings from places well apart, which don't lie in a line, name it, or two when the rod also tells the quarter of the sky (`Ability::Bearing`). So does standing nearly on it.
4. Lodes answer only to somebody with `Ability::DeepEar`, and a rod one level better than the ore needs above. Only a strong mine head reaches one.

What one finds the whole team has on its map. A vein is dug as before, since whoever stands there has found it; a lode only by a team that has found it. The same place always answers the same, so asking twice gives nothing.

## Who knows what

The server never tells a client where an unknown vein or lode is: `GroundSeen` carries what the team has found and heard, no more. The veins of the map are in the map file that every client has, so a changed client could read those, as it always could. Lodes, which are worth the most, are drawn by the server and never told before they are found. They are written into the save, so a later version of the game never moves one.

On an expedition nothing of this counts: what is there is seen.

## Where it is

Rules `crates/world/src/ground.rs` (section 78 of a save), messages in `crates/protocol`, the copy of a client `KnownGround` in `crates/client-core/src/view.rs`, the map page `crates/menus/src/screens/map.rs`, numbers `lodes_per_site` and `dowse_*` in `content/source/players.json`. A save from before all this keeps every vein on every map.
