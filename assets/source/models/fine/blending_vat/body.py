"""Blending vat, 7 x 9 x 7 m. x east, y north, z up. A great copper vat over a brick fire, in a frame of braced oak under
a tall pointed cap of copper. Two belts from the south run into brick feed houses, from which copper trunks carry the
ingredients up into the vat. The vapour turns a wheel of copper vanes under the cap. At the front a filling stand: five
cocks over a shelf of flasks, fed from the vat, with a pointer beside the vat's window that shows how much is ready.
A stack at the back draws the fire."""
import math
import random

from mathutils import Vector as V

from parts.house import *
from parts.machine import belt_in, bent

CY = .25                    # middle of the vat, north
PX, P0, P1 = 2.62, -1.85, 2.35       # the four posts
TOP = 6.75                  # head of the posts
ROOF = 2.62                 # half width of the cap's eaves
EAVE = 7.02
# the vat: (radius, height) from its foot to the rim, then the lid
BODY = [(0, 1.42), (1.45, 1.42), (1.75, 1.62), (1.93, 2.20), (1.98, 2.85), (1.92, 3.50), (1.74, 4.25), (1.70, 4.42),
        (1.79, 4.46), (1.79, 4.56), (1.66, 4.62)]
LID = [(1.66, 4.62), (1.48, 4.98), (1.08, 5.36), (.50, 5.62), (.42, 5.64), (.40, 5.92), (.50, 5.95), (.50, 6.04), (0, 6.04)]


def radius(z):
    for (r0, z0), (r1, z1) in zip(BODY[1:], BODY[2:]):
        if z0 <= z <= z1:
            return r0 + (r1 - r0) * (z - z0) / (z1 - z0)
    return BODY[-1][0]


def on_vat(a, z, out=0.0):
    """A point on the vat's skin; a in degrees from east."""
    r = radius(z) + out
    return V((r * math.cos(math.radians(a)), CY + r * math.sin(math.radians(a)), z))


def vat():
    lathe("copper", BODY + LID[1:], (0, CY, 0), sides=48)
    for z, high, lay in ((1.66, .11, "iron_forged"), (2.50, .10, "bronze"), (3.62, .10, "bronze"), (4.30, .09, "iron_forged")):
        r0, r1 = radius(z - high / 2) + .022, radius(z + high / 2) + .022
        lathe(lay, [(r0 - .03, z - high / 2), (r0, z - high / 2), (r1, z + high / 2), (r1 - .03, z + high / 2)], (0, CY, 0), sides=48, edge=.004)
        for i in range(40):
            a = 360 * (i + .5) / 40
            rivet(on_vat(a, z, .022), towards((math.cos(math.radians(a)), math.sin(math.radians(a)), 0)), .022, "bronze")
    # the seams of the sheets
    for i in range(10):
        a = 36 * i + 9
        coarse(sweep("copper", [on_vat(a, 1.72 + (4.22 - 1.72) * k / 10, .006) for k in range(11)], .022, round_=2))
        for k in range(16):
            z = 1.80 + .15 * k
            rivet(on_vat(a, z, .028), towards((math.cos(math.radians(a)), math.sin(math.radians(a)), 0)), .014, "copper")
    for i in range(8):          # the lid's ribs
        a = math.tau * i / 8 + .2
        coarse(sweep("bronze", [(r * math.cos(a) * 1.008, CY + r * math.sin(a) * 1.008, z + .012) for r, z in LID[:4]], .030, round_=2))
    # the hatch on the lid, to the front
    with placed((0, CY - 1.08, 5.24), turned(.72, 0, 0)):
        lathe("iron_forged", [(0, 0), (.40, 0), (.40, .16), (.34, .18), (0, .18)], sides=20, edge=.008)
        lathe("bronze", [(0, .18), (.31, .18), (.28, .24), (0, .26)], sides=20)
        sweep("iron_forged", [(-.14, 0, .25), (-.12, 0, .34), (.12, 0, .34), (.14, 0, .25)], .022)
    # the window: the brew behind green glass
    with placed((0, CY - radius(3.05) - .01, 3.05), X90):
        tube("bronze", (0, 0, -.05), (0, 0, .09), .52, .40, 32, .008)
        lathe("glass_green", [(.41, .03), (.33, .085), (.20, .115), (0, .128)], sides=32)
        for i in range(10):
            a = math.tau * i / 10
            rivet((.46 * math.cos(a), .46 * math.sin(a), .09), None, .026)
        beam("bronze", (-.40, 0, .12), (.40, 0, .12), .035, .025, edge=.003)
        beam("bronze", (0, -.40, .12), (0, .40, .12), .035, .025, edge=.003)


