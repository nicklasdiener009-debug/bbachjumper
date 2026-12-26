"""Leafy branches as pictures: what fills the crowns of trees and bushes.

A crown of single leaves has either too few of them or too many triangles. So a spray, a branch end as long as an arm
or a leg, is drawn once from real shapes, leaf by leaf, and a crown is made of a few thousand bent strips that show it.

`sheet(kind)` draws the four sprays of a kind on one picture: its colour is how light each leaf is, about a half on the
whole, its alpha the cut. `strips(...)` puts them up. Written like trees.py: x north, y up, z east, in metres.
"""
import numpy as np
from scipy.ndimage import gaussian_filter1d

SIZE, FINE = 1024, 2               # of a whole sheet, two by two sprays; drawn that many times finer
# A sheet's corner is filled, for the thin stems of bushes that share the material.
FULL = (.004, .004)
UP = np.array([0.0, 1.0, 0.0])


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


class Drawing:
    """Triangles on a plane, one over the other, x to the right and y up from the foot of the spray, both 0 to 1 long."""

    def __init__(self):
        self.p, self.light = [], []

    def add(self, corners, light, high):
        """`corners` n x 3 x 2, `light` and `high` one for each."""
        n = len(corners)
        self.p.append(np.concatenate([corners, np.broadcast_to(np.asarray(high, float).reshape(-1, 1, 1), (n, 3, 1))], 2))
        self.light.append(np.broadcast_to(light, n))

    def stick(self, a, b, thick, light=.45, high=0.0):
        side = unit((b - a)[None])[0][::-1] * [-1, 1] * thick / 2
        self.add(np.array([[a - side, a + side, b + side * .6], [a - side, b + side * .6, b - side * .6]]), light, high)


def turned(way, by):
    c, s = np.cos(by), np.sin(by)
    return np.array([way[0] * c - way[1] * s, way[0] * s + way[1] * c])


def twig_of_needles(d, rng, foot, way, long, high):
    """A shoot with needles all along, those on top lighter."""
    way = way / np.hypot(*way)
    bow = rng.normal(0, .10)
    at = lambda t: foot + way * long * t + np.array([-way[1], way[0]]) * bow * long * t ** 2
    d.stick(at(0), at(1), .0065, .30, high - .01)
    many = max(8, int(long / .0042))
    t = np.linspace(.02, 1, many).repeat(3)
    sign = np.where(np.arange(len(t)) % 2, 1, -1)
    angle = np.arctan2(way[1], way[0]) + sign * rng.uniform(.45, 1.05, len(t)) * (1 - .45 * t)
    base = np.stack([at(x) for x in t])
    reach = rng.uniform(.026, .038, len(t)) * (1 - .35 * t ** 3)
    go = np.stack([np.cos(angle), np.sin(angle)], 1)
    side = go[:, ::-1] * [-1, 1] * .0021
    d.add(np.stack([base - side, base + side, base + go * reach[:, None]], 1), rng.uniform(.26, .66, len(t)) + .30 * t ** 2, high + rng.random(len(t)) * .02)


def fir(d, rng, k):
    """A flat bough: side shoots to the left and right, longest a third of the way out, each with shoots of its own."""
    lean = (-.04, .05, .02, -.03)[k]
    spine = lambda t: np.array([.5 + lean * np.sin(t * 2.6), .015 + .955 * t])
    for a, b in zip(np.linspace(0, .95, 12)[:-1], np.linspace(0, .95, 12)[1:]):
        d.stick(spine(a), spine(b), .013 * (1.15 - b), .34, .5)
    twig_of_needles(d, rng, spine(.55), spine(1) - spine(.55), .43, .55)
    many = (16, 15, 17, 14)[k]
    for j in range(many):
        t = .05 + .80 * j / many
        sign = 1 if j % 2 else -1
        long = (.44 * (1 - t) ** .75 + .07) * rng.uniform(.80, 1.08) * (min(1, .72 + 2 * t))
        way = turned(np.array([0.0, 1.0]), -sign * rng.uniform(.80, 1.02) * (1 - .25 * t))
        high = .2 + .3 * rng.random()
        twig_of_needles(d, rng, spine(t), way, long, high)
        for s in np.arange(.30, .85, .27 / max(long / .3, .6)):
            for side in (-1, 1):
                if rng.random() < .86:
                    twig_of_needles(d, rng, spine(t) + way * long * s, turned(way, side * rng.uniform(.6, .95)), long * .42 * (1.1 - s), high - .05)


