# ff-screens

What the screens show, worked out without an engine. A screen asks a question in JSON and gets JSON back; a wish changes something. In the game the client core passes both on (`ff_query`, `ff_send`); until then `ff-screens-standin` plays the core with `sample/game.json`.

Ids are the text ids of the content. Amounts of liquids are in litres. `per_min` is always for the whole group it stands in.

## Questions: `{"ask": ...}`

| ask | with | answer |
|---|---|---|
| `catalogue` | | `texts` by key (`item.plank.name`, `machine.kiln.description`, `unlock.joinery.lesson`), `items` (form, category, stack), `makes` {recipe: its first product}, `stages` in order |
| `build_menu` | | `groups` [{id: dig, make, force, move, store, special, walls; `entries`}]. Entry: `kind` for the build tool (machine, junction, line, structure, vehicle), `text` (the kind for names: machine, transport, structure), `id`, `cost` [{item, need, have}], `can_pay`, `locked_by` (an unlock, or ""; of later stages only belts, lifts, pipes and shafts are told), `facts` |
| `machine` | `entity` | see below |
| `bag` | | `slots`, `stacks` [{item, amount, stack}], `by_hand` [{recipe, inputs [{item, need, have}], outputs [{item, amount}], seconds, times, bench}] |
| `chest` | `entity` | `machine`, `slots`, `tank_l`, `stacks` |
| `stage` | | `stage`, `order`, `stages` (how many), `delivery` [{item, need, done, carried, stock, per_min}] of the stage of now, `chapters` [{id, state: done/open/locked, delivery [{item, need, done}], teach (the steps that teach its goods), plans, plans_of}], `steps` of all stages [{id, stage, state: done/open/locked, needs, like (what stands for it in a picture), optional (no great delivery takes it), can_pay, can_bring, cost [{item, need, brought, have, stock}], gives {machine, transport, structure, recipe}}], `aim` ("", an unlock or `delivery:<stage>`), `finished`, `great_clock`, `great_share`, `guild`, `guilds_open` |
| `goal` | | null, or what the team has set itself: `unlock` ("" for a great delivery), `stage`, the `next` step of the way there ("" for the great delivery of the stage `now`), its `goods` [{item, need, have}] and how many steps are `left` |
| `lesson` | | the newest unlock with tasks: `unlock` ("" when the lessons are over), `order`, `of`, `tasks` [{done, parts [{icon, have, need}]}], `done`, `next` {unlock, cost, can_pay} or null |
| `factory` | | the own machines in sight: `machines`, `working`, `troubles` [{machine, state, about, count, nearest {m, eighth: 0 north, 2 east} or null}], `groups` [{machine, work, count, working, item, made}], `force_used_kw`, `force_given_kw`, `items` [{item, made, used, could_make, could_use, short, more {machine, count} or null}]. With `for: "record"` only `force_used_kw`, `force_given_kw` and `each`: what the menus keep count of every few seconds. The game also takes `part` of `parts`: only those machines, and it says `part` back. While the page lies open it asks with `step` 0, 1, 2 …, one a picture: `{"more": true}` until the last gives the whole answer |
| `notebook` | | `stage`, `pages` [{unlock, stage}] the team has found, in order |
| `body` | | `parts` [{id: head, chest, stomach, left_arm, right_arm, left_leg, right_leg; health, most, wounds, armour, treatments [{item, have, seconds, cures, leaves, heals}]}] |
| `team` | | `mark`, `members` [{name, me, seen, look, worn, guild, side_guild, trades, to [metres east, metres north]}], one's own first |
| `guild` | | `mine`, `side`, `open`, `order` (of the stage), `free`, `side_free`, `side_open`, `side_from`, `side_rank`, `guilds` [{id, description, machines, every_machine, hand, hand_speed_pct, gives, rank, ranks [{why: "" or stage, rank, side; works [{id, name, like (an item), made, used, gives, cost, can}]}], mates, cost, can_pay}], one's own first. `gives` [{of, n, and for machines each and machines}, {can: ability} or {makes: [recipe]}] |
| `tools` | `tool` (axe, pick, spade, sickle, rod), `make` ([head, metal, haft, binding] by their numbers) and `piece` (the tag of an own one to change, 0: a new one), all of them optional | `tools` [{id, item, `at_hand`: the one in use or null, `plain`: the ids of the first parts}], `item`, `make`, `base` (the parts in one number, for the wishes), `parts` their ids, `own` [{tag, make, parts, left, full, on, fitted, mend: its cost}], `slots` [{id, parts [{id, number, item, need, have, stage: "" or when it comes}]}], `gets` [{item, n: how fast in % of bare hands, or metres for a rod, or null; `was` with the one beside it; `with` or `into`: what comes with it or of it}], `numbers` [{id, n, was, less: less is better}], `trick`, `cost`, `why` it can't be made ("", same, stage, short, full), `stage`, `forge` (it takes the anvil), `most` |
| `products` | `reach` | `products` [{item, stage, goal}], what the stage asks for first |
| `plan` | `reach`, `wish` | see below |
| `lines` | | `lines` [{id, name, product}] |
| `line` | `id`, `per_min` (0 = twice what it makes) | `makes`, `wanted`, `steps` [{process, have, worth, need, add, keeps_up_with, idle, why}], `narrow` [{kind: machines/belt/power, about, keeps_up_with}] tightest first, `raw`, `power_need_kw`, `power_have_kw` |
| `raid` | | the raid hour of now or the next: `phase` (open, signed, nobody, running or ""), `starts_s`, `closes_s`, `ends_s`, `members` [{name, me, online, active, agrees, abroad}], `agree_need`, `refused` (stage, hours, absent, suffered, busy or ""), `bonus_pct`, `bonus_days`, `report` (is there one) |
| `raid_report` | | the last raid hour: `raided_by` and `raided` (names of teams, or ""), `lost`, `won`, `dropped` [{item, amount, how: part/sack/mine, machine, tier}], `walls_broken` (ours) and `walls_there` (theirs), `bonus_pct`, `bonus_days` |
| `raid_sight` | | the raid that goes on, answered by the game itself, null without one: `ends_s`, `foes` (names, "" from another world), `raided`, `stolen` (the own key part that is out, or ""), `lies_s` (until a key part on the ground goes back, or null), `wall` {id, pct} looked at or null, `attack` {`to` {dx, dz} or null, inside, fell, full, from_s, sack_pct, pull_s or null, carries} or null, `defence` {kind, id, helps, have}: the defence that a raider looks at, the item that helps against it and whether they have it, or null |
| `wall_store` | `entity` | `walls` [{structure, count, weakest_pct}], `eats` [{item, per_day, inside, carried}], `lasts_h` (null when nothing eats), `pct`, `parts` [{tier, count, points}], `joined`, `tools` [{text, id, on}], `tools_most` |
| `land` | | what never moves, for the map: `side`, `places` [{kind, x, z}] that everybody knows, `regions` [{id, x, z}]. Metres, x east, z north, 0 in the middle |
| `ground` | | what the own team knows of the ground: `ore` [{item, purity (0: not known), x, z, deep}], `said` [{item, x, z}] that nobody of it has found yet, `heard` [{item or "", x, z, near, far, quarter 0 to 4, deep, voice}] in metres, the oldest first, and `rod` {item or "", seeks or "", hears, listens: seconds or null}, null for whoever is no prospector |
| `map` | | what changes on it: `me` and `team` [{name, x, z, turn: part of a full turn from north}], `built` [[x, z]] squares of 8 m with buildings of the own team, `marks` [{id, kind: meet, danger or dig, x, z}], `found` [{kind, x, z}] places that the team has found |
| `start` | | before the game: `name` of the player, `worlds` [{id, name ("" for those of friends), mine, open (to other teams), host, days (since it was played, or null)}], the last played first |
| `invitation` | `text` | `ok`, and then `team` (it holds the code of one), `known` (we have been there) |
| `invite` | | `online`: there is a server; `line`: the invitation into the own team for friends, or "" when they may not come |
| `blueprints` | `chosen` (an id or 0) | answered by the game, not by `ff-screens`: `keeps`, `damaged`, `full`, `entries` [{id, name, pieces}], `chosen` and `hand` (the copy in the hand): {pieces, made_of [{kind, id, count}], cost [{item, need, have}], size [wide, deep, high] in metres, locked [unlock]} (`chosen` also id, name, text; `unreadable` instead of the rest) |
| `older` | `world` | the moments that a world of our own can go back to, the newest first: [{step, minutes of play since, days since}] |
| `link` | | how the line to the world is doing: `state` (connecting, playing, ended; "" before), `before` (we were in already), `wait_s` until the next try, `why` it ended (words of `link.why.*` in the menus) or `text` for a person, `name` of the world |

