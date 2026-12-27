"""The Weathering Yard, 12 x 12 m, 5 high, stage 2. No drive shaft. x east, y north, z up.

Two stone-rimmed beds, east and west of a paved lane. Over each a row of posts with cross-arms carries a wooden trough,
from which water drips. The belt from the south ends under a loading crane, the one to the north begins behind it.
States: what lies in the beds, by the name of the recipe; `bare` when nothing does.
"""
import random

from blast_works.thrift import diet
from parts.house import barrel, basket, paving
from parts.machine import *
from power.common import pipe, pipe_end

STATES = ("bare", "bog_oak", "hone_stone", "fullers_earth", "sun_linen", "knee_timber", "cold_set_steel")
SAME = {"steel": "iron_forged", "bronze": "iron_forged", "oak_dark": "oak", "bark": "oak", "rope": "linen", "leather": "linen", "brass": "iron_forged", "copper": "iron_forged",
        "copper_old": "iron_forged", "cobble": "stone_cut", "wool": "linen", "straw": "linen"}
MID, HALF = 3.62, 1.95                  # middle of a bed and half its width inside the rim
SOUTH, NORTH = -4.35, 5.35              # ends of the beds
RIM, FLOOR = .46, .12
POSTS = (-3.75, -1.05, 1.65, 4.55)
ARM, TROUGH = 1.98, 2.22                # heights of the cross-arms and of the floor of the troughs


def beds(build):
    """In both beds, with x from the middle of the bed and its own dice."""
    for side in (-1, 1):
        with placed((side * MID, 0, 0)):
            build(random.Random(side + 5), side)


def ripple(surface, wide, long, height, nx, ny, thick=0.0):
    """A sheet round the origin, its height from height(x, y)."""
    xs, ys = [wide * (i / nx - .5) for i in range(nx + 1)], [long * (j / ny - .5) for j in range(ny + 1)]
    points = [(x, y, height(x, y)) for y in ys for x in xs]
    row = nx + 1
    faces = [(j * row + i, j * row + i + 1, (j + 1) * row + i + 1, (j + 1) * row + i) for j in range(ny) for i in range(nx)]
    if thick:
        n = len(points)
        points += [(x, y, z - thick) for x, y, z in points]
        faces += [tuple(n + q for q in f[::-1]) for f in faces]
        edge = [i for i in range(nx)] + [j * row + nx for j in range(ny)] + [ny * row + i for i in range(nx, 0, -1)] + [j * row for j in range(ny, 0, -1)]
        faces += [(a, a + n, b + n, b) for a, b in zip(edge, edge[1:] + edge[:1])]
    return finish(raw(points, faces), surface, edge=0)


def rims(d, side):
    y0, y1 = SOUTH, NORTH
    box("cobble", (2 * HALF + .2, y1 - y0 + .2, FLOOR), (0, (y0 + y1) / 2, FLOOR / 2), edge=0)
    for s in (-1, 1):
        n = 9
        for i in range(n):
            a, b = y0 + (y1 - y0) * i / n, y0 + (y1 - y0) * (i + 1) / n
            box("stone_cut", (.30, b - a - .008, RIM + d.uniform(-.012, .012)), (s * (HALF + .15), (a + b) / 2, RIM / 2), edge=.022)
        for y, out in ((y0 - .15, -1), (y1 + .15, 1)):
            box("stone_cut", (HALF + .29, .30, RIM + d.uniform(-.012, .012)), (s * (HALF + .30) / 2, y, RIM / 2), edge=.022)
    # iron cramps hold the corners together
    for s in (-1, 1):
        for y in (y0 - .02, y1 + .02):
            box("iron_forged", (.045, .34, .014), (s * (HALF + .15), y, RIM + .012), edge=.003)


