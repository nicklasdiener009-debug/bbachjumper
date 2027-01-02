"""Rail station, 16 x 15 x 34 m. x east, y north, z up. One track runs south to north through an open vault of seven
pointed arches on oak columns; platforms a metre high on both sides carry the belts. A tiled gable stands over each
end, the southern one with the station clock in a toothed ring; only narrow tiled aisles run along the sides, so that
trains, gantry and goods are seen from above. The gantry runs on rails and is hauled by a rope from a capstan that the
drive reaches by a line shaft. In the north a clock tower (east) and a water tank on a braced trestle (west) that
feeds the pipe. Semaphore, buffer and filling arm."""
import math
import random

from mathutils import Vector as V

from farmfar.yard import bucket
from parts.house import *
from parts.machine import SHAFT, belt_in, belt_out, shaft
from power.common import pipe_end

COL = 6.9
FRAMES = (-15.6, -10.8, -6.0, -1.2, 3.6, 8.4, 13.2)
EAVES, PITCH = 6.45, 38
HIGH = 6.0                              # the line shafts
APEX_CENTRE, APEX_DROP = 2.0, 1.48      # the arch: two arcs, centres 2 m past the middle at this height
RADIUS = math.hypot(COL + APEX_CENTRE, 6.3 - APEX_DROP)
TIP, BLADE = -16.3, 2.3                 # the points: where their blades end, how long they are
STAND = (1.72, TIP + .25)               # what sets them
HOOD, HOOD_PITCH = 7.0, 44              # the tiled gables at both ends


def track():
    d = random.Random(2)
    box("cobble", (4.2, 33.6, .08), (0, 0, .02), edge=0)
    y = -16.5
    while y < 15.0:
        box("oak_dark", (2.3, .24, .12), (0, y, .09), turned(0, 0, d.uniform(-.015, .015)), edge=.010, rounds=1)
        y += .62
    for x in (-.74, .74):
        box("steel", (.075, 31.8, .03), (x, -1.1, .235), edge=.006, rounds=1)
        box("iron_forged", (.028, 31.8, .08), (x, -1.1, .185), edge=0)
    for x in (-.74, .74):                                    # the buffer
        beam("oak", (x, 15.35, .12), (x, 15.35, 1.15), .24, .24, edge=.016)
        beam("oak", (x, 16.25, .12), (x, 15.45, .90), .20, .16, edge=.012)
        lathe("leather", [(0, 0), (.20, 0), (.24, .08), (.20, .17), (0, .20)], (x, 15.22, .95), towards((0, -1, 0)), sides=24, edge=.008)
    beam("oak", (-1.15, 15.35, .95), (1.15, 15.35, .95), .26, .30, edge=.020)


def points():
    """Trap points in front of the southern gate: a runaway wagon is led off the line. The disc turns as they are set."""
    for s in (-1, 1):
        with moving(f"blade_{s + 1}", (s * .63, TIP + BLADE, 0), blade=s):
            plate("steel", [(-.030, 0), (.030, 0), (.030, -.5), (s * .030, -BLADE), (s * .012, -BLADE), (-.030, -.5)], .075, (0, 0, .175), edge=.004)
        line = [(s * .63, TIP + BLADE + .02, .205), (s * .63 + .10, TIP + BLADE + .9, .205), (s * .63 + .34, TIP + BLADE + 1.9, .205)]
        sweep("steel", line[:2] if s > 0 else line, rect(.06, .07), edge=.004)
        box("iron_cast", (.34, .30, .03), (s * .66, TIP + BLADE, .155), edge=.005)
        for k in range(3):                                   # the chairs the blades slide on
            box("iron_cast", (.36, .16, .022), (s * .60, TIP + .15 + k * .62, .153), edge=.004)
    with moving("stretcher", (0, TIP + .25, .19), slide=1):
        rod("iron_forged", (-.66, 0, 0), (1.62, 0, 0), .022, 10)
        for x in (-.58, .58):
            box("bronze", (.10, .09, .07), (x, 0, 0), edge=.008)
    x, y = STAND
    box("oak_dark", (.9, .5, .14), (x - .1, y, .10), edge=.010)
    lathe("iron_cast", [(0, 0), (.20, 0), (.19, .06), (.10, .14), (.075, .62), (.11, .66), (0, .66)], (x, y, .17), sides=24)
    with moving("stand", (x, y, .83), stand=1):
        rod("iron_forged", (0, 0, -.1), (0, 0, 1.35), .028, 12)
        beam("iron_forged", (0, 0, .06), (.10, -.52, .18), .05, .035, edge=.006)
        lathe("iron_cast", [(0, -.10), (.09, -.07), (.11, 0), (.09, .07), (0, .10)], (.10, -.55, .185), X90, sides=18)
        plate("tile_clay", circle(.27, 32), .025, (0, 0, 1.15), X90, edge=.004)
        for q in (-.020, .020):
            plate("bronze", circle(.13, 24), .016, (0, q, 1.15), X90, edge=.003)
        plate("bronze", [(0, .30), (-.11, .12), (.11, .12)], .03, (0, 0, 1.28), X90, edge=.003)


