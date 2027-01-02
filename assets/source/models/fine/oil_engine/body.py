"""Two oak beams on a stone bridge of pointed arches. In the south each draws the piston of a bronze cylinder, in the
north each pushes a crank of the same axle, a quarter round apart. The great wheel on that axle turns the pinion of the
drive shaft that leaves west. Behind the cylinders two copper boilers stand on a brick burner house, with two slim stacks. Three oil burners
blow their flames into its doors, fed from a copper tank that stands high on a trestle in the west.
"""
from parts.machine import *
from parts.works import while_runs
from power.common import pipe, pipe_end, tiles, ridge
from oil_engine import sizes as s

X = -4.6                                 # where the great wheel stands
CYL = s.PIVOT_Y - s.ARM                  # y of the cylinders


def make():
    bridge()
    cylinders()
    crank()
    for side, (x, lead) in s.SIDES.items():
        beam_(side, x, lead)
    burner()
    burners()
    stacks()
    drive_()
    hall()
    gallery()


def bridge():
    for x in (-3.0, 0.0, 3.0):
        box("stone_cut", (.9, 2.6, .5), (x, s.PIVOT_Y, .25), edge=.04)
        for y in (-1.0, 1.0):
            for k in range(17):
                box("stone_cut", (.62, .66, .494), (x, s.PIVOT_Y + y, .50 + .50 * k + .247), edge=.018)
        pointed_stones("stone_cut", 1.34, 6.9, .34, .60, (x, s.PIVOT_Y, 0), turned(0, 0, pi / 2), sharp=.8, stones=7)
        box("stone_cut", (.80, 2.8, .36), (x, s.PIVOT_Y, 9.18), edge=.05)
    for x in (-3.0, 0.0, 3.0):
        small_bearing((x, s.PIVOT_Y, s.PIVOT_Z), (1, 0, 0), bore=.11, size=3.2, h=.2)
        box("iron_cast", (.34, 1.0, .40), (x, s.PIVOT_Y, s.PIVOT_Z - .42), edge=.04)
    for y in (-1.45, .45):
        beam("oak", (-3.4, s.PIVOT_Y + y + .5, 8.86), (3.4, s.PIVOT_Y + y + .5, 8.86), .24, edge=.015)


def cylinders():
    for x, _ in s.SIDES.values():
        box("stone_cut", (2.0, 2.0, 2.4), (x, CYL, 1.2), edge=.08)
        box("stone_cut", (2.2, 2.2, .25), (x, CYL, 2.52), edge=.05)
        lathe("bronze", [(.62, 2.65), (.74, 2.65), (.74, 2.85), (.62, 2.92), (.62, 5.6), (.74, 5.67), (.74, 5.9), (.2, 6.05), (.10, 6.2), (.10, 6.25)], (x, CYL, 0), sides=48)
        for z in (3.5, 4.3, 5.0):
            lathe("iron_forged", [(.62, z - .08), (.66, z - .06), (.66, z + .06), (.62, z + .08)], (x, CYL, 0), sides=48)
        for k in range(12):
            a = 2 * pi * k / 12
            nut((x + .68 * math.cos(a), CYL + .68 * math.sin(a), 5.9), None, .06)


def beam_(side, x, lead):
    t = s.beam(lead)
    with moving(f"beam_{side}", (x, s.PIVOT_Y, s.PIVOT_Z), turned(t, 0, 0), swings=True):
        line = [(-s.ARM - .3, -.18), (-1.0, -.40), (1.0, -.40), (s.ARM + .3, -.18), (s.ARM + .3, .18), (1.0, .42), (-1.0, .42), (-s.ARM - .3, .18)]
        plate("oak", line, .34, (0, 0, 0), SIDE, edge=.03)
        for y in (-2.8, -1.4, 0, 1.4, 2.8):
            box("iron_forged", (.40, .14, .95 - abs(y) * .15), (0, y, 0), edge=.012)
        rod("steel", (-.45, 0, 0), (.45, 0, 0), .10, 20)
        for y in (-s.ARM, s.ARM):
            rod("steel", (-.34, y, 0), (.34, y, 0), .075, 16)
    y0, z0 = s.pin(lead)
    top = (s.PIVOT_Y + s.ARM * math.cos(t), s.PIVOT_Z + s.ARM * math.sin(t))
    with moving(f"pitman_{side}", (x, y0, z0), swings=True):
        for q in (-.25, .25):
            beam("iron_forged", (q, 0, 0), (q, top[0] - y0, top[1] - z0), .09, .18, edge=.012)
            for y, z in ((0, 0), (top[0] - y0, top[1] - z0)):
                tube("bronze", (q - .07, y, z), (q + .07, y, z), .19, .085, 28, .006)
        for f in (.33, .66):
            beam("iron_forged", (-.25, (top[0] - y0) * f, (top[1] - z0) * f), (.25, (top[0] - y0) * f, (top[1] - z0) * f), .08, edge=.008)
    front = (s.PIVOT_Y - s.ARM * math.cos(t), s.PIVOT_Z - s.ARM * math.sin(t))
    with moving(f"piston_{side}", (x, CYL, front[1]), swings=True):
        rod("steel", (0, 0, 6.1 - front[1] - 1.3), (0, 0, -.2), .085, 20)
        box("iron_forged", (.55, .30, .24), (0, 0, -.2), edge=.02)
        for q in (-.22, .22):
            beam("iron_forged", (q, 0, -.2), (q, 0, .12), .08, edge=.01)