def troughs(d, side):
    for y in POSTS:
        box("stone_cut", (.46, .46, .34), (0, y, .17), edge=.03)
        timber("oak", (0, y, .34), (0, y, ARM), .20, .20, .02, .25)
        timber("oak", (-1.72, y, ARM + .09), (1.72, y, ARM + .09), .16, .18, .016, .2)
        for s in (-1, 1):
            beam("oak", (s * .06, y, ARM - .72), (s * .82, y, ARM + .02), .11, .09, edge=.010)
            box("oak", (.07, .20, .34), (s * .27, y, TROUGH + .12), edge=.008)
            peg((s * .40, y - .055, ARM - .39), (0, -1, 0), .016, .02)
            rod("oak", (s * 1.60, y, ARM + .17), (s * 1.60, y, ARM + .34), .026, sides=8)
    low, high = SOUTH - .10, NORTH - .10
    middle, long = (low + high) / 2, high - low
    box("oak", (.44, long, .05), (0, middle, TROUGH), edge=.008)
    for s in (-1, 1):
        box("oak", (.05, long, .27), (s * .205, middle, TROUGH + .13), edge=.010)
    for y in (low, high):
        box("oak", (.40, .05, .25), (0, y, TROUGH + .125), edge=.008)
    n = 7
    for i in range(n):          # spouts on both sides, and what falls from them
        y = low + long * (i + .5) / n
        for s in (-1, 1):
            tube("iron_forged", (s * .20, y, TROUGH + .07), (s * .46, y, TROUGH + .03), .030, .020, sides=10)
    with moving(f"water_{'west' if side < 0 else 'east'}", (0, 0, 0), flow="trough"):
        box("liquid", (.355, long - .06, .02), (0, middle, TROUGH + .17), edge=0)


def feed():
    """Water from the pipe into the western trough, and over the lane into the eastern one."""
    y = SOUTH - .33
    pipe_end((-3.0, -6.0, 2.5), (0, -1, 0))
    pipe([(-3.0, -5.86, 2.5), (-3.0, y - .02, 2.5)], radius=.16, bend=.3)
    box("oak", (2 * MID + .50, .44, .05), (0, y, TROUGH + .05), edge=.008)
    for s in (-1, 1):
        box("oak", (2 * MID + .50, .05, .27), (0, y + s * .205, TROUGH + .18), edge=.010)
        box("oak", (.05, .42, .27), (s * (MID + .23), y, TROUGH + .18), edge=.008)
        for x in (1.62, 4.05):
            timber("oak", (s * x, y, .0), (s * x, y, TROUGH + .02), .15, .15, .014, .2)
            box("stone_cut", (.30, .30, .16), (s * x, y, .08), edge=.02)
        beam("oak", (s * 1.62, y, TROUGH - .70), (s * .95, y, TROUGH), .10, .08, edge=.008)
    with moving("water_lane", (0, 0, 0), flow="trough"):
        box("liquid", (2 * MID + .40, .355, .02), (0, y, TROUGH + .22), edge=0)


