#!/usr/bin/env python3
"""Proves that the game can be played from empty hands: python3 playable_start.py [data folder]

Goes through the unlocks in their order with nothing but bare hands, the tools made from what bare hands gather, and what
has been built. Unlike verify.py it knows that a machine with a drive needs an engine, fuel for it and a shaft, that a
thing may need a tool to be gathered, and that some hand work needs its station. Stops at the first missing step.
Also prints what the first working line costs in gathered goods. Places on the map are millcap_walk.py's business."""
import json, math, pathlib, sys

D = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else pathlib.Path(__file__).resolve().parent / "data"
load = lambda k: {e["id"]: e for f in sorted((D / k).glob("*.json")) for e in json.loads(f.read_text())}
I, R, M, T, U, S, RES = (load(k) for k in "items recipes machines transports unlocks stages resources".split())

# What bare hands get: things that lie around, and what a thing gives without its tool.
BARE = {"flax", "barley", "clay", "sand"} | {i for i, e in I.items() if e.get("raw") and e["category"] == "food"}
BARE |= {e["by_tool"]["without"] for e in I.values() if "by_tool" in e}


def grow(recs, machs, trans):
    """Everything that can be had and built with these unlocked, starting from nothing."""
    have, built, driven = set(BARE), set(), False
    tools = lambda: [I[i]["tool"] for i in have if "tool" in I[i]]
    paid = lambda cost: all(p["item"] in have for p in cost)
    shaft = lambda: any(T[t]["kind"] == "shaft" and paid(T[t]["build_cost"]) for t in trans)
    runs = lambda m: m in built and (not M[m].get("power_w") or driven)
    before = None
    while before != (len(have), len(built), driven):
        before = (len(have), len(built), driven)
        for i, e in I.items():
            need = e.get("by_tool")
            if need and any(t["kind"] == need["kind"] and t["level"] >= need["level"] for t in tools()):
                have.add(i)
        built |= {m for m in machs if paid(M[m]["build_cost"])}
        for m in built:
            x = M[m]
            if x["kind"] == "generator" and shaft():
                fuels = x.get("fuels", [])
                driven |= not fuels or any(f["item"] in have for f in fuels)
            if runs(m):
                have |= {RES[r]["item"] for r in x.get("extracts", [])}
        for r in recs:
            x = R[r]
            hand = x.get("by_hand") and (not x.get("hand_at") or x["hand_at"] in built)
            if (hand or any(runs(m) for m in x["machines"])) and paid(x["inputs"]):
                have |= {p["item"] for p in x["outputs"]}
    return have, built, driven


def why(item, recs, have, built):
    """One line about the first thing that is missing for this item."""
    ways = [R[r] for r in recs if any(p["item"] == item for p in R[r]["outputs"])]
    if not ways:
        return f"{item}: nothing unlocked makes or gathers it"
    x = ways[0]
    missing = [p["item"] for p in x["inputs"] if p["item"] not in have]
    if missing:
        return f"{item}: recipe {x['id']} lacks {missing}"
    return f"{item}: recipe {x['id']} has no station that runs (needs one of {x['machines']}, drive included)"


order = [u for u in U.values() if u["how"] == "start"]
order += sorted((u for u in U.values() if u["how"] == "milestone"), key=lambda u: (S[u["stage"]]["order"], u["order"]))
recs, machs, trans, bad, early = [], [], [], [], {}
for u in order:
    have, built, driven = grow(recs, machs, trans)
    lack = [p["item"] for p in u.get("cost", []) if p["item"] not in have]
    if lack:
        bad.append(f"unlock {u['id']}: its cost can't be had before it. {why(lack[0], recs, have, built)}")
        break
    recs += u["gives"].get("recipes", [])
    machs += u["gives"].get("machines", [])
    trans += u["gives"].get("transports", [])
    have, built, driven = grow(recs, machs, trans)
    for m in u["gives"].get("machines", []):
        if m not in built:
            lack = next(p["item"] for p in M[m]["build_cost"] if p["item"] not in have)
            bad.append(f"unlock {u['id']}: machine {m} can't be built. {why(lack, recs, have, built)}")
    for r in u["gives"].get("recipes", []):
        for p in R[r]["outputs"]:
            if p["item"] not in have:
                early.setdefault(p["item"], u["id"])
    for t in u["gives"].get("transports", []):
        for p in T[t]["build_cost"]:
            if p["item"] not in have:
                bad.append(f"unlock {u['id']}: transport {t}. {why(p['item'], recs, have, built)}")
    # A dead factory starts again by hand: tools and an engine's fuel need no drive.
    plain, _, _ = grow(recs, [m for m in machs if not M[m].get("power_w") and M[m]["kind"] != "generator"], trans)
    for m in built:
        if M[m]["kind"] == "generator" and M[m].get("fuels") and u["stage"] == order[0]["stage"]:
            if not any(f["item"] in plain for f in M[m]["fuels"]):
                bad.append(f"unlock {u['id']}: no fuel for {m} without a drive")
    for tool in ("stone_axe", "stone_pick"):
        if tool not in plain:
            bad.append(f"unlock {u['id']}: {why(tool, recs, plain, set())}")
    if bad:
        break


# A recipe may come before its station; it must work by the end.
have, built, driven = grow(recs, machs, trans)
for item, unlock in early.items():
    if item not in have and not bad:
        bad.append(f"unlock {unlock}: never: {why(item, recs, have, built)}")


def gathered(goods):
    """The goods to gather and the seconds of hand work for these, through the plain recipes made by hand."""
    raw, spare, seconds, todo = {}, {}, 0, list(goods)
    while todo:
        item, n = todo.pop()
        used = min(n, spare.get(item, 0))
        spare[item] = spare.get(item, 0) - used
        n -= used
        if not n:
            continue
        way = next((x for x in R.values() if x.get("by_hand") and not x.get("alternate")
                    and x["outputs"][0]["item"] == item), None)
        if way is None:
            raw[item] = raw.get(item, 0) + n
            continue
        makes = way["outputs"][0]["amount"]
        runs = math.ceil(n / makes)
        spare[item] = spare.get(item, 0) + runs * makes - n
        seconds += runs * way["duration_ms"] / 1000
        todo += [(p["item"], p["amount"] * runs) for p in way["inputs"]]
    return raw, seconds


# The shortest line: a bench, an engine, one shaft, one belt into a chest, the two stone tools and fuel to try it.
line = [("bench", M["shaping_bench"]), ("engine", M["wood_engine"]), ("shaft", T["shaft_1"]), ("belt", T["belt_1"]),
        ("chest", M["chest"])]
# The stations that hand work for these needs count too.
stations = {r["hand_at"] for r in R.values() if r.get("hand_at") and any(p["item"] in {c["item"] for _, x in line
            for c in x["build_cost"]} for p in r["outputs"])}
cost = [(p["item"], p["amount"]) for x in [x for _, x in line] + [M[m] for m in sorted(stations)] for p in x["build_cost"]]
cost += [(i, 1) for i in ("stone_axe", "stone_pick")] + [("oak_log", 10)]
raw, seconds = gathered(cost)
slots = sum(math.ceil(n / I[i]["stack"]) for i, n in raw.items())
if early:
    print("shown before they can be made: " + ", ".join(f"{i} ({u})" for i, u in early.items()))
print(f"first line: gather {', '.join(f'{n} {i}' for i, n in sorted(raw.items()))}; {seconds:.0f} s of hand work; "
      f"{slots} bag places")
for b in bad:
    print(b)
print(f"{len(order)} unlock steps from empty hands, {len(bad)} problem(s)")
sys.exit(1 if bad else 0)
