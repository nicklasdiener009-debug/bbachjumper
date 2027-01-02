"""What stands about the team's start and stops a body: a woodshed, carts, a smith's corner, a well,
casks and crates, a fire place and rail fences, all as small upright boxes of the kinds that
abbey_blocks.py knows. Called by build_map.py.

Everything stands round the edge of the yard's level ground, which stays free for building.
Places are metres east and SOUTH of the yard's middle, as in shaped.json; inside one thing x goes
east, z north and y up from the ground under it.
"""
import contextlib
import json
import random

import numpy as np

import abbey_blocks
import pack

# The abbey's kinds, for the caves a rock, and what carries buildings (marks.py).
KINDS = [*abbey_blocks.KINDS, "crag", "ledge"]
# A thing on the ground reaches this far into it, or a hollow shows light under it.
ROOT = .3


class Thing(abbey_blocks.Place):
    kinds = KINDS
    # A thing turned by quarters (small_places.py), and where one built beside the middle stands.
    turn, moved = 0, (0.0, 0.0)

    def __init__(self, x, z, floor, seed):
        self.x, self.z, self.floor = x, z, floor
        self.blocks, self.spots = [], []
        self.rng = random.Random(seed)
        self.models, self.claimed = [], set()

    def _at(self, x, z):
        return x, z

    @contextlib.contextmanager
    def model(self, name, x=0.0, z=0.0):
        """The boxes made inside are drawn as the model `name`, whose origin stands at x, z of the thing on
        its floor and which is turned as the thing is. The boxes still stop bodies. What a model inside has
        taken, and chests, whose lids swing, are left to them."""
        first = len(self.blocks)
        yield
        mine = [k for k in range(first, len(self.blocks)) if k not in self.claimed]
        if mine:
            self.claimed.update(mine)
            a, b = self._at(x + self.moved[0], z + self.moved[1])
            self.models.append((name, self.x + a, self.floor, self.z + b, -90 * self.turn, mine))

    def at(self, kind, x, z, wide, deep, y0, y1):
        """A box by its middle; what starts on the ground is rooted in it."""
        self.box(kind, x - wide / 2, z - deep / 2, x + wide / 2, z + deep / 2, y0 - ROOT if y0 == 0 else y0, y1)

    def along(self, turned, kind, a0, b0, a1, b1, y0, y1):
        """A box given along and across a thing that faces east (`turned` False) or north."""
        if turned:
            a0, b0, a1, b1 = b0, a0, b1, a1
        self.box(kind, a0, b0, a1, b1, y0, y1)


def cask(t, x, z, high=.95, wide=.62, y=0.0):
    """Eight-sided by two crossed boxes, wider in the middle, with two hoops."""
    for kind, w, low, top in (("timber", wide, 0, high), ("cover", wide + .08, high * .3, high * .7),
                              ("roof", wide + .06, high * .14, high * .2), ("roof", wide + .06, high * .78, high * .84)):
        t.at(kind, x, z, w, w * .62, y + low, y + top)
        t.at(kind, x, z, w * .62, w, y + low, y + top)
    t.at("floor", x, z, wide * .5, wide * .5, y + high, y + high + .03)


def crate(t, x, z, side=.75, y=0.0):
    t.at("cover", x, z, side - .08, side - .08, y, y + side - .06)
    for a in (-1, 1):
        for b in (-1, 1):
            t.at("timber", x + a * (side / 2 - .05), z + b * (side / 2 - .05), .1, .1, y, y + side)
    t.at("floor", x, z, side, side, y + side - .08, y + side - .02)
    t.at("timber", x, z, side + .02, .1, y + side * .45, y + side * .57)
    t.at("timber", x, z, .1, side + .02, y + side * .45, y + side * .57)


def sack(t, x, z, y=0.0):
    w, d = t.rng.uniform(.5, .62), t.rng.uniform(.34, .42)
    t.at("pillar", x, z, w, d, y, y + .24)
    t.at("wall", x, z, w * .8, d * .85, y + .24, y + .36)
    t.at("fence", x + w * .4, z, .1, .14, y + .2, y + .3)


