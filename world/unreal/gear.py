"""What people leave lying about: crates, pails, sacks, boards, logs, tools. Laid together from scanned things and from own
shapes that wear a scanned wood, cloth or iron. Everything here is lower than a step or it would stop nobody and look wrong;
see FFGrowth.h. In metres, y up; each part is named Scan_<scan>, whose pictures it wears."""
import numpy as np

import trees
from trees import unit

BOARD, BEAM, CLOTH, IRON, BARK, ENDS, ROCK = "raw_plank_wall", "rough_wood", "hessian_380", "rust_coarse_01", "jolcham_oak_bark_01", "log_end", "mossy_rock"
EARTH, ASH, NEEDLES = "brown_mud_dry", "burned_ground_01", "forrest_ground_03"
# Where one board ends and the next begins in the picture of BOARD, from its top.
ROWS = np.array([24, 79, 128, 185, 243, 358, 409, 464, 515, 566, 620, 676, 729, 779, 832, 886, 940, 991]) / 1024
ROWS = np.stack([ROWS[:-1], ROWS[1:]], 1)[np.diff(ROWS) < .07]
# So many metres of wood, bark, cloth or iron are in one picture.
LONG = {BOARD: 2.0, BEAM: 1.2, CLOTH: .55, IRON: .8, BARK: 1.3, ROCK: 1.6, EARTH: 1.1, ASH: 1.3, NEEDLES: .9}


def turned(yaw=0.0, tip=0.0, roll=0.0):
    """Rolled about its length (x), then tipped up at its far end, then turned about the upright."""
    (cy, sy), (ct, st), (cr, sr) = ((np.cos(a), np.sin(a)) for a in (yaw, tip, roll))
    return np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]]) @ np.array([[ct, -st, 0], [st, ct, 0], [0, 0, 1]]) @ np.array([[1, 0, 0], [0, cr, -sr], [0, sr, cr]])


