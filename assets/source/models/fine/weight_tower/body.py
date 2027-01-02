"""Four stone piers joined by pointed arches carry a tapering frame of heavy oak in iron shoes, under a pointed cap of
red tiles. An endless
pair of chains runs from a great wheel on the lower axle to wheels in the cap; the stone drum is clamped to the front
strands, so it rises and sinks with them. A dial on the south face shows how high it hangs.

The drive runs straight through at height 1.5: feed east, take-off west. Its pinion of 16 teeth turns the wheel of 32
on the chain axle. Beside the eastern chain a ratchet wheel turns on the same axle; its pawl drops from tooth to tooth.
The stone and the hand are nodes of kind `level`.
"""
from parts.machine import *
from power.common import tiles
from weight_tower.way import *

AXLE, HEAD = 3.0, 22.6                  # heights of the lower and upper chain axle
CHAIN, STRAND = 1.45, .40               # the chains stand at x = +-CHAIN and run at y = +-STRAND
LOW, RISE = 5.6, 13.6                   # foot of the stone at rest, and how far it rises
WHEELS = -1.90                          # where pinion and wheel stand
M = (AXLE - SHAFT) * 2 / 48
POSTS = .36                             # the oak of the frame
TOP = 22.2                              # top of the cage


def half(z):
    """Half the width of the cage at height z."""
    return 2.30 - .60 * (z - 5.0) / (TOP - 5.0)


def make():
    piers()
    cage()
    drive_()
    chains()
    stone()
    cap()
    dial()


def piers():
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = sx * 2.45, sy * 2.45
            box("stone_cut", (1.05, 1.05, .30), (x, y, .15), edge=.04)
            for k in range(11):
                box("stone_cut", (.90 - .004 * k, .90 - .004 * k, .394), (x, y, .30 + .40 * k + .197), edge=.014)
            box("stone_cut", (1.02, 1.02, .24), (x, y, 4.82), edge=.05)
    for k in range(4):
        with placed((0, 0, 0), turned(0, 0, pi / 2 * k)):
            pointed_stones("stone_cut", 3.9, 2.15, .34, .42, (0, -2.45, 0), sharp=.62, stones=8)
            box("stone_cut", (4.0, .50, .30), (0, -2.45, 4.80), edge=.02)


def cage():
    for sx in (-1, 1):
        for sy in (-1, 1):
            foot, head = V((sx * half(5), sy * half(5), 4.94)), V((sx * half(TOP), sy * half(TOP), TOP))
            beam("oak", foot, head, POSTS, edge=.03)
            way = (head - foot).normalized()
            for z, long in ((0, .55), ((head - foot).length - .34, .34)):       # shoes of iron
                beam("iron_forged", foot + way * z, foot + way * (z + long), POSTS + .05, edge=.012)
    step = (TOP - 4.94) / BAYS
    for i in range(1, BAYS + 1):
        z = 4.94 + step * i
        h, low = half(z), half(z - step)
        for k in range(4):
            with placed((0, 0, 0), turned(0, 0, pi / 2 * k)):
                beam("oak", (-h, -h, z - .14), (h, -h, z - .14), .24, .28, edge=.02)
                for s in (-1, 1):
                    plate("iron_forged", [(-.30, -.16), (.16, -.16), (.16, .16), (-.30, .16)], .03, (s * h, -h - POSTS / 2 - .012, z - .14), FRONT if s > 0 else FRONT @ turned(0, pi, 0), edge=.005)
                    for q in (-.18, .04):
                        bolt((s * (h - .04) + s * q, -h - POSTS / 2 - .025, z - .14), towards((0, -1, 0)), .05, "bronze")
                    # braces that meet in the middle of the beam above, so that the stone stays in sight
                    beam("oak", (s * low, -low, z - step + .25), (s * .16, -h, z - .30), .17, .20, edge=.014)
                box("bronze", (.44, .06, .30), (0, -h - .13, z - .16), edge=.012)


