# Gear: parts, reactions, springs, brews and cloth

What a piece of gear is made from, how it was worked, what sits in its heart and what it has been through decide what it
does. This document is the design and the split of the work. The shared ground is in place: types, data, saves,
commands, events and messages. Packages A to D at the end fill it in, side by side.

## 1. The model

1. A **piece** has first parts as before (head, grip, shell ...) and **sockets**. What fits a socket is a **component**.
2. A component gives **traits**, words with a strength (`hard 2, brittle 1`), and at most a few small numbers.
3. Opposite traits wear each other off (`hot` and `cold`, `brittle` and `supple`, `true` and `wild` ...).
4. **Reactions** look only at traits, never at components. One happens when its traits are strong enough, and gives
   numbers, a deed ("on a parry: stagger") or new traits, or uses traits up. So one can lead to the next. Each happens
   once, in the order of its number. Some look at everything that is worn: those are the sets.
5. What comes out is one sum: numbers in percent, and deeds that happen at a moment and then rest.

A new component therefore meets every old one by itself: nobody writes pairs. With 60 components and 38 reactions a
blade alone has millions of builds, and a player still only has to learn some thirty words.

**An example.** Water Quench (`hard 2, brittle 1, cold 1`) and Glass Beads (`brittle`) on one blade make *Glass Edge*: much
more harm, far less wear. Oil Quench instead brings `supple`, which eats the `brittle`: the reaction is gone. Garnet studs
and Second Fire bring `hot`, and with `greasy` and `sparking` the same blade burns.

### Words

| | |
|---|---|
| Traits (29) | hard keen brittle/supple heavy/light hot/cold ringing/muffled greasy/sticky bright/dark wild/true springy sparking salted layered hollow magnetic porous thirsty pure scarred smoky rough noble |
| Sockets | origin (where the ore is from), process (how it was worked; a second one by a skill), shape, heart (a mechanism inside), inlay, cloth, dye, flaw |
| Moments of a deed (16) | `WHENS`: hit struck parry block kill dodge shoot wound run_down plate_lost land gather climb throw burst draw |
| Deeds (19) | `DOES`: breath drain push stagger burn chill haste wind unwind guard edge mark hush light shed mend fray tire rally |
| Only while ... (14) | `WHILES`: night rain winter wound unwound low_life alone beside_mate own_land away still running bare smoke |
| Numbers (35) | `STATS`: of a fight, of the piece (wear, spring, armour), of work (gather, climb, haul, drill), of a flask (radius, lasting, throw, fuse, power), of being noticed (loud, seen, senses) |

They are lists in `crates/content/src/works.rs`. New ones only at the end: messages count them. The checker reads the same
file, so there is one list.

### Nothing is simply best

- `works_point_<stat>` and `works_point_act_<deed>` say which way is good and what a percent is worth. Loader and checker
  refuse a component, reaction or habit that doesn't both give and take, or that is worth more than `works_budget` (8)
  either way. Flaws are worth 0 to -20.
- No number is changed by more than `works_most_pct` (30).
- All that is worn together is worth at most `works_most_worth` (24), the numbers of a single piece at most `works_most_piece` (12).
  Beyond it everything good shrinks by the same share; what is bad stays. So piling up doesn't pay, and choosing does.
- In a fight the old limits hold on top: `fight_harm_most_pct`, and no blow takes more than 45% of a life.
- `cargo test -p ff-content many_builds` draws random builds and checks that they differ and none beats all others.

### Data

`content/source/gear/<area>.json`, one file for each package, each with any of `traits patterns components reactions
habits balance`. `content/source/build.py` spells out the short forms and writes `content/data/<kind>/<area>.json`.

```json
{"id": "needle_tip", "number": 50, "name": "Needle Tip", "socket": "shape", "stage": 1, "cost": "2 sand",
 "traits": "keen 2, light 1", "stats": "harm 4, wear -10", "fits": ["blade", "cleaver", "shield"], "description": "..."}
{"id": "storm_jar", "number": 10, "name": "Storm Jar", "scope": "piece", "needs": "salted 1, hollow 1, magnetic 1", "without": ["..."],
 "eats": "...", "acts": ["hit stagger 14 rest 10"], "whiles": ["night: harm 6, seen -8"], "stats": "weight 2, seen 5"}
```

A **pattern** says which goods have which sockets, where they are worn and how many plates they have. Another package may add a
pattern, never a socket in the middle of one: pieces count sockets. First parts are components of the socket `base` with
the names `head_steel`, `shell_sky`; goods without first parts may have one component `base_<goods>`.