class Heap:
    def __init__(self, seed, whole):
        self.rng, self.whole, self.parts = np.random.default_rng(seed), whole, {}

    def add(self, scan, p, n, uv, i, at=(0, 0, 0), turn=None, size=1.0, light=1.0):
        if turn is not None:
            p, n = p @ turn.T, n @ turn.T
        some = self.parts.setdefault(scan, [])
        some.append((p * size + at, unit(n), uv, np.asarray(i), np.full(len(p), light)))

    def scan(self, name, at=(0, 0, 0), turn=None, size=1.0, only=None):
        """A scanned thing, its foot at `at`; `only` some of its pieces, each around its own middle if it is one alone."""
        pieces = {key: one for key, one in self.whole(name).items() if only is None or key in only}
        assert pieces, f"{name} has no {only}"
        for p, n, uv, i in pieces.values():
            if only and len(only) == 1:
                p = p - [*((p.min(0) + p.max(0)) / 2)]
                p = p - [0, p[:, 1].min(), 0]
            self.add(name, p, n, uv, i, at, turn, size)

    def loft(self, scan, rings, normals, u, v, ends=None, at=(0, 0, 0), turn=None, light=1.0):
        """A skin over rings of points (many, round, 3), closed by the last point of each ring lying on the first."""
        many, round_ = rings.shape[:2]
        k = (np.arange(many - 1)[:, None] * round_ + np.arange(round_ - 1)).reshape(-1)
        i = np.concatenate([np.stack([k, k + 1, k + round_ + 1], 1), np.stack([k, k + round_ + 1, k + round_], 1)])
        p, n = rings.reshape(-1, 3), normals.reshape(-1, 3)
        # The right way round, whatever way the ring runs.
        a, b, c = (p[i[:, j]] for j in range(3))
        if (np.cross(b - a, c - a) * n[i[:, 0]]).sum() < 0:
            i = i[:, ::-1]
        self.add(scan, p, n, np.stack([np.broadcast_to(u, (many, round_)), np.broadcast_to(v, (many, round_))], -1).reshape(-1, 2), i, at, turn, light=light)
        for ring, way in ((0, -1), (-1, 1)) if ends else ():
            q = rings[ring, :-1]
            middle, out = q.mean(0), unit(np.cross(q[1] - q[0], q[len(q) // 3] - q[0])[None])[0]
            out = out if out @ (rings[ring].mean(0) - rings[ring - 1 if ring else 1].mean(0)) > 0 else -out
            away = q - middle
            one = unit(away[:1])[0]
            two = np.cross(out, one)
            wide = np.linalg.norm(away, axis=1).max()
            flat = np.stack([away @ one, away @ two], 1) / wide
            uv = np.concatenate([[[0, 0]], flat]) * (.485 if ends == "round" else .12) + (.5 if ends == "round" else self.rng.uniform(.3, .7, 2))
            m = len(q)
            fan = np.stack([np.zeros(m, int), 1 + np.arange(m), 1 + (np.arange(m) + 1) % m], 1)
            tri = np.concatenate([[middle], q])
            if (np.cross(tri[1] - tri[0], tri[2] - tri[0]) @ out) < 0:
                fan = fan[:, ::-1]
            self.add(ENDS, tri, np.tile(out, (m + 1, 1)), uv, fan, at, turn, light=light)

    def bar(self, size, at, yaw=0.0, tip=0.0, roll=0.0, scan=BOARD, worn=.0025, edge=.005, bow=0.0, light=None, ends=True):
        """A board, beam or iron: `size` long, high, wide; with broken edges, a little crooked, and its grain along it."""
        long, high, wide = size
        edge = min(edge, high * .3, wide * .3)
        many = max(3, int(long / .12) + 1)
        a, b = high / 2, wide / 2
        ring = np.array([[a, -b + edge], [a, b - edge], [a - edge, b], [-a + edge, b], [-a, b - edge], [-a, -b + edge], [-a + edge, -b], [a - edge, -b], [a, -b + edge]])
        normal = np.array([[1, 0], [1, 0], [0, 1], [0, 1], [-1, 0], [-1, 0], [0, -1], [0, -1], [1, 0]], float)
        x = np.linspace(-long / 2, long / 2, many)
        rings = np.zeros((many, 9, 3))
        rings[..., 0], rings[..., 1:] = x[:, None], ring
        # The corners wear unevenly, and boards warp.
        loss = self.rng.normal(0, worn, (many, 9))
        loss[:, 8] = loss[:, 0]
        rings[..., 1:] += normal * loss[..., None] - np.sign(ring) * abs(self.rng.normal(0, worn, (many, 1, 1)))
        rings[..., 1] += (bow * (4 * (x / long) ** 2 - 1))[:, None]
        rings[0, :, 0] += self.rng.normal(0, .003)
        normals = np.concatenate([np.zeros((many, 9, 1)), np.broadcast_to(normal, (many, 9, 2))], -1)
        u = x[:, None] / LONG[scan] + self.rng.random()
        if scan == BOARD:
            low, top = ROWS[self.rng.integers(len(ROWS))]
            part = np.array([-1, 1, 1, -1, -1, 1, 1, -1, -1]) * np.where(abs(normal[:, 0]) > 0, wide, high) / 2 / LONG[scan]
            v = (low + top) / 2 + np.clip(part, -(top - low) * .42, (top - low) * .42)
        else:
            v = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(ring, axis=0), axis=1))]) / LONG[scan] + self.rng.random()
        if scan == BEAM:       # its grain runs up the picture
            u, v = np.broadcast_to(v, (many, 9)), np.broadcast_to(u, (many, 9))
        self.loft(scan, rings, normals, u, v, "sawn" if ends and scan != IRON else None, at, turned(yaw, tip, roll), light or self.rng.uniform(.75, 1))
        if scan == IRON:
            for s in (0, -1):
                q = rings[s, :-1]
                n = np.tile([1. if s else -1., 0, 0], (8, 1))
                fan = np.array([(0, k, k + 1) for k in range(1, 7)])
                fan = fan if (np.cross(q[1] - q[0], q[2] - q[0])[0] > 0) == bool(s) else fan[:, ::-1]
                self.add(IRON, q, n, q[:, 1:] / LONG[IRON], fan, at, turned(yaw, tip, roll))

    def round(self, start, end, thick, sides=18, crooked=.004):
        """A round of wood: bark outside, rings at its sawn ends."""
        start, end = np.asarray(start, float), np.asarray(end, float)
        way = unit((end - start)[None])[0]
        one = unit(np.cross(way, [.3, .9, .2])[None])[0]
        two, many = np.cross(way, one), max(4, int(np.linalg.norm(end - start) / .07) + 2)
        a = np.linspace(0, 2 * np.pi, sides + 1)
        t = np.linspace(0, 1, many)
        lumps = 1 + .035 * np.sin(2 * a + self.rng.uniform(0, 6)) + .025 * np.sin(3 * a + self.rng.uniform(0, 6)) + .02 * np.sin(5 * a + self.rng.uniform(0, 6))
        rough = self.rng.normal(0, .012, (many, sides + 1))
        rough[:, -1] = rough[:, 0]
        wide = thick * (lumps * (1 - .06 * t[:, None]) + rough)
        out = np.cos(a)[:, None] * one + np.sin(a)[:, None] * two
        swing = (np.sin(t * np.pi)[:, None] * self.rng.normal(0, crooked, 2)) @ np.stack([one, two])
        rings = start + t[:, None, None] * (end - start) + swing[:, None] + wide[..., None] * out
        self.loft(BARK, rings, np.broadcast_to(out, rings.shape), np.linspace(0, 2 * np.pi * thick / LONG[BARK], sides + 1) + self.rng.random(),
                  (t * np.linalg.norm(end - start) / LONG[BARK])[:, None] + self.rng.random(), "round", light=self.rng.uniform(.8, 1))

    def split(self, at, long, thick, yaw, tip=0.0, roll=0.0):
        """A quarter of a round: bark on its back, two pale split faces."""
        a = np.linspace(-np.pi / 4, np.pi / 4, 7)
        many = max(3, int(long / .08) + 1)
        x, turn = np.linspace(-long / 2, long / 2, many), turned(yaw, tip, roll)
        back = np.stack([np.cos(a), np.sin(a)], 1) * thick
        lie = np.array([thick * .45, 0])
        rings = np.concatenate([np.broadcast_to(x[:, None, None], (many, 7, 1)), np.broadcast_to(back - lie, (many, 7, 2))], -1) + self.rng.normal(0, .0025, (many, 7, 3)) * [0, 1, 1]
        out = np.concatenate([np.zeros((7, 1)), np.stack([np.cos(a), np.sin(a)], 1)], 1)
        self.loft(BARK, rings, np.broadcast_to(out, rings.shape), np.linspace(0, .5, 7) * thick / .1 + self.rng.random(), x[:, None] / LONG[BARK] + self.rng.random(), None, at, turn)
        heart = np.concatenate([x[:, None], np.zeros((many, 2)) - lie + self.rng.normal(0, .004, (many, 2))], 1)
        low, top = ROWS[self.rng.integers(len(ROWS))]
        for side in (0, 6):
            strip = np.stack([rings[:, side], (rings[:, side] + heart) / 2 + self.rng.normal(0, .003, (many, 3)) * [0, 1, 1], heart], 1)
            n = np.array([0, np.sin(a[side]), -np.cos(a[side])]) * (1 if side else -1)
            n = n * np.sign(n[2] * (1 if side else -1) or 1)
            self.loft(BOARD, strip, np.broadcast_to(n, strip.shape), x[:, None] / LONG[BOARD] + .37 * side, np.array([low + .008, (low + top) / 2, top - .008]), None, at, turn)
        for ring, way in ((0, -1.), (-1, 1.)):
            q = np.concatenate([heart[ring][None], rings[ring]])
            fan = np.array([(0, k, k + 1) for k in range(1, 7)])
            fan = fan if (np.cross(q[1] - q[0], q[2] - q[0])[0] > 0) == (way > 0) else fan[:, ::-1]
            self.add(ENDS, q, np.tile([way, 0, 0], (8, 1)), (q[:, 1:] + lie) / thick * .47 + .5, fan, at, turn)

    def rope(self, points, thick, scan=CLOTH, sides=7, light=.8):
        points = np.asarray(points, float)
        way = unit(np.gradient(points, axis=0))
        side = unit(np.cross(way, [0.02, 1, 0.01]))
        up = np.cross(side, way)
        a = np.linspace(0, 2 * np.pi, sides + 1)
        out = np.cos(a)[None, :, None] * side[:, None] + np.sin(a)[None, :, None] * up[:, None]
        far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))])
        # Its strands wind about it: the skin swells and sinks slantwise.
        swell = 1 + (.13 * np.sin(3 * a[None] - far[:, None] / thick * 1.1) if scan == CLOTH else 0)
        thick = np.broadcast_to(thick, len(points))
        self.loft(scan, points[:, None] + out * (thick[:, None] * swell)[..., None], out, a / (2 * np.pi) * .12, far[:, None] / LONG[scan] / .9, None, light=light)

    def hoop(self, at, wide, high, thick=.004, yaw=0.0, tip=0.0, from_=0.0, to=2 * np.pi):
        """A flat band of iron, bent round."""
        a = np.linspace(from_, to, 36)
        wave = wide * (1 + self.rng.normal(0, .006, 36))
        if to - from_ > 6.28:
            wave[-1] = wave[0]
        for way in (1, -1):
            out = np.stack([np.cos(a), np.zeros(36), np.sin(a)], 1)
            rings = np.stack([out * (wave + way * thick / 2)[:, None] + [0, y, 0] for y in (0, high)], 1)
            self.loft(IRON, rings, np.broadcast_to(out[:, None] * way, rings.shape), (a * wide / LONG[IRON])[:, None], np.array([0, high / LONG[IRON]]), None, at, turned(yaw, tip), .8)

    def sack(self, at, yaw, long=.70, wide=.42, high=.24, empty=False):
        """A tied sack, lying: heavy at its foot, folds running to its neck."""
        rng, many, sides = self.rng, 34, 40
        t, a = np.linspace(0, 1, many), np.linspace(0, 2 * np.pi, sides + 1)
        body = np.interp(t, [0, .03, .10, .25, .5, .68, .78, .83, .86, .92, 1], [.02, .55, .86, .98, 1, .86, .52, .20, .17, .34, .42])
        x = np.interp(t, [0, .03, .78, 1], [.03, .015, .84, 1.0]) * long - long / 2
        fold = np.clip((t - .45) / .35, 0, 1) ** 1.3
        waves = sum(much * np.sin(k * a + rng.uniform(0, 6) + 1.2 * t[:, None] * w) for k, much, w in ((5, .05, 1), (8, .06, -1), (13, .05, .5)))
        dents = sum(.035 * np.sin(k * a + q * 7 * t[:, None] + rng.uniform(0, 6)) for k, q in ((2, 1), (3, -1), (4, 1.6)))
        r = body[:, None] * (1 + waves * (.12 + fold[:, None]) + dents)
        r[:, -1] = r[:, 0]
        # Its weight presses it flat below, and its sides bulge.
        y = np.sin(a) * r * high * .62
        flat = -high * .36
        z = np.cos(a) * r * wide / 2 * (1 + .10 * np.clip(-np.sin(a), 0, 1))
        y = np.where(y < flat, flat + (y - flat) * .12, y) - flat - np.where(t > .7, (t - .7) * high * .55, 0)[:, None] * (body[:, None] < .6)
        rings = np.stack([np.broadcast_to(x[:, None], y.shape), np.maximum(y, .004), z], -1)
        along, across = np.gradient(rings, axis=0), np.gradient(rings, axis=1)
        across[:, 0] = across[:, -1] = rings[:, 1] - rings[:, -2]
        n = np.cross(across, along)
        if (n * (rings - rings.mean(1, keepdims=True))).sum() < 0:
            n = -n
        n[0] = [-1, 0, 0]
        turn = turned(yaw)
        self.loft(CLOTH, rings, unit(n.reshape(-1, 3)).reshape(n.shape), t[:, None] * long / LONG[CLOTH] + rng.random(), a / (2 * np.pi) * round(np.pi * wide / LONG[CLOTH]) + rng.random(), None, at, turn, rng.uniform(.8, 1))
        k = int(np.argmin(abs(t - .855)))
        middle = rings[k].mean(0)
        b = np.linspace(0, 4 * np.pi, 40)
        reach = abs(rings[k] - middle).max(0)
        tie = middle + np.stack([np.linspace(-.008, .008, 40), np.sin(b) * (reach[1] + .004), np.cos(b) * (reach[2] + .004)], 1)
        self.rope(tie @ turn.T + at, .005, light=.55)

    def heap(self, scan, at, wide, height, rough=.06, sides=44, rows=20, stretch=1.0):
        """Loose stuff on the ground. `height(x, z)` for places in parts of `wide`, 0 at the rim; the rim runs out under the grass."""
        rng = self.rng
        a, r = np.linspace(0, 2 * np.pi, sides + 1), np.linspace(0, 1.12, rows) ** .85
        ragged = 1 + sum(rng.uniform(.03, .08) * np.sin(k * a + rng.uniform(0, 6)) for k in (2, 3, 5, 7))
        x, z = np.cos(a) * r[:, None] * ragged, np.sin(a) * r[:, None] * ragged
        turn, off = rng.uniform(0, 6, 3), rng.uniform(0, 99, 3)
        lumps = sum(much * np.sin((x * np.cos(t) + z * np.sin(t)) * f + o + 1.7 * np.sin((z * np.cos(t) - x * np.sin(t)) * f * .8 + o)) for t, o, f, much in zip(turn, off, (7, 15, 31), (.5, .3, .2)))
        fine = rng.normal(0, .22, x.shape)
        fine[0], fine[:, -1] = fine[0, 0], fine[:, 0]
        inside = np.clip((1.06 - r) * 6, 0, 1)[:, None]
        y = height(x, z) + (lumps + fine) * rough * inside * wide - .05 * (1 - inside)
        p = np.stack([x * wide * stretch, y, z * wide], -1)
        n = np.cross(np.gradient(p, axis=1), np.gradient(p, axis=0))
        n[:, 0] = n[:, -1] = n[:, 0] + n[:, -1]
        n = unit((n * np.sign(n[..., 1:2] + 1e-9)).reshape(-1, 3)).reshape(n.shape)
        n[0] = [0, 1, 0]
        self.loft(scan, p, n, p[..., 0] / LONG[scan] + rng.random(), p[..., 2] / LONG[scan] + rng.random(), None, at)

    def clod(self, scan, at, size):
        """A lump of something, uneven, in 32 faces."""
        a, up = np.linspace(0, 2 * np.pi, 9), np.array([-1, -.5, .15, .72, 1.])
        out = np.stack([np.cos(a) * np.sqrt(1 - up[:, None] ** 2), np.broadcast_to(up[:, None], (5, 9)), np.sin(a) * np.sqrt(1 - up[:, None] ** 2)], -1)
        r = self.rng.uniform(.45, 1.25, (5, 9))
        r[:, -1], r[0], r[-1] = r[:, 0], r[0, 0], r[-1, 0]
        self.loft(scan, out * r[..., None] * size * [1, .8, 1], out, a / 6.28 * .2 + self.rng.random(), up[:, None] * size / LONG[scan] + self.rng.random(), None, at)

    def done(self):
        out = {}
        for scan, some in self.parts.items():
            first = np.cumsum([0] + [len(one[0]) for one in some[:-1]])
            light = np.concatenate([one[4] for one in some])
            out[f"Scan_{scan}"] = dict(p=np.concatenate([a[0] for a in some]), n=np.concatenate([a[1] for a in some]), uv=np.concatenate([a[2] for a in some]),
                                       i=np.concatenate([a[3] + f for a, f in zip(some, first)]), c=np.stack([light, light, light, np.ones_like(light)], 1))
        return out


