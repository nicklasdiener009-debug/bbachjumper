"""Lists everything in the game that has a look, with what its model can do and what is missing, as one table.

    python3 tools/inventory/assets.py OUT.tsv --models FOLDER... [--goods FOLDER...] [--packs FOLDER...] [--shots FOLDER...]

Nothing is written down by hand: the rows come from content/data, the places of the world, the people, the clips and the
screens, and what each can show comes out of the finished models themselves. `--models` are the folders with finished
models, of two with one name the later counts, as in unreal/Make/factory_parts/bake.py. `--goods` are those with items,
`--packs` those of people, tools and halls. `--shots` are folders with pictures of the running game; a row names the
newest whose path has its id in it. Needs only Python.
An empty `shot` is a gap too. Holes seen from below and mirrored letters need an eye.
"""
import argparse
import csv
import json
import math
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "unreal/Make/factory_parts"))
import bake  # noqa: E402

COLUMNS = ("family", "id", "name", "stage", "source", "scale", "metres", "triangles", "surfaces", "moving", "states",
           "attachments", "collision", "effects", "sound", "levels", "low_preset", "menu_picture", "shot", "gaps")
# What a player stands in front of, holds, or sees as part of the land. Decides which textures must hold up close.
SCALE = {"machine": "workshop", "structure": "building", "transport": "line", "item": "hand", "resource": "ground", "place": "building",
         "person": "body", "beast": "body", "armour": "body", "weapon": "hand", "tool": "hand", "clip": "body", "screen": "screen"}
EFFECTS = ("fire", "smoke", "steam", "sparks", "dust", "light")
# crates/drawing hands the reason to the model, but only a part with the motion "signal" shows it.
STOPS = "waiting, blocked and without power look the same"
# The limit of a near level, as in assets/source/models/fine/game.py.
NEAR = 160_000
# So few triangles need no far level.
SMALL = 3000
# A surface this much coarser than the same one elsewhere on the model is stretched.
STRETCHED, WORTH = 4.0, 0.02


def content(group):
    for file in sorted((ROOT / "content/data" / group).glob("*.json")):
        yield from json.loads(file.read_text("utf-8"))


def size(corners):
    """Sides of the box around the corners, in metres, and its lowest height."""
    low, high = ([f(c[i] for c in corners) for i in range(3)] for f in (min, max))
    return [h - l for h, l in zip(high, low)], low[1]


