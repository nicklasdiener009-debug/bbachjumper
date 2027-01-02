"""The smaller places of the big map, between the ones of places_blocks.py: farmsteads, windmills, stone
circles, charcoal burners' camps, hunters' lodges, old battlefields, fishing huts and camps by the road;
and what stands beside the roads. Plain boxes like all the rest, each place turned one of four ways.

`choose` says where they lie, `build` puts them up, `beside_the_roads` does the roads. Called by build_map.py.
"""
import math
import zlib

import numpy as np
from scipy.spatial import cKDTree

import pack
import places_blocks
import yard_blocks
from yard_blocks import cart, cask, crate, sack

# How many of each, and how far from its middle each stays level and free of trees, in metres.
MANY = {"farmstead": 16, "windmill": 10, "stone_circle": 10, "charcoal_camp": 12, "hunting_lodge": 12,
        "battlefield": 8, "fishing_hut": 14, "roadside_camp": 16}
REACH = {"farmstead": 17, "windmill": 13, "stone_circle": 12, "charcoal_camp": 12, "hunting_lodge": 12,
         "battlefield": 16, "fishing_hut": 10, "roadside_camp": 9}
# How near and how far the next road may be; the river has rules of its own for the fishing huts.
ROAD = {"farmstead": (35, 220), "windmill": (35, 300), "stone_circle": (120, 900), "charcoal_camp": (80, 700),
        "hunting_lodge": (120, 900), "battlefield": (28, 250), "fishing_hut": (24, 2000), "roadside_camp": (17, 24)}
# From the next one of any kind, and from the next of its own.
APART, OWN = 170, 420


class Turned(places_blocks.Thing):
    """A thing that is built as if it looked north, and turned by quarters."""

    def __init__(self, name, x, z, height, seed, tier, turn):
        super().__init__(name, x, z, height, seed, tier)
        self.turn = turn

    def _at(self, x, z):
        for _ in range(self.turn):
            x, z = z, -x
        return x, z

    def box(self, kind, x0, z0, x1, z1, y0, y1):
        (a, b), (c, d) = self._at(x0, z0), self._at(x1, z1)
        super().box(kind, min(a, c), min(b, d), max(a, c), max(b, d), y0, y1)

    def cache(self, x, z, y=None):
        """A chest always looks south: its lid is found by that (FFBlocks.cpp)."""
        (x, z), turn = self._at(x, z), self.turn
        self.turn = 0
        super().cache(x, z, y)
        self.turn = turn

    def spot(self, kind, x, z, y=0.0):
        super().spot(kind, *self._at(x, z), y)


def _moved(t, make, x, z, *more, **also):
    """What builds round the middle, put up beside it."""
    was = t.box
    t.box = lambda kind, x0, z0, x1, z1, y0, y1: was(kind, x0 + x, z0 + z, x1 + x, z1 + z, y0, y1)
    t.moved = (x, z)
    make(t, *more, **also)
    del t.box, t.moved


def _logs(t, x, z, long, rows=3, along_x=True):
    for row in range(rows):
        for k in range(rows + 1 - row):
            a = (k - (rows - row) / 2) * .42
            y = row * .36
            wide, deep = (long, .38) if along_x else (.38, long)
            t.at("timber", x + (0 if along_x else a), z + (a if along_x else 0), wide, deep, y, y + .36)


def _fire(t, x, z):
    for k in range(8):
        a = math.tau * k / 8
        t.at("stone", x + math.sin(a) * .7, z + math.cos(a) * .7, .3, .3, 0, .24)
    t.at("timber", x, z, .9, .18, 0, .2)
    t.at("timber", x, z, .18, .9, 0, .26)
    t.lamp(x, z, .8)


def _rack(t, x, z, wide=2.6):
    """Two posts and a bar with something hung up to dry."""
    for a in (-wide / 2, wide / 2):
        t.at("timber", x + a, z, .12, .12, 0, 1.9)
    t.at("timber", x, z, wide + .3, .1, 1.8, 1.92)
    k = -wide / 2 + .4
    while k < wide / 2 - .3:
        t.at("cover", x + k, z, .34, .06, 1.8 - t.rng.uniform(.5, .95), 1.8)
        k += .52


def _banner(t, x, z, high):
    t.at("timber", x, z, .12, .12, 0, high)
    t.at("cover", x + .38, z, .62, .05, high - 1.3, high - .15)


