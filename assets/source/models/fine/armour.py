"""Weapons, armour and work clothes as single things, for the pictures in the menus. Seen from the front (-y).

GOODS: name: (what builds it, turn in the picture in degrees, seen from the front).
"""
import math
from functools import partial

from mathutils import Matrix, Vector

import kit
from arms import tiers, tiers2, tiers3
from arms.body import FRONT, haft
from kit import *

pi = math.pi
LINEN, WOOL, DYE = "tint_8a7450", "tint_3f3020", "tint_5a1a16"


def flat(deep):
    """A body is not as deep as it is wide."""
    return Matrix.Scale(deep, 4, (0, 1, 0))


def between(profile, z):
    for (r0, z0), (r1, z1) in zip(profile, profile[1:]):
        if z0 <= z <= z1:
            return r0 + (r1 - r0) * (z - z0) / max(z1 - z0, 1e-6)
    return profile[-1][0]


def smooth(profile, steps=40):
    """The same line through its points, without corners."""
    low, high = profile[0][1], profile[-1][1]
    out = []
    for i in range(steps + 1):
        z = low + (high - low) * i / steps
        near = [between(profile, min(max(z + (high - low) * d, low), high)) for d in (-.07, -.035, 0, .035, .07)]
        out.append((sum(near) / 5, z))
    if profile[-1][0] == 0:
        out.append((0, high + .001))
    return out


def cloth(profile, colour, quilt=0, mail=False, deep=.62, seams=0):
    """A sewn or linked thing round an axis; quilt is how far apart its rows of stitches lie."""
    line = smooth(profile, 90 if quilt or mail else 40)
    if quilt:
        line = [(r + .006 * abs(math.sin(pi * z / quilt)), z) for r, z in line]
    if mail:
        line = [(r + .0035 * abs(math.sin(pi * z / .013)), z) for r, z in line]
    with placed((0, 0, 0), flat(deep)):
        lathe("steel" if mail else colour, line, sides=56)
        for i in range(seams):
            a = 2 * pi * i / seams
            sweep(colour, [((r + .003) * math.cos(a), (r + .003) * math.sin(a), z) for r, z in line[::4]], .0035)
    return line


def ring(surface, radius, z, wire, deep=.62):
    with placed((0, 0, 0), flat(deep)):
        sweep(surface, [(radius * math.cos(a), radius * math.sin(a), z) for a in (i * pi / 24 for i in range(48))], wire, closed=True)


TORSO = [(.200, 0), (.186, .10), (.165, .22), (.196, .38), (.205, .44), (.175, .52), (.085, .57), (.080, .60)]
DOME = [(.112, 0), (.116, .05), (.110, .10), (.088, .15), (.050, .182), (.0, .192)]
LEG = [(.050, 0), (.058, .10), (.068, .18), (.060, .26), (.078, .36), (.094, .50)]


def arms_of(colour, quilt=0, mail=False, long=.30, wide=.058):
    for side in (-1, 1):
        way = Vector((side * .40, -.06, -1)).normalized()
        line = [(wide * .72, 0), (wide * .84, long * .4), (wide, long * .9), (wide * .8, long), (0, long + .012)]
        line = smooth(line[:-1], 60) + [line[-1]]
        if quilt:
            line = [(r + .005 * abs(math.sin(pi * z / quilt)), z) for r, z in line]
        if mail:
            line = [(r + .003 * abs(math.sin(pi * z / .013)), z) for r, z in line]
        foot = Vector((side * .165, 0, .49)) + way * long
        lathe("steel" if mail else colour, line, foot, towards(-way), sides=36)