`reach` is `now` (what the team has unlocked) or `stage:<id>` (everything up to the end of that stage).
`have` is what the player carries, `stock` adds the team's chests.

**machine**: `machine`, `kind`, `tier` (works at), `built_tier`, `tier_name`, `key_part`, `key_part_have` (carried), `key_part_gone`, `next_tier` {name, speed_pct, power_pct, cost, can_pay} or null, `work` (recipe, resource or fuel), `on`, `state` (working, waiting, blocked, no_power, off, no_recipe), `about` (the item it waits for or is blocked by), `done_pct`, `seconds` for one run, `speed` (the setting), `speed_pct` (with tier and parts), `speeds` [{speed, power_kw, inputs, outputs}] for every place of the lever, `now` {inputs, outputs [{item, per_min}], power_kw, gives_kw}, `holds`, `choices` [{recipe, inputs, outputs}], `slots` [{slot: tool, drive, mount, works; open, from_tier, part, choices [{part, have, known, effects}]}]. A percentage of 100 means no change; `free_run_every: 10` means every tenth run takes no inputs. `craft` (a guild or ""), `craft_works` [{id, name, like}], `maker`, `may_drive` (this player may lend it a hand), `hands_rest` (seconds), `refine` {most, used, each, lines [{id, steps, why: "" or useless, most, full, goods; cost, can_pay, gives, then: `now` with one step more}]} or null.

