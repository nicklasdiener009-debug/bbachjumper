"""Second concept sheet of the decoration: what stands about a factory and makes it one's own. x east, y north, z up.
Back row: cloth and things that stand high. Middle row: fences and greenery. Front row: places to sit, water, a cart."""
import math
import random

from mathutils import Vector as V

from hearth.drive import bent
from parts.house import *


def leaves(x, y, z, r, count, seed, surface="oak_green"):
    """A clump of small leaves."""
    d = random.Random(seed)
    points, faces = [], []
    for _ in range(count):
        a, b, q = d.uniform(0, 2 * pi), d.uniform(-1, 1), d.random() ** .4
        p = V((x + r * q * math.cos(a) * math.sqrt(1 - b * b), y + r * q * math.sin(a) * math.sqrt(1 - b * b), z + r * q * b))
        u = V((d.uniform(-1, 1), d.uniform(-1, 1), d.uniform(-1, 1))).normalized() * .045
        v = u.orthogonal().normalized() * .025
        k = len(points)
        points += [p + u, p + v, p - u, p - v]
        faces += [(k, k + 1, k + 2, k + 3)]                # one face: two in one place render black
    finish(raw(points, faces), surface, None, 0)


def cloth(wide, z_top, straight, point, y, surface="linen"):
    """A banner's cloth: a shallow shell 1 cm thick that hangs in soft folds, its lower end a pointed arch turned over.
    Returns its lower line at x and how far the folds carry it forward at a place."""
    across, down = 20, 10
    low = lambda x: z_top - straight - point * math.sin(1.25 * (1 - min(1.0, abs(x) / (wide / 2)))) / math.sin(1.25)
    fold = lambda x, z: y + .022 * math.sin(x / wide * 5 * pi) * min(1.0, (z_top - z) / .7)
    points, faces = [], []
    for side in (-.005, .005):
        for i in range(across + 1):
            x = -wide / 2 + wide * i / across
            for j in range(down + 1):
                z = z_top + (low(x) - z_top) * j / down
                points.append((x, fold(x, z) + side, z))
    n = down + 1
    half = (across + 1) * n
    for i in range(across):
        for j in range(down):
            a = i * n + j
            faces.append((a, a + 1, a + n + 1, a + n))
            faces.append((half + a + n, half + a + n + 1, half + a + 1, half + a))
    edge = [i * n for i in range(across + 1)] + [across * n + j for j in range(1, down + 1)]
    edge += [i * n + down for i in range(across - 1, -1, -1)] + [j for j in range(down - 1, 0, -1)]
    faces += [(a, b, half + b, half + a) for a, b in zip(edge[1:] + edge[:1], edge)]
    finish(raw(points, faces), surface, None, 0)
    return low, fold


def emblem(z, y, s):
    """The team's mark: a gear under a pointed arch, in leather and bronze, on the side s of the cloth."""
    off = y + s * .034
    inner = [(-.21, -.36)] + [(a, b) for a, b in pointed(.42, 0, 10, 1.05)] + [(.21, -.36)]
    plate("leather", flat(inner), .010, (0, y + s * .026, z), X90, edge=.002)
    sweep("bronze", [(a, off, b + z) for a, b in flat(inner)], circle(.013, 8), closed=True)
    gear("brass", 16, .023, .022, (0, off + s * .006, z - .07), X90, spokes=6, bore=.028, hub=.05)
    rivet((0, off + s * .045, z - .07), towards((0, s, 0)), .030)


