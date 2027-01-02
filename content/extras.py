#!/usr/bin/env python3
"""Makes extra/ (loot, small-team help, ready-made plans, English texts) from data/ and source/. Run after build.py.
Exit code 1 when a text is missing, or when an expedition pays outside its target."""
import json, math, pathlib, sys
H = pathlib.Path(__file__).resolve().parent; X = H/"extra"; bad = []
L = lambda k: {e["id"]: e for f in sorted((H/"data"/k).glob("*.json")) for e in json.loads(f.read_text())}
I,R,M,T,U,S,ST,RES,CLOCKS = (L(k) for k in "items recipes machines transports unlocks stages structures resources clocks".split())
def put(p, d): p = X/p; p.parent.mkdir(parents=True, exist_ok=True); p.write_text(json.dumps(d, ensure_ascii=False, indent=1)+"\n")
order = {s["id"]: s["order"] for s in S.values()}
# --- loot -------------------------------------------------------------------------------------------------
C = json.loads((H/"source/loot.json").read_text())
HOURS = {"settlement": 12.2, "walls": 15.1, "windows": 22.3, "voices": 29.4, "heavens": 35.9}  # content checker, 4 players
val = lambda ps: sum(p["amount"]*I[p["item"]].get("value", 0) for p in ps)
pace = {s: (val(S[s]["delivery"]) + sum(val(u.get("cost", [])) for u in U.values() if u["stage"] == s))/(HOURS[s]*240) for s in S}
hearts = {2: "workshop_heart", 3: "pumped_heart", 4: "striking_heart", 5: "star_heart"}
final = {p["item"] for s in S.values() for p in s["delivery"]}
special = {r["item"] for r in RES.values() if not r["basic"] and I[r["item"]]["form"] == "solid"}   # nobody carries a liquid in a bag
loot = []; thin = []
for s in S:
    n = order[s]
    for t, mins in C["crate_minutes"].items():
        worth = mins*pace[s]; opts = []
        for i, e in I.items():
            if e["form"] != "solid" or e.get("raw") or i in final or i in hearts.values() or e["category"] in ("by_product", "barrel", "masterwork", "machine_part", "treatment", "raid_tool", "food", "find") or order[e["stage"]] != n: continue
            a = worth/max(1, e["value"]); a = round(a) if a < 20 else round(a/5)*5
            if 3 <= a <= 3*e["stack"] and abs(a*e["value"]/worth-1) < .15: opts.append((abs(math.log(a/25)), i, a))
        gives = [{"item": i, "amount": a} for _, i, a in sorted(opts)[:6]]
        if not gives:
            i = max((e for e in I.values() if e.get("value") and not e.get("raw") and i not in final and order[e["stage"]] == n and e["value"]*300 >= 1 and e["category"] in ("part", "metal", "textile")), key=lambda e: e["value"])
            gives = [{"item": i["id"], "amount": max(1, min(3*i["stack"], round(worth/i["value"])))}]
        entry = {"id": f"crate_{s}_{t}", "stage": s, "tier": int(t), "worth": round(worth), "one_of": gives, "recipe_chance_pct": C["recipe_chance_pct"][t]}
        if n >= 2 and t != "1": entry["special_raw"] = {"chance_pct": C["special_raw_chance_pct"][t], "amount": 100*(int(t)+1), "items": sorted(x for x in special if order[I[x]["stage"]] <= max(3, n))}
        if t == "5" and n in hearts: entry["rare"] = {"item": hearts[n], "amount": 1, "chance_pct": 10}
        upto = lambda cat: sorted((i for i, e in I.items() if e["category"] == cat and order[e["stage"]] <= n), key=lambda i: (-order[I[i]["stage"]], i))
        if (tr := upto("treatment")): entry["treatment"] = {"items": tr[:4], "amount": 2, "chance_pct": C["treatment_chance_pct"][t]}
        if C["part_chance_pct"][t]: entry["machine_part"] = {"items": [i for i in upto("machine_part") if order[I[i]["stage"]] == n], "amount": 1, "chance_pct": C["part_chance_pct"][t]}
        plans_ = sorted(k for k, u in U.items() if k.startswith("plan_") and order[u["stage"]] == n)
        if plans_ and C["plan_chance_pct"][t]: entry["plan"] = {"unlocks": plans_, "chance_pct": C["plan_chance_pct"][t]}
        entry["paper_chance_pct"] = C["paper_chance_pct"][t]
        entry["weapon"] = {"chance_pct": C["weapon_chance_pct"][t], "colour_pct": dict(zip(C["weapon_colours"], C["weapon_colour_pct"][t]))}
        if len(gives) < 3: thin.append(entry["id"])
        loot.append(entry)