**wish** in `plan`: `product`, `per_min`, `pins` {item: process}, `bring` [items that come from elsewhere], `setups` {process: {speed, tier, parts}}, `power` ("" leaves the making of force out, "any", or a process id), `fewer` (look for fewer buildings). Answer: `steps` [{process, exact, count, load_pct, rank}], `flows` [{item, per_min, from, to [{step, per_min}], carrier, lanes}], `raw`, `brought`, `left_over` [{item, per_min, blocks}], `missing` [{item, unlock}], `power_kw` on average, `peak_kw`, `cost`, `choices` {item: [processes]}, `engines`. A process is `<recipe, resource or fuel>@<machine>`, and its own amounts are for one machine.

## Wishes: `{"do": ...}`

`set_recipe` {entity, recipe}, `set_speed` {entity, speed}, `set_switch` {entity, on}, `place_part` {entity, slot, part; "" takes it out}, `upgrade` {entity}, `refine` {entity, line, less: takes a step out}, `lend_hand` {entity}, `seek` {item; "" for anything}, `listen`, `choose_guild` {guild}, `side_guild` {guild; "" lets it go}, `master_work` {work: makes it, or puts one that was made in use}, `place_key_part` {entity} after a theft, `take` and `put` {entity, item, amount}, `craft_by_hand` {recipe, times}, `buy_unlock` {unlock}, `deliver` {item}, `treat` {part, item}, `raid_agree` {yes}.
Before the game (`src/start.rs`): `rename_player` {name}, `start_world` {name, friends, open}, `let_friends_in` {world, friends; only our own}, `join_world` {invitation}, `play_world` {world, mend: go back to its last good moment if it is damaged; or back_to: a step of `older`}, `forget_world` {world; only one of friends}, `rename_world` {world, name; only our own}, `delete_world` {world, for_good; only our own: it can be brought back on 7 days of play, and only a deleted one goes for good}, `restore_world` {world}, `stop_joining`. An invitation is one line, `host:port#fingerprint/CODE`, or without the code to begin a team of one's own.
Of the blueprints: `blueprint_save` {name; the copy in hand}, `blueprint_take` {text, name}, `blueprint_hold` {id}, `blueprint_rename` {id, name}, `blueprint_delete` {id}.
Answer: `{"ok": true}` or `{"refused": "not_enough_items"}`, with the words of `Refusal` in `ff-api`.

**Tasks of lessons.** The conditions come from `content/extra/first_hour.json`. The core fills `Deeds`: what was made by hand, what was made since the lesson began, finished runs, which kinds of machine are joined, what lies in them. A done task goes into `ticked` and must be kept in the save, because goods that were asked for are spent later.

`sample/first-hour.json` is a game in its second lesson; start Godot with `FF_GAME=first-hour` to use it.
`sample/raid.json` is a game in stage 3 before a raid hour.

## Checks

`python3 crates/screens/tests/agrees_with_checker.py content target/debug/ff-screens-standin` compares the planner with the content checker for every product at the end of every stage.
