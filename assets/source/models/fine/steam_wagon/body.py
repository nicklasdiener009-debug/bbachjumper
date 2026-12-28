import math
from math import pi

from kit import *  # noqa: F403

DECK, REAR, FRONT = .9, .55, .42
BOILER, THICK = 1.24, .46          # the drum's middle and radius
ALONG_X = turned(0, pi / 2, 0)     # what is made round z then turns round x
ROLLS = (-1, 0, 0)                 # round this a wheel rolls forward, towards +y


def strut(surface, a, b, radius):
    """A bar with rings along it: with corners only at its hidden ends the game would leave it out."""
    sweep(surface, [a.lerp(b, i / 4) for i in range(5)], radius, round_=0)


def wheel(name, side, y, radius, spokes):
    """Spoked oak in an iron tyre; a bronze hub."""
    x = side * .82
    with moving(name, (x, y, radius), motion="wheel", axis=ROLLS, turns=REAR / radius):
        tube("iron_forged", (-.065, 0, 0), (.065, 0, 0), radius, radius - .035, 48)  # round the node's middle
        tube("oak_dark", (-.05, 0, 0), (.05, 0, 0), radius - .034, radius - .11, 48)
        for i in range(spokes):
            a = 2 * pi * (i + .5) / spokes
            out = V((0, math.cos(a), math.sin(a)))
            strut("oak", out * .08, out * (radius - .1), .028)
            for face in (-1, 1):
                rivet((face * .068, out.y * (radius - .018), out.z * (radius - .018)), turned(0, face * pi / 2), .012)
        lathe("bronze", [(0, -.12), (.05, -.11), (.07, -.085), (.115, -.07), (.115, .07), (.07, .085), (.05, .11), (0, .12)],
              (0, 0, 0), ALONG_X, 32)


def chassis():
    """Oak beams with iron straps, the deck, axles and leaf springs."""
    for side in (-1, 1):
        box("oak_dark", (.13, 2.95, .16), (side * .56, -.14, .76))
        for y in (-1.5, -1.0, -.45, .1, .6, 1.15):
            rivet((side * .63, y, .76), turned(0, side * pi / 2), .022)
    for i in range(9):
        box("oak", (1.38, .24, .06), (0, -1.625 + .252 * i, DECK - .03), edge=.008)
    for y, radius in ((-1.1, REAR), (1.25, FRONT)):
        rod("iron_forged", (-.86, y, radius), (.86, y, radius), .045, 14)
        for side in (-1, 1):
            for leaf, long in enumerate((.66, .52, .38)):
                sweep("iron_forged", [(side * .56, y - long / 2, radius + .17 - leaf * .03),
                                      (side * .56, y, radius + .11 - leaf * .03),
                                      (side * .56, y + long / 2, radius + .17 - leaf * .03)], .014)
    sweep("iron_forged", [(-.6, 1.33, .72), (-.4, 1.78, .66), (0, 1.86, .64), (.4, 1.78, .66), (.6, 1.33, .72)], .04)