def crank():
    with moving("crank", (0, s.CRANK_Y, s.CRANK_Z), spin="x", ratio=1 / 3):
        for a, b in ((X - .5, -2.1), (-1.3, 1.3), (2.1, 3.7)):
            rod("iron_forged", (a, 0, 0), (b, 0, 0), .15, 16)
        for x, lead in s.SIDES.values():
            y, z = s.pin(lead)
            y, z = y - s.CRANK_Y, z - s.CRANK_Z
            rod("steel", (x - .45, y, z), (x + .45, y, z), .082, 20)
            for q in (-.42, .42):
                plate("iron_forged", hull([(0, 0, .30), (y, z, .17)], 14), .12, (x + q, 0, 0), SIDE, edge=.012)
                plate("iron_cast", hull([(0, 0, .24), (-y * .9, -z * .9, .46)], 14), .12, (x + q, 0, 0), SIDE, edge=.012)
        gear("iron_cast", s.WHEEL, s.M, .22, (X, 0, 0), Y90, spokes=8, bore=.14, hub=.45, phase=pi / s.WHEEL)
        tube("iron_forged", (X - .2, 0, 0), (X + .2, 0, 0), 2.62, 2.34, 96, .02)
    for x in (-3.3, 0.0, 4.0):
        small_bearing((x, s.CRANK_Y, s.CRANK_Z), (1, 0, 0), bore=.16, size=4.2, h=.3)
        box("stone_cut", (.6, 1.5, s.CRANK_Z - .45), (x, s.CRANK_Y, (s.CRANK_Z - .45) / 2), edge=.08)
        box("stone_cut", (.75, 1.7, .22), (x, s.CRANK_Y, s.CRANK_Z - .42), edge=.05)


def drive_():
    with moving("main_shaft", (0, 0, SHAFT), spin="x", ratio=-1.0):
        lathe("iron_forged", [(0, -8.96), (.047, -8.96), (.047, -3.9), (0, -3.9)], turn=Y90, sides=8, edge=.002)
        coupling(-1, 9.0)
        gear("iron_forged", s.PINION, s.M, .26, (X, 0, 0), Y90, spokes=0, bore=.047, hub=.2)
    for x in (-8.4, -5.6, -4.0):
        stand(x, 0, braced=x < -8)


def burner():
    """A long brick house with three pointed fire doors to the south, two tall copper boilers on it."""
    y = -7.0
    for x in (-3.6, 3.6):
        box("brick_fire", (.45, 2.4, 2.2), (x, y, 1.1), edge=.02)
    flat_wall("brick_fire", 7.65, 2.2, .4, .22, .5, (0, y + 1.0, 0))
    for x in (-2.4, 0, 2.4):
        pointed_stones("stone_cut", 1.2, .9, .28, .45, (x, y - 1.0, 0), sharp=.8, stones=7)
        box("stone_cut", (.30, .45, .90), (x - .74, y - 1.0, .45), edge=.03)
        box("stone_cut", (.30, .45, .90), (x + .74, y - 1.0, .45), edge=.03)
        plate("fire", [(-.58, 0), (.58, 0), (.55, .95), (.30, 1.38), (0, 1.58), (-.30, 1.38), (-.55, .95)], .04, (x, y - .75, .02), FRONT, edge=0)
        mark("fire_1", (x, y - 1.05, .7)) if x == 0 else None
    box("stone_cut", (7.9, 2.7, .28), (0, y, 2.34), edge=.06)
    for x in (-2.1, 2.1):
        lathe("copper_old", [(1.05, 2.48), (1.18, 2.9), (1.18, 5.4), (1.02, 6.0), (.62, 6.45), (.25, 6.62), (.22, 6.9), (0, 6.9)], (x, y, 0), sides=56)
        for z in (2.95, 4.1, 5.35):
            lathe("iron_forged", [(1.175, z - .08), (1.21, z - .06), (1.21, z + .06), (1.175, z + .08)], (x, y, 0), sides=56)
            for k in range(28):
                a = 2 * pi * k / 28
                rivet((x + 1.21 * math.cos(a), y + 1.21 * math.sin(a), z), towards((math.cos(a), math.sin(a), 0)), .028)
        pipe([(x, y, 6.85), (x, y, 7.5), (math.copysign(1.7, x), CYL, 7.5), (math.copysign(1.7, x), CYL, 6.2)], radius=.14, bend=.45)
    pipe_end((-4.5, -9.0, 2.5), (0, -1, 0))
    pipe([(-4.5, -8.86, 2.5), (-4.5, -5.9, 2.5), (-5.7, -4.55, 4.9), (-6.9, -4.55, 4.9), (-6.9, -4.55, 4.3)], bend=.3)