def wheel(t, turned, a, b, r=.62):
    """An upright wheel whose face looks across the cart: a stepped rim, spokes and a hub."""
    def bar(kind, a0, y0, a1, y1, thick=.1):
        t.along(turned, kind, a + a0, b - thick / 2, a + a1, b + thick / 2, r + y0, r + y1)

    rim, half, step = .11, r * .42, r * .72
    for s in (1, -1):
        bar("roof", -half, s * r - (rim if s > 0 else 0), half, s * r + (0 if s > 0 else rim))
        bar("roof", s * r - (rim if s > 0 else 0), -half, s * r + (0 if s > 0 else rim), half)
        for u in (1, -1):
            bar("roof", min(s * half, s * step), min(u * step, u * (r - .03)), max(s * half, s * step), max(u * step, u * (r - .03)))
            bar("roof", min(s * step, s * (r - .03)), min(u * half, u * step), max(s * step, s * (r - .03)), max(u * half, u * step))
    bar("timber", -r + rim, -.035, r - rim, .035, .06)
    bar("timber", -.035, -r + rim, .035, r - rim, .06)
    bar("floor", -.13, -.13, .13, .13, .2)


def cart(t, turned, long=2.4, wide=1.2, load="sacks", shafts=1):
    """A two- or four-wheeled cart: bed, side boards, stakes, shafts and what it carries."""
    a0, a1, b = -long / 2, long / 2, wide / 2
    for k in range(5):
        t.along(turned, ("floor", "timber", "cover")[k % 3], a0, -b + k * wide / 5 + .01, a1, -b + (k + 1) * wide / 5 - .01, .72, .82)
    for s in (-1, 1):
        for low, top in ((.86, 1.0), (1.08, 1.2)):
            t.along(turned, "timber", a0, s * b - .04, a1, s * b + .04, low, top)
        for k in range(4):
            at = a0 + .06 + k * (long - .12) / 3
            t.along(turned, "roof", at - .05, s * (b + .06) - .045, at + .05, s * (b + .06) + .045, .66, 1.28)
        t.along(turned, "timber", a1, s * b * .7 - .05, a1 + 1.5 * shafts, s * b * .7 + .05, .62, .72)
        for axle in ((0,) if long < 2.6 else (a0 + .65, a1 - .65)):
            wheel(t, turned, axle, s * (b + .2))
    t.along(turned, "roof", -.08, -b - .26, .08, b + .26, .55, .68)
    t.along(turned, "timber", a0 - .04, -b, a0 + .04, b, .82, 1.15)
    t.along(turned, "roof", a1 + 1.4 * shafts, -.08, a1 + 1.52 * shafts, .08, 0, .66)
    spots = [(a0 + .4 + i * .58, j) for i in range(int((long - .3) / .58)) for j in (-.27, .27)]
    for a, c in spots:
        x, z = (c, a) if turned else (a, c)
        if load == "sacks":
            sack(t, x, z, .82)
            if t.rng.random() < .4:
                sack(t, x, z, 1.17)
        elif load == "casks":
            cask(t, x, z, .6, .42, .82)


def woodshed(t):
    """A lean-to open to the east, stacked full of split wood."""
    for z in (-2.6, 0, 2.6):
        t.at("roof", .9, z, .18, .18, 0, 2.35)
        t.at("roof", -.9, z, .18, .18, 0, 1.85)
        t.at("timber", 0, z, 2.1, .12, 1.78, 1.9)
    t.at("timber", .9, 0, .14, 5.5, 2.3, 2.45)
    t.at("timber", -.9, 0, .14, 5.5, 1.82, 1.97)
    for k in range(7):
        x, y = -1.2 + k * .39, 1.93 + k * .095
        t.at(("roof", "roof", "timber")[t.rng.randrange(3)], x, t.rng.uniform(-.06, .06), .46, 5.9 + t.rng.uniform(-.15, .15), y, y + .07)
    for k in range(9):
        y = .02 + k * .2
        t.at(("timber", "floor")[k % 2], -1.0, 0, .06, 5.3, y, y + .18)
    for row in range(6):
        z = -2.45
        while z < 2.4:
            w = t.rng.uniform(.19, .29)
            if row < 4 or t.rng.random() < (.75 if row == 4 else .35):
                y, long = row * .235, t.rng.uniform(.62, .8)
                t.at("roof", -.38, z + w / 2, long, w * .96, y + (0 if row == 0 else .005), y + .22)
                end = -.38 + long / 2
                t.at(("cover", "floor", "cover", "timber")[t.rng.randrange(4)], end + .015, z + w / 2, .03, w * .78, y + .035, y + .19)
            z += w + .01


