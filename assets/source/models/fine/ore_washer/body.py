"""Ore comes on the belt from the south and slides over a steel tongue into an open drum of oak slats. The drum turns with its
lowest part in the water of a stone tank; blades lift the ore and let it roll back while water falls on it from a slit in
a copper pipe under the beam. Scoops at the north end throw the clean ore into a tray, and down a chute to the belt in the
north-west. Mud sinks into a sump in the north-east, where a wheel of bronze scoops lifts it to the other belt.

The drive shaft ends at a bevel wheel on either side. Each drives a line shaft on the wall of the tank, and both turn the
drum by its toothed hoop; the eastern one carries the scoop wheel. The numbers that goods and parts share are in way.py.
"""
import random

from ore_washer.way import *
from parts.machine import *
from parts.works import *
from power.common import bearing, pipe, pipe_end

WALL = .84                  # top of the tank
WATER = .70
HOOP_Y, MODULE, HOOP, PINION = -2.50, .07, 50, 15
SMALL, LARGE, CUT = 12, 24, .05         # teeth of the bevel wheels


def make():
    tank()
    drum()
    drive_()
    water()
    frame()
    chutes()
    scoop_wheel()
    lever(-3.35, -3.1, 0)
    for key, size in (("ore_a", .15), ("ore_b", .17), ("ore_c", .13)):
        lumps(key, 11, WAYS[key][0], size, "cobble", ord(key[-1]))
    lumps("mud", 5, WAYS["mud"][0], .13, "earth", 3)
    belt_in("belt_in_1", 0, -6.0, 2.25)
    belt_out("belt_out_1", -2.0, 6.0, 1.05)
    belt_out("belt_out_2", 2.0, 6.0, 1.05)
    mark("slot_drive", (-3.4, 0, SHAFT))
    mark("slot_mount", (-2.9, -4.2, 2.2))
    mark("slot_key_part", (2.6, -2.9, 1.5))
    mark("port_belt_in_1", (0, -6, 1))
    mark("way_in_1_1", (0, -3.75, 1.0), wait=True)
    mark("way_in_1_2", (0, -3.0, .84))
    mark("port_belt_out_1", (-2, 6, 1))
    mark("way_out_1_1", (-.5, 4.0, 1.95))
    mark("way_out_1_2", (-2.0, 4.86, 1.13))
    mark("port_belt_out_2", (2, 6, 1))
    mark("way_out_2_1", (2.0, 4.2, 1.85))
    mark("way_out_2_2", (2.0, 4.90, 1.13))
    same(iron_cast="iron_forged", steel="iron_forged", oak_dark="oak", cobble="stone_cut")


def tank():
    box("stone_cut", (4.9, 7.9, .16), (0, 0, .08), edge=.03)
    box("stone_cut", (1.7, 1.5, .16), (2.35, 3.95, .08), edge=.03)
    for s in (-1, 1):
        long, y = (7.5, 0) if s < 0 else (6.55, -.475)
        flat_wall("stone_cut", long, WALL - .24, .44, .30, .78, (s * 2.14, y, .16), turned(0, 0, -s * pi / 2))
        for i in range(8 if s < 0 else 7):
            box("stone_cut", (.56, .93, .10), (s * 2.14, -3.28 + .937 * i, WALL - .05), edge=.022)
    flat_wall("stone_cut", 3.84, .44, .40, .22, .74, (0, -3.72, .16))
    box("stone_cut", (3.84, .50, .10), (0, -3.72, .65), edge=.022)
    flat_wall("stone_cut", 3.3, .52, .40, .26, .74, (-.28, 3.72, .16), turned(0, 0, pi))
    box("stone_cut", (3.3, .50, .10), (-.28, 3.72, .73), edge=.022)
    box("liquid", (3.84, 7.2, .04), (0, 0, WATER), edge=0)
    # the sump of the mud, open to the tank
    for x, y, long, turn in ((1.45, 4.30, .80, pi / 2), (2.38, 4.62, 1.50, pi), (3.24, 3.90, 1.50, pi / 2)):
        flat_wall("stone_cut", long, .44, .24, .22, .5, (x, y, .16), turned(0, 0, turn))
        box("stone_cut", (.34, long + .1, .09) if turn == pi / 2 else (long + .1, .34, .09), (x, y, .645), edge=.02)
    box("earth", (1.60, 1.40, .30), (2.35, 3.90, .30), edge=.06)
    box("liquid", (1.60, 1.40, .03), (2.35, 3.90, .50), edge=0)


def blade(y, a, long, deep, slant):
    """An iron blade along the inside of the drum."""
    r = R - .07 - deep / 2
    with placed((0, y, 0), turned(0, a, 0)):
        box("iron_cast", (.05, long, deep), (0, 0, -r), turned(0, 0, slant), edge=.012)


