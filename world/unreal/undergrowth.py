"""What stands between the trees and fills the open land: bushes, brambles, young trees. Made here, no scans.

Many of them are seen at once, so each has few materials, and comes in three steps: from 0, 25 and 60 m, like the trees'
(trees.FROM). Their leaves, but for those of a bush close by, are strips with a picture of a leafy branch (sprays.py); a step further off has the same
outline with fewer, larger ones. Their shadow is made of single leaves, which have no holes to look up. Written like trees.py: x north, y up,
z east, in metres; red at a corner is the leaf's tone, green how much light reaches it.
"""
import numpy as np

import sprays
from trees import SPRAYS, UP, boughs, unit

# Triangles of the three steps, and of the shadow.
STEPS = (3000, 800, 300)
SHADE = 220
# A bush close by has single leaves, and so many triangles.
NEAR = 6000
# Name: seed, which leaves (land_numbers.SPRAYS), height, half its width, stems. bow: how far the stems hang over; long: a spray.
KINDS = {
    "hazel_1": dict(seed=1, part="Bush", tall=2.5, wide=1.35, stems=13, bow=.55, long=0.56),
    "hazel_2": dict(seed=2, part="Bush", tall=1.9, wide=1.45, stems=15, bow=.70, long=0.6),
    "bramble_1": dict(seed=3, part="Bush", tall=.75, wide=1.25, stems=17, bow=1.7, long=0.44),
    "bramble_2": dict(seed=4, part="Bush", tall=.60, wide=.95, stems=14, bow=1.9, long=0.4),
    "shrub_1": dict(seed=9, part="Bush", tall=1.6, wide=.85, stems=11, bow=.35, long=0.42),
    "shrub_2": dict(seed=10, part="Bush", tall=1.25, wide=1.10, stems=14, bow=.75, long=0.42),
    "shrub_3": dict(seed=11, part="Bush", tall=1.15, wide=.60, stems=9, bow=.40, long=0.38),
    "young_oak": dict(seed=5, part="Twig", tall=3.9, wide=1.45, stems=1, bow=.12, long=0.50, from_=.26, limbs=21),
    "young_birch": dict(seed=6, part="Sprig", tall=4.4, wide=1.05, stems=1, bow=.10, long=0.40, from_=.20, limbs=24),
    "young_fir_1": dict(seed=7, part="Bough", tall=2.8, wide=.95),
    "young_fir_2": dict(seed=8, part="Bough", tall=1.7, wide=.75),
}
# The same bushes with something to pick on them.
KINDS |= {name.replace("_", "_full_"): one | dict(fruit=fruit) for name, one in KINDS.items()
          for kind, fruit in (("hazel", "nuts"), ("bramble", "berries"), ("shrub", "sticks")) if name.startswith(kind)}


def stem(points, radius, sides=3):
    """A thin branch of few corners."""
    way = unit(np.gradient(points, axis=0))
    a = unit(np.cross(way, [.31, .17, .93]))
    b = np.cross(way, a)
    turn = np.arange(sides) * 2 * np.pi / sides
    ring = a[:, None] * np.cos(turn)[None, :, None] + b[:, None] * np.sin(turn)[None, :, None]
    p = points[:, None] + ring * np.asarray(radius)[:, None, None]
    r, s = np.meshgrid(np.arange(len(points) - 1), np.arange(sides), indexing="ij")
    q, e = (r * sides + s).ravel(), (r * sides + (s + 1) % sides).ravel()
    return p.reshape(-1, 3), ring.reshape(-1, 3), np.concatenate([np.stack([q, e, q + sides], 1), np.stack([e, e + sides, q + sides], 1)])