def leafy(d, rng, k, leaf, size, twigs, bunch, wide, droop=0.0):
    """A twig that forks, with leaves at the ends and along it. `leaf`: the outline to the right of the rib, foot to tip."""
    bend = (.07, -.06, .03, -.09)[k]
    spine = lambda t: np.array([.5 + bend * np.sin(t * 3), .01 + .78 * t])
    for a, b in zip(np.linspace(0, 1, 9)[:-1], np.linspace(0, 1, 9)[1:]):
        d.stick(spine(a), spine(b), .013 * (1.1 - b), .20, .1)
    ends = [(spine(1), np.array([0.0, 1.0]))]
    for j in range(twigs):
        t = .12 + .82 * j / twigs
        sign = 1 if j % 2 else -1
        way = turned(np.array([0.0, 1.0]), -sign * rng.uniform(.65, 1.15))
        long = wide * (1 - .55 * abs(t - .45)) * rng.uniform(.65, 1.05)
        tip = spine(t) + way * long - [0, droop * long]
        d.stick(spine(t), tip, .006, .22, .1)
        ends += [(tip, way), (spine(t) + (tip - spine(t)) * rng.uniform(.4, .65), turned(way, sign * .4))]
    outline = np.array(leaf)
    if len(outline) > 8:                                          # lobes are round, not teeth
        t, f = np.arange(len(outline)), np.linspace(0, len(outline) - 1, 31)
        outline = np.stack([gaussian_filter1d(np.interp(f, t, q), 1.3, mode="nearest") for q in outline.T], 1)
        outline[[0, -1], 0] = 0
    edge = np.concatenate([outline, outline[-2:0:-1] * [-1, 1]])
    rib = np.array([0.0, .45])
    for at, way in ends:
        for _ in range(rng.integers(*bunch)):
            go = turned(way, rng.normal(0, .85))
            foot = at + rng.normal(size=2) * .012
            one = size * rng.uniform(.72, 1.15)
            narrow = rng.uniform(.55, 1.0)                        # many are seen from the side
            across = np.array([go[1], -go[0]])
            place = lambda q: foot + one * (q[..., :1] * across * narrow + q[..., 1:] * go)
            high, light = 1 + rng.random(), rng.uniform(.34, .72)
            for a, b in zip(edge, np.roll(edge, -1, 0)):
                # One half of a leaf faces the light more than the other.
                half = light * (1.12 if a[0] + b[0] > 0 else .86)
                d.add(place(np.array([[rib, a, b]])), half, high)
            d.stick(foot, foot + go * one * .93, .0028, light * 1.2, high + .001)


OAK = [(.0, .0), (.06, .12), (.17, .20), (.12, .28), (.27, .42), (.17, .50), (.31, .64), (.20, .72), (.20, .84), (.09, .94), (0, 1.0)]
BIRCH = [(0, 0), (.10, .10), (.30, .22), (.33, .34), (.22, .58), (.10, .82), (0, 1.0)]
HAZEL = [(0, 0), (.20, .08), (.36, .28), (.41, .50), (.33, .74), (.12, .92), (0, 1.0)]
KINDS = {"fir": fir, "oak": lambda d, rng, k: leafy(d, rng, k, OAK, .092, 19, (6, 10), .35),
         "birch": lambda d, rng, k: leafy(d, rng, k, BIRCH, .08, 17, (5, 9), .36, .25),
         "hazel": lambda d, rng, k: leafy(d, rng, k, HAZEL, .10, 16, (4, 7), .34)}


def encoded(a):
    """As pictures hold light."""
    return np.where(a <= .0031308, a * 12.92, 1.055 * np.maximum(a, 0) ** (1 / 2.4) - .055)