def banner(x, y):
    """A banner on its own post: the cloth hangs from a yard in front of the post and ends in a pointed arch."""
    with placed((x, y, 0)):
        post(0, .07, 0, 3.40, .12, stone=.20)
        rod("oak_dark", (-.47, -.035, 3.20), (.47, -.035, 3.20), .032, 14)
        for s in (-1, 1):
            lathe("bronze", [(0, 0), (.036, 0), (.040, .022), (.022, .036), (.028, .052), (0, .068)], (s * .455, -.035, 3.20), turned(0, s * pi / 2, 0), sides=12)
            sweep("iron_forged", bent([(s * .06, -.01, 2.86), (s * .30, -.02, 3.00), (s * .40, -.035, 3.175)], .1, 5), circle(.012, 8))
        box("iron_forged", (.15, .15, .075), (0, .07, 3.20), edge=.008)
        low, fold = cloth(.76, 3.12, 1.55, .36, -.075)
        for px in (-.33, -.11, .11, .33):                # leather loops over the yard
            sweep("leather", [(px, -.085, 3.09), (px, -.078, 3.205), (px, -.035, 3.245), (px, .006, 3.20), (px, -.06, 3.11)], [(-.026, -.004), (.026, -.004), (.026, .004), (-.026, .004)])
        for s in (-1, 1):                                # hems sewn along its edges
            line = [(px, fold(px, z) - .007, z) for px, z in [(s * .348, 3.09 + (low(s * .348) + .045 - 3.09) * j / 10) for j in range(11)]]
            line += [(px, fold(px, low(px) + .045) - .007, low(px) + .045) for px in (s * .348 * (1 - i / 8) for i in range(1, 9))]
            sweep("leather", line, circle(.012, 6))
        line = [(px, fold(px, 3.085) - .007, 3.085) for px in (-.36 + .72 * i / 20 for i in range(21))]
        sweep("leather", line, circle(.014, 6))
        emblem(2.36, -.075, -1)
        lathe("bronze", [(0, -.085), (.030, -.045), (.014, -.018), (.022, 0), (0, .022)], (0, fold(0, low(0)), low(0) - .012), sides=10)
        with placed((0, .07, 3.40)):                     # the head of the post: a gear and a point
            lathe("bronze", [(0, 0), (.065, .012), (.022, .045), (0, .048)], (0, 0, 0), sides=12)
            gear("bronze", 12, .012, .022, (0, 0, .11), X90, spokes=0, bore=.015)
            lathe("bronze", [(0, .17), (.022, .175), (0, .20)], (0, 0, 0), sides=8)


def pennants(x, y):
    with placed((x, y, 0)):
        for s in (-1, 1):
            post(s * .95, 0, 0, 2.5, .11, stone=.16)
        line = [(-.95 + 1.9 * i / 12, 0, 2.42 - .28 * (1 - (i / 6 - 1) ** 2)) for i in range(13)]
        sweep("rope", line, circle(.010, 6))
        for i in range(1, 12, 1):
            px, _, pz = line[i]
            pts = [(px - .065, 0, pz), (px + .065, 0, pz), (px, -.02, pz - .24)]
            finish(raw(pts, [(0, 1, 2)]), ("linen", "leather", "copper_old")[i % 3], None, 0)


def weather_vane(x, y):
    with placed((x, y, 0)):
        lathe("stone_cut", [(0, 0), (.30, 0), (.28, .12), (.20, .18), (.18, .60), (.22, .66), (0, .72)], sides=8, edge=.014)
        rod("iron_forged", (0, 0, .7), (0, 0, 2.7), .025, 10)
        for a, l in ((0, .34), (pi / 2, .34)):
            u = V((math.cos(a), math.sin(a), 0))
            rod("iron_forged", -u * l + V((0, 0, 2.15)), u * l + V((0, 0, 2.15)), .012, 6)
            for s in (-1, 1):
                lathe("bronze", [(0, -.03), (.03, 0), (0, .03)], u * s * l + V((0, 0, 2.15)), sides=8)
        rod("iron_forged", (-.45, 0, 2.55), (.45, 0, 2.55), .014, 8)
        plate("copper_old", [(-.52, -.14), (-.30, -.02), (-.30, .02), (-.52, .14), (-.44, 0)], .012, (0, 0, 2.55), X90, edge=.002)
        plate("bronze", [(.40, -.08), (.58, 0), (.40, .08)], .012, (0, 0, 2.55), X90, edge=.002)
        gear("bronze", 16, .02, .02, (0, 0, 2.85), X90, spokes=4)


def sundial(x, y):
    with placed((x, y, 0)):
        lathe("stone_cut", [(0, 0), (.42, 0), (.40, .10), (.18, .16), (.13, .80), (.20, .92), (.36, .98), (.36, 1.04), (0, 1.04)], sides=8, edge=.012)
        lathe("bronze", [(0, 1.04), (.30, 1.04), (.30, 1.06), (0, 1.06)], sides=32)
        for i in range(12):
            a = 2 * pi * i / 12
            box("iron_forged", (.06, .012, .006), (.24 * math.cos(a), .24 * math.sin(a), 1.064), turned(0, 0, a), edge=0)
        plate("bronze", [(-.20, 0), (.18, 0), (.18, .22)], .012, (0, 0, 1.06), X90, edge=.002)