def cap(kind):
    if kind == "work":
        cloth([(.108, 0), (.128, .03), (.134, .07), (.11, .115), (.05, .135), (0, .138)], WOOL, deep=.9)
        ring(WOOL, .110, .006, .013, .9)
        plate(DYE, [(-.012, 0), (.012, 0), (.03, .10), (0, .16), (-.03, .10)], .004, (.085, -.09, .03), turned(1.35, 0, -.5), edge=.001)
        return
    if kind == "padded":
        cloth(DOME, LINEN, quilt=.034, deep=.95, seams=14)
        ring(LINEN, .118, .004, .010, .95)
        for side in (-1, 1):
            plate(LINEN, [(-.035, 0), (.035, 0), (.028, -.09), (0, -.12), (-.028, -.09)], .016, (side * .108, -.01, .012), turned(pi / 2, 0, side * pi / 2), edge=.006)
            sweep("rope", [(side * .108, -.012, -.10), (side * .09, -.03, -.15), (side * .095, -.02, -.20)], .003)
        return
    if kind == "riveted":
        cloth([(.165, -.17), (.150, -.13), (.112, -.05), (.112, 0)] + DOME[1:], LINEN, mail=True, deep=.92)
        # The face shows in a hood of rings.
        face = [(.062 * math.cos(a), .078 * math.sin(a)) for a in (i * pi / 16 for i in range(32))]
        plate("tint_17130f", face, .02, (0, -.098, .035), FRONT, edge=.002)
        sweep("bronze", [(x, -.110, .035 + z) for x, z in face], .005, closed=True)
        return
    cloth(DOME, "steel", deep=1.05)
    lathe("steel", [(.100, -.13), (.112, -.10), (.114, 0), (.112, .02)], sides=56)
    # The face plate comes forward to an edge.
    for side in (-1, 1):
        plate("steel", [(0, -.13), (side * .098, -.10), (side * .110, .02), (0, .035)] if side > 0 else [(0, .035), (-.110, .02), (-.098, -.10), (0, -.13)],
              .008, (0, -.128, 0), turned(0, 0, side * .55) @ FRONT, edge=.002)
        box("tint_0d0b09", (.062, .012, .011), (side * .046, -.121, .002), turned(0, 0, side * .55), edge=.001)
        for i in range(3):
            for k in range(2):
                rod("tint_0d0b09", (side * (.034 + .02 * k), -.140 + .02 * k, -.045 - .02 * i), (side * (.034 + .02 * k), -.112 + .02 * k, -.045 - .02 * i), .0045, 10)
        gear("bronze", 14, .0034, .012, (side * .118, -.02, .012), turned(0, pi / 2, 0), spokes=0, bore=.004)
    sweep("bronze", [(0, -.120 * math.cos(a), .035 + .160 * math.sin(a)) for a in (i * pi / 20 for i in range(1, 20))], .006)
    ring("bronze", .118, .030, .005, 1.05)


def body(kind):
    if kind == "work":
        cloth(TORSO, WOOL)
        arms_of(WOOL)
        ring("leather", .176, .205, .014)
        box("bronze", (.045, .012, .04), (0, -.122, .205), edge=.004)
        plate(LINEN, [(-.055, 0), (.055, 0), (0, -.12)], .006, (0, -.082, .592), turned(.32, 0, 0) @ FRONT, edge=.002)
        return
    if kind == "padded":
        cloth(TORSO, LINEN, quilt=.075, seams=22)
        arms_of(LINEN, quilt=.042)
        ring("leather", .176, .205, .010)
        for i in range(6):
            rod("bronze", (0, -.112 - .012 * (i in (3, 4, 5)), .12 + i * .07), (0, -.142, .12 + i * .07), .010, 14)
        return
    if kind == "riveted":
        cloth(TORSO, LINEN, mail=True)
        arms_of(LINEN, mail=True)
        ring("leather", .180, .205, .013)
        box("bronze", (.045, .012, .04), (0, -.126, .205), edge=.004)
        ring("bronze", .205, .004, .006)
        ring("leather", .086, .598, .009)
        return
    cloth([(.178, .10), (.165, .20), (.198, .36), (.200, .44), (.165, .52), (.088, .56)], "steel", deep=.72)
    cloth([(.100, .555), (.080, .60), (.088, .635)], "steel", deep=.85)
    ring("bronze", .090, .635, .006, .85)
    for i in range(3):          # hoops over the hips
        cloth([(.215 - .012 * i, .02 + .035 * i), (.200 - .012 * i, .075 + .035 * i)], "steel", deep=.72)
        ring("bronze", .216 - .012 * i, .02 + .035 * i, .004, .72)
    sweep("steel", [(0, -r * .72 - .002, z) for r, z in smooth([(.166, .20), (.198, .36), (.200, .44), (.170, .515)], 16)], .007)
    for side in (-1, 1):
        for i in range(3):
            lathe("steel", [(0, .062 - .008 * i), (.048, .048 - .006 * i), (.082 - .006 * i, 0), (.078 - .006 * i, -.004)],
                  (side * (.180 + .030 * i), -.005, .500 - .045 * i), turned(0, side * (.75 + .16 * i), 0), sides=36)
        gear("bronze", 18, .0042, .012, (side * .098, -.135, .455), FRONT, spokes=5, bore=.006)


