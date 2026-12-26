#!/usr/bin/env python3
"""The shapes for unreal/Source/FFWorld/Public/FFGrowth.h: turf laid together from scanned tufts,
and our own reeds, heather and dye plants.

    python3 world/unreal/plants.py <folder>      after scans.py; writes <shape>.glb

One piece of turf stands for more than twenty tufts, so a meadow is a few thousand copies instead of a hundred
thousand. Written x north, y up, z east, in metres. Our own plants have one material, Herb: red
at a corner picks a colour of HERBS, green how light it is.
"""
import json
import sys
from pathlib import Path

import numpy as np

import trees
from trees import unit

# The places in HERBS of unreal/Make/land_numbers.py.
DEEP, GREEN, STRAW, BROWN, HEATHER, WELD, WOAD, MADDER, PALE, GOLD, CHAR, STONE = range(12)

# Which tufts, how many, over what radius, and how much smaller they get at the rim.
TURF = {
    "turf_1": ("grass_medium_01", {"mid_b": 9, "small_a": 7, "small_b": 6, "tall_c": 5}, .62),
    "turf_2": ("grass_medium_01", {"mid_b": 11, "small_a": 6, "small_b": 5, "tall_a": 5}, .66),
    "turf_3": ("grass_medium_01", {"mid_b": 6, "mid_c": 4, "small_b": 9, "tall_a": 4, "tall_b": 5}, .60),
    "turf_high_1": ("grass_medium_02", {"d": 3, "e": 7, "c": 7, "a": 4}, .52),
    "turf_high_2": ("grass_medium_02", {"e": 9, "c": 6, "a": 6}, .60),
}


def turf(tufts, many, wide, seed):
    """Several tufts in one shape, tight in the middle and loose at the rim, so that pieces run into each other."""
    rng, parts = np.random.default_rng(seed), []
    names = [name for name, k in many.items() for _ in range(k)]
    rng.shuffle(names)
    for k, name in enumerate(names):
        p, n, uv, i = tufts[name]
        # A sunflower's spacing: even, but in no rows.
        far, turn = wide * np.sqrt((k + .5) / len(names)) * rng.uniform(.85, 1.12), k * 2.39996 + rng.normal(0, .25)
        own, size = rng.uniform(0, 2 * np.pi), rng.uniform(1.0, 1.75) * (1.12 - .35 * far / wide)
        c, s = np.cos(own), np.sin(own)
        turned = np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])
        tilt = rng.normal(0, .10, 2)
        q = p @ turned.T * size
        q[:, 1] += q[:, 0] * tilt[0] + q[:, 2] * tilt[1]
        parts.append((q + [far * np.cos(turn), -.012, far * np.sin(turn)], n @ turned.T, uv, i, np.full(len(p), rng.uniform(.8, 1))))
    first = np.cumsum([0] + [len(part[0]) for part in parts[:-1]])
    shade = np.concatenate([part[4] for part in parts])
    return {"Scan": dict(p=np.concatenate([a[0] for a in parts]), n=unit(np.concatenate([a[1] for a in parts])), uv=np.concatenate([a[2] for a in parts]),
                         i=np.concatenate([a[3] + f for a, f in zip(parts, first)]), c=np.stack([shade, shade, shade, np.ones_like(shade)], 1))}