def rail_fence(x, y):
    with placed((x, y, 0)):
        for px in (-1.0, 0, 1.0):
            post(px, 0, 0, 1.05, .12, stone=0, iron=False)
        for z in (.45, .85):
            tie("oak_grey", (-1.08, 0, z), (1.08, 0, z), .07, .09, pegs=False)


def iron_railing(x, y):
    with placed((x, y, 0)):
        box("stone_cut", (2.2, .22, .18), (0, 0, .09), edge=.014, rounds=1)
        for z in (.34, 1.00):
            box("iron_forged", (2.1, .03, .04), (0, 0, z), edge=.004)
        for i in range(15):
            px = -1.02 + i * .1457
            rod("iron_forged", (px, 0, .18), (px, 0, 1.12), .012, 6)
            lathe("iron_forged", [(.012, 0), (.028, .04), (0, .12)], (px, 0, 1.12), sides=4)
        for px in (-1.07, 1.07):
            post(px, 0, .18, 1.22, .08, surface="iron_cast", stone=0, iron=False)


def flower_box(x, y):
    with placed((x, y, 0)):
        for s in (-1, 1):
            box("stone_cut", (.14, .40, .12), (s * .55, 0, .06), edge=.012, rounds=1)
        planks(-.72, .72, -.22, .22, .17, .05, .15, "x")
        for q in (-.20, .20):
            box("oak", (1.44, .045, .28), (0, q, .31), edge=.008, rounds=1)
        for s in (-1, 1):
            box("oak", (.05, .44, .28), (s * .70, 0, .31), edge=.008, rounds=1)
            box("iron_forged", (.06, .46, .035), (s * .52, 0, .32), edge=.003)
        box("earth", (1.36, .36, .05), (0, 0, .41), edge=0)
        d = random.Random(3)
        for i in range(9):
            px, py = -.58 + i * .145, d.uniform(-.09, .09)
            leaves(px, py, .52 + d.uniform(0, .06), .12, 45, 20 + i)
            for k in range(3):
                lathe(("copper", "brass", "linen")[i % 3], [(0, 0), (.028, .012), (0, .02)], (px + d.uniform(-.07, .07), py + d.uniform(-.07, .07), .62 + d.uniform(0, .07)), sides=7)


def vine_trellis(x, y):
    with placed((x, y, 0)):
        for s in (-1, 1):
            post(s * .70, 0, 0, 2.2, .10, stone=.14, iron=False)
        tie("oak", (-.85, 0, 2.2), (.85, 0, 2.2), .09, .10)
        for i in range(-4, 5):
            a = V((i * .17, .03, .25))
            for s in (-1, 1):
                l = min(1.85, (.70 - s * i * .17) / .5)
                if l > .1:
                    rod("oak_grey", a, a + V((s * .5 * l, 0, l)), .012, 5)
        d = random.Random(9)
        for k in range(60):
            t = k / 59
            px = -.55 + .5 * math.sin(3.4 * t * pi) * t + d.uniform(-.1, .1)
            leaves(px, -.02, .2 + 2.0 * t + d.uniform(-.08, .08), .11, 28, 100 + k)
        sweep("bark", bent([(-.60, 0, 0), (-.50, 0, .7), (-.68, 0, 1.3), (-.2, 0, 2.0), (.45, 0, 2.2)], .2, 5), circle(.022, 6))


def hedge(x, y):
    with placed((x, y, 0)):
        for s in (-1, 1):
            box("stone_cut", (2.0, .10, .20), (0, s * .24, .10), edge=.012, rounds=1)
        box("earth", (1.96, .38, .14), (0, 0, .07), edge=0)
        d = random.Random(4)
        for i in range(70):
            leaves(d.uniform(-.82, .82), d.uniform(-.09, .09), d.uniform(.32, .78), .18, 60, 300 + i)


