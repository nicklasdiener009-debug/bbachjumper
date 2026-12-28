"""Frame, box and wheels. Wheels, size and floor are those of `wagon` in unreal/Make/factory_parts/standin.py; the
floor lies 1.05 up, where WAGON_BED of crates/drawing/src/moving.rs lays the goods, and the wheels come a little
through it under iron hoods."""
import math
from math import pi

from kit import *  # noqa: F403

WHEEL, ACROSS, ENDS = .55, .6, .95
FLOOR, TOP = 1.05, 1.55
ALONG_X = turned(0, pi / 2, 0)


def wheel(name, side, y):
    """A cast iron wheel with eight spokes, a steel tread and its flange towards the middle."""
    # Driving north, a wheel's top goes north: round -x.
    with moving(name, (side * ACROSS, y, WHEEL), motion="wheel", axis=(-1.0, 0.0, 0.0), turns=1.0):
        tube("steel", (-.048, 0, 0), (.048, 0, 0), WHEEL, WHEEL - .045, 48)
        tube("iron_forged", (-side * .072, 0, 0), (-side * .045, 0, 0), WHEEL + .035, WHEEL - .06, 48)
        tube("iron_forged", (-.038, 0, 0), (.038, 0, 0), WHEEL - .044, WHEEL - .1, 48)
        for i in range(8):
            a = 2 * pi * (i + .5) / 8
            out = V((0, math.cos(a), math.sin(a)))
            sweep("iron_forged", [out * (.08 + (WHEEL - .17) * k / 4) for k in range(5)], rect(.05, .06), round_=0, edge=.008)
            rivet((side * .05, out.y * (WHEEL - .022), out.z * (WHEEL - .022)), turned(0, side * pi / 2), .016)
        lathe("iron_forged", [(0, -.085), (.09, -.085), (.125, -.06), (.125, .06), (.09, .085), (0, .085)], (0, 0, 0), ALONG_X, 24)
        lathe("bronze", [(0, 0), (.062, 0), (.058, .03), (.03, .048), (0, .052)], (side * .083, 0, 0), turned(0, side * pi / 2), 16)
        for i in range(4):
            a = 2 * pi * i / 4
            rivet((side * .086, .092 * math.cos(a), .092 * math.sin(a)), turned(0, side * pi / 2), .016)


def frame():
    """Two oak sills inside the wheels, axles with their boxes and springs, buffers and hooks."""
    for side in (-1, 1):
        x = side * .39
        box("oak_dark", (.14, 3.0, .2), (x, 0, .86), edge=.015)
        for y in (-ENDS, ENDS):
            box("iron_forged", (.13, .2, .18), (x, y, WHEEL), edge=.02)
            for off in (-.09, .09):
                box("iron_forged", (.03, .035, .28), (x + side * .06, y + off, .66), edge=.004)
            for leaf, long in enumerate((.56, .44, .3)):
                sweep("iron_forged", [(side * .46, y - long / 2, .755 - leaf * .022), (side * .46, y, .70 - leaf * .022),
                                      (side * .46, y + long / 2, .755 - leaf * .022)], rect(.05, .016), round_=0, edge=.002)
        for y in (-1.3, -.45, .45, 1.3):
            rivet((side * .46, y, .87), turned(0, side * pi / 2), .024)
    for y in (-ENDS, ENDS):
        rod("iron_forged", (-.54, y, WHEEL), (.54, y, WHEEL), .042, 14)
    for y in (-1.45, -.5, .5, 1.45):
        box("oak_dark", (.92, .14, .12), (0, y, .88), edge=.012)
    for end in (-1, 1):
        box("oak_dark", (1.3, .12, .2), (0, end * 1.53, .86), edge=.02)
        for x in (-.46, .46):
            lathe("iron_forged", [(0, 0), (.07, 0), (.055, .03), (.04, .05), (.085, .07), (.095, .095), (0, .11)],
                  (x, end * 1.585, .86), turned(-end * pi / 2), 24)
        sweep("iron_forged", [(0, end * 1.58, .88), (0, end * 1.66, .87), (0, end * 1.68, .81), (0, end * 1.65, .77), (0, end * 1.62, .79)],
              .022, round_=0)
        for x in (-.2, .2):
            rivet((x, end * 1.59, .86), turned(-end * pi / 2), .026)


