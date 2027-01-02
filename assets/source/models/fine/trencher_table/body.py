"""Trencher table, 2 x 2 x 2 m. x east, y north, z up. A belt brings food and drink from the south to a little slide onto a
heavy trestle table with a bench at either side. At the back two oak posts carry a shelf of jugs under a narrow pointed hood
of shingles, with a lantern, sausages and herbs. On a low stand in the corner lies a tapped barrel."""
import math
import random

from mathutils import Vector as V

from parts.house import *
from parts.machine import belt_in

TOP = .84                   # the table's surface
HALF, Y0, Y1 = .58, -.30, .56


def table():
    for i in range(4):
        w = 2 * HALF / 4
        box("oak", (w - .004, Y1 - Y0, .06), (-HALF + w * (i + .5), (Y0 + Y1) / 2, TOP - .03), edge=.008, grain=1)
    for y in (Y0 + .16, Y1 - .14):
        # an end frame: a board pierced with a pointed arch, on a long foot
        outer = [(-.40, .06), (.40, .06), (.34, .20), (.30, .50), (.42, TOP - .06), (-.42, TOP - .06), (-.30, .50), (-.34, .20)]
        hole = flat([(-.15, .06 + .09), (.15, .15)] + [(x, z) for x, z in pointed(.30, .34, 8)[::-1]])
        plate("oak_dark", outer, .07, (0, y, 0), X90, holes=(hole,), edge=.007)
        box("oak_dark", (.98, .11, .07), (0, y, .035), edge=.014)
        box("oak_dark", (.96, .10, .06), (0, y, TOP - .09), edge=.012)
        for x in (-.34, .34):
            peg((x, y - .035, TOP - .09), (0, -1, 0), .016)
        for x in (-.36, .36):
            bolt((x, y - .036, .10), towards((0, -1, 0)), .028)
    beam("oak", (0, Y0 + .05, .30), (0, Y1 - .03, .30), .06, .10, edge=.008)     # the stretcher, wedged outside
    for y in (Y0 + .08, Y1 - .06):
        box("oak_dark", (.03, .025, .17), (0, y, .30), edge=.005)
    for y in (Y0 + .012, Y1 - .012):        # iron straps round the top
        box("iron_forged", (2 * HALF + .012, .035, .068), (0, y, TOP - .031), edge=.002)
        for x in (-.50, -.29, 0, .29, .50):
            rivet((x, y - math.copysign(0, 1), TOP + .003), None, .009)


def benches():
    for s in (-1, 1):
        x = s * .82
        box("oak", (.27, 1.06, .055), (x, .13, .46), edge=.012, grain=1)
        for y in (-.27, .53):
            plate("oak_dark", flat([(-.12, 0), (-.045, 0)] + [(q, z) for q, z in pointed(.09, .10, 6)] + [(.045, 0), (.12, 0), (.09, .433), (-.09, .433)]),
                  .05, (x, y, 0), X90, edge=.006)
            for q in (-.05, .05):
                peg((x + q, y, .4875), (0, 0, 1), .013)
        beam("oak_dark", (x, -.27, .30), (x, .53, .30), .035, .065, edge=.005)


def slide():
    """From the belt's nose down onto the table."""
    a, b = V((0, -.405, .965)), V((0, -.20, TOP + .012))
    beam("oak", a, b, .56, .022, edge=.003)
    for s in (-1, 1):
        beam("oak_dark", a + V((s * .30, 0, .035)), b + V((s * .30, 0, .035)), .035, .095, edge=.006)
        rivet((s * .319, -.30, .935), towards((s, 0, 0)), .012)


# ------------------------------------------------------------------------------------------------ food and drink

def loaf(x, y, z, r=.10, turn=0.0, long=1.0):
    with placed((x, y, z), turned(0, 0, turn)):
        body = lathe("rope", [(0, 0), (r * .86, 0), (r, r * .22), (r * .90, r * .52), (r * .60, r * .74), (r * .25, r * .84), (0, r * .86)], sides=20)
        body.scale = (long, 1, 1)
        for k in (-1, 0, 1):
            beam("leather", (k * r * .36 * long - r * .12, -r * .45, r * .75 - abs(k) * r * .10), (k * r * .36 * long + r * .12, r * .45, r * .75 - abs(k) * r * .10),
                 r * .09, r * .09, edge=.002)