class Herb:
    """Collects blades, stalks and little lumps."""

    def __init__(self, seed):
        self.rng, self.p, self.n, self.i, self.c, self.count = np.random.default_rng(seed), [], [], [], [], 0

    def add(self, p, n, i, colour, light):
        self.p.append(p); self.n.append(unit(n)); self.i.append(np.asarray(i) + self.count)
        self.c.append(np.stack([np.full(len(p), colour / 11), np.minimum(np.broadcast_to(light, len(p)), 1), np.zeros(len(p)), np.ones(len(p))], 1))
        self.count += len(p)

    def blade(self, foot, turn, tall, wide, bow, colour, light=1.0, bends=5, twist=.5, tip=.05):
        """A long leaf that bows over, with a crease along the middle."""
        t = np.linspace(0, 1, bends + 1)
        out = np.array([np.cos(turn), 0, np.sin(turn)])
        lean = bow * t ** 2.2
        # As long as it is tall: what bows over comes down.
        middle = np.asarray(foot) + np.outer(np.sin(lean) * t * tall, out) + np.outer(np.cos(lean * .9) * t * tall, [0, 1, 0])
        a = turn + np.pi / 2 + twist * t
        side = np.stack([np.cos(a), np.zeros_like(a), np.sin(a)], 1)
        half = wide / 2 * np.maximum(np.minimum(1, (1 - t) * 2.6), tip)[:, None]
        way = unit(np.gradient(middle, axis=0))
        face = unit(np.cross(side, way))
        p = np.concatenate([middle - side * half, middle - face * half * .35, middle + side * half])
        n = np.concatenate([face - side * .5, face, face + side * .5])
        k, r = bends + 1, np.arange(bends)
        tri = [np.stack(q, 1) for o in (0, k) for q in ((r + o, r + o + k, r + o + 1), (r + o + 1, r + o + k, r + o + k + 1))]
        self.add(p, n, np.concatenate(tri), colour, np.tile(light * (.45 + .55 * t), 3))

    def tube(self, points, radius, colour, light=1.0, sides=5):
        points, radius = np.asarray(points, float), np.broadcast_to(radius, len(points))
        way = unit(np.gradient(points, axis=0))
        a = unit(np.cross(way, [.31, .11, .94])); b = np.cross(way, a)
        turn = np.arange(sides) * 2 * np.pi / sides
        ring = a[:, None] * np.cos(turn)[None, :, None] + b[:, None] * np.sin(turn)[None, :, None]
        p = points[:, None] + ring * radius[:, None, None]
        r, s = np.meshgrid(np.arange(len(points) - 1), np.arange(sides), indexing="ij")
        q, e = r * sides + s, r * sides + (s + 1) % sides
        tri = np.concatenate([np.stack([q, e, q + sides], -1).reshape(-1, 3), np.stack([e, e + sides, q + sides], -1).reshape(-1, 3)])
        self.add(p.reshape(-1, 3), ring.reshape(-1, 3), tri, colour, light)

    def lump(self, at, size, colour, light=1.0):
        """Eight faces: a bud or a floret."""
        axes = np.array([[1, 0, 0], [0, 1, 0], [0, 0, 1], [-1, 0, 0], [0, -1, 0], [0, 0, -1]], float)
        turn = self.rng.uniform(0, np.pi)
        c, s = np.cos(turn), np.sin(turn)
        axes = axes @ np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]]).T
        tri = [(0, 1, 2), (2, 1, 3), (3, 1, 5), (5, 1, 0), (2, 4, 0), (3, 4, 2), (5, 4, 3), (0, 4, 5)]
        self.add(np.asarray(at) + axes * size, axes, np.array(tri), colour, light * self.rng.uniform(.6, 1))

    def leaf(self, at, turn, up, long, wide, colour, light=1.0):
        """A small folded leaf: four corners."""
        way = np.array([np.cos(turn) * np.cos(up), np.sin(up), np.sin(turn) * np.cos(up)])
        side = unit(np.cross(way, [0, 1, 0]))
        face = np.cross(side, way)
        at = np.asarray(at)
        p = np.array([at, at + way * long * .45 + side * wide / 2 + face * wide * .15, at + way * long, at + way * long * .45 - side * wide / 2 + face * wide * .15])
        self.add(p, np.array([face, face + side * .4, face, face - side * .4]), np.array([(0, 1, 2), (0, 2, 3)]), colour, light)

    def done(self):
        p, i = np.concatenate(self.p), np.concatenate(self.i)
        return {"Herb": dict(p=p, n=np.concatenate(self.n), uv=p[:, [0, 1]], i=i, c=np.concatenate(self.c))}


def reed(seed, heads=5, blades=46, tall=1.75):
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(blades):
        a, d = rng.uniform(0, 2 * np.pi), .30 * np.sqrt(rng.random())
        dry = rng.random() < .25
        h.blade([d * np.cos(a), -.05, d * np.sin(a)], a + rng.normal(0, .7), tall * rng.uniform(.55, 1.0), rng.uniform(.012, .022), rng.uniform(.15, 1.0) * (1.6 if dry else 1),
                STRAW if dry else GREEN, rng.uniform(.55, 1), 6)
    for k in range(heads):
        a, d, top = rng.uniform(0, 2 * np.pi), .22 * np.sqrt(rng.random()), tall * rng.uniform(.85, 1.12)
        lean = rng.normal(0, .05, 2)
        at = lambda t: np.array([d * np.cos(a) + lean[0] * t * top, t * top, d * np.sin(a) + lean[1] * t * top])
        h.tube([at(0), at(.5), at(1)], [.005, .004, .0025], STRAW, .7, 4)
        long = rng.uniform(.13, .19)
        h.tube([at((top - .12 - long * u) / top) for u in (0, .12, .5, .88, 1)], [.004, .012, .0135, .012, .004], BROWN, rng.uniform(.8, 1.2), 7)
    return h.done()