def bench(x, y):
    with placed((x, y, 0)):
        for s in (-1, 1):
            plate("oak_dark", [(-.24, 0), (-.10, 0), (0, .16), (.10, 0), (.24, 0), (.19, .44), (-.19, .44)], .08, (s * .68, 0, 0), turned(pi / 2, 0, pi / 2), edge=.008, rounds=1)
            beam("oak_dark", (s * .68, .17, .40), (s * .68, .30, 1.02), .07, .07, edge=.006)
        for q in (-.14, .02, .18):
            box("oak", (1.70, .145, .055), (0, q - .02, .47), edge=.008, rounds=1)
        for z, q in ((.76, .245), (.96, .29)):
            box("oak", (1.66, .035, .12), (0, q - .03, z), turned(-.2), edge=.006, rounds=1)
        beam("oak", (-.68, 0, .20), (.68, 0, .20), .05, .09, edge=.006)


def table_set(x, y):
    with placed((x, y, 0)):
        planks(-.72, .72, -.42, .42, .80, .055, .17, "x")
        for s in (-1, 1):
            beam("oak_dark", (s * .55, -.32, 0), (s * .55, .24, .74), .08, .08, edge=.006)
            beam("oak_dark", (s * .55, .32, 0), (s * .55, -.24, .74), .08, .08, edge=.006)
            box("oak", (.40, .34, .05), (s * 1.02, 0, .46), edge=.01, rounds=1)
            for a in (-1, 1):
                for b in (-1, 1):
                    beam("oak_dark", (s * 1.02 + a * .17, b * .14, 0), (s * 1.02 + a * .13, b * .11, .44), .045, .045, edge=.005)
        for px, py in ((-.3, .1), (.25, -.14)):
            lathe("copper", [(0, .80), (.055, .80), (.065, .93), (.058, .93), (.05, .815), (0, .815)], (px, py, 0), sides=16)
        lathe("bronze", [(0, .80), (.09, .80), (.12, .88), (.06, 1.02), (.035, 1.08), (.05, 1.12), (0, 1.12)], (.05, .12, 0), sides=18)


def rain_barrel(x, y):
    with placed((x, y, 0)):
        for s in (-1, 1):
            box("stone_cut", (.16, .7, .14), (s * .20, 0, .07), edge=.012, rounds=1)
        barrel((0, 0, .14), .38, .95)
        lathe("liquid", [(0, 1.00), (.30, 1.00)], sides=28, edge=0)
        rod("bronze", (0, -.40, .38), (0, -.50, .38), .025, 10)
        rod("bronze", (0, -.47, .38), (0, -.47, .46), .010, 6)
        bucket_at = (.62, -.15, 0)
        lathe("oak", [(0, 0), (.14, 0), (.17, .28), (.155, .28), (.13, .03), (0, .03)], bucket_at, sides=18, edge=.003)
        for z, r in ((.06, .147), (.22, .166)):
            lathe("iron_forged", [(r, z - .015), (r + .006, z), (r, z + .015)], bucket_at, sides=18)


def hand_cart(x, y):
    with placed((x, y, 0)):
        for s in (-1, 1):
            lathe("oak", [(.30, -.035), (.38, -.035), (.38, .035), (.30, .035), (.30, -.035)], (0, s * .42, .39), X90, sides=36, edge=.005)
            lathe("iron_forged", [(.38, -.028), (.395, -.028), (.395, .028), (.38, .028), (.38, -.028)], (0, s * .42, .39), X90, sides=36)
            for i in range(10):
                a = 2 * pi * i / 10
                beam("oak", (0, s * .42, .39), (.31 * math.cos(a), s * .42, .39 + .31 * math.sin(a)), .045, .035, edge=.004)
            beam("oak", (-.60, s * .30, .52), (1.20, s * .24, .62), .07, .06, edge=.006)
            box("oak", (1.10, .04, .22), (-.05, s * .34, .68), edge=.007, rounds=1)
        rod("iron_forged", (0, -.50, .39), (0, .50, .39), .028, 10)
        planks(-.60, .50, -.32, .32, .57, .04, .16, "x")
        box("oak", (.04, .70, .22), (-.58, 0, .68), edge=.007, rounds=1)
        beam("oak", (.55, .24, 0), (.55, .26, .56), .05, .05, edge=.005)
        beam("oak", (.55, -.24, 0), (.55, -.26, .56), .05, .05, edge=.005)
        sack((-.28, .05, .58), .42, .5, "linen", seed=2)
        sack((.12, -.06, .58), .38, -.3, "linen", seed=5)


