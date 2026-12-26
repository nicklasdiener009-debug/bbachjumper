"""The mountains round the land, shaped as water shapes them.

Every square of the rim sends its rain to its lowest neighbour. The more rain comes through a square, the flatter
the water has cut it: so valleys run together like the branches of a tree, slopes hang between them and ridges are
left where the slopes meet. Above, where the rock is bare, slopes hold steeper: there stand peaks and walls. This is
worked out for the land as it would end up, not year by year: from the way of the water follow the heights, from the
heights a new way of the water, some sixty times over, on squares of 16, then 8, then 4 m.

Only sums, products and square roots, so that every computer makes the same land (docs/decisions/world.md).
"""
import numpy as np
from scipy.ndimage import distance_transform_edt
from scipy.spatial import cKDTree

import pack

FROM = 2560             # metres from the middle where the mountains begin, more or less
FOOT, WALL = .70, 1.0  # how steep a slope is below, and how much more it is where the rock is bare
BARE = 125, 290         # heights between which grass slopes turn into rock
RAIN = 6000             # square metres from which on water cuts the slope down
BLOCKS = (26, 3.8), (10, 1.6), (5, .6)     # how large the blocks of broken rock are, and how far they stand out
SHELF = {"place": 30, "vein": 18}


def smooth(a, b, v):
    t = np.clip((v - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def up_from(way, own, base):
    """Heights when each square lies `own` above the next one on its `way`; where the way ends, at its `base`."""
    end = way == np.arange(len(way))
    h, on = np.where(end, base, own), way
    while (go := ~end[on] & ~end).any():
        h, on = np.where(go, h + h[on], h), np.where(go, on[on], on)
    return np.where(end, h, h + h[on])


def rain_on(way):
    """How many squares send their water through each square, itself included."""
    end = way == np.arange(len(way))
    many, on, go = np.ones(len(way)), way, ~end
    while go.any():
        more = np.bincount(on[go], many[go], len(way))
        go, on, many = go & ~end[on], on[on], many + more
    return many


def carve(h, fixed, base, cell, turns, hard, ribs, gentle, pick):
    """The land as water leaves it. `fixed` squares stay at `base`, and all water ends there."""
    rows, cols = h.shape
    here = np.arange(h.size).reshape(h.shape)
    round_ = [(a, b, cell * (1.0 if a == 0 or b == 0 else 2 ** .5)) for a in (-1, 0, 1) for b in (-1, 0, 1) if a or b]
    away = distance_transform_edt(~fixed) * cell
    foot = (.42 + .58 * smooth(0, 170, away)) * np.clip(hard, .7, 1.25) * np.clip(1 + ribs, .45, 1.7) * gentle
    for turn in range(turns):
        steepest, way, far = np.zeros(h.shape), here.copy(), np.zeros(h.shape)
        wide, names = np.pad(h, 1, constant_values=1e9), np.pad(here, 1)
        for k, (a, b, long) in enumerate(round_):
            cut = slice(1 + a, rows + 1 + a), slice(1 + b, cols + 1 + b)
            slope = (h - wide[cut]) / long * pick[k]
            best = slope > steepest
            steepest[best], way[best], far[best] = slope[best], names[cut][best], long
        way[fixed] = here[fixed]
        way = way.ravel()
        rain = rain_on(way).reshape(h.shape) * cell * cell
        steep = foot * (FOOT + WALL * smooth(*BARE, h + 100 * (hard - 1))) / np.sqrt(1 + rain / (RAIN * hard))
        new = up_from(way, (steep * far).ravel(), np.where(fixed, base, h).ravel()).reshape(h.shape)
        if turn % 3 == 0:                            # what is sharper than a square crumbles
            new = np.where(fixed, new, pack.gaussian_filter(new, .6))
        h = new
    return h


def between(a, rows, cols):
    """The height of a grid at places given in its squares."""
    i, j = np.clip(np.floor(rows).astype(int), 0, a.shape[0] - 2), np.clip(np.floor(cols).astype(int), 0, a.shape[1] - 2)
    v, u = np.clip(rows - i, 0, 1), np.clip(cols - j, 0, 1)
    return (a[i, j] * (1 - u) + a[i, j + 1] * u) * (1 - v) + (a[i + 1, j] * (1 - u) + a[i + 1, j + 1] * u) * v


def raise_up(h, r, calm, shelves, noise, resample, cell=2):
    """Puts the mountains on the rim of the land `h`, `r` metres from the middle.

    `calm`: metres to the nearest place that keeps its height (building land, road, river).
    `shelves`: metres to the edge of the nearest place that needs a level shelf, wherever it comes to lie.
    Gives the land and how much of a mountain each square is, 0 to 1."""
    fixed = (calm < cell) | (h <= 1) | (r < FROM + 95 * noise(600))
    away, (i, j) = distance_transform_edt(~fixed, return_indices=True)
    away *= cell
    hard = np.clip(1.06 + .30 * noise(640) + .14 * noise(180), .55, 1.75)
    ribs = .17 * noise(120), .13 * noise(40)
    draw = [np.clip(1 + .2 * noise(cell), .5, 1.6)[::2, ::2] for _ in range(8)]
    base, land = np.maximum(h, 0).astype(float), None
    start = 60 + away * (.5 + .08 * noise(120))
    for step, turns in ((8, 60), (4, 40), (2, 24)):
        part = slice(None, None, step), slice(None, None, step)
        still = away[part] < cell * step
        if land is None:
            land = start[part]
        else:
            n = len(h) // step
            land = resample(land, np.arange(n) / 2, np.arange(n) / 2).astype(float)
        gentle = .06 + .94 * smooth(0, 26, shelves[part])
        land = carve(np.where(still, base[part], land), still, base[part], cell * step, turns, hard[part].astype(float),
                     (ribs[0] + (ribs[1] if step < 8 else 0))[part].astype(float), gentle,
                     [d[:len(h) // step, :len(h) // step] for d in draw])
    # The squares have only eight directions, and one would see it: the land is bent a little.
    bend = smooth(0, 130, away) * smooth(10, 120, shelves)
    axis = np.arange(len(h), dtype=np.float32)
    rows = (axis[:, None] + bend * (11 * noise(260) + 2.5 * noise(72))) / 2
    cols = (axis[None, :] + bend * (11 * noise(260) + 2.5 * noise(72))) / 2
    is_mountain = smooth(0, 40, away).astype(np.float32)
    land = between(pack.gaussian_filter(land, .7).astype(np.float32), rows, cols)
    # High building land stands on a spur, not on a table, and the water has cut that as it cut the rest.
    fall = (.44 + .12 * noise(300)) * away + smooth(0, 60, away) * 12
    cut = land - pack.gaussian_filter(land[::4, ::4], 7).repeat(4, 0).repeat(4, 1)
    spur = pack.gaussian_filter(h[i, j], 12) - fall + .9 * smooth(0, 70, away) * pack.gaussian_filter(cut, 1.5)
    apart = np.clip(.5 + (land - spur) / 24, 0, 1)
    land = land * apart + spur * (1 - apart) + 12 * apart * (1 - apart)
    out = h * (1 - is_mountain) + land * is_mountain
    return layers(out, is_mountain * smooth(0, 14, shelves), noise, cell).astype(np.float32), is_mountain


def layers(h, where, noise, cell):
    """Bare rock breaks in layers: walls with ledges between them, tall ones and low ones."""
    gz, gx = np.gradient(pack.gaussian_filter(h, 3), cell)
    rock = smooth(.62, 1.0, pack.hypot(gx, gz)) * where
    h = h + rock * (7 * (1 - 1.7 * np.abs(noise(130))) + 3.2 * (1 - 1.7 * np.abs(noise(54))) + 1.0 * (1 - 1.7 * np.abs(noise(20))))
    lean = noise(240)
    for tall, part in ((30, .55), (11, .7), (4, .5)):
        at = h / tall + (.5 * lean + .2 * noise(80) + .1 * noise(20)) * min(1, tall / 16)
        whole = np.floor(at)
        h = h + (smooth(.45, .95, at - whole) - (at - whole)) * tall * rock * part * smooth(-.8, .4, noise(140))
    h = h + where * (.25 * noise(28) + .10 * noise(10))
    gz, gx = np.gradient(pack.gaussian_filter(h, 2), cell)
    rock = smooth(.7, 1.05, pack.hypot(gx, gz)) * where
    for size, out in BLOCKS:
        h = broken(h, size, out, rock, noise.rng, cell)
    return h


def broken(h, size, out, rock, rng, cell):
    """Rock splits along cracks: each block stands a little higher or lower than the next, and leans its own way."""
    many = len(h) * cell // size + 2
    middle = (np.stack(np.meshgrid(np.arange(many), np.arange(many), indexing="ij"), -1) + rng.uniform(.05, .95, (many, many, 2))).reshape(-1, 2) * size
    up, lean = rng.uniform(-out, out, len(middle)), rng.uniform(-.35, .35, (len(middle), 2))
    squares = np.flatnonzero(rock > .02)
    at = np.stack(np.divmod(squares, len(h)), 1) * float(cell)
    far, near = cKDTree(middle).query(at, k=2)
    own = near[:, 0]
    crack = 1 - np.clip((far[:, 1] - far[:, 0]) / (size * .12), 0, 1)
    off = at - middle[own]
    h = h.ravel().copy()
    h[squares] += (up[own] + off[:, 0] * lean[own, 0] + off[:, 1] * lean[own, 1] - .35 * out * crack) * rock.ravel()[squares]
    return h.reshape(rock.shape)