def drum():
    with moving("drum", (0, 0, AXIS), spin="y", ratio=TURN):
        n = 30
        for k in range(n):
            a = 2 * pi * (k + .5) / n
            with placed(turn=turned(0, a, 0)):
                box("oak", (.17, NORTH - SOUTH - .05, .075), (0, 0, R - .035), edge=.014)
        for y in (-3.22, -1.50, -.50, .50, 1.50, 3.22):
            tube("iron_forged", (0, y - .075, 0), (0, y + .075, 0), R + .065, R + .003, 72, .012)
            for k in range(n):
                a = 2 * pi * (k + .5) / n
                rivet(((R + .065) * math.sin(a), y, (R + .065) * math.cos(a)), towards((math.sin(a), 0, math.cos(a))), .024)
        for y in (-3.27, 3.27):                     # a bronze lip at either mouth
            tube("bronze", (0, y - .03, 0), (0, y + .03, 0), R + .09, R - .10, 72, .012)
        gear("iron_cast", HOOP, MODULE, .20, (0, HOOP_Y, 0), X90, spokes=0, bore=R + .003, hub=R + .05)
        for i in range(5):                          # blades that lift the ore and push it on
            for k in range(5):
                blade(-2.6 + 1.05 * i, 2 * pi * (k + .5 * (i % 2)) / 5, .80, .20, .30)
        for k in range(6):                          # the scoops at the end
            a = 2 * pi * (k + .25) / 6
            blade(2.62, a, .95, .32, 0)
            with placed((0, 2.62, 0), turned(0, a, 0)):
                box("iron_cast", (.20, .95, .04), (.11, 0, -(R - .07 - .30)), turned(0, -.5, 0), edge=.01)
    for y in (-3.22, 3.22):                         # it rolls on four wheels in the water
        for x in (-.95, .95):
            z = AXIS - math.sqrt((R + .065 + .22) ** 2 - x * x)
            with moving(f"roller_{'n' if y > 0 else 's'}{'e' if x > 0 else 'w'}", (x, y, z), spin="y", ratio=-TURN * (R + .065) / .22):
                lathe("iron_cast", [(0, -.09), (.215, -.09), (.22, -.08), (.22, .08), (.215, .09), (0, .09)], turn=X90, sides=32, edge=.006)
                rod("steel", (0, -.19, 0), (0, .19, 0), .05, 12)
            for s in (-1, 1):
                beam("iron_forged", (x, y + s * .15, .16), (x, y + s * .15, z + .09), .16, .06, edge=.01)


def drive_():
    far = CUT * LARGE / 2
    for name, x, s in (("west", WEST, -1), ("east", EAST, 1)):
        apex = (x, 0, SHAFT)
        inner = abs(x) + far * .62
        with moving(f"main_shaft_{name}", (0, 0, SHAFT), spin="x", ratio=-1.0):
            rod("iron_forged", (s * inner, 0, 0), (s * 3.96, 0, 0), .0465, 16)
            bevel("bronze", SMALL, LARGE, CUT, (x, 0, 0), (s, 0, 0), (0, -s, 0), bore=.045)
            coupling(s, 4.0)
        stand(s * 3.42, 0, braced=True)
        north = 3.30 if s < 0 else WHEEL_Y + .22
        with moving(f"line_shaft_{name}", (x, 0, SHAFT), spin="y", ratio=-LINE):
            rod("iron_forged", (0, -3.25, 0), (0, north if s > 0 else 1.5, 0), .06, 16)
            bevel("iron_cast", LARGE, SMALL, CUT, (0, 0, 0), (0, -s, 0), (s, 0, 0), gap=True, bore=.06)
            gear("iron_cast", PINION, MODULE, .24, (0, HOOP_Y, 0), X90, spokes=5, bore=.06, hub=.14, phase=pi / PINION)
            lathe("bronze", [(0, 0), (.10, 0), (.08, .05), (0, .06)], (0, -3.25, 0), towards((0, -1, 0)), sides=20)
        for y in (-3.0, -1.55, 1.25) if s < 0 else (-3.0, -1.55, 1.25, 2.55):
            bearing((x, y, SHAFT), "y", .06, .17, .17)
            box("oak", (.42, .30, SHAFT - .17 - WALL), (x, y, (WALL + SHAFT - .17) / 2), edge=.02)
            for q in (-1, 1):
                box("iron_forged", (.44, .04, .05), (x, y + q * .135, WALL + .06), edge=.006)