def gauge():
    """A bronze scale that stands off the vat beside its window, and the pointer."""
    x, y = -1.02, CY - 1.98
    box("oak_dark", (.26, .06, 1.90), (x, y + .03, 3.06), edge=.01)
    for z in (2.30, 3.70):
        beam("iron_forged", (x, y + .05, z), (x * .93, y + .42, z), .05, .03, edge=.004)
    box("bronze", (.17, .02, 1.72), (x, y - .01, 3.06), edge=.004)
    for i in range(13):
        box("iron_forged", (.12 if i % 4 == 0 else .07, .008, .016), (x - .02, y - .023, 2.32 + i * .12), edge=0)
    rod("iron_forged", (x + .105, y - .04, 2.22), (x + .105, y - .04, 3.90), .012, 8)
    for z in (2.22, 3.90):
        lathe("iron_forged", [(0, -.03), (.03, 0), (0, .03)], (x + .105, y - .04, z), sides=8)
    with moving("pointer", (x, y - .05, 2.32), motion="level", axis="z", rise=1.44):
        plate("iron_forged", [(-.12, 0), (.05, .07), (.13, .045), (.13, -.045), (.05, -.07)], .022, (0, 0, 0), X90, edge=.004)
        lathe("bronze", [(0, -.035), (.035, -.02), (.035, .02), (0, .035)], (.105, .01, 0), sides=10)


def furnace():
    R, spin = 1.95, turned(0, 0, pi / 8)
    lathe("brick_laid", [(0, 0), (R, 0), (R, 1.30), (0, 1.30)], (0, CY, 0), spin, sides=8, edge=.012)
    lathe("iron_forged", [(R - .03, .02), (R + .03, .02), (R + .03, .16), (R - .03, .16)], (0, CY, 0), spin, sides=8, edge=.008)
    lathe("iron_forged", [(R - .06, 1.20), (R + .04, 1.20), (R + .04, 1.36), (1.66, 1.45), (1.66, 1.30)], (0, CY, 0), spin, sides=8, edge=.008)
    for i in range(8):
        a = math.tau * i / 8 + pi / 8
        x, y = (R + .012) * math.cos(a), CY + (R + .012) * math.sin(a)
        rod("iron_forged", (x, y, .02), (x, y, 1.30), .045, 8)
        nut((x * 1.02, CY + (y - CY) * 1.02, .70), towards((math.cos(a), math.sin(a), 0)), .06)
    # fire doors on the free faces, the glow behind their bars
    for a in (-90, 180, 0):
        face = R * math.cos(pi / 8)
        with placed((0, CY, 0), turned(0, 0, math.radians(a + 90))):
            y = -face - .012
            hole = [(-.38, .26), (.38, .26)] + [(u, z) for u, z in pointed(.76, .62, 8)[::-1]]
            plate("fire", flat(hole), .012, (0, y, 0), X90, edge=0)
            pointed_frame("iron_forged", .76, .36, .11, .09, (0, y - .01, .26), X90, sharp=1.0, edge=.008)
            box("iron_forged", (1.08, .16, .08), (0, y - .02, .22), edge=.01)
            for u in (-.25, -.125, 0, .125, .25):
                rod("iron_forged", (u, y - .035, .26), (u, y - .035, 1.08 - abs(u) * .9), .018, 8)
            beam("iron_forged", (-.40, y - .05, .58), (.40, y - .05, .58), .03, .06, edge=.004)
            for s in (-1, 1):
                for z in (.34, .76):
                    rivet((s * .435, y - .055, z), towards((0, -1, 0)), .024, "bronze")