def boiler():
    """The drum with bronze bands and rows of rivets, two domes, the firebox door to the driver."""
    lathe("iron_forged", [(0, 0), (.36, 0), (.44, .03), (THICK, .08), (THICK, 1.12), (.44, 1.17), (.3, 1.23), (.1, 1.27), (0, 1.27)],
          (0, .42, BOILER), turned(-pi / 2), 48)
    for y in (.52, .86, 1.2, 1.5):
        tube("bronze", (0, y - .028, BOILER), (0, y + .028, BOILER), THICK + .022, THICK - .01, 48)
        for i in range(20):
            a = 2 * pi * (i + .5) / 20
            rivet(((THICK + .022) * math.cos(a), y, BOILER + (THICK + .022) * math.sin(a)), turned(0, pi / 2 - a), .012)
    gear("bronze", 18, .022, .03, (0, 1.705, BOILER), turned(pi / 2), spokes=6)
    for y, high in ((.72, .19), (1.02, .12)):
        lathe("bronze", [(0, 0), (.14, 0), (.13, high * .55), (.1, high * .85), (.04, high), (.03, high + .06), (0, high + .07)],
              (0, y, BOILER + THICK - .03), sides=32)
    for side in (-1, 1):
        for y in (.6, 1.4):
            box("oak_dark", (.14, .12, .3), (side * .3, y, .93))
    # The firebox: an iron box with a pointed door, glowing behind its bars.
    box("iron_forged", (.66, .14, .58), (0, .38, DECK + .29))
    pointed_frame("bronze", .24, .15, .035, .045, (0, .3, 1.0), X90)
    plate("fire", [(-.11, 0), (.11, 0), (.11, .15), (0, .28), (-.11, .15)], .02, (0, .305, 1.01), X90)
    for x in (-.06, 0, .06):
        rod("iron_forged", (x, .285, 1.01), (x, .285, 1.24), .009, 8)
    for x in (-.28, .28):
        for z in (.98, 1.14, 1.32, 1.42):
            rivet((x, .31, z), turned(pi / 2), .016)


def chimney():
    """Tall, banded, with a crown of iron points."""
    rod("iron_forged", (0, 1.38, BOILER + .4), (0, 1.38, 2.76), .115, 32)
    for z, wide in ((1.74, .15), (2.2, .132), (2.7, .17)):
        tube("bronze", (0, 1.38, z - .03), (0, 1.38, z + .04), wide, .105, 32)
    for i in range(10):
        a = 2 * pi * i / 10
        at = V((.145 * math.cos(a), 1.38 + .145 * math.sin(a), 2.74))
        sweep("iron_forged", [at, at + V((.02 * math.cos(a), .02 * math.sin(a), .09)), at + V((.045 * math.cos(a), .045 * math.sin(a), .15))],
              .012)


def drive():
    """A cylinder on each side and, on the left, the great gear that turns with the wheels."""
    for side in (-1, 1):
        x = side * .55
        rod("bronze", (x, .62, .9), (x, 1.02, .9), .085, 24)
        for y in (.6, 1.02):
            tube("iron_forged", (x, y, .9), (x, y + .04, .9), .1, .06, 24)
        rod("iron_forged", (x, .62, .9), (x, -.05, .72), .022, 10)
        sweep("bronze", [(side * .34, .5, 1.55), (side * .55, .55, 1.4), (side * .57, .62, .98)], .022)
    with moving("drive", (-.67, -.28, .66), motion="wheel", axis=ROLLS, turns=2.0):
        gear("bronze", 24, .022, .05, (0, 0, 0), ALONG_X, spokes=6)
    rod("iron_forged", (-.56, -.28, .66), (-.72, -.28, .66), .035, 12)


def tiller():
    """From the front axle up into the driver's hands, beside a pressure dial."""
    sweep("iron_forged", [(.28, .3, DECK), (.26, .24, 1.45), (.2, .1, 1.82)], .026)
    strut("oak", V((.02, .1, 1.84)), V((.38, .1, 1.84)), .032)
    for x in (.02, .38):
        lathe("bronze", [(0, -.025), (.036, -.015), (.036, .015), (0, .025)], (x, .1, 1.84), ALONG_X, 16)
    gear("iron_forged", 16, .016, .025, (.27, .27, 1.2), spokes=4)
    rod("bronze", (-.24, .34, 1.4), (-.24, .34, 1.62), .018, 10)
    lathe("bronze", [(0, -.03), (.085, -.02), (.09, .02), (.075, .025), (0, .02)], (-.24, .33, 1.68), turned(pi / 2), 32)
    plate("linen", [(.06 * math.cos(2 * pi * i / 20), .06 * math.sin(2 * pi * i / 20)) for i in range(20)], .006,
          (-.24, .302, 1.68), X90)
    rod("iron_forged", (-.24, .296, 1.68), (-.21, .296, 1.715), .004, 6)


