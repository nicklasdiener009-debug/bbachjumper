"""Rocks in our own design: a few large faces with edges worn round, and a calm surface (surfaces.py). In metres, y up, foot at 0."""
import numpy as np

import trees
from trees import unit

METRES = 1.6        # of stone in one picture of it


def cube(side):
    """The directions of a ball, laid out on the six faces of a cube: (faces, side, side, 3)."""
    t = np.tan(np.linspace(-np.pi / 4, np.pi / 4, side))
    a, b = np.meshgrid(t, t, indexing="ij")
    one = np.ones_like(a)
    return np.stack([unit(np.stack(q, -1).reshape(-1, 3)).reshape(side, side, 3) for s in (1, -1)
                     for q in ((s * one, a, b), (a, s * one, b), (a, b, s * one))])


def rock(seed, size, faces=13, side=22, worn=15, square=False, metres=METRES):
    """A stone of `faces` broken faces whose edges the weather took; the larger `worn`, the sharper. `size`: from end to
    end along x, y and z. `square`: it fills its box, as a crag must that stops a body as a box. `metres`: of
    stone in one picture."""
    rng = np.random.default_rng(seed)
    way = unit(rng.normal(size=(200, 3)))
    # Faces that look away from each other: each new one where it is loneliest.
    pick = [0]
    while len(pick) < faces:
        pick.append(int(np.argmin((way @ way[pick].T).max(1) + rng.uniform(0, .25, 200))))
    way, far = way[pick], rng.uniform(.80, 1.12, faces)
    # It lies on a broad face.
    way, far = np.concatenate([way, [[0, -1, 0]]]), np.append(far, .72)
    if square:
        axes = np.concatenate([np.eye(3), -np.eye(3)])
        way = np.concatenate([way, unit(axes + rng.normal(0, .12, (6, 3)))])
        far = np.concatenate([far * 1.22, np.full(6, .82)])
    lumps, turn = unit(rng.normal(size=(5, 3))) * rng.uniform(2, 5, (5, 1)), rng.uniform(0, 6.3, 5)

    def skin(d):
        reach = (np.clip(d @ way.T, 0, None) / far) ** worn
        return d * (reach.sum(-1) ** (-1 / worn) * (1 + .014 * np.sin(d @ lumps.T + turn).sum(-1)))[..., None]

    d = cube(side)
    p = skin(d)
    low, high = p.min((0, 1, 2)), p.max((0, 1, 2))
    scale = np.asarray(size) / (high - low)
    place = lambda d: (skin(d) - [(low[0] + high[0]) / 2, low[1], (low[2] + high[2]) / 2]) * scale
    # How it faces, from two steps aside, so that no seam shows between the six sheets.
    one = unit(np.cross(d.reshape(-1, 3), [.36, .48, .80])).reshape(d.shape)
    two = np.cross(d, one)
    aside = lambda q: place(unit((d + q * .012).reshape(-1, 3)).reshape(d.shape)) - place(unit((d - q * .012).reshape(-1, 3)).reshape(d.shape))
    n = np.cross(aside(one), aside(two))
    p = place(d)
    n = unit((n * np.sign((n * d).sum(-1, keepdims=True))).reshape(-1, 3))
    # The picture is laid on from the side each sheet looks to.
    uv = np.stack([p[k][..., [q for q in range(3) if q != k % 3]] for k in range(6)]) / metres + rng.random(2)
    k = (np.arange(side - 1)[:, None] * side + np.arange(side - 1)).ravel()
    i = np.concatenate([np.stack([k, k + 1, k + side + 1], 1), np.stack([k, k + side + 1, k + side], 1)])
    i = np.concatenate([i + sheet * side * side for sheet in range(6)])
    p = p.reshape(-1, 3)
    wrong = (np.cross(p[i[:, 1]] - p[i[:, 0]], p[i[:, 2]] - p[i[:, 0]]) * n[i[:, 0]]).sum(1) < 0
    i[wrong] = i[wrong][:, ::-1]
    return p, n, uv.reshape(-1, 2), i


ROCKS = [f"rock_{k}" for k in range(1, 8)]
CRAGS = [f"crag_{k}" for k in range(1, 7)]
SIZES = [(1.0, .60, 1.2), (1.05, .66, 1.5), (1.4, .78, 1.55), (1.15, .98, 1.6), (1.5, .80, 1.9), (1.45, 1.05, 1.7), (1.2, .74, 1.65)]
LARGE = [(3.3, 1.5, 2.3), (3.2, 1.3, 2.6), (2.1, 1.1, 2.1), (2.0, 1.75, 2.1), (3.0, 1.2, 1.85), (2.8, 1.3, 2.1)]
STONES = {**{name: dict(seed=10 + k, size=size) for k, (name, size) in enumerate(zip(ROCKS, SIZES))},
          **{name: dict(seed=30 + k, size=size, faces=22, side=34, worn=22, square=True, metres=2.8) for k, (name, size) in enumerate(zip(CRAGS, LARGE))}}
# The ore places: a rock pressed flat, by the seed of its veins.
ORES = {"ore_1": ("rock_7", 51), "ore_2": ("rock_3", 52), "ore_3": ("rock_5", 53)}


def stone(name):
    return rock(**STONES[name])


def ledge(part, seed, high=.31):
    """A rock pressed flat, with ore along its cracks: red at a corner says how much."""
    p, n, uv, i = part
    q = p * 2.1 + seed
    # Thin sheets through the rock where two soft fields cross zero, wider in some places than in others.
    near = np.minimum(abs(trees.wobble(q, seed)), abs(trees.wobble(q * 1.7, seed + 1)) * 1.3)
    much = np.clip(1.5 - near / (.035 + .065 * np.clip(trees.wobble(p, seed + 2) + .5, 0, 1)), 0, 1)
    p, n = p * [1.15, high / p[:, 1].max(), 1.15], unit(n * [1, 1.8, 1])
    return {"Ore": dict(p=p, n=n, uv=uv, i=i, c=np.stack([much, np.ones(len(p)), np.ones(len(p)), np.ones(len(p))], 1))}