def heather(seed, sprigs=85, blooming=.75):
    """A cushion of thin sprigs, dark below, with small bells towards the tips."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(sprigs):
        turn, out = k * 2.39996 + rng.normal(0, .3), np.sqrt((k + .5) / sprigs)
        long, lean = rng.uniform(.24, .40) * (1.15 - .35 * out), out * rng.uniform(.7, 1.15)
        way = np.array([np.cos(turn) * np.sin(lean), np.cos(lean), np.sin(turn) * np.sin(lean)])
        foot = np.array([np.cos(turn), 0, np.sin(turn)]) * out * .14
        bow = np.array([0, .06, 0])
        at = lambda t: foot + way * long * t + bow * t * t * out
        h.tube([at(0), at(.5), at(1)], [.004, .003, .0015], BROWN, .7, 3)
        flowers = rng.random() < blooming
        for t in np.linspace(.22, 1, 13):
            for s in range(2):
                a = rng.uniform(0, 2 * np.pi)
                if flowers and t > rng.uniform(.45, .7):
                    h.lump(at(t) + rng.normal(0, .006, 3), rng.uniform(.005, .0085), HEATHER, .55 + .6 * t)
                else:
                    h.leaf(at(t), a, rng.uniform(.2, .9), rng.uniform(.014, .026), .005, DEEP if t < .5 else GREEN, .5 + .5 * t)
    return h.done()


def dyer(seed, kind, stalks=7):
    """The plants of the dyers: weld in tall yellow candles, woad as a blue cloud, madder in red heads."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(stalks):
        a, d = k * 2.39996, .20 * np.sqrt((k + .5) / stalks)
        tall, lean = rng.uniform(.42, .72), rng.normal(0, .10, 2) + [np.cos(a) * .12, np.sin(a) * .12]
        at = lambda t: np.array([d * np.cos(a) + lean[0] * t * t * tall, t * tall, d * np.sin(a) + lean[1] * t * t * tall])
        h.tube([at(t) for t in (0, .35, .7, 1)], [.0045, .004, .003, .002], GREEN, .7, 4)
        for t in np.linspace(.05, .62, 9):
            h.leaf(at(t), rng.uniform(0, 2 * np.pi), rng.uniform(.1, .7), rng.uniform(.07, .13) * (1.1 - t), .020, GREEN, .5 + .5 * t)
        if kind == WELD:
            for t in np.linspace(.55, 1, 34):
                turn = rng.uniform(0, 2 * np.pi)
                h.lump(at(t) + .012 * (1.25 - t) * 2 * np.array([np.cos(turn), 0, np.sin(turn)]), rng.uniform(.006, .010), WELD, .6 + .5 * t)
        elif kind == WOAD:
            for b in range(6):
                turn, start = rng.uniform(0, 2 * np.pi), at(rng.uniform(.62, .92))
                end = start + np.array([np.cos(turn) * .09, rng.uniform(.05, .13), np.sin(turn) * .09])
                h.tube([start, end], [.002, .001], GREEN, .8, 3)
                for f in range(8):
                    h.lump(start + (end - start) * rng.uniform(.5, 1.1) + rng.normal(0, .010, 3), rng.uniform(.006, .011), WOAD, rng.uniform(.7, 1.3))
        else:
            for f in range(30):
                turn, far = rng.uniform(0, 2 * np.pi), .034 * np.sqrt(rng.random())
                h.lump(at(1) + [far * np.cos(turn), .012 - far * .35, far * np.sin(turn)], rng.uniform(.006, .010), MADDER, rng.uniform(.6, 1.2))
    return h.done()


def crop(seed, kind, stems, tall, wide):
    """A handful of a field: barley with its bearded ears, flax in blue flower, poppies, or herbs in purple candles."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(stems):
        a, d, high = k * 2.39996 + rng.normal(0, .3), wide * np.sqrt((k + .5) / stems), tall * rng.uniform(.82, 1.1)
        lean = rng.normal(0, .09, 2) + [np.cos(a) * .06, np.sin(a) * .06]
        at = lambda t: np.array([d * np.cos(a) + lean[0] * t * t * high, t * high, d * np.sin(a) + lean[1] * t * t * high])
        if kind == GOLD:
            h.tube([at(0), at(.55), at(.88)], [.0026, .0022, .0016], STRAW, .75, 3)
            for t in (.25, .5):
                h.blade(at(t), rng.uniform(0, 2 * np.pi), high * .30, .011, rng.uniform(1.0, 1.9), STRAW, .8, 3)
            # The ear nods to one side, and its beard stands off.
            turn = rng.uniform(0, 2 * np.pi)
            nod = np.array([np.cos(turn) * .6, .8, np.sin(turn) * .6])
            ear = [at(.88) + nod * long for long in (0, .035, .075)]
            h.tube(ear, [.004, .0085, .003], GOLD, rng.uniform(.8, 1), 5)
            for b in range(5):
                h.leaf(ear[1] - nod * .02, turn + b * 1.257, 1.0, .15, .0035, GOLD, 1)
        elif kind == WOAD:
            h.tube([at(0), at(.5), at(1)], [.0020, .0016, .0010], GREEN, .8, 3)
            for t in np.linspace(.15, .85, 6):
                h.leaf(at(t), rng.uniform(0, 2 * np.pi), .9, .035, .006, GREEN, .5 + .5 * t)
            for t in (1, .93):
                for petal in range(5):
                    h.leaf(at(t), petal * 1.257 + k + t, .35, .025, .024, WOAD, rng.uniform(.8, 1))
        elif kind == MADDER:
            h.tube([at(0), at(.6), at(1)], [.0026, .0022, .0018], GREEN, .8, 3)
            for b in range(5):
                h.leaf(at(.04 + .05 * b), rng.uniform(0, 2 * np.pi), rng.uniform(.3, .9), rng.uniform(.10, .17), .028, GREEN, .6)
            if rng.random() < .75:
                for petal in range(6):
                    h.leaf(at(1), petal * 1.047 + k, .55, .050, .062, MADDER, rng.uniform(.75, 1))
                h.lump(at(1) + [0, .008, 0], .008, DEEP, .5)
            else:
                h.lump(at(1), .013, GREEN, .9)              # still a bud, or gone to seed
        else:
            h.tube([at(0), at(.5), at(1)], [.0030, .0024, .0014], GREEN, .7, 3)
            for t in np.linspace(.08, .55, 7):
                h.leaf(at(t), rng.uniform(0, 2 * np.pi), rng.uniform(.2, .8), rng.uniform(.04, .08), .018, GREEN, .55 + .5 * t)
            for t in np.linspace(.55, 1, 14):
                turn = rng.uniform(0, 2 * np.pi)
                h.lump(at(t) + .009 * (1.3 - t) * np.array([np.cos(turn), 0, np.sin(turn)]) * 2, rng.uniform(.006, .009), kind, .6 + .4 * t)
    return h.done()


def antler(seed):
    """Dropped by a stag: it lies on its tips, about 70 cm long."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    t = np.linspace(0, 1, 25)
    beam = np.stack([.62 * t, .035 + .17 * np.sin(t * np.pi) * (1 - .3 * t), .22 * t * t], 1)
    h.tube(beam, .021 * (1.05 - .8 * t) * (1 + rng.normal(0, .05, 25)), PALE, np.repeat(np.linspace(.35, .85, 25), 14) * rng.uniform(.8, 1, 350), 14)
    h.lump(beam[0], .034, STRAW, .8)
    u = np.linspace(0, 1, 9)
    for at, long, up in ((3, .20, -.1), (9, .22, .9), (15, .19, 1.1), (21, .13, .7)):
        way = np.array([.45, up, -.75]) * long * rng.uniform(.9, 1.1)
        h.tube(beam[at] + np.outer(u, way) * [1.1, 1, .8] + np.outer(u ** 2, [0, .035, 0]) + np.outer(np.sin(u * np.pi), way[[2, 1, 0]] * [-.12, 0, .12]),
               .0145 * (1 - u) ** .6 + .0012, PALE, np.repeat(np.linspace(.5, 1, 9), 10), 10)
    return h.done()