def bed():
    """Low sides of planks between posts, a pointed arch in the tailboard."""
    for side in (-1, 1):
        for z, h in ((DECK + .11, .17), (DECK + .29, .17)):
            box("oak", (.06, 1.34, h), (side * .665, -1.08, z), edge=.008)
        rod("oak_dark", (side * .665, -1.77, 1.33), (side * .665, -.39, 1.33), .035, 12)
        for y in (-1.74, -1.08, -.42):
            box("oak_dark", (.09, .09, .5), (side * .68, y, DECK + .24))
            lathe("bronze", [(0, 0), (.045, .01), (.05, .045), (.02, .08), (0, .09)], (side * .68, y, DECK + .49), sides=16)
            for z in (DECK + .11, DECK + .29):
                rivet((side * .728, y, z), turned(0, side * pi / 2), .016)
    for z in (DECK + .11, DECK + .29):
        box("oak", (1.27, .06, .17), (0, -1.73, z), edge=.008)
    pointed_frame("iron_forged", .42, .08, .03, .02, (0, -1.775, DECK + .04), X90)
    rod("oak_dark", (-.67, -1.73, 1.33), (.67, -1.73, 1.33), .035, 12)


def fittings():
    """Two lanterns beside the boiler and a coil of rope."""
    for side in (-1, 1):
        x = side * .62
        sweep("iron_forged", [(side * .56, 1.2, .84), (x, 1.5, 1.15), (x, 1.62, 1.36), (x, 1.7, 1.3)], .016)
        lathe("bronze", [(0, 1.3), (.075, 1.27), (.08, 1.25), (0, 1.25)], (x, 1.7, 0), sides=16)
        lathe("fire", [(0, 1.25), (.058, 1.23), (.062, 1.13), (0, 1.12)], (x, 1.7, 0), sides=16)
        lathe("bronze", [(0, 1.12), (.068, 1.12), (.04, 1.08), (0, 1.07)], (x, 1.7, 0), sides=16)
        for i in range(4):
            a = pi / 4 + i * pi / 2
            at = (x + .062 * math.cos(a), 1.7 + .062 * math.sin(a))
            rod("iron_forged", (*at, 1.11), (*at, 1.26), .007, 6)
    for n in range(3):
        coil = [(.45 + (.16 - .03 * n) * math.cos(2 * pi * i / 24), -.2 + (.16 - .03 * n) * math.sin(2 * pi * i / 24),
                 DECK + .02 + .035 * n) for i in range(24)]
        sweep("rope", coil, .022, closed=True, round_=1)


def cargo():
    """What shows while the wagon carries something."""
    with moving("cover", (0, -1.1, DECK), motion="cover", axis="z"):
        box("oak", (.55, .5, .36), (-.28, -.28, .18), edge=.015)
        for x in (-.48, -.08):
            box("iron_forged", (.05, .52, .38), (x, -.28, .18))
        lathe("oak_dark", [(0, 0), (.19, 0), (.23, .14), (.24, .26), (.23, .38), (.19, .52), (0, .52)], (.32, -.26, 0), sides=28)
        for z in (.07, .26, .45):
            tube("iron_forged", (.32, -.26, z - .018), (.32, -.26, z + .018), .245 if z == .26 else .222, .18, 28)
        for x, y, s in ((-.3, .28, 1.0), (.16, .24, 1.15), (-.05, .08, .85)):
            lathe("linen", [(0, 0), (.16 * s, .01), (.19 * s, .1 * s), (.15 * s, .25 * s), (.05 * s, .32 * s), (.075 * s, .38 * s),
                            (0, .37 * s)], (x, y, 0), sides=20)
            tube("rope", (x, y, .31 * s), (x, y, .335 * s), .062 * s, .03, 16)


def make():
    chassis()
    for side, mark_ in ((-1, "l"), (1, "r")):
        wheel(f"wheel_rear_{mark_}", side, -1.1, REAR, 12)
        wheel(f"wheel_front_{mark_}", side, 1.25, FRONT, 10)
    boiler()
    chimney()
    drive()
    tiller()
    bed()
    fittings()
    cargo()
    for thing, _ in parts:
        thing["coarse"] = True
