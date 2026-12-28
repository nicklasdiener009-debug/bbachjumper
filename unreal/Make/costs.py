"""What a picture costs, and which part of it: the plan for FFFactory's FFCosts, and the table of what came out.
Needs no Unreal. Used by `make.py costs --place=NAME --out=FOLDER`; what is tried stands in Data/costs.json.

A MacBook Air has no fan and gets slower as it warms up. So the normal settings are measured again after
every few trials, and each trial is compared with the normal ones just before and after it.
"""
import csv
import json
import re
from pathlib import Path

# From FFPlace.h: the forge yard's middle in metres, x east, y up, z north.
YARD = (1769.6, 114.0, 2040.0)
NORMAL = "normal"
# Below this many milliseconds a difference may be chance.
NOISE = 0.3


def place(v, middle=(0.0, 0.0, 0.0)):
    """x east, y up, z south in metres to Unreal's centimetres north, east, up."""
    return [round(100 * n, 3) for n in (middle[2] - v[2], middle[0] + v[0], middle[1] + v[1])]


def plan(costs, name, made, compare=False, only=()):
    """For one place: the views and trials in the order they are measured. `compare` takes the whole sets instead,
    `only` the views with these names."""
    if name not in costs["places"]:
        raise ValueError(f"unknown place {name}; there are {' '.join(costs['places'])}")
    where = costs["places"][name]
    views, middle = where["views"], YARD
    if "map" in where:
        middle = (0.0, 0.0, 0.0)
    if isinstance(views, str):
        views, middle = json.loads((made / views).read_text("utf-8"))["views"], (0.0, 0.0, 0.0)
    if unknown := set(only) - {v["name"] for v in views}:
        raise ValueError(f"unknown views {' '.join(sorted(unknown))}; there are {' '.join(v['name'] for v in views)}")
    views = [v for v in views if not only or v["name"] in only]
    if compare:
        return {**finished(costs, where, views, middle, turns(costs, where)), "step": costs["step"]}
    # A place that is only there to be looked at: one picture of each view.
    if where.get("stills"):
        return finished(costs, where, views, middle, [{"name": NORMAL, "set": {}, "picture": True, "parts": True}])
    single, trials = False, []
    always = {k: str(v) for k, v in where.get("always", {}).items()}
    for i, trial in enumerate(t for t in costs["trials"] if name in t.get("only", costs["places"])):
        changes = trial.get("set", {})
        groups = {key.startswith("sg.") for key in changes}
        if single and True in groups:
            raise ValueError(f"{trial['name']}: levels of a group come before single settings")
        single = single or False in groups
        if i % costs["normal_every"] == 0:
            trials.append({"name": NORMAL, "set": always, "picture": i == 0, "parts": i == 0})
        trials.append({"name": trial["name"], "set": {**always, **{k: str(v) for k, v in changes.items()}}, "picture": True, "parts": False,
                       "hide": trial.get("hide", []), "beyond": 100 * trial.get("beyond", 0)})
    trials.append({"name": NORMAL, "set": always, "picture": False, "parts": False})
    return finished(costs, where, views, middle, trials)


def finished(costs, where, views, middle, trials):
    return {"settle": where.get("settle", costs["settle"]), "measure": where.get("measure", costs["measure"]), "trials": trials,
            "views": [{"name": v["name"], "eye": place(v["eye"], middle), "on": place(v["on"], middle), "wide": v.get("wide", 75), **({"player": True} if v.get("player") else {})} for v in views]}


def turns(costs, where={}):
    """The whole sets, there and back again, so that a Mac that warms up slows all of them alike.
    Pictures and parts come from the last round: in the first one the land of a far view may still be loading."""
    whole = where.get("whole", costs["whole"])
    if any(one["set"].keys() != whole[0]["set"].keys() for one in whole):
        raise ValueError("every whole set must name the same settings, or it keeps some of the one before it")
    return [{"name": one["name"], "set": {k: str(v) for k, v in one["set"].items()}, "picture": last, "parts": last}
            for n in range(costs["rounds"]) for last in [n == costs["rounds"] - 1] for one in (whole if n % 2 == 0 else whole[::-1])]


def compared(rows):
    """The middle of all rounds, per view and set."""
    text = []
    for view in dict.fromkeys(r["view"] for r in rows):
        text.append(f"{view}: middle of the rounds, then each round")
        for name in dict.fromkeys(r["trial"] for r in rows if r["view"] == view):
            took = [float(r["frame_ms"]) for r in rows if (r["view"], r["trial"]) == (view, name)]
            text.append(f"  {sorted(took)[len(took) // 2]:6.1f} ms  {name} ({', '.join(f'{t:.1f}' for t in took)})")
        text.append("")
    return "\n".join(text)


def levels(costs, quality):
    """The plan's settings with the game's quality levels as the whole sets."""
    return dict(costs, whole=quality["levels"])


def steps(costs, quality, name=None):
    """The usual level with one thing after another taken from a dearer one: what does each cost, and what does it show?
    A place can have a list of its own. ease: with so many of the level's steps to lighter detail."""
    want = costs["places"].get(name, {}).get("steps", costs["steps"])
    level = next(level for level in quality["levels"] if level["name"] == want["from"])
    base = {**level["set"], **want["also"]}
    if unknown := {key for one in want["sets"] for key in one["set"]} - base.keys():
        raise ValueError(f"steps change {' '.join(sorted(unknown))}, which the others then keep")
    places = {name: {k: v for k, v in where.items() if k != "whole"} for name, where in costs["places"].items()}
    return dict(costs, places=places, whole=[{"name": one["name"], "set": {**base, **(level["ease"][one["ease"] - 1] if "ease" in one else {}), **one["set"]}} for one in want["sets"]])