def planks(h):
    """Sawn boards, stacked knee high on two bearers."""
    rng = h.rng
    for x in (-.62, .62):
        h.bar([.9, .07, .09], [x, .035, 0], np.pi / 2, scan=BEAM, worn=.004, edge=.010)
    y = .07
    for row, many in enumerate((5, 5, 5, 4, 2)):
        high = .034
        for k in range(many):
            h.bar([2.05 + rng.normal(0, .05), high, .145], [rng.normal(0, .04), y + high / 2 + .001, (k - (many - 1) / 2) * .156 + rng.normal(0, .006)],
                  rng.normal(0, .012), bow=rng.normal(0, .004))
        y += high + .003
        if row in (1, 3):      # laths, so that they dry
            for x in (-.6, .6):
                h.bar([.80, .016, .030], [x, y + .008, 0], np.pi / 2, light=.7)
            y += .017
    h.bar([1.5, .034, .145], [.2, .10, .62], .10, 0, 1.15, bow=.006)


def woodpile(h):
    """Short logs stacked knee high between stakes, and two that rolled off."""
    rng = h.rng
    for row, many in enumerate((6, 5, 4)):
        for k in range(many):
            x, y, r = (k - (many - 1) / 2) * .152 + rng.normal(0, .004), .072 + row * .125, rng.uniform(.066, .076)
            off = rng.normal(0, .03)
            if rng.random() < .3:
                h.split([x, y - .01, off], .62, .085, np.pi / 2, 0, rng.uniform(0, 6))
            else:
                h.round([x, y, -.31 + off], [x + rng.normal(0, .008), y, .31 + off], r)
    for x in (-.50, .50):
        for z in (-.2, .2):
            h.bar([.44, .042, .042], [x * (1 + .02 * z), .20, z], 0, np.pi / 2 - .03 * np.sign(x), scan=BEAM, worn=.005, edge=.012)
    h.round([.72, .068, -.20], [1.02, .068, .33], .068)
    h.split([-.80, .05, .35], .55, .09, .7, 0, 2.2)


