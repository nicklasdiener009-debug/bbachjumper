"""Logs come by belt from the south and slide into an open fire of cut stone. Its heat swells the leather bellows that stands
on it; the board on top lifts a cross beam, and the rod from its end turns an eccentric on the shaft. A heavy wheel carries
the shaft over until the leather sinks again. The store beside the belt shows by its rising board how many logs are left.
The numbers stand in way.py.
"""
import random

from parts.house import fill_board, gable_roof
from parts.machine import *
from parts.works import *
from wood_engine import way
from wood_engine.way import *

BOX = (1.16, 1.12)          # half the fire box, x and y
TOP = 1.58


def make():
    fire()
    bellows_()
    wheel()
    shelter()
    store()
    belt_in("belt_in_1", 0, -3.0, 1.05)
    solid("iron_forged", [[(-.34, y, z), (.34, y, z), (.34, y, z - .03), (-.34, y, z - .03)][::-1] for y, z in ((-1.98, .97), (-1.5, .88), (-1.0, .74))], sharp=30)
    for s in (-1, 1):
        solid("iron_forged", [[(s * .34, y, z - .03), (s * .37, y, z - .03), (s * .37, y, z + .14), (s * .34, y, z + .14)][::-s] for y, z in ((-1.98, .97), (-1.5, .88), (-1.16, .78))], sharp=30)
    lever(1.85, -2.35, 0)
    mark("port_belt_in_1", (0, -3.0, 1.0))
    mark("way_in_1_1", (0, -2.1, 1.0), wait=True)
    mark("way_in_1_2", (0, -1.2, .82))
    mark("way_in_1_3", (.15, -.55, .62), hot=True)
    mark("slot_drive", (-2.15, 0, SHAFT))
    mark("slot_mount", (1.72, -1.0, 2.6))
    mark("slot_key_part", (1.5, 1.6, 1.4))
    same(steel="iron_forged", iron_cast="iron_forged", oak_dark="oak")


def fire():
    cx = CENTRE_X
    bx, by = BOX
    box("stone_cut", (2 * bx + .36, 2 * by + .36, .16), (cx, 0, .08), edge=.03)
    # four corners, a pier between the two mouths in front, a closed back, one mouth in the east
    for sx in (-1, 1):
        for sy in (-1, 1):
            for k in range(4):
                box("stone_cut", (.34 - .004 * (k % 2), .34 - .004 * (k % 2), .292), (cx + sx * (bx - .17), sy * (by - .17), .16 + .296 * (k + .5)), edge=.02)
    flat_wall("stone_cut", 2 * bx - .68, 1.18, .30, .296, .46, (cx, by - .16, .16), turned(0, 0, pi))
    flat_wall("stone_cut", 2 * by - .68, 1.18, .30, .296, .46, (cx - bx + .16, 0, .16), turned(0, 0, -pi / 2))
    for x in (0.02, 1.18):
        mouth((x, -by + .16, .16), 0, .78 if x < 1 else .58)
    box("stone_cut", (.24, .30, 1.18), (.60, -by + .17, .75), edge=.02)
    mouth((cx + bx - .16, 0, .16), pi / 2, 1.20)
    box("stone_cut", (2 * bx + .14, 2 * by + .14, .20), (cx, 0, 1.44), edge=.035)
    box("iron_forged", (2 * bx - .1, 2 * by - .1, .05), (cx, 0, TOP - .02), edge=.01)
    # the fire: a bed of embers, logs crossed on two irons
    box("fire", (1.60, 1.56, .12), (cx, 0, .24), edge=.05)
    d = random.Random(3)
    for k in range(9):
        layer = k // 3
        off = (k % 3 - 1) * .34 + d.uniform(-.05, .05)
        if layer % 2 == 0:
            log((cx + off, -.66, .40 + .19 * layer), (cx + off + d.uniform(-.08, .08), .62, .40 + .19 * layer), d.uniform(.085, .11))
        else:
            log((cx - .68, off, .40 + .19 * layer), (cx + .68, off + d.uniform(-.08, .08), .40 + .19 * layer), d.uniform(.085, .11))
    for x, y in ((-.28, -.2), (.25, .1), (0, .35), (.3, -.38), (-.1, -.45)):
        lathe("fire", [(0, 0), (.12, .05), (.15, .16), (.07, .38), (0, .56)], (cx + x, y, .55), turned(x * .4, 0, 0), sides=12)
    mark("fire_1", (cx, -.2, .7))
    mark("light_1", (cx, -.7, .8))
    # the flue
    lathe("iron_forged", [(.17, 1.4), (.17, 4.55), (.22, 4.58), (.22, 4.68), (.15, 4.70), (0, 4.70)], (cx + .55, by + .42, 0), sides=24)
    box("stone_cut", (.62, .62, 1.44), (cx + .55, by + .40, .72), edge=.035)
    for z in (1.5, 2.7, 3.9):
        tube("bronze", (cx + .55, by + .42, z - .035), (cx + .55, by + .42, z + .035), .20, .165, 24, .006)
    mark("smoke_1", (cx + .55, by + .42, 4.85))


