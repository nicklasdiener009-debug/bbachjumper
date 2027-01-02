#!/usr/bin/env python3
"""Checks the content for design mistakes that the format checker does not look for. Plain Python.
Usage: verify.py [data folder]"""
import json, pathlib, sys, collections
D = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else pathlib.Path(__file__).resolve().parent / "data"
load = lambda k: {e["id"]: e for f in sorted((D/k).glob("*.json")) for e in json.loads(f.read_text())}
I,R,M,T,U,S,RES,ST = (load(k) for k in "items recipes machines transports unlocks stages resources structures".split())
bad = []
def need(ok, text):
    if not ok: bad.append(text)
# 1. Play the unlocks in order without any found recipe. Every cost must be payable and every build cost makeable.
have, recs, machs = set(), set(), set()
def spread():
    grew = True
    while grew:
        grew = False
        for m in machs:
            for r in M[m].get("extracts", []):
                if RES[r]["item"] not in have: have.add(RES[r]["item"]); grew = True
        for m in machs:
            for f in M[m].get("fuels", []):
                if f["item"] in have and all(n["item"] in have for n in M[m].get("needs", [])):
                    for l in f.get("leaves", []):
                        if l["item"] not in have: have.add(l["item"]); grew = True
        for m in machs:
            gift = M[m].get("gives_for_worth")
            if gift and gift not in have: have.add(gift); grew = True
        for r in recs:
            x = R[r]
            if (x.get("by_hand") or machs & set(x["machines"])) and all(p["item"] in have for p in x["inputs"]):
                for p in x["outputs"]:
                    if p["item"] not in have: have.add(p["item"]); grew = True
HANDPICK = {"iron_ore","copper_ore","limestone","clay","sand","oak_log","flax","barley"} | {i for i, e in I.items() if e.get("falls_after") or e.get("raw") and e["category"] == "food"} | {e["by_tool"]["without"] for e in I.values() if "by_tool" in e}  # gathered by hand near the camp
have |= HANDPICK
order = [u for u in U.values() if u["how"]=="start"] + sorted((u for u in U.values() if u["how"]=="milestone"), key=lambda u:(S[u["stage"]]["order"],u["order"]))
given = {}
for u in order:   # a step that gives what an earlier one gave shows the player a gift that is none
    for kind, names in u["gives"].items():
        for x in names: need(x not in given, f"unlock {u['id']} gives {x}, which {given.get(x)} already gave"); given[x] = u["id"]
last_stage = 1
def deliver(st):
    s = next(x for x in S.values() if x["order"]==st)
    for p in s["delivery"]: need(p["item"] in have, f"delivery of {s['id']}: {p['item']} cannot be made yet")
for u in order:
    st = S[u["stage"]]["order"]
    if st != last_stage: deliver(last_stage); last_stage = st
    for p in u.get("cost", []): need(p["item"] in have, f"unlock {u['id']}: cost {p['item']} cannot be made yet")
    recs |= set(u["gives"].get("recipes", [])); 
    todo = set(u["gives"].get("machines", [])); spread()
    while True:   # a machine counts once its own build cost can be made
        ok = {m for m in todo if all(p["item"] in have for p in M[m]["build_cost"])}
        if not ok: break
        machs |= ok; todo -= ok; spread()
    for m in todo: need(False, f"unlock {u['id']}: machine {m} needs {[p['item'] for p in M[m]['build_cost'] if p['item'] not in have]}")
    for t in u["gives"].get("transports", []):
        for p in T[t]["build_cost"]: need(p["item"] in have, f"unlock {u['id']}: transport {t} needs {p['item']}")
    for t in u["gives"].get("structures", []):
        for p in ST[t]["build_cost"]+ST[t].get("upkeep", []): need(p["item"] in have, f"unlock {u['id']}: structure {t} needs {p['item']}")
    for r in u["gives"].get("recipes", []):
        for p in R[r]["outputs"]: need(p["item"] in have, f"unlock {u['id']}: recipe {r} cannot run yet, inputs {[q['item'] for q in R[r]['inputs'] if q['item'] not in have]}, machines {R[r]['machines']}")
# What lies on the land to be picked up (content/source/caches.json) is there from the start.
lies = json.loads((pathlib.Path(__file__).resolve().parent / "source/caches.json").read_text())
have |= {item for kind, goods in lies["kinds"].items() if kind in lies["refill_minutes_of"] for item, _ in goods}
deliver(last_stage)
def makeable_at(i): return S[I[i]["stage"]]["order"]
for m in M.values():
    for t in m.get("tiers", []):
        for i in [t[k] for k in ("key_part",) if k in t] + [p["item"] for p in t["build_cost"]]: need(makeable_at(i) <= S[t["stage"]]["order"], f"tier {t['name']}: {i} comes in a later stage")
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent)); import parts as machine_parts
PARTS, SLOTS = machine_parts.load(I, M, {k: s["order"] for k, s in S.items()})
FOUND_PARTS = {i for i in PARTS if all(U[u]["how"] == "found" for u in U if i in U[u]["gives"].get("recipes", []))}  # optional parts that only expeditions bring
ONLY_FOUND = FOUND_PARTS | {i for i, e in I.items() if e["category"] == "find"}   # nobody makes a find
need(have >= set(I)-ONLY_FOUND, f"never makeable without finds: {sorted(set(I)-ONLY_FOUND-have)}")
for i in FOUND_PARTS: need(all(p["item"] in have for p in R[i]["inputs"]), f"found part {i} needs something that can't be made")
for i, e in PARTS.items():
    for p in e["effects"].get("supply", []): need(makeable_at(p["item"]) <= makeable_at(i), f"part {i}: supply {p['item']} comes in a later stage")
