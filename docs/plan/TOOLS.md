# Tools of parts

How the tools that hands gather with are put together, and what follows from it. Why it is so stands in [decisions/depth.md](../decisions/depth.md). What is fitted into sockets, habits and scars are as for all gear: [GEAR.md](GEAR.md).

An axe, a pick, a spade, a sickle and a rod are each four parts: a **head**, the **metal** it is of, a **haft** and what is bound around it. That makes about 9,000 different ones out of 44 parts.

| Part | Decides | How many |
| --- | --- | --- |
| head | what the tool is for, and its trick: planks right from the tree, two pieces at once, what hides in the seam, a swing that gets faster | 4 for each kind, 3 for spades |
| metal | how hard a rock it breaks, how fast it is, how long it lasts, how fast it gets used to its work, how much it finds; for a rod what it hears best | 10, and lead for rods |
| haft | pace, wear and learning against each other | 7 |
| binding | the same, smaller, and more finds | 7, or none |

Every part gives something and takes something, so none is best at everything: a scythe is slow until it is in its swing, gold finds the most and wears out first, sky steel is the fastest and hardly gets used to anybody. A part comes with a stage and is made of goods of the factory; its component (`base` in the data) brings its traits into the reactions of [GEAR.md](GEAR.md).

## Rules

- The parts are four small numbers in `Piece::parts` (`ToolMake::packed`). 0 in all of them is the plain tool, the good that a joiner's bench makes. Whoever has none in the bag makes it like all others, of what its parts are of.
- `CraftAct::Make` puts a tool together, at the anvil, so good work lasts longer. `CraftAct::Refit` changes parts of an own one and costs only what is new. It remembers what it has got used to and keeps what is fitted into it; only a new head is as whole as a new tool.
- The right tool comes into the hand by itself: the one of its kind that was chosen (`CraftAct::Wear`, kept in the kit from place `CHOSEN_TOOLS` on), otherwise the fastest that can do it.
- Four of a kind have room, one for every head. None of them ever goes to make room for another.
- Hands still get everything without a spade or a sickle. Stone, iron and steel axes and picks of the workbench are as they were.
- Others see exactly the tool that somebody holds (`PieceLook::parts`).

A swing is kept only while somebody goes on: the scythe loses it after `tool_swing_seconds`, and it helps no other tool. What wears very fast (gold with silk) is more than one blow older at once, so the page's number holds for every make.

## Where it is

| What | Where |
| --- | --- |
| heads, metals, hafts, bindings and their numbers | `content/source/gear/tools.json`; format `tool_parts` in `tools/content-format/FORMAT.md` |
| what a make is and does | `crates/content/src/tools.rs`: `Content::made`, `Made`, `ToolMake` |
| rules of the world | `crates/world/src/tools.rs`, making and changing `crates/world/src/kit/craft.rs`; tests `crates/world/tests/own_tools.rs` |
| the page | question `tools` in `crates/screens/src/tools.rs`, page `crates/menus/src/screens/toolbench.rs`, how the pictures of parts lie on each other `crates/menus/src/tool_look.rs` |
| models of the parts | `assets/source/models/fine/tool_parts.py`; pictures for the menus `tool_pictures.py`, models for the hand `tool_hands.py` (pack `people-1`, `tool_*.glb`) |
| in the hand | `FfFrame.tools` and `own_tool` in `ff_client.h`; `unreal/Source/FFPeople/Private/FFTools.cpp`, colours and names `FFToolParts.h`, surfaces `unreal/Make/tool_look.py` |

## Another part

1. A line in `tools.json` with the next number of its slot, and its texts. Numbers are never used again: saves hold them.
2. Its shape in `tool_parts.py`, or for a metal its colours in `tool_pictures.py`; then the pictures (`tool_pictures.py OUT`, `--list`) into `crates/menus/art/tools` and the models (`tool_hands.py`) into the pack.
3. Its row in `FFToolParts.h`. `test_people.py` and the test `every_part_has_its_pictures` say what is still missing.
