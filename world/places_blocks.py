"""What stands at the places of the big map: ruins, caves, shrines, wrecks, watchtowers, old
workshops, raid camps, visitor gates, villages and the town with the great clock. Plain boxes of the
kinds of abbey_blocks.py, with a chest to take from at most of them (a spot of the kind "cache";
the rules are in crates/world/src/caches.rs). Called by build_map.py.

Inside one thing x goes east, z north and y up from the ground at its middle. The middle two metres
of every place stay clear. Every clock stopped at seven minutes to twelve.
"""
import math
import random

import abbey_blocks
import yard_blocks
import caves
from yard_blocks import cart, cask, crate, sack

# A wall reaches this far into the ground, so that no light shows under it on uneven land.
ROOT = .5
STOPPED = (11, 53)


class Thing(yard_blocks.Thing):
    def __init__(self, name, x, z, height, seed, tier):
        super().__init__(x, z, height(x, z), seed)
        self.name, self.tier, self.ground = name, tier, height

    def box(self, kind, x0, z0, x1, z1, y0, y1):
        if y0 <= 0:                                   # it starts on the ground: no light shows under it
            low = min(self.ground(self.x + a, self.z + b) for a in (x0, x1) for b in (z0, z1))
            y0 = min(y0, low - self.floor - ROOT)
        super().box(kind, x0, z0, x1, z1, y0, y1)

    def solid(self, kind, x0, z0, x1, z1, high, y=0.0):
        """A box from corner to corner; what starts on the ground is rooted in it."""
        self.box(kind, x0, z0, x1, z1, y - ROOT if y == 0 else y, y + high)

    def cache(self, x, z, y=None):
        """A chest of wood and iron, and the spot from which its goods are taken. On the ground without `y`."""
        if y is None:
            y = self.ground(self.x + x, self.z + z) - self.floor
        first = len(self.blocks)
        self.at("floor", x, z, .9, .55, y, y + .42)
        self.at("roof", x, z, .96, .6, y + .42, y + .58)
        for a in (-.3, .3):
            self.at("timber", x + a, z, .08, .62, y, y + .6)
        self.at("pillar", x, z - .32, .14, .06, y + .3, y + .46)
        self.claimed.update(range(first, len(self.blocks)))
        self.spot("cache", x, z, y)

    def lamp(self, x, z, y):
        self.spot("lamp", x, z, y)


def clock(t, x, z, y, r, face):
    """A clock on a wall whose face looks to `face` (N, E, S or W), `y` the middle of it."""
    out = {"N": (0, 1), "S": (0, -1), "E": (1, 0), "W": (-1, 0)}[face]
    across = (-out[1], out[0])                        # to the right of who looks at the clock

    def on(kind, a, up, wide, high, deep, lift):
        cx, cz = x + across[0] * a + out[0] * lift, z + across[1] * a + out[1] * lift
        sx = abs(across[0]) * wide + abs(out[0]) * deep
        sz = abs(across[1]) * wide + abs(out[1]) * deep
        t.box(kind, cx - sx / 2, cz - sz / 2, cx + sx / 2, cz + sz / 2, y + up - high / 2, y + up + high / 2)

    on("pillar", 0, 0, r * 2, r * 1.4, .1, .05)
    on("pillar", 0, 0, r * 1.4, r * 2, .1, .06)
    for k in range(12):
        a = math.tau * k / 12
        on("roof", math.sin(a) * r * .84, math.cos(a) * r * .84, r * .1, r * .1, .06, .13)
    hour, minute = STOPPED
    for turn, long, wide in (((hour % 12 + minute / 60) / 12, .5, .13), (minute / 60, .78, .08)):
        a = math.tau * turn
        for k in range(1, 9):
            d = r * long * k / 8
            on("roof", math.sin(a) * d, math.cos(a) * d, r * wide, r * wide, .06, .15)
    on("cover", 0, 0, r * .18, r * .18, .08, .18)


def rubble(t, x, z, many, spread):
    for _ in range(many):
        a, b = x + t.rng.uniform(-spread, spread), z + t.rng.uniform(-spread, spread)
        side = t.rng.uniform(.25, .7)
        t.at(t.rng.choice(("stone", "wall")), a, b, side, side * t.rng.uniform(.6, 1.3), 0, side * .6)


