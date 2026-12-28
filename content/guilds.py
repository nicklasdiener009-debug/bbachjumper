#!/usr/bin/env python3
"""What each guild saves a team in each stage, alone and with the first, second or third master work of every rank so far.
None may be the best choice all game long: a guild leads in both machine hours and raw goods in two stages at most, and
each saves something worth having somewhere. Needs scipy. Usage: guilds.py. Every guild stands for a team in which
everybody belongs to it. Three things are counted for the goods a stage asks for: machine hours, solid raw goods and engine
hours. Carters and wardens save none of them: they save room, rounds and walls, which this can't count."""
import json, pathlib, sys
from dataclasses import replace
H = pathlib.Path(__file__).resolve().parent; sys.path.insert(0, str(H.parent/"tools/content-checker"))
from content_checker.checks import reach
from content_checker.flow import Network
from content_checker.load import convert, read_folder
from content_checker.model import POWER
LEAST, MOST = 2, 50   # so many percent a guild saves of something in the stage that suits it best
NAMES = "machine hours", "raw goods", "engine hours"
c, _ = convert(read_folder(str(H/"data"), str(H.parent/"tools/content-format/check_content.py")), 2.0)
guilds = json.loads((H/"data/guilds/all.json").read_text())

def touches(g, rank, pick):
    """What the guild and the master works of the first ranks make of its machines, as crates/content/src/craft.rs counts it."""
    return [t for w in [g]+[g["works"][3*r+pick] for r in range(rank)] for t in w.get("touches", ())]

def with_guild(g, rank=0, pick=0):
    out = {}
    for name, p in c.processes.items():
        machine = p.machine and p.machine.split("/")[-1]
        if machine and (g.get("every_machine") or machine in g.get("machines", [])):
            speed = power = force = fuel = 100; free = extra = 0
            for t in touches(g, rank, pick):
                if machine not in t.get("machines", [machine]): continue
                # one part, one refined step for each stage, and a tier for each two of them
                times = {"tier": rank//2, "part": 1, "point": rank, "bare": 0}.get(t.get("each"), 1)
                more = lambda k: 100+(t.get(k, 100)-100)*times
                speed *= more("speed_pct")/100; power *= more("power_pct")/100; force *= more("force_pct")/100; fuel *= more("fuel_pct")/100
                if times and t.get("free_every"): free += times/t["free_every"]
                if times and t.get("extra_every"): extra += times/t["extra_every"]
            makes = POWER in p.outputs
            p = replace(p, seconds=p.seconds*100/speed, power_kw=p.power_kw*power/100, inputs={i: a*(100/fuel if makes else 1-free) for i, a in p.inputs.items()})
            if extra and len(p.outputs) > 1: p = replace(p, outputs={i: a*(1+extra) for i, a in p.outputs.items()})
            if makes: p = replace(p, outputs={i: a*force/100 for i, a in p.outputs.items()})
        out[name] = p
    return replace(c, processes=out)

def spent(world_of):
    """What each stage costs a team that has world_of(its number) by then."""
    out, unlocked = [], set(c.start_unlocks)
    for n, s in enumerate(c.stages):
        want, world = {}, world_of(n)
        for g in (g for g in c.goals if g.stage == s.id):
            unlocked |= g.unlocks
            for i, x in g.cost.items(): want[i] = want.get(i, 0)+x
        _, usable = reach(world, unlocked)
        runs = [(world.processes[p], x) for p, x in Network(world, usable).solve(want, strict=False).items()]
        out.append((sum(x*p.seconds for p, x in runs if p.machine and POWER not in p.outputs),
                    sum(x*n for p, x in runs if p.resource for i, n in p.outputs.items() if i != POWER and c.items[i].form == "solid"),
                    sum(x*p.seconds for p, x in runs if POWER in p.outputs)))
    return out

plain, bad = spent(lambda n: c), []
def saves(g, pick): return [[100*(1-b/a) if a else 0 for a, b in zip(*pair)] for pair in zip(plain, spent(lambda n: with_guild(g, 0 if pick is None else n+1, pick or 0)))]
makers = [g for g in guilds if g.get("machines")]
table = {(g["id"], pick): saves(g, pick) for g in makers for pick in (None, 0, 1, 2)}
print("saves in percent, "+" / ".join(NAMES)+", in "+", ".join(s.id for s in c.stages))
for (g, pick), rows in table.items(): print(f"  {g if pick is None else '   with the master works '+'abc'[pick]:28}"+"   ".join("/".join(f"{x:4.1f}" for x in row) for row in rows))
for pick in (None, 0, 1, 2):
    lead_both, names = {}, [g["id"] for g in makers]
    for n, s in enumerate(c.stages):
        top = [max(names, key=lambda g: table[g, pick][n][k]) for k in range(2)]   # engine hours belong to the millwrights anyway
        if top[0] == top[1]: lead_both[top[0]] = lead_both.get(top[0], 0)+1
    for g, n in lead_both.items():
        if n > 2: bad.append(f"{g} save the most machine hours and the most raw goods in {n} stages")
for g in makers:
    best = max(x for pick in (None, 0, 1, 2) for row in table[g["id"], pick] for x in row)
    if best < LEAST: bad.append(f"{g['id']} never save a team {LEAST}% of anything")
    if best > MOST: bad.append(f"{g['id']} save a team {best:.0f}% of something, more than {MOST}%")
print(len(bad), "problems"); [print(" -", b) for b in bad]; sys.exit(bool(bad))