def jug(x, y, z, high=.26, turn=0.0):
    k = high / .26
    with placed((x, y, z), turned(0, 0, turn)):
        lathe("tile_clay", [(0, 0), (.060 * k, 0), (.064 * k, .012 * k), (.092 * k, .085 * k), (.082 * k, .150 * k), (.046 * k, .200 * k),
                            (.044 * k, .230 * k), (.058 * k, .260 * k), (.046 * k, .258 * k), (.034 * k, .226 * k), (.0, .222 * k)], sides=20)
        sweep("tile_clay", [(.045 * k + .075 * k * math.sin(pi * t), 0, (.225 - .14 * t) * k) for t in (i / 10 for i in range(11))], .013 * k)
        tube("iron_forged", (0, 0, .150 * k), (0, 0, .166 * k), .083 * k, .074 * k, 20)


def tankard(x, y, z, turn=0.0):
    with placed((x, y, z), turned(0, 0, turn)):
        lathe("oak_dark", [(0, 0), (.052, 0), (.046, .115), (.037, .115), (.037, .02), (0, .02)], sides=14)
        for h in (.018, .085):
            lathe("iron_forged", [(.050, h), (.0535, h), (.0525, h + .015), (.049, h + .015)], sides=14)
        sweep("iron_forged", [(.048 + .035 * math.sin(pi * i / 8), 0, .095 - .065 * i / 8) for i in range(9)], .007)
        lathe("leather", [(0, .098), (.038, .098)], sides=14)          # the drink


def trencher(x, y, turn=0.0):
    with placed((x, y, TOP), turned(0, 0, turn)):
        plate("oak", [(-.12, -.07), (-.09, -.10), (.09, -.10), (.12, -.07), (.12, .07), (.09, .10), (-.09, .10), (-.12, .07)], .022, (0, 0, .011), edge=.005)
        lathe("oak_dark", [(0, .022), (.05, .022), (.058, .03), (.044, .026), (0, .024)], sides=14)


def apple(p):
    lathe("tile_clay", [(0, .004), (.022, 0), (.037, .022), (.035, .048), (.016, .062), (0, .056)], p, turned(0, 0, p[0] * 9), sides=12)
    rod("oak_dark", (p[0], p[1], p[2] + .055), (p[0] + .006, p[1], p[2] + .078), .003, 6, edge=0)


def meal():
    d = random.Random(5)
    # a cloth down the middle that hangs over both ends
    box("linen", (.34, Y1 - Y0 - .10, .006), (0, (Y0 + Y1) / 2 + .06, TOP + .003), edge=.002)
    box("linen", (.34, .006, .13), (0, Y1 + .016, TOP - .06), edge=.002)
    box("linen", (.34, .06, .006), (0, Y1 - .005, TOP + .004), edge=.002)
    for x, y, t in ((-.40, -.14, .1), (.40, -.12, -.15), (-.41, .20, -.08), (.41, .22, .12)):
        trencher(x, y, t)
    loaf(-.40, -.14, TOP + .022, .085, .5)
    loaf(.40, -.12, TOP + .022, .07, -.3, 1.45)
    loaf(-.05, .02, TOP + .006, .125, .2, 1.3)
    loaf(.15, -.12, TOP + .006, .075, 1.9, 1.4)
    for x, y, t in ((-.24, -.17, 2.6), (.24, .06, -.4), (-.47, .37, 3.6), (.50, .36, .6)):
        tankard(x, y, TOP, t)
    jug(-.19, .30, TOP + .006, .30, 2.6)
    # a ham on its trencher, the bone sticking out
    ham = lathe("leather", [(0, 0), (.05, .01), (.092, .06), (.095, .11), (.068, .17), (.030, .215), (.022, .235), (0, .24)], (-.49, .20, TOP + .10), turned(0, pi / 2 - .1, -.2), sides=18)
    rod("linen", (-.29, .16, TOP + .12), (-.21, .145, TOP + .13), .016, 10)
    lathe("linen", [(0, -.022), (.024, -.012), (.024, .012), (0, .022)], (-.205, .144, TOP + .131), Y90, sides=10)
    # a wheel of cheese with a wedge cut out, and the wedge beside it
    cx, cy = .22, .32
    lathe("tile_clay", [(0, 0), (.125, 0), (.140, .02), (.140, .075), (.125, .095), (0, .095)], (cx, cy, TOP + .006), sides=24, start=.5, end=2 * pi - .35)
    for a in (.5, -.35):
        face = [V((cx, cy, TOP + .006)), V((cx + .14 * math.cos(a), cy + .14 * math.sin(a), TOP + .006)),
                V((cx + .14 * math.cos(a), cy + .14 * math.sin(a), TOP + .101)), V((cx, cy, TOP + .101))]
        sheet("linen", face, [(0, 1, 2, 3), (3, 2, 1, 0)])
    plate("linen", [(.0, .0)] + [(.128 * math.cos(a), .128 * math.sin(a)) for a in (.5 + (2 * pi - .85) * i / 20 for i in range(21))], .006, (cx, cy, TOP + .103), edge=0)
    plate("linen", [(0, 0), (.14, -.045), (.14, .045)], .085, (cx + .17, cy - .05, TOP + .049), turned(0, 0, -.6), edge=.006)
    beam("iron_forged", (.37, .13, TOP + .03), (.52, .17, TOP + .026), .034, .004, edge=.001)
    beam("oak_dark", (.29, .109, TOP + .03), (.37, .13, TOP + .03), .024, .018, edge=.004)
    # a bowl of apples
    lathe("oak_dark", [(0, 0), (.07, 0), (.135, .07), (.122, .072), (.064, .018), (0, .018)], (.36, .43, TOP), sides=24)
    for dx, dy, dz in ((-.055, -.02, .018), (.03, -.055, .022), (.06, .03, .022), (-.025, .055, .02), (.0, .0, .058)):
        apple((.36 + dx, .43 + dy, TOP + dz))
    for _ in range(90):                                        # crumbs
        p = V((d.uniform(-.5, .5), d.uniform(-.24, .5), TOP + .007))
        coarse(lathe("rope", [(0, -.002), (.007, 0), (0, .006)], p, sides=4))