rates = []
for k, r in enumerate(C["routes"]):
    m = sum(C["crate_minutes"][str(c)] for c in r["crates"]); tot = r["minutes"]+C["preparation_min"]
    typ, sk = m*r["success_pct"]/tot, m*C["skilled_success_pct"][k]/tot; rates.append((r["name"], typ, sk))
    if not C["target_pct_of_factory_time"][0] <= typ <= C["target_pct_of_factory_time"][1]: bad.append(f"{r['name']} pays {typ:.0f}% of factory time")
    if sk > C["skilled_max_pct"]: bad.append(f"{r['name']} pays a skilled group {sk:.0f}%")
    if len(r["crates"]) > C["bag_crates"]: bad.append(f"{r['name']} does not fit the bag")
put("loot.json", {"note": C["note"], **{k: C[k] for k in ("bag_crates", "crates_per_place", "maps", "wagons", "commission", "weapon_kinds_pct")}, "rules": ["Only products whose recipe the team has unlocked.", "Never a product that a stage delivery asks for.", "A recipe or plan lies in the crate as an old drawing. At home it teaches the team one it does not have yet, up to its stage; when none is left it is a key part instead.", "Each kind is drawn on its own: first the chance in the crate, times the map, times the commission, at most 100%.", "A weapon is only given from fine up; worn and forged ones are no better than what everybody has. The wagons are not in the game yet.", "A paper is a survey map. At home it puts the nearest places that the team has not been to on its map; when it knows them all, it is an old drawing instead.", "Every player may name one kind before leaving: it is more likely in all chests that their team opens.", "Goods are always in the crate. What does not fit the bag stays behind.", "A crate belongs to the stage of the team whose player opens it, so a new team never carries home late goods."], "crates": loot})
# --- parts for machine slots -------------------------------------------------------------------------------
import parts as machine_parts
PARTS, SLOTS = machine_parts.load(I, M, order); slots = []
for (m, slot), tier in SLOTS.items():
    e = {"machine": m, "slot": slot, "from_tier": tier}
    slots.append(e)
# The parts the game can fit already: only those whose every effect it carries out.
BUILT = {"speed_pct", "power_pct", "free_run_every", "max_setting_pct", "by_product_pct", "buffer_pct", "key_part_pull_pct", "bell", "supply", "output_pct", "fuel_time_pct"}
put("../data/parts/all.json", [{"id": p["id"], "slot": p["slot"], "fits": [{"machine": m, "from_tier": SLOTS[m, p["slot"]]} for m in p["fits"]], **p["effects"], **({"supply": p["effects"]["supply"][0]} if "supply" in p["effects"] else {})}
    for p in PARTS.values() if set(p["effects"]) <= BUILT]
    # The speed part: each one raises the highest speed by the balance number speed_pct_per_part.
    + [{"id": "speed_spring", "slot": "boost", "fits": [{"machine": m, "from_tier": 0} for m in M if M[m]["kind"] in ("crafter", "extractor") and M[m]["power_w"]]}])
put("machine_parts.json", {"note": "Not confirmed. A stolen key part drops the machine one tier; a slot that came with that tier sleeps until the key part is back. Chosen parts can't be stolen.",
    "parts": [{k: v for k, v in p.items() if k != "price"} for p in PARTS.values()], "slots": slots})
# --- stopped guild clocks in the home world ---------------------------------------------------------------
G = json.loads((H/"source/guild_clocks.json").read_text()); share = G["local_goods_pct"]/100
for g in G["grades"]:
    g["goods"] = [{"item": w.split()[1], "amount": int(w.split()[0])} for w in g["goods"].split(", ")]
    stage = next(s for s in S if order[s] == g["stage"]); g["stage"] = stage; hours = val(g["goods"])*(1+share)/(pace[stage]*240)
    if not .1 <= hours <= .6: bad.append(f"mending a {g['name']} costs {hours:.2f} hours of a team's work in its stage, 0.1 to 0.6 is the aim")
