#!/usr/bin/env python3
"""How far the first Millcap Bite is from each of the five starts: python3 millcap_walk.py PACK (a .ffmap file).

From the middle of the home site to a cap and on to a berry, nut, mushroom or egg. Exit code 1 when that takes more than a
minute at a walk somewhere, or when fewer than MANY caps lie near for a full server."""
import itertools, json, math, pathlib, re, sys
H = pathlib.Path(__file__).resolve().parent
WALK_M_S, DETOUR, SECONDS, NEAR_M, MANY = 4.0, 1.3, 60, 150, 8   # crates/players/src/walk.rs; nobody walks in a straight line

def signed(data, at):
    n = shift = 0
    while True:
        b = data[at]; at += 1; n |= (b & 127) << shift; shift += 7
        if b < 128: return (n >> 1) ^ -(n & 1), at

def finds(data):
    """Every spot of the kind "forage": its kind and place in metres, as world/pack.py and PACK.md lay it down."""
    for m in re.finditer(rb"\x06forage", data):
        at = m.end(); size = data[at]; name = data[at + 1:at + 1 + size]; at += size + 2   # the name, then a byte for the tier
        x, at = signed(data, at); _, at = signed(data, at); z, at = signed(data, at)
        yield name.decode().rsplit("_", 1)[0], x / 1000, z / 1000

def homes(data):
    """The middle of each home site, out of the list of sites at the head of the pack."""
    found = {}
    for m in re.finditer(rb"([a-z_]+)_home", data[:20_000]):
        at = m.end()
        for _ in range(2): _, at = signed(data, at)   # kind and country
        x, at = signed(data, at); z, at = signed(data, at)
        found.setdefault(m[1].decode(), (x / 1000, z / 1000))
    return found

def main(pack):
    goods = json.loads((H / "source" / "caches.json").read_text())["kinds"]
    bites = [r for f in (H / "data" / "recipes").glob("*.json") for r in json.loads(f.read_text()) if r["outputs"][0]["item"] == "millcap_bite"]
    others = {p["item"] for r in bites for p in r["inputs"]} - {"millcap"}
    gives = {kind: {line[0] for line in lines} for kind, lines in goods.items()}
    data = pathlib.Path(pack).read_bytes(); all_finds = list(finds(data)); starts = homes(data)
    if len(starts) != 5: sys.exit(f"{len(starts)} home sites in {pack}, 5 are expected")
    caps = [(x, z) for kind, x, z in all_finds if gives.get(kind) == {"millcap"}]
    food = [(kind, x, z) for kind, x, z in all_finds if len(gives.get(kind, ())) == 1 and gives[kind] <= others]
    bad = 0
    for name, (x, z) in starts.items():
        near = sorted((math.dist((x, z), c), c) for c in caps)[:20]
        ways = [(d + math.dist(c, f[1:]), f[0]) for (d, c), f in itertools.product(near, food)]
        way, with_ = min(ways, default=(math.inf, "nothing"))
        seconds, many = way * DETOUR / WALK_M_S, sum(d <= NEAR_M for d, _ in near)
        good = seconds <= SECONDS and many >= MANY; bad += not good
        print(f"{name}: cap and {with_} after {seconds:.0f} s, {many} patches of caps within {NEAR_M} m{'' if good else '  TOO FEW OR TOO FAR'}")
    return bad > 0

if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
