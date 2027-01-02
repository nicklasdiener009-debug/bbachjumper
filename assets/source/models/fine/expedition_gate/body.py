"""Expedition gate, 6 x 6 x 3 m, no roof. x east, y north, z up; its face looks south. Guild work that players put
together again: some stones are newer. Three stepped orders of wedge stones carry the arch between two buttresses.
Inside hangs a toothed ring of bronze with a closed iris of twelve blades. In front: a windlass and rope in the east, a
stone with chalked names in the west; behind: a rack with packs and lanterns."""
import math

from mathutils import Vector as V

from parts.house import *

SPRING, SHARP = 2.50, .80
MID_Z, RING = 1.93, 1.72          # middle of the ring, its outer radius
TEETH, BLADES, PIVOT = 48, 12, 1.40
ORDERS = ((3.56, .40), (3.96, .62), (4.36, .90))     # clear width, depth of each
BAND = .20
SLACK = 1.012                           # how much longer the slack cable is than the straight way


def stone(size, middle, turn=None, edge=.012):
    box("stone_cut", size, middle, turn, edge=edge, rounds=1, grain=0)


def jambs():
    for i, (wide, deep) in enumerate(ORDERS):
        for side in (-1, 1):
            n = 7 + i % 2
            for k in range(n):
                a, b = .12 + (SPRING - .12) * k / n, .12 + (SPRING - .12) * (k + 1) / n
                x = side * (wide / 2 + BAND / 2)
                stone((BAND - .006, deep, b - a - .006), (x, 0, (a + b) / 2))
            stone((BAND + .07, deep + .08, .14), (side * (wide / 2 + BAND / 2), 0, .19))        # base
            stone((BAND + .05, deep + .06, .09), (side * (wide / 2 + BAND / 2), 0, SPRING - .02))   # impost
        pointed_stones("stone_cut", wide, SPRING + .03, BAND, deep, sharp=SHARP, stones=11 + 2 * i, joint=.008, edge=.012)
        # a carved roll along the front edge of each order
        for y in (-deep / 2, deep / 2):
            line = [(x, z) for x, z in pointed(wide + .06, SPRING + .03, 20, SHARP)]
            line = [(-wide / 2 - .03, .26)] + line + [(wide / 2 + .03, .26)]
            sweep("stone_cut", [(x, y, z) for x, z in line], circle(.032, 10), edge=0)
    # a keystone and a carved hood above
    top = tip(ORDERS[2][0], SPRING + .03, SHARP) + BAND
    stone((.30, ORDERS[2][1] + .10, .30), (0, 0, top - .12))
    lathe("bronze", [(0, 0), (.09, .01), (.075, .04), (.03, .07), (0, .075)], (0, -ORDERS[2][1] / 2 - .06, top - .10), towards((0, -1, 0)), sides=20)


def buttresses():
    for side in (-1, 1):
        x = side * 2.66
        for i, (z0, z1, wide, deep) in enumerate(((.12, .55, .68, 1.50), (.55, 2.0, .60, 1.30), (2.0, 3.35, .52, 1.06), (3.35, 4.35, .44, .82))):
            rows = max(1, round((z1 - z0) / .36))
            for k in range(rows):
                a, b = z0 + (z1 - z0) * k / rows, z0 + (z1 - z0) * (k + 1) / rows
                if (k + i) % 2:
                    for part in (-1, 1):
                        stone((wide - .008, deep / 2 - .006, b - a - .006), (x, part * deep / 4, (a + b) / 2))
                else:
                    stone((wide - .008, deep - .006, b - a - .006), (x, 0, (a + b) / 2))
            # the sloped weathering stone that ends each step
            out = deep / 2 + .02
            plate("stone_cut", [(-out, 0), (out, 0), (out * .72, .14), (-out * .72, .14)], wide + .06, (x, 0, z1 - .005), turned(0, 0, pi / 2) @ X90, edge=.008)
        lathe("stone_cut", [(.20, 0), (.24, .03), (.17, .09), (.13, .14), (.08, .38), (.03, .56), (.05, .60), (0, .68)], (x, 0, 4.47), sides=8, edge=.006, start=pi / 8, end=pi / 8 + 2 * pi)


