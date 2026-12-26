#!/usr/bin/env python3
"""The first piece of land at the level of a finished game: thirty by thirty metres of brook,
bank and old oak across from the forge yard. The map says where things are; this adds what
the map is too coarse for.

    python3 world/unreal/patch.py <folder>     after make_files.py; writes patch.npz

Everything is in metres: n north, e east, up. Later the rules here run over the whole map.
"""
import json
import struct
import sys
from pathlib import Path

import numpy as np
from scipy.ndimage import distance_transform_edt, gaussian_filter, label, map_coordinates

HERE = Path(__file__).resolve().parent
LAND = HERE.parents[1] / "unreal/Data/Made/world"
MIDDLE = (2045.0, 1791.0)
SIDE, STEP = 60.0, .05
WATER = 113.75
YARD = (2041.5, 1769.8, 15.6)     # middle and half width of what stays bare and level


def heights():
    land = json.loads((LAND / "land.json").read_text("utf-8"))
    n = land["points"]
    h = np.fromfile(LAND / "heights.r16", "<u2").reshape(n, n)
    return (h.astype("f4") - 32768) * land["scale"][2] / 12800 + land["location"][2] / 100


def height_at(h, n, e, order=1):
    return map_coordinates(h, [(e + 4158) / 2, (n + 4158) / 2], order=order, mode="nearest")


def noise(shape, cell, seed, step=None):
    """Soft noise, 0 to 1, with bumps of about `cell` metres; `step` metres lie between two points."""
    rng = np.random.default_rng(seed)
    a = gaussian_filter(rng.random(shape).astype("f4"), cell / (step or STEP) / 2.2, mode="wrap")
    lo, hi = np.percentile(a, (2, 98))
    return np.clip((a - lo) / (hi - lo), 0, 1)