def chopping(h):
    """A chopping block with the axe in it, split wood about it, and chips."""
    rng = h.rng
    h.round([0, -.02, 0], [0, .37, 0], .20, 28, 0)
    # The axe stands on its edge, the handle rising.
    h.scan("wooden_axe", [.10, .345, .02], turned(.7, .42) @ np.array([[0, 1, 0], [0, 0, 1], [1, 0, 0]], float) @ np.diag([1., 1, 1]), 1.0)
    for k in range(11):
        a, d = rng.uniform(0, 2 * np.pi), rng.uniform(.38, .80)
        h.split([np.cos(a) * d, .045, np.sin(a) * d], rng.uniform(.30, .40), rng.uniform(.07, .10), rng.uniform(0, np.pi), rng.normal(0, .05), rng.uniform(0, 6))
    for k in range(70):
        a, d = rng.uniform(0, 2 * np.pi), .22 + rng.exponential(.22)
        h.bar([rng.uniform(.03, .08), .005, rng.uniform(.012, .028)], [np.cos(a) * d, .006, np.sin(a) * d], rng.uniform(0, np.pi), rng.normal(0, .15), rng.normal(0, .2), worn=.001, edge=.001, ends=False)


def sacks(h, burst):
    """Sacks set down and not fetched."""
    h.sack([0, 0, 0], .2), h.sack([.05, 0, .42], -.12, .68, .40, .22), h.sack([.02, .20, .20], .75, .66, .38, .20)
    if burst:
        h.sack([.78, 0, -.16], 2.2, .60, .38, .15)


