#!/usr/bin/env python3
"""The ground's own surfaces, laid and painted by numbers: every blade, leaf, clod and stone is put down one by one.

    python3 world/unreal/surfaces.py OUT_FOLDER [name...]

Calm, clear shapes with soft edges and few, deep colours, as the machines have them; nothing photographed. Each
picture repeats without a seam. brook_files.py takes `soil`: the colour with its hollows darkened, and the relief's two
directions with the height.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter
from scipy.spatial import cKDTree

SIDE = 2048


def light(rgb):
    """A colour as one picks it on a screen, as an amount of light."""
    a = np.asarray(rgb, "f4") / 255
    return np.where(a <= .04045, a / 12.92, ((a + .055) / 1.055) ** 2.4).astype("f4")


def screen(a):
    a = np.clip(a, 0, 1)
    return np.where(a <= .0031308, a * 12.92, 1.055 * a ** (1 / 2.4) - .055) * 255


def soft(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def clouds(luck, waves, side=SIDE, rough=.5, steps=4):
    """Soft noise that repeats, about -1 to 1: `waves` humps along a side, then finer ones, each `rough` as high."""
    small = 256
    f = np.fft.fftfreq(small, 1 / small)
    k = np.hypot(*np.meshgrid(f, f))
    out = np.zeros((small, small))
    for i in range(steps):
        middle = waves * 2 ** i
        if middle > small / 3:
            break
        one = np.real(np.fft.ifft2(np.exp(-((k - middle) / (.5 * middle)) ** 2) * np.exp(2j * np.pi * luck.random((small, small)))))
        out += rough ** i * one / one.std()
    # Drawn larger by its waves, not by its points: no grid shows.
    waves_, large = np.fft.fft2(out / out.std() / 2), np.zeros((side, side), complex)
    at = f.astype(int) % side
    large[np.ix_(at, at)] = waves_
    return (np.real(np.fft.ifft2(large)) * (side / small) ** 2).astype("f4")


class Sheet:
    """What has been put down so far: how high it is and its colour. The higher one shows. Lengths in millimetres."""

    def __init__(self, metres, colour, high):
        self.per = SIDE / (metres * 1000)
        self.wide = metres * 1000
        self.high = np.broadcast_to(np.asarray(high, "f4"), (SIDE, SIDE)).copy()
        self.colour = np.broadcast_to(np.asarray(colour, "f4"), (SIDE, SIDE, 3)).copy()

    def at(self, picture, x, y):
        return picture[int(y * self.per) % SIDE, int(x * self.per) % SIDE]

    def put(self, x, y, turn, reach, shape):
        """`shape(u, v)` in mm along and across the thing: its height, its colour, and where it is."""
        low = [int(np.floor((c - reach) * self.per)) for c in (y, x)]
        many = int(2 * reach * self.per) + 2
        rows, cols = (np.arange(first, first + many) for first in low)
        dy, dx = ((rows + .5) / self.per - y)[:, None], ((cols + .5) / self.per - x)[None, :]
        u, v = dx * np.cos(turn) + dy * np.sin(turn), dy * np.cos(turn) - dx * np.sin(turn)
        high, colour, inside = shape(u.astype("f4"), v.astype("f4"))
        where = np.ix_(rows % SIDE, cols % SIDE)
        inside &= high > self.high[where]
        self.high[where] = np.where(inside, high, self.high[where])
        self.colour[where] = np.where(inside[..., None], colour, self.colour[where])


def spread(luck, wide, sizes, room=1.0, tries=40):
    """Places for round things from large to small that hardly overlap, across the seam too."""
    found, taken = [], np.zeros((0, 3))
    for size in sorted(sizes, reverse=True):
        for _ in range(tries):
            at = luck.random(2) * wide
            d = np.abs(taken[:, :2] - at)
            if not len(taken) or (np.hypot(*np.minimum(d, wide - d).T) > (taken[:, 2] + size) * room).all():
                found.append((*at, size))
                taken = np.vstack([taken, [*at, size]])
                break
    return found


def stone(luck, size, base, tones, tall=.55, square=2.6, lit=1.0):
    """A worn stone: flat on top, round at its edge, never quite even."""
    long, p = luck.uniform(1.0, 1.45), luck.uniform(2.0, square)
    bends = [(k, luck.uniform(-1, 1) * much, luck.uniform(0, 6.3)) for k, much in ((2, .05), (3, .06), (5, .035))]
    lean = luck.normal(0, .10, 2)
    tone = tones[luck.integers(len(tones))] * luck.uniform(.86, 1.14)

    def shape(u, v):
        a = np.arctan2(v, u)
        out = ((np.abs(u) / (size * long ** .5)) ** p + (np.abs(v) / (size / long ** .5)) ** p) ** (1 / p)
        out = out * (1 + sum(much * np.cos(k * a + at) for k, much, at in bends))
        dome = np.sqrt(np.clip(1 - np.clip(out, 0, 1) ** 3.2, 0, 1))
        high = base + size * tall * dome + (u * lean[0] + v * lean[1])
        # Paler on top and along the worn edge, deeper towards the foot.
        paint = .72 + .30 * dome + .10 * lit * np.exp(-((out - .72) / .13) ** 2) - (u * lean[0] + v * lean[1]) / size * .5
        return high, tone * paint[..., None], out < 1
    return shape


def blade(luck, long, wide, base, foot, tip, bend):
    """A leaf of grass that lies over: a crease along its middle, one half lighter than the other."""
    side = luck.choice((-1, 1))
    mood = luck.uniform(.82, 1.18)

    def shape(u, v):
        t = (u + long / 2) / long
        inside_ = np.clip(t, 0, 1)
        off = v - bend * long * (inside_ - .25) ** 2
        half = wide / 2 * np.minimum(1, 1.25 * (1 - inside_ ** 2.2)) * (.65 + .35 * soft(0, .3, inside_))
        w = off / np.maximum(half, .05)
        high = base + 26 * np.sin(np.pi * np.clip(.12 + .8 * inside_, 0, 1)) + 2.4 * (1 - np.abs(w)) * half
        tone = foot + (tip - foot) * soft(.05, 1, inside_)[..., None]
        tone = tone * (mood * (1 + .13 * side * np.tanh(w * 4) - .10 * np.exp(-(w * 5) ** 2)))[..., None]
        return high, tone, (np.abs(w) < 1) & (t > 0) & (t < 1)
    return shape


def leaf(luck, long, base, tone, kind):
    """A fallen leaf: oak with its lobes, or a plain pointed one. It curls up at its rim."""
    curl, cup, side = luck.uniform(3, 11), luck.uniform(-.10, .10), luck.choice((-1, 1))
    lobes, phase = luck.integers(3, 5), luck.uniform(-.4, .4)
    rim = tone * luck.uniform(.62, .85) * np.array([1.08, .92, .8], "f4")

    def shape(u, v):
        t = u / long + .5
        s = np.clip(t, 0, 1)
        v = v - cup * long * (s - .5) ** 2 * 4
        if kind == "oak":
            half = long * .27 * np.clip(np.sin(np.pi * s ** 1.15), 0, 1) ** .8 * (1 - .30 * (.5 + .5 * np.cos(2 * np.pi * lobes * s + phase)))
        else:
            half = long * .23 * np.clip(np.sin(np.pi * s ** .85), 0, 1) ** 1.1
        w = v / np.maximum(half, .1)
        a = np.abs(w)
        stem = (np.abs(v) < long * .012) & (t > -.16) & (t <= .02)
        veins = np.exp(-((((s * 7.0 - a * 1.5) % 1) - .5) / .085) ** 2) * (a < .85)
        middle = np.exp(-(v / (long * .011)) ** 2)
        high = base + curl * a ** 2.2 + 6 * np.sin(np.pi * s) - 1.0 * veins + 1.8 * middle + side * 3 * w
        paint = (1 + .10 * side * np.tanh(w * 5) - .10 * veins + .28 * middle)[..., None]
        colour = (tone + (rim - tone) * soft(.45, 1, a)[..., None]) * paint
        return np.where(stem, base + 5, high), np.where(stem[..., None], rim, colour), ((a < 1) & (t > 0) & (t < 1)) | stem
    return shape


def twig(luck, long, wide, base, tone):
    bend = luck.uniform(-.12, .12)

    def shape(u, v):
        t = np.clip(u / long + .5, 0, 1)
        half = wide / 2 * (1 - .45 * t)
        w = (v - bend * long * (t - .5) ** 2 * 4 - .06 * wide * np.sin(t * 40)) / half
        high = base + wide * .8 * np.sqrt(np.clip(1 - w ** 2, 0, 1))
        return high, tone * (.75 + .35 * np.sqrt(np.clip(1 - w ** 2, 0, 1)) + .08 * np.sin(w * 7))[..., None], (np.abs(w) < 1) & (np.abs(u) < long / 2)
    return shape


def turf(luck):
    s = Sheet(2.0, light((38, 42, 24)), 0)
    s.high += 5 * clouds(luck, 9)
    way, tuft, dry = clouds(luck, 3), clouds(luck, 7), clouds(luck, 4)
    foot, tip, straw = light((52, 66, 32)), light((116, 130, 62)), light((150, 136, 82))
    many = 8800
    for i in range(many):
        x, y = luck.random(2) * s.wide
        long, wide = luck.uniform(75, 180), luck.uniform(7, 13)
        up = i / many * 26 + 13 * s.at(tuft, x, y)
        end = tip * luck.uniform(.8, 1.15) * (1 + .22 * s.at(tuft, x, y))
        if luck.random() < .05 + .10 * max(0, s.at(dry, x, y)):
            end = straw
        turn = 2.6 * s.at(way, x, y) + luck.normal(0, .75) + (np.pi if luck.random() < .3 else 0)
        s.put(x, y, turn, long * .62, blade(luck, long, wide, up, foot * (1 + .2 * s.at(tuft, x, y)), end, luck.normal(0, .35)))
    return s, dict(relief=.55, deep=.85)


def leaves(luck):
    s = Sheet(3.0, light((52, 38, 25)), 0)
    s.high += 6 * clouds(luck, 12)
    tones = [light(c) for c in ((158, 104, 46), (136, 78, 36), (174, 128, 60), (112, 72, 40), (146, 116, 66), (128, 60, 34))]
    group = clouds(luck, 4)
    for i in range(4300):
        x, y = luck.random(2) * s.wide
        long = luck.uniform(75, 150)
        pick = tones[int(np.clip((s.at(group, x, y) + 1) / 2 * 4 + luck.normal(0, 1.2), 0, 5))]
        s.put(x, y, luck.uniform(0, 6.3), long * .72, leaf(luck, long, i * .021 + luck.uniform(0, 7), pick * luck.uniform(.75, 1.15), "oak" if luck.random() < .7 else "plain"))
        if i % 90 == 0:
            s.put(x, y, luck.uniform(0, 6.3), 180, twig(luck, luck.uniform(140, 340), luck.uniform(6, 13), i * .021 + 6, light((92, 74, 56))))
    return s, dict(relief=.75, deep=.80)


def earth(luck):
    s = Sheet(2.3, light((84, 67, 50)), 0)
    broad, dry = clouds(luck, 3), clouds(luck, 6)
    s.high += 11 * broad + 4 * clouds(luck, 16)
    tones = [light(c) for c in ((98, 78, 58), (86, 68, 50), (108, 88, 66), (92, 71, 50))]
    for size in np.sort(np.concatenate([luck.uniform(4, 10, 9000), luck.uniform(9, 22, 1500), luck.uniform(20, 42, 130)])):
        x, y = luck.random(2) * s.wide
        up = 11 * s.at(broad, x, y) - size * luck.uniform(.05, .30)
        shade = 1 + .16 * s.at(dry, x, y)
        s.put(x, y, luck.uniform(0, 6.3), size * 1.45, stone(luck, size, up, [t * shade for t in tones], .42, 3.0, .3))
    # Trodden smooth between them, and a few pebbles and bits of straw.
    s.high = .45 * s.high + .55 * gaussian_filter(s.high, 5, mode="wrap")
    s.colour = np.stack([.35 * s.colour[..., k] + .65 * gaussian_filter(s.colour[..., k], 3, mode="wrap") for k in range(3)], -1)
    greys = [light(c) for c in ((126, 113, 95), (112, 102, 88), (136, 119, 97))]
    for x, y, size in spread(luck, s.wide, luck.uniform(5, 19, 110)):
        s.put(x, y, luck.uniform(0, 6.3), size * 1.5, stone(luck, size, s.at(s.high, x, y) - 1, greys, .5))
    for _ in range(60):
        x, y = luck.random(2) * s.wide
        s.put(x, y, luck.uniform(0, 6.3), 60, twig(luck, luck.uniform(30, 90), luck.uniform(2.5, 4), s.at(s.high, x, y) + 1, light((150, 128, 84))))
    return s, dict(relief=.8, deep=.65)


def gravel(luck):
    s = Sheet(2.2, light((82, 73, 60)), -9)
    s.high += 3 * clouds(luck, 14)
    tones = [light(c) for c in ((130, 120, 106), (116, 107, 95), (146, 130, 108), (118, 102, 85), (106, 98, 88), (136, 117, 98))]
    sizes = np.concatenate([luck.uniform(38, 66, 60), luck.uniform(20, 38, 330), luck.uniform(10, 20, 1300), luck.uniform(5, 10, 3200)])
    for x, y, size in spread(luck, s.wide, sizes, .90, 30):
        s.put(x, y, luck.uniform(0, 6.3), size * 1.5, stone(luck, size, -size * .22 + luck.uniform(-3, 3), tones, .55, 3.2))
    return s, dict(relief=.9, deep=.95)


def facets(luck, many, wide, lean, flat, bow=.55):
    """Broken faces, one beside the other, each a plane of its own; `flat`: how much wider than high they lie; `bow`: how
    round they are. Round ones look like scales on a mountain."""
    at = luck.random((many, 2)) * (SIDE / flat, SIDE) if flat != 1 else luck.random((many, 2)) * SIDE
    # Two rows of copies make it repeat in the direction that was drawn out.
    tree = cKDTree(at, boxsize=(SIDE / flat, SIDE))
    rows, cols = np.mgrid[0:SIDE, 0:SIDE].astype("f4")
    q = np.stack([(cols / flat).ravel() % (SIDE / flat), rows.ravel()], 1)
    _, near = tree.query(q, k=11, workers=-1)
    tilt, up = luck.normal(0, lean, (many, 2)).astype("f4"), luck.normal(0, .35, many).astype("f4")
    best, who = np.full(len(q), 1e9, "f4"), np.zeros(len(q), int)
    for k in range(11):
        i = near[:, k]
        d = q - at[i]
        d -= np.round(d / (SIDE / flat, SIDE)) * (SIDE / flat, SIDE)
        d = d.astype("f4") / wide
        high = up[i] + (d * tilt[i]).sum(1) + bow * (d ** 2).sum(1)
        better = high < best
        best, who = np.where(better, high, best), np.where(better, i, who)
    return -best.reshape(SIDE, SIDE), who.reshape(SIDE, SIDE)


def rock(luck):
    s = Sheet(5.4, (0, 0, 0), 0)
    # Higher than wide, as rock splits on a wall: buttresses, faces on them, and splinters.
    large, who = facets(luck, 26, SIDE / 5, 1.3, .6, .10)
    middle, _ = facets(luck, 150, SIDE / 12, 1.1, .6, .12)
    small, which = facets(luck, 1100, SIDE / 33, .9, .8, .3)
    seams = clouds(luck, 5)
    # Here and there a face broke off smooth.
    broken = soft(-.35, .45, seams)
    high = 100 * large + 52 * middle + 24 * small * broken + 7 * clouds(luck, 20) * broken
    s.high = gaussian_filter(high.astype("f4"), 1.8, mode="wrap")
    tones = np.stack([light(c) for c in ((126, 124, 121), (112, 112, 113), (142, 137, 129), (120, 116, 110))])
    tone = tones[luck.integers(0, 4, 26)][who] * luck.uniform(.88, 1.12, 26)[who][..., None]
    tone = tone * (1 + (luck.uniform(-.11, .11, 1100)[which] * broken))[..., None]
    s.colour = np.stack([gaussian_filter(tone[..., k].astype("f4"), 2.5, mode="wrap") for k in range(3)], -1) * (1 + .10 * seams)[..., None]
    return s, dict(relief=.62, deep=.80, edge=.30)


def snow(luck):
    s = Sheet(3.6, light((232, 236, 242)), 0)
    s.high += 26 * clouds(luck, 3, steps=3, rough=.32)
    return s, dict(relief=.8, deep=.12)


# The layers of the ground in their order, each with the mean colour (as light) that the land's tints were chosen for.
SOIL = {"turf": (turf, (.1092, .0923, .0485)), "leaves": (leaves, (.140, .094, .041)), "earth": (earth, (.088, .061, .036)),
        "gravel": (gravel, (.1658, .1398, .1112)), "rock": (rock, (.150, .141, .133)), "snow": (snow, (.66, .69, .74))}


def finished(s, relief, deep, edge=.16):
    """Light that doesn't reach the hollows, worn edges a little paler, and which way each point faces."""
    lit = np.ones((SIDE, SIDE), "f4")
    worn = np.zeros((SIDE, SIDE), "f4")
    for reach, much in ((4, .5), (14, .8), (42, .7)):
        below = gaussian_filter(s.high, reach, mode="wrap") - s.high
        below /= max(np.abs(below).std() * 2.2, 1e-6)
        lit *= 1 - deep * much * .55 * np.clip(below, 0, 1.4)
        worn += np.clip(-below, 0, 1.5) * (reach < 40) / 2
    lit = np.clip(lit, .10, 1)[..., None]
    # Shadow is not black: it goes towards a deep warm brown.
    colour = s.colour * (lit ** (.88, 1.0, 1.06)) * (1 + edge * worn)[..., None]
    fine = gaussian_filter(s.high, .7, mode="wrap") * s.per * relief
    slopes = [(np.roll(fine, -1, a) - np.roll(fine, 1, a)) / 2 for a in (1, 0)]
    long = np.sqrt(slopes[0] ** 2 + slopes[1] ** 2 + 1)
    return colour, np.stack([-one / long for one in slopes], -1)