def smooth(a, lo, hi):
    t = np.clip((a - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


class Around:
    """What lies on the ground around the piece, from the lie of the land and the trees on it:
    needles under the firs, bare earth and stone where it is steep, moss-green grass elsewhere."""
    HALF = 300

    def __init__(self):
        a = np.arange(-self.HALF, self.HALF + 1.0)
        n, e = np.meshgrid(MIDDLE[0] + a, MIDDLE[1] + a, indexing="ij")
        up = gaussian_filter(height_at(heights(), n, e), 1)
        shade = np.zeros(n.shape)
        for name, rows in things():
            much = {"pine": 1.0, "oak": .8, "birch": .5}.get(name)
            if much:
                i, j = np.round(rows[:, 0] - MIDDLE[0] + self.HALF).astype(int), np.round(rows[:, 1] - MIDDLE[1] + self.HALF).astype(int)
                near = (i >= 0) & (j >= 0) & (i < len(a)) & (j < len(a))
                np.add.at(shade, (i[near], j[near]), much)
        shade = gaussian_filter(shade, 3.2) * 2 * np.pi * 3.2 ** 2        # 1 under a lone fir
        steep = np.hypot(*np.gradient(up))
        broad, small, tiny = (noise(n.shape, cell, seed, 1.0) for cell, seed in ((26, 21), (7, 22), (2.4, 23)))
        patchy = broad * .3 + small * .4 + tiny * .3
        litter = smooth(shade + (patchy - .5) * 1.5, .45, 1.15) * .9
        earth = np.maximum(smooth(steep + (patchy - .5) * .5, .55, .95), smooth(WATER + .08 - up + (patchy - .5) * .2, 0, .1))
        earth = np.maximum(earth, smooth(30 - np.hypot(n - YARD[0], e - YARD[1]) + (patchy - .5) * 14, 0, 6) * .9)
        earth = np.maximum(earth, smooth(small * .6 + tiny * .4, .80, .95) * .5)       # worn spots in the meadow
        stones = smooth(steep + (tiny - .5) * .7, .85, 1.3) * .9
        self.parts = {"litter": litter * (1 - earth) * (1 - stones), "earth": earth * (1 - stones), "stones": stones, "rough": small}

    def __call__(self, name, n, e):
        return map_coordinates(self.parts[name], [n - MIDDLE[0] + self.HALF, e - MIDDLE[1] + self.HALF], order=1, mode="nearest")

    def layers(self, n, e):
        """What the ground's material wants at each place: litter, mud, stones."""
        return np.stack([self(k, n, e) for k in ("litter", "earth", "stones")], -1)


def ground():
    """Fine heights, and how much of each layer lies where. Rows run north, columns east."""
    m = int(SIDE / STEP) + 1
    n, e = np.meshgrid(MIDDLE[0] + np.linspace(-SIDE / 2, SIDE / 2, m), MIDDLE[1] + np.linspace(-SIDE / 2, SIDE / 2, m), indexing="ij")
    shape = n.shape
    # The banks wander a little beside the line of the map.
    wn, we = (noise(shape, 2.6, 1) - .5) * 1.1, (noise(shape, 2.6, 2) - .5) * 1.1
    up = height_at(heights(), n + wn, e + we, 3)
    yard = np.maximum(abs(n - YARD[0]), abs(e - YARD[1])) - YARD[2]
    # The yard ends at the brook.
    yard = np.where(e > 1779 + np.maximum(0, 2036 - n) * 1.2, 99, yard)
    free = smooth(yard, 0, 5)
    depth = WATER - up
    # Low ground elsewhere is dry: only the hollow that the brook runs in counts.
    hollows, _ = label(depth > 0)
    wet = hollows == hollows[m // 2, int((1779 - MIDDLE[1] + SIDE / 2) / STEP)]
    shore = np.where(wet, -distance_transform_edt(wet), distance_transform_edt(~wet)) * STEP   # metres from the water, minus inside
    swell = (noise(shape, 9, 3) - .35) * .42 + (noise(shape, 2.2, 4) - .5) * .13
    up = up + swell * free * smooth(shore, .1, 3.5)
    # The brook cuts under its bank and leaves shingle on the other side.
    up = up - (noise(shape, 5, 5) - .4) * .22 * np.exp(-((shore - .15) / .8) ** 2)
    up = up + (noise(shape, .7, 6) - .5) * .10 * smooth(-shore, .1, .8)
    # Roots of the oak lift the ground around it.
    oak = np.hypot(n - OAK[0], e - OAK[1])
    up = up + .22 * np.exp(-(oak / 1.9) ** 2)
    rough, fine = noise(shape, 1.6, 7), noise(shape, .45, 8)
    patchy = rough * .65 + fine * .35
    slope = np.hypot(*np.gradient(gaussian_filter(up, 2), STEP))
    stones = smooth(-shore + (patchy - .5) * 1.1, -.55, .15)
    mud = np.maximum(smooth(1.15 - shore + (patchy - .5) * 1.5, 0, .7), smooth(slope, .42, .75))
    trod = 1 - smooth(yard + (patchy - .5) * 3, .2, 2.4)                    # bare round the yard
    litter = smooth(7.6 - oak + (patchy - .5) * 6, 0, 3) * .95
    layers = np.stack([np.ones(shape), litter, np.maximum(mud, trod * .9), stones], -1).astype("f4")
    for k in range(3, 0, -1):
        layers[..., :k] *= (1 - layers[..., k:k + 1])
    edge = np.maximum(abs(n - MIDDLE[0]), abs(e - MIDDLE[1]))
    return dict(edge=edge.astype("f4"), up=up.astype("f4"), layers=layers, shore=shore.astype("f4"), yard=yard.astype("f4"), oak=oak.astype("f4"), rough=rough, fine=fine, slope=slope.astype("f4"))


def the_oak():
    """The oak of the map that stands nearest to the middle of the piece."""
    best = None
    for name, a in things():
        if name == "oak":
            d = np.hypot(a[:, 0] - MIDDLE[0], a[:, 1] - MIDDLE[1])
            best = a[d.argmin()]
    return best


def things():
    b = (LAND / "things.bin").read_bytes()
    kinds, at = struct.unpack_from("<I", b, 8)[0], 12
    for _ in range(kinds):
        k, = struct.unpack_from("<I", b, at)
        name = b[at + 4:at + 4 + k].decode()
        many, = struct.unpack_from("<I", b, at + 4 + k)
        at += 8 + k
        a = np.frombuffer(b, np.dtype([("p", "<f4", 5), ("t", "u1", 4)]), many, at)["p"].copy()
        a[:, :3] /= 100
        at += 24 * many
        yield name, a


OAK = (0.0, 0.0)


class Strewer:
    """Puts things on the ground by a chance for each place."""

    def __init__(self, g):
        self.g, self.rng, self.out = g, np.random.default_rng(99), {}

    def look(self, name, n, e):
        i = np.clip(((n - MIDDLE[0] + SIDE / 2) / STEP).astype(int), 0, self.g["up"].shape[0] - 1)
        j = np.clip(((e - MIDDLE[1] + SIDE / 2) / STEP).astype(int), 0, self.g["up"].shape[1] - 1)
        return self.g[name][i, j]

    def put(self, kinds, many, chance, size, sink=0.0, tilt=0.0, reach=SIDE / 2 - .5):
        """`many` per square metre where `chance` is 1. `kinds`: names with weights."""
        rng = self.rng
        k = int(many * (2 * reach) ** 2)
        n, e = MIDDLE[0] + rng.uniform(-reach, reach, k), MIDDLE[1] + rng.uniform(-reach, reach, k)
        keep = rng.random(k) < chance(lambda name: self.look(name, n, e))
        n, e = n[keep], e[keep]
        k = len(n)
        s = rng.uniform(*size, k)
        names, weight = zip(*kinds.items())
        which = rng.choice(len(names), k, p=np.array(weight) / sum(weight))
        a = np.stack([n, e, self.look("up", n, e) - sink * s, rng.uniform(0, 2 * np.pi, k), s, rng.normal(0, tilt or 1e-9, k), rng.normal(0, tilt or 1e-9, k)], 1)
        for i, name in enumerate(names):
            self.out.setdefault(name, []).append(a[which == i])

    def one(self, name, n, e, yaw, size, up=0.0, tip=(0.0, 0.0)):
        at = self.look("up", np.array([n]), np.array([e]))[0]
        self.out.setdefault(name, []).append(np.array([[n, e, at + up, yaw, size, *tip]]))


def dress(g):
    s = Strewer(g)
    # Towards the end of the piece the dense grass thins out; `beyond` takes over.
    fade = lambda at: 1 - .8 * smooth(at("edge") + (at("rough") - .5) * 9, 17, 28)
    dry = lambda at: fade(at) * smooth(at("shore"), .15, 1.0) * smooth(at("yard") + (at("rough") - .5) * 3, .8, 3.5)
    open_ = lambda at: smooth(at("oak"), 2.5, 7.5)
    # Pieces of meadow, of some thirty tufts each
    short, high = {f"turf_{k}": 1 for k in (1, 2, 3)}, {f"turf_high_{k}": 1 for k in (1, 2)}
    s.put(short, 3.4, lambda at: dry(at) * (.12 + .88 * open_(at)) * smooth(at("fine") * .4 + at("rough") * .6, .12, .42), (.8, 1.2), .01, .06)
    s.put(high, 1.2, lambda at: dry(at) * (.1 + .9 * open_(at)) * smooth(at("rough"), .36, .7), (.8, 1.2), .01, .06)
    s.put(high, .4, lambda at: np.exp(-((at("shore") - .55) / .45) ** 2) * smooth(at("rough"), .35, .7), (.8, 1.2), .02, .08)
    s.put({f"fern_{k}": 1 for k in (1, 2, 3)}, 1.7, lambda at: smooth(at("shore"), .5, 1.2) * np.exp(-((at("oak") - 3.6) / 2.6) ** 2) * smooth(at("rough"), .2, .6), (.8, 1.5), .02, .10)
    s.put({f"celandine_{k}": 1 for k in (1, 2, 3)}, 9, lambda at: dry(at) * np.exp(-(at("oak") / 7) ** 2) * smooth(at("fine"), .5, .8), (.8, 1.3), .005, .08)
    s.put({"nettle_1": 1, "nettle_2": 1}, 3, lambda at: dry(at) * smooth(at("rough"), .72, .95), (1.6, 3.0), .01, .08)
    # Stones: cobbles on the bed, lumps at the edge, a few great ones.
    rocks = {f"rock_{k}": 1 for k in range(1, 8)}
    s.put(rocks, 20, lambda at: smooth(-at("shore"), -.45, .1) * smooth(at("fine"), .25, .7), (.035, .10), .15, .5)
    s.put(rocks, 1.8, lambda at: np.exp(-((at("shore") + .1) / .6) ** 2) * smooth(at("rough"), .25, .6), (.12, .32), .16, .35)
    s.put(rocks, .10, lambda at: np.exp(-((at("shore") - .1) / .7) ** 2), (.45, .8), .24, .15)
    s.put(rocks, .25, lambda at: dry(at) * smooth(at("rough"), .6, .8), (.05, .16), .2, .3)
    s.put({f"branch_{k}": 1 for k in (1, 2, 3)}, .42, lambda at: dry(at) * np.exp(-(at("oak") / 7) ** 2), (.6, 1.1), -.03, .05)
    s.put({"bark_1": 1, "bark_2": 1}, .8, lambda at: smooth(at("shore"), .3, .8) * np.exp(-(at("oak") / 4) ** 2), (.35, .8), -.01, .1)
    s.put({"fallen_leaf": 1}, 60, lambda at: smooth(at("shore"), -.1, .3) * np.exp(-(at("oak") / 6.5) ** 2), (.09, .15), -.012, .35)
    # Beyond the piece it goes on, thinner: meadow, then bracken and boulders under the firs.
    h, around = heights(), Around()
    meadow = lambda n, e: (1 - .92 * around("litter", n, e)) * (1 - around("earth", n, e)) * (1 - around("stones", n, e))
    under = lambda n, e: (.12 + around("litter", n, e)) * (1 - around("stones", n, e))
    bare = lambda n, e: .25 + around("stones", n, e) + .5 * around("earth", n, e)

    def beyond(kinds, many, near, far, size, sink, lean=0.0, where=None):
        a, d = s.rng.uniform(0, 2 * np.pi, many), near + (far - near) * s.rng.random(many) ** .8
        n, e = MIDDLE[0] + np.cos(a) * d, MIDDLE[1] + np.sin(a) * d
        # In drifts, not evenly; and not in the yard or in the water.
        drift = np.sin(n * .21 + 2 * np.sin(e * .13)) * np.sin(e * .19 + 1.5 * np.sin(n * .11)) + s.rng.normal(0, .5, many)
        keep = (np.maximum(abs(n - MIDDLE[0]), abs(e - MIDDLE[1])) > SIDE / 2) & ((e > 1787) | (n > 2062)) & (drift > -.25)
        if where:
            keep &= s.rng.random(many) < where(n, e)
        up = height_at(h, n, e)
        keep &= up > WATER + .15
        n, e, up, a = n[keep], e[keep], up[keep], a[keep]
        z = s.rng.uniform(*size, len(n))
        rows = np.stack([n, e, up - sink * z, a, z, s.rng.normal(0, lean, len(n)), s.rng.normal(0, lean, len(n))], 1)
        for k, name in enumerate(kinds):
            s.out.setdefault(name, []).append(rows[k::len(kinds)])

    beyond(["turf_1", "turf_2", "turf_3"], 6000, 28, 62, (1.0, 1.5), .02, .08, meadow)
    beyond(["turf_high_1", "turf_high_2"], 9000, 28, 115, (1.0, 1.6), .02, .08, meadow)
    beyond(["fern_1", "fern_2", "fern_3"], 15000, 30, 120, (1.1, 2.3), .03, .08, under)
    beyond(["fir_2"], 700, 34, 170, (.07, .30), .1, .04)
    beyond(list(rocks), 1100, 32, 170, (.25, 1.5), .22, .2, bare)
    beyond(["stump", "log"], 60, 34, 120, (.7, 1.2), .06)
    # By hand: a fallen trunk that reaches into the water, a stump, and stones to step on.
    s.one("log", 2040.4, 1787.2, .55, 1.15, -.02)
    s.one("stump", 2053.2, 1790.8, 1.2, .85, -.02)
    # What the guild left: a gear that sank into the bank, a gateway on the slope, a boundary stone.
    s.one("guild_gear", 2050.6, 1783.4, 3.85, 1.0, -.95, (.0, .0))
    s.one("guild_arch", 2062.5, 1783.6, 3.43, 1.2, -.15)
    s.one("guild_boundary", 2041.6, 1783.6, 3.75, .95, -.03, (.10, .06))
    for k, (n, e, size) in enumerate(((2045.9, 1777.6, .5), (2046.2, 1778.9, .42), (2045.8, 1780.2, .52), (2046.3, 1781.6, .45))):
        at = s.look("up", np.array([n]), np.array([e]))[0]
        s.one(f"rock_{[3, 7, 5, 3][k]}", n, e, k * 1.9, size, max(0.0, 113.71 - at - size * .28))
    return {k: np.concatenate(v).astype("f4") for k, v in s.out.items()}


def main(to):
    global OAK
    oak = the_oak()
    OAK = (float(oak[0]), float(oak[1]))
    g = ground()
    strewn = dress(g)
    trees = {name: a[np.hypot(a[:, 0] - MIDDLE[0], a[:, 1] - MIDDLE[1]) < 260] for name, a in things()}
    np.savez(Path(to) / "patch.npz", **{"g_" + k: v for k, v in g.items()}, **{"s_" + k: v for k, v in strewn.items()}, **{"t_" + k: v for k, v in trees.items()}, oak=oak)
    print({k: len(v) for k, v in strewn.items()})


if __name__ == "__main__":
    main(sys.argv[1])