def chopping(t):
    for w, d in ((.62, .42), (.42, .62)):
        t.at("timber", 0, 0, w, d, 0, .5)
    t.at("cover", 0, 0, .44, .44, .5, .52)
    t.at("cover", .04, 0, .05, .05, .52, .95)
    t.at("roof", .04, .07, .06, .2, .52, .64)
    for _ in range(26):
        x, z = t.rng.uniform(-1.1, 1.1), t.rng.uniform(-1.1, 1.1)
        if abs(x) > .4 or abs(z) > .4:
            long = t.rng.uniform(.25, .5)
            a, b = (long, .12) if t.rng.random() < .5 else (.12, long)
            t.at(("cover", "floor", "timber")[t.rng.randrange(3)], x, z, a, b, 0, t.rng.uniform(.07, .14))


def anvil(t):
    for w, d in ((.66, .46), (.46, .66)):
        t.at("timber", 0, 0, w, d, 0, .5)
    t.at("roof", 0, 0, .5, .3, .5, .58)
    t.at("roof", 0, 0, .26, .18, .58, .72)
    t.at("roof", -.04, 0, .62, .26, .72, .88)
    t.at("roof", .36, 0, .18, .17, .76, .86)
    t.at("roof", .5, 0, .1, .09, .79, .85)
    t.at("fence", -.1, 0, .34, .2, .88, .895)
    t.at("cover", -.15, .02, .42, .045, .895, .94)
    t.at("roof", .1, .02, .11, .16, .895, .99)


def rack(t):
    """Two posts and two rails with tongs, hammers and hoops hung on them; faces east."""
    for z in (-1.1, 1.1):
        t.at("timber", 0, z, .14, .14, 0, 1.85)
    t.at("timber", 0, 0, .1, 2.5, 1.6, 1.72)
    t.at("timber", 0, 0, .08, 2.3, .82, .9)
    z = -.9
    while z < .95:
        low = t.rng.uniform(.75, 1.15)
        t.at("cover", .09, z, .04, .05, low, 1.72)
        if t.rng.random() < .5:
            t.at("roof", .1, z, .09, .2, low - .12, low)
        else:
            for s in (-.05, .05):
                t.at("roof", .1, z + s, .04, .035, low - .28, low)
        z += t.rng.uniform(.24, .36)


def trough(t, long=2.0):
    for x in (-long / 2 + .06, long / 2 - .06):
        t.at("roof", x, 0, .12, .66, 0, .62)
    for z in (-.28, .28):
        t.at("timber", 0, z, long - .2, .09, .18, .58)
    t.at("floor", 0, 0, long - .2, .5, .12, .2)
    t.at("roof", 0, 0, long - .24, .46, .2, .46)


def well(t):
    t.spots.append(("spring", "yard_well", 1, [round(v * 1000) for v in (t.x, t.floor, t.z)]))   # water to drink
    ring = ((0, .75, .7, .28), (0, -.75, .7, .28), (.75, 0, .28, .7), (-.75, 0, .28, .7),
            (.52, .52, .42, .42), (-.52, .52, .42, .42), (.52, -.52, .42, .42), (-.52, -.52, .42, .42))
    for x, z, w, d in ring:
        top = .72 + t.rng.uniform(-.03, .03)
        t.at(("stone", "wall", "fence")[t.rng.randrange(3)], x, z, w, d, 0, top)
        t.at("pillar", x, z, w + .05, d + .05, top, top + .12)
    t.at("roof", 0, 0, 1.1, 1.1, 0, .12)
    for x in (-.82, .82):
        t.at("timber", x, 0, .16, .2, 0, 2.3)
    t.at("timber", 0, 0, 1.9, .14, 1.62, 1.76)
    t.at("fence", .1, 0, .035, .035, 1.05, 1.62)
    for w, low, top in ((.3, .84, 1.08), (.34, .98, 1.02)):
        t.at("floor", .1, 0, w, w, low, top)
    for k in range(4):
        z, y = .78 - k * .22, 2.2 + k * .14
        for s in (-1, 1):
            t.at("roof", 0, s * z, 2.2, .26, y, y + .08)
    t.at("timber", 0, 0, 2.3, .14, 2.7, 2.8)