def farmstead(t):
    places_blocks.house(t, -7, 5, 8, 6, "S")
    # The barn, open to the south, with hay.
    for x0, z0, x1, z1 in ((3, 9.6, 12, 10), (3, 3, 3.4, 9.6), (11.6, 3, 12, 9.6)):
        t.solid("wall", x0, z0, x1, z1, 3.4)
    t.at("timber", 7.5, 3.2, .3, .3, 0, 3.4)
    for k in range(4):
        t.solid("roof", 2.6 + k * 1.1, 2.6, 12.4 - k * 1.1, 10.4, .4, y=3.4 + k * .4)
    for x, z, wide, high in ((5, 8, 2.6, 1.6), (9.6, 8.2, 3.0, 1.1), (5.4, 7.8, 1.5, 2.3)):
        t.at("cover", x, z, wide, 2.2, 0, high)
    # A pen beside it, and beds of the garden.
    for k in range(5):
        t.solid("fence", 3 + k * 2, -11.1, 4.7 + k * 2, -10.95, .15, y=.8)
        t.solid("fence", 12.4, -11 + k * 2, 12.55, -9.3 + k * 2, .15, y=.8)
        t.at("timber", 3 + k * 2, -11, .16, .16, 0, 1.1)
        t.at("timber", 12.5, -11 + k * 2, .16, .16, 0, 1.1)
    for k in range(5):
        t.solid("timber", -12.5, -4.4 - k * 1.7, -5.5, -3.5 - k * 1.7, .16)
        for a in range(9):
            t.at("cover", -12.1 + a * .78, -3.95 - k * 1.7, .3, .3, .16, .16 + t.rng.uniform(.12, .42))
    _moved(t, places_blocks.well, 0, 0, -2.5, 0)
    _moved(t, cart, 8, -5, True, load="sacks")
    _logs(t, -13.2, 5, 3.0, along_x=False)
    cask(t, -2.4, 6.6)
    t.lamp(-7, 1.4, 2.7)
    t.cache(-9.6, 6.6)


def windmill(t):
    t.room(-3, -3, 3, 3, 3.2, {"S": [(0, 1.6, 2.4)]}, .6)
    for y, half in ((3.2, 2.9), (5.0, 2.6), (6.8, 2.3), (8.6, 2.0)):
        t.solid("wall", -half, -half, half, half, 1.8, y=y)
    for k, half in enumerate((2.3, 1.7, .9)):
        t.solid("roof", -half, -half, half, half, .7, y=10.4 + k * .7)
    # Four sails on the south side, standing still as they have for years. One is torn.
    t.at("timber", 0, -2.5, .5, 1.6, 9.0, 9.5)
    for arm, (a, b) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
        for k in range(1, 12):
            x, y = a * k * .42, 9.25 + b * k * .42
            t.at("timber", x, -3.2, .46, .14, y - .22, y + .22)
            if 2 < k and not (arm == 2 and 5 < k < 10):
                t.at("cover", x + a * .5, -3.28, .5, .05, y - .62, y - .1)
    for x, z in ((4.2, -2.0), (4.4, -1.2), (3.9, .2)):
        sack(t, x, z)
    for x, z, y in ((-4.6, -1.0, 0), (-4.5, -1.1, .32)):
        t.at("stone", x, z, 1.3, .9, y, y + .3)
        t.at("stone", x, z, .9, 1.3, y, y + .3)
    crate(t, -4.4, 1.6)
    t.lamp(0, 0, 2.8)
    t.cache(1.6, 1.7)


def stone_circle(t):
    many = 12
    for k in range(many):
        a = math.tau * k / many
        x, z = math.sin(a) * 7.5, math.cos(a) * 7.5
        if k in (4, 9):                                                         # these two have fallen
            t.at("stone", x * 1.15, z * 1.1, 2.9, 1.0, 0, .6)
            continue
        high = 3.0 + t.rng.uniform(-.3, .3)
        t.at("stone", x, z, 1.1, 1.1, 0, high)
        t.at("stone", x, z, .8, .8, high, high + .25)
    for a, b, wide, deep in ((-3.75, 6.95, 0, 0), (3.75, -6.95, 0, 0)):
        for x in (-1.6, 1.6):
            t.at("pillar", a * .0 + x, b * .62, 1.0, .9, 0, 3.4)
        t.at("pillar", 0, b * .62, 4.4, 1.0, 3.4, 4.0)
    t.at("stone", 2.6, 0, 1.0, 2.2, 0, .85)
    t.at("pillar", 2.6, 0, 1.3, 2.6, .85, 1.05)
    places_blocks.rubble(t, -4.5, -1, 6, 1.6)
    t.lamp(2.6, 0, 1.5)
    t.cache(-2.4, 1.2)