def wool(seed, locks=64):
    """What sheep leave behind in the grass: a loose tuft of curls."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(locks):
        a, d = k * 2.39996, .085 * np.sqrt((k + .5) / locks)
        foot = np.array([d * np.cos(a), .012 + .045 * (1 - d / .09), d * np.sin(a)])
        turn, t = rng.uniform(0, 2 * np.pi), np.linspace(0, 1, 6)
        curl = np.stack([np.cos(turn + 5 * t) * .026, .026 * np.sin(4 * t + turn), np.sin(turn + 5 * t) * .026], 1) + np.outer(t, [np.cos(a) * .03, -.012, np.sin(a) * .03])
        h.tube(foot + curl, .0050 * (1.1 - .7 * t), PALE, rng.uniform(.75, 1), 4)
    return h.done()


def silk(seed, twigs=26):
    """A low mulberry bush: broad leaves, and pale gold cocoons spun between them."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(twigs):
        turn, out = k * 2.39996, np.sqrt((k + .5) / twigs)
        lean, long = out * rng.uniform(.6, .95), rng.uniform(.8, 1.25)
        way = np.array([np.cos(turn) * np.sin(lean), np.cos(lean), np.sin(turn) * np.sin(lean)])
        at = lambda t: way * long * t + np.array([np.cos(turn), 0, np.sin(turn)]) * .06 + [0, .10 * t * (1 - t), 0]
        h.tube([at(0), at(.5), at(1)], [.011, .007, .003], BROWN, .9, 4)
        for t in np.linspace(.25, 1, 11):
            h.leaf(at(t), rng.uniform(0, 2 * np.pi), rng.uniform(-.5, .5), rng.uniform(.10, .15), .085, GREEN, .45 + .55 * t * out)
        for t in rng.uniform(.4, .98, 3):
            a = rng.uniform(0, 2 * np.pi)
            side = np.array([np.cos(a), .2, np.sin(a)]) * .022
            h.tube([at(t) + side * .6 + way * k_ for k_ in (-.020, -.012, .004, .020)], [.002, .012, .013, .002], GOLD if rng.random() < .6 else PALE, 1, 6)
    return h.done()


def straw(seed, stalks=38):
    """Lost from a load: stalks that lie every way."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(stalks):
        at, turn = np.array([*rng.normal(0, .16, 1), rng.uniform(.004, .03), *rng.normal(0, .16, 1)]), rng.uniform(0, np.pi)
        way = np.array([np.cos(turn), rng.uniform(-.02, .05), np.sin(turn)]) * rng.uniform(.10, .26)
        h.tube([at - way / 2, at + way / 2], [.0035, .0025], STRAW if rng.random() < .7 else GOLD, rng.uniform(.6, 1), 3)
    return h.done()


def mushroom(seed, many=6):
    """Toadstools: a stem that swells at the foot, a domed cap with a thin rim, its gills pale below."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(many):
        a, d, high = k * 2.39996, .09 * np.sqrt((k + .5) / many), rng.uniform(.035, .09)
        foot = np.array([d * np.cos(a), 0, d * np.sin(a)])
        top = foot + [rng.normal(0, .012), high, rng.normal(0, .012)]
        t = np.linspace(0, 1, 6)
        h.tube(foot + t[:, None] * (top - foot) + np.sin(t * np.pi)[:, None] * rng.normal(0, .004, 3) * [1, 0, 1], np.array([.0095, .0085, .0068, .0062, .0062, .0066]), PALE, .75, 10)
        wide, red = high * rng.uniform(.40, .62), rng.random() < .35
        up = np.array([0, .10, .24, .38, .50, .57, .60])
        cap = np.array([1, .985, .90, .72, .46, .22, .01])
        h.tube(top + np.outer(up * wide, [0, 1, 0]) - [0, .004, 0], cap * wide, MADDER if red else BROWN, rng.uniform(1.2, 1.6), 20)
        # Its skin turns upwards from the rim to the crown, darker in the middle.
        r = np.repeat(np.arange(7), 20)
        h.n[-1] = unit(h.n[-1] * (1 - up[r] / .62)[:, None] + np.array([0, 1, 0]) * (.15 + up[r] * 2.2)[:, None])
        h.c[-1][:, 1] = np.minimum(h.c[-1][:, 1] * (1.15 - .5 * up[r] / .6), 1)
        h.tube([top - [0, .004, 0], top + [0, wide * .10, 0]], [wide * .985, .006], PALE, .55, 20)
        if red:
            for j in range(9):
                b, e = rng.uniform(0, 6.28), rng.uniform(.1, .85)
                h.lump(top + [np.cos(b) * e * wide, wide * .60 * (1 - e ** 2.4) - .003, np.sin(b) * e * wide], .0032, PALE, 1)
    return h.done()