def drive_():
    with moving("main_shaft", (0, 0, SHAFT), spin="x", ratio=-1.0):
        shaft(3.0, (-2.4, 2.4), close=(-2.4,))
        gear("iron_forged", 16, M, .12, (WHEELS, 0, 0), Y90, spokes=0, bore=.046, hub=.11)
    for x in (-2.4, 2.4):
        stand(x, 0, braced=True)
    with moving("chain_axle", (0, 0, AXLE), spin="x", ratio=.5):
        rod("iron_forged", (-2.35, 0, 0), (2.35, 0, 0), .085, 16)
        gear("iron_cast", 32, M, .10, (WHEELS, 0, 0), Y90, spokes=8, bore=.07, hub=.18, phase=pi / 32)
        for s in (-1, 1):
            gear("iron_forged", 20, STRAND * 2 / 20, .13, (s * CHAIN, 0, 0), Y90, spokes=5, bore=.07, hub=.15)
        # the ratchet: teeth that are steep on one side
        line = []
        for k in range(TEETH):
            a, n = -2 * pi * k / TEETH, 2 * pi / TEETH
            line += [(OUTER * math.cos(a), OUTER * math.sin(a)), (ROOT * math.cos(a - .04), ROOT * math.sin(a - .04)), ((OUTER + ROOT) / 2 * math.cos(a - n * .55), (OUTER + ROOT) / 2 * math.sin(a - n * .55))]
        plate("bronze", line[::-1], .12, (RATCHET, 0, 0), SIDE, edge=.008)
        for q in (-.07, .07):
            tube("iron_forged", (RATCHET + q - .015, 0, 0), (RATCHET + q + .015, 0, 0), ROOT - .05, ROOT - .17, 48)
            tube("iron_forged", (RATCHET + q - .02, 0, 0), (RATCHET + q + .02, 0, 0), .24, .07, 32)
        for k in range(6):
            a = 2 * pi * k / 6
            nut((RATCHET + .085, (ROOT - .11) * math.cos(a), (ROOT - .11) * math.sin(a)), towards((1, 0, 0)), .05)
    with moving("head_axle", (0, 0, HEAD), spin="x", ratio=.5):
        rod("iron_forged", (-1.95, 0, 0), (1.95, 0, 0), .075, 16)
        for s in (-1, 1):
            gear("bronze", 20, STRAND * 2 / 20, .09, (s * CHAIN, 0, 0), Y90, spokes=6, bore=.06, hub=.13)
    y, z = PAWL                                              # the pawl on its post
    beam("oak", (RATCHET, y, 0), (RATCHET, y, z + .25), .26, .26, edge=.02)
    box("stone_cut", (.55, .55, .30), (RATCHET, y, .15), edge=.03)
    for q in (-.17, .17):
        plate("iron_forged", [(-.14, -.30), (.14, -.30), (.14, .10), (0, .22), (-.14, .10)], .035, (RATCHET + q, y, z), SIDE, edge=.006)
    with moving("pawl", (RATCHET, y, z), pawl=True):
        rod("bronze", (-.24, 0, 0), (.24, 0, 0), .05, 16)
        tip_y, tip_z = REST
        plate("iron_forged", hull([(0, 0, .11), (tip_y, tip_z, .035)], 12), .11, (0, 0, 0), SIDE, edge=.01)
        rod("iron_forged", (0, 0, 0), (0, .48, .10), .03, 10)
        lathe("bronze", [(0, -.10), (.08, -.07), (.10, 0), (.08, .07), (0, .10)], (0, .52, .11), sides=18)
    for x, z, u in ((-2.15, AXLE, 2.45), (2.15, AXLE, 2.45), (-1.75, HEAD, half(TOP)), (1.75, HEAD, half(TOP))):
        small_bearing((x, 0, z), (1, 0, 0), bore=.09, size=2.4, h=.1)
        if z == AXLE:
            for s in (-1, 1):
                beam("oak", (x, s * 2.3, 2.3), (x, 0, z - .14), .20, edge=.012)
            beam("oak", (x, -2.3, z - .20), (x, 2.3, z - .20), .22, edge=.012)
        else:
            beam("oak", (x, -u, z - .20), (x, u, z - .20), .20, edge=.012)
    for y in (-half(TOP), half(TOP)):
        beam("oak", (-1.95, y, HEAD - .42), (1.95, y, HEAD - .42), .22, edge=.012)


