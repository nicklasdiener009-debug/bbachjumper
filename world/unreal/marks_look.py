"""How the things of world/marks.py look: the fallen trunk, the old wall, the brackets up the stump, the saw shed by the
brook. Each is drawn from the same pieces that stop a body, so nobody walks into air or through a board. Written like all
shapes, x north, y up, z east; the pieces are x east, y up, z north."""
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import gear  # noqa: E402
import marks  # noqa: E402
import plants  # noqa: E402
import rocks  # noqa: E402
import trees  # noqa: E402
from gear import BARK, BEAM, BOARD, EARTH, IRON, LONG, ROCK  # noqa: E402
from trees import UP, unit  # noqa: E402

AXES = {"x": 2, "y": 1, "z": 0}                                     # of the pieces, among those of a shape


# How light each dyed length is: the dyes themselves are the material's.
DYES = (.95, .55, .75, .38)


class Look:
    def __init__(self, seed):
        self.h, self.herb, self.rng = gear.Heap(seed), plants.Herb(seed), np.random.default_rng(seed + 1)
        self.grown, self.water = [], {}

    def block(self, low, high, scan, edge, rough=0.0, light=None):
        """A block with broken edges, squared but for `rough`. Its picture lies on it from all six sides."""
        low, high = np.asarray(low, float), np.asarray(high, float)
        half, middle = (high - low) / 2, (high + low) / 2
        edge = min(edge, half.min() * .6)
        off, lumps = self.rng.random(2), self.rng.normal(0, rough, (2, 2, 2, 3))
        p, n, uv, tri = [], [], [], []
        sign = np.array([(-1, -1), (1, -1), (1, 1), (-1, 1)])
        at = {}
        for axis in range(3):
            a, b = (axis + 1) % 3, (axis + 2) % 3
            for way in (-1, 1):
                first = len(p) * 4
                q = np.zeros((4, 3))
                q[:, axis], q[:, [a, b]] = way * half[axis], sign * (half[[a, b]] - edge)
                corner = np.sign(np.where(q == 0, 1, q)).astype(int)
                q = q + lumps[tuple(((corner + 1) // 2).T)]
                for k in range(4):
                    at[(axis, *corner[k])] = first + k
                p.append(q + middle)
                n.append(np.tile(np.eye(3)[axis] * way, (4, 1)))
                uv.append(q[:, [a, b]] / LONG[scan] + off)
                tri += [(first, first + 1, first + 2), (first, first + 2, first + 3)]
        # The broken edges between two sides, and the corners between three.
        for axis in range(3):
            a, b = (axis + 1) % 3, (axis + 2) % 3
            for s in (-1, 1):
                for t in (-1, 1):
                    c = np.zeros((2, 3), int)
                    c[:, axis], c[:, a], c[:, b] = (-1, 1), s, t
                    one, two = [at[(a, *k)] for k in c], [at[(b, *k)] for k in c]
                    tri += [(one[0], one[1], two[1]), (one[0], two[1], two[0])]
        for s in np.ndindex(2, 2, 2):
            c = np.array(s) * 2 - 1
            tri.append(tuple(at[(axis, *c)] for axis in range(3)))
        p, n, tri = np.concatenate(p), np.concatenate(n), np.array(tri)
        cross = np.cross(p[tri[:, 1]] - p[tri[:, 0]], p[tri[:, 2]] - p[tri[:, 0]])
        turn = (cross * (p[tri].mean(1) - middle)).sum(1) < 0
        tri[turn] = tri[turn][:, ::-1]
        # Where edges are broken, the light goes round them a little.
        n = unit(n + .25 * (p - middle) / half)
        self.h.add(scan, p, n, np.concatenate(uv), tri, light=light or self.rng.uniform(.74, 1))

    def stones(self, low, high, worn=False):
        """Courses of squared stone, every other one begun half a stone on. They end where the piece ends."""
        size = high - low
        long = 0 if size[0] >= size[2] else 2
        across = 2 - long
        rows = max(1, round(size[1] / .215))
        deep = max(1, round(size[across] / .62))
        levels = np.linspace(low[1], high[1], rows + 1)
        for r in range(rows):
            for d in range(deep):
                cuts, x = [low[long]], low[long] + (.21 if (r + d) % 2 else .40) * self.rng.uniform(.85, 1.15)
                while x < high[long] - .16:
                    cuts.append(x)
                    x += self.rng.uniform(.32, .50)
                cuts.append(high[long])
                for a, b in zip(cuts, cuts[1:]):
                    p, q = np.zeros(3), np.zeros(3)
                    p[1], q[1] = levels[r] + .004, levels[r + 1] - (.004 if r < rows - 1 else 0)
                    p[long], q[long] = a + .004, b - .004
                    p[across], q[across] = low[across] + size[across] * d / deep, low[across] + size[across] * (d + 1) / deep
                    # A stone of an old wall sits a finger in or out; never its top, on which one stands.
                    p[across] += self.rng.uniform(-.008, .010)
                    q[across] -= self.rng.uniform(-.008, .010)
                    self.block(p, q, ROCK, .024 if worn else .016, .004)

    def lumps(self, low, high, scan, size, light):
        """A mass of rock or spoil, in lumps no larger than `size`, uneven to the sides but never above its top."""
        many = np.maximum(1, np.round((high - low) / size)).astype(int)
        cell = (high - low) / many
        for k in np.ndindex(*many):
            p = low + cell * k - cell * .06 * self.rng.random(3)
            q = low + cell * (np.array(k) + 1) + cell * .06 * self.rng.random(3)
            p[1], q[1] = max(p[1], low[1]), high[1] if k[1] == many[1] - 1 else min(q[1], high[1])
            rough = np.minimum(cell, q - p).min() * .07
            self.block(p, q, scan, rough * 2.4, rough, light=light * self.rng.uniform(.82, 1.18))

    def crag(self, low, high):
        """A mass of dark rock in great broken pieces: the land's own rocks round a core, none reaching over the top."""
        size = high - low
        many = np.maximum(1, np.round(size / [2.4, 2.0, 2.4])).astype(int)
        cell = size / many
        self.block(low + [.3, 0, .3], high - [.3, .25, .3], ROCK, .2, .1, light=.28)
        for k in np.ndindex(*many):
            if 0 < k[0] < many[0] - 1 and 0 < k[2] < many[2] - 1 and k[1] < many[1] - 1:
                continue                                            # nobody sees into the middle
            p, n, uv, tri = rocks.stone(f"rock_{self.rng.integers(1, 8)}")
            turn = gear.turned(self.rng.integers(4) * np.pi / 2 + self.rng.uniform(-.25, .25))
            p, n = p @ turn.T, n @ turn.T
            least, most = p.min(0), p.max(0)
            scale = cell * [1.22, 1.3, 1.22] / (most - least)
            at = low + cell * k + [cell[0] / 2, 0, cell[2] / 2] - (least + most) / 2 * scale * [1, 0, 1]
            # The highest of them end flush with the top; those under reach up into the next.
            scale[1] = (min(at[1] + cell[1] * 1.3, high[1]) - at[1]) / max(most[1], 1e-6)
            self.h.add(ROCK, p * scale + at, unit(n / scale), uv * scale.mean() , tri, light=self.rng.uniform(.25, .42))

    def bell(self, low, high):
        """A bell: a crown, a waist and a lip that flares, open below."""
        middle, far, tall = (low + high) / 2, (high[2] - low[2]) / 2, high[1] - low[1]
        a = np.linspace(0, 2 * np.pi, 25)
        out = np.stack([np.cos(a), 0 * a, np.sin(a)], 1)
        shape = [(0, 1.0), (.05, .96), (.20, .74), (.45, .62), (.75, .56), (.90, .40), (1.0, .10)]
        for inner, way in ((1.0, 1), (.86, -1)):
            rings = np.stack([out * far * r * inner + [middle[0], low[1] + tall * t, middle[2]] for t, r in shape])
            self.h.loft(IRON, rings, np.broadcast_to(out * way, rings.shape).astype(float), (a * far / LONG[IRON])[None], np.array([t * tall for t, _ in shape])[:, None] / LONG[IRON], None, light=.9)
        self.h.round([middle[0], low[1] + tall * .93, middle[2]], [middle[0], high[1] + .06, middle[2]], .03, 10, 0)

    def pool(self, low, high, of="Well"):
        """Still water, the same as at a spring, or black as a seep of tar."""
        part = plants.pool(int(self.rng.integers(1000)), of=of)[of]
        span = part["p"].max(0) - part["p"].min(0)
        scale = (high - low) / [span[0], 1, span[2]]
        scale[1] = .5
        self.water.setdefault(of, []).append(dict(part, p=part["p"] * scale + (low + high) / 2 * [1, 0, 1] + [0, high[1] - .02, 0]))

    def cask(self, low, high):
        """A great barrel on its side, staves and iron bands, both ends shut."""
        middle, long, far = (low + high) / 2, high[0] - low[0], (high[1] - low[1]) / 2
        for k in range(18):
            a = 2 * np.pi * (k + .5) / 18
            at = [middle[0], middle[1] + np.sin(a) * far, middle[2] + np.cos(a) * far]
            self.h.bar([long, .05, 2 * np.pi * far / 18 + .01], at, 0, 0, np.pi / 2 - a, worn=.002, ends=False)
        for x in (low[0] + .2, middle[0], high[0] - .2):
            for k in range(18):
                a = 2 * np.pi * (k + .5) / 18
                at = [x, middle[1] + np.sin(a) * (far + .035), middle[2] + np.cos(a) * (far + .035)]
                self.h.bar([.09, .014, 2 * np.pi * far / 18 + .03], at, 0, 0, np.pi / 2 - a, scan=IRON, worn=.001, ends=False)
        for x in (low[0] + .07, high[0] - .07):
            for z in np.arange(-far + .12, far, .19):
                up = np.sqrt(max(.01, far ** 2 - z ** 2))
                self.h.bar([.05, 2 * up, .18], [x, middle[1], middle[2] + z], 0, 0, 0, worn=.002)

    def arch(self, low, high):
        """Wedge stones in a half ring across an opening that is as wide as the piece and as high as half of that."""
        middle, far = (low + high) / 2, (high[2] - low[2]) / 2
        for k in range(9):
            a = np.pi * (k + .5) / 9
            at = [middle[0], low[1] + np.sin(a) * (far + .04), middle[2] + np.cos(a) * (far + .04)]
            self.h.bar([high[0] - low[0], max(.10, far * .2), np.pi * far / 9 * 1.06], at, 0, 0, np.pi / 2 - a, scan=ROCK, worn=.006, edge=.02, light=self.rng.uniform(.7, 1), ends=False)

    def rails(self, low, high):
        """Two rails up a ramp that rises to the north, on sleepers."""
        run, up = high[0] - low[0], high[1] - low[1]
        long, tip = np.hypot(run, up), np.arctan2(up, run)
        middle = (low + high) / 2
        for z in (low[2] + .22, high[2] - .22):
            self.h.bar([long, .05, .06], [middle[0], middle[1] + .07, z], 0, tip, scan=IRON, worn=.001, edge=.004)
        for t in np.arange(.25, long, .42):
            at = [low[0] + run * t / long, low[1] + up * t / long + .035, middle[2]]
            self.h.bar([high[2] - low[2], .05, .09], at, np.pi / 2, 0, scan=BEAM, worn=.003, edge=.01)

    def bar(self, low, high, axis, scan, **how):
        """One board, beam or iron that fills this space, its grain along `axis`."""
        size, middle = high - low, (high + low) / 2
        if axis == 1:
            self.h.bar([size[1], size[0], size[2]], middle, 0, np.pi / 2, scan=scan, **how)
        else:
            self.h.bar([size[axis], size[1], size[2 - axis]], middle, np.pi / 2 if axis == 2 else 0, scan=scan, **how)

    def boards(self, low, high, axis):
        """Boards side by side, as many as it takes, none longer than a tree gives."""
        size = high - low
        thin, wide = sorted((k for k in range(3) if k != axis), key=lambda k: size[k])
        many, runs = max(1, round(size[wide] / .17)), max(1, round(size[axis] / 2.6))
        for k in range(many):
            shift = self.rng.uniform(-.3, .3) if runs > 1 else 0
            cuts = np.linspace(low[axis], high[axis], runs + 1)
            cuts[1:-1] += shift
            for a, b in zip(cuts, cuts[1:]):
                p, q = low.copy(), high.copy()
                p[axis], q[axis] = a + .002, b - .002
                p[wide], q[wide] = low[wide] + size[wide] * k / many + .002, low[wide] + size[wide] * (k + 1) / many - .002
                self.bar(p, q, axis, BOARD, worn=min(.002, size[thin] * .05))

    def bracket(self, low, high):
        """One of the fungi that grow out of old wood like a shelf: pale above, a light rim, dark below."""
        middle, half, rng = (low + high) / 2, (high - low) / 2, self.rng
        a = np.linspace(0, 2 * np.pi, 22, endpoint=False)
        edge = 1 + .05 * np.cos(3 * a + rng.uniform(0, 6)) + .04 * np.cos(5 * a + rng.uniform(0, 6))
        # Round like a shelf, but wide enough to carry a foot wherever its box does.
        power = lambda v: np.sign(v) * np.abs(v) ** .55
        out = np.stack([power(np.cos(a)) * (half[0] + .012) * edge, 0 * a, power(np.sin(a)) * (half[2] + .012) * edge], 1)
        rings = [(0, 0, 1.0), (.55, 0, .93), (.90, -.001, 1.0), (1.0, -.008, 1.0), (.97, -.020, .62), (.60, -.034, .40)]
        p = np.concatenate([[[0, 0, 0]] if far == 0 else out * far + [0, up, 0] for far, up, _ in rings]) + [middle[0], high[1], middle[2]]
        light = np.concatenate([[rim] if far == 0 else np.full(22, rim) for far, _, rim in rings])
        here, after = np.arange(22), (np.arange(22) + 1) % 22
        tri = [np.stack([0 * here, 1 + after, 1 + here], 1)]
        for k in range(4):
            one, two = 1 + 22 * k, 23 + 22 * k
            tri += [np.stack([one + here, one + after, two + here], 1), np.stack([one + after, two + after, two + here], 1)]
        normal = np.concatenate([[UP], *(unit(unit(out) * lean + UP * up) for lean, up in ((0, 1), (.35, 1), (1, .2), (.7, -.7), (.2, -1)))])
        self.herb.add(p, normal, np.concatenate(tri), plants.STRAW, light * rng.uniform(.72, .95))
        if high[1] - low[1] > .1:                                   # the wood it grows from
            self.block(low + [.004, 0, .004], [high[0] - .004, high[1] - .026, high[2] - .004], BARK, .012, .003)

    def ring(self, middle, axis, far, size, many, scan=BEAM):
        """A rim about `axis`, of straight pieces. `size`: how wide along the axis, how thick."""
        for k in range(many):
            a = 2 * np.pi * (k + .5) / many
            self.spoke(middle, axis, far, a, 2 * far * np.tan(np.pi / many) + .01, size, scan, True)

    def spoke(self, middle, axis, far, a, long, size, scan=BEAM, along=False):
        """A bar that points out from `axis` at the angle `a`, its middle `far` out, or runs `along` the rim there."""
        if axis == 1:
            at, yaw, tip = np.array([np.cos(a), 0, -np.sin(a)]) * far, a + (np.pi / 2 if along else 0), 0
            box = [long, size[0], size[1]]
        else:                                                       # about the line east to west
            at, yaw, tip = np.array([np.cos(a), np.sin(a), 0]) * far, 0, a + (np.pi / 2 if along else 0)
            box = [long, size[1], size[0]]
        self.h.bar(box, np.asarray(middle) + at, yaw, tip, scan=scan, worn=.003, edge=.010)

    def wheel(self, low, high):
        """A water wheel about the line east to west: two rims, spokes, a board between them for the water to push."""
        middle, far, wide = (low + high) / 2, (high[1] - low[1]) / 2, high[2] - low[2]
        for s in (-1, 1):
            side = middle + [0, 0, s * (wide / 2 - .05)]
            self.ring(side, 2, far - .20, (.09, .17), 16)
            for k in range(8):
                if (k, s) != (5, 1):                                # one is broken out
                    self.spoke(side, 2, (far - .28) / 2 + .05, k * np.pi / 4, far - .38, (.07, .10))
        for k in range(24):
            if k in (7, 8, 15):                                     # and some of its boards
                continue
            a = 2 * np.pi * k / 24
            at = middle + np.array([np.cos(a), np.sin(a), 0]) * (far - .17)
            self.h.bar([wide - .12, .034, .32], at, np.pi / 2, 0, -a, worn=.003)
        self.h.round(middle - [0, 0, wide / 2], middle + [0, 0, wide / 2], .19)

    def cog(self, low, high, flat):
        axis = 1 if flat else 2
        middle, far, thick = (low + high) / 2, (high[0] - low[0]) / 2, high[axis] - low[axis]
        self.ring(middle, axis, far - .10, (thick * .55, .13), 12)
        for k in range(4):
            self.spoke(middle, axis, (far - .12) / 2, k * np.pi / 2 + .4, far - .14, (thick * .45, .08))
        way, many = np.eye(3)[axis], round(far * 32)
        for k in range(many):
            a = 2 * np.pi * k / many
            out = np.array([np.cos(a), 0, np.sin(a)] if flat else [np.cos(a), np.sin(a), 0])
            self.h.round(middle + out * (far - .10) - way * thick * .2, middle + out * (far - .10) + way * thick * .5, .020, 8, 0)

    def roof(self, low, high):
        """Split shingles in rows from the eaves to the ridge, on laths."""
        half, up = (high[2] - low[2]) / 2, high[1] - low[1] - .05
        tip, rows = np.arctan2(up, half), 11
        step = np.hypot(half, up) / rows
        for s in (-1, 1):
            for r in range(rows):
                t = (r + .5) / rows
                at = np.array([0, low[1] + up * t + .02, (low[2] + high[2]) / 2 + s * half * (1 - t)])
                x = low[0]
                while x < high[0] - .05:
                    wide = min(self.rng.uniform(.16, .26), high[0] - x)
                    if self.rng.random() > .03 or r in (0, rows - 1):
                        # Each lies with its foot on the row below.
                        self.h.bar([step * 1.45, .020, wide - .006], at + [x + wide / 2, self.rng.normal(0, .004), 0], s * np.pi / 2, tip - .045, worn=.002)
                    x += wide
                if r % 2 == 0:
                    self.h.bar([high[0] - low[0] - .1, .05, .07], at + [(low[0] + high[0]) / 2, -.055, 0], 0, 0, s * tip, scan=BEAM)
        self.h.bar([high[0] - low[0], .07, .22], [(low[0] + high[0]) / 2, high[1] - .02, (low[2] + high[2]) / 2], scan=BEAM)

    def put(self, make, at, yaw=0.0, size=1.0):
        """Something of gear.py (a function of a heap) or plants.py (its parts), set down here."""
        turn = gear.turned(yaw)
        if callable(make):
            sub = gear.Heap(int(self.rng.integers(1 << 30)))
            make(sub)
            for scan, some in sub.parts.items():
                for p, n, uv, i, light in some:
                    self.h.parts.setdefault(scan, []).append((p @ turn.T * size + at, n @ turn.T, uv, i, light))
        else:
            part = make["Herb"]
            self.grown.append(dict(part, p=part["p"] @ turn.T * size + at, n=part["n"] @ turn.T))

    def done(self):
        out = self.h.done()
        herbs = self.grown + ([self.herb.done()["Herb"]] if self.herb.p else [])
        if herbs:
            first = np.cumsum([0] + [len(one["p"]) for one in herbs[:-1]])
            out["Herb"] = {k: np.concatenate([one[k] + f if k == "i" else one[k] for one, f in zip(herbs, first)]) for k in ("p", "n", "uv", "i", "c")}
        for of, some in self.water.items():
            first = np.cumsum([0] + [len(one["p"]) for one in some[:-1]])
            out[of] = {k: np.concatenate([one[k] + f if k == "i" else one[k] for one, f in zip(some, first)]) for k in ("p", "n", "uv", "i", "c")}
        return out


def shell(look, outer, inner, uv, gone, scans):
    """Two skins over the same grid of corners (rows, columns, 3), the last column lying on the first, with what is
    `gone` (rows - 1, columns - 1) cut out of both and its rims closed. `scans`: of the outer, the inner and the rims."""
    rows, cols = gone.shape
    k = (np.arange(rows)[:, None] * (cols + 1) + np.arange(cols))[~gone]
    quads = np.concatenate([np.stack([k, k + 1, k + cols + 2], 1), np.stack([k, k + cols + 2, k + cols + 1], 1)])
    for skin, other, scan in ((outer, inner, scans[0]), (inner, outer, scans[1])):
        normal = np.cross(np.gradient(skin, axis=1), np.gradient(skin, axis=0))
        normal[:, 0] = normal[:, -1] = normal[:, 0] + normal[:, -1]
        normal = unit(normal.reshape(-1, 3)).reshape(skin.shape)
        way = np.sign((normal * (skin - other)).sum(-1).mean())
        p, tri = skin.reshape(-1, 3), quads
        if (np.cross(p[tri[:, 1]] - p[tri[:, 0]], p[tri[:, 2]] - p[tri[:, 0]]) * (normal * way).reshape(-1, 3)[tri[:, 0]]).sum() < 0:
            tri = tri[:, ::-1]
        look.h.add(scan, p, (normal * way).reshape(-1, 3), (uv / LONG[scan]).reshape(-1, 2), tri, light=.95 if skin is outer else .8)
    there = np.zeros((rows + 2, cols), bool)
    there[1:-1] = ~gone
    corner = np.arange((rows + 1) * (cols + 1)).reshape(rows + 1, cols + 1)
    rims = []
    for r, c in zip(*np.nonzero(there[1:] != there[:-1])):
        rims.append((corner[r, c], corner[r, c + 1], corner[r - 1 if there[r, c] else r + 1, c]))
    for r, c in zip(*np.nonzero(~gone != np.roll(~gone, 1, 1))):
        rims.append((corner[r, c], corner[r + 1, c], corner[r, (c - 1) % cols if not gone[r, (c - 1) % cols] else c + 1]))
    a, b, behind = np.array(rims).T
    o, i = outer.reshape(-1, 3), inner.reshape(-1, 3)
    p = np.stack([o[a], o[b], i[b], i[a]], 1)
    n = unit(np.cross(p[:, 1] - p[:, 0], p[:, 3] - p[:, 0]))
    wrong = (n * (o[behind] - o[a])).sum(1) > 0                       # a rim looks away from what it ends
    n[wrong] *= -1
    q = np.arange(len(p))[:, None] * 4
    tri = np.concatenate([q + [0, 1, 2], q + [0, 2, 3]])
    tri = np.where(np.tile(wrong, 2)[:, None], tri[:, ::-1], tri)
    far = np.linalg.norm(p[:, 3] - p[:, 0], axis=1)
    flat = np.stack([uv.reshape(-1, 2)[a], uv.reshape(-1, 2)[b], uv.reshape(-1, 2)[b], uv.reshape(-1, 2)[a]], 1).sum(-1)
    look.h.add(scans[2], p.reshape(-1, 3), np.repeat(n, 4, 0), np.stack([flat, np.stack([0 * far, 0 * far, far, far], 1)], -1).reshape(-1, 2) / LONG[scans[2]], tri, light=.85)


def rounded(a, wide, high, power):
    """A ring as round as an old trunk and as flat on its back as its box: across and up for each angle."""
    c, s = np.cos(a), np.sin(a)
    r = (np.abs(c) ** power + np.abs(s) ** power) ** (-1 / power)
    return c * r * wide, s * r * high


def trunk(look, low, high):
    """The fallen oak: bark outside, rotted smooth inside, its holes, its broken end and the root plate."""
    rng = look.rng
    a = np.linspace(0, 2 * np.pi, 145)
    s = np.linspace(low[2], high[2], 281)
    across, along = np.meshgrid(a, s)
    middle, hollow = .55, .57
    ripple = .022 * np.cos(across * 11 + along * .5) + .014 * np.cos(across * 23 - along * 1.1) + .02 * np.sin(along * 2.1 + 2 * np.cos(across))
    oz, oy = rounded(across, high[0], high[1] - middle, 3.4)
    top = np.clip((oy + middle - high[1] + .12) / .12, 0, 1)        # its back is worn: one walks and builds there
    scale = 1 - .03 + ripple * (1 - top) + .03 * top
    bump = trees.wobble(np.stack([along * 1.3, oy, oz], -1).reshape(-1, 3), 41).reshape(across.shape) * .018 * (1 - top)
    oz, oy = oz * (scale + bump), np.minimum(oy * (scale + bump) + middle, high[1])
    iz, iy = rounded(across, .67, .63, 2.8)
    wave = 1 + .03 * np.cos(across * 7 + along * 1.7)
    iz, iy = iz * wave, np.maximum(iy * wave + hollow, -.06)
    # Its west end broke off in long splinters.
    splinter = np.abs(((a * 9 / np.pi) % 2) - 1) * .22 + .12 * np.cos(a * 3) + .10
    splinter[-1] = splinter[0]
    ends = along + splinter * np.clip((low[2] + .9 - along) / .9, 0, 1)
    outer, inner = np.stack([oz, oy, ends], -1), np.stack([iz, iy, ends], -1)
    y, x, z = ((v[1:, 1:] + v[:-1, 1:] + v[1:, :-1] + v[:-1, :-1]) / 4 for v in (oy, along, oz))
    gone = (marks.SKY[0] < x) & (x < marks.SKY[1]) & (np.abs(z) < .45 - .04 * np.cos(x * 9)) & (y > 1.2)
    for at, wide, side in marks.HOLES:
        arch = marks.HOLE_HIGH * np.clip(1 - np.abs((x - at) / (wide / 2)) ** 6, 0, 1) ** .25
        gone |= (np.abs(x - at) < wide / 2) & (z * side > 0) & (y < arch)
    shell(look, outer, inner, np.stack([across * .95, along], -1), gone, (BARK, BEAM, BEAM))
    # The root plate: a wall of earth and roots round the way through.
    b = np.linspace(0, 2 * np.pi, 121)
    r = np.linspace(0, 1, 15)[:, None]
    jag = 1 + .05 * np.cos(b * 3 + 1) + .035 * np.cos(b * 5 + 2) + np.interp(b, np.linspace(0, 2 * np.pi, 61), rng.normal(0, .028, 61))
    jag[-1] = jag[0]
    pz, py = rounded(b, .68, .64, 2.8)
    qz, qy = rounded(b, 2.02, 2.17, 2.2)
    faces = []
    for side in (0, 1):
        lump = .05 * np.cos(b * 8 + r * 9 + side) + .04 * np.cos(b * 3 - r * 14)
        lump[:, -1] = lump[:, 0]
        bulge = np.sin(np.pi * np.clip(r, 0, 1)) * .10 + lump * np.sin(np.pi * r)
        east = high[2] + (-.02 - bulge * .6 if side == 0 else .55 + bulge)
        faces.append(np.stack([pz + (qz * jag - pz) * r, np.maximum(hollow + py + (qy * jag - py) * r, -.5), np.broadcast_to(east, (15, 121))], -1))
    shell(look, faces[1], faces[0], np.stack([np.broadcast_to(b * 1.4, (15, 121)), np.broadcast_to(r * 1.5, (15, 121))], -1), np.zeros((14, 120), bool), (EARTH, EARTH, EARTH))
    for k in range(26):
        turn, out = 2 * np.pi * k / 26 + rng.uniform(-.08, .08), rng.uniform(.80, 1.02)
        if np.sin(turn) < -.25:
            continue
        foot = np.array([np.cos(turn) * out, hollow + np.sin(turn) * out, high[2] + .35])
        t, long, bend = np.linspace(0, 1, 18)[:, None], rng.uniform(1.1, 1.9), rng.uniform(-.5, .5)
        way = np.array([np.cos(turn), np.sin(turn), .30])
        line = foot + way * t * long + np.array([-np.sin(turn), np.cos(turn), 0]) * bend * t ** 2 + rng.normal(0, .02, (18, 3)) * t
        look.h.rope(line, .085 * (1 - .9 * t[:, 0]) * rng.uniform(.7, 1.2) + .008, BARK, 9, rng.uniform(.75, .95))


def drawn(mark, seed):
    look = Look(seed)
    for p in mark.pieces:
        if not p["seen"]:
            continue
        low, high = np.array(p["low"], float)[::-1], np.array(p["high"], float)[::-1]
        how, size = p["how"], p.get("size", 1.0)
        yaw = look.rng.uniform(0, 2 * np.pi)
        if how == "stones":
            look.stones(low, high, p.get("worn", False))
        elif how == "beam" and p.get("round"):
            k = int(np.argmax(high - low))
            start, end = (low + high) / 2, (low + high) / 2
            start[k], end[k] = low[k], high[k]
            look.h.round(start, end, min((high - low)[j] for j in range(3) if j != k) / 2)
        elif how in ("beam", "iron"):
            look.bar(low, high, int(np.argmax(high - low)), BEAM if how == "beam" else IRON, **(dict(worn=.0004, edge=.001) if p.get("blade") else dict(worn=.003, edge=.008)))
        elif how == "boards":
            look.boards(low, high, AXES[p["along"]])
        elif how == "bracket" and p["stops"]:
            look.bracket(low, high)
        elif how == "bracket":
            for k in range(3):
                at = low + np.array([look.rng.uniform(-.1, .1), .012 * k, look.rng.uniform(-.12, .12)]) * size
                look.bracket(at - np.array([.09, .03, .11]) * size, at + np.array([.09, 0, .11]) * size)
        elif how == "crag":
            look.crag(low, high)
        elif how == "arch":
            look.arch(low, high)
        elif how == "spoil":
            look.lumps(low, high, EARTH, .62, .9)
        elif how == "rails":
            look.rails(low, high)
        elif how == "cloth":
            # A length hung over a pole: thin, its foot uneven.
            low = low + [0, look.rng.uniform(-.06, .06), 0]
            look.block(low, high, gear.CLOTH, .004, .002, light=DYES[p.get("dye", 0)])
        elif how == "pool":
            look.pool(low, high, p.get("of", "Well"))
        elif how == "bell":
            look.bell(low, high)
        elif how == "disc":
            middle, far = (low + high) / 2, (high[2] - low[2]) / 2
            look.h.round([middle[0], low[1], middle[2]], [middle[0], high[1], middle[2]], far, 12, 0)
        elif how == "cask":
            look.cask(low, high)
        elif how == "trunk":
            trunk(look, low, high)
        elif how == "wheel":
            look.wheel(low, high)
        elif how == "cog":
            look.cog(low, high, p.get("flat", False))
        elif how == "roof":
            look.roof(low, high)
        elif how == "sack":
            look.h.sack(low, yaw, .70 * size, .42 * size, .24 * size)
        elif how == "crate":
            gear.crate(look.h, low, .3, [.62 * size, .42 * size, .46 * size])
        elif how == "rope":
            look.put(gear.coil, low, yaw, size)
        elif how == "sawdust":
            look.put(gear.chips, low, yaw, size)
        elif how == "boards_heap":
            look.put(gear.planks, low, 0.0, size)
        elif how == "rubble":
            look.h.stone(low - [0, size * .15, 0], size, yaw)
        elif how == "fern":
            look.put(plants.fern(int(look.rng.integers(1000)), 9, .62), low, yaw, size)
        elif how == "moss":
            look.put(plants.moss(int(look.rng.integers(1000)), 7), low, yaw, size)
        else:
            raise ValueError(f"nobody knows how to draw {how!r}")
    return look.done()


def main(to):
    """Returns {shape: (triangles, [materials])}."""
    made = {}
    for k, (name, make) in enumerate(marks.MARKS.items()):
        parts = drawn(make(), 900 + 10 * k)
        made[name] = trees.write(parts, to / f"{name}.glb"), [part.removeprefix("Scan_") for part in parts if part.startswith("Scan_")]
    return made


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    print(main(folder))