def charcoal_camp(t):
    for x, z, size in ((-5, 4, 1.0), (5.2, 4.6, .85), (5.6, -4.6, .7)):
        for k in range(5):
            half = (2.3 - k * .42) * size
            t.at("roof", x, z, half * 2, half * 1.3, k * .45 * size, (k + 1) * .45 * size)
            t.at("roof", x, z, half * 1.3, half * 2, k * .45 * size, (k + 1) * .45 * size)
        t.at("stone", x, z, .4, .4, 2.25 * size, 2.25 * size + .15)
    places_blocks.tent(t, -5, -4.5)
    _logs(t, 0, 7.2, 3.6)
    _logs(t, -9.2, 0, 3.2, along_x=False)
    _fire(t, 0, -4.6)
    sack(t, 2.4, -7.2)
    sack(t, 3.1, -7.0)
    t.cache(-2.2, -7.2)


def hunting_lodge(t):
    places_blocks.house(t, 0, 4.5, 9, 6, "S", 2.8)
    t.solid("floor", -4.5, -1.0, 4.5, 1.5, .18)
    for x in (-4.3, -1.6, 1.6, 4.3):
        t.at("timber", x, -.8, .2, .2, 0, 2.6)
    t.solid("roof", -4.9, -1.3, 4.9, 1.5, .22, y=2.6)
    _rack(t, -7.2, -2.6)
    _rack(t, -7.2, -4.4, 2.0)
    # A butt to shoot at.
    t.at("cover", 7.4, 6.8, 1.6, .5, .5, 2.0)
    for a in (-.6, .6):
        t.at("timber", 7.4 + a, 7.1, .14, .14, 0, 2.2)
    for half, kind in ((.5, "wall"), (.3, "roof"), (.12, "wall")):
        t.at(kind, 7.4, 6.5 - half * .1, half * 2, .06, 1.3 - half, 1.3 + half)
    _logs(t, 6.8, .4, 2.4, 2, along_x=False)
    _fire(t, 1.0, -5.4)
    t.at("timber", -1.2, -6.4, 2.2, .4, 0, .42)
    t.lamp(0, -.5, 2.3)
    t.cache(3.2, 5.6)


def battlefield(t):
    # Two rows of stakes that lean at nobody any more, with gaps where they were broken through.
    for row, z in enumerate((6.5, -7.0)):
        for k in range(-12, 13):
            if (k + 3 * row) % 7 not in (0, 1):
                t.at("timber", k * 1.05, z + t.rng.uniform(-.25, .25), .22, .22, 0, t.rng.uniform(.9, 1.7))
    _moved(t, cart, -7, 1.5, False, load="timber", shafts=0)
    # A stone thrower with a broken arm.
    for x in (4.6, 7.4):
        t.at("timber", x, 1.5, .3, 3.6, .3, .6)
        t.at("timber", x, 1.5, .3, .3, .6, 2.6)
    t.at("timber", 6, 1.5, 3.2, .26, 2.4, 2.66)
    for z in (0, 3):
        t.at("timber", 6, z, 3.0, .24, .32, .56)
    t.at("timber", 6, -1.6, .26, 2.6, 0, .24)
    for x, z in ((3.2, 4.0), (3.7, 4.3), (3.4, 4.5)):
        t.at("stone", x, z, .45, .45, 0, .42)
    for x, z, high in ((-11, 4.5, 3.6), (10.5, -4.5, 3.0), (1.5, 9.5, 3.8), (-3.5, -9.5, 2.4)):
        _banner(t, x, z, high)
    # Shields and what else was left behind.
    for _ in range(14):
        x, z = t.rng.uniform(-11, 11), t.rng.uniform(-5.5, 5)
        if abs(x) > 2.4 and not (3 < x < 9 and -2 < z < 5) and not (-10 < x < -4 and -.5 < z < 3.5):
            t.at(t.rng.choice(("cover", "roof", "timber")), x, z, t.rng.uniform(.4, .8), t.rng.uniform(.4, .7), 0, .1)
    for k in range(5):                                                          # graves
        t.at("stone", -8 + k * 1.7, -11.5, .5, .16, 0, .8)
        t.at("cover", -8 + k * 1.7, -10.6, .8, 1.5, 0, .14)
    t.cache(.2, 3.4)