def chains():
    for s in (-1, 1):
        for y in (-STRAND, STRAND):
            chain("iron_forged", (s * CHAIN, y, AXLE), (s * CHAIN, y, HEAD), link=.30, wire=.042)


def stone():
    """An eight-sided drum of dressed stones in two iron bands, clamped to the front strands of both chains."""
    with moving("weight", (0, 0, LOW), motion="level", axis="z", rise=RISE):
        for course in range(5):
            z = course * .60
            for k in range(8):
                a = pi / 4 * k + (pi / 8 if course % 2 else 0)
                b = a + pi / 4
                ring = [(.30 * math.cos(a + .02), .30 * math.sin(a + .02)), (1.20 * math.cos(a + .004), 1.20 * math.sin(a + .004)),
                        (1.20 * math.cos(b - .004), 1.20 * math.sin(b - .004)), (.30 * math.cos(b - .02), .30 * math.sin(b - .02))]
                plate("stone_cut", ring, .594, (0, 0, z + .30), edge=.012)
        for z in (.25, 2.75):
            tube("iron_forged", (0, 0, z - .07), (0, 0, z + .07), 1.235, 1.19, 8, .006)
        for s in (-1, 1):
            beam("iron_forged", (s * 1.12, STRAND, .25), (s * (CHAIN + .10), STRAND, .25), .12, edge=.01)
            beam("iron_forged", (s * 1.12, STRAND, 2.75), (s * (CHAIN + .10), STRAND, 2.75), .12, edge=.01)
            beam("iron_forged", (s * 1.26, STRAND, .1), (s * 1.26, STRAND, 2.9), .07, edge=.006)
        lathe("iron_cast", [(0, 3.0), (.55, 3.0), (.45, 3.14), (.12, 3.22), (.10, 3.40), (0, 3.44)], sides=16)


def cap():
    h = half(TOP) + .08
    for k in range(4):
        with placed((0, 0, 0), turned(0, 0, pi / 2 * k)):
            beam("oak", (-h - .2, -h, TOP + .10), (h + .2, -h, TOP + .10), .26, edge=.012)
            slope = math.atan2(24.0 - TOP - .45, h + .25)
            run = math.hypot(24.0 - TOP - .45, h + .25)
            tiles("tile_clay", [(-h - .25, 0), (h + .25, 0), (.03, run), (-.03, run)], wide=.30, show=.24, long=.45,
                  place=(0, -h - .25, TOP + .22), turn=turned(slope))
    for sx in (-1, 1):
        for sy in (-1, 1):
            beam("iron_forged", (sx * (h + .25), sy * (h + .25), TOP + .24), (0, 0, 23.80), .08, edge=.01)
    lathe("bronze", [(0, 23.72), (.14, 23.74), (.08, 23.86), (.11, 23.92), (0, 24.0)], sides=12)


def dial():
    y, z = -half(TOP) - .56, 20.6
    lathe("oak_dark", [(0, -.04), (.86, -.04), (.86, .04), (0, .04)], (0, y + .05, z), towards((0, -1, 0)), sides=48)
    tube("bronze", (0, y + .02, z), (0, y - .05, z), .95, .80, 48, .006)
    for i in range(13):
        a = math.radians(225 - 270 * i / 12)
        big = i % 3 == 0
        beam("brass", (math.cos(a) * (.62 if big else .68), y - .01, z + math.sin(a) * (.62 if big else .68)),
             (math.cos(a) * .77, y - .01, z + math.sin(a) * .77), .05 if big else .025, .012, edge=.002)
    for s in (-1, 1):
        beam("iron_forged", (s * .7, y + .1, z + .6), (s * half(TOP), -half(TOP), TOP), .06, edge=.006)
        beam("iron_forged", (s * .7, y + .1, z - .6), (s * half(19.4), -half(19.4), 19.4), .06, edge=.006)
    with moving("hand", (0, y - .07, z), turned(0, math.radians(-225), 0), motion="level", axis="y", amplitude=270.0):
        plate("iron_forged", [(-.16, -.05), (0, -.06), (.70, 0), (0, .06), (-.16, .05)], .018, (0, 0, 0), FRONT, edge=.003)
        lathe("bronze", [(0, -.03), (.09, -.03), (.09, .03), (0, .03)], (0, 0, 0), towards((0, -1, 0)), sides=20)
