"""River dock, 24 x 10 x 30 m. x east, y north, z up. The river lies along the eastern side, held back by a quay of
dressed stone with oak piles before it. On the quay a great treadwheel, turned by the drive shafts, winds a crane with
two arms under a tiled hood. On the land side a warehouse of timber and brick with an open arcade. Belts run in from
the south and out to the north, the pipe beside the western ones; in the north-east a slipway with rollers."""
import math
import random

from mathutils import Vector as V

from farmfar.yard import bucket
from parts.house import *
from parts.machine import SHAFT, belt_in, belt_out, shaft
from power.common import pipe_end
from river_dock.way import *
from parts.works import fill_dial

CX, CY = 4.0, -2.0                      # the crane


def quay():
    d = random.Random(3)
    paving(-12.0, EDGE - .5, -15.0, 9.0, top=.14, size=1.5, seed=9)
    paving(-12.0, 2.6, 9.0, 15.0, top=.14, size=1.5, seed=10)
    flat_wall("stone_cut", 23.6, 1.10, .50, .36, 1.1, (EDGE - .25, -3.2, -.95), turned(0, 0, pi / 2))
    y = -14.8
    while y < 8.4:
        box("stone_cut", (.66, 1.02, .18), (EDGE - .22, y + .5, .12), edge=.030, rounds=1)       # the coping
        y += 1.04
    for i in range(16):
        y = -14.4 + i * 1.5
        lathe("oak_dark", [(0, -1.0), (.17, -1.0), (.17, .36), (.14, .42), (0, .43)], (EDGE + .24, y, 0), sides=12, edge=.008)
        lathe("iron_forged", [(.175, .18), (.185, .18), (.185, .28), (.175, .28)], (EDGE + .24, y, 0), sides=12)
        if i % 2:
            for k in range(3):                               # fenders of rope
                lathe("leather", [(.05, -.12), (.14, -.06), (.14, .06), (.05, .12)], (EDGE + .50, y + .75 + 0, -.1 - .25 * k + .25), sides=16)
            rod("leather", (EDGE + .1, y + .75, .2), (EDGE + .50, y + .75, .22), .014, 6)
    box("liquid", (3.4, 30.0, .04), (10.3, 0, -.62), edge=0)
    box("earth", (3.4, 30.0, .05), (10.3, 0, -.98), edge=0)
    for y in (-13.0, -8.2, 3.6, 7.6):                        # mooring posts with rope round them
        lathe("iron_cast", [(0, 0), (.22, 0), (.20, .10), (.13, .18), (.13, .50), (.19, .58), (.17, .66), (0, .68)], (EDGE - .75, y, .14), sides=20, edge=.008)
        for k in range(5):
            lathe("leather", [(.132, -.018), (.165, 0), (.132, .018)], (EDGE - .75, y, .42 + .036 * k), sides=20)
    for k in range(11):                                      # the tide staff
        box("bronze", (.02, .22 if k % 5 == 0 else .12, .025), (EDGE + .02, 4.9, -.62 + .08 * k), edge=.003)
    box("oak", (.04, .30, 1.0), (EDGE + .01, 4.9, -.20), edge=.004, rounds=1)


def moorings():
    """Two floats ride on the river at their lines: as the stream takes them the lines rise out of the water and draw taut."""
    for n, (post_, lead, _) in enumerate(LINES):
        sweep("rope", [post_ + V((.15, 0, 0)), post_ + V((.5, 0, .05)), lead], circle(.030, 8))
        for q in (-.09, .09):                                # the fairlead on the coping
            lathe("iron_cast", [(0, 0), (.05, 0), (.045, .03), (.03, .12), (.055, .17), (0, .18)], lead + V((-.10, q, -.18)), sides=14)
        box("iron_cast", (.20, .36, .03), lead + V((-.10, 0, -.185)), edge=.006)
        far = float_at(n, 0)
        for half in (0, 1):
            start, turn = rope(n, half, 0)
            with moving(f"line_{n + 1}_{half + 1}", start, turn, mooring=n, half=half):
                rod("rope", (0, 0, 0), (ROPE, 0, 0), .030, 8)
        with moving(f"float_{n + 1}", far, mooring=n, half=2):
            lathe("oak", [(0, -.52), (.24, -.52), (.32, -.25), (.345, 0), (.32, .25), (.24, .52), (0, .52)], (0, .0, -.10), X90, sides=24, edge=.008)
            for q in (-.36, -.14, .14, .36):
                r = .30 if abs(q) > .2 else .342
                lathe("iron_forged", [(r - .02, -.03), (r + .012, -.03), (r + .012, .03), (r - .02, .03)], (0, q, -.10), X90, sides=24)
            rod("iron_forged", (0, 0, .2), (0, 0, .95), .025, 8)
            plate("tile_clay", [(0, 0), (.42, .13), (0, .26)], .02, (.02, 0, .66), X90, edge=.003)
            tube("iron_forged", (0, -.03, 0), (0, .03, 0), .07, .035, 16)


