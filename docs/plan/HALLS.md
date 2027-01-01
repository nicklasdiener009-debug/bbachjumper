# Halls

What stands around a machine changes how it works. Why it is so stands in [decisions/depth.md](../decisions/depth.md).

A room with walls all round and a roof gives **light**, **air** and **calm**, each in up to four steps. Which pieces the walls and the roof are of decides how much of each.

| Quality | Comes from | Gives a machine |
| --- | --- | --- |
| light | windows of linen or leaded glass, glass roofs | now and then a run that takes no goods |
| air | slatted walls, brick lattices, smoke ridges | speed, and fuel that lasts longer |
| calm | thick, filled and bound walls | less force, less noise |

A wall can't be everything: what lets light in lets the noise out. And machines differ in what they make of it (0 to 3 for each): benches and looms want light, ovens and engines air, vats and the still calm. A machine that lists nothing belongs outdoors and loses nothing there. So a hall is planned for the machines in it, and no hall is the best one.

## Rules

- The floor around a machine is filled out in squares of half a metre until walls stop it, at most `hall_widest_metres` wide, and again on every storey up to the roof. Belts through a belt wall and doors don't open a room; a broken wall does.
- At least `hall_roof_pct` of the floor has to lie under a roof. Smoke ridges count as roof.
- Each square metre of walls and roof gives what its piece gives (`pieces`), and only on a side that isn't built against another wall. The share of the whole shell decides the step (`from_pct`).
- Machines whose floors are at the same height stand in the same hall and get the same steps.
- If at least `hall_kin_machines` machines in it, and all of them, are of one guild's craft, its strongest quality is one step higher.
- Nothing is ever worse than without a hall.

The world looks at halls only where something was built, taken away, broken or mended, a few each tick (`crates/world/src/halls.rs`), and tells the factory with `SiteChange::Housed` what a machine gets. What is still to be looked at is save section 81, which is only there while there is any. After loading all halls are looked at, and a machine whose hall is another one by now is due like one that was touched.

A client works out the same room by itself from what stands there, so nothing is sent for the plan that the machine's page shows, nor for the one beside the world while a wall or a roof is in hand. While a room is open both show what it will give once it is closed, and where it is open.

## Where it is

| What | Where |
| --- | --- |
| numbers: steps, pieces, machines | `content/source/halls.json`, `hall_*` in `content/source/factory.json` |
| the room around a place | `crates/building/src/halls.rs` |
| when it is looked at, saving | `crates/world/src/halls.rs` |
| what a machine makes of it | `hall_touch` in `crates/content/src/craft.rs` |
| for the menus | `crates/client-lib/src/hall.rs`, page `crates/menus/src/screens/hall.rs` |
| models of the seven pieces | `assets/source/models/fine/building/halls.py` |

A new piece needs a line in `pieces`, a new machine one in `machines` if it likes to stand in a room.