def bed():
    for i in range(12):
        box("oak", (1.32, .248, .06), (0, -1.397 + .254 * i, FLOOR - .03), edge=.008, grain=0)
    for side in (-1, 1):
        for y in (-ENDS, ENDS):     # the hood over a wheel
            path = [(side * .605, y + .37 * math.cos(a), WHEEL + .605 * math.sin(a)) for a in (math.radians(55 + 70 * i / 10) for i in range(11))]
            sweep("iron_forged", path, rect(.175, .014), round_=0, edge=.003)
            for a in (55, 125):
                rivet((side * .605, y + .37 * math.cos(math.radians(a)), FLOOR + .004), None, .018)


def walls():
    for side in (-1, 1):
        x = side * .69
        for z in (1.06, 1.22, 1.38):
            box("oak", (.055, 3.04, .152), (x, 0, z + .072), edge=.01)
        box("oak_dark", (.09, 3.12, .06), (x, 0, TOP - .025), edge=.012)
        sweep("iron_forged", [(x + side * .034, -1.54 + .44 * i, 1.075) for i in range(8)], rect(.012, .045), round_=0, edge=.002)
        for y in (-1.5, -.52, .52, 1.5):
            box("oak_dark", (.05, .1, .58), (side * .72, y, 1.29), edge=.01)
            box("iron_forged", (.014, .115, .09), (side * .746, y, 1.03), edge=.003)
            for z in (1.03, 1.14, 1.3, 1.46):
                rivet((side * .752, y, z), turned(0, side * pi / 2), .017)
        for low, high in ((-1.45, -.57), (-.47, .47), (.57, 1.45)):
            beam("iron_forged", (side * .724, low, 1.1), (side * .724, high, 1.48), .02, .07, edge=.003)
    for end in (-1, 1):
        y = end * 1.49
        for z in (1.06, 1.22, 1.38):
            box("oak", (1.33, .055, .152), (0, y, z + .072), edge=.01, grain=0)
        box("oak_dark", (1.44, .09, .06), (0, y, TOP - .025), edge=.012)
        for x in (-.66, .66):
            box("iron_forged", (.09, .014, .55), (x, y + end * .034, 1.29), edge=.003)
            for z in (1.08, 1.22, 1.38, 1.5):
                rivet((x, y + end * .043, z), turned(-end * pi / 2), .018)
        pointed_frame("iron_forged", .34, .14, .035, .016, (0, y + end * .032, 1.1), X90)
        lathe("bronze", [(0, 0), (.05, 0), (.044, .018), (0, .028)], (0, y + end * .03, 1.24), turned(-end * pi / 2), 16)


def fittings():
    """A lantern at each end and the brake lever on the left."""
    for end in (-1, 1):
        y = end * 1.54
        sweep("iron_forged", [(-end * .45, y, 1.42), (-end * .45, end * 1.6, 1.5), (-end * .45, end * 1.62, 1.44)], .012, round_=0)
        at_ = (-end * .45, end * 1.62, 0)
        lathe("bronze", [(0, 1.45), (.06, 1.42), (.06, 1.4), (0, 1.4)], at_, sides=12)
        lathe("fire", [(0, 1.4), (.042, 1.38), (.042, 1.3), (0, 1.29)], at_, sides=12)
        lathe("bronze", [(0, 1.29), (.052, 1.29), (.03, 1.26), (0, 1.25)], at_, sides=12)
        for i in range(4):
            a = pi / 4 + i * pi / 2
            rod("iron_forged", (at_[0] + .046 * math.cos(a), at_[1] + .046 * math.sin(a), 1.28),
                (at_[0] + .046 * math.cos(a), at_[1] + .046 * math.sin(a), 1.41), .006, 5)
    sweep("iron_forged", [(-.47, -.05, .8), (-.69, -.05, .84), (-.73, .3, 1.0), (-.74, .42, 1.02)], .018, round_=0)
    lathe("oak_dark", [(0, 0), (.024, 0), (.028, .1), (0, .11)], (-.74, .41, 1.015), turned(-pi / 2 + .15), 10)


def make():
    frame()
    bed()
    walls()
    fittings()
    for side, mark_ in ((-1, "l"), (1, "r")):
        wheel(f"wheel_rear_{mark_}", side, -ENDS)
        wheel(f"wheel_front_{mark_}", side, ENDS)
    for thing, _ in parts:
        thing["coarse"] = True