def back():
    """The posts, the shelf and the pointed hood over it."""
    y, x = .80, .89
    for s in (-1, 1):
        post(s * x, y, 0, 1.64, .11, stone=0)
        box("oak_dark", (.19, .19, .08), (s * x, y, .04), edge=.02)
        brace((s * (x - .055), y, 1.55), (-s, 0), .80, .42, .06, .05)
        brace((s * x, y - .055, 1.55), (0, -1), .22, .30, .06, .05)
        beam("oak_dark", (s * x, .56, 1.60), (s * x, .98, 1.60), .08, .09, edge=.01)
    tie("oak_dark", (-.98, y, 1.60), (.98, y, 1.60), .10, .10)
    # the shelf with its rail
    box("oak", (1.67, .22, .035), (0, y - .02, 1.17), edge=.006, grain=0)
    beam("iron_forged", (-x, y - .12, 1.235), (x, y - .12, 1.235), .012, .018, edge=.002)
    for s in (-1, 1):
        bracket("iron_forged", .17, .20, .022, .016, (s * .72, y - .055, 1.155), turned(0, 0, -pi / 2) @ X90)
    jug(-.56, y - .01, 1.188, .25, 2.2)
    jug(-.33, y + .01, 1.188, .19, 1.4)
    jug(.60, y, 1.188, .22, .5)
    for i, xx in enumerate((-.10, .03, .16)):
        tankard(xx, y, 1.188, 4.0 + i * .4)
    loaf(.37, y - .01, 1.188, .085, .3, 1.25)
    # the hood: a ridge along x, three rows of pointed shingles on either side
    ridge, eave, half = 1.925, 1.66, .22
    d = random.Random(8)
    for s in (-1, 1):
        for row in range(3):
            t0, t1 = row / 3, min(1.0, (row + 1.35) / 3)
            n = 13
            for i in range(n):
                a, b = -1.0 + 2.0 * i / n + .003, -1.0 + 2.0 * (i + 1) / n - .003
                lo = V((0, y + s * half * (1 - t0), eave + (ridge - eave) * t0 + .012))
                hi = V((0, y + s * half * (1 - t1), eave + (ridge - eave) * t1))
                m, point = (a + b) / 2, lo + (lo - hi).normalized() * .045
                pts = [V((a, lo.y, lo.z)), V((m, point.y, point.z + d.uniform(-.004, .004))), V((b, lo.y, lo.z)), V((b, hi.y, hi.z)), V((a, hi.y, hi.z))]
                face = (0, 1, 2, 3, 4) if s < 0 else (4, 3, 2, 1, 0)
                sheet("oak_dark", pts, [face])
        sheet("oak", [V((-.99, y + s * (half - .01), eave - .004)), V((.99, y + s * (half - .01), eave - .004)), V((.99, y, ridge - .02)), V((-.99, y, ridge - .02))],
              [(3, 2, 1, 0) if s < 0 else (0, 1, 2, 3)])
    beam("iron_forged", (-1.0, y, ridge + .012), (1.0, y, ridge + .012), .045, .035, edge=.008)
    for s in (-1, 1):
        plate("oak_dark", [(-half - .03, eave - .02), (0, eave + .04), (half + .03, eave - .02), (0, ridge + .02)], .035, (s * .985, y, 0),
              turned(0, 0, pi / 2) @ X90, edge=.006)
        lathe("iron_forged", [(.020, 0), (.011, .014), (.024, .03), (0, .05)], (s * .975, y, ridge + .018), sides=10)
    # what hangs from the beam
    rod("iron_forged", (-.80, y - .14, 1.53), (.80, y - .14, 1.53), .008, 8)
    for s in (-1, 1):
        rod("iron_forged", (s * .78, y - .14, 1.53), (s * .78, y - .03, 1.60), .007, 8)
    for xx in (-.64, -.55, -.46):
        rod("rope", (xx, y - .14, 1.53), (xx, y - .14, 1.45), .004, 6)
        sweep("leather", [(xx + .012 * math.sin(pi * t), y - .14, 1.45 - .20 * t) for t in (i / 8 for i in range(9))], .026)
        for z in (1.45, 1.25):
            lathe("rope", [(0, -.012), (.014, 0), (0, .012)], (xx, y - .14, z), sides=8)
    for k, xx in enumerate((.42, .56, .70)):
        rod("rope", (xx, y - .14, 1.53), (xx, y - .14, 1.48), .004, 6)
        for i in range(34):
            a, b = d.uniform(0, 2 * pi), d.uniform(.25, .75)
            end = V((xx + math.cos(a) * b * .09, y - .14 + math.sin(a) * b * .09, 1.48 - .19 * d.uniform(.6, 1.0)))
            top = V((xx, y - .14, 1.48))
            side = V((-math.sin(a), math.cos(a), 0)) * .012
            sheet("rope", [top, end - side, end, end + side], [(0, 1, 2, 3), (3, 2, 1, 0)])
    rod("iron_forged", (0, y - .14, 1.53), (0, y - .14, 1.31), .007, 8)         # a ladle
    lathe("iron_forged", [(0, -.055), (.038, -.042), (.055, 0), (.047, .0), (.032, -.032), (0, -.043)], (0, y - .14, 1.30), sides=16)