def daisy(seed, many=14):
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(many):
        a, d, high = k * 2.39996, .22 * np.sqrt((k + .5) / many), rng.uniform(.07, .17)
        foot = np.array([d * np.cos(a), 0, d * np.sin(a)])
        top = foot + [rng.normal(0, .02), high, rng.normal(0, .02)]
        h.tube([foot, top], [.0022, .0016], GREEN, .8, 3)
        kind = PALE if rng.random() < .65 else WELD
        for petal in range(7):
            h.leaf(top, petal * .898 + k, .15, .022, .012, kind, 1)
        h.lump(top + [0, .004, 0], .006, GOLD, 1)
    return h.done()


def rough(h, rng, by, mottle=.45):
    """Makes the part added last uneven in shape and in colour, as bark and earth are."""
    h.p[-1] = h.p[-1] + rng.normal(0, by, h.p[-1].shape)
    h.c[-1][:, 1] *= rng.uniform(1 - mottle, 1, len(h.p[-1]))


def bones(seed):
    """What a wolf has left of a deer: ribs on a spine, the skull a little way off, long bones strewn."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    spine = np.array([[x, .05 + .03 * np.sin(x * 4), .03 * np.sin(x * 6)] for x in np.linspace(-.35, .35, 12)])
    h.tube(spine, .022, PALE, .9, 12)
    for k in range(1, 11, 2):
        h.lump(spine[k] + [0, .015, 0], .030, PALE, .9)
        for s in (-1, 1):
            tall = rng.uniform(.16, .27) * (1 if s > 0 else .6)
            rib = [spine[k] + [.05 * u * u, tall * np.sin(u * 2.3), s * .17 * np.sin(u * 1.8)] for u in np.linspace(0, 1, 7)]
            h.tube(rib, np.linspace(.011, .005, 7), PALE, rng.uniform(.75, 1), 9)
    skull = np.array([.62, .07, .24])
    h.tube([skull, skull + [.07, .012, .02], skull + [.17, -.025, .05], skull + [.25, -.04, .07]], [.055, .085, .036, .018], PALE, 1.0, 16)
    for s in (-1, 1):
        h.lump(skull + [.09, .065, .02 + s * .045], .022, CHAR, .6)
    for k in range(6):
        at, turn = np.array([rng.normal(0, .5), .022, rng.normal(0, .4)]), rng.uniform(0, np.pi)
        way = np.array([np.cos(turn), 0, np.sin(turn)]) * rng.uniform(.12, .30)
        h.tube([at - way / 2, at + way / 2], .012, PALE, rng.uniform(.7, 1), 10)
        for end in (at - way / 2, at + way / 2):
            h.lump(end, .027, PALE, .9)
    # weathered: stained and uneven
    for k in range(len(h.c)):
        h.c[k][:, 1] *= rng.uniform(.45, .75)
    return h.done()


def feathers(seed, many=16):
    """Where a fox took a bird."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(many):
        at, turn = np.array([rng.normal(0, .18), rng.uniform(.012, .045), rng.normal(0, .18)]), rng.uniform(0, 2 * np.pi)
        long, colour = rng.uniform(.07, .17), PALE if rng.random() < .45 else (CHAR if rng.random() < .3 else STONE)
        up = rng.uniform(-.05, .25)
        h.leaf(at, turn, up, long, long * .22, colour, 1)
        h.tube([at - np.array([np.cos(turn), 0, np.sin(turn)]) * long * .2, at + np.array([np.cos(turn), np.sin(up), np.sin(turn)]) * long * .8], .0022, PALE, .9, 3)
    return h.done()