def platforms():
    for s in (-1, 1):
        x0, x1 = sorted((s * 2.15, s * 7.55))
        for x, turn in ((s * 2.15, pi / 2), (s * 7.55, pi / 2)):
            flat_wall("stone_cut", 32.0, .86, .24, .29, .85, (x + s * (.12 if abs(x) < 4 else -.12), 0, 0), turned(0, 0, turn))
        for y in (-15.9, 15.9):
            flat_wall("stone_cut", x1 - x0 - .5, .86, .24, .29, .8, ((x0 + x1) / 2, y, 0))
        box("cobble", (x1 - x0 - .4, 31.6, .80), ((x0 + x1) / 2, 0, .42), edge=0)
        # planks on top, a gap left for the way of the belts at x +-4
        for a, b in ((x0, min(s * 3.6, s * 4.4)), (max(s * 3.6, s * 4.4), x1)):
            planks(a, b, -16.0, 16.0, 1.0, .08, .34, "x", nails=False, seed=5 + s)
        box("stone_cut", (.34, 32.0, .12), (s * 2.28, 0, .95), edge=.016, rounds=1)      # the edge stones
        x = s * 4.0
        for q in (-.34, .34):
            box("oak", (.09, 30.4, .16), (x + q, 0, .99), edge=.008, rounds=1)
        box("leather", (.56, 30.4, .02), (x, 0, .985), edge=0)
        y = -14.8
        while y < 15.0:
            rod("oak", (x - .30, y, .93), (x + .30, y, .93), .055, 10)
            y += .50
        belt_in(f"belt_in_{1 if s < 0 else 2}", x, -17.0, 1.75)
        belt_out(f"belt_out_{1 if s < 0 else 2}", x, 17.0, 1.75)


def arch_z(x):
    return APEX_DROP + math.sqrt(RADIUS ** 2 - (abs(x) + APEX_CENTRE) ** 2)


def arch(side, more=0.0, n=14, y=0.0):
    """The line of half an arch, from the column head to the tip; more: this far outside it."""
    a0, a1 = math.asin((6.3 - APEX_DROP) / RADIUS), math.acos(APEX_CENTRE / RADIUS)
    r = RADIUS + more
    return [(side * (r * math.cos(a0 + (a1 - a0) * i / n) - APEX_CENTRE), y, APEX_DROP + r * math.sin(a0 + (a1 - a0) * i / n)) for i in range(n + 1)]


def frames():
    top = arch_z(0)
    for k, y in enumerate(FRAMES):
        for s in (-1, 1):
            post(s * COL, y, 1.0, 6.18, .28, stone=.24)
            box("stone_cut", (.42, .42, .10), (s * COL, y, 6.23), edge=.018, rounds=1)      # the springer
            box("iron_forged", (.38, .38, .05), (s * COL, y, 6.30), edge=.006, rounds=1)
            sweep("oak", arch(s, 0, y=y), rect(.30, .26), edge=.016)
            sweep("iron_forged", arch(s, .165, y=y), rect(.03, .18), edge=.004)             # the strap on its back
            for i in range(1, 14, 2):
                x, _, z = arch(s, .182, y=y)[i]
                for q in (-.055,) if i % 4 == 1 else (.055,):
                    rivet((x, y + q, z), towards((s * .5, 0, .9)), .018)
            # outrigger and brace that carry the aisle roof
            beam("oak", (s * 6.95, y, 6.36), (s * 7.86, y, 5.93), .14, .12, edge=.010)
            beam("oak", (s * 7.00, y, 5.52), (s * 7.62, y, 6.00), .10, .09, edge=.008)
        rod("iron_forged", (-6.33, y, 7.25), (6.33, y, 7.25), .024, 10)                         # the collar tie that holds the thrust
        rod("iron_forged", (0, y, 7.25), (0, y, top - .12), .018, 8)
        lathe("bronze", [(0, -.14), (.05, -.11), (.10, -.02), (.08, .05), (0, .07)], (0, y, 7.23), sides=16)
        box("iron_forged", (.30, .30, .34), (0, y, top - .02), edge=.02, rounds=1)             # the shoe at the tip
    for s in (-1, 1):
        beam("oak", (s * COL, -15.8, 6.42), (s * COL, 13.4, 6.42), .22, .22, edge=.014)
        for x in (3.5,):                                      # purlins
            z = arch_z(x) + .17
            beam("oak", (s * x, -15.6, z), (s * x, 13.2, z), .16, .18, edge=.012)
        beam("steel", (s * 6.55, -16.2, 5.05), (s * 6.55, 13.6, 5.05), .12, .16, edge=.008)         # the gantry's rails
        for y in FRAMES:
            beam("iron_forged", (s * COL, y, 4.5), (s * 6.55, y, 4.96), .10, .08, edge=.006)
    beam("oak", (0, -15.6, top + .18), (0, 13.2, top + .18), .18, .22, edge=.014)
    # the spine: a narrow tiled roof along the tips of the arches, open below, with a lantern of cresting on top
    eaves = top + .02
    with placed((0, -1.2, 0), turned(0, 0, pi / 2)):
        ridge = gable_roof("tile", 25.6, 3.0, eaves, 40, over=.30, ends=0, rafters=False, most=3600, boards=True, seed=11)
    for side in (-1, 1):
        beam("oak", (side * 1.5, -14.0, arch_z(1.5) + .22), (side * 1.5, 11.6, arch_z(1.5) + .22), .16, .18, edge=.012)
        for y in FRAMES:
            beam("oak", (side * 1.5, y, arch_z(1.5) + .1), (side * 1.5, y, eaves - .02), .14, .14, edge=.010)
    y = -12.8
    while y < 11.0:
        with placed((0, y, ridge + .09), turned(0, 0, pi / 2)):
            pointed_frame("iron_forged", .60, .16, .05, .04, turn=X90, steps=5, edge=0)
        y += 1.60
    for i, y in enumerate(FRAMES[:-1]):                       # wind braces in the bays, under the purlins
        for s in (-1, 1):
            z = arch_z(3.5) + .10
            for a, b in ((y + .12, y + 1.3), (y + 4.68, y + 3.5)):
                beam("oak", (s * 3.5, a, z - 1.0 + .62), (s * 3.5, b, z), .09, .09, edge=.006)


