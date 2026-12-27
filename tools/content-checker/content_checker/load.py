"""Turns a content folder in data format 1 into the checker's model.

The format belongs to the project structure area; its check_content.py reads the files and
rejects badly formed ones. This file is the only one here that depends on the format.
"""
import importlib.util
from pathlib import Path

from .model import POWER, VILLAGE, Content, Finding, Goal, Item, Part, Process, Stage

FORMAT_CHECKER = Path(__file__).resolve().parents[3] / "tools" / "content-format" / "check_content.py"

USED_BY_PLAYER = ("machine_part", "treatment", "raid_tool", "food", "reagent", "ammunition", "gear", "tool")  # item categories


class LoadError(Exception):
    pass


def read_folder(folder, format_checker=None):
    """The raw tables of a content folder. Raises LoadError with every mistake found."""
    path = Path(format_checker or FORMAT_CHECKER)
    if not path.is_file():
        raise LoadError(f"{path} not found; give its place with --format-checker")
    spec = importlib.util.spec_from_file_location("check_content", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    if module.FORMAT != 1:
        raise LoadError(f"content format {module.FORMAT} is newer than this checker, which knows format 1")
    data, problems = module.check(folder)
    if problems:
        raise LoadError("the content is not well-formed:\n  " + "\n  ".join(problems))
    return data


def _amounts(stacks):
    return {s["item"]: s["amount"] for s in stacks}


def _unlock_names(gives):
    return {f"{kind}/{i}" for kind, ids in gives.items() for i in ids}


def _tiers(data):
    """Better versions of machines: {stage id: {name: Part}}. They open with their stage."""
    out = {}
    for m in data["machines"].values():
        for n, t in enumerate(m.get("tiers", ()), 2):
            cost = _amounts(t["build_cost"])
            if "key_part" in t:
                cost.setdefault(t["key_part"], 1)
            name = f"machines/{m['id']} tier {n}"
            out.setdefault(t["stage"], {})[name] = Part(name, cost, True)
    return out


def _goals(data, stages, tiers, findings):
    """Milestones in order, then research as soon as its needs are met, then the delivery."""
    goals, done = [], {u["id"] for u in data["unlocks"].values() if u["how"] == "start"}

    def add(u):
        for n in u.get("needs", ()):
            if n not in done:
                findings.append(Finding("error", "NEEDS_ORDER", u["id"], f"needs '{n}', which does not come before it"))
        done.add(u["id"])
        goals.append(Goal(u["id"], u["stage"], _amounts(u.get("cost", ())), frozenset(_unlock_names(u["gives"]))))

    for n, s in enumerate(stages):
        own = [u for u in data["unlocks"].values() if u["stage"] == s["id"]]
        research = sorted((u for u in own if u["how"] == "research"), key=lambda u: u["id"])

        def add_ready_research():
            while ready := [u for u in research if all(n in done for n in u.get("needs", ()))]:
                research.remove(ready[0])
                add(ready[0])

        add_ready_research()
        for u in sorted((u for u in own if u["how"] == "milestone"), key=lambda u: u["order"]):
            add(u)
            add_ready_research()
        for u in research:
            add(u)  # reports what is missing
        after = stages[n + 1]["id"] if n + 1 < len(stages) else None
        goals.append(Goal(f"{s['id']}/delivery", s["id"], _amounts(s["delivery"]), frozenset(tiers.get(after, ())), True))
    return goals


def _village_goods(data):
    """{item: the recipe the villages make it by}. The same rule as `village_recipe` of ff-content: the usual
    recipe, with the item's own id, of a solid product that something else is made of or paid with, but no
    great delivery asks for."""
    lists = [r["inputs"] for r in data["recipes"].values()] + [u.get("cost", ()) for u in data["unlocks"].values()]
    lists += [x["build_cost"] for kind in ("machines", "transports", "structures") for x in data.get(kind, {}).values()]
    wanted = {s["item"] for stacks in lists for s in stacks}
    wanted -= {s["item"] for stage in data["stages"].values() for s in stage["delivery"]}
    return {i: data["recipes"][i] for i in sorted(wanted & data["recipes"].keys())
            if data["items"][i]["form"] == "solid" and data["recipes"][i]["outputs"][0]["item"] == i}


def convert(data, gather_seconds=2.0):
    """(Content, findings). `gather_seconds` is how long picking up one basic raw solid by hand takes."""
    findings = []
    gifts = {m["gives_for_worth"]: m["id"] for m in data["machines"].values() if "gives_for_worth" in m}
    items = {i["id"]: Item(i["id"], i["form"], i.get("disposable", False), "value" in i,
                             i.get("category") in USED_BY_PLAYER, i.get("stack", 0))
             for i in data["items"].values() if i.get("category") != "find" or i["id"] in gifts}  # nobody makes any other find
    parts = {f"machines/{m['id']}": Part(m["id"], _amounts(m["build_cost"]), m["kind"] in ("storage", "special", "power_storage"))
             for m in data["machines"].values()}
    parts |= {f"transports/{t['id']}": Part(t["id"], _amounts(t["build_cost"]), True)
              for t in data["transports"].values()}
    parts |= {f"structures/{s['id']}": Part(s["id"], _amounts(s["build_cost"]), True, frozenset(u["item"] for u in s.get("upkeep", ())))
              for s in data.get("structures", {}).values()}

    by = {how: set() for how in ("start", "milestone", "research", "found")}
    for u in data["unlocks"].values():
        by[u["how"]] |= _unlock_names(u["gives"])
    found = by["found"] - by["start"] - by["milestone"] - by["research"]

    processes = {}

    def add(name, machine, seconds, needs=(), optional=False, **kw):
        needs = frozenset(needs) | ({machine} if machine else set())
        processes[name] = Process(name, machine, seconds, needs=needs,
                                  optional=optional or bool(needs & found), **kw)

    for r in data["recipes"].values():
        kw = dict(needs={f"recipes/{r['id']}"}, # Works in one country only, so the game must be finishable without it.
                  local="region" in r or "from_m" in r,
                  optional=r.get("alternate", False) or "region" in r or "from_m" in r,
                  inputs=_amounts(r["inputs"]), outputs=_amounts(r["outputs"]),
                  byproducts=frozenset(o["item"] for o in r["outputs"] if o.get("by_product")))
        for m in r["machines"]:
            watts = r.get("power_w", data["machines"][m].get("power_w", 0))
            add(f"{r['id']} in {m}", f"machines/{m}", r["duration_ms"] / 1000, power_kw=watts / 1000, **kw)
        if r.get("by_hand"):
            add(f"{r['id']} by hand", None, r["duration_ms"] / 1000, **kw)
    for m in data["machines"].values():
        name = f"machines/{m['id']}"
        for res in m.get("extracts", ()):
            item = data["resources"][res]["item"]
            add(f"{res} with {m['id']}", name, 60.0, outputs={item: m["extract_per_min"]},
                power_kw=m.get("power_w", 0) / 1000, resource=res)
        if m["kind"] == "generator":
            kw = m["generates_w"] / 1000
            supply = {n["item"]: n["per_min"] / 60 for n in m.get("needs", ())}
            for f in m.get("fuels", ()):
                s = f["duration_ms"] / 1000
                left = {x["item"]: x["amount"] / x["per_fuel"] for x in f.get("leaves", ())}
                add(f"power from {f['item']} in {m['id']}", name, s, byproducts=frozenset(left),
                    inputs={f["item"]: 1} | {i: a * s for i, a in supply.items()}, outputs={POWER: kw * s} | left)
            if not m.get("fuels"):
                add(f"power from {m['id']}", name, 1.0, inputs=supply, outputs={POWER: kw})
    for item, m in gifts.items():  # for the worth of any goods, so nothing in particular goes in
        add(f"{item} from {m}", f"machines/{m}", 60.0, outputs={item: 1})
    for res in data["resources"].values():
        if res["basic"] and items[res["item"]].form == "solid":
            add(f"{res['id']} by hand", None, gather_seconds, outputs={res["item"]: 1}, resource=res["id"])
    # A raw solid that no resource gives lies about on the land and is picked up, one find in a walk of a while.
    dug = {res["item"] for res in data["resources"].values()}
    for item in data["items"].values():
        if item.get("raw") and item["form"] == "solid" and item["id"] not in dug:
            add(f"{item['id']} off the land", None, gather_seconds * 10, outputs={item["id"]: 1})

    balance = {b["id"]: b["value"] for b in data.get("balance", {}).values()}
    brought = {}
    machines = [n for b, n in sorted(balance.items()) if b.startswith("village_machines_stage_")]
    if machines:
        for item, r in _village_goods(data).items():
            brought[VILLAGE + item] = Process(
                VILLAGE + item, None, r["duration_ms"] / 1000 / r["outputs"][0]["amount"],
                outputs={item: 1}, needs=frozenset({f"recipes/{r['id']}", VILLAGE + item}))

    rows = sorted(data["stages"].values(), key=lambda s: s["order"])
    tiers = _tiers(data)
    for named in tiers.values():
        parts |= named
    order = {s["id"]: n for n, s in enumerate(rows)}
    finds = sorted(((order[u["stage"]], u["id"], frozenset(_unlock_names(u["gives"])))
                    for u in data["unlocks"].values() if u["how"] == "found"), key=lambda f: f[:2])
    mounts = [(f"transports/{t['id']}", t["speed_cm_per_s"] / 100, t["slots"])
              for t in data["transports"].values() if t["kind"] == "mount"]
    carts = frozenset(f"transports/{t['id']}" for t in data["transports"].values() if t["kind"] == "cart")
    # What is only picked up is eaten in passing: nobody plans their meals around it.
    lying = {i for i, item in data["items"].items() if item.get("raw") and i not in dug}
    fare = {kind: [f["id"] for f in data.get("fare", {}).values() if f.get("drink", False) == (kind == "drink") and f["id"] not in lying]
            for kind in ("meal", "drink")}
    stage_of = {r["id"]: n for n, r in enumerate(rows)}
    walls = [(f"structures/{s['id']}", {u["item"]: u["per_day"] for u in s["upkeep"]})
             for s in sorted(data.get("structures", {}).values(), key=lambda s: stage_of.get(s.get("stage"), 0)) if s.get("upkeep")]
    fare_hours = data.get("balance", {}).get("fare_minutes", {}).get("value", 30) / 60
    return Content(items, parts, processes, [Stage(s["id"], s["planned_hours"]) for s in rows],
                   _goals(data, rows, tiers, findings),
                   frozenset(by["start"] | set(tiers.get(rows[0]["id"], ()) if rows else ())), frozenset(found),
                   [(n, names) for n, _, names in finds],
                   {r["id"]: {x["resource"] for x in r["resources"]} for r in data["regions"].values()},
                   {int(b["id"].rsplit("_", 1)[1]): b["value"] / 100 for b in data.get("balance", {}).values()
                    if b["id"].startswith("team_delivery_pct_")},
                   mounts, carts, fare, fare_hours, walls,
                   {int(b.rsplit("_", 1)[1]): (n / 100, balance.get(b.replace("pct", "start"), 0))
                    for b, n in balance.items() if b.startswith("village_goods_pct_")}, brought, machines), findings