def limbs(kind):
    for side in (-1, 1):
        with placed((side * .098, 0, 0)):
            if kind == "work":
                cloth(LEG, WOOL, deep=1)
                lathe("leather", [(.050, -.03), (.062, .0), (.060, .13), (.066, .14)], sides=30)
                box("leather", (.078, .16, .035), (0, -.035, -.035), edge=.014)
            elif kind == "padded":
                cloth(LEG, LINEN, quilt=.045, deep=1, seams=12)
                box("leather", (.078, .16, .035), (0, -.035, -.012), edge=.014)
                sweep("leather", [(.069 * math.cos(a), .069 * math.sin(a), .245) for a in (i * pi / 16 for i in range(32))], .006, closed=True)
            elif kind == "riveted":
                cloth(LEG, LINEN, mail=True, deep=1)
                lathe("steel", [(0, .03), (.034, .022), (.052, 0)], (0, -.055, .245), towards((0, -1, .1)), sides=28)
                sweep("leather", [(.072 * math.cos(a), .072 * math.sin(a), .245) for a in (i * pi / 16 for i in range(32))], .006, closed=True)
                box("leather", (.078, .16, .035), (0, -.035, -.012), edge=.014)
            else:
                cloth([(.056, 0), (.066, .10), (.074, .17), (.066, .215)], "steel", deep=1)
                cloth([(.074, .285), (.086, .38), (.100, .50)], "steel", deep=1)
                lathe("leather", [(.058, .20), (.060, .30)], sides=30)
                lathe("steel", [(0, .042), (.040, .032), (.066, .004), (.064, 0)], (0, -.046, .25), towards((0, -1, .08)), sides=32)
                gear("bronze", 16, .0040, .010, (0, -.092, .253), towards((0, -1, .08)), spokes=0, bore=.004)
                for z, r in ((.004, .060), (.496, .101)):
                    ring("bronze", r, z, .005, 1)
                sweep("steel", [(0, -r - .002, z) for r, z in smooth([(.066, .10), (.074, .17)], 8)], .006)
                for i in range(4):
                    box("steel", (.080 - .008 * i, .055, .030 - .004 * i), (0, -.015 - .038 * i, .004 - .008 * i), edge=.008)


def shoulders(kind):
    if kind == "padded":        # a short cape over both shoulders, tied at the throat
        cloth([(.235, 0), (.215, .05), (.150, .11), (.085, .14), (.078, .175)], LINEN, quilt=.032, deep=.66, seams=16)
        ring("leather", .082, .172, .008)
        for side in (-1, 1):
            sweep("leather", [(side * .012, -.056, .170), (side * .03, -.075, .13), (side * .022, -.108, .085)], .004)
        return
    if kind == "riveted":
        cloth([(.240, 0), (.220, .055), (.155, .115), (.088, .145), (.080, .165)], LINEN, mail=True, deep=.66)
        ring("leather", .084, .165, .012)
        ring("bronze", .238, .004, .005, .66)
        box("bronze", (.032, .012, .028), (0, -.062, .158), edge=.004)
        return
    for side in (-1, 1):        # two pauldrons of three lames each, beside one another as on a wall
        with placed((side * .135, 0, 0), turned(0, side * .35, 0)):
            for i in range(3):
                lathe("steel", [(0, .096 - .016 * i), (.062 + .004 * i, .072 - .014 * i), (.098 + .006 * i, .010), (.094 + .006 * i, .004)],
                      (side * .012 * i, 0, -.046 * i), turned(0, side * .18 * i, 0), sides=36)
                ring("bronze", .098 + .006 * i, .010 - .046 * i, .004, 1)
            gear("bronze", 16, .0038, .012, (0, -.094, .040), FRONT, spokes=5, bore=.005)
            sweep("leather", [(-side * .08, -.02, .08), (-side * .115, -.02, .03), (-side * .10, -.02, -.03)], .007)