def ring():
    teeth = []
    for i in range(TEETH):
        for f, r in ((0, 1.53), (.30, 1.45), (.55, 1.45), (.85, 1.53)):
            a = 2 * pi * (i + f) / TEETH
            teeth.append((r * math.cos(a), r * math.sin(a)))
    plate("bronze", circle(RING, 96), .10, (0, 0, MID_Z), X90, holes=[teeth[::-1]], edge=.006)
    for r, deep in ((RING - .03, .066), (1.60, .058)):
        sweep("bronze", [(r * math.cos(a), -deep, MID_Z + r * math.sin(a)) for a in (2 * pi * i / 96 for i in range(96))], circle(.018, 8), closed=True)
    for i in range(24):                                  # marks and rivets round the face
        a = 2 * pi * (i + .5) / 24
        rivet((1.66 * math.cos(a), -.052, MID_Z + 1.66 * math.sin(a)), towards((0, -1, 0)), .022, "iron_forged")
    for a in (0, pi / 2, pi, 3 * pi / 2):                # the straps that hold the ring in the stone
        e = V((math.cos(a), 0, math.sin(a)))
        for y in (-.075, .075):
            beam("iron_forged", V((0, y, MID_Z)) + e * 1.60, V((0, y, MID_Z)) + e * 1.80, .09, .018, edge=.003)


def blades():
    for i in range(BLADES):
        a = 2 * pi * i / BLADES + pi / 2
        half = pi / BLADES
        pivot = V((PIVOT * math.cos(a - half), 0, MID_Z + PIVOT * math.sin(a - half)))
        y = .092 + (i % 3) * .055                          # three layers: a blade also crosses the next but one
        with moving(f"blade_{i}", (pivot.x, y, pivot.z), motion="open", axis="y", amplitude=-78):
            line = [(PIVOT * math.cos(a - half + .012), PIVOT * math.sin(a - half + .012)), (PIVOT * math.cos(a), PIVOT * math.sin(a)),
                    (PIVOT * math.cos(a + half - .012), PIVOT * math.sin(a + half - .012)), (.07 * math.cos(a + half), .07 * math.sin(a + half)), (.07 * math.cos(a - half), .07 * math.sin(a - half))]
            line = [(x - pivot.x, z - (pivot.z - MID_Z)) for x, z in line]
            plate("iron_forged", line, .016, turn=X90, edge=.004)
            mid = V((-pivot.x, -.012, MID_Z - pivot.z))           # towards the middle of the ring
            end = V((mid.x * .93, -.012, mid.z * .93))
            beam("bronze", (0, -.012, 0), end, .045, .012, edge=.002)
            for f in (.25, .55, .80):
                rivet((end.x * f, -.022, end.z * f), towards((0, -1, 0)), .013, "bronze")
            lathe("bronze", [(0, -.02), (.05, -.016), (.045, .016), (0, .022)], (0, -.008, 0), X90, sides=16)


def floor():
    paving(-3.0, 3.0, -1.50, 1.50, top=.12, size=.85, seed=12)
    stone((3.4, .34, .07), (0, -1.0, .155))


