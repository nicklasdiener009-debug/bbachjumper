"""A box of six broad planks, pegged at the corners, on two battens. A rope handle at either end, a lid on two leather straps
that opens to the north, and a wooden pin that holds it shut. No iron: it is made in an evening with an axe.
"""
import random

from parts.machine import *

W, D, LOW, HIGH = .42, .29, .07, .50        # half the width and depth, foot and rim
T = .034


def make():
    d = random.Random(8)
    for x in (-.28, .28):
        timber("oak", (x, -D - .015, LOW / 2), (x, D + .015, LOW / 2), .075, LOW, .010, .03)
    box("oak", (2 * W - .01, 2 * D - .01, T), (0, 0, LOW + T / 2), edge=.005)
    half = (HIGH - LOW) / 2
    for k, z in enumerate((LOW + half / 2, LOW + half * 1.5)):
        for s in (-1, 1):
            box("oak", (2 * W + d.uniform(0, .008), T, half - .004), (0, s * (D - T / 2), z), edge=.006)
            box("oak", (T, 2 * D - 2 * T - .002, half - .004), (s * (W - T - .012), 0, z), edge=.006)
            for q in (-1, 1):                       # pegs into the edge of the end planks
                for h in (-.06, .06):
                    peg((q * (W - T - .012), s * D, z + h), (0, s, 0), .010, .006)
    for s in (-1, 1):                               # the handles go through the ends and are knotted
        x = s * (W - .012)
        sweep("rope", [(x, -.085, .375), (x + s * .03, -.085, .368), (x + s * .055, -.06, .315), (x + s * .06, 0, .29), (x + s * .055, .06, .315), (x + s * .03, .085, .368), (x, .085, .375)], .0115, round_=1)
        for y in (-.085, .085):
            tube("rope", (x + s * .001, y, .375), (x + s * .016, y, .373), .022, .008, 14, .004)
    hinge = (0, D + .004, HIGH + .006)
    with moving("lid", hinge, motion="open", axis=(-1.0, 0.0, 0.0), amplitude=70):
        for k, (y, w) in enumerate(((-.145, .29), (-.440, .29))):
            box("oak", (2 * W + .045, w - .004, T), (d.uniform(-.004, .004), y - .012, T / 2), edge=.007)
        for x in (-.30, .30):
            timber("oak", (x, -.56, T + .014), (x, -.03, T + .014), .060, .028, .008, .03)
            for y in (-.50, -.33, -.19, -.08):
                peg((x, y, T + .028), (0, 0, 1), .009, .005)
            box("leather", (.055, .11, .006), (x + (.075 if x < 0 else -.075), -.055, T + .003), edge=.001)
            box("leather", (.055, .006, T + .008), (x + (.075 if x < 0 else -.075), .003, T / 2), edge=.001)
            for y in (-.09, -.05):
                peg((x + (.075 if x < 0 else -.075), y, T + .006), (0, 0, 1), .007, .004)
        sweep("rope", [(-.02, -.59, .02), (-.022, -.604, -.02), (0, -.606, -.075), (.022, -.604, -.02), (.02, -.59, .02)], .006, round_=0)
    for x in (-.225, .225):                         # the straps on the back
        box("leather", (.055, .006, .12), (x, D + .004, HIGH - .06), edge=.001)
        for z in (HIGH - .04, HIGH - .085):
            peg((x, D + .007, z), (0, 1, 0), .007, .004)
    rod("oak_dark", (0, -D + .01, .435), (0, -D - .055, .440), .011, 12)        # the loop of the lid goes over this pin
    lathe("oak_dark", [(0, 0), (.017, .003), (.015, .014), (0, .018)], (0, -D - .052, .440), towards((0, -1, 0)), sides=12)