def broken_wall(t, x0, z0, x1, z1, high, thick=.6):
    """Along x or z, in pieces of uneven height."""
    along = abs(x1 - x0) > abs(z1 - z0)
    long = abs(x1 - x0) if along else abs(z1 - z0)
    many = max(1, round(long / 1.1))
    for k in range(many):
        a, b = k / many, (k + 1) / many
        up = max(.4, high * t.rng.uniform(.25, 1.0))
        if along:
            t.solid("wall", x0 + (x1 - x0) * a, z0 - thick / 2, x0 + (x1 - x0) * b, z0 + thick / 2, up)
        else:
            t.solid("wall", x0 - thick / 2, z0 + (z1 - z0) * a, x0 + thick / 2, z0 + (z1 - z0) * b, up)


def ruin(t):
    broken_wall(t, -6, 5, 6, 5, 3.6)
    broken_wall(t, -6, -5, -1.4, -5, 2.4)
    broken_wall(t, 1.4, -5, 6, -5, 3.0)
    broken_wall(t, -6, -4.7, -6, 4.7, 3.2)
    broken_wall(t, 6, -4.7, 6, 4.7, 1.8)
    for x, z, high in ((-3, 2.4, 3.2), (3, 2.4, 1.4), (-3, -2.4, .6), (3, -2.4, 2.6)):
        t.at("pillar", x, z, .7, .7, 0, high)
    t.solid("pillar", -.6, 2.6, 2.6, 3.2, .5)                                 # a fallen one
    rubble(t, 4.2, 3.4, 9, 1.2)
    rubble(t, -4.5, -3.6, 7, 1.0)
    t.cache(-4.6, 3.8)


def shrine(t):
    t.solid("stairs", -3.6, -3.6, 3.6, 3.6, .25)
    t.solid("stairs", -3.0, -3.0, 3.0, 3.0, .5)
    for x in (-2.5, 2.5):
        for z in (-2.5, 2.5):
            t.at("pillar", x, z, .5, .5, .5, 3.6)
    t.solid("roof", -3.4, -3.4, 3.4, 3.4, .35, y=3.6)
    t.solid("roof", -2.2, -2.2, 2.2, 2.2, .35, y=3.95)
    t.solid("roof", -1.0, -1.0, 1.0, 1.0, .4, y=4.3)
    t.solid("wall", -1.6, 2.2, 1.6, 2.6, 2.4, y=.5)
    clock(t, 0, 2.2, 2.05, .7, "S")
    t.cache(1.9, 1.5, .5)
    t.lamp(0, 0, 3.3)


def wreck(t):
    cart(t, False, load="timber", shafts=0)
    # The cart stands at the middle, so it is moved aside: the middle stays clear.
    t.blocks = [(k, [a[0] - 3200, a[1], a[2] + 2400, a[3] - 3200, a[4], a[5] + 2400]) for k, a in t.blocks]
    for x0, z0, x1, z1, high in ((1.6, 2.0, 5.4, 2.35, .3), (2.2, 3.0, 4.6, 3.3, .22), (-5.0, -3.0, -4.6, .6, .28)):
        t.solid("timber", x0, z0, x1, z1, high)
    for x, z in ((3.4, -2.6), (4.3, -1.8), (-3.6, -3.4)):
        crate(t, x, z)
    cask(t, 2.4, -3.6)
    cask(t, -2.0, 4.6, high=.7)
    for x, z in ((-4.4, 4.0), (4.8, .2), (.6, 4.8)):
        sack(t, x, z)
    t.cache(3.6, -3.6)