def reached(rows, quality):
    """Which level is fast enough on this computer: in every view, in some or in none."""
    goal, text, good = quality["goal_ms"], [], []
    for level in quality["levels"]:
        took = {}
        for r in rows:
            if r["trial"] == level["name"]:
                took.setdefault(r["view"], []).append(float(r["frame_ms"]))
        middles = {view: sorted(all_)[len(all_) // 2] for view, all_ in took.items()}
        if not middles:
            continue
        slow = [view for view, ms in middles.items() if ms > goal]
        worst = max(middles, key=middles.get)
        text.append(f"{level['name']}: {len(middles) - len(slow)} of {len(middles)} views within {goal} ms, the slowest {middles[worst]:.1f} ms ({worst}); meant for {level['for']}")
        if not slow:
            good.append(level["name"])
    text.append(f"60 pictures a second here: {f'up to {good[-1]}' if good else 'no level yet'}")
    return "\n".join(text) + "\n"


def saved(rows):
    """Per view the normal time, how much it drifted, and what each trial saves (negative: costs)."""
    out = {}
    for view in dict.fromkeys(r["view"] for r in rows):
        mine = [r for r in rows if r["view"] == view]
        normal = {i: float(r["frame_ms"]) for i, r in enumerate(mine) if r["trial"] == NORMAL}
        if not normal:
            continue
        first = next(r for r in mine if r["trial"] == NORMAL)
        trials = []
        for i, r in enumerate(mine):
            if r["trial"] == NORMAL:
                continue
            beside = [normal[n] for n in (max((n for n in normal if n < i), default=None), min((n for n in normal if n > i), default=None)) if n is not None]
            took = float(r["frame_ms"])
            trials.append((r["trial"], took, sum(beside) / len(beside) - took))
        out[view] = {"normal": sorted(normal.values())[len(normal) // 2], "from": min(normal.values()), "to": max(normal.values()),
                     "game": float(first["game_ms"]), "render": float(first["render_ms"]), "gpu": float(first["gpu_ms"]),
                     "rhi": float(first["rhi_ms"]),
                     "memory": float(first["memory_mb"]), "left": max(int(r["left"]) for r in mine), "trials": trials}
    return out


def table(rows):
    text = []
    for view, v in saved(rows).items():
        text += [f"{view}: {v['normal']:.1f} ms a picture ({1000 / v['normal']:.0f} a second); between {v['from']:.1f} and {v['to']:.1f} during the run",
                 f"  game {v['game']:.1f}, render thread {v['render']:.1f}, sending {v['rhi']:.1f}, graphics chip {v['gpu']:.1f} ms",
                 f"  {v['memory'] / 1024:.1f} GB of memory"]
        if v["left"]:
            text.append(f"  up to {v['left']} things were still loading: don't trust this view")
        for name, took, saves in sorted(v["trials"], key=lambda t: -t[2]):
            text.append(f"  {saves:+7.1f} ms  {name} ({took:.1f}){'' if abs(saves) >= NOISE else '  maybe chance'}")
        text.append("")
    return "\n".join(text)


def parts(log, least=0.15):
    """What the engine wrote about each part of a picture, from the longest: ProfileGPU's table, in which every part
    has its own time and that of all inside it. First its own, so that they add up; then the long ones with all inside them."""
    text, title, took, whole, tree = [], None, {}, 0.0, []

    def close():
        if took:
            text.append(f"{title}: {whole:.1f} ms on the graphics chip")
            text.extend(f"  {ms:7.2f} ms  {name}" for name, ms in sorted(took.items(), key=lambda t: -t[1]) if ms >= least)
            text.append("  with all inside them:")
            text.extend(tree)
            text.append("")

    for line in log.splitlines():
        if found := re.search(r"PARTS (.+)", line):
            close()
            title, took, whole, tree = found[1].replace(",", ", "), {}, 0.0, []
            continue
        cells = line.split("┃")
        own, name = re.search(r"([\d.]+) ms", cells[1]) if len(cells) > 4 else None, cells[3].strip() if len(cells) > 4 else ""
        if title and own and name:
            took[name] = took.get(name, 0.0) + float(own[1])
            whole += float(own[1])
            inside = re.search(r"([\d.]+) ms", cells[2])
            if inside and float(inside[1]) >= 2 * least:
                tree.append(f"  {float(inside[1]):7.2f} ms {cells[3].rstrip()}")
    close()
    return "\n".join(text)


def pictures(plan_, folder):
    """Names from the engine, such as brook-03.png, to ones that say what was tried."""
    out = {}
    for file in sorted(Path(folder).glob("*.png")):
        found = re.fullmatch(r"(.+)-(\d+)", file.stem)
        if found and int(found[2]) < len(plan_["trials"]):
            out[file] = f"{found[1]}-{found[2]}-{plan_['trials'][int(found[2])]['name'].replace(' ', '-')}"
    return out


def read(file):
    with open(file, encoding="utf-8-sig", newline="") as text:
        # The last line may be cut off by a crash.
        return [r for r in csv.DictReader(text) if r.get("left") not in (None, "")]