def sleeves(kind):
    for side in (-1, 1):
        with placed((side * .085, 0, 0), turned(0, -side * .07, 0)):
            if kind == "padded":
                cloth([(.040, 0), (.046, .06), (.062, .20), (.058, .27), (.070, .40)], LINEN, quilt=.034, deep=.85, seams=8)
                for z, r in ((.018, .045), (.255, .064)):
                    ring("leather", r, z, .007, .85)
            elif kind == "riveted":
                cloth([(.040, 0), (.046, .06), (.060, .20), (.056, .27), (.068, .40)], LINEN, mail=True, deep=.85)
                ring("leather", .070, .398, .008, .85)
                for k in range(5):  # splints along the forearm, laced on
                    a = -pi / 2 + (k - 2) * .42
                    sweep("steel", [(r * math.cos(a), r * .85 * math.sin(a), z) for r, z in ((.046, .02), (.054, .09), (.067, .20))], .0075)
                for z, r in ((.035, .050), (.185, .066)):
                    ring("leather", r, z, .006, .85)
            else:
                cloth([(.040, 0), (.047, .06), (.064, .19), (.062, .215)], "steel", deep=.85)
                lathe("leather", [(.052, .21), (.054, .27)], sides=30)
                cloth([(.060, .265), (.064, .30), (.074, .39)], "steel", deep=.85)
                for z, r in ((.006, .042), (.210, .064), (.268, .062), (.388, .075)):
                    ring("bronze", r, z, .0045, .85)
                lathe("steel", [(0, .034), (.030, .024), (.044, 0)], (0, -.050, .240), towards((0, -1, 0)), sides=28)
                gear("bronze", 14, .0036, .010, (0, -.086, .240), FRONT, spokes=0, bore=.004)


def gloves(kind):
    for side in (-1, 1):
        with placed((side * .095, 0, 0), turned(0, side * .10, 0)):
            if kind == "plate":
                tiers.gauntlet(0, 3)
                continue
            hide = "leather" if kind == "padded" else "tint_2a1a10"
            lathe(LINEN if kind == "padded" else "leather", [(.056, .08), (.052, .13), (.043, .27), (.040, .29)], sides=24)
            if kind == "padded":
                for z in (.12, .16, .20):
                    ring("rope", .054 - (z - .12) * .09, z, .0035, 1)
            plate(hide, [(-.038, .29), (.038, .29), (.052, .40), (.030, .475), (-.030, .475), (-.048, .40)], .038, (0, 0, 0), FRONT, edge=.014)
            rod(hide, (-side * .042, -.010, .33), (-side * .072, -.018, .405), .016, 12)
            ring("leather", .043, .285, .007, .8)
            if kind == "riveted":   # a mail back and three little plates over the knuckles
                plate("steel", [(-.034, .305), (.034, .305), (.042, .39), (-.042, .39)], .006, (0, -.023, 0), FRONT, edge=.002)
                for i in range(3):
                    box("iron_forged", (.022, .010, .030), ((i - 1) * .026, -.022, .425), edge=.004)
                for x in (-.028, .028):
                    for z in (.316, .378):
                        rivet((x, -.027, z), towards((0, -1, 0)), .006)