**Numbers are for ever** (saves hold them). Components and reactions each have these ranges: A 1–199, B 200–249, C 250–299,
D 300–349, E 350–399, first parts from 500.

### A piece

`Piece.works` (`Works`): `tag` (which of its owner's pieces it is), `parts` (a component number for each socket), `lost` (plates,
one bit each), `charge` (turns of its spring), `past` (three strongest habits with their uses, how often it was mended, how
many owners lost it). `left` (blows, or throws of a flask) has nine bits, so at most 500. Bytes: only what there is, so an old piece has the same bytes as before, everywhere.

`Kit` of a player: which tag is on in each of nine places (weapon head body limbs hands feet back belt tool), the
`WHILES` that are so (looked at six times a second, saved), what lasts on them, what rests, the winding, the arm.

What gear comes to is `Fights::sum`, and its part for a fight is `Gear.tuned`. Neither is saved. Whatever changes a piece,
what is on, or `Kit::now` calls `World::retune`. The server tells `tuned` to its owner, whose client predicts with it.

## 2. The skill branch Tinkering

Practice: fitting a piece 3, a reaction that is new to the team 15, winding a spring 1, a flask that hits 1, a plate put back
2 (`skill_for_*`). Five ranks and ten skills in all, as in every branch: nobody has all eleven, and each path fights its
own way.

| Path | Skills, each needs the one before | What it opens |
|---|---|---|
| Root | Read the Grain (`read_traits`) | sees which trait a piece lacks for a reaction |
| Maker | Recasting (`recast`) → Double Work (`second_process`) → A Good Mistake (`keep_flaw`) | swaps a part and keeps the habits; two processes; chooses the flaw |
| Springs | Quick Ratchet (`quick_wind`) → Past the Stop (`overwind`), or → Two Heads (`twin_heads`) | parries wind; more than full, at a risk; two arm heads |
| Mixer | One More Spoon (`fourth_measure`) → Long Fuse (`long_fuse`), or → Sure Brew (`sure_brew`) | one more ingredient; laid flasks; clouds spare mates |
| Keeper | Give a Plate (`catch_plate`) | a lost plate takes the whole blow |

The skills and the abilities exist and can be learned. Until its package is in, an ability does nothing except
`second_process`, which already opens its socket. Shape, inlay, heart and process components may ask for a skill
of their own (`skill`), which is how a path gets parts that nobody else can fit.

## 3. The features

**Making (`CraftAct`).** `Make {item, base, parts, work}` takes the first parts, or one of the goods itself, plus the cost of every
component; `work` is the hammering as in `Forge` and decides wear. At most three pieces of a kind; one with parts is never
thrown out for another. `Swap` (skill Recasting) changes one socket: the old component is lost, habits stay. `Wear` puts a
piece on or off by its tag. Only at home and never in a fight. A flaw comes from the work: the worse the heat and the five beats, the
likelier (`ff-base` chance from world seed and tag), and which one follows from what went wrong: too hot gives Burnt Edge,
too cold Cold Shut, uneven beats Warp, and so on. Flaws give traits too, so a bad one can be just what a build needs.

**Plates (`KeepAct`).** Coats have 6, hoses 4, caps 2, shields 4. A blow for more than `plate_tears_pct` of a life on that part, or
every `plate_tears_every`-th, tears one off: it falls to the ground, is seen missing by all, and that piece lets more through.
`Plate` puts one back out of the bag, also on an expedition. Fewer plates are lighter: `bare` is a state that some builds want.

**Memory.** Every use of a piece counts for a habit; the three strongest stay, and a new one pushes the weakest out. Levels
give a little and take a little. Tools are pieces too: Felling Hatchet, Miner's Pick, Field Sickle at place `tool`. Wear is seen at
four steps. Mending costs what is worn off; each time leaves `scarred`, faster repair and a lower full wear. Whoever falls loses the
piece with all it learned; whoever takes it gets the half of its habits, since hands differ.

**Springs (`WindAct`).** Works with a spring have `charge` in turns. `Begin` winds a turn every `wind_turn_ms`; a blow, running or
another act breaks it off. Wound springs run down in `keep` seconds a turn. *Spring Gauntlet* (hands): `Loose` is a punch that breaks a guard, all turns
at once. *Sprint Greaves* (feet): run faster while wound, `Loose` leaps. *Repeating Crossbow* (weapon 10): each bolt costs a turn
and needs no draw; unwound it is a poor club. Unwound pieces weigh as much and give nothing.