def watchtower(t):
    """Two flights lead to the deck, 6 m up, where the chest stands."""
    for x in (-2.6, 2.6):
        for z in (-2.6, 2.6):
            t.at("timber", x, z, .4, .4, 0, 8.6)
    # The first flight climbs north along the east side, the second south beside it.
    for k in range(10):
        t.solid("stairs", 3.0, -2.6 + k * .5, 4.6, -2.1 + k * .5, .3 * (k + 1))
    t.solid("floor", 3.0, 2.4, 6.4, 4.0, .3, y=2.7)
    t.at("timber", 6.2, 3.8, .3, .3, 0, 2.7)
    for k in range(10):
        t.box("stairs", 4.8, 1.9 - k * .5, 6.4, 2.4 - k * .5, 3.0, 3.3 + .3 * k)
    t.at("timber", 6.2, -2.4, .3, .3, 0, 5.7)
    t.solid("floor", 3.0, -4.2, 6.4, -2.6, .3, y=5.7)
    t.solid("floor", 3.0, -2.6, 4.8, -1.6, .3, y=5.7)
    t.solid("floor", -3.0, -3.0, 3.0, 3.0, .3, y=5.7)
    for x0, z0, x1, z1 in ((-3, 2.8, 3, 3), (-3, -3, -2.8, 2.8), (2.8, -1.6, 3, 2.8), (-2.8, -3, 1.6, -2.8)):
        t.solid("fence", x0, z0, x1, z1, 1.0, y=6.0)
    t.solid("roof", -3.3, -3.3, 3.3, 3.3, .3, y=8.6)
    t.solid("roof", -1.8, -1.8, 1.8, 1.8, .5, y=8.9)
    t.cache(-1.9, 1.9, 6.0)
    t.lamp(0, 0, 8.2)


def old_workshop(t):
    for x0, z0, x1, z1 in ((-5.5, 4.0, 5.5, 4.5), (-5.5, -2.0, -5.0, 4.0), (5.0, -2.0, 5.5, 4.0)):
        t.solid("wall", x0, z0, x1, z1, 3.2)
    for x in (-5.25, 0, 5.25):
        t.at("timber", x, -3.4, .35, .35, 0, 3.2)
    t.solid("roof", -5.9, -3.8, 5.9, 1.2, .3, y=3.2)
    t.solid("roof", -5.9, 1.2, -1.5, 4.9, .3, y=3.2)                          # the rest has fallen in
    t.solid("timber", .5, 1.6, 3.6, 1.9, .25)
    t.solid("floor", -4.6, 3.0, -1.6, 4.0, .9)                                # the bench
    t.at("pillar", 2.6, -.4, .5, .4, 0, .55)                                   # the anvil
    t.at("roof", 2.6, -.4, 1.0, .35, .55, .8)
    t.solid("stone", 3.4, 2.6, 5.0, 4.0, 1.0)                                  # the hearth and its chimney
    t.solid("stone", 3.9, 3.2, 4.8, 4.0, 3.9, y=1.0)
    clock(t, -1.0, 3.95, 2.4, .6, "S")
    rubble(t, 1.6, 2.6, 6, 1.0)
    cask(t, -4.3, -1.0)
    t.cache(-4.2, 1.6)


def tent(t, x, z):
    """Cloth in steps to a ridge that runs north, open at both ends."""
    for k in range(5):
        half = 1.7 - k * .34
        for side in (-1, 1):
            a, b = sorted((x + side * half, x + side * (half - .34)))
            t.box("cover", a, z - 1.6, b, z + 1.6, k * .38 - (.3 if k == 0 else 0), k * .38 + .42)
    t.at("timber", x, z, .12, 3.5, 1.9, 2.02)
    for end in (-1.7, 1.7):
        t.at("timber", x, z + end, .12, .12, 0, 2.02)


def raid_camp(t):
    tent(t, -4.6, 2.6)
    tent(t, 4.4, 3.0)
    for k in range(8):
        a = math.tau * k / 8
        t.at("stone", math.sin(a) * .7, -3.4 + math.cos(a) * .7, .3, .3, 0, .24)
    for x0, z0, x1, z1 in ((-.5, -3.5, .5, -3.3), (-.1, -3.9, .1, -2.9)):
        t.solid("timber", x0, z0, x1, z1, .2)
    t.lamp(0, -3.4, .8)
    for k in range(-7, 8):                                                      # sharpened stakes to the north
        x = k * .5
        t.at("timber", x, 6.6 - abs(k) * .08, .26, .26, 0, 1.5 + t.rng.uniform(0, .3))
    for x, z in ((-3.6, -1.4), (-4.4, -.8)):
        crate(t, x, z)
    cask(t, 3.6, -1.2)
    t.cache(4.2, -2.6)