def belt(kind):
    ring("leather", .150, .20, .016, .72)
    ring("leather", .152, .178, .010, .72)
    box("bronze", (.052, .014, .046), (0, -.120, .19), edge=.005)
    box("leather", (.030, .010, .022), (0, -.128, .19), edge=.002)
    if kind == "padded":
        box("leather", (.062, .045, .075), (.110, -.085, .145), turned(0, 0, .62), edge=.012)
        for i in range(-2, 3):  # padded flaps in front
            if i:
                plate(LINEN, [(-.026, .175), (.026, .175), (.022, .085), (0, .06), (-.022, .085)], .016, (i * .056, -.112 + .008 * abs(i), 0), FRONT, edge=.006)
        return
    if kind == "riveted":
        cloth([(.190, 0), (.176, .06), (.160, .12), (.150, .185)], LINEN, mail=True, deep=.72)
        ring("bronze", .189, .006, .005, .72)
        for side in (-1, 1):
            sweep("leather", [(side * .04, -.112, .19), (side * .05, -.132, .12), (side * .052, -.138, .05)], .007)
        return
    for side in (-1, 1):        # two tassets of three bands each
        for i in range(3):
            w, z = .046 + .006 * i, .165 - .052 * i
            plate("steel", [(-w, z), (w, z), (w + .006, z - .055), (0, z - .068), (-w - .006, z - .055)], .010,
                  (side * .072, -.116 - .006 * i, 0), turned(0, 0, side * .28) @ FRONT, edge=.003)
            rivet((side * .072, -.126 - .006 * i, z - .012), towards((0, -1, 0)), .008)
        lathe("leather", [(.006, .19), (.006, .15)], (side * .072, -.112, 0), sides=10)
    gear("bronze", 16, .0036, .012, (0, -.134, .19), FRONT, spokes=5, bore=.005)


def shoes(kind):
    for side in (-1, 1):
        with placed((side * .075, 0, 0), turned(0, 0, side * .45)):  # toes a little apart, so that their shape shows
            sole = "leather" if kind == "padded" else "tint_2a1a10"
            box(sole, (.096, .235, .018), (0, -.045, .009), edge=.008)
            if kind == "plate":
                box("iron_forged", (.090, .090, .080), (0, .020, .056), edge=.028)
                for i in range(5):
                    box("steel", (.092 - .006 * i, .052, .066 - .010 * i), (0, -.015 - .031 * i, .050 - .006 * i), edge=.014)
                lathe("steel", [(.046, .075), (.052, .14), (.056, .17)], (0, .022, 0), sides=28)
                for z, r in ((.08, .049), (.168, .058)):
                    with placed((0, .022, 0)):
                        ring("bronze", r, z, .005, 1)
                continue
            upper = LINEN if kind == "padded" else "leather"
            box(upper, (.088, .095, .075), (0, .020, .054), edge=.032)
            box(upper, (.084, .125, .052), (0, -.085, .043), edge=.024)
            lathe(upper, [(.044, .065), (.046, .12), (.052, .15)], (0, .022, 0), sides=28)
            with placed((0, .022, 0)):
                ring("leather", .052, .148, .007, 1)
                ring("leather", .047, .095, .005, 1)
            if kind == "padded":
                for y in (-.05, -.08):
                    sweep("rope", [(-.044, y, .040), (0, y, .072), (.044, y, .040)], .0035)
            else:
                box("iron_forged", (.088, .055, .046), (0, -.130, .038), edge=.022)
                for x in (-.030, 0, .030):
                    rivet((x, -.158, .040), towards((0, -1, 0)), .007)


