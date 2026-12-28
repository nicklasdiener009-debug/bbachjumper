# From the first ore to the Great Clock

Both a solo player and a pair finished all five stages on the generated home map with seed 7. The main route paid for all 77 milestones, built all 54 machine types and ran all 367 standard recipes. Neither team needed a found plan, a trade, a raid or an expedition to finish.

## What was blocked

The connected-client tests then stopped at the first workshop and a mine feeding a hearth, which left a gap in our evidence. Two connected players now finish the whole first stage: they share every payment, run their own workshops and build the Expedition Gate after about 13 hours of game time. **No mandatory gameplay dead end turned up on this route.** The fixes were to the playthrough itself. No balance, save, protocol or release behaviour changed.

- The first tools need hand-made goods. The player gathers solids, crafts prerequisites in dependency order and builds machines as the materials become available. Every hand-in uses goods already obtained on that run.
- A straight walk can end against a cliff. The walker now previews short detours with player collision rules and sends movement commands. A deposit can have room for a mine but no level space beside it for the mill. The test checks both footprints and tries another deposit if necessary. After the ending, a separate tour extracts all 29 raw materials with working machines.
- A generator can open well before a recipe needs its capacity. The oil engine now drives a bench in stage 3. Both water wheels run a bench where the map actually turns a wheel. The portal gets a great engine and an oil engine to meet its listed power rating.
- Some runs outlast a tank of water or a stack of fuel. The player replaces empty supply tanks, refuels engines and takes out clinker. A recipe counts only after the factory records production and the fresh machine contains every output. The player takes solids and pipes liquids into empty cisterns.

Run again on 2026-12-26, after the content grew, both teams still finish and every unlock and recipe is reached. Two things had to be put right. The test expected an engine at every workshop, which a charcoal clamp has not. A player could be caught for good in the fold of a gully, which the walking rules now allow a way out of.

Run again on 2026-12-26 after benches, raising by hand and felled wood came in: alone and as a pair every stage and the ending are still reached. No dead end. The test now puts up the bench before making what needs one, raises each machine and fells birch and pine. Its nights are quiet and a fall wounds nobody, so it says nothing about how dangerous the way is. The nightly run now plays it, so that it can't go stale unnoticed again.

## Stage results

The table shows elapsed simulation ticks between deliveries at 20 ticks per second. Counts are cumulative. Both runs took the same number of ticks because bulk stock and payment commands take no simulated time. These times measure the shortened route. They cannot validate the planned hours of normal play.

| Stage | Ticks | Simulated hours | Recipes | Machines | Checkpoint |
|---|---:|---:|---:|---:|---|
| Settlement | 20,930 | 0.29 | 47 | 16 | Expedition Gate at Great Foundations, step 17 |
| Walls and Workshops | 48,730 | 0.68 | 129 | 31 | Water, coal and the first pipes |
| Windows and Books | 113,042 | 1.57 | 210 | 42 | Raid Gate at step 4 |
| Bells and Clocks | 140,638 | 1.95 | 291 | 51 | Great Alarm Bell at The Great Alarm, step 15 |
| The Clock of Heavens | 207,826 | 2.89 | 367 | 54 | All four clock modules delivered |

The server takes 30% of each stage quantity for one player and 55% for two, rounded up per item. Milestone prices stay the same. In the pair, Ada builds and Bob pays. Each delivery advances the Great Clock once. The last delivery emits `Finished`, marks the team finished and leaves the clock at five completed stages.

## Discoveries and limits

Players cannot keep every drawing offered at one guild clock. Each old machine also gives a team only one plan. The map has 60 searchable machines and 30 guild clocks, so those two sources alone cannot give one team all 129 discoveries on one save.

The test reloads the completed game for different choices. One route searches old machines. Fourteen routes visit a circuit of guild clocks, paying for repairs and choosing different drawings. Across these routes each team size reaches **207 unlocks** including First Camp and runs **482 recipes** including 115 alternatives. Only the coverage counts carry across routes. Gathering every optional reward on one continuous save remains unverified.

The campaign uses the server's `Game` action log with real content. Its only supply helpers exchange the contents of a normal-sized bag and fill a built, empty cistern. They can repeat only goods the team has already gathered or produced. This skips repeated manufacture, hauling and storage. The test dismantles machines between batches. It does not show that a permanent factory can sustain the delivery rate.

Gate checks cover unlock timing and construction. They do not play through a raid or a crossing. The World Portal is a powered build at the end of the route. No portal trip is needed to finish. The ending check covers the server event and team state. Display of the last story page is outside this test.

## A team of four, and hours by the rules

Run on 2026-12-28: a team of four reaches the ending too, on the same route (`campaign::four`), with no dead end. It delivers the full amounts.

These runs do walk, mine and craft by the rules (stages one and two, hours of game time, planned 10 and 13):

| Who | Stage 1 | Stage 2 |
|---|---:|---:|
| Two stand-in bots, one line for each thing delivered | 5.4 | 15.6 |
| Four stand-in bots, one line for each thing delivered | 6.9 | 17.3 |
| Four stand-in bots, as many lines as they like | 6.7 | 31 |
| Two players by the real rules (`tools/bots/pair.py`, stage 1 only) | 14.9 | |

The stand-in bots come from `python3 tools/bots/team.py content/data --bots 4 --stages 2 --habits yard,horse,kit,lean`. Without `lean` they put up several copies of a line of 111 machines and spend most of stage two building them. The bots don't share one building job and fetch every load on foot, and `pair.py` has no riding and a player emptying machines by hand. So none of these is what people will take, and they give no sound reason to change an amount; the content check's estimate (within 15% of plan for four) stands until real play says more. Stage three and later were not measured by the rules.

## Reproduce

From the repository root with the world builder's Python dependencies installed, run

```sh
python3 world/build_map.py /tmp/world.ffmap
FF_MAP=/tmp/world.ffmap cargo test --release -p ff-server --test whole_game campaign:: -- --include-ignored --nocapture
```

Omit `campaign::` to include both connected-client openings. Without the pack the gate schedule test still runs by default. The routes in `crates/server/tests/whole_game/discoveries.rs` depend on the current map and drawing offers. If those change, check the last place and choice before changing a route.
