"""Pieces for sketches of the large mine heads: tapering towers, rope wheels, winch drums, pointed stone bases."""
from parts.upgrade import *
from hearth import drive


def braces(a, b, c, d, thick=.016):
    """Two crossed steel rods over the four corners a, b (bottom) and c, d (top), with a ring where they cross."""
    a, b, c, d = map(V, (a, b, c, d))
    for p, q in ((a, c), (b, d)):
        rod("steel", p, q, thick, 10, edge=.002)
    middle = (a + b + c + d) / 4
    way = (b - a).cross(d - a).normalized()
    lathe("iron_forged", [(.045, -.03), (.085, -.03), (.085, .03), (.045, .03), (.045, -.03)], middle, towards(way), 20)
    for p in (a, b, c, d):
        kit.box("iron_forged", (.11, .11, .11), p, edge=.02)


def heart(place, size=1.0):
    """The key part in its cage: a glowing core in three bronze hoops on a forged foot."""
    s = size
    with placed(place):
        lathe("iron_forged", [(0, -.42 * s), (.14 * s, -.42 * s), (.13 * s, -.38 * s), (.045 * s, -.32 * s), (.035 * s, -.20 * s), (.07 * s, -.18 * s), (0, -.17 * s)], sides=24)
        lathe("heart", [(0, -.10 * s), (.07 * s, -.075 * s), (.10 * s, 0), (.07 * s, .075 * s), (0, .10 * s)], sides=16)
        for turn in (Matrix(), Y90, X90):
            tube("bronze", (turn @ V((0, 0, -.012 * s))), (turn @ V((0, 0, .012 * s))), .19 * s, .165 * s, 40, .003)
        lathe("bronze", [(0, .18 * s), (.035 * s, .19 * s), (.02 * s, .23 * s), (.045 * s, .26 * s), (0, .33 * s)], sides=16)


def tower(w0, d0, w1, d1, z0, z1, storeys, post=.26):
    """Four leaning oak posts from w0 x d0 at z0 to w1 x d1 at z1, braced in every storey."""
    def corner(t, sx, sy):
        return V((sx * (w0 + (w1 - w0) * t) / 2, sy * (d0 + (d1 - d0) * t) / 2, z0 + (z1 - z0) * t))
    round_ = ((-1, -1), (1, -1), (1, 1), (-1, 1))
    for i in range(storeys):
        a, b = i / storeys, (i + 1) / storeys
        for k, (sx, sy) in enumerate(round_):
            next_ = round_[(k + 1) % 4]
            kit.beam("oak", corner(a, sx, sy), corner(b, sx, sy), post, edge=.015)
            kit.beam("oak", corner(b, sx, sy), corner(b, *next_), post * .7, edge=.012)
            braces(corner(a, sx, sy), corner(a, *next_), corner(b, *next_), corner(b, sx, sy), .022)


def sheave(x, y, z, r, name):
    """A great rope wheel on an axle that runs west to east. It turns with its node, `name`."""
    for s in (-1, 1):
        kit.box("iron_forged", (.14, .3, .3), (x + s * .36, y, z - .08), edge=.02)
        kit.beam("oak", (x + s * .36, y - .55, z - .32), (x + s * .36, y + .55, z - .32), .16, edge=.012)
    with moving(name, (x, y, z), sheave=r):
        for q in (-.09, .09):
            tube("iron_forged", (0 + q - .02, 0, 0), (0 + q + .02, 0, 0), r, r - .12, 64, .008)
        for i in range(10):
            a = 2 * pi * i / 10
            end = (0, 0 + (r - .1) * math.cos(a), 0 + (r - .1) * math.sin(a))
            rod("oak_dark", (0, 0, 0), end, .045, 8)
            for q in (-.09, .09):
                kit.rivet((0 + q * 1.35, 0 + (r - .06) * math.cos(a), 0 + (r - .06) * math.sin(a)), towards((1 if q > 0 else -1, 0, 0)), .025)
        tube("bronze", (0 - .12, 0, 0), (0 + .12, 0, 0), r - .14, r - .19, 48, .006)
        rod("steel", (0 - .45, 0, 0), (0 + .45, 0, 0), .09, 16)
        lathe("bronze", [(0, -.16), (.2, -.16), (.22, 0), (.2, .16), (0, .16)], (0, 0, 0), Y90, sides=24)