def fire(t):
    """A burnt-down cooking fire in a ring of stones, a pot on an iron frame, two logs to sit on."""
    for k in range(13):
        a = k * 2 * np.pi / 13
        w = t.rng.uniform(.18, .28)
        t.at(("stone", "fence", "wall")[k % 3], .62 * np.cos(a), .62 * np.sin(a), w, w * t.rng.uniform(.8, 1.1), 0, t.rng.uniform(.14, .24))
    t.at("stairs", 0, 0, .8, .8, 0, .03)
    for x, z, w, d, low in ((0, 0, .8, .14, .05), (.05, .1, .13, .7, .12), (-.1, -.12, .55, .12, .15)):
        t.at("roof", x, z, w, d, low, low + .11)
    for x in (-.8, .8):
        t.at("roof", x, 0, .07, .07, 0, 1.35)
    t.at("roof", 0, 0, 1.75, .06, 1.3, 1.36)
    t.at("roof", 0, 0, .025, .025, .86, 1.3)
    t.at("roof", 0, 0, .42, .42, .52, .82)
    t.at("fence", 0, 0, .48, .48, .82, .87)
    for x, z, w, d in ((0, 1.7, 2.0, .36), (-1.75, .1, .36, 1.6)):
        t.at("timber", x, z, w, d, 0, .42)
        t.at("cover", x, z, w - .1 if w > d else w * .7, d * .7 if w > d else d - .1, .42, .46)


def logs(t, long=4.2):
    """Felled trunks in a pile along x, between stakes; each of its own length, round and with a small sawn end."""
    for row, many in enumerate((4, 3, 2)):
        for k in range(many):
            z = (k - (many - 1) / 2) * .46
            y, off, own = row * .34, t.rng.uniform(-.35, .35), long * t.rng.uniform(.82, 1.05)
            bark = "roof" if (row + k) % 3 == 0 else "timber"
            for less, wide, low, high in ((0, .44, .11, .29), (.02, .36, .05, .35), (.04, .22, 0, .40)):
                t.at(bark, off, z, own - less, wide, y + low, y + high)
            for s in (-1, 1):
                t.at("cover", off + s * own / 2, z, .03, .18, y + .11, y + .29)
    for x in (-long / 3, long / 3):
        for z in (-.98, .98):
            t.at("timber", x, z, .13, .13, 0, 1.05)


def casks(t):
    for x, z, h in ((0, 0, .98), (.72, .12, .92), (.3, .72, .95), (-.7, -.5, .8)):
        cask(t, x, z, h)
    cask(t, .34, .24, .7, .5, .96)
    for x, z in ((-.75, .5), (-.65, 1.05)):
        sack(t, x, z)
    sack(t, -.72, .72, .34)


def crates(t):
    crate(t, 0, 0, .9)
    crate(t, .92, .05, .8)
    crate(t, .25, .88, .7)
    crate(t, .1, .05, .65, .88)
    crate(t, -.8, -.15, .55)
    cask(t, .98, .95)


def post(t, x, z, top, thick=.3, foot=0.0, kind="timber"):
    """An upright from the ground; `foot` below nought reaches down a bank."""
    t.at(kind, x, z, thick, thick, foot, top)


def brace(t, x0, z0, x1, z1, y0, y1, thick=.16, kind="roof"):
    """A slanting timber as a run of short boxes."""
    many = int(max(abs(x1 - x0), abs(z1 - z0), abs(y1 - y0)) / .22) + 1
    for k in range(many):
        a = (k + .5) / many
        y = y0 + (y1 - y0) * a
        half = abs(y1 - y0) / many / 2 + thick / 2
        t.at(kind, x0 + (x1 - x0) * a, z0 + (z1 - z0) * a, max(thick, abs(x1 - x0) / many), max(thick, abs(z1 - z0) / many), y - half, y + half)


def ladder(t, x, z, top):
    """Up the side of something, its rails apart along z."""
    for s in (-.32, .32):
        t.at("roof", x, z + s, .1, .09, 0, top)
    for k in range(1, int(top / .3)):
        t.at("cover", x, z, .07, .6, k * .3, k * .3 + .06)


def hip(t, wide, deep, y, rise, steps=6):
    """A stepped roof drawing in to a short ridge."""
    for k in range(steps):
        f = 1 - k / steps
        t.at(("roof", "timber")[k % 2] if k % 3 == 2 else "roof", 0, 0, wide * f + .3, deep * f + .3, y + k * rise / steps, y + (k + 1) * rise / steps + .02)