def belts():
    for x, n in ((-6.0, 1), (6.0, 2)):
        for q in (-.34, .34):
            box("oak", (.09, 28.0, .16), (x + q, 0, .99), edge=.008, rounds=1)
        box("leather", (.56, 28.0, .02), (x, 0, .985), edge=0)
        y = -13.6
        while y < 14.0:
            rod("oak", (x - .30, y, .93), (x + .30, y, .93), .055, 10)
            y += .55
        y = -13.0
        while y < 14.0:
            for q in (-.30, .30):
                beam("oak", (x + q, y, .14), (x + q, y, .93), .11, .11, edge=.008)
            beam("oak", (x - .36, y, .80), (x + .36, y, .80), .07, .10, edge=.006)
            y += 2.6
        belt_in(f"belt_in_{n}", x, -15.0, 1.0)
        belt_out(f"belt_out_{n}", x, 15.0, 1.0)
    for y0, y1 in ((-15.0, -6.0), (6.0, 15.0)):             # the pipe beside the western belts
        k = math.copysign(1, y0)
        end, inner = k * 15.0, k * 6.0
        pipe_end((-6.0, end, 2.5), (0, k, 0))                # its end stands over the belt, where the yard's pipe comes
        sweep("copper", [(-6.0, end - k * .10, 2.5), (-6.0, end - k * .34, 2.5), (-6.1, end - k * .50, 2.5), (-6.95, end - k * .95, 2.5), (-7.15, end - k * 1.1, 2.5), (-7.2, end - k * 1.4, 2.5)], circle(.14, 20))
        tube("copper", (-7.2, end - k * 1.35, 2.5), (-7.2, inner, 2.5), .14, .11, 24)
        for i in range(4):
            lathe("iron_forged", [(.14, -.04), (.19, -.04), (.19, .04), (.14, .04)], (-7.2, end - k * (1.45 + 2.5 * i), 2.5), X90, sides=24)
        for y in (end - k * 2.0, inner + k * 1.2):
            beam("oak", (-7.2, y, .14), (-7.2, y, 2.36), .14, .14, edge=.010)
    sweep("copper", [(-7.2, -6.0, 2.5), (-7.2, -5.6, 2.6), (-7.2, -5.4, 3.3), (-7.2, 5.4, 3.3), (-7.2, 5.6, 2.6), (-7.2, 6.0, 2.5)], circle(.12, 16))