def aisles():
    """Narrow tiled roofs along both sides, one to a bay, outside the arches: the goods under them stay in sight."""
    pitch = 33
    for i, y in enumerate(FRAMES[:-1]):
        a, b = y + .07, y + 4.73
        a, b = max(a, -14.55), min(b, 12.15)
        for s in (-1, 1):
            with placed(turn=turned(0, 0, pi / 2)):
                side = -s
                plane = slope_plane(side * 7.82, 6.03, pitch, side)
                x0, x1 = a, b
                outline = [(x0, -.12), (x1, -.12), (x1, 1.20), (x0, 1.20)]
                cover("tile", plane, outline, (), 1100, 3 + i * 2 + s)
                under_roof(plane, outline, (), .74, wide=.075)
            z = 6.03 + 1.20 * math.sin(math.radians(pitch))
            x = 7.82 - 1.20 * math.cos(math.radians(pitch))
            beam("oak", (s * x, a, z - .06), (s * x, b, z - .06), .12, .16, edge=.010)
            beam("oak", (s * 7.72, y + .02, 5.99), (s * 7.72, y + 4.78, 5.99), .10, .12, edge=.008)
            for e in (a, b):                                  # verge boards and a finial on each
                beam("oak_dark", (s * 7.90, e, 6.00), (s * (x - .02), e, z + .05), .06, .16, edge=.006)
                lathe("bronze", [(0, 0), (.05, .03), (.015, .09), (.03, .14), (0, .26)], (s * x, e, z + .05), sides=8)


def toothed_ring(surface, teeth, module, inside, thick, place, turn):
    r = teeth * module / 2
    flank = ((-.62, r - 1.2 * module), (-.30, r + .7 * module), (-.18, r + module), (.18, r + module), (.30, r + .7 * module), (.62, r - 1.2 * module))
    line = [(q * math.cos(a), q * math.sin(a)) for i in range(teeth) for f, q in flank for a in (2 * pi * (i + f / 1.3) / teeth,)]
    plate(surface, line, thick, place, turn, holes=[circle(inside, 48)], edge=.006)


