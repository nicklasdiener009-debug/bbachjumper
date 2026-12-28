# Guilds, master works and refining

How the parts hang together. Why it is so stands in [decisions/depth.md](../decisions/depth.md), the format of the numbers in [FORMAT.md](../../tools/content-format/FORMAT.md).

| Word | Means | In the code |
| --- | --- | --- |
| guild | what a player is; ten of them | `Guild` in `crates/content/src/craft.rs` |
| calling | what one player is and has made: main guild, guild at the side, master works | `Calling` |
| master work | one of three in each of five ranks of a guild | `Work`, `content/source/guild_works.txt` |
| marks | which work of each rank is in use | `Marks`, two bits a rank |
| craft | a guild with marks, as it sits in a machine | `Craft` |
| touch | what something makes of a machine, in percent | `Touch` |
| line, step, point | refining: seven lines, up to five steps in each; every step uses one point | `Lines`, `content/source/refining.json` |

## From a player into a machine

1. `World::crafts` lists what a builder has to give; `mark_craft` puts the one that fits into whatever they place, upgrade or tune.
2. A new or other master work goes out as `SiteChange::Learnt` to every site where the maker has machines (`spread`). The factory changes them at that tick, so every client that mirrors the site does the same.
3. The factory works out one `Touch` for each machine from craft, tier, parts and refined steps, and keeps it (`crates/factory/src/site.rs`). Nothing is worked out for each run.

A craft that is already there stays when it is better: `Marks::over` keeps the higher ranks, and an `every_machine` guild never takes the place of another.

## What a member gets for themselves

`World::gifts` runs over the main guild, the guild at the side (up to `guild_side_rank`) and the works in use. Percentages multiply into `knack`, abilities count in `able`, and `handy` says which recipes they make anywhere. The client works out the same from the `Calling` in the team news.

## Adding something

- Another number for machines: a field of `Touch`, in the checker's `GIFT`, in `TOUCH` of `build.py`, a word `gain.<name>` in `crates/menus/text/guild.json`.
- Another number for players: a percentage of `Knack` as for trades and skills, and the same word.
- Another ability: an entry of `Ability`, its rule in `crates/world`, a word `gain.can.<name>`.
- Other works: change the lines of `guild_works.txt`; their place in the list is what saves hold, so never move them.