def cask():
    """A small barrel of ale on its cradle, its tap over a tankard."""
    x, y = -.60, .80
    for yy in (y - .12, y + .12):
        plate("oak_dark", [(-.24, 0), (.24, 0), (.22, .30), (.13, .30), (.08, .23), (-.08, .23), (-.13, .30), (-.22, .30)], .05, (x, yy, 0), X90, edge=.006)
    barrel((x, y, .265), .17, .46, lying=0.0)
    rod("iron_forged", (x + .21, y, .36), (x + .31, y, .36), .016, 10)
    rod("iron_forged", (x + .29, y, .36), (x + .29, y, .315), .012, 10)
    rod("iron_forged", (x + .27, y, .36), (x + .27, y, .41), .007, 8)
    beam("iron_forged", (x + .27, y - .035, .415), (x + .27, y + .035, .415), .014, .012, edge=.003)
    tankard(x + .29, y, .0, 1.0)


def basket_of_bread():
    basket((.56, .80, 0), .19, .26, "rope")
    d = random.Random(4)
    with moving("bread", (.56, .80, .05), motion="level", axis="z", rise=.17):        # as much as there is
        for xx, yy, z in ((-.06, -.02, 0), (.07, 0, .01), (0, .06, .03), (-.01, -.04, .06)):
            loaf(xx, yy, z, .08, d.uniform(0, 6), 1.3)


def make():
    table()
    benches()
    slide()
    meal()
    back()
    cask()
    basket_of_bread()
    belt_in("belt_in_1", 0, -1.0, .45, trestle=False)
    for q in (-1, 1):                                       # two posts of our own under the belt
        box("oak", (.065, .085, .84), (q * .365, -.84, .42), edge=.01)
        box("oak_dark", (.13, .17, .06), (q * .365, -.84, .03), edge=.014)
        brace((q * .33, -.84, .60), (-q, 0), .32, .30, .05, .045)
    box("oak_dark", (.80, .09, .08), (0, -.84, .63), edge=.01)
    mark("port_belt_in_1", (0, -1.0, 1.0))
    mark("way_in_1_1", (0, -.52, 1.0))