def visitor_gate(t):
    for side in (-1, 1):
        t.solid("wall", side * 4 - 1.1, -1.1, side * 4 + 1.1, 1.1, 5.0)
        for a in (-.8, .8):
            for b in (-.8, .8):
                t.at("stone", side * 4 + a, b, .5, .5, 5.0, 5.6)
        t.solid("wall", min(side * 5.1, side * 7.5), -.4, max(side * 5.1, side * 7.5), .4, 2.2)
    t.solid("timber", -2.9, -.5, 2.9, .5, .8, y=3.8)
    for face, z in (("S", -.5), ("N", .5)):
        clock(t, 0, z, 4.2, .55, face)
    for x in (-3, 3):
        t.lamp(x, -1.4, 3.0)


def house(t, x, z, wide, deep, door, high=3.0):
    """Four walls with a door to `door`, windows, a roof in two steps."""
    with t.model(f"place_house_{wide}x{deep}{door.lower()}_{round(high * 10)}", x, z):
        _house(t, x, z, wide, deep, door, high)


def _house(t, x, z, wide, deep, door, high):
    x0, z0, x1, z1 = x - wide / 2, z - deep / 2, x + wide / 2, z + deep / 2
    middle = {"N": x, "S": x, "E": z, "W": z}
    gaps = {side: [(middle[side], 1.6, 2.3) if side == door else (middle[side], 1.0, 2.0, .9)] for side in "NESW"}
    t.room(x0, z0, x1, z1, high, gaps, .35)
    for side, gap in (("N", z1 - .35), ("S", z0), ("E", x1 - .35), ("W", x0)):
        along = side in "NS"
        t.box("wall", *((x0, gap, x1, gap + .35) if along else (gap, z0, gap + .35, z1)), -ROOT, 0)
    t.box("roof", x0 - .4, z0 - .4, x1 + .4, z1 + .4, high, high + .35)
    t.box("roof", x0 + .6, z0 + .6, x1 - .6, z1 - .6, high + .35, high + .85)


def stall(t, x, z):
    with t.model("place_stall", x, z):
        _stall(t, x, z)


def _stall(t, x, z):
    for a in (-1.1, 1.1):
        for b in (-.7, .7):
            t.at("timber", x + a, z + b, .14, .14, 0, 2.3)
    t.solid("floor", x - 1.2, z - .5, x + 1.2, z + .1, .95)
    t.box("cover", x - 1.4, z - 1.0, x + 1.4, z + 1.0, 2.3, 2.45)
    sack(t, x - .6, z + .5)
    cask(t, x + .7, z + .5, high=.75, wide=.5)


def clock_tower(t, x, z, high, half):
    """Solid but for the door at its foot, with a clock on every side."""
    with t.model(f"place_clock_tower_{round(high)}", x, z):
        _clock_tower(t, x, z, high, half)


def _clock_tower(t, x, z, high, half):
    t.room(x - half, z - half, x + half, z + half, 3.2, {"S": [(x, 1.6, 2.4)]}, .5)
    t.solid("wall", x - half, z - half, x + half, z + half, high - 3.2, y=3.2)
    for face, dx, dz in (("N", 0, 1), ("S", 0, -1), ("E", 1, 0), ("W", -1, 0)):
        clock(t, x + dx * half, z + dz * half, high - half - .2, half * .72, face)
    step = half + .35
    t.solid("stone", x - step, z - step, x + step, z + step, .4, y=high)
    for k in range(4):
        s = half * (1 - k * .24)
        t.solid("roof", x - s, z - s, x + s, z + s, .8, y=high + .4 + k * .8)
    t.lamp(x, z, 2.7)


def well(t, x, z):
    with t.model("place_well", x, z):
        _well(t, x, z)


def _well(t, x, z):
    t.spot("spring", x + t.moved[0], z + t.moved[1] - .9)                          # drunk over the rim: no hand reaches in
    for a, b, wide, deep in ((0, .8, 1.9, .3), (0, -.8, 1.9, .3), (.8, 0, .3, 1.3), (-.8, 0, .3, 1.3)):
        t.at("stone", x + a, z + b, wide, deep, 0, .9)
    for a in (-.85, .85):
        t.at("timber", x + a, z, .16, .16, .9, 2.4)
    t.at("roof", x, z, 2.3, 1.5, 2.4, 2.6)