def sheet(kind):
    from PIL import Image  # only to draw the picture; the shapes need no Pillow
    from brook_files import raster
    from scipy.ndimage import distance_transform_edt, gaussian_filter
    cell = SIZE // 2
    whole = np.zeros((SIZE, SIZE, 4), "u1")
    for k in range(4):
        d = Drawing()
        KINDS[kind](d, np.random.default_rng(len(kind) * 100 + k), k)
        p, light = np.concatenate(d.p), np.concatenate(d.light)
        big = cell * FINE
        shown = raster(np.stack([p[..., 0], 1 - p[..., 1]], -1) * big, p[..., 2], big)
        hit = shown >= 0
        value = np.where(hit, light[shown], 0)
        # What lies deeper under other leaves is darker.
        level = np.where(hit, p[shown, 0, 2], 0)
        value = value * (1 - .5 * np.clip(gaussian_filter(level, 5 * FINE) - level, 0, .8))
        few = lambda a: a.reshape(cell, FINE, cell, FINE).mean((1, 3))
        cover = few(hit.astype("f4"))
        colour = few(value) / np.maximum(cover, 1e-3)
        i, j = distance_transform_edt(cover < .1, return_distances=False, return_indices=True)
        row, col = divmod(k, 2)
        at = np.s_[row * cell:(row + 1) * cell, col * cell:(col + 1) * cell]
        whole[at] = (np.clip(np.dstack([encoded(colour[i, j])] * 3 + [cover * 1.25]), 0, 1) * 255).round()
        # Nothing may touch the edge of its cell, or its neighbour shows there from afar.
        whole[at][[0, 1, -1, -2], :, 3] = 0
        whole[at][:, [0, 1, -1, -2], 3] = 0
    whole[:9, :9] = (120, 120, 120, 255)
    from PIL import Image
    return Image.fromarray(whole, "RGBA")


def strips(rng, foot, way, up, size, broad, normal, tone, deep, parts=2, hang=.18):
    """A strip for each spray: from `foot` along `way`, `size` long and `broad` times as wide, its face to `up`, bent down
    towards its end by `hang` of its length. `parts` pieces of two triangles each. The corners, as trees.write wants them."""
    many = len(foot)
    way = unit(way)
    side = unit(np.cross(up, way))
    face = np.cross(way, side)
    t = np.linspace(0, 1, parts + 1)
    long = np.asarray(size)[:, None]
    p = []
    for x in t:
        middle = foot + way * long * x - UP * long * hang * x ** 2
        # The edges hang a little lower than the middle would: a strip is never quite flat.
        p += [middle - side * long * broad / 2, middle + side * long * broad / 2]
    p = np.stack(p, 1)
    which, flip = rng.integers(0, 4, many), rng.random(many) < .5
    u = np.where(np.arange(2 * parts + 2) % 2, 1.0, 0.0)[None]
    u = np.where(flip[:, None], 1 - u, u)
    v = np.repeat(1 - t, 2)[None]
    uv = np.stack([(which % 2)[:, None] * .5 + (.02 + u * .96) * .5, (which // 2)[:, None] * .5 + (.02 + v * .96) * .5], -1)
    k = np.arange(parts) * 2
    tri = np.concatenate([np.stack([k, k + 1, k + 2], 1), np.stack([k + 1, k + 3, k + 2], 1)])
    c = 2 * parts + 2
    index = (tri[None] + np.arange(many)[:, None, None] * c).reshape(-1, 3)
    # Softly round, but each strip still a little its own.
    n = unit(np.repeat(normal, c, 0) + np.repeat(face * np.where(face[:, 1:2] < 0, -1, 1), c, 0) * .25)
    depth = np.clip(np.repeat(deep, c) + np.tile(np.repeat(t, 2), many) * .25 - .1, 0, 1)
    sway = .4 + .6 * np.tile(np.repeat(t, 2), many)
    return dict(p=p.reshape(-1, 3), n=n, uv=uv.reshape(-1, 2), i=index, c=np.stack([np.repeat(tone, c), depth, np.zeros(len(depth)), sway], 1))
