"""Writes map pack 1. The layout is described in crates/terrain/PACK.md."""
import decimal
import functools
import hashlib

import numpy as np
from scipy.ndimage import correlate1d

TILE = 64           # heights along one side of a tile, 2 m apart
WATER = 16          # water levels along one side of a tile, 8 m apart
LAND = 8            # squares of 16 m along one side of a tile
DRY = -(10 ** 9)    # no water here
GROUNDS = ["grass", "forest", "heath", "rock", "sand", "road", "bed", "marsh", "flowers", "pale_rock", "red_rock", "snow"]
# Name, half the width in millimetres, height in millimetres: what stops a body.
PROPS = [("oak", 350, 6000), ("pine", 300, 9000), ("birch", 200, 6000), ("dead_tree", 300, 5000), ("boulder", 1100, 1500), ("stone", 500, 600)]
# Bushes that players pick, in maps that have any. They stop nobody: their box is empty.
BUSHES = ["hazel", "bramble", "shrub"]


@functools.lru_cache(maxsize=None)
def weights(sigma):
    """The filter's weights. Worked out in decimal, which gives the same on every computer: the exp of numpy and
    of the C library round otherwise on Windows, or on a processor with AVX-512, and then the land is another one."""
    half = int(4.0 * sigma + 0.5)
    far = -0.5 / (sigma * sigma)
    with decimal.localcontext() as exact:
        exact.prec = 40
        found = np.array([float(decimal.Decimal(far * (i * i)).exp()) for i in range(-half, half + 1)])
    return found / found.sum()


def hypot(a, b):
    """np.hypot asks the C library, and Windows rounds its last bit otherwise. A square root is exact everywhere."""
    a, b = np.asarray(a), np.asarray(b)
    if a.dtype.kind in "iu" and b.dtype.kind in "iu":
        a, b = a.astype(np.float64), b.astype(np.float64)
    return np.sqrt(a * a + b * b)


def gaussian_filter(a, sigma, mode="reflect", axes=None):
    """scipy's gaussian_filter with the weights above."""
    out = np.asarray(a)
    for axis in range(out.ndim) if axes is None else axes:
        out = correlate1d(out, weights(float(sigma)), axis, mode=mode)
    return out


def gaussian_filter1d(a, sigma, axis=-1, mode="reflect"):
    return gaussian_filter(a, sigma, mode, (axis,))


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def varints(values):
    """Unsigned numbers, 7 bits a byte, lowest first."""
    v = np.asarray(values, dtype=np.uint64).ravel()
    if not len(v):
        return b""
    size = 1
    while (v >> np.uint64(7 * size)).any():
        size += 1
    parts = np.stack([(v >> np.uint64(7 * i)) & np.uint64(127) for i in range(size)], 1).astype(np.uint8)
    used = np.ones(len(v), int)
    for i in range(1, size):
        used[(v >> np.uint64(7 * i)) > 0] = i + 1
    column = np.arange(size)[None, :]
    parts |= np.where(column < used[:, None] - 1, 128, 0).astype(np.uint8)
    return parts[column < used[:, None]].tobytes()


def signed(values):
    v = np.asarray(values, dtype=np.int64).ravel()
    return varints(((v << 1) ^ (v >> 63)).astype(np.uint64))


def text(s):
    return varints([len(s.encode())]) + s.encode()


def many(items):
    items = list(items)
    return varints([len(items)]) + b"".join(items)


def runs(a):
    """Neighbouring equal values as (how many, value)."""
    a = np.asarray(a).ravel()
    start = np.flatnonzero(np.r_[True, a[1:] != a[:-1]])
    return np.diff(np.r_[start, len(a)]), a[start]


def height_steps(a):
    """What is left after guessing each height from its west, south and south-west neighbour."""
    a = a.astype(np.int64)
    guess = np.zeros_like(a)
    guess[1:, 1:] = a[1:, :-1] + a[:-1, 1:] - a[:-1, :-1]
    guess[0, 1:] = a[0, :-1]
    guess[1:, 0] = a[:-1, 0]
    return a - guess


def tile(heights, ground, land, water, props):
    out = [signed(height_steps(heights))]
    for a in (ground, land):
        n, v = runs(a)
        out.append(varints(np.stack([n, v.astype(np.int64)], 1)))
    n, v = runs(water)
    out.append(varints(np.stack([n, np.where(v == DRY, 0, v - DRY)], 1)) if (v != DRY).any() else varints([n[0], 0]))
    out.append(varints([len(props)]) + varints(props))
    return b"".join(out)


def check(heights, ground, land, water, props, regions):
    """The writer refuses what the format can't hold, instead of writing something else."""
    side, wet = len(heights) // TILE, water[water != DRY]
    base, wide = int(heights.min()), side * TILE * 200
    assert heights.shape == (side * TILE,) * 2 == ground.shape and 1 <= side <= 64, "wrong size"
    assert land.shape == (side * LAND,) * 2 and water.shape == (side * WATER,) * 2, "wrong size"
    assert int(heights.max()) - base <= 65535 and abs(base) <= 1_000_000, "heights too far apart"
    assert not len(wet) or (wet.min() >= base and wet.max() - base < 65535), "water below or far above all land"
    assert ground.min() >= 0 and ground.max() < len(GROUNDS) and 0 <= land.min() and land.max() <= regions <= 255, "unknown kind or region"
    assert ((props >= 0) & (props < [len(PROPS) + len(BUSHES), wide, wide, 256, 256])).all(), "a tree or rock outside the map or its numbers"


def kinds(props):
    """The things that a map lists."""
    return PROPS + [(name, 0, 0) for name in BUSHES] * bool((props[:, 0] >= len(PROPS)).any())


def write(head, heights, ground, land, water, props):
    side = len(heights) // TILE
    check(heights, ground, land, water, props, len(head["regions"]))
    base = int(heights.min())
    # Water levels are counted from the lowest height too; 0 stays "dry".
    water = np.where(water == DRY, DRY, water - base + 1 + DRY)
    out = [b"FFMP", (1).to_bytes(2, "little"), varints([side]), signed([base]),
           many(map(text, head["regions"])), many(map(text, head["resources"])), many(map(text, head["site_kinds"])),
           many(text(i) + varints([k, r]) + signed([x, z]) + varints([pad]) for i, k, r, x, z, pad in head["sites"]),
           many(varints([s]) for s in head["starts"]),
           many(varints(d[:3]) + signed(d[3:]) for d in head["deposits"]),
           many(text(k) + signed([x, z]) for k, x, z in head["places"]),
           many(many(signed(p) for p in road) for road in head["roads"]),
           many(text(n) + varints([w, h]) for n, w, h in kinds(props))]
    cm = TILE * 200
    where = (props[:, 2] // cm) * side + props[:, 1] // cm
    order = np.lexsort((props[:, 4], props[:, 3], props[:, 0], props[:, 1], props[:, 2], where))
    props, where = props[order], where[order]
    first = np.searchsorted(where, np.arange(side * side + 1))
    local = props.copy()
    local[:, 1:3] %= cm
    for t in range(side * side):
        r, c = divmod(t, side)
        cut = lambda a, n: a[r * n:(r + 1) * n, c * n:(c + 1) * n]
        body = tile(cut(heights, TILE) - base, cut(ground, TILE), cut(land, LAND), cut(water, WATER), local[first[t]:first[t + 1]])
        out.append(varints([len(body)]) + body)
    return b"".join(out)