def hoods():
    """The tiled gables over both ends, their tracery between arch and rafters, the clock in the southern one."""
    t = math.tan(math.radians(HOOD_PITCH))
    ridge = HOOD + 7.6 * t
    for y, face in ((-15.6, -1), (13.2, 1)):
        with placed((0, y, 0), turned(0, 0, pi / 2)):
            gable_roof("tile", 1.20, 15.2, HOOD, HOOD_PITCH, over=.34, ends=.30, rafters=True, most=5200, step=.6, boards=True, seed=5 + face)
        front = y + face * .30
        for s in (-1, 1):
            beam("oak", (s * 7.55, front, HOOD - .28), (0, front, ridge - .46), .24, .26, edge=.016)       # principal rafters, under the boards
            beam("oak", (s * 6.85, y, 6.55), (s * 7.66, y, 6.82), .20, .24, edge=.014)
            beam("oak", (s * 6.98, y, 5.35), (s * 7.50, y, 6.62), .14, .12, edge=.010)
            beam("oak", (s * 6.9, y, 6.3), (s * 6.95, front, HOOD - .25), .16, .16, edge=.010)
            for x in (1.9, 3.3, 4.7):                        # mullions with a pointed head between each pair
                lo, hi = arch_z(x) + .10, HOOD + (7.6 - x) * t - .36
                beam("oak", (s * x, front, lo), (s * x, front, hi), .12, .14, edge=.008)
            for a, b in ((1.9, 3.3), (3.3, 4.7)):
                m, w = (a + b) / 2, b - a
                spring = HOOD + (7.6 - b) * t - .36 - w * .9
                if spring > arch_z(a) + .1:
                    pointed_frame("oak_dark", w - .26, w * .12, .09, .08, (s * m, front, spring), X90, steps=8, edge=.006)
        z = ridge - .02
        lathe("bronze", [(0, -.45), (.10, -.30), (.07, -.02), (.16, .08), (.05, .20), (.035, .42), (.08, .50), (0, .66)], (0, front + face * .02, z), sides=12)
    # the clock
    y, z = -15.95, 12.42
    toothed_ring("bronze", 44, .050, .90, .12, (0, y, z), X90)
    plate("lime", circle(.93, 56), .06, (0, y + .02, z), X90, edge=.004)
    tube("iron_forged", (0, y - .02, z), (0, y - .075, z), .93, .84, 56)
    tube("bronze", (0, y - .02, z), (0, y - .055, z), .56, .52, 48)
    for i in range(12):
        a = pi / 6 * i
        big = .19 if i % 3 == 0 else .12
        p = V((math.sin(a), 0, math.cos(a)))
        beam("iron_forged", V((0, y - .03, z)) + p * (.80 - big), V((0, y - .03, z)) + p * .80, .055 if i % 3 == 0 else .03, .02, edge=.003)
    for name, long, wide, ratio, start in (("clock_minute", .76, .06, 1 / 6, .9), ("clock_hour", .50, .09, 1 / 72, -1.0)):
        deep = -.10 if name == "clock_minute" else -.072
        with moving(name, (0, y + deep, z), spin="y", ratio=ratio):
            with placed(turn=turned(0, start)):
                plate("iron_forged", [(-wide / 2, -.16), (wide / 2, -.16), (wide * .35, long * .7), (wide * .9, long * .74), (0, long), (-wide * .9, long * .74), (-wide * .35, long * .7)], .018, turn=X90, edge=.002)
    lathe("bronze", [(0, 0), (.08, 0), (.07, .04), (0, .07)], (0, y - .11, z), towards((0, -1, 0)), sides=20)
    for a in (-2.35, -pi / 2 - .0, pi / 2, 2.35, 0.0):        # spokes that hold the ring in the gable
        p = V((math.sin(a), 0, math.cos(a)))
        end = V((0, y + .12, z)) + p * 1.05
        far = V((0, y + .12, z)) + p * 1.9
        far.z = min(max(far.z, arch_z(far.x) + .1), HOOD + (7.6 - abs(far.x)) * t - .35)
        beam("oak", end, far, .12, .10, edge=.008)
    # north: a plain cogwheel as the guild's sign
    gear("oak_dark", 36, .056, .12, (0, 13.5, 12.42), X90, spokes=8, hub=.18)


def tower_walls(x, y, z0, z1, w, surface, course, long):
    for turn in (0, pi / 2, pi, -pi / 2):
        with placed((x, y, z0), turned(0, 0, turn)):
            flat_wall(surface, w - .12, z1 - z0, .12, course, long, (0, -w / 2 + .06, 0))
    for sx in (-1, 1):
        for sy in (-1, 1):
            beam("oak", (x + sx * w / 2, y + sy * w / 2, z0), (x + sx * w / 2, y + sy * w / 2, z1), .17, .17, edge=.012)
    for turn in (0, pi / 2, pi, -pi / 2):
        with placed((x, y, 0), turned(0, 0, turn)):
            box("stone_cut", (w + .20, .20, .16), (0, -w / 2, z1), edge=.018, rounds=1)


def window(x, y, turn, face, low, high, wide, glow=False):
    with placed((x, y, 0), turned(0, 0, turn)):
        with placed((0, -face - .03, 0), X90):
            spring = high - tip(wide, 0, .9)
            line = [(-wide / 2, low), (wide / 2, low)] + pointed(wide, spring, 8, .9)[::-1]
            plate("fire" if glow else "iron_forged", line, .03, edge=0)
            sweep("stone_cut", [(px, z, .05) for px, z in [(-wide / 2, low)] + pointed(wide, spring, 8, .9) + [(wide / 2, low)]], rect(.11, .11))
            box("stone_cut", (wide + .34, .14, .20), (0, low - .06, .05), edge=.012, rounds=1)
            box("iron_forged", (.028, high - low - .08, .03), (0, (high + low) / 2 - .04, .04), edge=0)
            box("iron_forged", (wide, .028, .03), (0, spring, .04), edge=0)