**Tool arm (`ArmAct`).** On the back, one head: *Hook* pulls its owner to a place within reach that is no enemy's wall in peace, *Claw* carries one
parcel, chest with goods, sack or fallen mate and slows its owner, *Drill* breaks a door, wall or chest in a raid at
`arm_drill_*` a second, loud. Never in water, never two things at once. The arm uses turns of its own spring for each.

**Brews (`BrewAct`).** A *Blending Vat* mixes a page of the team's book: base (smoke, glue, oil, powder), up to two reagents, a fuse,
a flask, a dye. Same traits and reactions as gear, scope `piece`: `greasy + sparking` burns, `sticky + cold` freezes, `ringing + hollow` is a
decoy that draws guards. Filled flasks are one piece on the belt with `left` throws. Clouds have a radius, last some seconds and act
on everybody in them, mates too. No flask takes more than a quarter of a life alone.

**Cloth (`ClothAct`).** A team chooses a pattern of eight and two dyes. Whatever has the component `team_cloth` in its cloth
socket, and each thing with `Dress`, shows it. Dyes give small traits (`dark`, `bright`, `noble`), so the colours of a team are a
choice, too. Cloth is seen from far.

## 4. Numbers taken

| What | Number |
|---|---|
| Protocol | 177 |
| Command `Gear {act}` | 99 |
| Event `Gear {by, pos, sign}` | 118 |
| Messages `GearNews`, `GearSight` | 70, 71 |
| Save sections kits, cloths, brews | 64, 65, 66 |
| Kept save | 63, for the last package that is merged |
| Skills | 51–61 |

Nobody needs another one: acts, signs, news and sights are enums of their own, in a file for each area. A new
variant there goes at the end. As long as none of this has been in a release, layouts may change without a new version;
if the ground is merged and released before a package, a change to its section raises that section's version.

## 5. What is in place

| Where | What |
|---|---|
| `crates/content/src/works.rs`, `load/works.rs` | words, types, `Content::sum`, `Works`, checks for fairness |
| `content/source/gear/base.json` | 29 traits, 8 patterns, 60 components to choose, 8 flaws, 61 first parts, 38 reactions, 7 habits, `works_*` |
| `crates/api/src/gear/` | acts and signs, a file for each area |
| `crates/combat/src/tuned.rs` | what a fight takes from the sum |
| `crates/world/src/kit/` | state, tags, `retune`, `happens`, the look at what is so, `Make`, `Wear`, found reactions; stubs for the rest |
| `crates/world/src/state.rs` | sections 64 to 66 |
| `crates/protocol/src/gear.rs`, `crates/server/src/gear_news.rs` | every message, already told whenever the state behind it changes |
| `crates/client-core/src/gear.rs` | `View::kit`, all that was told, and `signs`; `Kit::shown` gives engines `plates`, `arm`, `arm_does`, `arm_at`, `arm_goods` of everybody (`FfMe`, `FfBody`) |
| `crates/server/src/rounds.rs` | pieces with parts in the lists of the ledger |

Moments that already call `happens`: hit, struck, parry, block, kill, land, draw, gather, dodge, shoot. `do_act` in `kit/acts.rs` does every deed; what lasts stands in `Kit::under`.

## 6. Packages

Rules for all: work on a branch from this one; own your files, and in shared files only **append** where your row says so; no
new numbers outside your ranges; originals only; `cargo test -p` for what you change, `sh content/check_all.sh` for data.
Goods and recipes go into your `gear/<area>.json` as far as the format allows; items, recipes and machines are added by the one
who owns `content/source/` files named below. Shared by all, append only: `content/data/` (generated: on a conflict build
anew, never merge by hand), `docs/plan/MAP.md` (one row), `crates/menus/text/news.json`, `crates/client-lib/src/news.rs` (one arm
for `Event::Gear` that calls a function in your own file).

### A. Parts and reactions
- **Owns** `gear/base.json`, `crates/world/src/kit/{acts,craft}.rs`, the workshop: `crates/menus/src/screens/` file of the forge and a new
  `parts.rs`, `crates/menus/text/gear.json`, `crates/client-lib/src/` file for the workshop, `crates/world/tests/gear.rs`.
- **Does** (1) `do_act`, one arm for each of `DOES`, with `Under` for what lasts and its effect on `tuned` through `retune`;
  (2) flaws from the work, `Swap`, `keep_flaw`, `read_traits`; (3) data: at least 100 components and 80 reactions, of them 20 for sets, in
  the shapes the words allow and no copy of an old one with other numbers; hearts for armour, inlays that ask for a skill of each path;
  (4) the workshop: sockets, traits as they add up, reactions that would happen (unknown ones as "something new"), what gets worse
  shown as clearly as what gets better; (5) calls for `dodge` and `shoot`.