def village(t):
    clock_tower(t, 0, 9, 11, 2.0)
    for x, z, wide, deep, door in ((-12, 9, 7, 6, "E"), (12, 10, 6, 6, "W"), (-14, -4, 6, 7, "E"),
                                   (13, -5, 7, 7, "W"), (-6, -15, 7, 6, "N"), (7, -15, 6, 6, "N")):
        house(t, x, z, wide, deep, door)
    with t.model("place_village_cart", 9, 2.5):
        before = len(t.blocks)
        cart(t, True, load="sacks")
        t.blocks[before:] = [(k, [a[0] + 9000, a[1], a[2] + 2500, a[3] + 9000, a[4], a[5] + 2500]) for k, a in t.blocks[before:]]
    well(t, -4, -2)
    stall(t, 5, -4)
    for x in (-19, 19):
        for k in range(-4, 4):
            if k != -1:
                with t.model("place_fence", x, k * 4):
                    t.solid("fence", x - .08, k * 4, x + .08, k * 4 + 3.4, .15, y=.8)
                    t.at("timber", x, k * 4, .18, .18, 0, 1.1)
    t.lamp(-5, 3, 2.8)
    t.lamp(6, 3, 2.8)
    t.cache(-13.5, -4.0)
    t.cache(.9, 9.8)


def town(t):
    """The market town on its island, under the great clock."""
    clock_tower(t, 0, 16, 24, 3.6)
    for x, z, wide, deep, door in (
            (-24, 18, 9, 8, "E"), (24, 18, 9, 8, "W"), (-27, 2, 8, 9, "E"), (27, 2, 8, 9, "W"),
            (-26, -14, 9, 8, "E"), (26, -14, 9, 8, "W"), (-13, -27, 9, 8, "N"), (13, -27, 9, 8, "N"),
            (-12, 31, 10, 7, "S"), (12, 31, 10, 7, "S")):
        house(t, x, z, wide, deep, door, 3.6)
    for x, z in ((-12, -6), (-6, -10), (6, -10), (12, -6), (-13, 6), (13, 6)):
        stall(t, x, z)
    well(t, 0, -12.5)                                      # clear of the great clock's old foundations
    for x, z in ((-8, 8), (8, 8), (-18, -4), (18, -4), (0, -18)):
        with t.model("place_lamp_post", x, z):
            t.at("timber", x, z, .2, .2, 0, 3.0)
            t.at("pillar", x, z, .42, .42, 3.0, 3.35)
        t.lamp(x, z, 2.9)
    t.cache(1.9, 17.8)
    t.cache(-26.5, -14)
    t.cache(12, 31)


MAKERS = {"town": town, "village": village, "ruin": ruin, "cave": caves.cave, "shrine": shrine, "wreck": wreck,
          "watchtower": watchtower, "old_workshop": old_workshop, "raid_camp": raid_camp,
          "visitor_gate": visitor_gate}
# How many different ones there are of what has stones or stakes drawn by lot. The caves are rock and stay boxes.
VARIANTS = {"ruin": 3}


def put_up(t, kind, number, make, name):
    """Builds the `number`th thing of its kind, as one of its few variants, so that few models draw them all."""
    if kind == "cave":
        make(t)
        return
    many = VARIANTS.get(kind, 1)
    t.rng = random.Random(f"{kind} {number % many}")
    with t.model(f"{name}_{number % many}" if many > 1 else name):
        make(t)


# How far from its middle each reaches, in metres: trees keep off, and the land is level there.
REACH = {"town": 40, "village": 22, "cave": caves.REACH}


def build(places, height, models=None):
    """`places`: (kind, x, z in metres, tier). `height(x, z)` of the ground. Returns blocks and spots, and
    adds what draws the blocks to `models` (yard_blocks.build)."""
    blocks, spots, seen = [], [], {}
    for i, (kind, x, z, tier) in enumerate(places):
        t = Thing(f"{kind}_{i}", x, z, height, 1000 + i, tier)
        seen[kind] = seen.get(kind, -1) + 1
        put_up(t, kind, seen[kind], MAKERS[kind], f"place_{kind}")
        if models is not None:
            models += yard_blocks.shift(t.models, len(blocks))
        blocks += t.blocks
        spots += t.spots
    return blocks, spots


assert set(abbey_blocks.KINDS) >= {"wall", "stone", "floor", "roof", "timber", "cover", "pillar", "fence", "stairs"}