def fishing_hut(t):
    t.solid("floor", -3.2, .5, 3.2, 6, .3)
    for x0, z0, x1, z1 in ((-2.8, 5.4, 2.8, 5.6), (-2.8, 1.4, -2.6, 5.4), (2.6, 1.4, 2.8, 5.4),
                           (-2.8, 1.4, -.8, 1.6), (.8, 1.4, 2.8, 1.6)):
        t.solid("timber", x0, z0, x1, z1, 2.3, y=.3)
    t.solid("roof", -3.3, .9, 3.3, 6.1, .25, y=2.6)
    t.solid("roof", -2.2, 1.9, 2.2, 5.1, .35, y=2.85)
    for z in (-1.8, -3.6):
        _rack(t, 5, z, 3.0)
    # A boat, keel up.
    for k, (half, long) in enumerate(((.75, 3.4), (.6, 3.1), (.35, 2.6))):
        t.at("timber", -5.4, -1.6, half * 2, long, k * .26, (k + 1) * .26)
    t.at("roof", -5.4, -1.6, .12, 3.0, .78, .86)
    cask(t, 4.2, 2.2)
    cask(t, 4.3, 3.1, high=.7)
    crate(t, -4.0, 2.6)
    t.lamp(0, 2.6, 2.2)
    t.cache(1.6, 4.4, .3)


def roadside_camp(t):
    places_blocks.tent(t, -3.6, 3.4)
    _moved(t, cart, 4.4, 2.6, True, load="casks")
    _fire(t, 0, -3.4)
    t.at("timber", 0, -5.4, 2.4, .42, 0, .44)
    t.at("timber", -2.4, -3.2, .42, 1.9, 0, .44)
    for x, z in ((2.6, -3.0), (3.2, -2.5)):
        sack(t, x, z)
    crate(t, -5.8, -1.2)
    t.cache(-5.6, .6)


MAKERS = {"farmstead": farmstead, "windmill": windmill, "stone_circle": stone_circle, "charcoal_camp": charcoal_camp,
          "hunting_lodge": hunting_lodge, "battlefield": battlefield, "fishing_hut": fishing_hut,
          "roadside_camp": roadside_camp}


def stream(plan, name, *more):
    """A stream of random numbers of its own for the thing called `name` (and `more` numbers that never move): what
    happens to one thing never moves another."""
    return np.random.default_rng([plan["seed"], zlib.crc32(name.encode()), *more])


def choose(plan, h, water, index, roads, rivers, taken, yard):
    """Where they lie: [{kind, x, z}]. `taken`: (x, z, metres to keep off). The rarest wishes go first."""
    others = np.array(taken, float)
    found = []
    wishes = [(kind, nth) for kind in sorted(MANY, key=lambda k: ROAD[k][1] - ROAD[k][0] + (k == "fishing_hut") * -5000)
              for nth in range(MANY[kind])]
    for kind, nth in wishes:
        near, far = ROAD[kind]
        rng = stream(plan, kind, nth)
        for _ in range(60000):
            x, z = (int(v) for v in rng.integers(-3700, 3700, 2))
            if kind == "roadside_camp":                                         # beside a point of a road
                a, b = roads.data[rng.integers(len(roads.data))]
                turn, away = rng.uniform(0, math.tau), rng.uniform(near, far)
                x, z = round(a + math.sin(turn) * away), round(b + math.cos(turn) * away)
            if kind == "fishing_hut":
                a, b = rivers.data[rng.integers(len(rivers.data))]
                turn, away = rng.uniform(0, math.tau), rng.uniform(33, 42)
                x, z = round(a + math.sin(turn) * away), round(b + math.cos(turn) * away)
            if not 1000 < math.hypot(x, z) < 3800 or not near <= roads.query((x, z))[0] <= far:
                continue
            river = rivers.query((x, z))[0]
            if not (32 <= river <= 44 if kind == "fishing_hut" else river >= 45 + REACH[kind]):
                continue
            if (pack.hypot(others[:, 0] - x, others[:, 1] - z) < others[:, 2] + REACH[kind]).any():
                continue
            if math.hypot(x - yard["x"], z - yard["z"]) < 200:
                continue
            if any(math.hypot(x - f["x"], z - f["z"]) < (OWN if f["kind"] == kind else APART) for f in found):
                continue
            row, col = index((x, z))
            k = REACH[kind] // 2 + 2
            around = np.s_[row - k:row + k + 1, col - k:col + k + 1]
            if np.ptp(h[around]) > 6 or h[around].min() < water[around].max() + .6:
                continue
            if kind == "windmill":                                              # on a rise, where the wind is
                wide = np.s_[row - 60:row + 61:6, col - 60:col + 61:6]
                if h[row, col] < h[wide].mean() + 2:
                    continue
            found.append({"kind": kind, "x": x, "z": z, "turn": int(rng.integers(4))})
            break
        else:
            raise SystemExit(f"only {nth} of {MANY[kind]} places for a {kind}")
    return found