def crates(h, second):
    """Goods boxes, one of them pried open."""
    rng = h.rng
    h.scan("wooden_crate_02", [0, 0, 0], turned(.15), .82)
    if second:
        h.scan("wicker_basket_01", [.62, .0, .22], turned(.9), 1.25)
    else:
        h.scan("wooden_crate_01", [.60, 0, .20], turned(1.1), .95)
    h.bar([.62, .018, .09], [.42, .012, -.42], 2.0, .02), h.bar([.55, .018, .09], [.50, .030, -.38], 1.3, .0)


def pails(h, both):
    h.scan("wooden_bucket_02" if both else "wooden_bucket_01", [0, 0, 0], turned(.5))
    if both:
        h.scan("wooden_bucket_01", [.62, .165, .12], turned(.6, -np.pi / 2 + .06), only=["wooden_bucket_01"])


def barrel(h, many):
    """What is left of a barrel: staves fallen apart and a hoop or two."""
    rng, name = h.rng, "wooden_barrels_01"
    h.scan(name, [0, 0, 0], turned(rng.uniform(0, 6)), only=[f"{name}_piece{'01' if many else '02'}"])
    for k in range(3, 18):
        if k in (8, 9, 1) or rng.random() < .25:
            continue
        a, d = k * 2.4 + rng.normal(0, .2), .42 + .33 * rng.random()
        h.scan(name, [np.cos(a) * d, .0, np.sin(a) * d], turned(rng.uniform(0, 6)), only=[f"{name}_piece{k:02}"])
    h.hoop([.30, .004, -.25], .33, .035, tip=.03)


def camp(h):
    """A fire that somebody has left: a ring of stones, burnt ends, a log to sit on."""
    h.scan("stone_fire_pit", [0, -.06, 0], None, .80)
    for k in range(5):
        a = k * 1.257 + h.rng.normal(0, .2)
        h.scan("dry_branches_medium_01", [.10 * np.cos(a), .12, .10 * np.sin(a)], turned(-a, .22), h.rng.uniform(.42, .5), [f"dry_branches_medium_01_{'bc'[k % 2]}"])
    h.scan("dead_tree_trunk", [0, 0, 1.05], turned(.08), .72)