# How rough each ground is from close by: the grain's height in mm, its light and dark, pits, and hairlines on a side.
CLOSE = {"earth": (.9, .10, .25, 0), "gravel": (.7, .09, .30, 0), "rock": (3.0, .08, .30, 60)}


def close_by(luck, s, tall, shade, pitted, lines):
    """The grain of what the large shapes are made of: without it the ground is one blur at the player's feet."""
    grain, fine = sand(luck, 2.0), sand(luck, .75)
    pits = soft(1.5, 2.6, sand(luck, 2.8)) * soft(-.6, .6, clouds(luck, 9))
    split = cracks(luck, lines, 4) * soft(.1, .7, clouds(luck, 5)) if lines else 0 * pits
    s.high = s.high + tall * (.5 * grain + .3 * fine - 1.6 * pits - 2.5 * split)
    s.colour = np.clip(s.colour * (1 + shade * (.6 * grain + .6 * fine) - pitted * pits - .4 * split)[..., None], .002, None)


def soil(name, to, tint):
    make, mean = SOIL[name]
    s, how = make(np.random.default_rng(1000 + list(SOIL).index(name)))
    if name in CLOSE:
        close_by(np.random.default_rng(3000 + list(SOIL).index(name)), s, *CLOSE[name])
    colour, faces = finished(s, **how)
    # Painted as it should look in the game; the land's tint for this layer comes on top there, so it is taken out here.
    colour = colour / np.asarray(tint, "f4")
    colour = colour * (np.asarray(mean, "f4") / colour.mean((0, 1)))
    low, top = np.percentile(s.high, (.5, 99.5))
    high = np.clip((s.high - low) / (top - low), 0, 1)
    b = np.dstack([.5 + .5 * faces, high]) * 255
    for kind, a in (("a", screen(colour)), ("b", b)):
        Image.fromarray(np.clip(a, 0, 255).round().astype("u1")).save(Path(to) / f"soil_{name}_{kind}.jpg", quality=92, subsampling=0)