# The three prizes of the season contests: seen nowhere else, so each shows brass where the others have bronze.

def champions_banner(x, y):
    """Two posts and between them a long dark cloth with a gold hem and the team's mark, under a row of gears."""
    with placed((x, y, 0)):
        for s in (-1, 1):
            post(s * .66, 0, 0, 4.7, .14, stone=.24)
            lathe("brass", [(0, 0), (.09, .02), (.05, .10), (.09, .18), (0, .34)], (s * .66, 0, 4.7), sides=12)
        rod("oak_dark", (-.72, -.05, 4.45), (.72, -.05, 4.45), .045, 14)
        low, fold = cloth(1.0, 4.36, 2.6, .55, -.09, "leather")
        for s in (-1, 1):                                # gold hems
            line = [(px, fold(px, z) - .008, z) for px, z in [(s * .46, 4.32 + (low(s * .46) + .06 - 4.32) * j / 12) for j in range(13)]]
            line += [(px, fold(px, low(px) + .06) - .008, low(px) + .06) for px in (s * .46 * (1 - i / 8) for i in range(1, 9))]
            sweep("brass", line, circle(.016, 6))
        emblem(3.25, -.095, -1)
        for i, size in enumerate((.11, .17, .11)):
            gear("brass", 14, size - .02, size, ((i - 1) * .34, -.05, 4.66), X90, spokes=5, bore=.02)


def laurel_arch(x, y):
    """A round arch of cut stone wound with leaves, wide enough to walk through, with a brass gear at its crown."""
    with placed((x, y, 0)):
        for s in (-1, 1):
            box("stone_cut", (.62, .80, .30), (s * 2.14, 0, .15), edge=.03)
            box("stone_cut", (.44, .60, 2.5), (s * 2.14, 0, 1.55), edge=.025)
            box("stone_cut", (.56, .74, .18), (s * 2.14, 0, 2.89), edge=.02)
        arc = [(2.14 * math.cos(pi * i / 24), 0, 2.95 + 1.45 * math.sin(pi * i / 24)) for i in range(25)]
        sweep("stone_cut", arc, [(-.18, -.26), (.18, -.26), (.18, .26), (-.18, .26)])
        for n, (px, _, pz) in enumerate(arc[1:-1]):
            leaves(px, -.24, pz + .06, .19, 70, n)
            leaves(px, .24, pz + .06, .19, 70, n + 40)
        gear("brass", 24, .30, .36, (0, -.34, 4.38), X90, spokes=8, bore=.06, hub=.11)


def victory_column(x, y):
    """A tall eight-sided column on three steps, ringed with leaves in brass, a great gear and a point at its head."""
    with placed((x, y, 0)):
        for n, wide in enumerate((1.08, .86, .64)):
            lathe("stone_cut", [(0, n * .22), (wide, n * .22), (wide, n * .22 + .22), (0, n * .22 + .22)], sides=8, edge=.02)
        lathe("stone_cut", [(0, .66), (.46, .66), (.40, 1.20), (.34, 1.30), (.26, 5.80), (.34, 5.95), (.46, 6.10), (.46, 6.30), (0, 6.30)], sides=8, edge=.016)
        for z, r in ((1.55, .34), (3.5, .30), (5.45, .27)):
            lathe("brass", [(r, z - .07), (r + .06, z), (r, z + .07)], sides=32)
        lathe("brass", [(0, 6.30), (.24, 6.30), (.10, 6.55), (.07, 6.75), (0, 6.75)], sides=16)
        gear("brass", 32, .48, .56, (0, 0, 7.00), X90, spokes=8, bore=.07, hub=.14)
        lathe("brass", [(0, 7.45), (.07, 7.47), (0, 7.60)], sides=12)


def make():
    for f, x in zip((banner, pennants, weather_vane, sundial), (-4.8, -1.9, 1.3, 3.8)):
        f(x, 3.6)
    for f, x in zip((rail_fence, iron_railing, hedge, vine_trellis, flower_box), (-5.2, -2.6, .1, 2.7, 4.9)):
        f(x, .7)
    for f, x in zip((bench, table_set, rain_barrel, hand_cart), (-4.0, -1.2, 1.6, 4.0)):
        f(x, -2.3)