def crane():
    """A mast in the middle of the lane with a boom that swings over both beds."""
    x, y, top = 0, .55, 4.72
    box("stone_cut", (.95, .95, .30), (x, y, .15), edge=.04)
    timber("oak", (x, y, .30), (x, y, top), .27, .27, .03, .4)
    lathe("iron_forged", [(0, top), (.17, top), (.15, top + .08), (.03, top + .20), (0, top + .22)], (x, y, 0), sides=16)
    for z in (.42, 2.55, 4.40):
        box("iron_forged", (.30, .30, .06), (x, y, z), edge=.006)
    with placed((x, y, 0), turned(0, 0, -.62)):
        beam("oak", (.10, 0, 3.55), (3.05, 0, 4.30), .17, .20, edge=.016)
        beam("oak", (.12, 0, 2.62), (1.60, 0, 3.86), .13, .13, edge=.012)
        beam("oak", (-.12, 0, 3.50), (-1.05, 0, 3.27), .17, .20, edge=.016)
        for k in range(3):      # stones that weigh against the load
            box("stone_cut", (.24, .46, .40), (-.62 - .25 * k * .9, 0, 3.10 - .055 * k), turned(0, .25, 0), edge=.025)
        rod("iron_forged", (0, 0, 4.62), (2.80, 0, 4.36), .014, sides=8)
        tube("iron_forged", (2.92, -.03, 4.14), (2.92, .03, 4.14), .12, .03, sides=20)
        rod("rope", (3.03, 0, 4.14), (3.03, 0, 2.62), .014, sides=8)
        rod("rope", (2.90, 0, 4.03), (.24, 0, 1.42), .014, sides=8)
        lathe("iron_forged", [(0, .16), (.05, .12), (.06, 0), (.02, -.05), (0, -.05)], (3.03, 0, 2.56), sides=12)
        sweep("iron_forged", [(3.03 + .085 * math.sin(a), 0, 2.40 - .085 * math.cos(a) + .02) for a in [-.2 + i * .42 for i in range(10)]] , .016, round_=2)
        # the winch on the mast
        for w in (-1, 1):
            box("iron_forged", (.34, .025, .20), (.22, w * .17, 1.36), edge=.004)
        rod("oak", (.28, -.15, 1.36), (.28, .15, 1.36), .075, sides=14)
        rod("iron_forged", (.28, -.36, 1.36), (.28, .20, 1.36), .018, sides=8)
        rod("iron_forged", (.28, -.35, 1.36), (.28, -.35, 1.08), .014, sides=8)
        rod("oak", (.28, -.36, 1.08), (.28, -.52, 1.08), .024, sides=8)
        for k in range(4):
            tube("rope", (.28, -.09 + k * .05, 1.36), (.28, -.05 + k * .05, 1.36), .094, .07, sides=14)


def lane():
    paving(-1.25, 1.25, -5.96, 5.96, top=.06, size=.72, seed=4, border=.22)
    belt_in("belt_in_1", 0, -6.0, 1.75)
    belt_out("belt_out_1", 0, 6.0, 1.75)
    # benches where goods are sorted between the belts and the beds
    for y in (-3.55, 3.45):
        for s in (-1, 1):
            box("oak", (.62, 1.35, .07), (s * .86, y, .92), edge=.010)
            for v in (-.52, .52):
                box("oak", (.52, .09, .86), (s * .86, y + v, .46), edge=.010)
    basket((-.86, -3.80, .955), .20, .26)
    basket((.86, 3.75, .955), .20, .26)
    barrel((-.98, -1.75, .06), .28, .78)
    rod("oak", (1.05, -1.9, .08), (1.38, -1.55, 1.85), .020, sides=8)
    for k in range(6):
        rod("iron_forged", (.88 + .06 * k, -1.94, .10), (.88 + .06 * k, -1.99, .02), .009, sides=6)
    box("iron_forged", (.40, .03, .05), (1.03, -1.93, .10), edge=.004)


# ------------------------------------------------------------------------------------------------ what lies in the beds

def heaped(d, high, rough, still=()):
    """Loose ground in a bed: a little uneven, flat at the rim."""
    waves = [(d.uniform(1.2, 3.4), d.uniform(1.0, 2.6), d.uniform(0, 6), d.uniform(.5, 1)) for _ in range(5)]

    def height(x, y):
        near = min(1, (HALF - abs(x)) / .35, ((NORTH - SOUTH) / 2 - abs(y)) / .35)
        return high + rough * max(0, near) * sum(k * math.sin(a * x + b * y + c) for a, b, c, k in waves) / 3
    return height