def cells(luck, many, tall=1.0, warp=0.0, waves=6):
    """Plates that lie close together, `tall` times as high as wide: how far each point is from its plate's edge (0 there,
    1 about the middle), which plate it is on, and the plates' places. `warp` bends all edges by so many points."""
    size = np.array([SIDE, SIDE / tall])
    at = luck.random((many, 2)) * size
    for _ in range(3):              # Pushed apart, so that none is a splinter.
        d, near = cKDTree(at, boxsize=size).query(at, k=2)
        away = at - at[near[:, 1]]
        away -= np.round(away / size) * size
        at = (at + .35 * away) % size
    rows, cols = np.mgrid[0:SIDE, 0:SIDE].astype("f4")
    if warp:
        rows, cols = rows + warp * clouds(luck, waves), cols + warp * clouds(luck, waves)
    q = np.stack([cols.ravel() % SIDE, (rows / tall).ravel() % (SIDE / tall)], 1) % size
    d, near = cKDTree(at, boxsize=size).query(q, k=2, workers=-1)
    gap = (d[:, 1] - d[:, 0]) / np.sqrt(size.prod() / many)
    return np.clip(gap * 1.5, 0, 1).reshape(SIDE, SIDE).astype("f4"), near[:, 0].reshape(SIDE, SIDE)