def burners():
    """Bronze bowls on iron legs before the fire doors, each with its valve, and the tank that feeds them."""
    y = -8.35
    for n, x in enumerate((-2.4, 0, 2.4)):
        lathe("iron_cast", [(0, 0), (.24, 0), (.22, .05), (.06, .12), (.05, .42), (0, .42)], (x, y, 0), sides=20)
        lathe("bronze", [(.05, -.24), (.20, -.22), (.25, -.10), (.25, .10), (.19, .26), (.13, .30), (.13, .22), (.17, .08), (.17, -.08), (0, -.12)], (x, y, .60), towards((0, 1, 0)), sides=28)
        with while_runs(f"flame_{n + 1}"):
            lathe("fire", [(.12, .24), (.19, .42), (.15, .68), (.06, .95), (0, 1.10)], (x, y, .60), towards((0, 1, .10)), sides=14)
            for a in (.4, 2.5, 4.4):
                lathe("fire", [(.06, .25), (.09, .45), (.04, .72), (0, .85)], (x + .08 * math.cos(a), y, .60 + .08 * math.sin(a)), towards((.16 * math.cos(a), 1, .16 * math.sin(a) + .12)), sides=8)
        pipe([(x, y - .18, .60), (x, y - .40, .60), (x, y - .40, .30)], radius=.045, bend=.08)
        with placed((x, y - .40, .84)):
            rod("iron_forged", (0, 0, -.20), (0, 0, 0), .018, 8)
            lathe("bronze", [(.10, -.015), (.13, 0), (.10, .015), (.10, -.015)], sides=24)
            for k in range(3):
                beam("bronze", (0, 0, 0), (.11 * math.cos(2.09 * k), .11 * math.sin(2.09 * k), 0), .025, .015, edge=.003)
        box("bronze", (.13, .13, .15), (x, y - .40, .58), edge=.02)
    pipe([(2.4, y - .40, .28), (-6.0, y - .40, .28), (-6.0, -4.3, .28), (-6.9, -4.3, .28), (-6.9, -4.3, 3.2)], radius=.06, bend=.2, rings=[((q, y - .40, .28), (1, 0, 0)) for q in (-3.6, -1.2, 1.2)])
    # the tank on its trestle; a strip of glass shows that there is oil in it
    with placed((-6.9, -4.3, 0)):
        for sx in (-1, 1):
            for sy in (-1, 1):
                box("stone_cut", (.42, .42, .25), (sx * .55, sy * .55, .125), edge=.03)
                beam("oak", (sx * .55, sy * .55, .25), (sx * .45, sy * .55, 3.05), .18, edge=.014)
            beam("oak", (sx * .45, -.75, 3.10), (sx * .45, .75, 3.10), .20, .18, edge=.014)
            beam("oak", (sx * .54, -.55, .7), (sx * .46, .55, 2.7), .10, .12, edge=.010)
        lathe("copper", [(0, -.82), (.38, -.80), (.62, -.70), (.66, -.60), (.66, .60), (.62, .70), (.38, .80), (0, .82)], (0, 0, 3.80), X90, sides=40)
        for y_ in (-.5, 0, .5):
            tube("iron_forged", (0, y_ - .05, 3.80), (0, y_ + .05, 3.80), .685, .655, 40, .004)
        lathe("bronze", [(.16, 0), (.18, .10), (.20, .12), (.20, .17), (0, .22)], (0, .25, 4.42), sides=20)