def clock_tower():
    x, y = 6.55, 15.25
    tower_walls(x, y, 0, 1.6, 2.24, "stone_cut", .30, .55)
    tower_walls(x, y, 1.6, 8.0, 2.02, "brick_laid", .15, .42)
    tower_walls(x, y, 8.0, 10.0, 2.26, "brick_laid", .15, .42)
    for turn in (0, pi / 2, pi, -pi / 2):
        with placed((x, y, 0), turned(0, 0, turn)):
            for q in (-.8, 0, .8):                            # corbels under the jetty
                beam("oak", (q, -1.0, 7.45), (q, -1.16, 7.93), .12, .12, edge=.008)
        window(x, y, turn, 1.01, 3.2, 5.6, .66)
        for q in (-.45, .45):
            with placed((x, y, 0), turned(0, 0, turn)):
                window(q, 0, 0, 1.13, 8.3, 9.75, .50, glow=True)
    z = 11.0                                                  # the clock stage: a gable on every face
    tower_walls(x, y, 10.0, 11.9, 1.96, "brick_laid", .15, .42)
    for turn in (0, pi / 2, -pi / 2, pi):
        with placed((x, y, 0), turned(0, 0, turn)):
            toothed_ring("bronze", 32, .044, .60, .08, (0, -1.02, z), X90)
            plate("lime", circle(.62, 40), .04, (0, -1.01, z), X90, edge=.003)
            for i in range(12):
                a = pi / 6 * i
                p = V((math.sin(a), 0, math.cos(a)))
                beam("iron_forged", V((0, -1.04, z)) + p * .46, V((0, -1.04, z)) + p * .56, .03, .015, edge=.002)
            for a, long in ((-1.0, .34), (.9, .50)):
                beam("iron_forged", (0, -1.065, z), (math.sin(a) * long, -1.065, z + math.cos(a) * long), .045, .014, edge=.002)
    with placed((x, y, 0)):
        hip_roof("tile", 2.0, 2.0, 12.0, 67, over=.20, rafters=False, most=2400)
    lathe("bronze", [(0, -.2), (.13, 0), (.04, .12), (.09, .24), (.03, .36), (.02, .55), (0, .62)], (x, y, 14.30), sides=12)


def water_tower():
    x, y = -6.55, 15.25
    tower_walls(x, y, 0, 1.6, 2.24, "stone_cut", .30, .55)
    box("stone_cut", (2.10, 2.10, .14), (x, y, 1.50), edge=.02, rounds=1)          # the base is filled and capped
    legs = [(sx, sy) for sx in (-1, 1) for sy in (-1, 1)]
    for sx, sy in legs:                                       # a braced trestle of oak, drawn in towards the top
        beam("oak", (x + sx * .98, y + sy * .98, 1.6), (x + sx * .80, y + sy * .80, 8.3), .24, .24, edge=.018)
        box("iron_forged", (.34, .34, .12), (x + sx * .98, y + sy * .98, 1.68), edge=.01, rounds=1)
    for turn in (0, pi / 2, pi, -pi / 2):
        with placed((x, y, 0), turned(0, 0, turn)):
            for z0, z1 in ((1.75, 4.95), (4.95, 8.2)):
                w0, w1 = .98 - .18 * (z0 - 1.6) / 6.7, .98 - .18 * (z1 - 1.6) / 6.7
                beam("oak", (-w1, -w1, z1), (w1, -w1, z1), .16, .18, edge=.010)
                line = [(q * t, -(w0 + (w1 - w0) * f), z0 + (z1 - z0) * f) for q in (-1,) for t, f in ((w0, 0),)]
                for q in (-1, 1):                              # a pointed arch in every bay
                    path = [(q * (w0 - (w0 - .02) * math.sin(pi / 2 * i / 8) ** 1.6), -(w0 + (w1 - w0) * i / 8), z0 + (z1 - z0 - .12) * math.sin(pi / 2 * i / 8)) for i in range(9)]
                    sweep("iron_forged", path, rect(.07, .07), edge=.004)
    gear("iron_cast", 24, .045, .08, (x, y - .93, 4.95), X90, spokes=6)
    # the tank: coopered, hooped, on a floor of joists
    for q in (-.7, -.24, .24, .7):
        beam("oak", (x - 1.15, y + q, 8.45), (x + 1.15, y + q, 8.45), .16, .20, edge=.012)
    z0, z1, r = 8.56, 11.7, 1.06
    for i in range(32):
        a, b = 2 * pi * i / 32 + .006, 2 * pi * (i + 1) / 32 - .006
        pts = [(x + q * math.cos(t), y + q * math.sin(t)) for q, t in ((r, a), (r, b), (r - .07, b), (r - .07, a))]
        finish(raw([(p, q_, z0) for p, q_ in pts] + [(x + (p - x) * .95, y + (q_ - y) * .95, z1) for p, q_ in pts],
                   [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (4, 5, 6, 7), (3, 2, 1, 0)]), "oak", None, .006, rounds=1, grain=2)
    for z in (8.72, 9.35, 10.25, 11.5):
        q = r * (1 - .05 * (z - z0) / (z1 - z0))
        tube("iron_forged", (x, y, z - .05), (x, y, z + .05), q + .022, q - .01, 48)
        box("iron_forged", (.14, .06, .13), (x, y - q - .02, z), edge=.008, rounds=1)
    lathe("tile_clay", [(1.18, 0), (1.20, .04), (.86, .55), (.45, 1.25), (.08, 2.05), (0, 2.08)], (x, y, z1 - .02), sides=16)
    for k in range(16):
        a = 2 * pi * k / 16
        sweep("iron_forged", [(x + q * math.cos(a), y + q * math.sin(a), z1 + h) for q, h in ((1.21, .03), (.87, .56), (.46, 1.26), (.09, 2.06))], rect(.035, .035))
    lathe("bronze", [(0, -.1), (.12, .04), (.04, .14), (.08, .24), (.02, .36), (0, .7)], (x, y, z1 + 2.04), sides=12)
    # the level gauge: a float's pointer on a brass scale, on the south face
    box("bronze", (.16, .03, 2.5), (x + .45, y - 1.03, 10.0), edge=.005, rounds=1)
    for i in range(11):
        box("iron_forged", (.09 if i % 5 == 0 else .05, .012, .022), (x + .45, y - 1.05, 9.0 + i * .2), edge=0)
    with moving("tank_gauge", (x + .45, y - 1.09, 9.0), motion="level", axis="z", rise=2.0):
        plate("iron_forged", [(-.16, 0), (-.04, -.07), (.10, -.05), (.10, .05), (-.04, .07)], .03, turn=X90, edge=.004)
    # the pipe down to the yard's line
    sweep("copper", [(x + .2, y - .2, 8.56), (x + .2, y - .2, 3.6), (x + .6, y - .2, 2.8), (-5.2, y - .2, 2.5)], circle(.09, 16))
    lathe("iron_forged", [(.09, -.04), (.15, -.04), (.15, .04), (.09, .04)], (x + .2, y - .2, 8.3), sides=20)
    gear("bronze", 16, .022, .03, (x + .2, y - .36, 4.0), X90, spokes=4)


