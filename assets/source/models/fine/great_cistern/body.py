"""An eight-sided vessel of copper plates on a stone plinth, held by eight carved buttresses with flying arches. A railed
walk runs round its brim, under a steep cap of red tiles with a lantern. It has the gauge of the small cistern four times,
so large that it is read from afar: a broad lancet window with the water behind it, a scale and a pointer.

The water in the windows is one node of kind `level`: it stands at empty and rises by RISE.
"""
from parts.machine import *
from power.common import pipe, pipe_end, tiles

R = 4.6                                 # middle of a flat of the vessel
FLOOR, BRIM = 1.2, 7.4
LOW, RISE = 3.45, 3.35                  # the windows; the water waits below them in the plinth, so LOW > RISE
WIDE = .46                              # half a window
OUT = 6.3                               # where the buttresses stand
SIDE_HALF = R * math.tan(pi / 8)
WINDOWS = (0, 2, 4, 6)                  # flats with a window, 0 looks east, counting anticlockwise


def make():
    plinth()
    vessel()
    water()
    for k in range(8):
        buttress(pi / 8 + pi / 4 * k)
    walk()
    cap()
    pipes()


def at_side(k, out=R):
    """A frame standing on flat k: x along it, -y outwards, z up."""
    a = pi / 4 * k
    return placed((out * math.cos(a), out * math.sin(a), 0), turned(0, 0, a + pi / 2))


def plinth():
    for z0, r, high in ((0, 6.0, .45), (.45, 5.5, .40), (.85, 5.0, .35)):
        for k in range(8):
            with at_side(k, r - .35):
                wide = 2 * r * math.tan(pi / 8)
                for i in range(5):
                    box("stone_cut", (wide / 5 - .012, .70, high - .012), (-wide / 2 + wide / 5 * (i + .5), 0, z0 + high / 2), edge=.025)
    lathe("stone_cut", [(0, 1.16), (4.9, 1.16), (4.9, 1.19), (0, 1.19)], sides=8, start=pi / 8, end=pi / 8 + 2 * pi)


def vessel():
    for k in range(8):
        with at_side(k):
            high = BRIM - FLOOR
            sheet = box("copper_old", (2 * SIDE_HALF - .02, .12, high), (0, .06, FLOOR + high / 2), edge=.01)
            if k in WINDOWS:
                cut(sheet, plate("copper_old", [(-WIDE, LOW), (WIDE, LOW), (WIDE, LOW + RISE - .5), (0, LOW + RISE), (-WIDE, LOW + RISE - .5)], .5, turn=FRONT, edge=0))
                sweep("bronze", [(x, -.03, z) for x, z in ((-WIDE - .04, LOW - .04), (WIDE + .04, LOW - .04), (WIDE + .04, LOW + RISE - .49), (0, LOW + RISE + .05), (-WIDE - .04, LOW + RISE - .49))], rect(.11, .10), closed=True, edge=.006)
                box("iron_forged", (2 * WIDE + .4, .03, RISE + .3), (0, .42, LOW + RISE / 2), edge=0)        # the dark behind
                for i in range(1, 4):
                    beam("iron_forged", (-WIDE - .05, -.08, LOW + i * .75), (WIDE + .05, -.08, LOW + i * .75), .035, .025, edge=.004)
                x = WIDE + .34                      # the scale
                box("brass", (.26, .03, RISE + .1), (x, -.03, LOW + RISE / 2), edge=.008)
                for i in range(21):
                    z = LOW + (RISE - .5) * i / 20
                    box("iron_forged", (.20 if i % 5 == 0 else .11, .012, .03), (x, -.05, z), edge=0)
            else:                                   # a cast rose in a ring
                for q, rad in ((2.6, .62), (5.2, .62)):
                    tube("copper_old", (0, -.0, q + .2), (0, -.05, q + .2), rad, rad - .09, 32, .006)
                    for j in range(8):
                        a = pi / 4 * j
                        beam("copper_old", (0, -.03, q + .2), ((rad - .08) * math.cos(a), -.03, q + .2 + (rad - .08) * math.sin(a)), .07, .045, edge=.006)
                    lathe("bronze", [(0, 0), (.13, 0), (.09, .08), (0, .11)], (0, -.04, q + .2), towards((0, -1, 0)), sides=16)
            for z in (FLOOR + .15, 3.15, BRIM - .2):
                box("iron_forged", (2 * SIDE_HALF + .06, .05, .16), (0, -.025, z), edge=.008)
                for i in range(9):
                    rivet((-SIDE_HALF + 2 * SIDE_HALF / 9 * (i + .5), -.05, z), towards((0, -1, 0)), .025)
        a = pi / 8 + pi / 4 * k
        r = R / math.cos(pi / 8)
        rod("iron_forged", (r * math.cos(a), r * math.sin(a), FLOOR), (r * math.cos(a), r * math.sin(a), BRIM), .09, 10)