def mouth(place, turn, wide):
    """A pointed opening in a wall 1.18 high, with a face of stone over the arch."""
    with placed(place, turned(0, 0, turn)):
        spring, sharp = .52 if wide < 1 else .30, .8
        line = [(p, z) for p, z in pointed(wide, spring, 10, sharp)]
        half = wide / 2
        plate("stone_cut", flat([(-half, spring)] + line + [(half, spring), (half, 1.18), (-half, 1.18)]), .28, (0, 0, 0), X90, edge=.008)
        sweep("bronze", [(p, -.16, z) for p, z in [(-half + .02, 0.02)] + line + [(half - .02, .02)]], rect(.05, .05), edge=.006)
        for q in (-1, 1):
            if wide > 1:
                box("stone_cut", (max(.02, 2 * BOX[1] / 2 - .34 - half), .30, 1.18), (q * (half + (BOX[1] - .34 - half) / 2), 0, .59), edge=.015)


def log(a, b, r, surface="bark"):
    """A cut log: bark round it, pale ends."""
    a, b = V(a), V(b)
    rod(surface, a, b, r, 12, edge=.006)
    way_ = (b - a).normalized()
    for p, q in ((a, -1), (b, 1)):
        rod("oak", p - way_ * q * .01, p + way_ * q * .006, r * .86, 12, edge=.002)


def bellows_():
    cx, r, n = CENTRE_X, .98, FOLDS
    full = HIGHEST - BASE
    tube("oak", (cx, 0, TOP), (cx, 0, BASE), r + .04, .3, 48, .012)
    tube("iron_forged", (cx, 0, TOP + .03), (cx, 0, TOP + .10), r + .062, r + .02, 48, .005)
    with moving("bellows", (cx, 0, BASE), leather=1):
        points = []
        for k in range(n):
            for t, q in ((0, .0), (.14, .035), (.5, .185), (.86, .035)):
                points.append((r - q, full * (k + t) / n))
        points.append((r, full))
        m, rings = 56, []
        for q, z in points:                         # the leather gathers in small pleats
            rings.append([((q - .016 * (i % 2) * (1 - (r - q) * 3)) * math.cos(2 * pi * i / m), (q - .016 * (i % 2) * (1 - (r - q) * 3)) * math.sin(2 * pi * i / m), z) for i in range(m)])
        solid("leather", rings, sharp=50)
    for k in range(1, n):
        with moving(f"hoop_{k}", (cx, 0, BASE + full * k / n), hoop=k / n):
            tube("bronze", (0, 0, -.022), (0, 0, .022), r + .025, r - .02, 56, .005)
    with moving("board", (cx, 0, way.board(0)), board=1):
        for i in range(6):                          # planks with two bars across
            x = -r + (i + .5) * 2 * r / 6
            w = math.sqrt(max(.01, (r + .04) ** 2 - (abs(x) + r / 6 * .6) ** 2))
            box("oak", (2 * r / 6 - .008, 2 * w, .09), (x, 0, .05), edge=.01)
        tube("iron_forged", (0, 0, .01), (0, 0, .085), r + .06, r + .022, 56, .006)
        for y in (-.42, .42):
            beam("iron_forged", (-.84, y, .12), (.84, y, .12), .09, .06, edge=.01)
            for x in (-.7, -.25, .25, .7):
                bolt((x, y, .15), None, .05, "bronze")
        timber("oak", (0, 0, .09), (0, 0, STEM + .05), .20, .20, .022, .12)
        box("bronze", (.30, .30, .07), (0, 0, .14), edge=.014)
        timber("oak", (.72, 0, STEM), (ROD_X - cx + .06, 0, STEM), .18, .22, .022, .12)
        for s in (-1, 1):
            beam("oak", (s * .10, 0, .42), (s * .52, 0, STEM - .09), .10, .11, edge=.012)
        box("bronze", (.28, .22, .27), (0, 0, STEM), edge=.016)
        for y in (-.10, .10):                       # the fork for the rod
            box("bronze", (.34, .03, .24), (ROD_X - cx + .12, y, STEM), edge=.008)
        rod("iron_forged", (ROD_X - cx - .10, 0, STEM), (ROD_X - cx + .10, 0, STEM), .045, 16)
        for sx in (-1, 1):                          # shoes that run on the four posts
            for sy in (-1, 1):
                beam("iron_forged", (sx * .66, sy * .66, .06), (sx * .93, sy * .93, .06), .08, .06, edge=.01)
                box("bronze", (.05, .24, .22), (sx * .935, sy * .98, .08), edge=.01)