def drive():
    for s in (-1, 1):
        x = s * 7.35
        with moving(f"drive_{'west' if s < 0 else 'east'}", (s * 7.6, 0, SHAFT), spin="x", ratio=-1.0):
            shaft(.40, ())
        with moving(f"bevel_low_{s + 1}", (s * 7.12, 0, SHAFT), spin="x", ratio=-1.0):
            gear("iron_cast", 20, .022, .07, turn=Y90, spokes=4)
        with moving(f"upright_{s + 1}", (s * 6.92, 0, 0), spin="z", ratio=-1.0):
            gear("iron_cast", 20, .022, .07, (0, 0, SHAFT - .22), spokes=4)
            rod("iron_forged", (0, 0, SHAFT - .3), (0, 0, HIGH - .2), .045, 8)
            gear("iron_cast", 20, .022, .07, (0, 0, HIGH - .22), spokes=4)
        with moving(f"line_{s + 1}", (s * 6.70, 0, HIGH), spin="y", ratio=-1.0 * s):
            rod("iron_forged", (0, -.3, 0), (0, 14.05, 0), .045, 8)
            gear("iron_cast", 20, .022, .07, (0, .22, 0), X90, spokes=4)
            gear("iron_cast", 20, .022, .07, (0, 13.92, 0), X90, spokes=4)
        for y in FRAMES:
            if y > 0:
                box("iron_cast", (.34, .12, .10), (s * 6.78, y, HIGH - .10), edge=.010, rounds=1)
        for z in (2.6, 4.2):
            box("iron_cast", (.30, .14, .10), (s * 7.05, .0, z), edge=.010, rounds=1)
        box("stone_cut", (.60, .50, .50), (s * 6.95, 0, 1.25), edge=.020, rounds=1)
        # the capstan in the north and the sheave in the south, and the rope that hauls the gantry
        with moving(f"capstan_{s + 1}", (s * 6.92, 13.70, 0), spin="z", ratio=-1.0):
            rod("iron_forged", (0, 0, 5.2), (0, 0, HIGH - .2), .045, 8)
            gear("iron_cast", 20, .022, .07, (0, 0, HIGH - .22), spokes=4)
            lathe("oak", [(.05, -.09), (.22, -.09), (.22, -.06), (.17, -.04), (.17, .04), (.22, .06), (.22, .09), (.05, .09)], (0, 0, 5.40), sides=28)
        with moving(f"sheave_{s + 1}", (s * 6.92, -15.0, 5.40), spin="z", ratio=-1.0):
            lathe("iron_cast", [(.04, -.07), (.20, -.07), (.20, -.05), (.17, -.03), (.17, .03), (.20, .05), (.20, .07), (.04, .07)], sides=28)
            for a in range(4):
                beam("iron_forged", (0, 0, .075), (.17 * math.cos(a * pi / 2), .17 * math.sin(a * pi / 2), .075), .03, .015, edge=0)
        rod("iron_forged", (s * 6.92, -15.0, 5.15), (s * 6.92, -15.0, 5.50), .035, 8)
        for y in (-15.0, 13.70):
            box("iron_cast", (.45, .24, .10), (s * 6.77, y, 5.13), edge=.012, rounds=1)
        for q in (-.19, .19):
            rod("rope", (s * (6.92 + q), -15.0, 5.40), (s * (6.92 + q), 13.70, 5.40), .017, 8)