def crane():
    for s in (-1, 1):                                        # the drive shafts
        with moving(f"drive_{'west' if s < 0 else 'east'}", (s * 11.6, 0, SHAFT), spin="x", ratio=-1.0):
            shaft(.40, ())
        for x in (s * 11.0,):
            post(x, .30, .14, SHAFT + .14, .14, stone=.18)
    with moving("line", (0, 0, SHAFT), spin="x", ratio=-1.0):
        rod("iron_forged", (-11.2, 0, 0), (2.0, 0, 0), .046, 8)
        rod("iron_forged", (5.9, 0, 0), (11.2, 0, 0), .046, 8)
        gear("iron_cast", 14, .06, .12, (2.05, 0, 0), Y90, spokes=4)
    for x in (-9.0, -4.0, .8, 7.0, 9.4):
        box("stone_cut", (.45, .55, .9), (x, 0, .55), edge=.020, rounds=1)
        box("iron_cast", (.16, .24, .50), (x, 0, 1.22), edge=.010, rounds=1)
    with moving("treadwheel", (CX - .65, CY + 2.0, 2.45), spin="x", ratio=14.0 / 62.0):
        for x in (-.62, .62):
            lathe("oak", [(1.92, -.07), (2.14, -.07), (2.14, .07), (1.92, .07), (1.92, -.07)], (x, 0, 0), Y90, sides=64, edge=.008)
            for i in range(8):
                a = 2 * pi * i / 8
                beam("oak", (x, 0, 0), (x, 1.95 * math.cos(a), 1.95 * math.sin(a)), .10, .12, edge=.008)
        for i in range(56):                                  # the treads
            a = 2 * pi * i / 56
            box("oak", (1.30, .19, .035), (0, 1.98 * math.cos(a), 1.98 * math.sin(a)), turned(a + pi / 2), edge=.004, rounds=1)
        gear("iron_cast", 62, .06, .10, (-.76, 0, 0), Y90, spokes=8)
        lathe("oak", [(0, -1.0), (.24, -1.0), (.24, 1.0), (0, 1.0)], turn=Y90, sides=24, edge=.010)
        lathe("leather", [(.25, .72), (.29, .74), (.29, .96), (.25, .98)], turn=Y90, sides=24)
    for x in (CX - 1.75, CX + .45):                          # its frame
        for q in (-1.5, 1.5):
            beam("oak", (x, CY + 2.0 + q, .14), (x, CY + 2.0, 2.75), .22, .24, edge=.016)
        box("stone_cut", (.6, 3.7, .24), (x, CY + 2.0, .22), edge=.020, rounds=1)
    post(CX, CY - 1.0, .14, 6.6, .55, stone=.5)              # the mast
    for a in range(4):
        e = V((math.cos(pi / 2 * a), math.sin(pi / 2 * a), 0))
        beam("oak", V((CX, CY - 1.0, .3)) + e * 1.45, V((CX, CY - 1.0, 2.9)) + e * .28, .20, .20, edge=.014)
        box("stone_cut", (.55, .55, .28), (CX + e.x * 1.45, CY - 1.0 + e.y * 1.45, .26), edge=.020, rounds=1)
    sweep("leather", [(CX + .15, CY + 2.0, 2.73), (CX + .10, CY + .6, 4.4), (CX, CY - .62, 6.55)], circle(.028, 8))
    with moving("jib", (CX, CY - 1.0, 6.6), swing=55):
        beam("oak", (-2.8, 0, .30), (5.6, 0, .75), .30, .36, edge=.020)
        beam("oak", (0, 0, -1.9), (3.1, 0, .50), .20, .22, edge=.016)
        beam("oak", (0, 0, -1.9), (-1.9, 0, .25), .18, .20, edge=.016)
        post(0, 0, 0, 2.0, .36, stone=0, iron=False)
        for e in (5.5, -2.7):
            rod("iron_forged", (0, 0, 1.95), (e, 0, .9 if e > 0 else .5), .022, 8)
        lathe("iron_cast", [(0, -.14), (.24, -.14), (.24, .14), (0, .14)], (5.5, 0, .55), X90, sides=28, edge=.010)
        box("stone_cut", (.9, .7, .7), (-2.55, 0, -.20), edge=.030, rounds=1)            # the counterweight
        rod("leather", (5.72, 0, .55), (5.72, 0, -3.6), .026, 8)
        lathe("iron_forged", [(0, -.12), (.13, -.07), (.13, .07), (0, .12)], (5.72, 0, -3.7), X90, sides=20)
        for a in (-1, 1):
            for b in (-1, 1):
                rod("leather", (5.72, 0, -3.75), (5.72 + a * .55, b * .42, -4.35), .016, 6)
        crate((5.72, 0, -5.05), (1.2, .95, .70), .1, seed=40)
        with placed((0, 0, 2.05)):                           # the tiled hood over the pivot
            hip_roof("tile", 1.8, 1.8, 0, 45, over=.20, rafters=False, most=1600)


def warehouse():
    x0, x1, ys = -11.4, -3.4, (-10.5, -7.0, -3.5, .0 + 1.2, 4.7, 8.2)
    for y in ys:
        post(x1, y, .14, 3.5, .28, stone=.28)
        post(x0, y, .14, 3.5, .26, stone=.24)
        tie("oak", (x0 - .1, y, 3.62), (x1 + .5, y, 3.62), .20, .24, pegs=False)
    for a, b in zip(ys, ys[1:]):
        for s, m in ((1, a), (-1, b)):
            brace((x1, m + s * .14, 3.44), (0, s), (b - a) / 2 - .14, 1.15, .14, .12)
        flat_wall("brick_laid", b - a - .26, 3.3, .20, .15, .42, (x0, (a + b) / 2, .14), turned(0, 0, pi / 2))
    high = 2.4
    mid, long = (ys[0] + ys[-1]) / 2, ys[-1] - ys[0]
    for turn, x, y, wide, n in ((turned(0, 0, pi / 2), x1 + .4, mid, long + .4, 10), (turned(0, 0, -pi / 2), x0, mid, long + .4, 8),
                                (turned(), (x0 + x1 + .4) / 2, ys[0] - .2, x1 - x0 + .4, 4), (turned(0, 0, pi), (x0 + x1 + .4) / 2, ys[-1] + .2, x1 - x0 + .4, 4)):
        plane = Matrix.Translation((x, y, 3.76)) @ turn @ X90
        filled(wide, high, plane, "brick_laid", posts=n, arch=False, timber_=.18, deep=.20)
        with placed(turn=plane):
            for h in (.05, high - .07):
                box("oak", (wide + .2, .16, .24), (0, h, 0), edge=.012, rounds=1)
            for i in range(n):
                m, w = -wide / 2 + wide / n * (i + .5), wide / n
                if i % 2:
                    spring = 1.45
                    line = [(-.32, .55), (.32, .55)] + pointed(.64, spring, 7, .8)[::-1]
                    plate("iron_forged", [(px + m, z) for px, z in line], .03, (0, 0, .085), edge=0)
                    sweep("oak", [(px + m, z, .10) for px, z in [(-.32, .55)] + pointed(.64, spring, 7, .8) + [(.32, .55)]], rect(.07, .07))
                else:
                    for s in (-1, 1):
                        beam("oak", (m - s * (w / 2 - .12), .18, .06), (m + s * (w / 2 - .12), high - .18, .06), .08, .15, edge=.008)
    cx = (x0 + x1 + .4) / 2
    with placed((cx, mid, 0), turned(0, 0, pi / 2)):
        ridge = gable_roof("tile", long + .4, x1 - x0 + .4, 6.16, 40, over=.45, ends=.35, rafters=False, most=13000)
    t = math.tan(math.radians(40))
    for y, face in ((ys[0] - .2, -1), (ys[-1] + .2, 1)):
        with placed((cx, y, 0), X90):
            half = (x1 - x0 + .4) / 2
            plate("oak", [(-half, 6.16), (half, 6.16), (0, 6.16 + half * t)], .10, edge=.006, grain=1)
    y = ys[0] - .2                                          # a hoist out of the southern gable
    beam("oak", (cx, y, 7.45), (cx, y - 1.5, 7.45), .18, .22, edge=.014)
    rod("leather", (cx, y - 1.35, 7.35), (cx, y - 1.35, 4.9), .016, 6)
    sack((cx, y - 1.35, 4.2), .65, .3, "linen", seed=5)