def bucket(x, y, z, name, rope, top):
    """An iron-bound oak bucket full of ore on its rope. `top` is the height of the rope wheel, `z` where the bucket hangs."""
    with moving(rope, (x, y, top), hang=top - z):
        kit.rod("rope", (0, 0, 0), (0, 0, -1), .035, 8)          # one metre, the movement stretches it
    with moving(name, (x, y, z), bucket=1):
        lathe("oak", [(0, -1.25), (.34, -1.25), (.42, -.72), (.39, -.72), (.31, -1.19), (0, -1.19)], (0, 0, 0), sides=20)
        for q, r in ((-1.16, .352), (-.82, .408)):
            tube("iron_forged", (0, 0, 0 + q - .035), (0, 0, 0 + q + .035), r + .025, r - .005, 24, .006)
        kit.sweep("iron_forged", [(0 + .42 * math.cos(pi * i / 12), 0, 0 - .74 + .6 * math.sin(pi * i / 12)) for i in range(13)], .028)
        lathe("iron_forged", [(0, -.18), (.07, -.16), (.08, -.02), (0, 0)], (0, 0, 0), sides=12)
        d = random.Random(7)
        for i in range(9):
            a, q = d.uniform(0, 6.28), d.uniform(0, .24)
            lathe("stone_cut", [(0, -.11), (.10, -.04), (.08, .07), (0, .11)], (0 + q * math.cos(a), 0 + q * math.sin(a), 0 - .78 + d.uniform(0, .1)), turned(d.random(), d.random(), 0), sides=5)


def drum(y, z, r, wide, name="drum"):
    """The winch: an oak drum wound with rope, a great gear at each end, a chain from the drive shaft."""
    for s in (-1, 1):
        for t in (-1, 1):
            kit.beam("oak", (s * (wide / 2 + .34), y + t * (r + .3), 0), (s * (wide / 2 + .34), y, z), .22, edge=.015)
        kit.box("stone_cut", (.45, 2 * r + 1.1, .2), (s * (wide / 2 + .34), y, .1), edge=.03)
        lathe("bronze", [(.1, -.09), (.19, -.09), (.21, 0), (.19, .09), (.1, .09), (.1, -.09)], (s * (wide / 2 + .34), y, z), Y90, sides=24)
        nail_ = (s * (wide / 2 + .34), y, z + .24)
        drive.oil_cup(V(nail_) - V((0, 0, .04)), 2.2)
    with moving(name, (0, y, z), drum=r):
        lathe("oak_dark", [(0, -wide / 2), (r, -wide / 2), (r * .93, 0), (r, wide / 2), (0, wide / 2)], (0, 0, 0), Y90, sides=48)
        for k in range(int(wide * .5 / .09)):
            tube("rope", (-wide * .25 + k * .09, 0, 0), (-wide * .25 + k * .09 + .075, 0, 0), r + .03, r - .08, 48, .02)
        for s in (-1, 1):
            tube("iron_forged", (s * (wide / 2 - .14), 0, 0), (s * (wide / 2 - .04), 0, 0), r + .04, r - .1, 48, .01)
            kit.gear("iron_forged", 48, (r + .45) / 24, .14, (s * (wide / 2 + .12), 0, 0), Y90, spokes=8)
        rod("steel", (-wide / 2 - .5, 0, 0), (wide / 2 + .5, 0, 0), .1, 16)


def lay_shaft(y, z, half):
    """The shaft under the winch with its two pinions, driven by a chain from the main shaft."""
    with moving("lay_shaft", (0, y, z), spin="x", ratio=-1.0):
        rod("iron_forged", (-half, 0, 0), (half, 0, 0), .055, 8)
        for s in (-1, 1):
            kit.gear("bronze", 12, .03, .14, (s * (half - .25), 0, 0), Y90, spokes=0)
        kit.gear("iron_forged", 16, .04, .09, (0, 0, 0), Y90, spokes=4)
    with moving("drive_wheel", (0, 0, SHAFT), spin="x", ratio=-1.0):
        kit.gear("iron_forged", 16, .04, .09, (0, 0, 0), Y90, spokes=4)
    for s in (-1, 1):
        kit.chain("iron_forged", (0, 0, SHAFT + s * .32), (0, y, z + s * .32), .09, .013)
    for s in (-1, 1):
        kit.box("oak", (.2, .3, z), (s * (half - .55), y, z / 2 - .05), edge=.02)