def bog_oak(d, side):
    long = NORTH - SOUTH
    height = heaped(d, .36, .10)
    with placed((0, (SOUTH + NORTH) / 2, 0)):
        ripple("earth", 2 * HALF, long, height, 18, 40)
        for i in range(13):             # black trunks that lie in the peat, some half out of it
            y = -long / 2 + .45 + (long - .9) * i / 12
            for s in (-1, 1):
                if abs(y + (SOUTH + NORTH) / 2 - min(POSTS, key=lambda p: abs(p - y - (SOUTH + NORTH) / 2))) < .30:
                    continue
                a, half, r = d.uniform(-.16, .16), d.uniform(.66, .80), d.uniform(.10, .165)
                z = .36 + r * d.uniform(.0, .75)
                e = V((math.cos(a), math.sin(a), d.uniform(-.06, .06))) * half
                c = V((s * 1.02 + d.uniform(-.05, .05), y, z))
                path = [c - e, c - e * .35 + V((0, d.uniform(-.05, .05), .01)), c + e * .4 + V((0, d.uniform(-.05, .05), 0)), c + e]
                sweep("slate", path, [(r * (1 + .10 * math.sin(3 * t + i)) * math.cos(t), r * (1 + .10 * math.sin(3 * t + i)) * math.sin(t)) for t in [2 * pi * q / 11 for q in range(11)]])
                for w in (-1, 1):
                    if d.random() < .4:      # the stump of a bough
                        p = c + e * w * d.uniform(.2, .6)
                        rod("slate", p, p + V((d.uniform(-.1, .1), d.uniform(-.1, .1), r + .13)), r * .32, sides=7)
    for s in (-1, 1):       # sawn beams that are ready, on the arms of the frame
        for k in range(4):
            timber("slate", (s * (.55 + .26 * k), POSTS[1] - .5, ARM + .27), (s * (.55 + .26 * k), POSTS[2] + .5, ARM + .27), .19, .16, .012, .1)