def feed_house(x, n):
    """A small brick house over the belt's end; the goods go in at the arch and up the trunk."""
    y0, y1, w, high = -2.43, -1.55, .98, 1.72
    hole = flat([(-.44, .62), (.44, .62)] + [(u, z) for u, z in pointed(.88, 1.10, 8)[::-1]])
    with placed((x, 0, 0)):
        plate("brick_laid", [(-w / 2, 0), (w / 2, 0), (w / 2, high), (-w / 2, high)], .10, (0, y0 + .05, 0), X90, holes=(hole,), edge=.008)
        for s in (-1, 1):
            box("brick_laid", (.10, y1 - y0 - .10, high), (s * (w / 2 - .05), (y0 + y1) / 2 + .05, high / 2), edge=.008)
            box("iron_forged", (.06, .06, high), (s * w / 2, y0, high / 2), edge=.008)
        box("brick_laid", (w - .2, .10, high), (0, y1 - .05, high / 2), edge=.006)
        box("oak_dark", (w - .2, y1 - y0 - .2, .08), (0, (y0 + y1) / 2 + .03, .56), edge=.004)
        pointed_frame("iron_forged", .88, .48, .07, .12, (0, y0, .62), X90, sharp=1.0, edge=.006)
        box("oak_dark", (w + .08, y1 - y0 + .06, .11), (0, (y0 + y1) / 2, high + .05), edge=.018)
        # the copper hood
        cy = (y0 + y1) / 2
        lathe("copper", [(0, high + .10), (.66, high + .10), (.62, high + .17), (.34, high + .40), (.24, high + .55), (.24, high + .62), (0, high + .62)],
              (0, cy, 0), turned(0, 0, pi / 4), sides=4, edge=.01)
        lathe("bronze", [(0, high + .56), (.29, high + .56), (.29, high + .68), (0, high + .68)], (0, cy, 0), sides=20, edge=.006)
    s = 1 if x > 0 else -1
    # the trunk up into the vat
    a, d = V((x, (y0 + y1) / 2, high + .66)), on_vat(-90 + s * 47, 4.02, -.08)
    path = bent([a, V((x, a.y, 3.55)), V((x * .86, -1.62, 4.05)), d], .35, 8)
    sweep("copper", path, .22, round_=4)
    for k in (1, len(path) // 2, len(path) - 3):
        way = (path[k + 1] - path[k]).normalized()
        tube("bronze", path[k], path[k] + way * .09, .27, .20, 20, .006)
    way = (path[-1] - path[-2]).normalized()
    tube("bronze", d - way * .12, d, .33, .20, 20, .008)
    mark(f"port_belt_in_{n}", (x, -3.5, 1.0))
    mark(f"way_in_{n}_1", (x, -2.40, 1.0))
    mark(f"way_in_{n}_2", (x, -2.05, 1.0))


def flask(x, y, z, big=1.0):
    with placed((x, y, z)):
        lathe("glass_green", [(0, 0), (.075 * big, 0), (.125 * big, .05 * big), (.135 * big, .11 * big), (.11 * big, .18 * big),
                                                     (.048 * big, .225 * big), (.042 * big, .30 * big), (0, .30 * big)], sides=16)
        lathe("bronze", [(.043 * big, .285 * big), (.058 * big, .29 * big), (.058 * big, .312 * big), (0, .315 * big)], sides=12)
        lathe("leather", [(0, .312 * big), (.032 * big, .312 * big), (.038 * big, .36 * big), (0, .365 * big)], sides=10)


def stand_front():
    """The filling stand: a copper pipe from the vat, five cocks, flasks on the shelf under them and in a rack below."""
    y = -2.52
    supply = bent([on_vat(-90, 2.05, -.05), V((0, -2.22, 1.98)), V((0, y, 1.80)), V((0, y, 1.52))], .16, 8)
    sweep("copper", supply, .085, round_=4)
    tube("bronze", supply[0] + V((0, -.02, 0)), supply[0] + V((0, -.12, 0)), .15, .08, 20, .006)
    rod("copper", (-1.16, y, 1.50), (1.16, y, 1.50), .075, 20)
    for x in (-1.16, -.0, 1.16):
        tube("bronze", (x - .045, y, 1.50), (x + .045, y, 1.50), .105, .07, 20, .006)
    for i in range(5):
        x = -.88 + .44 * i
        rod("bronze", (x, y, 1.48), (x, y - .09, 1.38), .028, 10)
        rod("bronze", (x, y - .09, 1.40), (x, y - .09, 1.28), .022, 10)
        rod("iron_forged", (x, y - .045, 1.43), (x, y - .075, 1.50), .012, 8)
        beam("iron_forged", (x - .05, y - .085, 1.52), (x + .05, y - .085, 1.52), .022, .018, edge=.004)
        flask(x, y - .09, .85)
        flask(x + .01, y - .04, .36, .95)
    for z, deep in ((.82, .42), (.32, .46)):
        box("oak_dark", (2.42, deep, .06), (0, y - .05, z), edge=.012, grain=0)
        beam("iron_forged", (-1.20, y - .05 - deep / 2 - .008, z + .085), (1.20, y - .05 - deep / 2 - .008, z + .085), .014, .025, edge=.003)
    for x in (-1.20, 1.20):
        box("oak", (.09, .11, 1.50), (x, y + .02, .75), edge=.014)
        box("oak_dark", (.16, .52, .08), (x, y - .03, .04), edge=.014)
        brace((x - math.copysign(.045, x), y - .05, .80), (-math.copysign(1, x), 0), .42, .36, .055, .045)


def frame():
    for x in (-PX, PX):
        for y in (P0, P1):
            post(x, y, 0, TOP, .28, stone=0, surface="oak_dark")
            box("brick_laid", (.46, .46, .22), (x, y, .11), edge=.025)
            for z in (1.9, 4.6):
                band_(x, y, z)
    for y in (P0, P1):
        tie("oak_dark", (-PX - .28, y, TOP + .10), (PX + .28, y, TOP + .10), .22, .22)
        for s in (-1, 1):       # a great pointed arch from either post
            brace((s * (PX - .14), y, TOP), (-s, 0), PX - .14, 1.75, .17, .12)
    for x in (-PX, PX):
        tie("oak_dark", (x, P0 - .28, TOP + .10), (x, P1 + .28, TOP + .10), .22, .22)
        for s, y in ((1, P0), (-1, P1)):
            brace((x, y + s * .14, TOP), (0, s), (P1 - P0) / 2 - .14, 1.55, .16, .11)
            brace((x, y + s * .14, 4.46), (0, s), .85, .95, .12, .09)
        tie("oak_dark", (x, P0, 4.55), (x, P1, 4.55), .14, .17)
    tie("oak_dark", (-PX, P1, 4.55), (PX, P1, 4.55), .14, .17)
    for s in (-1, 1):
        brace((s * (PX - .14), P1, 4.46), (-s, 0), .85, .95, .12, .09)
    # the beam that holds the wheel's upper bearing
    tie("oak_dark", (-PX, CY, TOP + .26), (PX, CY, TOP + .26), .18, .18)
    for s in (-1, 1):
        brace((s * (PX - .11), CY, TOP + .17), (-s, 0), .70, .70, .10, .08)


def band_(x, y, z):
    box("iron_forged", (.30, .30, .07), (x, y, z), edge=.006)
    for s in (-1, 1):
        bolt((x + s * .152, y, z), towards((s, 0, 0)), .035)
        bolt((x, y + s * .152, z), towards((0, s, 0)), .035)


def wheel():
    """The vapour wheel over the lid: eight copper vanes on an iron wheel."""
    rod("iron_forged", (0, CY, 6.0), (0, CY, 6.10), .16, 20)
    with moving("vapour_wheel", (0, CY, 6.45), spin="z", ratio=.5):
        rod("iron_forged", (0, 0, -.38), (0, 0, .50), .06, 16)
        lathe("bronze", [(0, -.12), (.17, -.12), (.20, -.05), (.20, .05), (.17, .12), (0, .12)], sides=24)
        for r in (.55, 1.28):
            tube("iron_forged", (0, 0, -.025), (0, 0, .025), r + .03, r - .03, 48, .004)
        for i in range(8):
            with placed(turn=turned(0, 0, math.tau * i / 8)):
                beam("iron_forged", (.15, 0, 0), (1.30, 0, 0), .045, .03, edge=.004)
                with placed((.93, 0, .04), turned(.62, 0, 0)):
                    plate("copper", [(-.32, -.11), (.32, -.20), (.40, 0), (.32, .20), (-.32, .11)], .016, edge=.004)
                    for u in (-.22, .1):
                        rivet((u, 0, .009), None, .018, "bronze")
    tube("bronze", (0, CY, TOP + .05), (0, CY, TOP + .17), .14, .065, 20, .006)
    mark("steam_1", (0, CY, 6.6), size=1.5)


def roof():
    r = ROOF * math.sqrt(2)
    rows = [(1.0, EAVE), (.93, EAVE + .10), (.66, EAVE + .48), (.40, EAVE + .98), (.17, EAVE + 1.45), (.05, EAVE + 1.72), (0, EAVE + 1.74)]
    lathe("copper", [(r * k, z) for k, z in rows], (0, CY, 0), turned(0, 0, pi / 4), sides=4, edge=0)
    lathe("oak_dark", [(r * k * .985, z - .045) for k, z in rows[::-1]], (0, CY, 0), turned(0, 0, pi / 4), sides=4, edge=0)
    corner = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
    for (ax, ay), (bx, by) in zip(corner, corner[1:] + corner[:1]):
        # the hip roll
        coarse(sweep("bronze", [(ax * ROOF * k, CY + ay * ROOF * k, z + .02) for k, z in rows[:-1]], .055, round_=3))
        lathe("bronze", [(0, -.04), (.09, .02), (.05, .09), (.02, .12), (0, .22)], (ax * ROOF, CY + ay * ROOF, EAVE), sides=10)
        # the eave beam of copper, drops under it, and standing seams up the sheet
        a, b = V((ax * ROOF, CY + ay * ROOF, EAVE)), V((bx * ROOF, CY + by * ROOF, EAVE))
        beam("copper", a, b, .07, .11, edge=.012)
        for i in range(1, 16):
            p = a.lerp(b, i / 16)
            lathe("bronze", [(0, -.17), (.03, -.11), (.012, -.07), (.02, -.045), (0, -.045)], p, sides=8)
        for i in range(1, 8):
            t = i / 8
            u = abs(2 * t - 1)          # a seam ends where it meets the hip
            line = []
            for k, z in rows[:-1]:
                if k < u:
                    break
                if ay == by:            # a face that looks south or north
                    line.append((a.lerp(b, t).x, CY + ay * ROOF * k, z + .012))
                else:
                    line.append((ax * ROOF * k, a.lerp(b, t).y, z + .012))
            if len(line) > 1:
                coarse(sweep("copper", line, .022, round_=1))
    lathe("bronze", [(0, EAVE + 1.66), (.20, EAVE + 1.68), (.11, EAVE + 1.76), (.06, EAVE + 1.82), (.12, EAVE + 1.88), (.05, EAVE + 1.94), (.015, EAVE + 1.98), (0, 9.0)], (0, CY, 0), sides=12)


def stack():
    x, y = 1.55, 3.14
    box("brick_laid", (.72, .66, 1.30), (x, y, .65), edge=.012)
    box("iron_forged", (.78, .70, .09), (x, y, 1.34), edge=.01)
    box("brick_laid", (.52, .52, 7.35), (x, y, 5.02), edge=.012)
    for z in (2.6, 4.2, 5.8, 7.4):
        box("iron_forged", (.56, .56, .07), (x, y, z), edge=.008)
    box("brick_laid", (.66, .66, .20), (x, y, 8.76), edge=.02)
    lathe("copper", [(.22, 8.86), (.28, 8.86), (.21, 8.99), (.17, 8.99), (.19, 8.90)], (x, y, 0), sides=16)
    # the flue from the furnace
    box("brick_laid", (.55, 1.25, .62), (x - .30, 2.35, .62), turned(0, 0, -.42), edge=.012)
    mark("smoke_1", (x, y, 9.0))


def ladder():
    """Up the west side to the rim."""
    a, b = V((-2.95, .55, 0)), V((-1.92, .55, 4.55))
    for s in (-1, 1):
        beam("oak", a + V((0, s * .26, 0)), b + V((0, s * .26, .45)) + (b - a).normalized() * .1, .06, .10, edge=.012)
    for i in range(1, 16):
        p = a.lerp(b, i / 15.4)
        rod("oak_dark", p + V((0, -.26, 0)), p + V((0, .26, 0)), .027, 8)
    beam("iron_forged", b + V((0, -.30, -.05)), b + V((0, .30, -.05)), .04, .05, edge=.006)


def things():
    for x, y in ((-2.55, 3.02), (-1.85, 3.05)):
        barrel((x, y, 0), .30, .80)
    barrel((-2.2, 3.0, .80), .26, .66)
    for x, y, z, t in ((3.0, .5, 0, .1), (3.02, 1.15, 0, -.15), (3.0, .82, .42, .4)):
        crate((x, y, z), (.55, .48, .40), t, seed=int(y * 10))
    # a long paddle that leans on a post
    rod("oak", (2.95, -1.45, 0), (2.70, -1.80, 2.5), .035, 10)
    plate("oak_dark", [(-.14, 0), (.14, 0), (.11, .55), (0, .66), (-.11, .55)], .04, (2.955, -1.443, 0), turned(0, 0, -.62) @ X90, edge=.01)


def belt(n, x):
    belt_in(f"belt_in_{n}", x, -3.5, 1.05, surface="oak_dark", trestle=False)
    for q in (-1, 1):                                       # two posts of our own under the belt
        box("oak_dark", (.065, .085, .84), (x + q * .365, -3.34, .42), edge=.01)
        box("brick_laid", (.15, .19, .07), (x + q * .365, -3.34, .035), edge=.014)
        brace((x + q * .33, -3.34, .60), (-q, 0), .32, .30, .05, .045, "oak_dark")
    box("oak_dark", (.80, .09, .08), (x, -3.34, .63), edge=.01)


def make():
    furnace()
    vat()
    gauge()
    feed_house(-2.0, 1)
    feed_house(2.0, 2)
    stand_front()
    frame()
    wheel()
    roof()
    stack()
    ladder()
    things()
    belt(1, -2.0)
    belt(2, 2.0)
    mark("fire_1", (0, CY - 1.85, .55))