def wood(stems, step, most):
    """The stems, simpler with each step; none are left at the last one but a single trunk."""
    p, n, i, first = [], [], [], 0
    for points, radius in stems[:max(1, len(stems) // (step + 1))] if step < 2 or len(stems) == 1 else []:
        keep = np.unique(np.linspace(0, len(points) - 1, (7, 4, 3)[step]).astype(int))
        a, b, c = stem(points[keep], np.asarray(radius)[keep] * (1, 1.2, 1.5)[step])
        if first + len(a) > most:
            break
        p.append(a), n.append(b), i.append(c + first)
        first += len(a)
    if not p:
        return np.zeros((0, 3)), np.zeros((0, 3)), np.zeros((0, 3), int)
    return np.concatenate(p), np.concatenate(n), np.concatenate(i)


def limbs(one, rng, trunk, t):
    """The branches of a young tree: each goes its own way, up at first and then out, with leaves on its outer part
    only, so that one sees the wood and the sky between them. Also where its leaves are and which way they go."""
    stems, at, way, long = [], [], [], np.linspace(0, 1, 7)
    for k in range(one["limbs"]):
        u = one["from_"] + (.97 - one["from_"]) * (k + rng.uniform(.1, .7)) / one["limbs"]
        turn = 2.399 * k + rng.normal() * .35
        out = np.array([np.cos(turn), 0, np.sin(turn)])
        # Longest a third up the crown; the top ends in a point.
        reach = one["wide"] * (1.14 - u) ** .8 * rng.uniform(.75, 1.2)
        foot = np.array([np.interp(u, t, trunk[:, j]) for j in range(3)])
        points = foot + out * (reach * long)[:, None] + UP * (reach * rng.uniform(.45, .85) * (long - .30 * long ** 2))[:, None]
        points[1:] += np.cumsum(rng.normal(size=(6, 3)) * reach * .03, 0)
        stems.append((points, .013 * (reach / one["wide"] + .35) * (1.12 - long)))
        many = int(24 * (reach / one["wide"] + .25))
        x = rng.uniform(.26, 1, many) ** .85
        on = np.stack([np.interp(x, long, points[:, j]) for j in range(3)], 1)
        side = np.cross(out, UP) * rng.choice([-1, 1], many)[:, None] * rng.uniform(.3, 1.5, many)[:, None]
        go = unit(out * (.35 + .9 * x)[:, None] + side + UP * rng.uniform(-.15, .55, many)[:, None])
        at.append(on + go * (one["long"] * rng.uniform(.25, .85, many))[:, None]), way.append(go)
    top = trunk[-1] + rng.normal(size=(14, 3)) * [.09, .16, .09] - UP * .22
    return stems, np.concatenate([*at, top]), np.concatenate([*way, unit(rng.normal(size=(14, 3)) * [.6, .2, .6] + UP)])


def bush(one, step):
    """Stems from one foot that bow outwards, and leaves on all of them; with a single stem a young tree."""
    rng = np.random.default_rng(one["seed"])
    tall, wide, many = one["tall"], one["wide"], one["stems"]
    t, stems, at, way = np.linspace(0, 1, 13), [], [], []
    for k in range(many):
        turn = 2.399 * k + rng.normal() * .3
        out = np.array([np.cos(turn), 0, np.sin(turn)])
        far = wide * (rng.uniform(.35, 1) if many > 1 else .15)
        high = tall * (1 - .35 * (far / wide) ** 2 * (many > 1)) * rng.uniform(.8, 1)
        # Up, and over: brambles come down to the ground again.
        up = high * np.sin(np.clip(t * (np.pi / 2) * (1 + .5 * one["bow"]), 0, 2.7)) if one["bow"] > 1 else high * (t - .16 * one["bow"] * t ** 3)
        points = out * (far * t ** (1.0 if one["bow"] > 1 else 1.7))[:, None] + UP * (up - .12 * (t == 0))[:, None]
        points[1:-1] += rng.normal(size=(11, 3)) * [.03, .01, .03]
        stems.append((points, (.017 if many > 1 else .034) * (1.08 - t) * (tall / 2.4) ** .5))
        if many == 1:
            more, a, b = limbs(one, rng, points, t)
            stems += more
            at.append(a), way.append(b)
            break
        twigs = 44
        u = rng.uniform(one.get("from_", .12), 1, twigs)
        foot = np.stack([np.interp(u, t, points[:, j]) for j in range(3)], 1)
        side = rng.normal(size=(twigs, 3)) * [1, .45, 1] + [0, .25, 0]
        reach = .34 * rng.uniform(.25, 1, twigs)
        at.append(foot + unit(side) * reach[:, None] * min(1, tall))
        way.append(unit(side))
    at, way = np.concatenate(at), np.concatenate(way)
    at[:, 1] = np.maximum(at[:, 1], .05)
    if one.get("fruit") and step in (0, 1):
        # Its own numbers, so that the bush itself is the same with and without.
        picked = {"Fruit": FRUIT[one["fruit"]](one, np.random.default_rng(one["seed"] + 100), at, step)}
        return bush({k: v for k, v in one.items() if k != "fruit"}, step) | picked
    if step == 0 and one["part"] == "Bush":
        return single(one, rng, stems, at, way)
    share, more, parts = SPRAYS[step or 0]
    more = min(more, 1.4)
    p, n, i = wood(stems[:1] if one["stems"] == 1 and step == 2 else stems, step or 0, 420)
    many = min(len(at), 380 if one["stems"] > 1 else 470)
    left = int(many * share) if step is not None else SHADE - 20
    pick = rng.permutation(len(at))[:many][:left]
    at, way = at[pick], way[pick]
    middle = np.array([0, tall * .42, 0])
    out = unit((at - middle) / [wide, tall * .6, wide])
    go = unit(way * .6 + out * (.5 if one["stems"] > 1 else .15) + rng.normal(size=at.shape) * .35 + UP * .12)
    up = unit(UP * .8 + out * .5 + rng.normal(size=at.shape) * .5)
    size = one["long"] * rng.uniform(.75, 1.25, len(at)) * more
    if one["stems"] == 1:
        size *= np.clip((tall * 1.06 - at[:, 1]) / (tall * .5), .38, 1)          # a young tree ends in a point
    tone = rng.random(len(at)) * .72
    deep = np.clip(np.linalg.norm((at - middle) / [wide, tall * .6, wide], axis=1), .05, 1)
    # Half inside the bush, so that its outline stays where its twigs end.
    foot = at - go * (size * (1 - (.05 if one["part"] == "Bush" else .45) / more))[:, None]
    foot[:, 1] = np.maximum(foot[:, 1], .02)
    if step is None:
        return {"Leaf": shade(foot, go, np.cross(up, go), size, .34)}
    leaves = sprays.strips(rng, foot, go, up, size, .95, unit(out * .8 + UP * .5), tone, deep, parts, .15)
    leaves["p"][:, 1] = np.clip(leaves["p"][:, 1], .02, tall)
    return joined(one["part"], (p, n, i), leaves)


def single(one, rng, stems, at, way):
    """A bush close by, where one stands with the face in it: every leaf a shape of its own, rounded, its tip hanging."""
    tall, wide = one["tall"], one["wide"]
    p, n, i = wood(stems, 0, 300)
    many = (NEAR - len(i)) // 4
    who = rng.integers(0, len(at), many)
    base = at[who] + rng.normal(size=(many, 3)) * .05 * min(1.0, tall)
    middle = np.array([0, tall * .42, 0])
    out = unit((base - middle) / [wide, tall * .6, wide])
    face = unit(way[who] * .7 + out * .5 + rng.normal(size=(many, 3)) * .6 - UP * .12)
    x = unit(np.cross(unit(UP + out * .6 + rng.normal(size=(many, 3)) * .3), face))
    size = one["long"] * .155 * rng.uniform(.8, 1.25, many)
    deep = np.clip(np.linalg.norm((base - middle) / [wide, tall * .6, wide], axis=1), .05, 1)
    long, broad = face * size[:, None], x * (size * .29)[:, None]
    hang = np.cross(long, x) * rng.uniform(.05, .22, (many, 1))
    hang *= np.where(hang[:, 1:2] > 0, -1, 1)
    low, high = base + long * .30, base + long * .68 + hang * .4
    corner = np.stack([base, low + broad, high + broad * .82, base + long + hang, high - broad * .82, low - broad], 1)
    corner[..., 1] = np.clip(corner[..., 1], .02, tall * 1.15)
    tri = np.array([(0, 5, 1), (5, 4, 1), (4, 2, 1), (4, 3, 2)])
    shades = np.column_stack([np.repeat(rng.random(many) * .72, 6), np.repeat(deep, 6), np.zeros(many * 6), np.ones(many * 6)])
    leaves = dict(p=corner.reshape(-1, 3), n=np.repeat(unit(out * .8 + UP * .5), 6, 0), uv=np.tile([[.5, 1.], [.76, .68], [.71, .32], [.5, 0], [.29, .32], [.24, .68]], (many, 1)),
                  i=(tri[None] + np.arange(many)[:, None, None] * 6).reshape(-1, 3), c=shades)
    return joined("Hazel", (p, n, i), leaves, (.5, .5))


def ball(middle, size, tall, tone, rng, step, beads=0.0):
    """A round fruit of 80 faces, of 8 from afar: where, how thick, how much longer than thick. `beads`: how far the
    beads of a berry stand out."""
    if step:
        p = np.array([[1, 0, 0], [0, 1, 0], [0, 0, 1], [-1, 0, 0], [0, -1, 0], [0, 0, -1]], float)
        i = np.array([(0, 1, 2), (2, 1, 3), (3, 1, 5), (5, 1, 0), (2, 4, 0), (3, 4, 2), (5, 4, 3), (0, 4, 5)])
    else:
        p, i = ROUND
    far = np.ones(len(p))
    if beads and not step:
        # Every other corner is a dent: the twelve of the first shape, and some of those between.
        far = 1 + beads * np.where((np.arange(len(p)) < 12) | (rng.random(len(p)) < .25), -1, rng.uniform(.4, 1, len(p)))
    a = rng.uniform(0, 6.3)
    turn = np.array([[np.cos(a), 0, np.sin(a)], [0, 1, 0], [-np.sin(a), 0, np.cos(a)]])
    shade = np.clip(.72 + .28 * rng.random() + (far - 1) * 1.6, 0, 1)
    n = (p + beads * 3 * rng.normal(size=p.shape) if beads and not step else p) @ turn
    p = (p * far[:, None]) @ turn
    return middle + p * [size, size * tall, size], unit(n), i, np.column_stack([np.full(len(p), tone), shade, np.zeros(len(p)), np.ones(len(p))])


def halved():
    """A ball of 80 faces: one of 20, each cut into four."""
    g = (1 + 5 ** .5) / 2
    p = [unit(np.array(one, float)) for one in [(-1, g, 0), (1, g, 0), (-1, -g, 0), (1, -g, 0), (0, -1, g), (0, 1, g), (0, -1, -g), (0, 1, -g), (g, 0, -1), (g, 0, 1), (-g, 0, -1), (-g, 0, 1)]]
    between, faces = {}, []

    def half(a, b):
        key = (min(a, b), max(a, b))
        if key not in between:
            between[key] = len(p)
            p.append(unit(p[a] + p[b]))
        return between[key]
    for a, b, c in [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8),
                    (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)]:
        x, y, z = half(a, b), half(b, c), half(c, a)
        faces += [(a, x, z), (x, b, y), (z, y, c), (x, y, z)]
    return np.array(p), np.array(faces)


ROUND = halved()


def outside(one, rng, at, many):
    """Places near the skin of a bush, well apart and not at its last twigs, and the ways out of it there."""
    middle = np.array([0, one["tall"] * .42, 0])
    off = (at - middle) / [one["wide"], one["tall"] * .6, one["wide"]]
    far = np.linalg.norm(off, axis=1)
    left, found = np.flatnonzero((far > np.quantile(far, .45)) & (far < np.quantile(far, .90)) & (at[:, 1] > one["tall"] * .22)), []
    left = rng.permutation(left)
    apart = .9 * (one["wide"] ** 2 / many) ** .5
    for k in left:
        if len(found) < many and all(np.linalg.norm(at[k] - at[o]) > apart for o in found):
            found.append(k)
    return at[found], unit(off[found])


def gathered(parts):
    first = np.cumsum([0] + [len(p) for p, *_ in parts])
    p = np.concatenate([one[0] for one in parts])
    p[:, 1] = np.maximum(p[:, 1], .02)
    return dict(p=p, n=unit(np.concatenate([one[1] for one in parts])), uv=np.full((len(p), 2), .5),
                i=np.concatenate([one[2] + f for one, f in zip(parts, first)]), c=np.clip(np.concatenate([one[3] for one in parts]), 0, 1))


def berries(one, rng, at, step):
    """Blackberries in handfuls, most ripe, some still red."""
    parts = []
    for foot, out in zip(*outside(one, rng, at, (20, 14)[step])):
        for _ in range(rng.integers(3, 6) if not step else 1):
            size = rng.uniform(.014, .019) * (1 + 1.2 * step)
            where = foot + out * .05 + rng.normal(size=3) * [.030, .022, .030] * (not step) - UP * .01
            parts.append(ball(where, size, 1.2, 0. if step or rng.random() < .72 else .25, rng, step, .10))
    return gathered(parts)


def nuts(one, rng, at, step):
    """Hazelnuts, two or three together, each in a ragged green husk."""
    parts = []
    for foot, out in zip(*outside(one, rng, at, (26, 16)[step])):
        for k in range(rng.integers(2, 4) if not step else 1):
            size = rng.uniform(.017, .022) * (1 + 1.2 * step)
            a = 2.1 * k + rng.uniform(0, 1)
            where = foot + out * .06 + np.array([np.cos(a), 0, np.sin(a)]) * .019 * (not step) - UP * .035
            parts.append(ball(where, size, 1.2, .5, rng, step))
            for b in np.arange(4) * 1.571 + a if not step else ():
                go, side = np.array([np.cos(b), 0, np.sin(b)]), np.array([-np.sin(b), 0, np.cos(b)])
                p = where + size * np.array([UP * 1.7, go + side * .85 + UP * .72, go * 1.32 - UP * .30, go - side * .85 + UP * .72])
                parts.append((p, np.tile(go + UP * .4, (4, 1)), np.array([(0, 1, 2), (0, 2, 3), (0, 2, 1), (0, 3, 2)]), np.tile([.75, rng.uniform(.75, 1), 0, 1], (4, 1))))
    return gathered(parts)


def sticks(one, rng, at, step):
    """Dry, bare branches that stand out of the leaves."""
    parts, t = [], np.linspace(0, 1, 5 - 2 * step)
    for k in range(11 if not step else 7):
        turn = 2.399 * k + rng.uniform(-.3, .3)
        out = np.array([np.cos(turn), 0, np.sin(turn)])
        long = one["tall"] * rng.uniform(.42, .66)
        foot = out * one["wide"] * rng.uniform(.25, .5) + UP * one["tall"] * rng.uniform(.4, .6)
        way = unit(out * rng.uniform(.3, .9) + UP)
        path = foot + way * (long * t)[:, None] + np.cross(way, UP) * (rng.normal() * .16 * long * t ** 2)[:, None]
        for points, thick in [(path, .011)] + [(path[-2] + unit(way + side * .9) * (long * .32 * t)[:, None], .007) for side in (np.cross(way, UP), -np.cross(way, UP)) if not step]:
            p, n, i = stem(points, thick * (1 + step) * (1.1 - .7 * t), 4 - step)
            parts.append((p, n, i, np.tile([1., rng.uniform(.75, 1), 0, 1], (len(p), 1))))
    return gathered(parts)


FRUIT = {"berries": berries, "nuts": nuts, "sticks": sticks}


def shade(foot, way, side, long, broad):
    """What throws the shadow: a triangle in the place of each strip."""
    side, long = unit(side), long[:, None]
    p = np.stack([foot, foot + way * long + side * long * broad, foot + way * long - side * long * broad], 1)
    many = len(p)
    return dict(p=p.reshape(-1, 3), n=np.tile(UP, (many * 3, 1)), uv=np.tile([.5, .5], (many * 3, 1)), i=np.arange(many * 3).reshape(-1, 3), c=np.ones((many * 3, 4)))


def young_fir(one, step):
    """Whorls of boughs on a thin trunk, the lowest nearly on the ground."""
    rng = np.random.default_rng(one["seed"])
    tall, wide = one["tall"], one["wide"]
    paths, y, turn, t = [], .10, 0.0, np.linspace(0, 1, 5)
    while y < tall * .95:
        left = 1 - y / tall
        for _ in range(6):
            turn += 2.399 + rng.normal() * .2
            reach = wide * (left ** .85 + .06) * rng.uniform(.7, 1.12)
            out = np.array([np.cos(turn), 0, np.sin(turn)])
            foot = np.array([0, max(.05, y + rng.normal() * tall * .02), 0])
            paths.append((foot + out * (t * reach)[:, None] + UP * (reach * (t * (.55 - .75 * left) + .10 * t ** 3))[:, None], reach))
        y += tall * (.045 + .055 * left)
    top = np.stack([0 * t, tall * (.80 + .21 * t), 0 * t], 1)
    leaves = boughs(one, [*paths, (top, tall * .2)], step or 0, STEPS[step or 0] - 60, .50 * (tall / 2.8) ** .5)
    leaves["p"][:, 1] = np.maximum(leaves["p"][:, 1], .02)
    if step is None:
        # The first and the last two corners of each strip.
        a = leaves["p"].reshape(-1, 6, 3)[:SHADE]
        foot, way = a[:, :2].mean(1), a[:, 4:].mean(1) - a[:, :2].mean(1)
        long = np.linalg.norm(way, axis=1)
        return {"Leaf": shade(foot, unit(way), a[:, 1] - a[:, 0], long * 1.5, .5)}
    high = np.linspace(-.1, tall * .97, 13)
    p, n, i = wood([(np.stack([0 * high, high, 0 * high], 1), .035 * tall / 2.8 * (1.05 - np.linspace(0, 1, 13)))], step, 300)
    return joined(one["part"], (p, n, i), leaves)


def joined(part, stems, leaves, spot=sprays.FULL):
    """Stems and leaves as one part: the stems show one `spot` of the leaves' picture."""
    p, n, i = stems
    bare = dict(p=p, n=unit(n), uv=np.tile(spot, (len(p), 1)), i=i, c=np.tile([0., 0, 0, .3], (len(p), 1)))
    return {part: {key: np.concatenate([bare[key], leaves[key] + (len(p) if key == "i" else 0)]) for key in bare}}


def make(name, step=0):
    """`step` 0 to 2, or None for what throws the shadow."""
    one = KINDS[name]
    return young_fir(one, step) if one["part"] == "Bough" else bush(one, step)