def grain(luck, lines, knots=0, wild=1.0):
    """Wood grown in years, running down the picture: -1 to 1, light and dark lines that part around knots."""
    rows, cols = np.mgrid[0:SIDE, 0:SIDE].astype("f4") / SIDE
    across = cols + wild * (.006 * np.sin(2 * np.pi * (rows + .3 * np.sin(2 * np.pi * rows))) + .009 * stretched(luck, 6, 3))
    dark = np.zeros((SIDE, SIDE), "f4")
    for _ in range(knots):
        x, y, wide = *luck.random(2), luck.uniform(.007, .014)
        dx, dy = (cols - x + .5) % 1 - .5, (rows - y + .5) % 1 - .5
        d = np.hypot(dx / wide, dy / (wide * 1.5))
        across += np.sign(dx) * wide * 1.3 * np.exp(-(d / 2.6) ** 2)
        dark = np.maximum(dark, 1 - soft(.6, 1.1, d))
    a = 2 * np.pi * lines * across
    years = np.sin(a + 1.3 * np.sin(2 * np.pi * 3 * across)) * .6 + .4 * np.sin(2.0 * a + 2)
    return years * (1 - dark), dark


def stretched(luck, waves, along):
    """Soft noise drawn out down the picture: `waves` across, `along` down."""
    one = clouds(luck, waves, steps=3)
    many = max(1, round(waves / along))
    return np.stack([one[(np.arange(SIDE) // many)[r] % SIDE] for r in range(SIDE)]) if many > 1 else one


def oak_bark(luck):
    s = Sheet(1.3, (0, 0, 0), 0)
    edge, who = cells(luck, 190, 4.2, 26, 7)
    small, which = cells(luck, 1500, 1.8, 10, 14)
    plate = np.sqrt(np.clip(edge * 1.35, 0, 1))
    s.high = 15 * plate + 3.2 * soft(0, .5, small) * plate + 2 * clouds(luck, 9)
    s.high = gaussian_filter(s.high, 2.0, mode="wrap")
    base, top = light((74, 60, 47)), light((139, 122, 102))
    tone = base + (top - base) * (plate * .8 + .2 * soft(0, .6, small))[..., None]
    s.colour = tone * (luck.uniform(.84, 1.16, 190)[who] * luck.uniform(.92, 1.08, 1500)[which])[..., None]
    return s, dict(relief=.85, deep=.95, edge=.22)


def pine_bark(luck):
    s = Sheet(1.3, (0, 0, 0), 0)
    high = np.zeros((SIDE, SIDE), "f4")
    tone = np.broadcast_to(light((92, 60, 44)), (SIDE, SIDE, 3)).copy()
    colours = np.stack([light(c) for c in ((150, 104, 76), (128, 90, 70), (166, 116, 82), (118, 88, 74))])
    # Flakes in three layers, the upper ones fewer.
    for many, tall, part, up in ((420, 1.9, 1.0, 5), (260, 2.2, .72, 5), (150, 2.4, .42, 6)):
        edge, who = cells(luck, many, tall, 20, 8)
        here = (luck.random(many) < part)[who]
        on = here & (edge > .16)
        flake = np.sqrt(np.clip((edge - .16) * 3, 0, 1))
        high = np.where(on, high + up * flake, high)
        paint = colours[luck.integers(0, 4, many)][who] * (luck.uniform(.84, 1.14, many)[who] * (.78 + .22 * flake))[..., None]
        tone = np.where(on[..., None], paint, tone)
    s.high = gaussian_filter(high + 1.5 * clouds(luck, 10), 1.6, mode="wrap")
    s.colour = np.stack([gaussian_filter(tone[..., k], 1.2, mode="wrap") for k in range(3)], -1)
    return s, dict(relief=.95, deep=.95, edge=.20)


def cracks(luck, many, wide, warp=16):
    """Hairlines between broken pieces, 1 in the middle of a line and 0 half `wide` points beside it."""
    at = luck.random((many, 2)) * SIDE
    rows, cols = np.mgrid[0:SIDE, 0:SIDE].astype("f4")
    # Bent, or they would look like a drawing of cells.
    rows, cols = (one + warp * clouds(luck, 14) for one in (rows, cols))
    near, _ = cKDTree(at, boxsize=SIDE).query(np.stack([cols.ravel(), rows.ravel()], 1) % SIDE, k=2, workers=-1)
    return np.clip(1 - (near[:, 1] - near[:, 0]) / wide, 0, 1).reshape(SIDE, SIDE).astype("f4")


def sand(luck, size):
    """The grain of a broken face: noise that repeats, `size` points wide."""
    one = gaussian_filter(luck.standard_normal((SIDE, SIDE)).astype("f4"), size, mode="wrap")
    return one / one.std()


def stonework(luck):
    """Broken stone as it comes from the hill or out of an old wall: a few broad faces, worn round. From close by they
    have what makes stone stone: chipped edges, a sandy grain, pits, and here and there a hairline."""
    s = Sheet(1.6, (0, 0, 0), 0)
    large, who = facets(luck, 46, SIDE / 7, .55, 1.4)
    small, which = facets(luck, 420, SIDE / 20, .7, 1.2)
    chips, chip = facets(luck, 5200, SIDE / 70, .75, 1.2)
    broken = soft(-.2, .6, clouds(luck, 4))
    # Rough where it broke lately, smoother where the weather was at it longer.
    rough = .35 + .65 * soft(-.5, .6, clouds(luck, 6))
    grain, fine = sand(luck, 2.2), sand(luck, .8)
    pits = soft(1.5, 2.6, sand(luck, 3.4)) * rough
    lines = cracks(luck, 34, 5) * soft(.1, .7, clouds(luck, 5))
    s.high = gaussian_filter(34 * large + 7 * small * broken + 1.6 * clouds(luck, 26), 2, mode="wrap")
    s.high = s.high + 1.5 * gaussian_filter(chips, .8, mode="wrap") * rough + .34 * grain * rough + .16 * fine - 1.7 * pits - 2.6 * lines
    tones = np.stack([light(c) for c in ((134, 126, 113), (125, 118, 107), (142, 133, 118))])
    tone = tones[luck.integers(0, 3, 46)][who] * (luck.uniform(.92, 1.08, 46)[who] * (1 + luck.uniform(-.07, .07, 420)[which] * broken))[..., None]
    s.colour = np.stack([gaussian_filter(tone[..., k].astype("f4"), 2, mode="wrap") for k in range(3)], -1) * (1 + .07 * clouds(luck, 7))[..., None]
    # Single grains, darker and paler, and the paler dust of the chips.
    s.colour *= (1 + luck.uniform(-.06, .06, 5200)[chip] * rough + .045 * grain + .05 * fine - .30 * pits - .45 * lines)[..., None]
    s.colour = np.clip(s.colour, .002, None)
    return s, dict(relief=.60, deep=.60, edge=.26)


BOARDS = 16         # one below the other in the picture of boards


def boards(luck):
    s = Sheet(2.0, (0, 0, 0), 0)
    high, colour = np.zeros((SIDE, SIDE), "f4"), np.zeros((SIDE, SIDE, 3), "f4")
    tones = [light(c) for c in ((142, 112, 78), (128, 98, 68), (154, 124, 88), (116, 92, 68), (136, 104, 70))]
    tall = SIDE // BOARDS
    for k in range(BOARDS):
        years, dark = grain(luck, 26, 7)
        # The picture of grain runs down; a board lies along, and shows a strip of it.
        first = luck.integers(SIDE - tall)
        years, dark = (a.T[first:first + tall] for a in (years, dark))
        v = (np.arange(tall) + .5) / tall
        rim = np.minimum(v, 1 - v)[:, None]
        round_ = np.sqrt(np.clip(rim / .06, 0, 1))
        at = np.s_[k * tall:(k + 1) * tall]
        high[at] = 7 * round_ + .55 * years - 1.2 * dark
        tone = tones[luck.integers(len(tones))] * luck.uniform(.86, 1.12)
        colour[at] = tone * ((1 + .11 * years) * (1 - .55 * dark) * (.55 + .45 * round_))[..., None]
    s.high, s.colour = high + .8 * clouds(luck, 6), colour * (1 + .08 * clouds(luck, 3))[..., None]
    return s, dict(relief=.8, deep=.8, edge=.12)


def beam(luck):
    """Old timber out of doors: silver brown, with long cracks where it dried."""
    s = Sheet(1.2, (0, 0, 0), 0)
    years, dark = grain(luck, 22, 4, 1.6)
    cracks = np.zeros((SIDE, SIDE), "f4")
    rows, cols = np.mgrid[0:SIDE, 0:SIDE].astype("f4")
    for _ in range(26):
        x, y, long, wide = luck.random() * SIDE, luck.random() * SIDE, luck.uniform(200, 800), luck.uniform(3, 8)
        dy = (rows - y + SIDE / 2) % SIDE - SIDE / 2
        dx = (cols - x - 14 * np.sin(dy / 130 + x) + SIDE / 2) % SIDE - SIDE / 2
        cracks = np.maximum(cracks, 1 - soft(.3, 1, np.abs(dx) / (wide * np.sqrt(np.clip(1 - (dy / long) ** 2, 1e-3, 1)))))
    s.high = 1.0 * years - 2 * dark - 7 * cracks + 1.6 * clouds(luck, 5)
    tone = light((126, 108, 88)) * (1 + .15 * years + .10 * clouds(luck, 4))[..., None]
    s.colour = tone * ((1 - .5 * dark) * (1 - .72 * cracks))[..., None]
    return s, dict(relief=.9, deep=.7, edge=.12)


def cloth(luck):
    """Coarse linen: threads go over and under each other, some thicker than others."""
    s = Sheet(.55, (0, 0, 0), 0)
    many = 128
    rows, cols = np.mgrid[0:SIDE, 0:SIDE].astype("f4") * many / SIDE
    r, c = rows.astype(int), cols.astype(int)
    thick = 1 + .22 * luck.normal(0, 1, (2, many)).clip(-1.5, 1.5)
    tone = 1 + .10 * luck.normal(0, 1, (2, many)).clip(-2, 2)
    over = (r + c) % 2
    lift = np.where(over, np.cos((cols - c - .5) * np.pi), np.cos((rows - r - .5) * np.pi))
    body = np.where(over, np.cos((rows - r - .5) * 2.7 / thick[0][r]), np.cos((cols - c - .5) * 2.7 / thick[1][c]))
    s.high = gaussian_filter((.9 * lift * np.clip(body, 0, 1)).astype("f4"), 1.0, mode="wrap") + .5 * clouds(luck, 5)
    shade = np.where(over, tone[0][r], tone[1][c]) * (.72 + .28 * np.clip(body, 0, 1))
    s.colour = light((150, 130, 100)) * (shade * (1 + .07 * clouds(luck, 3)))[..., None]
    return s, dict(relief=1.0, deep=.7, edge=.10)


def iron(luck):
    """Forged iron: flat blows of the hammer beside each other, brown where it rusts."""
    s = Sheet(.8, (0, 0, 0), 0)
    blows, who = facets(luck, 520, SIDE / 23, .16, 1)
    s.high = gaussian_filter(3 * blows, 14, mode="wrap") + .25 * clouds(luck, 40)
    rust = soft(.30, 1.25, clouds(luck, 5, steps=5, rough=.6))
    steel, brown = light((78, 76, 75)), light((112, 72, 46))
    s.colour = (steel + (brown - steel) * rust[..., None] * .7) * (1 + .06 * clouds(luck, 9))[..., None]
    s.high += rust * .5
    return s, dict(relief=.9, deep=.18, edge=.10)


def ash(luck):
    s = Sheet(1.3, light((112, 106, 100)), 0)
    s.high += 8 * clouds(luck, 5)
    ground = s.high.copy()
    s.colour *= (1 + .14 * clouds(luck, 8))[..., None]
    coals, flakes = [light(c) for c in ((38, 35, 34), (50, 45, 42))], [light(c) for c in ((128, 122, 115), (92, 86, 80))]
    for x, y, size in spread(luck, s.wide, np.concatenate([luck.uniform(9, 26, 90), luck.uniform(3, 9, 700)]), .9):
        s.put(x, y, luck.uniform(0, 6.3), size * 1.5, stone(luck, size, s.at(ground, x, y) - size * .3, coals if luck.random() < .6 else flakes, .6, 5.0, .5))
    return s, dict(relief=.8, deep=.8)


def needles(luck):
    s = Sheet(.9, light((62, 44, 30)), 0)
    s.high += 5 * clouds(luck, 7)
    tones = [light(c) for c in ((136, 90, 50), (112, 72, 42), (152, 110, 66), (96, 66, 42))]
    for i in range(5200):
        x, y = luck.random(2) * s.wide
        long = luck.uniform(35, 75)
        s.put(x, y, luck.uniform(0, 6.3), long * .56, twig(luck, long, luck.uniform(1.8, 2.8), i * .0022 + luck.uniform(0, 2), tones[luck.integers(4)] * luck.uniform(.8, 1.15)))
    return s, dict(relief=.8, deep=.85)


# What stones, trunks and things wear: how it is made, its mean colour as light, the points along a side of its
# picture, how rough it is, and how much of it is metal.
WORN = {"oak_bark": (oak_bark, (.080, .060, .042), 2048, .88, 0), "pine_bark": (pine_bark, (.098, .057, .035), 2048, .82, 0),
        "stonework": (stonework, (.126, .112, .093), 2048, .80, 0), "boards": (boards, (.150, .102, .062), 1024, .74, 0),
        "beam": (beam, (.130, .097, .068), 1024, .78, 0), "cloth": (cloth, (.205, .155, .098), 1024, .92, 0),
        "iron": (iron, (.058, .048, .042), 1024, .52, .75), "earth_heap": (earth, (.092, .062, .038), 1024, .92, 0),
        "ash": (ash, (.115, .106, .097), 1024, .94, 0), "needles": (needles, (.125, .070, .036), 1024, .88, 0)}


def worn(name, to):
    """The four pictures of one of them, as brook_files.pictures leaves those of a scan."""
    make, mean, side, rough, metal = WORN[name]
    s, how = make(np.random.default_rng(2000 + list(WORN).index(name)))
    colour, faces = finished(s, **how)
    colour = colour * (np.asarray(mean, "f4") / colour.mean((0, 1)))
    low, top = np.percentile(s.high, (.2, 99.8))
    high = np.clip((s.high - low) / (top - low), 0, 1)
    shade = np.clip(1 - .5 * np.clip((gaussian_filter(s.high, 14, mode="wrap") - s.high) / max(s.high.std(), 1e-6), 0, 1.4), 0, 1)
    up = np.sqrt(np.clip(1 - (faces ** 2).sum(-1), 0, 1))
    pale = colour.mean(-1) / colour.mean()
    for kind, a, end in (("colour", screen(colour), "jpg"), ("normal", 255 * (.5 + .5 * np.dstack([faces[..., 0], -faces[..., 1], up])), "jpg"),
                         ("arm", 255 * np.dstack([shade, np.clip(rough + .08 * (1 - high), 0, 1), np.full_like(high, metal) * np.clip(1.3 - .3 * pale, 0, 1)]), "jpg"), ("height", 255 * high, "png")):
        picture = Image.fromarray(np.clip(a, 0, 255).round().astype("u1"))
        picture = picture if side == SIDE else picture.resize((side, side), Image.LANCZOS)
        picture.save(Path(to) / f"{name}_{kind}.{end}", **(dict(quality=93, subsampling=0) if end == "jpg" else {}))


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "unreal/Make"))
    import land_numbers
    for k, one in enumerate(SOIL):
        if one in (sys.argv[2:] or SOIL):
            soil(one, sys.argv[1], land_numbers.SOIL[k][1])
    for one in WORN:
        if one in (sys.argv[2:] or WORN):
            worn(one, sys.argv[1])