def watchtower(t):
    """Four splayed legs, a railed platform seven metres up, a ladder and a roof; the ladder faces east."""
    for sx in (-1, 1):
        for sz in (-1, 1):
            brace(t, sx * 2.0, sz * 2.0, sx * 1.55, sz * 1.55, 0, 7.0, .32, "timber")
            post(t, sx * 2.0, sz * 2.0, .5, .42)
            t.at("timber", sx * 1.65, sz * 1.65, .2, .2, 7.0, 9.6)
    for low, high in ((.4, 3.4), (3.6, 6.6)):
        for s in (-1, 1):
            brace(t, -1.8, s * 1.8, 1.8, s * 1.75, low, high)
            brace(t, s * 1.8, 1.8, s * 1.75, -1.8, low, high)
    for y in (3.45, 6.65):
        for s in (-1, 1):
            t.at("timber", 0, s * 1.72, 3.7, .18, y, y + .18)
            t.at("timber", s * 1.72, 0, .18, 3.7, y, y + .18)
    for k in range(9):
        t.at(("floor", "timber", "cover")[k % 3], -1.73 + k * .433, 0, .42, 4.1, 7.0, 7.16)
    for s in (-1, 1):
        for y in (7.65, 8.15):
            t.at("timber", 0, s * 1.95, 4.0, .1, y, y + .12)
            if s < 0 or y < 0:
                t.at("timber", s * 1.95, 0, .1, 4.0, y, y + .12)
        for k in range(5):
            t.at("roof", -1.8 + k * .9, s * 1.95, .5, .08, 7.16, 7.75)
    for y in (7.65, 8.15):
        t.at("timber", -1.95, 0, .1, 4.0, y, y + .12)
    ladder(t, 2.25, 0, 8.2)
    hip(t, 4.4, 4.4, 9.55, 1.7)
    post(t, 0, 0, 0, .1)
    t.at("timber", 0, 0, .12, .12, 11.2, 12.5)
    t.at("roof", .5, 0, .9, .05, 11.85, 12.4)


def crane(t):
    """A treadwheel hoist: braced mast, a jib reaching west, a great wheel and a load on its rope."""
    t.at("stone", 0, 0, 2.6, 2.6, 0, .55)
    post(t, 0, 0, 9.0, .55)
    for sx, sz in ((-1.6, 0), (1.6, 0), (0, -1.6), (0, 1.6)):
        brace(t, sx, sz, sx * .1, sz * .1, .4, 4.2, .26, "timber")
    t.at("timber", -2.4, 0, 8.0, .34, 8.55, 8.95)
    brace(t, -.2, 0, -4.4, 0, 5.6, 8.55, .24, "timber")
    brace(t, 0, 0, -5.9, 0, 10.6, 9.0, .1)
    brace(t, 0, 0, 1.55, 0, 10.6, 9.0, .1)
    t.at("roof", 0, 0, .34, .34, 9.0, 10.8)
    t.at("stone", 1.35, 0, .9, .8, 7.9, 8.55)
    # The wheel, a man can walk in it.
    for s in (-.55, .55):
        r = 1.7
        for k in range(20):
            a = k * 2 * np.pi / 20
            t.at(("timber", "roof")[k % 2], 2.45 + r * np.cos(a), s, .34, .14, 1.95 + r * np.sin(a) - .28, 1.95 + r * np.sin(a) + .28)
        t.at("cover", 2.45, s, 3.3, .08, 1.9, 2.02)
        t.at("cover", 2.45, s, .12, .08, .3, 3.6)
    for k in range(20):
        a = k * 2 * np.pi / 20
        t.at("floor", 2.45 + 1.62 * np.cos(a), 0, .3, 1.1, 1.95 + 1.62 * np.sin(a) - .07, 1.95 + 1.62 * np.sin(a) + .07)
    t.at("roof", 2.45, 0, .24, 1.7, 1.83, 2.07)
    for s in (-.9, .9):
        post(t, 2.45, s, 2.1, .2)
    # Rope, hook and the load.
    t.at("fence", -5.9, 0, .06, .06, 4.6, 8.55)
    t.at("roof", -5.9, 0, .2, .2, 4.4, 4.65)
    for sx in (-1, 1):
        brace(t, -5.9 + sx * .62, 0, -5.9, 0, 3.55, 4.4, .05, "fence")
    crate(t, -5.9, 0, 1.3, 2.3)
    t.at("floor", -5.9, 0, 1.5, 1.5, 2.2, 2.3)


