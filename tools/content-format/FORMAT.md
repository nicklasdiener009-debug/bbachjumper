# Content data format, version 1

Everything in the game that is a thing or a number lives here, not in code.
`example/` is a small correct set. Copy it, then replace its contents.

    python3 check_content.py <folder>             lists every mistake, exit code 0 when correct
    python3 -m unittest test_check_content        tests the checker itself

`check_content.py` is the exact definition. If this page and the checker differ, the checker wins.

## Files

    <folder>/format.json          {"format": 1}
    <folder>/<kind>/<any>.json    a list of entries

Kinds: `items recipes machines transports structures resources regions stages unlocks clocks rarities balance parts finds trades fare skills treatments guilds refining calls traits patterns components reactions habits tool_parts`.
Split a kind over as many files as you like (one per stage works well), so that people can work side by side.

## Rules for every entry

- **id**: `snake_case`, unique within its kind, at most 48 characters. Never rename an id after the first playable build, because saves refer to it. Change `name` instead.
- **Whole numbers only**, so that every computer gets the same result.
- **Units are in the field name**: `_ms` milliseconds, `_cm` centimetres, `_w` watts, `_l` litres, `per_min` items or litres a minute at 100% speed. A solid `amount` counts pieces, a liquid or gas `amount` counts litres.
- **Times are multiples of 50 ms**, one simulation step.
- Unknown fields are errors, so typing mistakes show up. Free remarks go in `note`.
- Our own names and text only, never those of another game.

## Kinds

Fields marked * are required.

**items**: `id* name* form*` (solid, liquid, gas) `stage* category*`, `stack` (required for solids), `color` (`#rrggbb` in small letters, how it looks in a pipe; required for liquids), `description`, `tags`, `raw` (comes out of the ground), `falls_after` (as in resources, for wood that comes from no grove), `disposable` (the player may destroy it), `value` (it can be sold for this; leave out if not sellable), `weight_g` (grams per piece of a solid), `rarity`, `tool` (hands gather with it: `kind` axe, pick or rod, `level` 1 to 9, `pace_pct`; the best one in the bag is used by itself. A rod is for dowsing: it hears ore whose pick has at most its level, and its pace is how far), `by_tool` (hands get this only with a tool of this `kind` and at least this `level`; otherwise they get the item `without`).