def staff(kind):
    haft(0, 0, 1.15, .020)
    top = Vector((0, 0, 1.30))
    if kind == "gale":          # a slow whirl of bronze round a pale stone
        lathe("tint_a9d3dd", [(0, -.06), (.042, -.04), (.06, 0), (.042, .04), (0, .06)], top, sides=32)
        for turn in range(3):
            way = [(math.cos(a + turn * 2 * pi / 3) * r, math.sin(a + turn * 2 * pi / 3) * r, 1.14 + .30 * u)
                   for u in (i / 24 for i in range(25)) for a, r in [(u * 3.6, .022 + .088 * math.sin(pi * min(u * 1.05, 1)))]]
            sweep("bronze", way, .008)
    elif kind == "frost":       # a crown of ice in steel
        for i in range(7):
            a, long, lean = i * 2.4, .20 - .016 * i, .10 + .085 * i
            way = Vector((math.cos(a) * lean, math.sin(a) * lean, 1))
            lathe("tint_bfe4f2", [(0, 0), (.026, .03), (.021, long * .7), (0, long)], (math.cos(a) * .018, math.sin(a) * .018, 1.18), towards(way), sides=6)
        lathe("steel", [(.022, 1.10), (.036, 1.14), (.056, 1.20), (.050, 1.205), (.03, 1.17)], sides=8)
    else:                       # a coal in an iron cage
        lathe("hot", [(0, -.052), (.036, -.036), (.05, 0), (.036, .036), (0, .052)], top, sides=20)
        for i in range(6):
            a = i * pi / 3
            sweep("iron_forged", [(math.cos(a) * r, math.sin(a) * r, 1.14 + z) for r, z in ((.02, 0), (.066, .06), (.082, .15), (.060, .24), (.008, .32))], .008)
        ring("bronze", .083, 1.29, .006, 1)
        lathe("iron_forged", [(0, 1.44), (.02, 1.455), (0, 1.52)], sides=8)
    ring("bronze", .026, 1.10, .008, 1)


def arrow():
    for i in range(5):
        with placed((.036 * (i - 2), .012 * (i % 2), .02 * abs(i - 2)), turned(0, .05 * (i - 2), 0)):
            rod("oak", (0, 0, .02), (0, 0, .70), .0065, 10)
            plate("steel", [(-.016, .69), (0, .70), (.016, .69), (0, .775)], .006, (0, 0, 0), FRONT, edge=.001)
            for a in (.4, 2.5, 4.6):
                plate("tint_d9cdb4" if i % 2 else DYE, [(.006, .04), (.034, .05), (.034, .12), (.006, .17)], .003, (0, 0, 0), turned(0, 0, a) @ FRONT, edge=0)
    for z in (.30, .33):
        ring("leather", .092, z, .008, .28)


def two_fists():
    for side in (-1, 1):
        with placed((side * .085, 0, 0), turned(0, side * .12, 0)):
            tiers.gauntlet(0, 1)


GEAR = {"longsword": (partial(tiers.longsword, 0), 42), "axe": (partial(tiers.axe, 0), 38), "mace": (partial(tiers.mace, 0), 38),
        "dagger": (partial(tiers.dagger, 0), 42), "bow": (partial(tiers3.bow, 0), -32), "shield": (partial(tiers2.shield, 0), 0)}
MAKES = ("work", "padded", "riveted", "plate")
NAMES = {"head": (cap, "work_cap", "padded_cap", "riveted_coif", "plate_helm"), "body": (body, "work_coat", "padded_jack", "riveted_shirt", "plate_breast"),
         "limbs": (limbs, "work_hose", "padded_hose", "riveted_hose", "plate_legs")}

# The five further places, which have no work clothes: padded, riveted, plate.
PLACES = ((shoulders, "padded_mantle", "riveted_mantle", "plate_pauldrons"), (sleeves, "padded_sleeves", "riveted_sleeves", "plate_bracers"),
          (gloves, "padded_gloves", "riveted_mitts", "plate_gauntlets"), (belt, "padded_belt", "riveted_skirt", "plate_tassets"),
          (shoes, "padded_shoes", "riveted_shoes", "plate_sabatons"))

GOODS = {"arrow": (arrow, 40, True), "arms.fists": (two_fists, 0, True)}
for name, (build, turn) in GEAR.items():
    GOODS[f"arms.{name}"] = (partial(build, 1), turn, True)
    GOODS[f"fine_{name}"] = (partial(build, 3), turn, True)
for name in ("gale", "frost", "ember"):
    GOODS[f"arms.{name}"] = (partial(staff, name), 38, True)
for build, *names in NAMES.values():
    for make_, name in zip(MAKES, names):
        GOODS[f"arms.{name}" if make_ == "work" else name] = (partial(build, make_), 0, True)
for build, *names in PLACES:
    for make_, name in zip(MAKES[1:], names):
        GOODS[name] = (partial(build, make_), 0, True)
