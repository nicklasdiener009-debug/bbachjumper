"""The great oak of the Greatwood: one tree of 27 m with a hollow trunk, arched roots and an old stump beside it. Its
lines come from world/great_oak.py, which also says what stops a body. Written like all plants: x north, y up, z east."""
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import great_oak as place  # noqa: E402
import plants  # noqa: E402
import trees  # noqa: E402
from trees import UP, unit  # noqa: E402

NAME = place.MODEL.rsplit("/")[-1]
ONE = dict(seed=place.SEED, tall=27.0, wide=18.5, thick=1.75, clear=5.2, lean=(.02, -.03), wild=.75, beard=1.0, knobs=15, uneven=.22, goals=15000, crooked=.07, leaf=1.25)
CROWN, WOOD = 76_000, 210_000
JOIN = 5.0                                              # so high the own trunk reaches


def north(line):
    return line[:, [2, 1, 0]]


def wood(skin, normal, uv, tri):
    n = len(skin)
    return skin, normal, uv, tri, np.zeros(n)


def sheet(skin, uv, out):
    """A grid of corners (rows, columns, 3) as one skin that looks to `out`, a point the other way or a function."""
    n, m = skin.shape[:2]
    normal = unit(np.cross(np.gradient(skin, axis=1), np.gradient(skin, axis=0)))
    way = np.sign(np.sum(normal * out, -1).mean()) or 1
    i, j = np.mgrid[0:n - 1, 0:m - 1]
    q = (i * m + j).ravel()
    tri = np.concatenate([np.stack([q, q + 1, q + m], 1), np.stack([q + 1, q + m + 1, q + m], 1)])
    return wood(skin.reshape(-1, 3), (normal * way).reshape(-1, 3), uv.reshape(-1, 2), tri if way > 0 else tri[:, ::-1])


def trunk(middle, radius):
    """The foot of the trunk, hollow, with a mouth one can walk in by. `middle`, `radius`: the grown trunk above it."""
    y = np.concatenate([np.linspace(-.6, 2.0, 44), np.linspace(2.06, JOIN, 34)])
    u = np.linspace(0, 1, 181)
    gate = np.pi / 2 - place.MOUTH                       # from north towards east, as the axes here are
    half = place.mouth(np.maximum(y, 0)) / (place.HOLLOW + .3)
    a = gate + half[:, None] + (2 * np.pi - 2 * half[:, None]) * u[None]
    level = np.repeat(y[:, None], len(u), 1)
    foot = np.exp(-np.maximum(level, 0) / .95)
    swell = sum(np.exp(-(((a - (np.pi / 2 - np.radians(way)) + np.pi) % (2 * np.pi) - np.pi) / (.20 + .06 * thick)) ** 2) * thick for way, _, thick, *_ in place.ROOTS)
    r = place.TRUNK * (1 - .045 * np.maximum(level, 0)) + foot * (.14 + 1.55 * swell) + .07 * np.cos(a * 7 + level * .8) + .035 * np.cos(a * 17 - level * 1.7)
    # Above it goes over into the trunk that has grown.
    at = np.stack([np.interp(y, middle[:, 1], middle[:, k]) for k in (0, 2)], 1) * trees_smooth(.5, JOIN, y)[:, None]
    top = np.interp(y, middle[:, 1], radius)[:, None] * (1.05 - .27 * trees_smooth(JOIN - .8, JOIN, y)[:, None])
    w = trees_smooth(2.2, JOIN - .2, level)
    r = r * (1 - w) + top * (1 + .03 * np.cos(a * 7 + level * .8)) * w
    skin = lambda r_: np.stack([at[:, :1] + np.cos(a) * r_, level, at[:, 1:] + np.sin(a) * r_], -1)
    bumps = trees.wobble(skin(r).reshape(-1, 3) * 1.6, 77).reshape(r.shape)
    edge = np.minimum(1, np.minimum(u, 1 - u)[None] * 30)
    r = r * (1 + .05 * bumps * edge)
    outer = skin(r)
    out = np.stack([np.cos(a), 0 * a, np.sin(a)], -1)
    uv = lambda r_: np.stack([a * 1.9, level], -1)
    parts = [sheet(outer, uv(r), out)]
    # Inside: a room that closes above the head of a grown person, its walls in long folds.
    low = y < place.CEILING
    dome = np.sqrt(np.clip(1 - (np.maximum(y[low], 0) / place.CEILING) ** 3, 0, 1))[:, None]
    inside = (place.HOLLOW * dome + .05 * np.cos(a[low] * 9 + level[low]) * edge * dome)
    inner = np.stack([np.cos(a[low]) * inside, level[low], np.sin(a[low]) * inside], -1)
    parts.append(sheet(inner, uv(inside)[low] * [.8, 1], -out[low]))
    # The lips of the mouth: rounded, from the outside in.
    gate_rows = np.flatnonzero(y < 1.99)
    for side in (0, -1):
        t = np.linspace(0, 1, 7)[None, :, None]
        a0, b0 = outer[gate_rows, side][:, None], inner[gate_rows, side][:, None]
        toward = np.array([-np.sin(gate), 0, np.cos(gate)]) * (1 if side == 0 else -1)
        lip = a0 + (b0 - a0) * t + toward * np.sin(t * np.pi) * -.07
        parts.append(sheet(lip, np.stack(np.broadcast_arrays(t[..., 0] * .6, y[gate_rows, None]), -1), -toward))
    return parts