# 1b. Unlocks can be taken in any order their `needs` allow: with only those and all earlier stages, the cost can be paid.
def closure(u):
    out, todo = set(), list(u.get("needs", []))
    while todo:
        x = todo.pop()
        if x not in out: out.add(x); todo += U[x].get("needs", [])
    return out
for u in order:
    if u["how"] == "start": continue
    st = S[u["stage"]]["order"]; got = closure(u) | {x["id"] for x in order if S[x["stage"]]["order"] < st}
    have, recs, machs = set(HANDPICK), set(), set()
    for x in got: recs |= set(U[x]["gives"].get("recipes", []))
    todo = set().union(*(U[x]["gives"].get("machines", []) for x in got), []); spread()
    while (ok := {m for m in todo if all(p["item"] in have for p in M[m]["build_cost"])}): machs |= ok; todo -= ok; spread()
    for p in u["cost"]: need(p["item"] in have, f"unlock {u['id']} taken early: cost {p['item']} cannot be made")
# 1c. Nothing needed early asks for water, wind, a crop or an animal (what lies in those is only an advantage).
have = HANDPICK - {"flax", "barley"}
early = [u for u in order if S[u["stage"]]["order"] == 1]
recs = set().union(*(u["gives"].get("recipes", []) for u in early))
todo = {m for u in early for m in u["gives"].get("machines", []) if M[m].get("source", "fuel") == "fuel"
        and not any(I[RES[r]["item"]]["category"] in ("crop", "liquid") for r in M[m].get("extracts", []))}
machs = set(); spread()
while (ok := {m for m in todo if all(p["item"] in have for p in M[m]["build_cost"])}): machs |= ok; todo -= ok; spread()
need(any(M[m].get("source") == "fuel" and any(f["item"] in have for f in M[m]["fuels"]) for m in machs), "no early drive runs without water, wind, a crop or an animal")
for m in sorted(todo - {"stud_fold"}): need(False, f"{m} needs a crop, an animal or water: {[p['item'] for p in M[m]['build_cost'] if p['item'] not in have]}")
for u in early:
    if u["id"] == "into_the_saddle": continue   # horses: an animal is the point of it
    for p in u.get("cost", []): need(p["item"] in have, f"unlock {u['id']}: cost {p['item']} needs a crop, an animal or water")
for p in next(s for s in S.values() if s["order"] == 1)["delivery"]: need(p["item"] in have, f"delivery {p['item']} needs a crop, an animal or water")
# 2. Every item is wanted somewhere, and by-products can be used by a normal recipe or as fuel.
use = collections.defaultdict(set)
for r in R.values():
    if r["id"].startswith(("fill_","empty_")): continue
    for p in r["inputs"]: use[p["item"]].add("alternate" if r.get("alternate") else "recipe")
for m in M.values():
    for p in m["build_cost"]: use[p["item"]].add("build")
    for f in m.get("fuels", []): use[f["item"]].add("fuel")
for t in list(T.values())+list(ST.values()):
    for p in t["build_cost"]: use[p["item"]].add("build")
for i in [*PARTS, "speed_spring"]: use[i].add("machine slot")   # the speed part is written by extras.py
for i, e in I.items():
    if e["category"] in ("treatment", "raid_tool", "food", "reagent", "ammunition", "gear", "tool", "find"): use[i].add("players")
for s in S.values():
    for p in s["delivery"]: use[p["item"]].add("delivery")
for i in I:
    if not i.startswith("barrel"): need(use[i], f"{i} is not used anywhere")
by_first = {}
for r in R.values():
    for p in r["outputs"]:
        if p.get("by_product"): by_first[p["item"]] = min(by_first.get(p["item"], 9), S[r["stage"]]["order"])
for i, st in by_first.items():
    if i == "barrel": continue  # empty barrels go back to be filled
    users = [S[r["stage"]]["order"] for r in R.values() if not r.get("alternate") and not r["id"].startswith(("fill_","empty_")) and any(p["item"]==i for p in r["inputs"])]
    users += [S[m["stage"]]["order"] for m in M.values() if any(f["item"]==i for f in m.get("fuels", []))]
    need(users and min(users) <= st, f"by-product {i} appears in stage {st} but its first use is in stage {min(users) if users else None}")
# 3. Flow rates that a belt or pipe can carry.
for r in R.values():
    for p in r["inputs"]+r["outputs"]:
        rate = p["amount"]*60000/r["duration_ms"]
        lim = 3000 if I[p["item"]]["form"]=="liquid" else 240
        need(rate <= lim, f"{r['id']}: {p['item']} at {rate:.0f} a minute is too fast")
# 4. Openings sit on the 50 cm building grid and leave room for belts.
for m in M.values():
    for p in m["ports"]: need(not any(c % 50 for c in p["pos_cm"]), f"{m['id']}: opening {p['id']} is off the 50 cm grid")
    for a in m["ports"]:
        for b in m["ports"]:
            if a["id"] < b["id"] and a["facing"] == b["facing"] and a["kind"] == b["kind"] == "belt": need(abs(a["pos_cm"][0]-b["pos_cm"][0]) >= 200, f"{m['id']}: {a['id']} and {b['id']} are closer than 2 m")
print(f"{len(I)} items, {len(R)} recipes, {len(M)} machines, {len(order)} unlock steps, {len(bad)} problem(s)")
for b in bad: print(" -", b)
sys.exit(bool(bad))
