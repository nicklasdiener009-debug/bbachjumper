#!/usr/bin/env python3
"""The plants for unreal/Source/FFWorld/Public/FFGrowth.h: turf, ferns, reeds, heather, dye plants and what flies about them.

    python3 world/unreal/plants.py <folder>      writes <shape>.glb

One piece of turf stands for more than twenty tufts, so a meadow is a few thousand copies instead of a hundred
thousand. Written x north, y up, z east, in metres. Turf has the material Grass, all others Herb: red
at a corner picks a colour of HERBS, green how light it is.
"""
import json
import sys
from pathlib import Path

import numpy as np

import rocks
import trees
import undergrowth
from trees import unit

# The places in HERBS of unreal/Make/land_numbers.py.
DEEP, GREEN, STRAW, BROWN, HEATHER, WELD, WOAD, MADDER, PALE, GOLD, CHAR, STONE = range(12)



def turf(seed, blades, wide, tall, broad, heads=0):
    """A piece of meadow: soft broad blades, tight in the middle and loose at the rim, so that pieces run into each other.
    Red at a corner is how light a blade is, green how far it has gone to straw."""
    rng = np.random.default_rng(seed)
    k = np.arange(blades)
    # A sunflower's spacing: even, but in no rows; and then drawn together in tufts.
    far, a = wide * np.sqrt((k + .5) / blades) * rng.uniform(.8, 1.15, blades), k * 2.39996 + rng.normal(0, .3, blades)
    foot = np.stack([far * np.cos(a), far * np.sin(a)], 1)
    tufts = rng.normal(0, wide * .52, (blades // 14, 2))
    near = tufts[np.argmin(((foot[:, None] - tufts) ** 2).sum(-1), 1)]
    foot += (near - foot) * rng.uniform(.1, .6, (blades, 1))
    away = foot - near
    turn = np.arctan2(away[:, 1], away[:, 0]) + rng.normal(0, .8, blades)
    high = rng.uniform(*tall, blades) * (1.1 - .35 * np.hypot(*foot.T) / wide)
    lean = rng.uniform(.25, 1.15, blades)
    t = np.array([0, .3, .6, .85, 1.0])
    out = np.stack([np.cos(turn), np.sin(turn)], 1)
    twist = turn[:, None] + np.pi / 2 + rng.uniform(-.9, .9, (blades, 1)) * t
    half = broad * rng.uniform(.7, 1.25, (blades, 1)) / 2 * np.array([.75, 1, .85, .5])
    along = lean[:, None] * t ** 1.8
    middle = np.concatenate([foot[:, None] + out[:, None] * (high[:, None] * t * np.sin(along))[..., None], (high[:, None] * t * np.cos(along * .9))[..., None]], -1)[..., [0, 2, 1]]
    middle[..., 1] -= .015 * (1 - t)
    side = np.stack([np.cos(twist), 0 * twist, np.sin(twist)], -1)[:, :4] * half[..., None]
    p = np.concatenate([middle[:, :4] - side, middle[:, :4] + side, middle[:, 4:]], 1)
    n = unit(np.concatenate([out, np.full((blades, 1), 1.5)], 1)[:, [0, 2, 1]])
    tri = np.array([q for r in range(3) for q in ((r, r + 4, r + 1), (r + 1, r + 4, r + 5))] + [(3, 7, 8)])
    light = rng.uniform(.80, 1.12, blades)
    dry = np.where(rng.random(blades) < .10, rng.uniform(.3, .8, blades), 0)
    parts = [(p.reshape(-1, 3), np.repeat(n, 9, 0), (tri + 9 * k[:, None, None]).reshape(-1, 3), np.repeat(np.stack([light, dry], 1), 9, 0))]
    for q in rng.choice(blades, heads, replace=False):
        # A stalk above the others with a slender head.
        top, bow = tall[1] * rng.uniform(1.0, 1.3), rng.uniform(.05, .28)
        at = lambda u: np.array([foot[q, 0] + out[q, 0] * bow * top * u ** 2, top * u, foot[q, 1] + out[q, 1] * bow * top * u ** 2])
        u = np.array([0, .4, .74, .82, .92, 1])
        body, normal, faces = undergrowth.stem(np.array([at(v) for v in u]), np.array([0.0013, .0011, .0009, .0011, .0009, .0003]))
        parts.append((body, normal, faces, np.tile([1.0, 0], (len(body), 1)) + np.repeat(np.clip((u - .3) * 1.4, 0, .85), 3)[:, None] * [0, 1]))
        # Its grains sit left and right in two rows, each a slip with a pointed end.
        v, own = np.linspace(.76, .99, 16), rng.uniform(0, 6.3)
        across = np.where(np.arange(16) % 2, 1, -1)[:, None] * np.array([np.cos(own), 0, np.sin(own)])
        base = np.array([at(x) for x in v])
        long = .024 * (1.15 - .5 * np.linspace(0, 1, 16))[:, None]
        grain = np.stack([base, base + across * .0042 + [0, .35, 0] * long, base + across * .0034 + [0, 1, 0] * long], 1).reshape(-1, 3)
        parts.append((grain, np.tile([0., 1, 0], (48, 1)), np.arange(48).reshape(-1, 3), np.tile([1.0, .72], (48, 1))))
    first = np.cumsum([0] + [len(part[0]) for part in parts[:-1]])
    p = np.concatenate([part[0] for part in parts])
    c = np.concatenate([part[3] for part in parts])
    c[:, 0] *= .8
    return {"Grass": dict(p=p, n=np.concatenate([part[1] for part in parts]), uv=p[:, [0, 1]], i=np.concatenate([part[2] + f for part, f in zip(parts, first)]),
                          c=np.concatenate([c, np.tile([0., 1], (len(p), 1))], 1))}


def turf_small(seed, tufts, wide, tall, broad):
    """The same piece of meadow for an eye a hand above the ground: single blades with a crease and a point, a few to a
    tuft, and room for a small body between the tufts. No more triangles than `turf`."""
    rng = np.random.default_rng(seed)
    k = np.arange(tufts)
    far, a = wide * np.sqrt((k + .5) / tufts), k * 2.39996 + rng.normal(0, .25, tufts)
    many = rng.integers(3, 7, tufts)
    foot = np.repeat(np.stack([far * np.cos(a), far * np.sin(a)], 1), many, 0)
    blades = len(foot)
    turn = np.concatenate([np.arange(n) * 2 * np.pi / n for n in many]) + rng.normal(0, .5, blades)
    out = np.stack([np.cos(turn), np.sin(turn)], 1)
    foot = foot + out * rng.uniform(.004, .016, (blades, 1))
    high = rng.uniform(*tall, blades) * np.repeat(rng.uniform(.75, 1.15, tufts), many)
    t = np.linspace(0, 1, 9)
    lean = rng.uniform(.2, 1.25, blades)[:, None] * t ** 1.9
    middle = np.concatenate([foot[:, None] + out[:, None] * (high[:, None] * t * np.sin(lean))[..., None], (high[:, None] * t * np.cos(lean * .9))[..., None]], -1)[..., [0, 2, 1]]
    middle[..., 1] -= .012 * (1 - t)
    twist = turn[:, None] + np.pi / 2 + rng.uniform(-.8, .8, (blades, 1)) * t
    side = np.stack([np.cos(twist), 0 * twist, np.sin(twist)], -1)
    half = broad * rng.uniform(.75, 1.25, (blades, 1)) / 2 * np.minimum(.62 + 1.3 * t, 1) * np.minimum((1 - t) * 2.2, 1)
    way = unit(np.gradient(middle, axis=1))
    face = unit(np.cross(side, way))
    p = np.stack([middle - side * half[..., None], middle - face * half[..., None] * .45, middle + side * half[..., None]], 2)
    # Softer than the blade really is, or the meadow glitters; but the crease shows.
    n = unit(np.stack([face - side * .45, face, face + side * .45], 2) * np.sign(face[..., 1:2] + 1e-9)[:, :, None] + [0, .9, 0])
    j, r = np.meshgrid(np.arange(2), np.arange(8))
    q = (r * 3 + j).ravel()
    tri = np.concatenate([np.stack([q, q + 1, q + 3], 1), np.stack([q + 1, q + 4, q + 3], 1)])
    light = (rng.uniform(.70, 1.0, blades)[:, None] * (.62 + .38 * t)).repeat(3, 1)
    dry = np.where(rng.random(blades) < .12, rng.uniform(.3, .8, blades), 0)[:, None] + .35 * np.maximum(t - .85, 0) / .15 * (rng.random((blades, 1)) < .4)
    p = p.reshape(-1, 3)
    c = np.stack([light.ravel(), np.minimum(dry, 1).repeat(3, 1).ravel(), np.zeros(len(p)), np.ones(len(p))], 1)
    return {"Grass": dict(p=p, n=n.reshape(-1, 3), uv=p[:, [0, 1]], i=(tri + 27 * np.arange(blades)[:, None, None]).reshape(-1, 3), c=c)}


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


def fern(seed, fronds, long):
    """Fronds in a ring that rise and bow over, each with its feathers, the longest a third of the way out."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(fronds):
        turn, reach = k * 2 * np.pi / fronds + rng.normal(0, .16), long * rng.uniform(.75, 1.1)
        out, bow = np.array([np.cos(turn), 0, np.sin(turn)]), rng.uniform(.75, 1.05)
        side = np.array([-out[2], 0, out[0]])
        at = lambda t: out * reach * t * (.55 + .45 * t) + np.array([0, reach * (1.15 * t - bow * t * t), 0])
        light = rng.uniform(.75, 1)
        h.tube([at(t) for t in (0, .3, .6, 1)], [.005, .004, .003, .001], GREEN, .6, 3)
        for t in np.linspace(.14, .985, 19):
            wide = reach * .30 * np.clip(t / .32, .25, 1) ** .8 * (1.04 - t) ** .75 * 1.25
            for s in (-1, 1):
                # Each feather leans towards the tip and hangs a little.
                way = unit((side * s + out * .45 - np.array([0, .30, 0]))[None])[0]
                face = unit(np.cross(way, out * s)[None])[0]
                face = unit((face * np.sign(face[1]) + np.array([0, .9, 0]))[None])[0]
                foot, across = at(t), out * reach * .029
                p = np.array([foot - across * .8, foot + across * .8, foot + way * wide * .55 + across * .9, foot + way * wide, foot + way * wide * .55 - across * .7])
                tri = np.array([(0, 1, 2), (0, 2, 4), (4, 2, 3)])
                h.add(p, np.tile(face, (5, 1)), tri if np.cross(p[1] - p[0], p[2] - p[0]) @ face > 0 else tri[:, ::-1], GREEN if t > .25 else DEEP, light * np.array([.55, .55, .85, 1, .85]))
    return h.done()


def nettle(seed, stalks=3, tall=.85):
    """Straight stalks with leaves in crossed pairs, and at the top their small green tassels. As large as life, and then made as small
    as FFGrowth.h counts it."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(stalks):
        turn, high = k * 2.4 + rng.uniform(0, 1), tall * rng.uniform(.72, 1.0)
        foot = np.array([np.cos(turn), 0, np.sin(turn)]) * .055
        at = lambda t: foot * (1 + 1.5 * t) + np.array([0, high * t, 0])
        h.tube([at(t) for t in (0, .5, 1)], [.006, .005, .002], GREEN, .55, 4)
        for q, t in enumerate(np.linspace(.18, .98, 9)):
            for s in (0, np.pi):
                a, long = turn + q * np.pi / 2 + s + rng.normal(0, .15), .135 * (1.15 - .75 * t) * rng.uniform(.9, 1.15)
                way = np.array([np.cos(a), 0, np.sin(a)])
                side = np.array([-way[2], 0, way[0]])
                # Broad at the stem, drawn out to its tip, folded along the middle.
                u, wide = np.array([.10, .28, .55, .80, 1]), np.array([.10, .34, .27, .13, 0]) * long
                line = at(t) + way * (u * long)[:, None] + np.array([0, 1, 0]) * (long * (.30 * u - .62 * u ** 2))[:, None]
                fold = np.array([0, .10, 0]) * wide[:, None]
                p = np.concatenate([line - side * wide[:, None] + fold, line, line + side * wide[:, None] + fold])
                n = np.concatenate([np.tile([0, 1, 0] + side * .35, (5, 1)), np.tile([0, 1., 0], (5, 1)), np.tile([0, 1, 0] - side * .35, (5, 1))])
                r = np.arange(4)
                tri = np.concatenate([np.stack(z, 1) for o in (0, 5) for z in ((r + o, r + o + 5, r + o + 1), (r + o + 1, r + o + 5, r + o + 6))])
                h.add(p, n, tri, DEEP if t < .45 else GREEN, np.tile([.5, .7, .85, .95, 1], 3) * (.55 + .45 * t))
            if t > .6:
                for _ in range(4):
                    h.lump(at(t) + rng.normal(0, .016, 3) - [0, .015, 0], .007, STRAW, .6)
    for p in h.p:
        p *= .24
    return h.done()


def celandine(seed, leaves=13, flowers=5):
    """A low cushion of round leaves and yellow stars above it."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    ring = np.linspace(.35, 2 * np.pi - .35, 9)
    for k in range(leaves):
        turn, far, size = k * 2.4, .125 * np.sqrt((k + .6) / leaves), rng.uniform(.022, .034)
        middle = np.array([far * np.cos(turn), rng.uniform(.03, .07), far * np.sin(turn)])
        h.tube([[0, 0, 0], middle * [.6, .8, .6], middle], .0016, GREEN, .5, 3)
        a = ring + turn + np.pi
        # A heart: notched where the stalk meets it, a little hollow.
        p = np.concatenate([[middle], middle + np.stack([np.cos(a), .16 + 0 * a, np.sin(a)], 1) * size])
        tilt = p - middle
        p[:, 1] -= .35 * (tilt[:, 0] * np.cos(turn) + tilt[:, 2] * np.sin(turn))
        q = np.arange(1, 9)
        h.add(p, np.tile([.25 * np.cos(turn), 1, .25 * np.sin(turn)], (10, 1)), np.stack([0 * q, q + 1, q], 1), DEEP if k % 3 else GREEN, np.r_[.6, np.full(9, .95)] * rng.uniform(.8, 1.05))
    for k in range(flowers):
        turn, far = rng.uniform(0, 6.3), rng.uniform(.02, .10)
        top = np.array([far * np.cos(turn), rng.uniform(.09, .135), far * np.sin(turn)])
        h.tube([top * [.2, 0, .2], top * [.7, .6, .7], top], .0013, GREEN, .8, 3)
        for q in range(8):
            h.leaf(top, turn + q * np.pi / 4, .32, .021, .0095, WELD, rng.uniform(.9, 1))
        h.lump(top + [0, .003, 0], .0045, GOLD, .9)
    return h.done()


def clover(seed, many=64, wide=.26):
    """A mat of clover: three round leaves on each stalk, a pale fold across them, and a few heads in bloom."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(many):
        turn, far = k * 2.39996 + rng.normal(0, .3), wide * np.sqrt((k + .5) / many) * rng.uniform(.85, 1.15)
        top = np.array([far * np.cos(turn), rng.uniform(.025, .065) * (1.15 - .5 * far / wide), far * np.sin(turn)])
        size, own, light = rng.uniform(.013, .021), rng.uniform(0, 6.3), rng.uniform(.6, 1)
        for q in range(3):
            a = own + q * 2 * np.pi / 3
            way, side = np.array([np.cos(a), .18, np.sin(a)]), np.array([-np.sin(a), 0, np.cos(a)])
            p = top + size * np.array([0 * way, way * .55 - side * .46, way * 1.02 - side * .30, way * 1.02 + side * .30, way * .55 + side * .46])
            h.add(p, np.tile([way[0] * .2, 1, way[2] * .2], (5, 1)), np.array([(0, 2, 1), (0, 3, 2), (0, 4, 3)]), GREEN, light * np.array([.45, 1, .85, .85, 1]))
        if k % 13 == 5:
            h.tube([top * [1, 0, 1], top + [0, .035, 0]], .0012, GREEN, .7, 3)
            for _ in range(5):
                h.lump(top + [0, .042, 0] + rng.normal(0, .003, 3), .0062, PALE, 1)
    return h.done()


def moss(seed, many=5):
    """Cushions of moss, close together, each a soft dome with small dents."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    rings, round_ = np.linspace(0, 1, 6), 14
    a = np.arange(round_) * 2 * np.pi / round_
    for k in range(many):
        size = rng.uniform(.05, .13)
        at = np.array([rng.normal(0, .10), 0, rng.normal(0, .10)])
        r = rings[1:, None] * (1 + .10 * np.sin(3 * a + rng.uniform(0, 6)) + .06 * np.sin(5 * a + rng.uniform(0, 6)))
        up = .40 * np.sqrt(np.clip(1.02 - rings[1:, None] ** 2, 0, 1)) + rng.normal(0, .022, (5, round_)) - .06
        p = np.concatenate([[[0, .35, 0]], np.stack([np.cos(a) * r, up, np.sin(a) * r], -1).reshape(-1, 3)])
        n = unit(p * [1, 1.7, 1] + [0, .12, 0])
        s, q = np.arange(round_), (np.arange(round_) + 1) % round_
        tri = [np.stack([0 * s, 1 + q, 1 + s], 1)]
        for ring in range(4):
            f = 1 + ring * round_
            tri += [np.stack([f + s, f + q, f + round_ + s], 1), np.stack([f + q, f + round_ + q, f + round_ + s], 1)]
        light = np.concatenate([[1.0], (rng.uniform(.62, 1.05, (5, round_)) * (1 - .45 * rings[1:, None] ** 2)).ravel()])
        h.add(at + p * size, n, np.concatenate(tri), DEEP, light)
        # Its stars: small, all over it, lighter towards the top.
        for _ in range(int(9000 * size ** 2)):
            b, far = rng.uniform(0, 6.3), np.sqrt(rng.random()) * .93
            foot = np.array([np.cos(b) * far, .40 * np.sqrt(1.02 - far ** 2) - .065, np.sin(b) * far])
            h.leaf(at + foot * size, rng.uniform(0, 6.3), rng.uniform(.5, 1.3), rng.uniform(.013, .022), .007, GREEN, rng.uniform(.55, 1.1) * (1 - .4 * far * far))
    return h.done()


def twigs(seed, sticks=7, leaves=7):
    """What a wood drops: thin sticks, some forked, and dry leaves that curl."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for _ in range(sticks):
        a, long, thick = rng.uniform(0, 6.3), rng.uniform(.10, .34), rng.uniform(.003, .007)
        way, foot = np.array([np.cos(a), 0, np.sin(a)]), np.array([rng.normal(0, .17), thick, rng.normal(0, .17)])
        side = np.array([-way[2], 0, way[0]])
        line = [foot + way * long * t + side * long * .07 * np.sin(t * 4) + [0, .010 * np.sin(t * 5), 0] for t in (0, .35, .7, 1)]
        tone = rng.uniform(.7, 1.3)
        h.tube(line, [thick, thick * .9, thick * .7, thick * .4], BROWN if rng.random() < .6 else STONE, tone, 5)
        if rng.random() < .6:
            h.tube([line[1], line[1] + (way * .6 + side) * long * .3 + [0, .012, 0]], [thick * .6, thick * .3], BROWN, tone, 4)
    for _ in range(leaves):
        a, long = rng.uniform(0, 6.3), rng.uniform(.035, .065)
        way, side = np.array([np.cos(a), 0, np.sin(a)]), np.array([-np.sin(a), 0, np.cos(a)])
        at, curl = np.array([rng.normal(0, .2), .006, rng.normal(0, .2)]), rng.uniform(.10, .35)
        u, wide = np.array([0, .25, .6, 1]), np.array([.03, .26, .24, .01]) * long
        line = at + way * (u * long)[:, None] + np.array([0, 1, 0]) * (curl * long * (2 * u - 1) ** 2)[:, None]
        p = np.concatenate([line - side * wide[:, None] + [0, .12 * long, 0], line, line + side * wide[:, None] + [0, .12 * long, 0]])
        n = np.concatenate([np.tile(np.array([0, 1, 0]) + side * .4, (4, 1)), np.tile([0, 1., 0], (4, 1)), np.tile(np.array([0, 1, 0]) - side * .4, (4, 1))])
        r = np.arange(3)
        tri = np.concatenate([np.stack(z, 1) for o in (0, 4) for z in ((r + o, r + o + 4, r + o + 1), (r + o + 1, r + o + 4, r + o + 5))])
        h.add(p, n, tri, (STRAW, GOLD, BROWN)[rng.integers(3)], np.tile([.7, .9, 1, .8], 3) * rng.uniform(.5, .9))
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


def millcaps(seed, many=7):
    """What a Millcap patch gives: broad pale caps, furrowed from the middle like a millstone and speckled, in a row
    along the shady side of the bough of `millcap_bough`. Nothing else on the land is pale and as wide as a hand."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    for k in range(many):
        wide, high = rng.uniform(.045, .085), rng.uniform(.07, .15)
        foot = np.array([-.36 + .72 * (k + rng.uniform(.25, .75)) / many, 0, .13 + .075 * (k % 2) + rng.uniform(-.015, .015)])
        top = foot + [rng.normal(0, .010), high, .022]
        t = np.linspace(0, 1, 6)
        h.tube(foot + t[:, None] * (top - foot), np.array([.017, .014, .0105, .0095, .0095, .011]), PALE, .80, 10)
        # A skirt around the stem, and the cap: nearly flat, with a dent in the middle where a millstone has its eye.
        h.tube([foot + .62 * (top - foot), foot + .54 * (top - foot)], [.011, .021], PALE, .95, 12)
        round_, up = 36, np.array([0, .10, .20, .28, .31, .27, .22])
        r = np.repeat(np.arange(7), round_)
        h.tube(top + np.outer(up * wide, [0, 1, 0]), np.array([.97, 1, .88, .62, .34, .15, .01]) * wide, PALE, 1, round_)
        h.n[-1] = unit(h.n[-1] * (1 - up[r] / .34)[:, None] + np.array([0, 1, 0]) * (.2 + up[r] * 4)[:, None])
        furrow = np.where(np.tile(np.arange(round_), 7) % 3 == 0, .66, 1.0)
        h.c[-1][:, 1] = np.where((r > 1) & (r < 5), furrow, .9) * np.where(r >= 5, .55, 1)
        h.tube([top + [0, .002, 0], top - [0, .004, 0]], [wide * .96, .010], STRAW, .8, round_)
        for _ in range(11):
            b, e = rng.uniform(0, 6.28), rng.uniform(.34, .92)
            h.lump(top + [np.cos(b) * e * wide, wide * np.interp(e, [.34, .62, .88, 1], [.31, .28, .20, .10]), np.sin(b) * e * wide], rng.uniform(.0025, .005), BROWN, .9)
    return h.done()


def millcap_bough(seed):
    """The home that a Millcap patch brings along, so that it also shows where no tree stands: a fallen mossy bough, held
    up in the middle by its own crook, so that a hand, or somebody a hand high, gets in under it. It stays when the caps are gone."""
    h, rng = Herb(seed), np.random.default_rng(seed + 1)
    many, x = 44, np.linspace(-.80, .74, 44)
    lie = np.stack([x, .035 + .15 * np.cos(x * 1.75) ** 2, .035 * np.sin(x * 4 + seed)], 1)
    thick = np.interp(x, [-.80, -.3, .74], [.088, .078, .040]) * (1 + .05 * np.sin(x * 17 + seed))
    # Bark: ridges that run along it and wander a little.
    h.tube(lie, thick, BROWN, 1, 26)
    ring, side = np.repeat(np.arange(many), 26), np.tile(np.arange(26), many)
    ridge = np.where((side + (ring // 7) % 2) % 2, 1.0, .42) * rng.uniform(.75, 1, len(ring))
    h.p[-1] += h.n[-1] * ((ridge - .6) * .014)[:, None]
    h.c[-1][:, 1] = np.minimum(ridge * 1.15, 1)
    # A coat of moss over its back, with a ragged edge.
    edge = rng.uniform(.75, 1.25, many)
    a = np.linspace(-1, 1, 9)[None] * (edge * np.interp(x, [-.8, -.6, .5, .74], [.3, 1, .9, .15]))[:, None] + .12
    out = np.stack([0 * a, np.cos(a), np.sin(a)], -1)
    coat = lie[:, None] + out * (thick[:, None] + .014 * np.cos(np.linspace(-1.5, 1.5, 9)) + rng.normal(0, .0025, a.shape))[..., None]
    r, q = (v.ravel() for v in np.meshgrid(np.arange(many - 1), np.arange(8), indexing="ij"))
    e = r * 9 + q
    h.add(coat.reshape(-1, 3), out.reshape(-1, 3), np.concatenate([np.stack([e, e + 1, e + 9], 1), np.stack([e + 1, e + 10, e + 9], 1)]), GREEN, rng.uniform(.5, .85, a.size))
    # The broken end, pale and splintered.
    h.tube([lie[0] + [.01, 0, 0], lie[0] - [.018, 0, 0]], [thick[0] * .96, .01], STRAW, .8, 14)
    for _ in range(9):
        b, e = rng.uniform(0, 6.28), rng.uniform(.2, .8) * thick[0]
        h.tube([lie[0] + [0, np.sin(b) * e, np.cos(b) * e], lie[0] + [-rng.uniform(.03, .09), np.sin(b) * e, np.cos(b) * e]], [.009, .001], STRAW, .9, 4)
    # The crook that holds it up, and what is left of its twigs.
    for at, to, wide in ((16, [-.16, -.01, -.30], .036), (26, [.34, .30, -.16], .022), (34, [.62, .22, .20], .016), (39, [.95, .03, -.14], .018)):
        to = np.array(to, float)
        bend = lie[at] + (to - lie[at]) * .5 + rng.normal(0, .02, 3)
        h.tube([lie[at], bend, to], [wide, wide * .8, wide * .35], BROWN, .85, 8)
        rough(h, rng, .0015)
    # Its stars, thick in the middle, hanging over on the shady side.
    for _ in range(1500):
        u = np.clip(rng.normal(.45, .24), .02, .97)
        k = u * (many - 1)
        middle = np.array([np.interp(k, np.arange(many), lie[:, a]) for a in range(3)])
        a = rng.normal(.15, .62)
        out = np.array([0, np.cos(a), np.sin(a)])
        r = np.interp(k, np.arange(many), thick) + .009
        h.leaf(middle + out * r * .97, rng.uniform(0, 6.3), rng.uniform(.2, 1.2), rng.uniform(.012, .024), .008, GREEN if rng.random() < .8 else DEEP, rng.uniform(.6, 1.15) * (1 - .25 * abs(a)))
    for k in range(13):
        h.leaf([rng.uniform(-.7, .7), .012, rng.choice((-1, 1)) * rng.uniform(.10, .34)], rng.uniform(0, 6.3), rng.uniform(-.05, .25), .075, .045, rng.choice((BROWN, GOLD)), rng.uniform(.6, 1))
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
    "turf_1": lambda: turf(40, 430, .62, (.13, .33), .013), "turf_2": lambda: turf(41, 460, .66, (.12, .36), .012), "turf_3": lambda: turf(42, 420, .60, (.10, .30), .014),
    "turf_high_1": lambda: turf(43, 330, .52, (.22, .46), .010, 14), "turf_high_2": lambda: turf(44, 360, .60, (.20, .42), .011, 10),
    "turf_small_1": lambda: turf_small(45, 17, .62, (.13, .33), .012), "turf_small_2": lambda: turf_small(46, 15, .60, (.11, .36), .013),
    "turf_small_3": lambda: turf_small(47, 16, .64, (.16, .42), .011),
    "fern_1": lambda: fern(151, 11, .52), "fern_2": lambda: fern(152, 9, .44), "fern_3": lambda: fern(153, 7, .33),
    "nettle_1": lambda: nettle(155), "nettle_2": lambda: nettle(156, 4, .75),
    "clover_1": lambda: clover(161), "clover_2": lambda: clover(162, 48), "moss_1": lambda: moss(163), "moss_2": lambda: moss(164, 3),
    "twigs_1": lambda: twigs(165), "twigs_2": lambda: twigs(166, 5, 11), "twigs_3": lambda: twigs(167, 9, 4),
    "celandine_1": lambda: celandine(158), "celandine_2": lambda: celandine(159, 16, 3), "celandine_3": lambda: celandine(160, 10, 7),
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
    "millcaps_1": lambda: millcaps(171), "millcaps_2": lambda: millcaps(172, 5), "millcap_bough_1": lambda: millcap_bough(173), "millcap_bough_2": lambda: millcap_bough(174),
    "daisy_1": lambda: daisy(59), "daisy_2": lambda: daisy(60, 9),
    "bones": lambda: bones(73), "feathers_1": lambda: feathers(74), "feathers_2": lambda: feathers(75, 9), "nest": lambda: nest(76),
    "hoofprints": lambda: hoofprints(101),
    "rut_1": lambda: rut(105), "rut_2": lambda: rut(106),
    "butterfly_1": lambda: flyers("Butterfly", [PALE, WELD, PALE]), "butterfly_2": lambda: flyers("Butterfly", [WOAD, GOLD]),
    "dragonfly": lambda: flyers("Dragonfly", [WOAD, GREEN]), "firefly": lambda: flyers("Firefly", [WELD] * 4),
}

FLAT_ROCKS = [f"rock_{k}" for k in (1, 2, 3, 5, 7)]
# For each plant of FFGrowth.h its shapes. What isn't made here is made in wild.py, gear.py, undergrowth.py or trees.py.
SHAPES = {
    "turf": ["turf_1", "turf_2", "turf_3"], "turf_high": ["turf_high_1", "turf_high_2"], "fern": ["fern_1", "fern_2", "fern_3"],
    "nettle": ["nettle_1", "nettle_2"], "celandine": ["celandine_1", "celandine_2", "celandine_3"],
    "blossom": ["weld", "woad", "weld", "madder"], "heather": ["heather_1", "heather_2"], "reed": ["reed_1", "reed_2"], "shrub": ["shrub_1", "shrub_2", "shrub_3"],
    "sapling": ["young_fir_1", "young_fir_2"], "hazel": ["hazel_1", "hazel_2"], "bramble": ["bramble_1", "bramble_2"], "young_tree": ["young_oak", "young_birch", "young_oak"], "pebble": rocks.ROCKS, "rock": rocks.ROCKS, "crag": rocks.CRAGS,
    "branches": ["branch_1", "branch_2", "branch_3"], "log": ["log"], "tar": ["tar_1", "tar_2"], "stump": ["stump"],
    # Only in fields, on pastures and at springs.
    "barley": ["barley_1", "barley_2"], "flax": ["flax_1", "flax_2"], "herbs": ["herbs_1", "herbs_2", "herbs_3"], "poppy": ["poppy_1", "poppy_2"],
    "woad": ["woad"], "madder": ["madder"], "antler": ["antler_1", "antler_2"], "wool": ["wool_1", "wool_2"], "silk": ["silk_1", "silk_2"],
    "tuft": ["turf_1", "turf_2"], "grit": rocks.ROCKS, "straw": ["straw_1", "straw_2"], "chips": ["chips_1", "chips_2"],
    "mushroom": ["mushroom_1", "mushroom_2"], "daisy": ["daisy_1", "daisy_2"], "clover": ["clover_1", "clover_2"], "twigs": ["twigs_1", "twigs_2", "twigs_3"], "moss": ["moss_1", "moss_2"],
    "camp": ["camp"], "millstone": ["millstone"], "planks": ["planks"],
    "stones": FLAT_ROCKS, "roots": ["roots_1", "roots_2"], "deadwood": ["branch_2", "branch_3"], "molehill": ["molehills_1", "molehills_2"],
    "weed": ["turf_high_1", "turf_high_2"],
    "wheel": ["wheel"], "sacks": ["sacks_1", "sacks_2"], "crate": ["crate_1", "crate_2"], "woodpile": ["woodpile_1", "woodpile_2"], "chopping": ["chopping"], "bucket": ["bucket_1", "bucket_2"], "rope": ["rope"], "staves": ["staves_1", "staves_2"], "scrap": ["scrap_1", "scrap_2"], "embers": ["embers"], "hoofprints": ["hoofprints"], "litter": ["litter_1", "litter_2"],
    "anthill": ["anthill"], "burrow": ["burrow"], "bones": ["bones"], "feathers": ["feathers_1", "feathers_2"], "nest": ["nest"],
    "rut": ["rut_1", "rut_2"], "spring": ["spring_1", "spring_2"], "spring_reed": ["reed_1", "reed_2"], "seep": ["tar_1", "tar_2"],
    "butterfly": ["butterfly_1", "butterfly_2"], "dragonfly": ["dragonfly"], "firefly": ["firefly"],
}

# The bushes of the map (pack.BUSHES) as long as there is something to pick; picked bare they look as above.
FULL = {f"{kind}_full": [name.replace("_", "_full_") for name in SHAPES[kind]] for kind in ("hazel", "bramble", "shrub")}

# What FFBlocks.cpp puts up where a find lies and nothing grows by itself.
FINDS = {"millcaps": ["millcaps_1", "millcaps_2"], "millcap_bough": ["millcap_bough_1", "millcap_bough_2"]}

# What grows in the place of these where the players are small (FFLand.cpp): seen from a hand above the ground.
SMALL = {"turf_small": ["turf_small_1", "turf_small_2"], "turf_high_small": ["turf_small_3", "turf_small_1"]}


def main(to):
    """Returns {shape: triangles}."""
    return {name: trees.write(make(), to / f"{name}.glb") for name, make in OWN.items()}


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    print(json.dumps(main(folder)))