def build(found, height, models=None):
    blocks, spots, seen = [], [], {}
    for i, p in enumerate(found):
        t = Turned(f"{p['kind']}_{i}", p["x"], p["z"], height, 5000 + i, 1 + (math.hypot(p["x"], p["z"]) > 2600), p["turn"])
        kind = p["kind"]
        seen[kind] = seen.get(kind, -1) + 1
        places_blocks.put_up(t, kind, seen[kind], MAKERS[kind], f"place_{kind}")
        if models is not None:
            models += yard_blocks.shift(t.models, len(blocks))
        blocks += t.blocks
        spots += t.spots
    return blocks, spots


def _milestone(t):
    t.at("stone", 0, 0, .5, .3, 0, .9)
    t.at("stone", 0, 0, .36, .3, .9, 1.1)


def _signpost(t):
    t.at("timber", 0, 0, .16, .16, 0, 2.7)
    for y, a, b in ((2.2, 0, 1.2), (1.85, -1.1, 0), (2.5, -.9, .1)):
        t.box("cover", a, -.05, b, .05, y - .13, y + .13)


def _cross(t):
    t.at("stone", 0, 0, 1.3, 1.3, 0, .3)
    t.at("stone", 0, 0, .9, .9, .3, .6)
    t.at("pillar", 0, 0, .3, .3, .6, 2.9)
    t.at("pillar", 0, 0, 1.2, .28, 2.0, 2.3)


def _broken_cart(t):
    cart(t, False, load="none", shafts=0)


def _load(t):
    for x, z in ((0, 0), (.8, .1), (.35, .7)):
        sack(t, x, z)
    cask(t, -.9, .3)


def _timber(t):
    _logs(t, 0, 0, 3.4)


def _bench(t):
    t.at("stone", -.7, 0, .3, .45, 0, .4)
    t.at("stone", .7, 0, .3, .45, 0, .4)
    t.at("timber", 0, 0, 2.0, .5, .4, .5)
    t.at("timber", 1.8, .2, .2, .2, 0, 2.4)
    t.lamp(1.8, .2, 2.2)


BESIDE = (_milestone, _signpost, _cross, _broken_cart, _load, _timber, _bench)


def beside_the_roads(plan, lines, height, fits, every=230, models=None):
    """Something small every so often, 5.5 m from the middle of a road. `fits(x, z)` says whether there is room."""
    blocks, spots, stood = [], [], []
    for line in lines:
        rng = stream(plan, "wayside", *(int(v) & 0xFFFFFFFF for v in (*line[0], *line[-1])))
        step, k = every // 2, int(rng.integers(30, 90))
        while k + 1 < len(line):
            (x, z), (a, b) = line[k], line[k] - line[k - 1]
            k += int(step * rng.uniform(.6, 1.4))
            long, side = math.hypot(a, b) or 1, rng.choice((-1, 1))
            x, z = x + side * b / long * 5.5, z - side * a / long * 5.5
            make = BESIDE[rng.integers(len(BESIDE))]
            if not fits(x, z) or any(math.hypot(x - u, z - v) < 90 for u, v in stood):
                continue
            stood.append((x, z))
            # A cart or a pile lies along the road, or it would stand on it.
            t = Turned(f"wayside_{len(stood)}", x, z, height, 6000 + len(stood), 1, int(abs(b) > abs(a)))
            with t.model(f"wayside{make.__name__}"):
                make(t)
            if models is not None:
                models += yard_blocks.shift(t.models, len(blocks))
            blocks += t.blocks
            spots += t.spots
    return blocks, spots, stood


