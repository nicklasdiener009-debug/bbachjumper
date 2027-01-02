#!/usr/bin/env python3
"""The hand route of playable_start.py on a real map, from each of its starts: python3 start_walk.py PACK (a .ffmap file).

For every good of the starter bill, the nearest ore place of it. Exit code 1 where one is missing or more than SECONDS away,
and it names the start and the good. A tall body walks the landscape at this speed in homes of every scale.
Barley and the nearest farmstead, windmill and old workshop are only printed, in straight metres."""
import json, math, pathlib, sys
from millcap_walk import DETOUR, WALK_M_S, signed

H = pathlib.Path(__file__).resolve().parent
NEEDS = ["clay", "flax", "iron_ore", "limestone", "oak_log"]   # what playable_start.py prints to gather
SECONDS = 60
PLACES = ["farmstead", "windmill", "old_workshop"]


def header(data):
    """The head of a map pack as crates/terrain/PACK.md lays it down: the starts, the ore places and the named places, in metres."""
    at = 6
    def num(sign=False):
        nonlocal at
        if sign:
            n, at = signed(data, at)
        else:
            n = shift = 0
            while True:
                b = data[at]; at += 1; n |= (b & 127) << shift; shift += 7
                if b < 128: break
        return n
    def text():
        nonlocal at
        size = num(); at += size
        return data[at - size:at].decode()
    many = lambda of: [of() for _ in range(num())]
    assert data[:4] == b"FFMP", "not a map pack"
    num(); num(True)                                   # side, lowest height
    many(text); resources = many(text); many(text)     # regions, resources, site kinds
    sites = many(lambda: (text(), num(), num(), num(True) / 1000, num(True) / 1000, num()))
    starts = [(sites[s][0], sites[s][3], sites[s][4]) for s in many(num)]
    ores = [(resources[r], x, z) for r, _, _, x, z in many(lambda: (num(), num(), num(), num(True) / 1000, num(True) / 1000))]
    places = many(lambda: (text(), num(True) / 1000, num(True) / 1000))
    return starts, ores, places


def main(pack):
    gives = {r["id"]: r["item"] for f in sorted((H / "data" / "resources").glob("*.json")) for r in json.loads(f.read_text())}
    starts, ores, places = header(pathlib.Path(pack).read_bytes())
    if not starts: sys.exit(f"no starts in {pack}")
    bad = 0
    for name, x, z in starts:
        found, missing = [], []
        for good in NEEDS:
            far = min((math.dist((x, z), (a, b)) for r, a, b in ores if gives.get(r) == good), default=math.inf)
            seconds = far * DETOUR / WALK_M_S
            found.append(f"{good} {seconds:.0f} s")
            if seconds > SECONDS: missing.append(good)
        bad += bool(missing)
        near = lambda of: min((math.dist((x, z), (a, b)) for kind, a, b in of), default=math.inf)
        far = [("barley", near([o for o in ores if gives.get(o[0]) == "barley"]))]
        far += [(kind, near([p for p in places if p[0] == kind])) for kind in PLACES]
        print(f"{name}: {', '.join(found)}{'  TOO FAR OR MISSING: ' + ', '.join(missing) if missing else ''}")
        print(f"    {', '.join(f'{what} {m:.0f} m' for what, m in far)}")
    return bad > 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