def nest(seed, eggs=4):
    """A bird that nests on the ground: a ring of dry stalks, and what it sits on."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(340):
        a, r, y = rng.uniform(0, 2 * np.pi), rng.uniform(.11, .19), rng.uniform(.005, .085)
        arc = [[np.cos(a + u) * (r + rng.normal(0, .012)), y + rng.normal(0, .01), np.sin(a + u) * (r + rng.normal(0, .012))] for u in (0, .45, .9)]
        h.tube(arc, .0045, STRAW if rng.random() < .6 else BROWN, rng.uniform(.6, 1), 3)
    for k in range(eggs):
        a = k * 2 * np.pi / eggs
        at = np.array([np.cos(a) * .045, .035, np.sin(a) * .045])
        h.tube([at + [u, 0, u * .3] for u in (-.033, -.022, 0, .022, .033)], [.003, .020, .026, .019, .003], PALE, 1.0, 7)
    return h.done()


def box(h, at, size, turn, colour, light=1.0, tip=0.0):
    """A sawn or forged bar: `size` long, high and wide, turned about the upright, `tip` raising its far end."""
    x = np.array([np.cos(turn) * np.cos(tip), np.sin(tip), np.sin(turn) * np.cos(tip)])
    z = np.array([-np.sin(turn), 0, np.cos(turn)])
    axes = [x * size[0] / 2, np.cross(z, x) * size[1] / 2, z * size[2] / 2]
    for k in range(3):
        for s in (1, -1):
            a, b = axes[(k + 1) % 3], axes[(k + 2) % 3]
            if s < 0:
                a, b = b, a
            mid = np.asarray(at, float) + s * axes[k]
            h.add(np.array([mid - a - b, mid + a - b, mid + a + b, mid - a + b]), np.tile(s * axes[k], (4, 1)), [(0, 1, 2), (0, 2, 3)],
                  colour, light * h.rng.uniform(.85, 1))


def ring(h, at, wide, thick, colour, light=1.0, round_=28, from_=0, to=2 * np.pi, sides=6):
    a = np.linspace(from_, to, round_)
    h.tube(np.asarray(at, float) + np.stack([np.cos(a) * wide, np.zeros(round_), np.sin(a) * wide], 1), thick, colour, light, sides)


def hoofprints(seed, steps=7):
    """A horse led across soft earth: each shoe has left its rim."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(steps):
        x, z = (k - steps / 2) * .42 + rng.normal(0, .03), (.13 if k % 2 else -.13) + rng.normal(0, .02)
        ring(h, [x, -.006, z], .062, .012, BROWN, .35, 12, .7, 2 * np.pi - .7, 5)
        h.tube([[x, -.008, z], [x, .003, z]], [.05, .001], BROWN, .25, 9)
    return h.done()