def wheel(h, spokes=10):
    """A cart wheel taken off and leant on nothing: it lies on its nave."""
    rng, wide = h.rng, .56
    turn = turned(0, 0, .13)
    y = .085
    for k in range(5):         # five felloes of bent ash
        a = np.linspace(k * 2 * np.pi / 5 + .008, (k + 1) * 2 * np.pi / 5 - .008, 12)
        out = np.stack([np.cos(a), 0 * a, np.sin(a)], 1)
        ring = np.array([[.036, -.024], [.036, .024], [.030, .030], [-.030, .030], [-.036, .024], [-.036, -.024], [-.030, -.030], [.030, -.030], [.036, -.024]])
        normal = np.array([[1, 0], [1, 0], [0, 1], [0, 1], [-1, 0], [-1, 0], [0, -1], [0, -1], [1, 0]], float)
        rings = out[:, None] * (wide + ring[None, :, :1]) + np.array([0, 1, 0]) * ring[None, :, 1:]
        normals = out[:, None] * normal[None, :, :1] + np.array([0, 1, 0]) * normal[None, :, 1:]
        low, top = ROWS[rng.integers(len(ROWS))]
        h.loft(BEAM, rings, normals, np.linspace(0, .22, 9) + rng.random(), (a * wide / LONG[BEAM])[:, None], "sawn", [0, y, 0], turn, rng.uniform(.7, .85))
    for k in range(spokes):
        if k == 3:             # one is gone, that is why it lies here
            continue
        a = k * 2 * np.pi / spokes
        h.bar([wide - .10, .030, .042], (np.array([np.cos(a), 0, -np.sin(a)]) * (wide + .06) / 2) @ turn.T + [0, y, 0], a, 0, 0, scan=BEAM, worn=.003, edge=.012, light=.85, ends=False)
    t, a = np.array([-.10, -.095, -.05, 0, .05, .095, .10]), np.linspace(0, 2 * np.pi, 21)
    r = np.array([.055, .062, .078, .086, .078, .062, .055])
    out = np.stack([np.cos(a), 0 * a, np.sin(a)], 1)
    h.loft(BEAM, out[None] * r[:, None, None] + t[:, None, None] * np.array([0, 1, 0]), np.broadcast_to(out, (7, 21, 3)), a / 6.28 * .4, t[:, None] / LONG[BEAM], "round", [0, y, 0], turn, .75)
    for way, size in ((1, .605),):
        b = np.linspace(0, 2 * np.pi, 61)
        out = np.stack([np.cos(b), 0 * b, np.sin(b)], 1)
        for r_, face in ((size, 1), (size - .010, -1)):
            rings = np.stack([out * r_ + [0, s, 0] for s in (-.032, .032)], 1)
            h.loft(IRON, rings, np.broadcast_to(out[:, None] * face, rings.shape), (b * r_ / LONG[IRON])[:, None], np.array([0, .08]), None, [0, y, 0], turn, .8)
        for s in (-.032, .032):
            rings = np.stack([out * (size - .010) + [0, s, 0], out * size + [0, s, 0]], 1)
            h.loft(IRON, rings, np.broadcast_to([0, np.sign(s), 0], rings.shape).astype(float), (b * size / LONG[IRON])[:, None], np.array([0, .013]), None, [0, y, 0], turn, .8)


def coil(h, turns=6):
    """A coil of hemp rope, its end trailing off."""
    t = np.linspace(0, 1, turns * 40)
    a = t * turns * 2 * np.pi
    r = .235 - .055 * np.mod(t * turns / 3, 1) + .008 * np.sin(a * .37)
    line = np.stack([np.cos(a) * r, .020 + .030 * np.floor(t * turns / 3 * .999) + .006 * np.sin(a * 1.7), np.sin(a) * r], 1)
    s = np.linspace(1, 0, 40)[1:-1]
    tail = line[0] + np.stack([s * .22 + .10 * np.sin(s * 5), -.002 * s, -s * .55], 1)
    h.rope(np.concatenate([tail, line]), .0165)


def scrap(h):
    """Offcuts from a smithy: bar ends, a bent strap, cinders."""
    rng = h.rng
    for k in range(9):
        h.bar([rng.uniform(.08, .34), rng.uniform(.012, .022), rng.uniform(.018, .045)], [rng.normal(0, .22), .012, rng.normal(0, .22)], rng.uniform(0, np.pi), rng.normal(0, .03), rng.uniform(0, 1), scan=IRON, worn=.001, edge=.003)
    h.hoop([.1, .0, -.1], .24, .030, tip=.04, from_=.2, to=3.6), h.hoop([-.18, .0, .12], .075, .020, .010, 1.0, 0, .6, 5.6)
    for k in range(3):
        h.scan("rock_moss_set_02", [rng.normal(0, .2), .0, rng.normal(0, .2)], turned(rng.uniform(0, 6)), .035, [f"rock_moss_set_02_rock{rng.integers(10, 14)}"])


def litter(h):
    """The sweepings of a busy place: splinters, stones and an offcut."""
    rng = h.rng
    for k in range(26):
        h.bar([rng.uniform(.04, .16), .007, rng.uniform(.012, .035)], [rng.normal(0, .3), .006, rng.normal(0, .3)], rng.uniform(0, np.pi), rng.normal(0, .06), rng.normal(0, .2), worn=.001, edge=.002, ends=False)
    for k in range(3):
        h.scan("rock_moss_set_02", [rng.normal(0, .3), -.004, rng.normal(0, .3)], turned(rng.uniform(0, 6)), rng.uniform(.012, .035), [f"rock_moss_set_02_rock{rng.integers(10, 14)}"])
    h.bar([.26, .032, .09], [rng.normal(0, .2), .016, rng.normal(0, .2)], rng.uniform(0, 3))


def chips(h):
    """Where somebody has hewn a beam."""
    rng = h.rng
    for k in range(34):
        a, d = rng.uniform(0, 6.28), abs(rng.normal(0, .3))
        h.bar([rng.uniform(.03, .10), .005, rng.uniform(.015, .045)], [np.cos(a) * d, .005, np.sin(a) * d], rng.uniform(0, 3.1), rng.normal(0, .12), rng.normal(0, .25), worn=.0015, edge=.001, bow=rng.uniform(0, .006), ends=False)