def water():
    top, low = 5.02, 4.70
    pipe_end((-2.0, -6.0, 2.5), (0, -1, 0))
    pipe([(-2.0, -5.86, 2.5), (-2.0, -4.95, 2.5), (-2.0, -4.95, top), (0, -4.95, top), (0, 2.1, top)], bend=.45,
         rings=(((-2, -5.3, 2.5), (0, 1, 0)), ((-2, -4.95, 3.1), (0, 0, 1)), ((-2, -4.95, 4.4), (0, 0, 1)), ((-1, -4.95, top), (1, 0, 0)), ((0, -3.2, top), (0, 1, 0))))
    lathe("bronze", [(0, 0), (.19, 0), (.19, .06), (.10, .10), (.05, .16), (0, .18)], (0, 2.08, top), towards((0, 1, 0)), sides=28)
    # the valve at the foot of the pipe, with its wheel
    lathe("bronze", [(.15, -.16), (.23, -.16), (.23, -.10), (.19, -.06), (.19, .06), (.23, .10), (.23, .16), (.15, .16)], (-2.0, -4.95, 3.55), sides=32, edge=.006)
    rod("steel", (-2.0, -5.10, 3.55), (-2.0, -5.40, 3.55), .028, 12)
    gear("iron_cast", 20, .024, .05, (-2.0, -5.40, 3.55), X90, spokes=5, bore=.028)
    stand_ = [(-2.0, -4.95, 0), (-2.0, -4.95, 2.30)]
    beam("oak", *stand_, .20, edge=.02)
    box("stone_cut", (.40, .40, .20), (-2.0, -4.95, .10), edge=.03)
    # under the beam the pipe opens into a long slit between two copper lips
    for s in (-1, 1):
        solid("copper_old", [[(s * .13, y, top - .10), (s * .155, y, top - .10), (s * .065, y, low), (s * .045, y, low)][::s] for y in (-1.95, 0, 1.95)], sharp=30)
        beam("bronze", (s * .060, -1.97, low + .01), (s * .060, 1.97, low + .01), .03, .05, edge=.006)
    for y in (-1.95, 1.95):
        plate("copper_old", [(-.155, 0), (.155, 0), (.065, -.32), (-.065, -.32)], .03, (0, y, top - .10), FRONT, edge=.004)
    for y in (-1.5, -.5, .5, 1.5):
        tube("bronze", (0, y - .035, top), (0, y + .035, top), PIPE_RING, PIPE_RING - .03, 32, .005)
        for s in (-1, 1):
            beam("iron_forged", (s * .10, y, top + .12), (s * .10, y, 5.32), .05, .014, edge=.003)
    with while_runs("water_slit"):
        for i in range(4):          # from the slit onto the drum, and through it between the hoops
            y = -1.47 + .98 * i
            falling([(0, y, low + .03), (0, y, 4.40), (.01, y, 4.10), (.02, y, AXIS + R + .02)], .90, .07, 3 + i, across=(0, 1, 0), folds=9)
        d = random.Random(6)        # round the outside in strands of all widths, and off the flanks into the tank
        for s in (-1, 1):
            for i in range(26):
                y, begin = -2.15 + 4.5 * (i + d.uniform(.1, .9)) / 26, d.choice((.10, .25, .7, 1.1, 1.3))
                if min(abs(y - h) for h in (-1.5, -.5, .5, 1.5)) < .11:
                    continue
                leave = d.uniform(1.35, 1.95)           # where it lets go of the drum
                arc = [begin + (leave - begin) * k / 5 for k in range(6)]
                path = [(s * (R + .03) * math.sin(a), y, AXIS + (R + .03) * math.cos(a)) for a in arc]
                x, z = path[-1][0], path[-1][2]
                path += [(x + s * .02, y, z - (z - WATER) * q) for q in (.35, .7, 1.0)]
                falling(path, d.choice((.05, .07, .10, .16, .24)), .035, 20 + i * 2 + s, across=(0, 1, 0), folds=2)
        for i in range(5):          # inside, among the ore
            falling([(.05 * (i % 3 - 1), -2.0 + i, AXIS + R - .12), (.06, -2.0 + i, 2.6), (.03, -2.0 + i, AXIS - R + .2)], .42, .05, 50 + i, across=(0, 1, 0), folds=5)


PIPE_RING = .20