def gantry():
    Y = -3.6
    with moving("gantry", (0, Y, 5.62), gantry=(7.0, 0.0)):
        for q in (-.38, .38):
            box("oak", (13.3, .16, .24), (0, q, 0), edge=.016, rounds=1)
            box("bronze", (13.3, .09, .03), (0, q, .134), edge=.004, rounds=1)
            line = [(-6.3, q, -.12), (-3.6, q, -.55), (3.6, q, -.55), (6.3, q, -.12)]
            sweep("iron_forged", line, rect(.06, .07), edge=.006)
            xs = (-3.6, -2.4, -1.2, 0, 1.2, 2.4, 3.6)
            for x in xs:
                rod("iron_forged", (x, q, -.55), (x, q, -.10), .024, 8)
                box("bronze", (.09, .09, .06), (x, q, -.55), edge=.01, rounds=1)
            for a, b in zip(xs, xs[1:]):
                rod("iron_forged", (a, q, -.55) if a < 0 else (a, q, -.12), (b, q, -.12) if a < 0 else (b, q, -.55), .015, 6)
        for x in (-6.55, 6.55):
            s = math.copysign(1, x)
            box("oak", (.34, 1.24, .12), (x, 0, -.105), edge=.016, rounds=1)
            for q in (-.42, .42):                               # the horns that hold each axle
                for side in (-.145, .145):
                    plate("iron_forged", [(-.13, -.16), (.13, -.16), (.07, -.40), (0, -.43), (-.07, -.40)], .025, (x + side, q, 0), SIDE, edge=.004)
            beam("iron_forged", (x + s * .10, 0, -.11), (s * 6.73, 0, -.20), .09, .06, edge=.006)      # the clamp on the hauling rope
            box("iron_forged", (.08, .16, .09), (s * 6.71, 0, -.22), edge=.008, rounds=1)
    for i, x in enumerate((-6.55, 6.55)):
        for k, q in enumerate((-.42, .42)):
            with moving(f"wheel_{i * 2 + k + 1}", (x, Y + q, 5.27), gantry=(7.0, 0.0), roll=.14):
                for side in (-.10, .10):
                    lathe("iron_cast", [(0, -.012), (.17, -.012), (.17, .012), (0, .012)], (side, 0, 0), Y90, sides=24, edge=.004)
                gear("bronze", 14, .018, .05, (math.copysign(.21, x) * -1, 0, 0), Y90, spokes=0)
                rod("iron_forged", (-math.copysign(.24, x), 0, 0), (math.copysign(.17, x), 0, 0), .028, 10)
                lathe("iron_cast", [(0, -.09), (.14, -.09), (.14, .09), (0, .09)], turn=Y90, sides=24, edge=.006)
    with moving("trolley", (-1.0, Y, 5.94), gantry=(7.0, 3.2)):
        box("oak", (1.00, 1.00, .12), (0, 0, .05), edge=.016, rounds=1)
        for x in (-.36, .36):
            for q in (-.38, .38):
                lathe("iron_cast", [(0, -.045), (.095, -.045), (.095, .045), (0, .045)], (x, q, -.04), X90 if False else Y90 @ turned(pi / 2) if False else X90, sides=18, edge=.004)
        for q in (-.30, .30):                                   # the winding gear: the trolley's two cheeks and drum
            plate("iron_forged", [(-.34, 0), (.34, 0), (.16, .44), (0, .52), (-.16, .44)], .04, (0, q, .11), X90, edge=.006)
        lathe("oak", [(0, -.27), (.13, -.27), (.13, .27), (0, .27)], (0, 0, .40), X90, sides=24, edge=.006)
        for q in (-.14, -.07, 0, .07, .14):
            tube("rope", (0, q - .028, .40), (0, q + .028, .40), .155, .12, 24)
        gear("bronze", 30, .019, .045, (0, -.38, .40), X90, spokes=5)
        gear("iron_cast", 10, .019, .055, (.385, -.38, .40), X90, spokes=0)
        rod("iron_forged", (.385, -.45, .40), (.385, -.30, .40), .03, 10)
        for x in (-.12, .12):
            rod("rope", (x, 0, .30), (x, 0, -2.17), .018, 8)
        lathe("iron_forged", [(0, -.10), (.13, -.06), (.13, .06), (0, .10)], (0, 0, -2.20), X90, sides=20, edge=.008)
        for a in (-1, 1):
            for b in (-1, 1):
                rod("iron_forged", (0, 0, -2.28), (a * .46, b * .36, -2.77), .014, 8)
        crate((0, 0, -3.44), (1.0, .80, .65), 0.0, seed=44)


