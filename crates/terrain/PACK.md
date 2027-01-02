# Map pack, version 1

One file with everything about the land that never changes during play. The simulation and the client read the same file, so what a player sees is what they stand on. Made by `world/build_map.py`, read and written by `src/pack.rs`.

Numbers use the encoding of `ff-base` (7 bits a byte, lowest first; signed ones zigzag), unless a size is given. A text is its length and UTF-8. A list is its length and its entries. Every pack has exactly one encoding: anything else is refused.

    magic      4 bytes "FFMP"
    version    2 bytes, little-endian, 1
    side       tiles along one side, 1 to 64. The middle of the map is 0, 0
    base       signed, centimetres: the lowest height, within 1,000,000 of 0. Heights and water are counted from it
    regions    texts, at most 255
    resources  texts, ids of the content
    site kinds texts
    sites      id, site kind, region (0 none, else its place in the list plus 1), x, z in mm, radius in m
    starts     for each team the site where it begins
    ore places resource, purity in percent, site, x, z in mm
    places     kind as text, x, z in mm (town, visitor gates, raid camps, things to discover, villages)
    roads      each a list of x, z in mm
    kinds of things   name, half the width and the height in mm of the box that stops a body; 0 wide: a bush, which stops nobody
    tiles      side * side, west to east, then south to north; each its length in bytes and:

| Part of a tile | Layout |
|---|---|
| heights | 64 x 64, one every 2 m, centimetres above base, at most 65,535. Stored is the difference to `west + south - south-west` (at the edge of a tile the one neighbour there is, for the first 0) |
| ground | 64 x 64 kinds as runs (how many, kind): grass, forest, heath, rock, sand, road, bed, marsh, flowers, pale rock, red rock, snow |
| home land | 8 x 8 squares of 16 m as runs: 0 wild, else the region's place plus 1 |
| water | 16 x 16 levels, one every 8 m, as runs: 0 dry, else centimetres above base plus 1 |
| things | trees, rocks and bushes: kind, x and z in cm from the south-west corner of the tile, turn (256 parts), size in percent. In order of z, x, kind, turn, size |

**Between the points** the land is two flat triangles per square of 2 m, split from the south-west to the north-east corner. Water is split the same way on its 8 m squares; a square with a dry corner has no water. The client must draw exactly these triangles. The last row and column of points is the edge of the map. The last water points lie 6 m before it; from there the water goes on level.

**Things** are stored with their size; the box that stops a body is always upright, unturned, and `half * size / 100` wide to each side.

Sites, team starts, ore places and resources: at most 65,534 of each. Sites, ore places, places and roads lie inside the map. A run is as long as it can be: two runs in a row never have the same value.

## Buildings that stand from the start

A map may go on after its last tile with boxes that stand from the start: the buildings of an extraction map, and what stands about the team's start on the big one. Read and written by `src/blocks.rs`, made by `world/abbey_blocks.py` and `world/yard_blocks.py`. The same bytes also stand alone in a file with the ending `.ffblocks`, for drawing.

    magic      4 bytes "FFBL"
    version    2 bytes, little-endian, 1
    kinds      texts: what a block looks like; `ledge` also carries what players build, and nothing is built through it
    blocks     kind, lowest corner, highest corner; each corner x, y, z in mm
    spots      kind as text (chest, guard, lamp, cache for the chests of the big map, and forage for what lies or grows about to be taken; the name is then the kind and a number; spring: dew to drink, nobody takes it away), the name of its place on the map, tier 1 to 5, x, y, z in mm

Refused are more than 65,535 blocks, blocks without thickness or of an unknown kind, anything beyond 5 km from the middle, blocks that touch more than a million squares of 8 m together, and tiers other than 1 to 5. A spot's kind and place are free texts: a reader skips what it doesn't know.

They stop a body like trees do: `Map` gives both as `Solids`. A pack without buildings has nothing here.