class Model:
    """What a finished model says about itself."""

    def __init__(self, path, deep=True):
        self.path, glb = path, bake.Glb(path)
        self.levels = sorted({m[1] for n in glb.nodes if (m := re.search(r"_lod(\d)$", n.get("name", "")))})
        names = [m["name"] for m in glb.json.get("materials", ())]
        self.faults, self.surfaces, self.triangles = [], set(), 0
        moving, self.states, self.marks = Counter(), set(), Counter()
        corners, density = [], {}
        moves = path.with_name(path.stem + "_moves.json")
        rows = len(json.loads(moves.read_text("utf-8"))["rows"]) if moves.exists() else 0

        def walk(number, place, turn, scale):
            node = glb.nodes[number]
            extras, name = node.get("extras", {}), node.get("name", "")
            at = node.get("translation", (0.0, 0.0, 0.0))
            at = tuple(p + v for p, v in zip(place, bake.rotate(turn, [a * s for a, s in zip(at, scale)])))
            turn = times(turn, node.get("rotation", (0.0, 0.0, 0.0, 1.0)))
            scale = [a * b for a, b in zip(scale, node.get("scale", (1.0, 1.0, 1.0)))]
            if kind := extras.get("motion"):
                moving["moved" if kind == "table" else kind] += 1
                if kind == "table" and extras.get("row", 0) >= rows:
                    self.faults.append(f"{name} has no movement table")
                if kind in ("spin", "swing") and not any(extras.get("axis", (0, 0, 1))):
                    self.faults.append(f"{name} turns about nothing")
            self.states.update(extras.get("state", "").split())
            if "mesh" not in node and (mark := re.match("|".join(bake.MARKS) + "|slot_|place_", name)):
                self.marks[mark[0].rstrip("_")] += 1
            for p in glb.json["meshes"][node["mesh"]]["primitives"] if "mesh" in node else ():
                a = glb.json["accessors"]
                self.triangles += a[p["indices"]]["count"] // 3
                material = names[p["material"]] if "material" in p else ""
                self.surfaces.add(material)
                if not material:
                    self.faults.append(f"{name} has no surface")
                box = [a[p["attributes"]["POSITION"]][k] for k in ("min", "max")]
                unit = bake.COMPONENTS[a[p["attributes"]["POSITION"]]["componentType"]][1]
                box = [[v / unit if a[p["attributes"]["POSITION"]].get("normalized") else v for v in b] for b in box]
                eight = [(box[i & 1][0], box[i >> 1 & 1][1], box[i >> 2][2]) for i in range(8)]
                mine = [tuple(c + o for c, o in zip(bake.rotate(turn, [v * s for v, s in zip(e, scale)]), at)) for e in eight]
                if not all(math.isfinite(v) for c in mine for v in c):
                    self.faults.append(f"{name} has no finite size")
                corners.extend(mine)
                if deep and "TEXCOORD_0" in p["attributes"]:
                    density.setdefault(material, []).extend(finer(glb, p, scale))
            for child in node.get("children", ()):
                walk(child, at, turn, scale)

        roots = glb.json["scenes"][0]["nodes"]
        near = [n for n in roots if glb.nodes[n].get("name", "").endswith("_lod0")] or roots
        for n in near + [n for n in roots if n not in near and "mesh" not in glb.nodes[n] and not re.search(r"_lod\d$", glb.nodes[n].get("name", ""))]:
            walk(n, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 1.0), (1.0, 1.0, 1.0))
        self.moving = moving
        self.metres, self.foot = size(corners) if corners else ((0, 0, 0), 0)
        for material, rows in density.items():
            whole, passed, usual = sum(area for _, area in rows), 0.0, 0.0
            # Half of the area is finer than the usual, so that many small bolts don't make a wall look coarse.
            for usual, area in sorted(rows):
                passed += area
                if passed >= whole / 2:
                    break
            coarse = sum(area for d, area in rows if d * STRETCHED < usual)
            if coarse > WORTH * whole:
                self.faults.append(f"{material} stretched on {100 * coarse / whole:.0f}% of its area")


def times(a, b):
    """The turn `b` and then `a`."""
    (x, y, z, w), (i, j, k, r) = a, b
    return (w * i + x * r + y * k - z * j, w * j - x * k + y * r + z * i, w * k + x * j - y * i + z * r, w * r - x * i - y * j - z * k)


def finer(glb, primitive, scale, every=7):
    """Of some triangles: how much picture lies on a metre, and how large they are."""
    at, uv = (glb.read(primitive["attributes"][k]) for k in ("POSITION", "TEXCOORD_0"))
    index = [i[0] for i in glb.read(primitive["indices"])]
    for t in range(0, len(index) - 2, 3 * every):
        (a, b, c), (p, q, r) = ([rows[i] for i in index[t:t + 3]] for rows in (at, uv))
        u, v = ([(m - n) * s for m, n, s in zip(e, a, scale)] for e in (b, c))
        area = math.hypot(u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]) / 2
        picture = abs((q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])) / 2
        if area > 1e-5:
            yield math.sqrt(picture / area), area


class Found:
    def __init__(self, options):
        self.models = {p.stem: p for folder in options.models for p in sorted(Path(folder).glob("*.glb"))}
        self.goods = {p.stem.removeprefix("item_"): p for folder in options.goods for p in sorted(Path(folder).glob("item_*.glb"))}
        self.packs = {p.stem: p for folder in options.packs for p in sorted(Path(folder).rglob("*.glb"))}
        shots = [p for folder in options.shots for p in Path(folder).rglob("*") if p.suffix in (".jpg", ".png", ".mp4")]
        self.shots = sorted(((p.stat().st_mtime, p) for p in shots), reverse=True)
        self.menu = {p.name.rsplit(".", 2)[0] for p in (ROOT / "crates/menus/art/models").glob("*.webp")} | {p.stem for p in (ROOT / "crates/menus/art/models").iterdir()}
        sound = ROOT / "crates/sound/data"
        self.machines = json.loads((sound / "machines.json").read_text("utf-8"))["machines"]
        self.sounds = json.loads((sound / "sounds.json").read_text("utf-8"))

    def shot(self, name):
        word = re.compile(rf"(?<![a-z]){re.escape(name)}(?![a-z])".replace("_", "[-_]"))
        return next((f"{p.parent.name}/{p.name}" for _, p in self.shots if word.search(f"{p.parent.name}/{p.stem}")), "")