def frame():
    """Two trestles of oak over the ends and the beam that carries the pipe."""
    top = 5.36
    for y in (-4.25, 4.78):
        for s in (-1, 1):
            foot, head = V((s * 3.15, y, .22)), V((s * 1.55, y, top))
            box("stone_cut", (.60, .56, .24), (s * 3.17, y, .12), edge=.03)
            timber("oak", foot, head, .32, .32, .03, .35)
            # braces up to the cross beam
            a = foot.lerp(head, .68)
            timber("oak", a, (s * .62, y, top - .02), .16, .18, .018, .1)
            bolt(a + V((0, -.17 if y < 0 else .17, .03)), towards((0, -1 if y < 0 else 1, 0)), .07, "bronze")
            # the corner is bound in bronze
            for q in (-1, 1):
                box("bronze", (.46, .025, .40), (s * 1.62, y + q * .178, top + .10), edge=.008)
                for bx, bz in ((-.15, -.10), (.15, -.10), (-.15, .12), (.15, .12)):
                    bolt((s * 1.62 + bx, y + q * .19, top + .10 + bz), towards((0, q, 0)), .05, "iron_forged")
        timber("oak", (-2.05, y, top + .14), (2.05, y, top + .14), .32, .32, .03, .30)
        for s in (-1, 1):
            box("bronze", (.05, .36, .36), (s * 2.06, y, top + .14), edge=.014)
    timber("oak", (0, -4.60, top + .10), (0, 5.10, top + .10), .30, .28, .03, .35)
    for y, s in ((-4.25, 1), (4.78, -1)):
        timber("oak", (0, y + s * 1.15, top), (0, y + s * .10, top - .95), .18, .16, .016, .08)
        timber("oak", (-1.95, y, top - .98), (1.95, y, top - .98), .20, .22, .02, .2)


def chutes():
    # the tongue of steel between the belt and the drum
    solid("steel", [[(-.36, y, z), (.36, y, z), (.36, y, z - .025), (-.36, y, z - .025)][::-1] for y, z in ((-3.64, .945), (-3.40, .90), (-3.02, .80))], sharp=30)
    for s in (-1, 1):
        solid("iron_forged", [[(s * .36, y, z - .025), (s * .385, y, z - .025), (s * .385, y, z + .13), (s * .36, y, z + .13)][::-s] for y, z in ((-3.64, .945), (-3.40, .90), (-3.02, .80))], sharp=30)
    # the tray that catches the clean ore inside the drum, and its chute
    trough([TRAY, BEND - V((0, .25, -.06)), BEND], .84, .26)
    trough([BEND + V((.18, -.14, -.02)), BEND.lerp(WASHED, .5), WASHED], .62, .24)
    for y, z in ((3.56, 2.06),):
        for s in (-1, 1):
            beam("iron_forged", (s * .50, y, .74), (s * .50, y, z), .07, edge=.01)
        beam("iron_forged", (-.56, y, z - .02), (.56, y, z - .02), .07, edge=.01)
    p = BEND.lerp(WASHED, .62)
    beam("oak", (p.x, p.y, 0), (p.x, p.y, p.z - .06), .16, edge=.016)
    box("stone_cut", (.34, .34, .16), (p.x, p.y, .08), edge=.025)
    # the chute of the mud starts inside the scoop wheel
    trough([MUD, MUD.lerp(MUD_OUT, .5), MUD_OUT], .50, .20)
    for s in (-1, 1):
        beam("iron_forged", (2.0 + s * .32, 4.62, .68), (2.0 + s * .32, 4.62, 1.34), .06, edge=.01)
    with while_runs("mud_on_chute"):
        a, b = MUD + V((0, .05, .035)), MUD_OUT + V((0, 0, .03))
        falling([a, a.lerp(b, .5), b], .40, .035, 77, "earth", across=(1, 0, 0), folds=5)


def scoop_wheel():
    """Ten bronze scoops between two iron hoops, open to the north, where the chute reaches in."""
    with moving("scoop_wheel", (EAST, WHEEL_Y, SHAFT), spin="y", ratio=-LINE):
        r = WHEEL_R
        lathe("iron_cast", [(.055, -.10), (.15, -.10), (.17, -.06), (.17, .06), (.15, .10), (.055, .10)], (0, -.27, 0), X90, sides=24)
        for y in (-.27, .27):
            tube("iron_forged", (0, y - .025, 0), (0, y + .025, 0), r + .02, r - .07, 56, .006)
        for k in range(5):
            a = 2 * pi * k / 5
            beam("iron_forged", (.12 * math.sin(a), -.27, .12 * math.cos(a)), ((r - .04) * math.sin(a), -.27, (r - .04) * math.cos(a)), .09, .04, edge=.01)
        for k in range(10):
            with placed(turn=turned(0, 2 * pi * k / 10, 0)):
                plate("bronze", [(-.16, 0), (.13, .03), (.15, .06), (-.13, .035), (-.17, -.16), (-.20, -.16)], .50, (.02, 0, r - .03), FRONT, edge=.006)
                for y in (-.235, .235):
                    plate("bronze", [(-.19, -.16), (-.15, .03), (.14, .05), (.02, -.08)], .02, (.02, y, r - .03), FRONT, edge=.004)