def gate_tower(t, inward):
    """One side of the gate over a way: a stout timber tower with a boarded watch box, a roof and a banner;
    `inward` is +1 towards east. It widens away from the way, not into it."""
    mid = -inward * .55
    for x in (mid - .95, mid + .95):
        for z in (-1.05, 1.05):
            post(t, x, z, 7.4, .42)
            t.at("stone", x, z, .7, .7, 0, .7)
    for y in (2.6, 4.7):
        for s in (-1, 1):
            t.at("timber", mid, s * 1.05, 2.3, .2, y, y + .24)
            t.at("timber", mid + s * .95, 0, .2, 2.5, y, y + .24)
    for s in (-1, 1):
        brace(t, mid - .9, s * 1.05, mid + .9, s * 1.05, .7, 2.6)
        brace(t, mid + s * .95, -1.0, mid + s * .95, 1.0, 2.8, 4.7)
    t.at("floor", mid, 0, 2.4, 2.6, 4.9, 5.05)
    for k in range(8):
        for s in (-1, 1):
            t.at(("timber", "roof")[k % 2], mid - 1.0 + k * .286, s * 1.12, .27, .1, 5.05, 6.0 + .12 * (k % 2))
    for k in range(8):
        t.at(("roof", "timber")[k % 2], mid - inward * 1.05, -.98 + k * .28, .1, .26, 5.05, 6.0 + .12 * (k % 2))
    t.at("timber", mid + inward * 1.05, 0, .14, 2.3, 5.85, 6.0)
    for k in range(7):
        f = 1 - k / 7
        t.at(("roof", "timber")[k % 3 == 2], mid, 0, 2.3 * f + .35, 2.6 * f + .35, 7.4 + k * .27, 7.69 + k * .27)
    t.at("roof", inward * .52, 0, .06, 1.5, 2.3, 5.85)
    t.at("pillar", inward * .52, 0, .08, 1.5, 4.7, 5.0)
    t.at("pillar", inward * .52, 0, .08, .4, 3.3, 4.1)
    t.at("timber", mid, 0, .14, .14, 9.2, 10.6)
    t.at("roof", mid + inward * .55, 0, 1.0, .05, 9.9, 10.55)


def barn(t):
    """An open barn frame, twelve metres by six: posts, plates, knee braces and a gabled roof half boarded."""
    for x in (-5.8, -1.9, 1.9, 5.8):
        for z in (-2.8, 2.8):
            post(t, x, z, 3.9, .34)
            t.at("stone", x, z, .55, .55, 0, .25)
        t.at("timber", x, 0, .24, 6.0, 3.9, 4.15)
        t.at("timber", x, 0, .18, .18, 4.15, 6.0)
        for s in (-1, 1):
            brace(t, x, s * 2.7, x, s * 1.7, 2.9, 3.9)
            brace(t, x, s * 3.3, x, 0, 4.05, 6.05, .18, "timber")
    for z in (-2.8, 2.8):
        t.at("timber", 0, z, 12.0, .24, 3.66, 3.9)
    t.at("timber", 0, 0, 12.4, .22, 6.05, 6.28)
    for k in range(9):
        z, y = 3.45 - k * .4, 4.1 + k * .255
        for s in (-1, 1):
            # Toward the south the boards are still to be laid, and the rafters show.
            long, x = (12.5, 0) if s > 0 or k > 5 else (6.0, -3.2)
            t.at("roof" if k % 3 else "timber", x, s * z, long + t.rng.uniform(-.2, .2), .44, y, y + .1)
    for k in range(7):
        t.at("cover", -5.85, -2.4 + k * .8, .08, .72, .2, 2.6 + .1 * (k % 2))


def kiln(t):
    """A great charcoal kiln of clay and stone, smoke holes round it, billets stacked against it."""
    for k in range(8):
        r, low = 2.9 - k * .1 - (k / 7) ** 3 * 1.1, k * .48
        for a, b in ((2, .76), (.76, 2), (1.85, 1.2), (1.2, 1.85), (1.6, 1.6)):
            t.at("stone" if k == 0 else "roof", 0, 0, r * a, r * b, low, low + .5)
    for s in (-1, 1):
        t.at("stone", s * .55, 0, .3, 1.1, 3.95, 4.9)
        t.at("stone", 0, s * .55, .8, .3, 3.95, 4.9)
    t.at("roof", 0, 0, .8, .8, 3.95, 4.3)
    t.at("roof", 0, 3.0, 1.1, .12, 0, 1.3)
    t.at("timber", 0, 3.02, 1.5, .18, 1.3, 1.55)
    for x in (-2.2, -1.0, 1.0, 2.2):
        t.at("roof", x, np.sqrt(max(8.6 - x * x, 1)), .26, .2, .7, .95)
    ladder(t, 3.15, 0, 2.6)