def about(row, path, gaps, deep=True):
    """Puts what a model shows in the row and its faults among the gaps."""
    model = Model(path, deep)
    row.update(metres=" x ".join(f"{v:.2f}" for v in model.metres), triangles=model.triangles, surfaces=" ".join(sorted(model.surfaces)),
               moving=" ".join(f"{k}:{n}" for k, n in sorted(model.moving.items())), states=" ".join(sorted(model.states)),
               attachments=" ".join(f"{k}:{n}" for k, n in sorted(model.marks.items())), levels=len(model.levels) or 1,
               low_preset=f"level {model.levels[-1]}" if len(model.levels) > 1 else "",
               effects=" ".join(k for k in EFFECTS if model.marks[k]))
    gaps += model.faults
    return model


def machine(found, m):
    row, gaps = {"sound": " ".join(filter(None, (found.machines.get(m["id"], {}).get("bed"), *(b[0] for b in found.machines.get(m["id"], {}).get("beats", ()))))),
                 "collision": "box of its floor"}, []
    path = found.models.get(m["id"])
    if not path:
        return row, ["no model"]
    model = about(row, path, gaps)
    if not model.moving:
        gaps.append("nothing moves")
    if m.get("tiers"):
        gaps.append("an upgraded one looks like a new one")
    if "signal" not in model.moving and (m["kind"] in ("crafter", "extractor", "generator")):
        gaps.append(STOPS)
    if m["kind"] in ("storage", "power_storage") and not {"level"} & set(model.moving):
        gaps.append("empty and full look the same")
    if m["kind"] == "crafter" and not model.marks["way_in"]:
        gaps.append("goods aren't seen on their way through it")
    if m.get("fuels") and not model.marks["fire"]:
        gaps.append("burns something without a fire")
    if model.triangles > NEAR:
        gaps.append("near level too heavy")
    return row, gaps


def structure(found, s):
    row, gaps = {"collision": f"{len(s.get('boxes_cm') or [0])} boxes"}, []
    path = found.models.get(s["id"])
    if not path:
        return row, ["no model"]
    model = about(row, path, gaps)
    if s.get("leaf_cm") and not model.moving:
        gaps.append("its door doesn't open")
    if s.get("health") and not {"broken", "damaged", "cut"} & model.states:
        gaps.append("no look for damaged")
    looks = sum(f"{s['id']}_{n}" in found.models for n in range(2, 10))
    if looks:
        row["states"] = f"{row['states']} {looks + 1} looks".strip()
    return row, gaps


def transport(found, t):
    row, gaps = {"collision": "along its way"}, []
    path = next((found.models[k] for k in (t["id"], f"{t['id']}_1", t["kind"]) if k in found.models), None)
    if not path and t["kind"] not in ("post", "rail", "mount"):
        return row, ["no model"]
    if not path:
        path = next((found.models[k] for k in ("rail_track", "sign_post") if k in found.models and t["kind"] in k), None)
        if not path:
            return row, ["drawn from elsewhere, check by eye"]
    model = about(row, path, gaps)
    if t["kind"] in ("lever", "sensor", "gate", "clutch") and not model.states and not model.moving:
        gaps.append("its setting can't be seen")
    if t["kind"] in ("belt", "lift"):
        gaps += [f"no {end}" for end in (("start", "end", "corner_left", "corner_right") if t["kind"] == "belt" else ("foot", "head"))
                 if not any(n in found.models for n in (f"{t['id']}_{end}", f"{t['kind']}_{end}"))]
    return row, gaps