def rut(seed, long=1.3, apart=.62):
    """Two wheel furrows a cart's width apart, along x: flat ragged bands of wet soil, clods and stones beside them."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    x = np.linspace(-long / 2, long / 2, 7)
    for side in (-apart, apart):
        middle = side + rng.normal(0, .014, 7)
        left, right = (np.stack([x, np.full(7, .004), middle + s * rng.uniform(.045, .085, 7)], 1) for s in (-1, 1))
        for k in range(6):
            h.add(np.array([left[k], left[k + 1], right[k + 1], right[k]]), np.tile([0, 1, 0], (4, 1)), [(0, 2, 1), (0, 3, 2)],
                  BROWN, rng.uniform(.32, .46))
        for _ in range(26):
            h.lump([rng.uniform(-long / 2, long / 2), -.006, side + rng.choice((-1, 1)) * rng.uniform(.07, .2)],
                   rng.uniform(.012, .032), BROWN if rng.random() < .75 else STONE, rng.uniform(.3, .6))
    return h.done()


def pool(seed, rings=5, round_=30, of="Tar"):
    """A pool of tar or water about a metre across from its middle: its skin dips under the ground at the rim, which draws the shore."""
    rng = np.random.default_rng(seed)
    a = np.arange(round_) * 2 * np.pi / round_
    edge = 1 + sum(much * np.cos(k * a + rng.uniform(0, 6.3)) for k, much in ((2, .24), (3, .13), (5, .06)))
    t = np.linspace(0, 1, rings + 1)[1:]
    up = .030 - .075 * t ** 5
    ring = np.stack([np.cos(a) * edge, np.zeros(round_), np.sin(a) * edge], 1)
    p = np.concatenate([[[0, .03, 0]], *(ring * far + [0, high, 0] for far, high in zip(t, up))])
    here, next_ = np.arange(round_), (np.arange(round_) + 1) % round_
    tri = [np.stack([here * 0, 1 + next_, 1 + here], 1)]
    for k in range(rings - 1):
        one, two = 1 + k * round_, 1 + (k + 1) * round_
        tri += [np.stack([one + here, one + next_, two + here], 1), np.stack([one + next_, two + next_, two + here], 1)]
    n = trees.unit(np.concatenate([[[0, 1, 0]], *(ring * [1, 0, 1] * .30 * far ** 4 + [0, 1, 0] for far in t)]))
    return {of: dict(p=p, n=n, uv=p[:, [0, 2]], i=np.concatenate(tri), c=np.ones((len(p), 4)))}


def flyers(kind, colours):
    """Small animals of the air, all around the foot of the shape: breeze.py takes each along its way. Blue tells them apart,
    alpha the left wing (0), the body (a half) and the right wing (1). Four specks far out, alpha a quarter, make the shape as
    wide as its animals fly, or it would be left out while they are still seen."""
    h, tags = Herb(7), []
    long, wings = {"Butterfly": (.022, [(.012, .034, .040), (-.012, .028, .030)]), "Dragonfly": (.062, [(.012, .055, .012), (-.002, .050, .013)]), "Firefly": (.011, [])}[kind]
    for k, colour in enumerate(colours):
        first = h.count
        h.tube([[-long * .7, 0, 0], [0, .001, 0], [long * .4, 0, 0]], [.0012, .0026, .0018] if kind != "Firefly" else [.003, .007, .003], CHAR if kind == "Butterfly" else colour, .8, 4)
        tags += [(k / 4 + .05, .5)] * (h.count - first)
        for side in (-1, 1):
            for ahead, far, broad in wings:
                at = np.array([[ahead + broad * .2, 0, 0], [ahead + broad * .75, 0, side * far * .85], [ahead - broad * .1, 0, side * far], [ahead - broad * .5, 0, side * far * .55], [ahead - broad * .35, 0, 0]])
                h.add(at, np.tile([0., 1, 0], (5, 1)), np.array([(0, 1, 2), (0, 2, 3), (0, 3, 4)]), colour if kind == "Butterfly" else PALE, np.array([.6, .85, 1, 1, .7]))
                tags += [(k / 4 + .05, 0. if side < 0 else 1.)] * 5
    for at in ([-2, 0, -2], [2, 0, 2], [-2, 1.4, 2], [2, 1.4, -2]):
        h.add(np.asarray(at, float) + [[0, 0, 0], [.0005, 0, 0], [0, 0, .0005]], np.tile([0., 1, 0], (3, 1)), np.array([(0, 1, 2)]), CHAR, 1)
        tags += [(0., .25)] * 3
    part = h.done()["Herb"]
    part["c"][:, 2:] = tags
    return {kind: part}


OWN = {
    "reed_1": lambda: reed(3), "reed_2": lambda: reed(4, 2, 58, 1.45), "heather_1": lambda: heather(5), "heather_2": lambda: heather(6, 105, .5),
    "weld": lambda: dyer(7, WELD), "woad": lambda: dyer(8, WOAD), "madder": lambda: dyer(9, MADDER),
    "tar_1": lambda: pool(21), "tar_2": lambda: pool(22), "spring_1": lambda: pool(23, of="Well"), "spring_2": lambda: pool(24, of="Well"),
    "barley_1": lambda: crop(31, GOLD, 26, .85, .30), "barley_2": lambda: crop(32, GOLD, 22, .92, .32),
    "flax_1": lambda: crop(33, WOAD, 26, .62, .30), "flax_2": lambda: crop(34, WOAD, 22, .70, .32),
    "poppy_1": lambda: crop(35, MADDER, 14, .58, .26), "poppy_2": lambda: crop(36, MADDER, 12, .66, .28),
    "herbs_1": lambda: crop(37, HEATHER, 16, .42, .20), "herbs_2": lambda: crop(38, WELD, 10, .34, .18), "herbs_3": lambda: crop(39, PALE, 13, .38, .20),
    "antler_1": lambda: antler(41), "antler_2": lambda: antler(42), "wool_1": lambda: wool(43), "wool_2": lambda: wool(44, 48),
    "silk_1": lambda: silk(45), "silk_2": lambda: silk(46, 20),
    "straw_1": lambda: straw(53), "straw_2": lambda: straw(54, 26),
    "mushroom_1": lambda: mushroom(57), "mushroom_2": lambda: mushroom(58, 4),
    "daisy_1": lambda: daisy(59), "daisy_2": lambda: daisy(60, 9),
    "bones": lambda: bones(73), "feathers_1": lambda: feathers(74), "feathers_2": lambda: feathers(75, 9), "nest": lambda: nest(76),
    "hoofprints": lambda: hoofprints(101),
    "rut_1": lambda: rut(105), "rut_2": lambda: rut(106),
    "butterfly_1": lambda: flyers("Butterfly", [PALE, WELD, PALE]), "butterfly_2": lambda: flyers("Butterfly", [WOAD, GOLD]),
    "dragonfly": lambda: flyers("Dragonfly", [WOAD, GREEN]), "firefly": lambda: flyers("Firefly", [WELD] * 4),
}

# The old trunk lies on three points of its own shape at this roll and this rise.
LIES = (.714, .114)

SMALL_ROCKS = [f"rock_moss_set_02_rock{k:02}" for k in range(7, 14)]
FLAT_ROCKS = [f"rock_moss_set_02_rock{k:02}" for k in (7, 8, 9, 10, 12)]
# For each plant of FFGrowth.h its shapes. What isn't made here comes from a scan or from trees.py.
SHAPES = {
    "turf": ["turf_1", "turf_2", "turf_3"], "turf_high": ["turf_high_1", "turf_high_2"], "fern": [f"fern_02_{k}" for k in "abcd"],
    "nettle": ["nettle_plant_tall_a", "nettle_plant_tall_b", "nettle_plant_medium_a"], "celandine": [f"celandine_01_{k}" for k in "abcde"],
    "blossom": ["weld", "woad", "weld", "madder"], "heather": ["heather_1", "heather_2"], "reed": ["reed_1", "reed_2"], "shrub": ["shrub_02_a", "shrub_02_c", "shrub_02_d"],
    "sapling": ["young_fir_1", "young_fir_2"], "hazel": ["hazel_1", "hazel_2"], "bramble": ["bramble_1", "bramble_2"], "young_tree": ["young_oak", "young_birch", "young_oak"], "pebble": SMALL_ROCKS, "rock": SMALL_ROCKS, "crag": [f"rock_moss_set_01_rock{k:02}" for k in range(1, 7)],
    "branches": [f"dry_branches_medium_01_{k}" for k in "abc"], "log": ["log"], "tar": ["tar_1", "tar_2"], "stump": ["tree_stump_01"],
    # Only in fields, on pastures and at springs.
    "barley": ["barley_1", "barley_2"], "flax": ["flax_1", "flax_2"], "herbs": ["herbs_1", "herbs_2", "herbs_3"], "poppy": ["poppy_1", "poppy_2"],
    "woad": ["woad"], "madder": ["madder"], "antler": ["antler_1", "antler_2"], "wool": ["wool_1", "wool_2"], "silk": ["silk_1", "silk_2"],
    "tuft": ["turf_1", "turf_2"], "grit": SMALL_ROCKS, "straw": ["straw_1", "straw_2"], "chips": ["chips_1", "chips_2"],
    "mushroom": ["mushroom_1", "mushroom_2"], "daisy": ["daisy_1", "daisy_2"],
    "camp": ["camp"], "millstone": ["millstone"], "planks": ["planks"],
    "stones": FLAT_ROCKS, "roots": ["roots_1", "roots_2"], "deadwood": [f"dry_branches_medium_01_{k}" for k in "bc"], "molehill": ["molehills_1", "molehills_2"],
    "weed": ["turf_high_1", "turf_high_2"],
    "wheel": ["wheel"], "sacks": ["sacks_1", "sacks_2"], "crate": ["crate_1", "crate_2"], "woodpile": ["woodpile_1", "woodpile_2"], "chopping": ["chopping"], "bucket": ["bucket_1", "bucket_2"], "rope": ["rope"], "staves": ["staves_1", "staves_2"], "scrap": ["scrap_1", "scrap_2"], "embers": ["embers"], "hoofprints": ["hoofprints"], "litter": ["litter_1", "litter_2"],
    "anthill": ["anthill"], "burrow": ["burrow"], "bones": ["bones"], "feathers": ["feathers_1", "feathers_2"], "nest": ["nest"],
    "rut": ["rut_1", "rut_2"], "spring": ["spring_1", "spring_2"], "spring_reed": ["reed_1", "reed_2"], "seep": ["tar_1", "tar_2"],
    "butterfly": ["butterfly_1", "butterfly_2"], "dragonfly": ["dragonfly"], "firefly": ["firefly"],
}


def log(part):
    """The fallen trunk as it comes to rest, so that it only has to follow the slope."""
    p, n, uv, i = part
    (roll, up), (long, rise) = ((np.cos(t), np.sin(t)) for t in LIES[:2])
    # First along its length, about north; then it rolls about east; as patch.py lays it.
    turn = np.array([[roll, -up, 0], [up, roll, 0], [0, 0, 1]]) @ np.array([[1, 0, 0], [0, long, -rise], [0, rise, long]])
    p, n = p @ turn.T, n @ turn.T
    low = np.sort(p[:, 1])[len(p) // 200]
    return {"Scan": dict(p=p - [p[:, 0].mean(), low + .10, p[:, 2].mean()], n=n, uv=uv, i=i, c=np.ones((len(p), 4)))}


def ledge(part, seed, high=.31):
    """A rock pressed flat, with ore along its cracks: red at a corner says how much."""
    p, n, uv, i = part
    q = p * 2.1 + seed
    # Thin sheets through the rock where two soft fields cross zero, wider in some places than in others.
    near = np.minimum(abs(trees.wobble(q, seed)), abs(trees.wobble(q * 1.7, seed + 1)) * 1.3)
    much = np.clip(1.5 - near / (.035 + .065 * np.clip(trees.wobble(p, seed + 2) + .5, 0, 1)), 0, 1)
    p, n = p * [1.15, high / p[:, 1].max(), 1.15], unit(n * [1, 1.8, 1])
    return {"Ore": dict(p=p, n=n, uv=uv, i=i, c=np.stack([much, np.ones(len(p)), np.ones(len(p)), np.ones(len(p))], 1))}


def main(to, scanned):
    """`scanned(name)` gives the parts of a scan. Returns {shape: (triangles, scan or None)}."""
    made = {}
    for k, (name, (scan, many, wide)) in enumerate(TURF.items()):
        tufts = {part[len(scan) + 1:]: value for part, value in scanned(scan).items()}
        made[name] = trees.write(turf(tufts, many, wide, 40 + k), to / f"{name}.glb"), scan
    for name, make in OWN.items():
        made[name] = trees.write(make(), to / f"{name}.glb"), None
    made["log"] = trees.write(log(scanned("dead_tree_trunk_02")["dead_tree_trunk_02"]), to / "log.glb"), "dead_tree_trunk_02"
    rocks = scanned("rock_moss_set_02")
    for k, name in enumerate(("rock07", "rock12", "rock10"), 1):
        made[f"ore_{k}"] = trees.write(ledge(rocks[f"rock_moss_set_02_{name}"], 50 + k), to / f"ore_{k}.glb"), "rock_moss_set_02"
    return made


if __name__ == "__main__":
    import brook_files
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    print(json.dumps(main(folder, brook_files.scanned)))