def windlass():
    x, y = 2.05, -1.12
    for s in (-1, 1):
        for q in (-1, 1):
            beam("oak", (x + s * .34, y + q * .26, .12), (x + s * .34, y, .82), .08, .07, edge=.006)
        box("oak", (.10, .20, .09), (x + s * .34, y, .84), edge=.006, rounds=1)
    with moving("windlass", (x, y, .86), motion="open", axis="x", amplitude=330):
        lathe("oak", [(.0, -.30), (.13, -.30), (.13, -.26), (.10, -.24), (.10, .24), (.13, .26), (.13, .30), (0, .30)], (0, 0, 0), Y90, sides=20, edge=.003)
        for k in range(16):
            lathe("rope", [(.101, -.012), (.122, 0), (.101, .012)], (-.20 + k * .026, 0, 0), Y90, sides=20)
        rod("iron_forged", (-.48, 0, 0), (.50, 0, 0), .022, 12)
        beam("iron_forged", (.50, 0, 0), (.50, -.18, -.16), .045, .018, edge=.003)
        rod("oak", (.50, -.18, -.16), (.68, -.18, -.16), .026, 12)
    # the cable: it hangs while the gate is shut; as the drum winds it up it draws taut and the blades open
    a, b = V((x, y - .11, .90)), V((1.29, -.52, 4.40))
    half, sag = (b - a) / 2, V((.5, -.45, 0)).normalized()
    sag = (sag - half * sag.dot(half) / half.dot(half)).normalized()
    hang = math.acos(1 / SLACK)
    for name, foot, way in (("cable_low", a, half), ("cable_high", b, -half)):
        axis = way.cross(sag).normalized()
        frame = Matrix((way.normalized(), axis, way.normalized().cross(axis))).transposed()
        # drawn hanging; its own y is the axis round which it swings until it is straight
        with moving(name, foot, (frame @ Matrix.Rotation(hang, 3, "Y")).to_4x4(), motion="open", axis="y", amplitude=-math.degrees(hang)):
            rod("rope", (0, 0, 0), (half.length * SLACK, 0, 0), .024, 10)
    lathe("bronze", [(0, -.03), (.10, -.03), (.085, 0), (.10, .03), (0, .03)], (1.20, -.52, 4.45), X90, sides=24)
    beam("iron_forged", (1.20, -.46, 4.45), (1.45, -.40, 4.50), .06, .03, edge=.003)


def name_stone():
    x, y = -2.10, -1.16
    line = [(-.36, 0), (.36, 0), (.36, .86)] + [(px, z) for px, z in pointed(.72, .86, 10, .8)][::-1][1:]
    plate("stone_cut", line, .13, (x, y, .12), X90, edge=.014)
    d = random.Random(5)
    for r in range(7):                                    # the names, in chalk
        px = x - .24
        while px < x + .20:
            w = d.uniform(.025, .07)
            box("linen", (w, .004, .012), (px + w / 2, y - .068, .30 + r * .10), edge=0)
            px += w + .016


def rack():
    y = 1.14
    for x in (-2.0, -1.0, 0.0):
        x += -.0
        beam("oak", (x - .35, y, .12), (x - .35, y, 1.75), .09, .09, edge=.006)
    for z in (.62, 1.18, 1.72):
        beam("oak", (-2.45, y, z), (-.28, y, z), .06, .07, edge=.005)
        for k in range(5):
            x = -2.20 + k * .44
            rod("iron_forged", (x, y - .03, z - .02), (x, y - .14, z - .04), .008, 8)
    for x, z, s in ((-2.05, .62, .40), (-1.45, .62, .46), (-.80, .62, .38)):
        sack((x, y - .26, .12), s, x, "linen", seed=int(-x * 10))
    for x in (-1.90, -1.02, -.46):
        lantern((x, y - .14, 1.16), hang=.14, big=.8)
    for x in (-1.55,):
        for k in range(4):
            sweep("leather", [(x + (.14 + k * .006) * math.cos(t), y - .13 - k * .012, .97 + (.17 + k * .006) * math.sin(t)) for t in (2 * pi * i / 24 for i in range(24))], circle(.014, 6), closed=True)


def make():
    floor()
    jambs()
    buttresses()
    ring()
    blades()
    windlass()
    name_stone()
    rack()
    for x in (-2.52, 2.52):                                # lamps by the way through
        lantern((x, -.80, 2.38), hang=.22)
        beam("iron_forged", (x, -.56, 2.40), (x, -.83, 2.42), .03, .02, edge=.002)