def hone_stone(d, side):
    ripple_ = heaped(d, .20, .03)
    with placed((0, (SOUTH + NORTH) / 2, 0)):
        ripple("slate", 2 * HALF, NORTH - SOUTH, ripple_, 10, 24)
    for a, b in zip(POSTS, POSTS[1:]):
        for s in (-1, 1):
            x = s * 1.08
            for v in (-.42, .42):
                beam("oak", (x + v, a + .30, .34), (x + v, b - .30, .34), .11, .13, edge=.010)
            n = int((b - a - .8) / .17)
            for i in range(n):          # slabs that stand in a rack, a little askew
                y = a + .42 + (b - a - .84) * i / (n - 1)
                high = d.uniform(.72, .98)
                box("slate" if d.random() < .55 else "stone_cut", (d.uniform(1.02, 1.26), .062, high), (x, y, .41 + high / 2), turned(.16 + d.uniform(-.03, .03), 0, d.uniform(-.03, .03)), edge=.008)
    for s in (-1, 1):       # finished stones by the dozen
        for k in range(12):
            box("slate", (.12, .34, .07), (s * (.62 + .15 * (k % 6)), POSTS[1] + .02, ARM + .215 + .075 * (k // 6)), edge=.006)


def fullers_earth(d, side):
    ys = [SOUTH + (NORTH - SOUTH) * i / 3 for i in range(4)]
    for row, (a, b) in enumerate(zip(ys, ys[1:])):
        for s in (-1, 1):
            x0, x1 = (.06, HALF - .02) if s > 0 else (-HALF + .02, -.06)
            mx, my, w, long = (x0 + x1) / 2, (a + b) / 2, x1 - x0, b - a - .12
            for q in (-1, 1):
                box("oak", (.05, long, .34), (mx + q * (w / 2 - .025), my, .29), edge=.008)
                box("oak", (w, .05, .34), (mx, my + q * (long / 2 - .025), .29), edge=.008)
            stage = (row + (s > 0) + (side > 0)) % 3
            with placed((mx, my, 0)):
                if stage == 0:          # still wet and smooth
                    ripple("lime", w - .1, long - .1, lambda x, y: .37 + .006 * math.sin(7 * x + 3 * y), 6, 10)
                elif stage == 1:        # raked into furrows
                    ripple("lime", w - .1, long - .1, lambda x, y: .385 + .035 * math.sin(2 * pi * x / .22) + .01 * math.sin(3 * y), 34, 6)
                else:                   # drawn together into heaps
                    ripple("lime", w - .1, long - .1, lambda x, y: .27 + max(0, .62 - 1.0 * math.hypot(x, y - .72), .55 - .95 * math.hypot(x, y + .70)) * (1 + .06 * math.sin(9 * x + 8 * y)), 20, 30)
                    for _ in range(26):
                        a_, r = d.uniform(0, 2 * pi), d.uniform(.45, .75)
                        size = d.uniform(.05, .12)
                        box("lime", (size, size * .8, size * .7), (r * math.cos(a_), (.72 if d.random() < .5 else -.70) + r * math.sin(a_) * .8, .29), turned(d.uniform(-.5, .5), d.uniform(-.5, .5), d.uniform(0, 3)), edge=.012)
    for s in (-1, 1):
        for y in POSTS[1:3]:        # sacks are not needed: it leaves in tubs
            lathe("oak", [(0, 0), (.24, 0), (.30, .34), (.27, .34), (.22, .28), (0, .28)], (s * 1.05, y + .02, ARM + .18), sides=14)
            lathe("lime", [(.25, .27), (.15, .37), (0, .42)], (s * 1.05, y + .02, ARM + .18), sides=14)


def sun_linen(d, side):
    ground = heaped(d, .20, .03)
    with placed((0, (SOUTH + NORTH) / 2, 0)):
        ripple("earth", 2 * HALF, NORTH - SOUTH, ground, 8, 16)
    for s in (-1, 1):       # long webs over the arms, sagging between them, and others laid out low on the grass
        x = s * 1.0
        wide = 1.06
        stops = [SOUTH + .05, *POSTS, NORTH - .02]
        a = d.uniform(0, 6)

        def height(px, py):
            y = min(max(py + (SOUTH + NORTH) / 2, stops[0]), stops[-1])
            k = max(i for i, q in enumerate(stops) if q <= y + 1e-6)
            if k >= len(stops) - 1:
                k = len(stops) - 2
            p, q = stops[k], stops[k + 1]
            t = (y - p) / (q - p)
            over = ARM + .205
            if k == 0:          # the ends hang down in front of the outermost arm
                return over - 1.15 * (1 - t) ** 1.6
            if k == len(stops) - 2:
                return over - 1.15 * t ** 1.6
            return over - .34 * 4 * t * (1 - t) + .022 * math.sin(px * 9 + a + y * 2) * 4 * t * (1 - t)
        with placed((x, (SOUTH + NORTH) / 2, 0)):
            ripple("linen", wide, NORTH - SOUTH - .08, height, 14, 90, thick=.008)
        for i in range(5):      # hems weighted with pegs, webs on the ground between low stakes
            y = SOUTH + .95 + 1.95 * i
            with placed((x, y, 0), turned(0, 0, d.uniform(-.03, .03))):
                b = d.uniform(0, 6)
                ripple("linen", 1.55, .92, lambda u, v: .45 + .018 * math.sin(6 * u + b) + .012 * math.sin(9 * v + b), 16, 8, thick=.008)
                for u in (-.74, .74):
                    for v in (-.43, .43):
                        rod("oak", (u, v, .12), (u, v, .56), .018, sides=6)


def knee_timber(d, side):
    ground = heaped(d, .22, .05)
    with placed((0, (SOUTH + NORTH) / 2, 0)):
        ripple("earth", 2 * HALF, NORTH - SOUTH, ground, 8, 20)
    for s in (-1, 1):
        beam("oak", (s * .62, SOUTH + .25, .46), (s * .62, NORTH - .25, .46), .16, .20, edge=.014)
        beam("oak", (s * 1.62, POSTS[0] - .4, ARM + .28), (s * 1.62, POSTS[-1] + .4, ARM + .28), .15, .18, edge=.014)
        n = 17
        for i in range(n):      # a trunk each, bent from the sill over the rail and held by a rope and a wedge
            y = SOUTH + .42 + (NORTH - SOUTH - .84) * i / (n - 1)
            if min(abs(y - p) for p in POSTS) < .16:
                continue
            r = d.uniform(.075, .11)
            foot, over = d.uniform(.10, .22), ARM + .28 + .09 + r + d.uniform(0, .02)
            line = [(.36, foot + .42), (.62, .565 + r), (1.00, .62 + r), (1.28, .90 + r), (1.42, 1.32), (1.47, 1.75), (1.485, 2.08), (1.49, over + d.uniform(.05, .32))]
            line = [(u - (.0 if z < 1.6 else .03), z) for u, z in line]
            sweep("oak", [(s * u, y + .02 * math.sin(2 * z + i), z) for u, z in line], [(r * math.cos(t) * (1 + .06 * math.sin(4 * t + i)), r * math.sin(t)) for t in [2 * pi * q / 10 for q in range(10)]])
            tube("linen", (s * .62, y - .03, .565 + r), (s * .62, y + .03, .565 + r), r + .022, r - .01, sides=12)
            rod("linen", (s * .72, y, .62), (s * 1.44, y, 1.75), .011, sides=6)
            box("oak", (.05, .10, .16), (s * 1.55, y, ARM + .18), turned(0, s * .12, 0), edge=.006)


def cold_set_steel(d, side):
    snow = heaped(d, .40, .10)
    with placed((0, (SOUTH + NORTH) / 2, 0)):
        ripple("lime", 2 * HALF, NORTH - SOUTH, snow, 22, 50)
    for a, b in zip(POSTS, POSTS[1:]):
        for s in (-1, 1):
            for v in (.55, b - a - .55):
                box("stone_cut", (1.36, .20, .26), (s * 1.02, a + v, .47), edge=.02)
            for layer in range(3):
                for k in range(8 - layer):          # bars across the sleepers, layer upon layer
                    x = s * 1.02 + (k - (7 - layer) / 2) * .155
                    y = (a + b) / 2 + d.uniform(-.05, .05)
                    box("iron_forged", (.085, b - a - .62, .085), (x, y, .645 + layer * .092), turned(0, 0, d.uniform(-.006, .006)), edge=.010)
    for s in (-1, 1):       # snow on the arms and icicles under them
        for y in POSTS:
            with placed((s * .95, y, ARM + .18)):
                ripple("lime", 1.25, .20, lambda u, v: .075 * max(0, 1 - (v / .1) ** 4) * (1 + .3 * math.sin(7 * u + y)) * min(1, (.625 - abs(u)) / .1), 14, 6)
            for k in range(9):
                long = d.uniform(.06, .26)
                lathe("lime", [(0, -long), (.016, 0), (0, 0)], (s * (.42 + .13 * k), y + d.uniform(-.05, .05), ARM), sides=6)


def looks():
    with moving("states_mark", (0, 0, .2), states=" ".join(STATES)):
        box("stone_cut", (.1, .1, .1))
    for name in STATES[1:]:
        with moving(f"goods_{name}", (0, 0, 0), state=name):
            beds(globals()[name])


def make():
    beds(rims)
    beds(troughs)
    feed()
    crane()
    lane()
    looks()
    mark("port_belt_in_1", (0, -6.0, 1.0))
    mark("way_in_1_1", (0, -5.0, 1.0), wait=1)
    mark("way_in_1_2", (0, -4.4, 1.0), at=.1)
    mark("port_belt_out_1", (0, 6.0, 1.0))
    mark("way_out_1_1", (0, 4.4, 1.0), at=.1)
    mark("port_pipe_in_1", (-3.0, -6.0, 2.5))
    diet(SAME, small=.2, thin=.004, grid=.5)