def wheel():
    with moving("main_shaft", (0, 0, SHAFT), spin="x", ratio=-1.0):
        rod("iron_forged", (-2.46, 0, 0), (-.72, 0, 0), .055, 16)
        coupling(-1, 2.5)
        with placed((-1.68, 0, 0)):
            tube("iron_forged", (-.13, 0, 0), (.13, 0, 0), 1.24, 1.02, 72, .018)
            for s in (-1, 1):
                tube("bronze", (s * .13 - .012, 0, 0), (s * .13 + .012, 0, 0), 1.17, 1.10, 72, .004)
            for k in range(8):
                a = 2 * pi * k / 8
                beam("oak", (0, .12 * math.cos(a), .12 * math.sin(a)), (0, 1.03 * math.cos(a), 1.03 * math.sin(a)), .13, .11, edge=.016)
                for s in (-1, 1):
                    bolt((s * .13, 1.065 * math.cos(a), 1.065 * math.sin(a)), towards((s, 0, 0)), .045, "bronze")
            lathe("bronze", [(.05, -.17), (.19, -.17), (.24, -.10), (.24, .10), (.19, .17), (.05, .17)], turn=Y90, sides=32, edge=.01)
        lathe("iron_forged", [(0, -.06), (.44, -.06), (.44, .06), (0, .06)], (ROD_X, 0, THROW), Y90, sides=48, edge=.006)
        lathe("bronze", [(0, -.075), (.12, -.075), (.12, .075), (0, .075)], (ROD_X, 0, 0), Y90, sides=24)
    for x in (-2.12, -.80):
        stand(x, 0, braced=x < -1)
    _, lean, (y, z) = cross(0)
    with moving("rod", (ROD_X, y, z), rod=1):
        tube("bronze", (-.05, 0, 0), (.05, 0, 0), .54, .445, 48, .008)
        box("bronze", (.10, .34, .14), (0, 0, .56), edge=.014)
        timber("oak", (0, 0, .58), (0, 0, LONG - .08), .10, .15, .018, .12)
        for q in (.75, LONG - .28):
            box("iron_forged", (.115, .165, .07), (0, 0, q), edge=.008)
        tube("bronze", (-.055, 0, LONG), (.055, 0, LONG), .12, .046, 28, .006)


def shelter():
    """Four posts beside the bellows with a small roof, out of the way of the sparks."""
    cx, a = CENTRE_X, 1.02
    eaves = 4.02
    for sx in (-1, 1):
        for sy in (-1, 1):
            timber("oak", (cx + sx * a, sy * a, TOP - .02), (cx + sx * a, sy * a, eaves), .15, .15, .018, .15)
            box("iron_forged", (.18, .18, .10), (cx + sx * a, sy * a, TOP + .05), edge=.008)
            box("bronze", (.17, .17, .05), (cx + sx * a, sy * a, 3.72), edge=.008)
        timber("oak", (cx + sx * a, -a - .22, eaves + .02), (cx + sx * a, a + .22, eaves + .02), .15, .17, .018, .15)
        timber("oak", (cx - a - .2, sx * a, eaves - .10), (cx + a + .2, sx * a, eaves - .10), .13, .15, .016, .12)
    with placed((cx, 0, 0), turned(0, 0, pi / 2)):
        gable_roof("tile", 2 * a + .05, 2 * a + .1, eaves + .10, 32, .18, .18, step=.5, seed=8, most=2600)


def store():
    """Split logs behind a board that rises as the store fills."""
    x0, x1, y0, y1 = -2.36, -.72, -2.72, -1.66
    box("stone_cut", (x1 - x0 + .12, y1 - y0 + .16, .18), ((x0 + x1) / 2, (y0 + y1) / 2, .09), edge=.03)
    high = 1.02
    for x in (x0 + .07, x1 - .07):
        timber("oak", (x, y0 + .05, .18), (x, y0 + .05, 2.42), .14, .14, .018, .12)
        timber("oak", (x, y1 - .05, .18), (x, y1 - .05, 1.55), .13, .13, .016, .12)
        for k in range(5):
            box("oak", (.05, y1 - y0 - .18, .19), (x, (y0 + y1) / 2, .32 + .215 * k), edge=.008)
        lathe("bronze", [(0, 0), (.09, 0), (.09, .04), (0, .10)], (x, y0 + .05, 2.42), sides=12)
    timber("oak", (x0, y0 + .05, 2.34), (x1, y0 + .05, 2.34), .12, .13, .016, .12)
    for k in range(5):
        box("oak", (x1 - x0 - .2, .05, .19), ((x0 + x1) / 2, y1 - .05, .32 + .215 * k), edge=.008)
    d, r = random.Random(9), .125
    for row in range(4):
        n = 5 - row % 2
        for i in range(n):
            x = (x0 + x1) / 2 + (i - (n - 1) / 2) * .262
            log((x, y0 + .17 + d.uniform(0, .05), .31 + .217 * row), (x, y1 - .10, .31 + .217 * row), r * d.uniform(.90, 1.0))
    for k in range(4):                              # the lid, a little lower at the back
        y = y0 + .25 + .24 * k
        box("oak", (x1 - x0 - .30, .245, .035), ((x0 + x1) / 2, y, 1.335 - .05 * k), turned(-.20, 0, 0), edge=.006)
    for x in (x0 + .32, x1 - .32):
        beam("iron_forged", (x, y0 + .14, 1.385), (x, y1 - .06, 1.20), .05, .016, edge=.004)
    fill_board("level_logs", x1 - x0 - .30, high, 1.05, ((x0 + x1) / 2, y0 + .06, .20), X90)