def water_tower(t):
    """A hooped wooden tank on braced legs, with a spout."""
    for sx in (-1, 1):
        for sz in (-1, 1):
            post(t, sx * 1.35, sz * 1.35, 4.4, .3, -.5)
    for s in (-1, 1):
        brace(t, -1.35, s * 1.4, 1.35, s * 1.4, .5, 4.0)
        brace(t, s * 1.4, 1.35, s * 1.4, -1.35, .5, 4.0)
        t.at("timber", 0, s * 1.35, 3.2, .22, 4.4, 4.65)
        t.at("timber", s * 1.35, 0, .22, 3.2, 4.4, 4.65)
    for kind, r, low, high in (("floor", 1.95, 4.65, 7.3), ("roof", 2.02, 5.0, 5.18), ("roof", 2.02, 6.1, 6.28), ("roof", 2.02, 7.0, 7.18)):
        for a, b in ((2, .83), (.83, 2), (1.55, 1.55)):
            t.at(kind, 0, 0, r * a, r * b, low, high)
    hip(t, 4.0, 4.0, 7.3, 1.5)
    t.at("timber", 2.2, 0, 1.4, .24, 4.85, 5.05)
    ladder(t, -2.15, 0, 7.3)


def banner(t):
    """A tall pole with a cross arm and a long cloth, facing east and west."""
    t.at("stone", 0, 0, .8, .8, 0, .45)
    post(t, 0, 0, 7.6, .22)
    t.at("timber", 0, 0, .16, 1.7, 7.0, 7.14)
    t.at("roof", .14, 0, .05, 1.4, 3.6, 7.0)
    for s in (-.45, .45):
        t.at("roof", .14, s, .05, .5, 3.0, 3.6)
    t.at("pillar", .14, 0, .08, 1.4, 6.3, 6.6)
    t.at("pillar", .14, 0, .08, .55, 4.7, 5.4)
    t.at("cover", 0, 0, .3, .3, 7.6, 7.9)


# Each: what, metres east and south of the middle, and how it is called.
THINGS = [
    (woodshed, -36.2, 5.0), (chopping, -33.6, 9.6), (logs, -37.0, 15.5),
    (anvil, -33.6, -9.0), (rack, -36.4, -10.0), (trough, -34.2, -13.0), (casks, -36.4, -15.5),
    (well, -35.0, 25.0), (crates, -35.6, 36.0), (casks, -35.2, 44.0),
    (casks, -13.0, -27.5), (logs, -30.0, -29.5),
    (lambda t: cart(t, False, 2.0, 1.1, "casks"), -12.0, 53.5), 
    (fire, -26.0, 54.5), (chopping, -30.5, 52.5),
    (crates, 14.0, 54.0), (logs, 22.0, 55.5), (casks, 10.0, 53.0),
    (lambda t: cart(t, True, 2.2, 1.15, "sacks", -1), 39.5, -4.0), (crates, 40.0, 3.5), (trough, 39.5, 9.0),
    (logs, -36.5, -25.0), (crates, 18.0, -25.6),
    # The big things, which give the yard its skyline.
    (crane, -16.0, -28.0), (watchtower, -35.8, 19.8), (water_tower, -36.0, -20.0), (barn, 13.0, 54.4), (kiln, -19.0, 54.0),
    (lambda t: gate_tower(t, 1), -2.0, -27.5), (lambda t: gate_tower(t, -1), 3.9, -27.5),
    (lambda t: gate_tower(t, 1), -3.55, 53.0), (lambda t: gate_tower(t, -1), 3.2, 53.0),
    (banner, -33.4, 1.0), (banner, -33.4, 31.0), (banner, 38.5, -12.0), (banner, 38.5, 22.0), (banner, 30.5, -25.2),
]
# The models of those made by a lambda, by their number in THINGS.
NAMES = {12: "cart_casks", 18: "cart_sacks", 28: "gate_tower_east", 29: "gate_tower_west", 30: "gate_tower_east", 31: "gate_tower_west"}
# Rail fences: from and to, east and south; along one of the two axes each.
FENCES = [
    (-39.6, -20, -39.6, -2), (-39.6, 20, -39.6, 33), (-39.6, 35, -39.6, 50),
    (-34, 57.8, -20, 57.8), (-18, 57.8, -6, 57.8), (9, 57.8, 18, 57.8), (20, 57.8, 28, 57.8),
    (-37, -32.5, -25, -32.5), (-23, -32.5, -9, -32.5),
    (43.5, -16, 43.5, -1), (43.5, 1, 43.5, 14),
]


