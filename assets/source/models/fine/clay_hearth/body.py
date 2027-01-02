"""Rough stones laid in clay make a bowl that draws in towards the top, with a low mouth in the south where the slag runs out.
In the east a hand bellows of leather lies on a split log and blows through a clay pipe into the coals. Ore waits beside it.
"""
import random

from parts.machine import *
from parts.works import *

X = -.22                    # the middle of the bowl
RINGS = ((.64, .13), (.62, .33), (.57, .52), (.50, .70), (.42, .87), (.35, 1.03))     # radius and height of the courses
MOUTH = -pi / 2


def make():
    bowl()
    bellows_()
    beside()
    mark("fire_1", (X, -.12, .38))
    mark("light_1", (X, -.45, .40))
    mark("smoke_1", (X, 0, 1.25))
    mark("way_work_1", (X, -.75, .30))


def bowl():
    d = random.Random(6)
    gap = lambda a, z: abs(math.remainder(a - MOUTH, 2 * pi)) < .36 and z < .45
    # clay behind and between the stones, open at the mouth
    outline = [(r - .005, z) for r, z in ((.66, 0),) + RINGS + ((.33, 1.13),)]
    inside = [(r - .24, z) for r, z in ((.66, 0),) + RINGS + ((.33, 1.13),)]
    for low, high, start, end in ((0, 3, MOUTH + .34, MOUTH + 2 * pi - .34), (3, len(outline) - 1, 0, 2 * pi)):
        face = outline[low:high + 1] + inside[low:high + 1][::-1]
        lathe("earth", face + [face[0]], (X, 0, 0), sides=40, start=start, end=end)
    for k, (r, z) in enumerate(RINGS):
        n = round(2 * pi * r / .23)
        for i in range(n):
            a = 2 * pi * (i + .5 * (k % 2)) / n + d.uniform(-.05, .05)
            if gap(a, z):
                continue
            with placed((X + (r - .055) * math.cos(a), (r - .055) * math.sin(a), z), turned(0, 0, a) @ Matrix.Diagonal((.85, 1.08, .95, 1))):
                stone(d.uniform(.098, .128), "stone_cut", d.randrange(8))
    for s in (-1, 1):                               # two tall stones and a lintel make the mouth
        with placed((X + s * .27, -.58, .17), turned(0, s * .10, 0) @ Matrix.Diagonal((.75, 1.0, 1.75, 1))):
            stone(.125, "stone_cut", 3 + s)
    with placed((X, -.575, .44), turned(0, 0, .06) @ Matrix.Diagonal((2.9, 1.05, .82, 1))):
        stone(.135, "stone_cut", 9)
    # soot over the mouth and round the rim
    for k in range(9):
        x = -.24 + .06 * k
        with placed((X + x, -.625 + .5 * x * x + .05 * abs(math.sin(k)), .52 + .05 * math.sin(k * 2.1)), Matrix.Diagonal((1.0, .30, 1.3, 1))):
            stone(.055, "coals", k % 5) if k % 2 == 0 else None
    tube("coals", (X, 0, 1.08), (X, 0, 1.135), .30, .17, 32, .02)
    lathe("coals", [(.40, .10), (.30, .20), (.12, .30), (0, .33)], (X, 0, 0), sides=28)
    lathe("fire", [(.33, .19), (.22, .27), (.10, .335), (0, .35)], (X, -.05, 0), sides=20)
    for k in range(16):
        a, q = d.uniform(0, 6.28), d.uniform(.05, .30)
        with placed((X + q * math.cos(a), -.05 + q * math.sin(a), .33 - .4 * q)):
            stone(d.uniform(.03, .055), "coals", k % 5)
    solid("earth", [[(X - w, y, z), (X + w, y, z), (X + w * 1.1, y, 0), (X - w * 1.1, y, 0)][::-1] for y, w, z in ((-.42, .20, .10), (-.70, .23, .055), (-.94, .15, .02))], sharp=50, edge=.01)
    for x, y in ((-.05, -.70), (.07, -.78), (.0, -.60)):    # slag in the run
        with placed((X + x, y, .07), Matrix.Diagonal((1.4, 1, .5, 1))):
            stone(.05, "coals", 2)


def bellows_():
    with placed((.64, .02, .345), turned(0, 0, 0)):
        nose = -.26
        outline = [(nose, -.035), (nose + .08, -.05), (.0, -.15), (.14, -.165), (.24, -.12), (.27, 0), (.24, .12), (.14, .165), (.0, .15), (nose + .08, .05), (nose, .035)]
        lean = .30
        plate("oak", outline, .022, (0, 0, 0), edge=.004)
        with placed((nose, 0, .02), turned(0, -lean, 0)):
            plate("oak", [(x - nose, y) for x, y in outline], .022, (0, 0, .012), edge=.004)
            beam("oak", (.50, 0, .012), (.66, 0, .012), .034, .024, edge=.006)
        beam("oak", (.25, 0, 0), (.35, 0, 0), .034, .024, edge=.006)
        # leather between the boards, in folds
        inner = [(x * .97, y * .97) for x, y in outline]
        rings = []
        for k in range(9):
            t = k / 8
            pinch = 1 - .07 * (k % 2)
            ring = []
            for x, y in inner:
                h = (x - nose) * math.tan(lean) + .02
                ring.append((nose + (x - nose) * pinch, y * pinch, .008 + (h + .004) * t))
            rings.append(ring)
        solid("leather", rings, sharp=25)
        for x, y in outline[2:9]:
            nail((x * .99, y * .99 - (.01 if y > 0 else -.01), .011), (0, 0, 1), .009)
        lathe("iron_forged", [(.036, 0), (.030, .06), (.017, .17), (.012, .17), (.012, 0)], (nose + .03, 0, .01), towards((-1, 0, -.22)), sides=16)
    # the pipe of clay through the wall, and the log the bellows lies on
    lathe("earth", [(.022, 0), (.055, 0), (.062, .03), (.040, .16), (.036, .24), (.022, .24)], (.36, .02, .33), towards((-1, 0, -.20)), sides=18)
    rod("bark", (.70, -.20, .165), (.70, .24, .165), .155, 16, edge=.01)
    for y in (-.205, .245):
        rod("oak", (.70, y - .004, .165), (.70, y + .004, .165), .140, 16, edge=.002)
    box("oak", (.20, .40, .02), (.68, .02, .322), edge=.004)


def beside():
    d = random.Random(12)
    for k in range(13):                             # ore in a heap, charcoal in a tray
        a, q = k * 2.4, .035 * math.sqrt(k)
        with placed((.52 + 1.25 * q * math.cos(a), -.66 + q * math.sin(a), .05 + .07 * (k < 4))):
            stone(d.uniform(.05, .07), "stone_cut", k % 6)
    with placed((-.72, .70, 0), turned(0, 0, .5)):
        box("oak", (.40, .28, .02), (0, 0, .02), edge=.003)
        for s in (-1, 1):
            box("oak", (.40, .018, .12), (0, s * .14, .07), turned(s * -.12, 0, 0), edge=.003)
            box("oak", (.018, .27, .12), (s * .20, 0, .07), turned(0, s * .12, 0), edge=.003)
        for k in range(20):
            with placed((d.uniform(-.15, .15), d.uniform(-.09, .09), .08 + .04 * (k % 3))):
                stone(d.uniform(.03, .045), "coals", k % 5)