- **Tests** each deed once with two players; random builds stay fair; a flaw follows from the work and is the same after loading; a
  cost is paid once.
- **Done** a player makes two blades of the same steel that fight differently and sees why before paying; clip of two players.

### B. Memory and plates
- **Owns** `gear/memory.json`, `kit/keep.rs`, new `crates/world/tests/keep.rs`, in `gear.rs` the functions `wear`, `mend`, `looted`; the look of
  worn gear in `unreal/` (plates, wear, shape; read `GearSight::Looks`), its model scripts.
- **Does** the skills page fits six branches (`skills.json` rows 51–61, `crates/menus/src/screens/skills.rs`), plates, habits and their uses at every hook, tools as pieces with patterns `hatchet pick sickle` at place `tool` and the numbers
  `gather`, mending by tag, scars, half the habits for whoever takes a piece, `catch_plate`, habits of climbing, hauling and drilling for C.
- **May append to** `crates/players` one hook for the speed of gathering; `lib.rs` where something was mined.
- **Tests** a plate falls, is seen by the other player, is put back, survives a save; a habit grows, is told and loses to a stronger one; an old
  sword starts at nothing; the piece of the fallen goes over once.
- **Done** two players see each other's coats lose plates; a hatchet that felled 300 trees is faster and worse at fighting.

### C. Springs and the tool arm
- **Owns** `gear/wind.json`, `kit/{wind,arm}.rs`, new `crates/world/tests/{wind,arm}.rs`, weapon 10 in `crates/combat` (new file `crossbow.rs`; append to
  `WEAPONS`, `fine_item`, `Rules::weapons`), keys for winding and the arm in `crates/client-core/src/gear_hands.rs`, their models and moves in `unreal/`.
- **Does** `has_spring`, winding by hand and running down, gauntlet, greaves, crossbow, arm with three heads, `quick_wind overwind twin_heads`,
  the moments `wound run_down climb`; the arm heads are the goods `arm_hook`, `arm_claw`, `arm_drill` (engines know them by these names), and
  `look_of` in `gear_news.rs` is told `arm_does`, `arm_at` and `arm_goods` (so far only a held hook says anything).
- **Careful** the hook moves a body: through `Players`, never into land, building or water; the drill goes through the same check as
  `Damage` in raids; what the claw holds is counted in `imbalance`; prediction in `client-core` for greaves, else running stutters.
- **Tests** strong while wound and weak after, for both players; a blow breaks off winding; nobody hooks through a wall or into a closed
  yard in peace; goods balance with the claw; save in the middle of each.
- **Done** one player climbs a wall by hook and carries a chest home; a duel with gauntlet and crossbow, each with its counter.

### D. Brews and cloth
- **Owns** `gear/{brews,cloth}.json`, `kit/{brews,cloth}.rs`, new `crates/world/tests/{brews,cloth}.rs`, `content/patterns.json`, screens `vat.rs` and `cloth.rs` in `crates/menus/src/screens/`
  with texts of their own, clouds and cloth in `unreal/`; machine Blending Vat, its reagents, recipes and unlock in `content/source/` (as a file of its own that
  `build.py` reads; one line there).
- **Does** book, vat (goods in, flasks out, like `tick_keepsakes`), pattern `flask` without a place in a fight, flight as arrows fly, clouds with
  `in_smoke`, laid flasks, decoys heard by guards, the moments `throw burst`, `fourth_measure long_fuse sure_brew`; team cloth, dressing, dyes.
- **Careful** changes to a vat's store go through `change` half a second off the tick of the copies, as keepsakes do; a flask hurts whom `takes_life`
  allows, and nobody's walls in peace.
- **Tests** a recipe written by one player is filled by the other; goods balance; a cloud acts on both teams and ends; a decoy turns a guard; cloth
  is told to all and saved.
- **Done** six different mixes made by the players themselves, each with an answer to it; a team's colours on coat, cart and chest.

### Order and merging
All start at once. A gives B to D nothing they wait for: `happens` and `sum` work now. Until A's `do_act` is in, deeds do nothing.
B's `gear.rs` changes and C's weapon 10 are the only ones that touch old fight code: they rebase on each other, B first. The last one merged keeps a
save (63) with a fitted coat that lacks a plate, a wound gauntlet, a vat with a recipe and a cloud, and a test
that two players come back into it. It names sections 64 to 66 in `crates/server/tests/old_saves/keep.rs`; until then no test holds their bytes still.

The pack hound, once a part of this design, is built elsewhere and has no place here.