def stacks():
    for x in (-7.2, 7.2):
        box("stone_cut", (1.8, 1.8, 1.6), (x, -7.2, .8), edge=.08)
        lathe("brick_laid", [(.72, 1.6), (.44, 17.2)], (x, -7.2, 0), sides=24)
        for z in (4, 7, 10, 13, 16):
            r = .72 - .28 * (z - 1.6) / 15.6
            tube("iron_forged", (x, -7.2, z - .09), (x, -7.2, z + .09), r + .05, r - .02, 28, .006)
        lathe("stone_cut", [(.30, 17.2), (.66, 17.3), (.66, 17.5), (.48, 17.6), (.30, 17.6)], (x, -7.2, 0), sides=8, edge=.02)
        for k in range(8):
            a = 2 * pi * (k + .5) / 8
            rod("iron_forged", (x + .5 * math.cos(a), -7.2 + .5 * math.sin(a), 17.5), (x + .5 * math.cos(a), -7.2 + .5 * math.sin(a), 18.5), .05, 8)
        lathe("slate", [(.72, 18.45), (.30, 19.1), (.05, 19.75), (0, 19.9)], (x, -7.2, 0), sides=8)
        pipe([(x, -7.2, 2.0), (math.copysign(3.4, x), -7.2, 2.0)], radius=.30, bend=.3, surface="iron_cast")
        mark("smoke_1" if x < 0 else "smoke_2", (x, -7.2, 18.4))


def hall():
    """An open roof on eight oak posts over the burner house and its boilers, ridge from west to east."""
    y0, y1, eave, top, half = -8.7, -5.0, 8.0, 10.8, 5.0
    mid = (y0 + y1) / 2
    for x in (-half, -1.7, 1.7, half):
        for y in (y0, y1):
            box("stone_cut", (.55, .55, .5), (x, y, .25), edge=.05)
            beam("oak", (x, y, .5), (x, y, eave), .28, edge=.02)
        beam("oak", (x, y0, eave), (x, y1, eave), .22, edge=.015)
        beam("oak", (x, mid, eave), (x, mid, top - .1), .2, edge=.015)
        for y in (y0, y1):
            beam("oak", (x, y, eave), (x, mid, top), .2, edge=.015)
    for y in (y0, y1):
        beam("oak", (-half - .3, y, eave), (half + .3, y, eave), .24, edge=.015)
        for x in (-half, -1.7, 1.7):
            span = (half - 1.7) if x != -1.7 else 3.4
            line = [(x + .14, 6.0)] + [(x + .14 + (span - .28) / 2 + a, 6.0 + b) for a, b in pointed(span - .28, 0, 10, .75)] + [(x + span - .14, 6.0)]
            sweep("iron_forged", [(px, y, pz) for px, pz in line], rect(.07, .09), edge=.008)
    slope = math.atan2(top - eave, (y1 - y0) / 2)
    run = math.hypot(top - eave, (y1 - y0) / 2) + .35
    for side, turn in ((y0, 0.0), (y1, pi)):
        with placed((0, mid, 0), turned(0, 0, turn)):
            tiles("tile_clay", [(-half - .45, 0), (half + .45, 0), (half + .45, run), (-half - .45, run)], wide=.42, show=.36, long=.66,
                  place=(0, -(y1 - y0) / 2 - .35 * math.cos(slope), eave + .18 - .35 * math.sin(slope)), turn=turned(slope))
    beam("iron_forged", (-half - .5, mid, top + .30), (half + .5, mid, top + .30), .22, .12, edge=.03)
    for x in (-half - .5, half + .5):
        lathe("bronze", [(0, 0), (.14, .05), (.06, .18), (.12, .28), (0, .55)], (x, mid, top + .34), sides=10)


def gallery():
    """A railed walk beside the beams' axle, on brackets from the bridge."""
    z = 9.55
    for x, out in ((-3.45, -1), (3.45, 1)):
        box("oak", (.9, 3.0, .10), (x + out * .45, s.PIVOT_Y, z), edge=.01)
        for y in (-1.3, 1.3):
            beam("oak", (x, s.PIVOT_Y + y, z - .8), (x + out * .75, s.PIVOT_Y + y, z - .08), .14, edge=.012)
        xx = x + out * .86
        for i in range(9):
            y = s.PIVOT_Y - 1.45 + 2.9 * i / 8
            rod("iron_forged", (xx, y, z), (xx, y, z + 1.05), .025, 8)
        beam("oak", (xx, s.PIVOT_Y - 1.5, z + 1.08), (xx, s.PIVOT_Y + 1.5, z + 1.08), .09, .06, edge=.012)