clocks = []
for c in CLOCKS.values():
    grade = next(i for i, g in enumerate(G["grades"], 1) if g["stage"] == c["stage"]); goods = c["goods"]
    for p in goods:
        if order[I[p["item"]]["stage"]] > order[c["stage"]]: bad.append(f"{c['name']} needs {p['item']} from a later stage")
    if goods[-1]["amount"] > 20*I[goods[-1]["item"]]["stack"]: bad.append(f"{c['name']} needs {goods[-1]['amount']} {goods[-1]['item']}, more than 20 stacks")
    clocks.append({**{k: v for k, v in c.items() if k != "at_m"}, "grade": grade, "x_m": c["at_m"][0], "z_m": c["at_m"][1]})
put("guild_clocks.json", {**G, "clocks": clocks})
# --- the lessons: when a task counts as done. What stage 1 needs, for the first playable factory ------------
steps = sorted((u for u in U.values() if u["how"] in ("start", "milestone")), key=lambda u: (order[u["stage"]], u.get("order", 0))); F = {k for k, u in U.items() if "tasks" in u}
ask = {}; owned = {"recipes": set(), "machines": set(), "transports": set(), "structures": set()}; hour = []
if {u["id"] for u in steps} != F: bad.append("lessons: every unlock of the path has tasks, and no other one")
steps = [u for u in steps if u["id"] in F]
UPKEEP = {p["item"] for e in ST.values() for p in e.get("upkeep", [])}
RAW = {r["item"] for r in RES.values()} | {i for i, e in I.items() if e.get("falls_after") or e.get("raw") and e["category"] == "food"}; seen_raw = set()
for u in steps:
    for k in owned: owned[k] |= set(u["gives"].get(k, []))
    can = {p["item"] for r in owned["recipes"] for p in R[r]["outputs"]} | RAW
    first = order[u["stage"]] == 1
    for p in [] if not first else u.get("cost", []) + [p for k, T_ in (("machines", M), ("transports", T)) for m in u["gives"].get(k, []) for p in T_[m]["build_cost"]] + [p for r in u["gives"].get("recipes", []) for p in R[r]["inputs"]]:
        if p["item"] not in can: bad.append(f"first hour, {u['name']}: {p['item']} can't be made yet")
        if p["item"] in RAW: seen_raw.add(p["item"])
    tasks = []
    for n, cs in enumerate(u["tasks"], 1):
        for c in cs:
            m, i, r = c.get("machine"), c.get("item"), c.get("recipe")
            ok = {"hold": lambda: i in can, "make": lambda: i in can, "by_hand": lambda: any(R[r]["outputs"][0]["item"] == i and R[r].get("by_hand") for r in owned["recipes"]), "build": lambda: m in owned["machines"], "join": lambda: {c["from"], *c["to"]} <= owned["machines"],
                  "run": lambda: m in owned["machines"] and r in owned["recipes"] and m in R[r]["machines"], "drive": lambda: c["like"] in owned["machines"], "driven": lambda: {m, c["like"]} <= owned["machines"], "feed": lambda: m in owned["machines"] and i in {f["item"] for f in M[m].get("fuels", [])} | {p["item"] for r in owned["recipes"] if m in R[r]["machines"] for p in R[r]["inputs"]} | (UPKEEP if m == "wall_store" else set())}
            if not ok[c["kind"]](): bad.append(f"first hour, {u['name']} task {n}: {c} can't be done yet")
        tasks.append({"text": f"unlock.{u['id']}.task_{n}", "done_when": cs})
    if first: stage_1 = {k: set(v) for k, v in owned.items()}; stage_1_raw = set(seen_raw)
    hour.append({"unlock": u["id"], "lesson": f"unlock.{u['id']}.lesson", "cost": u.get("cost", []), "gives": u["gives"], "tasks": tasks})