def item(found, i):
    row, gaps = {}, []
    if i.get("form") == "liquid":
        row["states"] = "liquid, shown in pipes and barrels"
    elif path := found.goods.get(i["id"]):
        about(row, path, gaps, deep=False)
        row["states"] = "belt hand ground store"
    else:
        gaps.append("lies on the ground and on belts as a plain stand-in")
    return row, gaps


FAMILIES = {"machine": ("machines", machine), "structure": ("structures", structure), "transport": ("transports", transport), "item": ("items", item)}


def rows(found):
    for family, (group, look) in FAMILIES.items():
        for thing in content(group):
            row, gaps = look(found, thing)
            if f"{family}.{thing['id']}" in found.menu:
                row["menu_picture"] = "yes"
            elif family != "item" or thing.get("form") != "liquid":
                gaps.append("no large menu picture")
            yield {"family": family, "id": thing["id"], "name": thing["name"], "stage": thing.get("stage", ""),
                   "source": f"content/data/{group}", **row}, gaps
    for r in content("resources"):
        yield {"family": "resource", "id": r["id"], "name": r["name"], "source": "content/data/resources", "states": "falls in pieces" if r.get("falls_after") else "", }, []
    for name in places():
        row, gaps = {"collision": "boxes of the world"}, []
        if name in found.models:
            about(row, found.models[name], gaps)
        else:
            gaps.append("no model")
        yield {"family": "place", "id": name, "name": name, "source": "world", **row}, gaps
    for name, path in sorted(found.packs.items()):
        row, gaps = {}, []
        try:
            about(row, path, gaps, deep=False)
        except (ValueError, KeyError) as no:
            gaps.append(f"can't be read: {no!r}")
        if row.get("levels") == 1:
            # Skins get their far levels from unreal/Make/people.py, which reads the same mark in the file.
            skin = bool(bake.Glb(path).json.get("skins"))
            row["levels"] = "4, made on import" if skin else 1
            if not skin and row["triangles"] > SMALL:
                gaps.append("one level only")
        yield {"family": kind(name), "id": name, "name": name, "source": f"pack {path.parent.name}", **row}, gaps
    source = (ROOT / "unreal/Source/FFPeople/Private/FFMoves.cpp").read_text("utf-8")
    clips = re.findall(r'"(\w+)"', re.search(r"ClipNames\[ClipCount\] = \{(.*?)\}", source, re.S)[1])
    for clip in clips:
        yield {"family": "clip", "id": clip, "name": clip, "source": "unreal/Source/FFPeople"}, []
    for screen in sorted((ROOT / "crates/menus/src/screens").glob("*.rs")):
        if screen.stem not in ("mod", "parts"):
            yield {"family": "screen", "id": screen.stem, "name": screen.stem, "source": "crates/menus/src/screens"}, []


def places():
    out = subprocess.run([sys.executable, str(ROOT / "world/specs.py")], capture_output=True, text=True, check=True).stdout
    return [line.split()[0] for line in out.splitlines() if line[:1].isalpha()]


def kind(name):
    first = name.split("_")[0]
    return {"player": "person", "guard": "person", "folk": "person", "beast": "beast", "armour": "armour", "shed": "armour", "fit": "armour", "arm": "armour",
            "dog": "beast", "goose": "beast", "sheep": "beast", "tool": "tool"}.get(first, "held")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out")
    for name in ("models", "goods", "packs", "shots"):
        parser.add_argument(f"--{name}", nargs="+", default=[], required=name == "models")
    options = parser.parse_args()
    found, count, worst = Found(options), Counter(), Counter()
    with open(options.out, "w", encoding="utf-8", newline="") as file:
        table = csv.DictWriter(file, COLUMNS, delimiter="\t", restval="", lineterminator="\n")
        table.writeheader()
        for row, gaps in rows(found):
            row["scale"] = SCALE.get(row["family"], "hand")
            row["shot"] = found.shot(row["id"])
            row["gaps"] = "; ".join(gaps)
            count[row["family"]] += 1
            worst.update((row["family"], re.sub(r"\d+%?|^\S+(?= (has|turns|stretched))", "#", g)) for g in gaps)
            table.writerow(row)
    print(dict(count))
    for (family, gap), n in worst.most_common():
        print(f"{n:5} {family}: {gap}")


if __name__ == "__main__":
    main()
