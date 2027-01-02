"""Two rope wheels side by side on one tall braced tower, a double-geared winch drum behind it, a roof of red tiles. Two
buckets hang on the drum, one wound on as the other is wound off: each comes up full from the shaft, tips over the tray and
goes down again. The ore slides down the chute to the belt in the north. The numbers stand in way.py.
"""
from mine_head_2.way import *
from parts.headframe import *
from parts.works import *


def make():
    tower(4.4, 3.6, 2.6, 2.2, 0, 10.2, 4)
    for x in (-2.2, 2.2):
        for y in (-1.8, 1.8):
            box("stone_cut", (.62, .62, .24), (x, y, .12), edge=.03)
    for k, x in X.items():
        sheave(x, 0, 10.5, .85, f"sheave_{k}")
        tipping_bucket(k)
    for x in (-.75, .75):
        rod("rope", (x, -3.88, 2.07), (x, -.83, 10.65), .035, 8)
    slate_roof(10.97, 1.9, .93, 2.9, .03, (-1, 1), surface="tile_clay")
    gallery(1.75, 4.9)
    drum(-3.2, 1.88, .7, 2.2)
    lay_shaft(-3.2, .55, 1.65)
    shaft_in(3.5)
    shaft_mouth()
    chute()
    lever(2.9, -2.2, 0)
    belt_out("belt_out_1", 0, 4.5, 1.05)
    mark("port_belt_out_1", (0, 4.5, 1.0))
    mark("way_out_1_1", tuple(CHUTE[1]))
    mark("way_out_1_2", tuple(CHUTE[2]))
    heart((2.7, 2.2, 2.0), 1.3)
    mark("dust_1", (0, 1.6, 4.0), size=1.2)
    same(steel="iron_forged", iron_cast="iron_forged", oak_dark="oak", cobble="stone_cut")


def shaft_mouth():
    """A stone collar round the dark shaft, with an oak rim."""
    x, y, wide, high = 1.36, .62, .24, .78
    for s in (-1, 1):
        flat_wall("stone_cut", 2 * x + 2 * wide, high, wide, .26, .52, (0, Y + s * (y + wide / 2), 0), turned(0, 0, 0 if s < 0 else pi))
        flat_wall("stone_cut", 2 * y, high, wide, .26, .52, (s * (x + wide / 2), Y, 0), turned(0, 0, s * pi / 2))
        beam("oak", (-x - wide - .05, Y + s * (y + wide / 2), high + .05), (x + wide + .05, Y + s * (y + wide / 2), high + .05), .30, .11, edge=.014)
        beam("oak", (s * (x + wide / 2), Y - y, high + .05), (s * (x + wide / 2), Y + y, high + .05), .30, .11, edge=.014)
    box("coals", (2 * x, 2 * y, .04), (0, Y, .05), edge=0)
    beam("oak", (0, Y - y, high - .06), (0, Y + y, high - .06), .12, edge=.012)


def tipping_bucket(k):
    z = eye(k, 0)
    with moving(f"rope_{k}", (X[k], Y, 10.5), hang=10.5 - z):
        kit.rod("rope", (0, 0, 0), (0, 0, -1), .035, 8)          # one metre, the movement stretches it
    with moving(f"bail_{k}", (X[k], Y, z), bail=1):
        kit.sweep("iron_forged", [(.47, 0, -PIVOT)] + [(.47 * math.cos(pi * i / 12), 0, -.62 + .50 * math.sin(pi * i / 12)) for i in range(13)] + [(-.47, 0, -PIVOT)], .028)
        lathe("iron_forged", [(0, -.18), (.07, -.16), (.08, -.02), (0, 0)], sides=12)
        for s in (-1, 1):
            lathe("bronze", [(0, 0), (.07, 0), (.055, .04), (0, .05)], (s * .47, 0, -PIVOT), towards((s, 0, 0)), sides=16)
    with moving(f"bucket_{k}", (X[k], Y, z - PIVOT), tips=1):
        lathe("oak", [(0, -.42), (.33, -.42), (.42, .16), (.375, .16), (.30, -.36), (0, -.36)], sides=20)
        for q, r in ((-.32, .347), (.06, .406)):
            tube("iron_forged", (0, 0, q - .04), (0, 0, q + .04), r + .022, r - .006, 24, .006)
        for s in (-1, 1):
            rod("iron_forged", (s * .36, 0, 0), (s * .47, 0, 0), .03, 10)
    d = random.Random(7)
    with moving(f"load_{k}", (X[k], Y, z - PIVOT), load=1):
        lathe("stone_cut", [(0, -.05), (.33, -.02), (.365, .08), (.20, .15), (0, .17)], sides=14)
        for i in range(12):
            a, q = i * 2.4, .28 * math.sqrt(i / 12)
            with placed((q * math.cos(a), q * math.sin(a), .19 - .25 * q)):
                stone(d.uniform(.075, .12), "stone_cut", i % 6)
    for i in range(10):
        side = (-.16, 0, .16)[i % 3]
        with moving(f"lump_{k}_{i + 1}", placed_at(ore(k, side)(0)).translation, lump=k, side=side, phase=(1 - .0045 * i) % 1):
            stone(d.uniform(.08, .12), "stone_cut", i % 6)


def chute():
    a, b, c = CHUTE
    trough([a, b], 2.36, .34)
    for s in (-1, 1):                                       # boards that lead the ore to the middle
        beam("oak", (s * 1.14, a.y + .35, a.z - .18), (s * .42, b.y - .02, b.z + .09), .07, .26, edge=.01)
        beam("oak", (s * 1.02, 2.30, 0), (s * 1.02, 2.30, 3.06), .15, edge=.015)
        box("stone_cut", (.34, .34, .16), (s * 1.02, 2.30, .08), edge=.025)
        beam("oak", (s * .47, 3.15, 0), (s * .47, 3.15, 1.62), .12, edge=.012)
    beam("oak", (-1.2, 2.30, 2.98), (1.2, 2.30, 2.98), .13, edge=.014)
    trough([b + V((0, -.14, -.08)), b.lerp(c, .5), c], .72, .28)