def slipway():
    for x in (3.4, 5.0):
        beam("oak_dark", (x, 9.4, .14), (x + 5.4, 14.4, -.75), .24, .22, edge=.016)
    for k in range(9):
        a = (k + .5) / 9
        p = V((4.2, 9.4, .30)).lerp(V((9.6, 14.4, -.60)), a)
        e = V((1.0, -1.06, 0)).normalized() * 1.0
        rod("oak", p - e, p + e, .11, 14)
    post(2.8, 8.9, .14, 1.3, .28, stone=.2)
    lathe("iron_cast", [(0, -.45), (.16, -.45), (.16, .45), (0, .45)], (2.8, 8.9, 1.05), Y90, sides=20)
    for a in range(4):
        e = V((0, math.cos(pi / 2 * a + .4), math.sin(pi / 2 * a + .4)))
        rod("oak", V((2.25, 8.9, 1.05)), V((2.25, 8.9, 1.05)) + e * .55, .03, 8)


def gauge():
    """On the warehouse's southern face, how full the stores are."""
    fill_dial(-9.2, -10.82, 4.95, .95)


def mast():
    x, y = 7.4, -13.4
    post(x, y, .14, 7.4, .24, stone=.3)
    beam("oak", (x, y, 6.9), (x + .9, y, 7.2), .10, .14, edge=.008)
    lantern((x + .85, y, 6.45), hang=.5, big=1.8)
    for a in range(3):
        e = V((math.cos(2 * pi * a / 3), math.sin(2 * pi * a / 3), 0))
        beam("oak", V((x, y, .2)) + e * .7, V((x, y, 1.5)) + e * .1, .10, .10, edge=.008)


def life():
    d = random.Random(17)
    for x, y, n in ((-9.6, -8.6, 6), (-9.4, -4.4, 5), (-9.8, 2.8, 6), (-9.3, 6.4, 4), (-9.2, -13.0, 5), (.4, -11.0, 7), (1.2, 5.6, 6), (-1.8, 10.8, 5), (2.4, -13.4, 3)):
        for k in range(n):
            px, py = x + d.uniform(-1.0, 1.0), y + d.uniform(-.9, .9)
            kind = k % 3
            if kind == 0:
                barrel((px, py, .14), .34, .92)
            elif kind == 1:
                crate((px, py, .14), (.85, .68, .62), d.random() * 2, seed=k)
                if d.random() < .4:
                    crate((px, py, .77), (.6, .5, .45), d.random() * 2, seed=k + 3)
            else:
                sack((px, py, .14), .70, d.random() * 6, "linen", seed=k)
    for y in (-9.0, -5.4, -1.8, 3.0, 6.6):
        lantern((-3.05, y, 2.7), hang=.3, big=1.3)
    for k in range(4):                                       # coils of rope and a barrow
        for r in range(5):
            lathe("leather", [(.12 + .05 * r, 0), (.145 + .05 * r, .03), (.17 + .05 * r, 0)], (6.9, -7.0 + k * 3.4, .15), sides=24)
    bucket(2.4, -6.0, .14)


def make():
    quay()
    moorings()
    belts()
    crane()
    warehouse()
    slipway()
    mast()
    gauge()
    life()