# What lies about to be taken, by the kind of ground (their goods: content/source/caches.json).
FINDS = {"grass": ("herbs", "poppies", "berries", "nest"), "flowers": ("herbs", "poppies", "berries"),
         "forest": ("branches", "branches", "mushrooms", "mushrooms", "nuts", "berries", "nest"),
         "heath": ("herbs", "branches", "stones", "berries"), "sand": ("clay_lumps", "nest"), "marsh": ("clay_lumps", "branches", "mushrooms"),
         "rock": ("copper_bits", "stones"), "pale_rock": ("stones",), "red_rock": ("iron_bits",)}


def scatter(plan, height, water, ground, names, slope, free, index, roads, blocks, many=24_000):
    """Small finds all over the land, more of them near the roads: spots of the kind "forage"."""
    boxes = np.array([b for _, b in blocks]) / 1000
    built = cKDTree((boxes[:, [0, 2]] + boxes[:, [3, 5]]) / 2)
    out, at = [], set()
    for number in range(many):
        rng = stream(plan, "forage", number)
        for _ in range(400):
            if rng.random() < .35:
                a, b = roads.data[rng.integers(len(roads.data))]
                x, z = a + rng.uniform(-60, 60), b + rng.uniform(-60, 60)
            else:
                x, z = rng.uniform(-3800, 3800, 2)
            row, col = index((x, z))
            square = (int(x // 14), int(z // 14))
            kinds = FINDS.get(names[ground[row, col]])
            lost = roads.query((x, z))[0] < 12
            if not free[row, col] or slope[row, col] > .5 or not kinds or square in at or built.query((x, z))[0] < 3:
                continue
            if water(x, z) > height(x, z) - .05:
                continue
            at.add(square)
            kind = "lost_bundle" if lost else kinds[rng.integers(len(kinds))]
            out.append(("forage", f"{kind}_{number}", 1, [round(v * 1000) for v in (x, height(x, z), z)]))
            break
        else:
            raise SystemExit(f"no room for find {number}")
    return out


# Around the middle of each home: so many Millcap patches between so many metres. The first ring is a minute's walk.
MILLCAPS_HOME = ((4, 38, 72), (4, 78, 108), (4, 114, 146))
# And on the rest of the land, on the kinds of ground where a bough may lie.
MILLCAPS, MILLCAPS_ON = 2_600, ("forest", "heath", "marsh", "sand")


def millcaps(plan, height, water, ground, names, slope, free, index, blocks, others):
    """The Millcap patches, after all `others` and with their own numbers, so that no other find moves for them."""
    boxes = np.array([b for _, b in blocks]) / 1000
    built = cKDTree((boxes[:, [0, 2]] + boxes[:, [3, 5]]) / 2)
    taken = cKDTree(np.array([at[::2] for *_, at in others]) / 1000)
    out, homes = [], 0

    def fits(x, z, apart):
        row, col = index((x, z))
        return (free[row, col] and slope[row, col] < .30 and built.query((x, z))[0] > 3 and taken.query((x, z))[0] > 3
                and not water(x, z) > height(x, z) - .15 and all(math.hypot(x - a, z - b) > apart for _, a, b in out[-40:]))

    for home in (s for s in plan["sites"] if s["kind"] == "home"):
        for many, near, far in MILLCAPS_HOME:
            first = stream(plan, home["id"], near).uniform(0, math.tau)
            for k in range(many):                                               # one to each side
                rng = stream(plan, home["id"], near, k)
                for _ in range(400):
                    a, d = first + (k + rng.uniform(-.35, .35)) * math.tau / many, rng.uniform(near, far)
                    x, z = home["x"] + math.sin(a) * d, home["z"] + math.cos(a) * d
                    if fits(x, z, 12):
                        out.append((homes, x, z))
                        break
                else:
                    raise SystemExit(f"no room for a Millcap patch between {near} and {far} m from {home['id']}")
                homes += 1
    for number in range(MILLCAPS):
        rng = stream(plan, "millcap", number)
        for _ in range(400):
            x, z = rng.uniform(-3800, 3800, 2)
            row, col = index((x, z))
            if names[ground[row, col]] in MILLCAPS_ON and fits(x, z, 30):
                out.append((homes + number, x, z))
                break
    return [("forage", f"millcaps_{i}", 1, [round(v * 1000) for v in (x, height(x, z), z)]) for i, x, z in out]