owned, seen_raw = stage_1, stage_1_raw
used = sorted({p["item"] for r in owned["recipes"] for p in R[r]["inputs"]+R[r]["outputs"]} | seen_raw | {p["item"] for k, T_ in (("machines", M), ("transports", T), ("structures", ST)) for m in owned[k] for p in T_[m]["build_cost"]} | {f["item"] for m in owned["machines"] for f in M[m].get("fuels", []) if f["item"] != "fodder"})
put("first_hour.json", {"note": "Made from source/first_hour.txt and data/. The lessons of the path, in order. needs and near_the_camp are for stage 1. The numbers in done_when are starting values.",
    "steps": hour, "needs": {**{k: sorted(v) for k, v in owned.items()}, "items": used},
    "near_the_camp": sorted(r["id"] for r in RES.values() if r["item"] in seen_raw | {"barley"})})
print(f"first hour: {len(hour)} steps, {sum(len(h['tasks']) for h in hour)} tasks, {len(used)} items, {len(owned['recipes'])} recipes, {len(owned['machines'])} machines")
# --- what you see in every machine, for the animations ------------------------------------------------------
TOOLS = {"hearth": "melt", "shaping_bench": "saw cut hammer roll turn press spin", "kiln": "bake", "stock_pen": "dig", "seed_field": "dig", "garden_plot": "dig", "kitchen": "bake stir press", "mill": "hammer saw cut roll", "joiner_bench": "fit mix press cut hammer turn roll dip melt carve",
         "weaving_shed": "weave spin", "boiling_vat": "stir dip", "crucible": "melt", "ore_washer": "spin", "weathering_yard": "dip cut stir", "rendering_vat": "stir", "cooperage": "fill", "grand_workshop": "fit cut press", "still": "distil stir", "printing_house": "print",
         "blast_works": "melt press hammer", "carving_shop": "carve saw", "masters_hall": "fit", "pattern_loom": "weave spin", "fractionating_tower": "distil", "clockwork_assembler": "fit",
         "charcoal_clamp": "bake", "tunnel_oven": "bake", "waste_heat_forge": "hammer", "glasshouse": "dig"}
see = {}
for l in (H/"source/watch.txt").read_text().splitlines():
    if not l or l.startswith("#"): continue
    k, motion, line = l.split(" | ")
    if k in see: bad.append(f"watch.txt: {k} appears twice")
    if len(line) > 125: bad.append(f"watch.txt: {k} is too long ({len(line)})")
    see[k] = {"motion": motion, "line": line}
watch = {}
for k, r in R.items():
    e = see.get(k) or see.get(k.split("_")[0]+"_*")
    if not e: bad.append(f"watch.txt: nothing to see in recipe {k}"); continue
    for m in r["machines"]:
        if e["motion"] not in TOOLS.get(m, "").split(): bad.append(f"watch.txt: {M[m]['name']} can't {e['motion']} ({k})")
    watch[k] = {"machines": r["machines"], **e, "in": [p["item"] for p in r["inputs"]], "out": [p["item"] for p in r["outputs"]]}
working = {k for k, m in M.items() if m["kind"] in ("extractor", "generator", "power_storage")}
for k in see:
    if not k.endswith("_*") and k not in R and k.removeprefix("machine.") not in working: bad.append(f"watch.txt: {k} doesn't exist")
for k in sorted(working-{k.removeprefix("machine.") for k in see}): bad.append(f"watch.txt: nothing to see in machine {k}")
put("watch.json", {"note": "Made from source/watch.txt. What you see happen, in order: goods ride in on the belt, go through the machine and ride out. A machine needs one moving tool per motion, not one animation per recipe.",
    "motions": {k: v.split() for k, v in TOOLS.items()}, "recipes": watch, "machines": {k.removeprefix("machine."): v for k, v in see.items() if k.startswith("machine.")}})
# --- small teams ------------------------------------------------------------------------------------------
put("team_sizes.json", json.loads((H/"source/team_sizes.json").read_text()))
# --- ready-made plans: one product and the machines that make its direct inputs ---------------------------
main = {}
for r in R.values():
    if not r.get("alternate") and not r["id"].startswith(("fill_", "empty_")): main.setdefault(r["outputs"][0]["item"], r)