def millstone(h):
    """A worn-out stone that was never carried away: furrows, an eye, a chipped rim."""
    sides, a = 120, np.linspace(0, 2 * np.pi, 121)
    r = np.array([.0, .10, .102, .105, .16, .24, .32, .40, .48, .55, .60, .635, .655, .665, .660, .64])
    y = np.array([.03, .03, .10, .205, .222, .223, .224, .222, .219, .214, .207, .196, .175, .13, .06, -.03])
    chip = sum(m * np.sin(k * a + h.rng.uniform(0, 6)) for k, m in ((3, .004), (7, .004), (19, .003), (31, .002)))
    # Ten harps of furrows, that push the meal outwards.
    way = np.mod(a[None] * 10 / (2 * np.pi) + r[:, None] * 2.6, 1)
    furrow = np.clip(1 - abs(way - .5) / .10, 0, 1) * ((r > .13) & (r < .61))[:, None]
    wide = r[:, None] + chip * (r > .5)[:, None]
    p = np.stack([np.cos(a) * wide, y[:, None] - .016 * furrow + .002 * np.sin(5 * a + 9 * r[:, None]), np.sin(a) * wide], -1)
    n = np.cross(np.gradient(p, axis=1), np.gradient(p, axis=0))
    n[:, 0] = n[:, -1] = n[:, 0] + n[:, -1]
    n = unit((n + [0, 1e-9, 0]).reshape(-1, 3)).reshape(n.shape)
    n = n if n[6, 5, 1] > 0 else -n
    h.loft(ROCK, p, n, np.where(r[:, None] < .62, p[..., 0], a * .64) / LONG[ROCK], np.where(r[:, None] < .62, p[..., 2], y[:, None]) / LONG[ROCK], None, [0, 0, 0], turned(0, 0, .04))


def embers(h):
    """Where a smith tipped out the hearth: ash, clinker, burnt ends."""
    rng = h.rng
    h.heap(ASH, [0, 0, 0], .42, lambda x, z: .10 * np.clip(1 - x * x - z * z, 0, 1) ** 1.3, .045)
    for k in range(60):
        a, d = rng.uniform(0, 6.28), rng.random() ** .7
        h.clod(ASH, [np.cos(a) * d * .44, .10 * max(1 - d * d, 0) ** 1.3 + .006, np.sin(a) * d * .44], rng.uniform(.010, .030))


def molehills(h, many):
    at = np.zeros(3)
    for k in range(many):
        wide, high = h.rng.uniform(.17, .28), h.rng.uniform(.09, .15)
        h.heap(EARTH, at, wide, lambda x, z: high * np.clip(1 - x * x - z * z, 0, 1) ** 1.1, .07, 36, 16)
        for j in range(22):
            a, d = h.rng.uniform(0, 6.28), h.rng.random() ** .5 * 1.05
            h.clod(EARTH, at + [np.cos(a) * d * wide, high * max(1 - d * d, 0) ** 1.1 + .004, np.sin(a) * d * wide], h.rng.uniform(.008, .022))
        at = at + [h.rng.uniform(.4, .7), 0, h.rng.normal(0, .3)]


def anthill(h):
    """A wood ants' heap of needles and twigs, knee high."""
    h.heap(NEEDLES, [0, 0, 0], .56, lambda x, z: .38 * np.clip(1 - np.hypot(x, z), 0, 1) ** .85 * (1 - .12 * np.exp(-(x * x + z * z) * 20)), .022, 56, 26)
    for k in range(130):
        a, d = h.rng.uniform(0, 6.28), h.rng.random() ** .6
        h.bar([h.rng.uniform(.04, .10), .004, .005], [np.cos(a) * d * .54, .37 * (1 - d) ** .85 + .010, np.sin(a) * d * .54], h.rng.uniform(0, 3.1), h.rng.normal(0, .5), 0, BEAM, .0005, .001, ends=False)


def burrow(h):
    """A den: the earth thrown out in a fan before its mouth, which goes in under a lip."""
    def high(x, z):
        lip = .30 * np.exp(-((np.hypot(x, z + .25) - .42) / .20) ** 2) * np.clip(.35 - z * 1.6, 0, 1)
        hole = -.10 * np.exp(-(((x / .24) ** 2 + ((z + .22) / .22) ** 2)) ** 2)
        fan = .09 * np.exp(-((x / .55) ** 2 + ((z - .45) / .42) ** 2))
        return (lip + fan) * np.clip((1.06 - np.hypot(x, z)) * 4, 0, 1) + hole + .012
    h.heap(EARTH, [0, 0, 0], .74, high, .022, 72, 38)
    for k in range(60):
        a, d = h.rng.uniform(.3, 2.84), h.rng.random() ** .5 * .8
        x, z = np.cos(a) * d, .15 + np.sin(a) * d * .8
        h.clod(EARTH, [x * .74, float(high(np.float64(x), np.float64(z))) + .004, z * .74], h.rng.uniform(.010, .028))