def pipe_and_signals():
    for y0, y1, name in ((-17.0, -12.0, "in"), (6.6, 17.0, "out")):
        tube("copper", (-5.2, y0 + (1.35 if y0 < 0 else 0), 2.5), (-5.2, y1 - (1.35 if y0 > 0 else 0), 2.5), .14, .11, 24)
        y = y0 + (1.5 if y0 < 0 else .02)
        while y < y1 - (1.4 if y0 > 0 else 0):
            lathe("iron_forged", [(.14, -.04), (.19, -.04), (.19, .04), (.14, .04)], (-5.2, min(y1 - .04, max(y0 + .04, y)), 2.5), X90, sides=24)
            y += 2.6
        for y in (y0 + 1.6, (y0 + y1) / 2, y1 - (1.7 if y0 > 0 else 1.0)):
            beam("oak", (-5.2, y, 1.0), (-5.2, y, 2.36), .12, .12, edge=.008)
        end = math.copysign(17.0, y0 if y0 < 0 else y1)      # its end stands over the belt, where the yard's pipe comes
        k = math.copysign(1, end)
        pipe_end((-4.0, end, 2.5), (0, k, 0))
        sweep("copper", [(-4.0, end - k * .10, 2.5), (-4.0, end - k * .34, 2.5), (-4.1, end - k * .50, 2.5), (-4.95, end - k * .95, 2.5), (-5.15, end - k * 1.1, 2.5), (-5.2, end - k * 1.4, 2.5)], circle(.14, 20))
    post(-5.2, -11.7, 1.0, 3.6, .20, stone=.16)              # the filling arm
    sweep("copper", [(-5.2, -12.0, 2.5), (-5.2, -11.75, 2.7), (-5.2, -11.7, 3.3), (-4.0, -11.7, 3.6), (-2.4, -11.7, 3.6), (-2.0, -11.7, 3.4), (-1.9, -11.7, 3.0)], circle(.11, 16))
    rod("iron_forged", (-5.2, -11.7, 3.6), (-2.6, -11.7, 3.6), .018, 8)
    lathe("leather", [(.11, 0), (.14, -.10), (.11, -.45), (.14, -.55)], (-1.9, -11.7, 3.0), sides=20)
    # the signal mast with its semaphore, which the yard raises when it works
    x, y = 2.75, -14.2
    post(x, y, 1.0, 7.4, .22, stone=.22)
    lathe("bronze", [(0, 0), (.14, 0), (.05, .12), (.08, .22), (0, .46)], (x, y, 7.4), sides=12)
    with moving("semaphore", (x, y - .17, 7.0), motion="signal", axis="y", side=-1):
        plate("oak_dark", [(.25, -.06), (-1.15, -.16), (-1.45, 0), (-1.15, .16), (.25, .06)], .06, turn=X90, edge=.008)
        sweep("bronze", [(px, -.04, pz) for px, pz in ((-.3, -.07), (-1.14, -.12), (-1.34, 0), (-1.14, .12), (-.3, .07))], rect(.03, .02))
        lathe("iron_forged", [(0, -.06), (.09, -.06), (.09, .04), (0, .06)], turn=towards((0, -1, 0)), sides=20, edge=.006)
        gear("bronze", 18, .018, .03, (0, -.075, 0), X90, spokes=4)
    lantern((x, y - .2, 5.4), number=1, hang=.12, big=1.4)
    # the water clock on the western platform
    x, y = -2.9, 5.0
    box("stone_cut", (.70, .70, .30), (x, y, 1.15), edge=.020, rounds=1)
    lathe("copper", [(0, 0), (.30, 0), (.34, .45), (.30, .90), (.10, 1.0), (0, 1.0)], (x, y, 1.30), sides=28, edge=.008)
    plate("bronze", circle(.42, 40), .05, (x, y, 2.75), turned(0, 0, pi / 2) @ X90, edge=.008)
    beam("iron_forged", (x, y, 2.3), (x, y, 2.75), .05, .05, edge=.004)
    beam("iron_forged", (x + .03, y, 2.75), (x + .03, y + .22, 2.95), .02, .035, edge=.002)


def life():
    d = random.Random(8)
    for s in (-1, 1):
        for y in (-12.8, -8.4, -3.4, 5.6, 10.6):
            x = s * d.uniform(5.3, 6.1)
            for k in range(d.randint(3, 6)):
                px, py = x + d.uniform(-.55, .55), y + (k - 2) * .75
                kind = d.randrange(3)
                if kind == 0:
                    barrel((px, py, 1.0), .30, .82)
                elif kind == 1:
                    crate((px, py, 1.0), (.75, .60, .55), d.random(), seed=k)
                    if d.random() < .5:
                        crate((px, py, 1.56), (.55, .45, .40), d.random(), seed=k + 9)
                else:
                    sack((px, py, 1.0), .6, d.random() * 6, "linen", seed=k)
        for y in (-13.2, -3.6, 6.0):                        # benches and lamps
            planks(s * 2.9 - .20, s * 2.9 + .20, y - .9, y + .9, 1.48, .06, .14, "y")
            for q in (-.75, .75):
                beam("oak", (s * 2.9, y + q, 1.0), (s * 2.9, y + q, 1.43), .36, .08, edge=.008)
        for y in FRAMES[1::2]:
            lantern((s * 6.2, y, 3.6), number=2 if (s > 0 and y == FRAMES[1]) else None, hang=.35, big=1.3)
            beam("iron_forged", (s * COL, y, 3.95), (s * 6.15, y, 3.98), .05, .03, edge=.003)
    bucket(-3.2, 6.4, 1.0)


def make():
    track()
    points()
    platforms()
    frames()
    aisles()
    hoods()
    clock_tower()
    water_tower()
    drive()
    gantry()
    pipe_and_signals()
    life()