rate = lambda r, p: p["amount"]*60000/r["duration_ms"]
plans = []
for i, r in main.items():
    if I[i]["category"] in ("masterwork",) or I[i]["form"] != "solid": continue
    best = None
    makers = {p["item"]: main[p["item"]] for p in r["inputs"] if p["item"] in main and main[p["item"]]["outputs"][0]["item"] == p["item"]}
    for n in range(1, 9):
        run = {i: n}   # machines' worth of work per product, with what the makers take from each other
        for _ in range(6):
            run = {i: n, **{d: sum(run.get(k, 0)*rate(f, p) for k, f in [(i, r), *makers.items()] for p in f["inputs"] if p["item"] == d)/rate(makers[d], makers[d]["outputs"][0]) for d in makers}}
        ms = {r["id"]: n, **{makers[d]["id"]: math.ceil(run[d]-1e-9) for d in makers}}; use = [run[d]/math.ceil(run[d]-1e-9) for d in makers]
        tot = sum(ms.values()); full = min(use, default=1)
        if tot > 16: break
        score = (full < .9, -full if full < .9 else tot)
        if best is None or score < best[0]: best = (score, n, ms, full, run)
    if not best or len(best[2]) < 2: continue
    _, n, ms, full, run = best; needs = {}
    for d, f in [(i, r), *makers.items()]:
        for p in f["inputs"]:
            if p["item"] not in makers: needs[p["item"]] = needs.get(p["item"], 0)+run[d]*rate(f, p)
    plans.append({"id": "plan_"+i, "name": f"Plan: {I[i]['name']}", "stage": r["stage"], "makes": i, "per_min": round(n*rate(r, r["outputs"][0]), 2), "slowest_supply_busy_pct": round(full*100),
                  "machines": [{"recipe": k, "count": c} for k, c in ms.items()], "needs": [{"item": k, "per_min": round(v, 2)} for k, v in needs.items()]})
put("plans.json", plans)
# --- texts ------------------------------------------------------------------------------------------------
txt = {}
for kind, t in (("item", I), ("recipe", R), ("machine", M), ("transport", T), ("structure", ST), ("stage", S), ("unlock", U)):
    for k, e in t.items(): txt[f"{kind}.{k}.name"] = e["name"]
src = {}
for l in "".join((H/"source"/f).read_text() for f in ("texts_en.txt", "texts_en_3_5.txt")).splitlines():
    if l and not l.startswith("#"):
        k, v = l.split(" | ", 1)
        if k in src: bad.append(f"text {k} appears twice")
        src[k] = v
keys = {f"{kind}.{k}.description": e for kind, t in (("item", I), ("machine", M), ("transport", T), ("structure", ST)) for k, e in t.items()}
want = {k for k in keys if not k.startswith("item.barrel_of_")}
want |= {f"unlock.{k}.{w}" for k, u in U.items() if u["how"] != "found" for w in ("lesson", "task_1")}
for k in sorted(want-set(src)): bad.append(f"text missing: {k}")
for k, u in U.items():  # the screen shows one text for each thing that ticks off
    if "tasks" in u and sum(f"unlock.{k}.task_{n}" in src for n in range(1, 10)) != len(u["tasks"]): bad.append(f"lesson {k}: {len(u['tasks'])} task texts wanted")
for k, v in src.items():
    if k in keys: 
        if len(v) > 160: bad.append(f"text too long ({len(v)}): {k}")
    if k not in keys and k.split(".")[1] not in {"unlock": U, "stage": S}.get(k.split(".")[0], ()): bad.append(f"text for something that doesn't exist: {k}")
txt.update({f"item.{i}.price": p["price"] for i, p in PARTS.items()}); txt.update(src); put("texts/en.json", dict(sorted(txt.items())))
print(f"{len(loot)} crate types, {len(plans)} plans, {len(txt)} texts ({len(src)} written)")
print("  crates with fewer than 3 kinds of goods:", thin or "none"); print("  plans whose suppliers are all at least 90% busy:", sum(p["slowest_supply_busy_pct"] >= 90 for p in plans), "of", len(plans))
for n, a, b in rates: print(f"  {n}: {a:.0f}% of factory time, skilled {b:.0f}%")
for b in bad: print(" -", b)
sys.exit(bool(bad))
