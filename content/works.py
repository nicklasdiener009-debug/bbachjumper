#!/usr/bin/env python3
"""The master works of the guilds: can their goods be made in the stage of their rank, and do they cost about the same work?
Work is counted simply: a raw good is 1, a run of a machine what goes in plus a little for the run and its time. Deliveries
of milestones cost about 400, 2200, 4000, 10000 and 23000 of these in the five stages.
Usage: works.py checks; works.py --amounts also writes fitting amounts into source/guild_works.txt (then build again)."""
import json, pathlib, sys
H = pathlib.Path(__file__).resolve().parent; SOURCE = H/"source/guild_works.txt"
WORK = 120, 450, 1000, 2200, 4500   # what a master work of each rank costs
OFF = 1.5                           # so many times more or less it may be
MOST = 400                          # pieces of one kind
def read(kind): return [e for f in sorted((H/"data"/kind).glob("*.json")) for e in json.loads(f.read_text())]
items = {i["id"]: i for i in read("items")}
orders = {s["id"]: s["order"] for s in read("stages")}

def work_until(stage):
    """What each good costs that the milestones up to this stage let a team make."""
    known = {r for u in read("unlocks") if u["how"] in ("start", "milestone") and orders[u["stage"]] <= stage for r in u["gives"].get("recipes", ())}
    cost = {i: 1 if e["form"] == "solid" else 0.05 for i, e in items.items() if e.get("raw") and orders[e["stage"]] <= stage}
    more = True
    while more:
        more = False
        for r in recipes:
            if r["id"] not in known or any(x["item"] not in cost for x in r["inputs"]): continue
            all_in = sum(x["amount"]*cost[x["item"]] for x in r["inputs"])+0.4+r["duration_ms"]/6667
            for n, o in enumerate(r["outputs"]):
                one = all_in/o["amount"] if n == 0 else 0.5 if items[o["item"]]["form"] == "solid" else 0.03
                if one < cost.get(o["item"], 1e9)-1e-6: cost[o["item"]] = one; more = True
    return cost

def nice(n):
    for step in (1, 2, 5, 10, 20, 50):
        if n < step*12: return max(1, round(n/step)*step)
    return round(n/50)*50
recipes = read("recipes"); costs = [work_until(n+1) for n in range(5)]
bad, out, rank, seen = [], [], 0, set()
for line in SOURCE.read_text().splitlines():
    if line.startswith("["): rank = int(line.strip("[]").split()[1])
    if line.startswith(("#", "[")) or not line.strip(): out.append(line); continue
    cells = [x.strip() for x in line.split("|")]; cost = costs[rank-1]
    if cells[0] in seen: bad.append(f"{cells[0]} is there twice")
    seen.add(cells[0])
    goods = [x.split()[-1] for x in cells[3].split(",")]
    unknown = [g for g in goods if g not in cost]
    if unknown: bad.append(f"{cells[0]}: {', '.join(unknown)} can't be made in stage {rank}"); out.append(line); continue
    if "--amounts" in sys.argv:
        amounts, left = {}, WORK[rank-1]
        for n, g in enumerate(sorted(goods, key=lambda g: cost[g])):   # what is cheap leaves the rest to the others
            amounts[g] = nice(min(left/(len(goods)-n)/cost[g], MOST)); left -= amounts[g]*cost[g]
        cells[3] = ", ".join(f"{amounts[g]} {g}" for g in goods)
    out.append(" | ".join(cells))
    if any(" " not in x.strip() for x in cells[3].split(",")): bad.append(f"{cells[0]} has no amounts"); continue
    sum_ = sum(int(x.split()[0])*cost[x.split()[1]] for x in cells[3].split(","))
    if not WORK[rank-1]/OFF <= sum_ <= WORK[rank-1]*OFF: bad.append(f"{cells[0]} costs {sum_:.0f} and not about {WORK[rank-1]}")
if "--amounts" in sys.argv: SOURCE.write_text("\n".join(out)+"\n")
print(len(seen), "master works,", len(bad), "problems"); [print(" -", b) for b in bad]; sys.exit(bool(bad))