**recipes**: `id* name* stage* machines*` (any of these can run it) `inputs* outputs* duration_ms*`. Each input and output is `{"item", "amount"}`. Mark an unwanted output with `"by_product": true`; at least one output is the main product. Also `power_w` (replaces the machine's), `by_hand`, `hand_at` (a machine: by hand only near one of these), `alternate` (found by exploring; the game must be finishable without it), `region` (comes out right only in this country) and `from_m` (only at this height or above); the game must be finishable without these too. Outputs never depend on chance.

**machines**: `id* name* stage* kind* size_cm* ports* build_cost*`

Optional `loudness` (whole, at least 1): how far the machine is heard while it works; without it the machine is silent.

| kind | also needs |
|---|---|
| extractor | `extracts` (resource ids), `extract_per_min` at 100% purity and speed |
| crafter | `power_w` |
| generator | `generates_w`, `source` (fuel, water, wind, animal); with fuel also `fuels: [{"item", "duration_ms"}]` for one piece or litre. `generates_w` is the average. With wind also `high: {"from_m", "speed_pct"}`: so much more force from that height on |
| power_storage | `stores_kj` (kilojoules: 1 kJ gives 1000 W for 1 second), `max_in_w`, `max_out_w` |
| storage | `slots` or `tank_l`; `gives_for_worth` (a solid item): once a minute the goods in it become this, one for every `keepsake_worth` of their value; `serves` (a table: the hungry and thirsty of its team take servings out of it); `for_hands` (a chest: what its team makes by hand in reach of it takes what the bag lacks out of it) |
| special | nothing (core, market, bell, portal) |

- A port is `{"id", "kind": belt/pipe/shaft, "flow": in/out, "pos_cm": [x,y,z], "facing"}`. x is east, y is up, z is north, measured from the middle of the machine's floor. A recipe needs one belt port per solid and one pipe port per liquid or gas, on each side. A shaft port carries power.
- Generators may also have: in a fuel, `leaves: [{"item", "amount", "per_fuel"}]` (so many pieces after burning so many of that fuel); `needs: [{"item", "per_min"}]` for a second supply such as water; `min_w` and `max_w` for output that swings with the wind.
- An extractor may have `floods: {"item", "litres_per_item", "deep_cm"}`: so much of a liquid runs in with every piece it digs, stands so far below its pipe port, and has to be pumped out.
- `tiers`: `[{"name", "stage", "speed_pct", "power_pct", "build_cost", "key_part"}]`, better versions of the same machine in rising order, compared with the plain machine at 100. `key_part` is optional: the item that sits in the machine, and without it the machine works one tier lower. Raiders can steal it.
- `speed_curve`: `[[speed %, power %], ...]`, must contain `[100, 100]`. Values between points lie on a straight line. Without it the machine has one speed.

**transports**: `id* name* stage* kind* build_cost*`

| kind | also needs |
|---|---|
| belt, lift, splitter, merger, sorter | `per_min`, one of 60 80 100 120 150 200 240 300 400 600 1200 (it must divide 1200 evenly) |
| pipe | `litres_per_min` |
| pump (in at the south, out at the north, force goes in at the west and on at the east) | `litres_per_min` from 60, `power_w`, `lift_cm`; the balance needs `pipe_push_cm` and `pump_suck_cm` |
| pipe_cross (joins up to four pipes, either way) | nothing |
| lever, sensor, gate (signals that switch machines; no ports) | nothing |
| post (one belt in, one out; carries a line further) | `per_min` |
| shaft, gearbox, clutch | `max_power_w` |
| cart, rail, boat, mount (an animal that a player rides), hand_cart (a player pushes it) | `speed_cm_per_s` |

Optional: `cost_per_cm` (one `build_cost` per this many centimetres of length), `max_length_cm`, `max_slope_pct`, `power_w`, `ports`, `slots`, `tank_l`, `lift_cm` (how high a pump lifts), `rules_per_exit` (sorters), `priority` (splitters and mergers that prefer one side).

**structures**: `id* name* stage* kind* size_cm* build_cost*`, `health`, `upkeep` as `[{"item", "per_day"}]`, `boxes_cm`, `leaf_cm`. `kind` is floor, wall, gate, roof, stairs, support, alarm, trap or decoration. Upkeep is paid from a storage with `upkeep_range_cm`, which belts can fill; it pays for everything in that range.

- `walk_cm` (machines, optional): boxes like `boxes_cm` that stop a walking body, where the model leaves room. Building, reach and everything else take the whole size. Written by `tools/content-format/walk_boxes.py` from the models.
- `boxes_cm`: `[{"from": [x,y,z], "to": [x,y,z]}]`, the parts that stop a body, at most 32, inside `size_cm` and measured like ports. So one can climb stairs and walk through a doorway. Without it the whole size is one solid box. A step that is climbed without jumping is at most 50 cm high. A person is 60 cm wide and 180 cm tall.
- `leaf_cm`: `{"from": [x,y,z], "to": [x,y,z]}`, what fills the opening in `boxes_cm` while the door or gate is shut. Whatever has it can be opened and shut, and is built open.

**resources**: `id* name* item* basic* purity_pct*` (the richness levels that occur), `falls_after` (sorts of trees and rocks on the map that give the item by hand, each with after how many pieces it falls), `seen_m` (from how far somebody who walks by notices it, 35 if left out), `lode` (how often a lode deep down is of this against the others, 0 if left out). Every region must have every basic resource.

**regions**: `id* name* resources*` as `[{"resource", "share_pct"}]` (its share of the whole world's supply), `special*` (its rich one), `favours` as `{"machines", "speed_pct"}`: crafters and extractors that run so much faster in this country.

**stages**: `id* name* order* planned_hours* delivery*` (the big delivery that ends the stage).

**unlocks**: `id* name* stage* how* gives*`. `how` is start, milestone, research or found. `gives` lists `recipes`, `machines`, `transports` and `structures`. Milestones need `order` within their stage. Optional `subject` (what the step is about, for sorting the research road), `cost`, `needs` (other unlocks) and `like`: the one of the things it gives whose picture stands for it. Every recipe, machine, transport and structure must be given by some unlock.
Optional `tasks`: the tasks of its lesson, at most 32, each a list of conditions that must all be true at the same moment: `{"kind": "hold", "item", "amount"}` (the team has it in bags and chests), `make` and `by_hand` (made since the lesson began, by anything or by hand), `{"kind": "build", "machine", "amount"}`, `{"kind": "join", "from", "to": [machines]}` (belts or shafts lead from one to the other), `{"kind": "run", "machine", "recipe", "runs"}`, `{"kind": "feed", "machine", "item"}`, `{"kind": "drive", "like", "amount"}` (so many engines, mills or wheels of any kind, with something to burn if they burn anything; hints speak of `like`), `{"kind": "driven", "machine", "like"}` (a shaft leads from any of them to this machine). Saves remember a done task by its place in the list, so after the first playable build new tasks only go at the end, and none is taken out.

**clocks**: `id* name* region* stage* at_m* reach_m* strength_pct* goods*`. A stopped clock in the world at `[x, z]` that a team can mend with `goods`. It then helps everything within its reach.

**finds**: `id* name* parts* drawings* stays_minutes*` description. Very rare things that come down in the world. Who holds the place gets `drawings` plans or recipes that are only ever found, and `parts` key parts. How often and how hard to open: the `find_*` numbers in balance.

**calls**: `id* name* wants* amount* drawings* parts* coins* gift_parts* stays_minutes*` pauses_raids description. The great fair, plague and siege. A team whose member reaches the site gets one found plan and `gift_parts` key parts. A team that brings `amount` of `wants` there gets `drawings` plans, `parts` key parts and `coins`. How often: the `call_*` numbers in balance.

**rarities**: `id* name* order* color*` such as `#3a7bd5`. The colour tiers of weapons and loot, from common to rarest. Show the name as well as the colour, because not everyone sees colours the same.

**trades**: `id* name* description` and at least one gain and one drawback of `bag_pct walk_pct breath_pct knock_pct heal_pct tend_pct hand_pct ride_pct wall_pct gather_pct fare_pct game_pct`, each 50 to 300 percent of the same thing without (`bag_pct` 100 to 250). `knock_pct` below 100 is the gain. A player has at most two trades.

**fare**: meals and drinks. `id*` is the item, `drink`, `food` and `water` (what it gives back of 100 of each, at least one of them) and the same percentages as a trade. A player has one meal and one drink at a time, for the balance number `fare_minutes`.

**skills**: `id* number* name* description branch* stage* like*`. `like` is the item or machine whose picture stands for it, a different one for each. `branch` is `fighting farming building defending exploring tinkering`; `with`, a second one, makes it a crossing that needs and grows with both. `number` stands in saves and messages: never change or reuse one.
- What it hangs on: `needs` (one skill), `one_of` (groups of skills, one out of each group), `rank` (of its branches, 1 to 8; without it 1, or 2 for a crossing), `ring` (1 to 5, only where it lies further out than what it needs says), `not_with` (the one that it excludes, which has to say the same). What it needs lies in its own branches, further in and in no later stage.
- What it gives, at least one: `ability` (something new to do, one of `Ability` in `crates/content/src/types.rs`; its rules are code, its numbers balance), `by_hand` (recipes that such hands can make without a machine; nothing liquid), a gain of the percentages of a trade, or `tunes` (`{balance number: [percent at once, percent more with every grade]}`, for this player alone). Only one of two that exclude each other may also have a drawback.
- How it grows while it is worn, over three grades: `grows` (percentage points of a trade with every grade), `later` (a list of recipes for each grade) and the second number of `tunes`.

How practice is counted, what a rank and a grade take and how many skills somebody can wear are the balance numbers `skill_*`.

**treatments**: `id* seconds* life_pct* part_pct* most_pct* limbs all_parts stops sets_bone numbs_s`. `id*` is the item. After its seconds it gives back so much of a whole life and of the chosen part of the body, neither above `most_pct`. `limbs`: only for arms and legs; `all_parts`: for the whole body at once, not both. `stops`: 1 ends bleeding, 2 also heavy bleeding. `sets_bone`: puts a broken arm or leg in a splint. `numbs_s`: so many seconds no leg hurts.

**guilds**: `id* name* change_cost* works* description machines every_machine hand hand_speed_pct` and what every member gets. `id` is one of the ten in `crates/content/src/craft.rs`. `machines` are those of its craft; `every_machine` makes its craft fit any machine that works, without ever taking the place of another craft. `hand` lists what a member makes `hand_speed_pct` as fast by hand. `change_cost` is what changing to it takes out of the bag. `works` are the 15 master works, three for each rank in order: `id* name* like* price*` (`like`: the item whose picture stands for it) and what they give. What is given, by a guild and by a work alike, is only ever a gain for its craft: `touches` (`[{machines, each, speed_pct power_pct force_pct fuel_pct waste_pct room_pct noise_pct pull_pct free_every extra_every}]`, percent of the same machine without it; without `machines` all of the craft; `each` counts it once for every `tier`, `part` inside or `point` refined, or only with no part inside: `bare`), `ability`, `by_hand` (recipes a member makes anywhere), the percentages of a trade, `carry_pct` (room of carts) and `belt_gap_pct` (below 100 packs belts closer, never below two ticks). They are written in `content/source/guild_works.txt`; `python3 content/works.py --amounts` sets fitting prices.

**refining**: `id* number* name* stage_1* to stage_5*` and the percentages of a touch. A line in which a machine can be refined, up to five steps; every step gives these percentages once more. `stage_1` to `stage_5` are the goods of the first step on a machine whose tier is of that stage; the second step takes twice as much, and so on. `number` stands in saves and messages: never change or reuse one.

**parts**: `id* slot* fits* speed_pct power_pct free_run_every max_setting_pct by_product_pct buffer_pct key_part_pull_pct bell output_pct fuel_time_pct supply`. A part for a slot of a machine; `id` is its item, `slot` is `tool`, `drive`, `mount`, `boost` or, for an engine, `works`, `fits` lists `{machine, from_tier}`. Percent of the machine without it; every `free_run_every` runs one takes nothing. A machine has three `boost` slots; each one that is filled raises the highest speed that can be set by the balance number `speed_pct_per_part`; a `boost` part has no effects of its own. `by_product_pct` is for all products but the first, `buffer_pct` (whole hundreds) for the room inside, `key_part_pull_pct` for the time a thief needs, and `bell` tells the owners when one begins. `output_pct` and `fuel_time_pct` are for `works` only. `supply` is `{"item", "per_min"}`: a solid the part uses up at 100% speed; a run that begins without it has neither the part's extra speed nor its free runs. Two parts that fit one machine at once never eat the same.

**balance**: `id* value* unit* min* max*`. Every other tunable number, such as raid times and limits. `min` and `max` bound what playtests may try.

The next five are about gear, [GEAR.md](../../docs/plan/GEAR.md). The words of sockets, numbers, moments, deeds and states are the lists in `crates/content/src/works.rs`. Three of them share what they give: `traits` (`{trait: strength 1 to 9}`), `stats` (`{number: percent}`), `whiles` (`[{"while", "stats"}]`, only while it is so), `acts` (`[{"when", "does", "amount", "seconds", "rest_s"}]`). Each of them, first parts apart, has to give and to take, and is worth no more than `works_budget`.

**traits**: `id* name* description*`, `against` (another trait, which names this one).

**patterns**: `id* name* goods* sockets*`, `place` (where it is worn), `plates` (0 to 8). A socket is `{"id", "takes", "skill"}`; `takes` is its own id when it is left out. New sockets only at the end.

**components**: `id* number* socket* stage*`, `name description cost` (all but first parts, whose socket is `base`), `fits` (patterns; all without it), `skill` (an ability). Numbers are never changed or used again, nor are those of reactions.

**reactions**: `id* number* name* description* needs*`, `without`, `eats` (traits that are used up), `scope` (`piece`, or `worn` to look at everything that is worn together).

**habits**: `id*` (one of `HABITS`) `name* description* levels*`: `[{"at": uses, ...what it gives}]`, rising.

**tool_parts**: `id* part* number* stage* name* description tools item amount pace_pct wear_pct luck_pct learn_pct level hears good_for trick base`. What a tool is put together from, [TOOLS.md](../../docs/plan/TOOLS.md). `part` is `head`, `metal`, `haft` or `binding`; `number` counts within it (for a head within its tool), stands in saves and messages, and is never changed or used again; 0 is what the factory uses, so every kind of tool has a head, a metal, a haft and a binding with the number 0. `tools` are those it fits, all without it; a head names one. The four percentages multiply over the four parts: how fast, how long it lasts, how often it finds something, how fast it takes on habits. A haft or a binding other than the plain one gives and takes.
- A head: `amount*` of its metal, `good_for` (goods that need no tool, and that this one gets faster), `trick` (`{"does": ...}` and its numbers): `makes into` (turns what it got into these goods by the recipe with that one input), `crown pct`, `notch pct`, `deeper levels pace_pct`, `twice upto`, `finds every what` (`{goods: what comes along}`), `swing to_pct pieces`, and of rods `needle reach_pct`, `fine ring_pct time_pct`.
- A metal: `item*`, `level*` (as `by_tool` counts) and for the tip of a rod `hears` (`level reach_pct calls`: the ores it hears from further off).
- A haft or binding: `item` and `amount`, both or none.
- `base` is the first part (a component of the socket `base`) that it is for the reactions of gear.

## Changing the format

The project structure thread owns it. An optional field keeps version 1. A change that breaks existing files makes it version 2 and comes with a script that converts them.