def slate_roof(z, half, rise, deep, tip=.8, rafters=(-1, 0, 1), surface="slate"):
    """Two slopes of single slates or tiles on oak rafters, a ridge and two finials."""
    d = random.Random(5)
    for s in (-1, 1):
        lean = math.atan2(rise, half)
        for row in range(9):
            t = row / 9
            n = int(deep / .24)
            for i in range(n):
                kit.box(surface, (half / 9 / math.cos(lean) * 1.45, deep / n - .012, .022),
                        (s * half * (1 - t - .5 / 9), -deep / 2 + (i + .5 * (row % 2) + .25) * deep / n, z + rise * (t + .5 / 9) + d.uniform(0, .008)),
                        turned(0, s * (lean - .07), 0), edge=.004)
        for y in [k * deep / 2 for k in rafters]:
            kit.beam("oak_dark", (s * (half + .05), y, z - .09), (0, y, z + rise - .09), .11, edge=.01)
    kit.beam("oak", (0, -deep / 2 - .15, z + rise), (0, deep / 2 + .15, z + rise), .18, edge=.015)
    for y in (-deep / 2 - .1, deep / 2 + .1):
        lathe("bronze", [(r, h * tip / .8) for r, h in ((0, 0), (.09, .02), (.04, .2), (.11, .32), (.03, .46), (0, .8))], (0, y, z + rise), sides=16)


def gallery(half, z):
    """A walkway round the tower with a rail, and the ladder up to it."""
    for s in (-1, 1):
        for swap in (False, True):
            at_ = lambda u, v, h: (v, u, h) if swap else (u, v, h)
            kit.beam("oak_dark", at_(-half - .3, s * (half + .15), z), at_(half + .3, s * (half + .15), z), .3, .07, edge=.008)
            for i in range(9):
                u = -half - .25 + i * (2 * half + .5) / 8
                rod("iron_forged", at_(u, s * (half + .28), z), at_(u, s * (half + .28), z + .9), .018, 8)
            rod("iron_forged", at_(-half - .25, s * (half + .28), z + .9), at_(half + .25, s * (half + .28), z + .9), .03, 8)
    for s in (-1, 1):
        kit.beam("oak", (-half - .75, s * .25, 0), (-half - .3, s * .25, z + .9), .09, edge=.008)
    for i in range(int(z / .3)):
        t = (i + 1) * .3 / (z + .9)
        rod("oak_dark", (-half - .75 + .45 * t, -.25, (z + .9) * t), (-half - .75 + .45 * t, .25, (z + .9) * t), .025, 8)


def arcade(w, d, high):
    """A stone foot with a pointed arch on every side."""
    for sx in (-1, 1):
        for sy in (-1, 1):
            kit.box("stone_cut", (.7, .7, high), (sx * w / 2, sy * d / 2, high / 2), edge=.04)
    for s in (-1, 1):
        kit.pointed_stones("stone_cut", w - .7, 0, .3, .45, (0, s * d / 2, high * .45), sharp=.85, stones=9)
        kit.pointed_stones("stone_cut", d - .7, 0, .3, .45, (s * w / 2, 0, high * .45), turned(0, 0, pi / 2), sharp=.85, stones=9)


def outlet(y, shift=0.0):
    """Hopper, chute and belt out to the north."""
    kit.plate("oak", [(-.8, 0), (.8, 0), (.45, -.8), (-.45, -.8)], 1.4, (0, y - 2.6 + shift, 3.0), X90, edge=.01)
    kit.beam("oak_dark", (0, y - 2.0 + shift, 2.3), (0, y - 1.1, 1.15), .7, .08, edge=.01)
    belt_out("belt_out_1", 0, y, 1.45)


def shaft_in(half):
    with moving("main_shaft", (0, 0, SHAFT), spin="x", ratio=-1.0):
        shaft(half, (-half + .3, half - .3))
    for x in (-half + .3, half - .3):
        stand(x, 0, braced=True)