def water():
    with moving("fill", (0, 0, 0), motion="level", axis="z", rise=RISE - .5):
        for k in WINDOWS:
            with at_side(k):
                box("liquid", (2 * WIDE + .3, .02, RISE - .1), (0, .24, LOW - RISE / 2 + .05), edge=0)
                plate("bronze", [(-.26, 0), (-.06, .11), (.10, .11), (.10, -.11), (-.06, -.11)], .05, (WIDE + .36, -.09, LOW), turn=FRONT, edge=.006)


def buttress(a):
    with placed((0, 0, 0), turned(0, 0, a)):
        for i, (z0, z1, deep, wide) in enumerate(((0, .9, 1.0, .9), (.9, 3.4, .80, .70), (3.4, 5.6, .62, .58))):
            courses = round((z1 - z0) / .42)
            for c in range(courses):
                h = (z1 - z0) / courses
                box("stone_cut", (deep, wide, h - .012), (OUT, 0, z0 + h * (c + .5)), edge=.02)
            box("stone_cut", (deep + .14, wide + .14, .14), (OUT, 0, z1), edge=.04)
        lathe("stone_cut", [(.30, 5.66), (.22, 5.80), (.16, 6.5), (.26, 6.6), (.10, 6.75), (0, 7.3)], (OUT, 0, 0), sides=8, edge=.01)
        reach = OUT - .3 - (R / math.cos(pi / 8) + .05)
        start = R / math.cos(pi / 8) + .05
        line = [(start + reach * (1 - math.cos(t)), 0, 6.9 - 1.8 * (1 - math.sin(t))) for t in (pi / 2 * i / 12 for i in range(13))]
        sweep("stone_cut", line[::-1], rect(.34, .36), edge=.03)
        beam("stone_cut", (start - .1, 0, 6.95), (OUT, 0, 5.75), .24, .22, edge=.02)


def walk():
    r0, r1 = R - .05, R + .75
    for k in range(8):
        with at_side(k, 0):
            w0, w1 = r0 * math.tan(pi / 8), r1 * math.tan(pi / 8)
            plate("oak", [(-w0, -r0), (-w1, -r1), (w1, -r1), (w0, -r0)], .12, (0, 0, BRIM + .06), edge=.01)
            for i in range(9):
                x = -w1 + 2 * w1 * i / 8
                rod("iron_forged", (x, -r1 + .06, BRIM + .1), (x, -r1 + .06, BRIM + 1.1), .022, 8)
            beam("oak", (-w1, -r1 + .06, BRIM + 1.12), (w1, -r1 + .06, BRIM + 1.12), .09, .06, edge=.012)
            for s in (-1, 1):
                beam("oak", (s * w0 * .5, -R, BRIM - .7), (s * w0 * .5, -r1 + .15, BRIM - .02), .12, edge=.012)


def cap():
    foot, high = R + .25, 3.5
    slope = math.atan2(high, foot)
    run = math.hypot(high, foot)
    for k in range(8):
        with at_side(k, foot):
            w = foot * math.tan(pi / 8)
            tiles("tile_clay", [(-w, 0), (w, 0), (.05, run), (-.05, run)], wide=.40, show=.34, long=.62,
                  place=(0, 0, BRIM + .25), turn=turned(slope))
        a = pi / 8 + pi / 4 * k
        r = foot / math.cos(pi / 8)
        beam("iron_forged", (r * math.cos(a), r * math.sin(a), BRIM + .28), (0, 0, BRIM + .3 + high), .13, edge=.015)
    top = BRIM + .25 + high
    for k in range(8):
        a = pi / 4 * k
        rod("bronze", (.42 * math.cos(a), .42 * math.sin(a), top - .5), (.42 * math.cos(a), .42 * math.sin(a), top + .25), .04, 8)
    lathe("tile_clay", [(.66, top + .25), (.30, top + .55), (.04, 11.7), (0, 11.95)], sides=8)


def pipes():
    face = R + .06
    for s in (-1, 1):
        pipe_end((-3.5, s * 7.0, 2.5), (0, s, 0))
        y = math.sqrt((face / math.cos(pi / 16)) ** 2 - 3.5 ** 2) - .2
        pipe([(-3.5, s * 6.86, 2.5), (-3.5, s * (y - .1), 2.5)], rings=[((-3.5, s * 5.9, 2.5), (0, 1, 0))])
        for h, z in ((0, 0),):
            box("stone_cut", (.5, .5, 2.28), (-3.5, s * 6.2, 1.14), edge=.04)