def trees_smooth(a, b, v):
    t = np.clip((v - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def branch(line, radius, seed):
    p, n, uv, tri = trees.tube(line, radius, False, seed)
    return wood(p, n, uv, tri)


def coat(h, line, radius, much, seed):
    """Moss on the back of a root: a soft skin with a ragged edge, and its stars."""
    rng, many = np.random.default_rng(seed), len(line)
    way = unit(np.gradient(line, axis=0))
    side = unit(np.cross(way, UP))
    up = np.cross(side, way)
    ends = np.clip(np.minimum(np.arange(many), np.arange(many)[::-1]) / 5, .05, 1)
    a = np.linspace(-1, 1, 9)[None] * (rng.uniform(.55, 1.05, many) * ends * much)[:, None]
    out = up[:, None] * np.cos(a)[..., None] + side[:, None] * np.sin(a)[..., None]
    skin = line[:, None] + out * (radius[:, None] * 1.07 + .030 * np.cos(np.linspace(-1.6, 1.6, 9)) + rng.normal(0, .006, a.shape))[..., None]
    r, q = (v.ravel() for v in np.meshgrid(np.arange(many - 1), np.arange(8), indexing="ij"))
    e = r * 9 + q
    tri = np.concatenate([np.stack([e, e + 1, e + 9], 1), np.stack([e + 1, e + 10, e + 9], 1)])
    h.add(skin.reshape(-1, 3), out.reshape(-1, 3), tri, plants.GREEN, rng.uniform(.5, .8, a.size))
    for _ in range(int(150 * np.linalg.norm(np.diff(line, axis=0), axis=1).sum())):
        k, b = rng.integers(1, many - 1), rng.uniform(-.9, .9)
        h.leaf(skin[k, int((b + 1) * 4)] + rng.normal(0, .03, 3) * [1, 0, 1], rng.uniform(0, 6.3), rng.uniform(.4, 1.3), rng.uniform(.03, .055), .018, plants.GREEN if rng.random() < .8 else plants.DEEP, rng.uniform(.6, 1.1))


def stump(h):
    x, z, wide, high = place.STUMP
    middle = np.array([z, 0, x])
    a, y = np.linspace(0, 2 * np.pi, 97), np.linspace(-.5, high, 14)[:, None]
    r = wide * (1 + .06 * np.cos(a * 5 + 1) + .03 * np.cos(a * 11)) + .5 * np.exp(-np.maximum(y, 0) / .16) * (np.abs(np.cos(a * 3.5)) ** 3 * .8 + .1)
    out = np.stack([np.cos(a), 0 * a, np.sin(a)], -1)[None]
    bark = sheet(middle + np.stack([np.cos(a) * r, np.broadcast_to(y, r.shape), np.sin(a) * r], -1), np.stack([np.broadcast_to(a * 1.3, r.shape), np.broadcast_to(y, r.shape)], -1), out)
    # The cut: flat enough to build on, its rings light and dark, a crack to the middle.
    rings = np.linspace(0, 1, 34)
    p = np.stack([np.outer(rings, np.cos(a) * r[-1]), np.full((34, 97), high - .004), np.outer(rings, np.sin(a) * r[-1])], -1)
    i, j = np.mgrid[0:33, 0:96]
    q = (i * 97 + j).ravel()
    light = np.where(np.arange(34) % 2, .95, .72)[:, None] * np.where(np.abs(a - 2.1) < .05, .35, 1)
    h.add(middle + p.reshape(-1, 3), np.tile(UP, (p.size // 3, 1)), np.concatenate([np.stack([q, q + 1, q + 97], 1), np.stack([q + 1, q + 98, q + 97], 1)]), plants.STRAW, light.ravel())
    return bark


def make():
    rng = np.random.default_rng(ONE["seed"])
    at, parent = trees.grow(rng, ONE)
    r, carried = trees.thickness(at, parent, ONE)
    parts, first = [], True
    for k, (run, side) in enumerate(trees.chains(parent, r)):
        points, radius = at[run].copy(), r[run].copy()
        if side and len(run) > 1:
            radius[0] = radius[1]
        if first:
            first = False
            parts += [(np.inf, *part) for part in trunk(points, radius)]
            keep = points[:, 1] > JOIN - 1.5
            points, radius = points[keep], radius[keep]
            radius *= .78 + .22 * trees_smooth(JOIN - 1.4, JOIN - .2, points[:, 1])
        if len(points) < 2 or radius.max() < trees.THIN[1]:
            continue
        radius[-1] *= .35
        thick = radius.max()
        p, n, uv, tri = trees.tube(points, radius, False, ONE["seed"] + k)
        sway = np.clip(1 - np.repeat(radius, len(p) // len(points)) / .12, 0, 1) ** 2
        parts.append((thick, p, n, uv, tri, sway))
    h = plants.Herb(ONE["seed"])
    for k in range(len(place.ROOTS)):
        line, radius = place.root(k, 90)
        line = north(line)
        parts.append((np.inf, *branch(line, radius, 400 + k)))
        above = line[:, 1] > -radius * .2
        last = np.flatnonzero(above)[-1]
        coat(h, line[6:int(last * .82)], radius[6:int(last * .82)], 1.0, 500 + k)
        # Two thinner ones leave it.
        for j, start in enumerate((34, 52)):
            t, turn = np.linspace(0, 1, 26)[:, None], (1 if (j + k) % 2 else -1)
            way = unit(line[start + 4] - line[start])
            go = unit(way * 1.0 + np.cross(UP, way) * .95 * turn) * [1, 0, 1]
            long = 3.4 - j * 1.1
            small = line[start] * (1 - t ** 1.25) ** 1.2 * [0, 1, 0] + line[start] * [1, 0, 1] + go * t * long + UP * (.05 * np.sin(t * 9) - .30 * t ** 2)
            parts.append((np.inf, *branch(small, radius[start] * .48 * (1 - t[:, 0]) ** .8 + .018, 600 + 10 * k + j)))
    for k, (line, radius) in enumerate(place.cellar_roof()):
        parts.append((np.inf, *branch(north(line), radius, 800 + k)))
        coat(h, north(line), radius, 1.5, 830 + k)
    parts.append((np.inf, *stump(h)))
    bark = trees.joined(trees.thickest(parts, WOOD))
    crown = trees.crowned(at, parent, carried, ONE, 0, CROWN)
    return {"Bark": bark, "Twig": crown, "Herb": h.done()["Herb"]}


if __name__ == "__main__":
    print(trees.write(make(), Path(sys.argv[1])))