def roots(h, many=4):
    """Roots that the rain has washed bare: gnarled, half in the soil, running off to one side."""
    rng = h.rng

    def root(start, turn, long, thick):
        t = np.linspace(0, 1, 40)
        a = turn + np.cumsum(rng.normal(0, .13, 40))
        step = long / 39
        path = np.asarray(start, float) + np.stack([np.cumsum(np.cos(a)) * step, np.zeros(40), np.cumsum(np.sin(a)) * step], 1)
        path[:, 1] = thick * .5 * (1 - t) + thick * .9 * np.sin(t * rng.uniform(5, 12) + rng.uniform(0, 6)) * (1 - t) - .05 * t
        knots = 1 + .16 * np.convolve(rng.normal(0, 1, 46), np.ones(7) / 3.5, "valid")
        h.rope(path, (thick * (1 - t) ** .7 + .004) * np.clip(knots, .7, 1.4), BARK, 14)
        return path

    for k in range(many):
        start = [rng.normal(0, .08), 0, (k - many / 2) * .16]
        main = root(start, (k - (many - 1) / 2) * .38 + rng.normal(0, .15), rng.uniform(.7, 1.5), rng.uniform(.030, .052))
        for at in (10, 19, 27):
            root(main[at], rng.choice([-1, 1]) * rng.uniform(.6, 1.3), rng.uniform(.2, .5), rng.uniform(.010, .018))


SHAPES = {
    "planks": planks, "crate_1": lambda h: crates(h, False), "crate_2": lambda h: crates(h, True), "sacks_1": lambda h: sacks(h, True), "sacks_2": lambda h: sacks(h, False),
    "woodpile_1": woodpile, "woodpile_2": woodpile, "chopping": chopping, "bucket_1": lambda h: pails(h, False), "bucket_2": lambda h: pails(h, True), "staves_1": lambda h: barrel(h, True),
    "staves_2": lambda h: barrel(h, False), "camp": camp, "wheel": wheel, "rope": coil, "scrap_1": scrap, "scrap_2": scrap, "litter_1": litter, "litter_2": litter, "chips_1": chips, "chips_2": chips,
    "millstone": millstone, "embers": embers, "molehills_1": lambda h: molehills(h, 4), "molehills_2": lambda h: molehills(h, 3), "anthill": anthill, "burrow": burrow, "roots_1": roots, "roots_2": roots,
}


def main(to, whole):
    """`whole(name)` gives the pieces of a scan, each in its place. Returns {shape: (triangles, [scans])}."""
    made = {}
    for k, (name, make) in enumerate(SHAPES.items()):
        heap = Heap(300 + k, whole)
        make(heap)
        made[name] = trees.write(heap.done(), to / f"{name}.glb"), list(heap.parts)
    return made


def log_end(folder, size=512):
    """The pictures of a sawn end: rings about a heart that is never quite in the middle, cracks, saw marks, bark at the rim."""
    from PIL import Image
    rng = np.random.default_rng(12)
    y, x = (np.mgrid[0:size, 0:size] + .5) / size * 2 - 1
    x, y = x - .06, y + .04
    a, r = np.arctan2(y, x), np.hypot(x, y)
    bent = r * (1 + .03 * np.sin(2 * a + 1) + .025 * np.sin(3 * a + 2) + .012 * np.sin(7 * a)) + .006 * np.sin(23 * a + 9 * r)
    step = np.cumsum(rng.uniform(.018, .052, 60))
    k = np.clip(np.searchsorted(step, bent), 1, 59)
    part = (bent - step[k - 1]) / (step[k] - step[k - 1])
    late = np.clip(part, 0, 1) ** 3
    fine = rng.normal(0, 1, (size, size))
    rays = np.interp(np.mod(a, 2 * np.pi), np.linspace(0, 2 * np.pi, 700), rng.normal(0, 1, 700))
    crack = np.zeros_like(r)
    for turn, long, wide in ((.5, .85, .022), (2.3, .6, .014), (3.9, .72, .016), (5.4, .4, .010)):
        off = abs(np.angle(np.exp(1j * (a - turn - .10 * np.sin(6 * r))))) * r
        crack = np.maximum(crack, np.clip(1 - off / (wide * np.clip(r * 1.4, .1, 1) * (r < long) + 1e-4), 0, 1))
    heart = np.clip(1 - bent / .55, 0, 1) ** .5
    saw = .5 + .5 * np.sin((x * .9 + y * .3) * 130 + 3 * np.sin(y * 4))
    light = .80 - .22 * late - .16 * heart + .025 * rays + .018 * fine - .03 * saw
    light = light * (1 - .82 * crack) * (1 - .6 * np.clip((bent - .93) / .05, 0, 1))
    colour = np.clip(light[..., None] * np.array([.80, .64, .45]) + heart[..., None] * np.array([.05, .0, -.02]), .02, 1)
    high = 1 - .25 * late - crack - .12 * saw + .02 * fine
    gy, gx = np.gradient(high)
    n = np.stack([-gx * 2.2, gy * 2.2, np.ones_like(gx)], -1)      # green up, as with the models
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    arm = np.stack([1 - .7 * crack, np.full_like(r, .88), np.zeros_like(r)], -1)
    for kind, one in (("colour", colour), ("normal", n * .5 + .5), ("arm", arm)):
        Image.fromarray((np.clip(one, 0, 1) * 255).round().astype("u1")).save(folder / f"{ENDS}_{kind}.jpg", quality=93, subsampling=0)