def fence(t, dx, dz, long):
    """From its own middle's start along x or z: posts every 2.2 m and two rails, here and there one down."""
    many = max(1, round(long / 2.2))
    for k in range(many + 1):
        a = long * k / many
        high = 1.18 + t.rng.uniform(-.08, .08)
        x, z = dx * a + t.rng.uniform(-.03, .03), dz * a + t.rng.uniform(-.03, .03)
        t.at("timber", x, z, .15, .15, 0, high)
    for k in range(many):
        a, b = long * k / many, long * (k + 1) / many
        for low in (.5, .92):
            if low > .9 and t.rng.random() < .12:
                continue
            y = low + t.rng.uniform(-.05, .05)
            x0, x1 = sorted((dx * a, dx * b))
            z0, z1 = sorted((dz * a, dz * b))
            t.box("floor" if t.rng.random() < .3 else "timber", x0 - .04 * abs(dz), z0 - .04 * abs(dx),
                  x1 + .04 * abs(dz), z1 + .04 * abs(dx), y, y + .12)


def shift(models, by):
    """The models of one thing, their blocks counted from `by` further on."""
    return [(*one, [by + k for k in mine]) for *one, mine in models]


def as_models(models):
    """The .ffmodels file the game draws the blocks by (FFBlocks.cpp): the factory's meshes by name (one with a path
    of its own by that), where each stands (metres east, up, north; degrees from east towards north), and which blocks it hides."""
    names = list(dict.fromkeys(one[0] for one in models))
    copies, hidden = [], []
    for name, x, y, z, turn, mine in models:
        row = names.index(name)
        copies.append([row, round(x, 3), round(y, 3), round(z, 3), turn, 1, 1, 1])
        hidden += [[k, row] for k in mine]
    return json.dumps({"meshes": [name if name.startswith("/") else f"/Game/Made/Factory/Models/{name}" for name in names], "copies": copies, "over": [],
                       "hidden": sorted(hidden)}, separators=(",", ":"))


def build(yard, height, models=None):
    """`height(x, z)` of the ground in metres of the world. Returns the blocks, as abbey_blocks keeps them.
    What draws them is added to `models`: (name, x, y, z, turn, which blocks)."""
    place = lambda e, s: (yard["x"] + e, yard["z"] - s)
    blocks = []
    for i, (make, e, s) in enumerate(THINGS):
        x, z = place(e, s)
        t = Thing(x, z, height(x, z), 100 + i)
        name = f"yard_{NAMES.get(i, make.__name__)}"
        t.rng = random.Random(name)                           # things of one name are alike: one model draws them
        with t.model(name):
            make(t)
        if models is not None:
            models += shift(t.models, len(blocks))
        blocks += t.blocks
    for i, (e0, s0, e1, s1) in enumerate(FENCES):
        (x0, z0), (x1, z1) = place(e0, s0), place(e1, s1)
        long = abs(x1 - x0) + abs(z1 - z0)
        dx, dz = (x1 - x0) / long, (z1 - z0) / long
        t = Thing(x0, z0, 0, 500 + i)
        name = f"yard_fence_{'ew' if dx else 'ns'}_{round(long)}"
        t.rng = random.Random(name)
        fence(t, dx, dz, long)
        if models is not None:
            models.append((name, x0, height(x0, z0), z0, 0, list(range(len(blocks), len(blocks) + len(t.blocks)))))
        # A fence follows the ground, every piece by the height under its middle.
        for kind, at in t.blocks:
            up = height((at[0] + at[3]) / 2000, (at[2] + at[5]) / 2000)
            blocks.append((kind, [at[0], at[1] + round(up * 1000), at[2], at[3], at[4] + round(up * 1000), at[5]]))
    return blocks


def encode(blocks, spots=()):
    """The bytes that follow the land in a pack, and alone make its .ffblocks file."""
    data = b"FFBL" + (1).to_bytes(2, "little") + pack.many(map(pack.text, KINDS))
    data += pack.many(bytes([kind]) + pack.signed(at) for kind, at in blocks)
    return data + pack.many(pack.text(kind) + pack.text(name) + bytes([tier]) + pack.signed(at) for kind, name, tier, at in spots)
