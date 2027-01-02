"""Goods of the first stages and the kitchen that have no model elsewhere, for the pictures in the menus.

GOODS: name: (what builds it, turn in the picture in degrees, seen from the front).
"""
import math
from functools import partial

from goods.shapes import heap, tint
from kit import *

pi = math.pi


def ore(colour, seed):
    heap(0, 0, colour, .085, seed, 6, 10)


def mud():
    lathe(tint("3a281c"), [(0, 0), (.22, 0), (.20, .035), (.15, .06), (.13, .10), (.07, .13), (0, .15)], sides=22)
    for i in range(7):
        a = i * 2.4
        lathe(tint("5a3020"), [(0, -.02), (.024, 0), (0, .022)], (.12 * math.cos(a), .12 * math.sin(a), .10 - .01 * i), sides=6)


def salt():
    lathe("linen", [(0, 0), (.10, 0), (.13, .05), (.12, .12), (.085, .16), (.11, .19)], sides=30)
    heap(0, 0, "e8ecf4", .045, 5, 4, 1)
    for i in range(16):
        a, r = i * 2.4, .078 * math.sqrt(i / 16)
        lathe(tint("dfe8f6"), [(0, -.022), (.02, 0), (0, .026)], (r * math.cos(a), r * math.sin(a), .175 + .02 * (1 - r / .08)), turned(i, i * .7, 0), sides=4)
    sweep("rope", [(.092 * math.cos(a), .092 * math.sin(a), .157) for a in (i * pi / 16 for i in range(32))], .006, closed=True)


def bread():
    crust, cut = tint("a8682e"), tint("ecd2a0")
    for x, y, z, turn in ((-.10, .05, 0, .3), (.09, -.03, 0, -.2), (0, .02, .11, .9)):
        with placed((x, y, z), turned(0, 0, turn)):
            lathe(crust, [(0, 0), (.09, .01), (.115, .045), (.09, .095), (0, .125)], sides=32)
            for u in (-.04, 0, .04):
                box(cut, (.012, .11 - abs(u), .008), (u, 0, .118 - abs(u) * .35), edge=.003)


def bowl():
    lathe("oak", [(0, 0), (.08, 0), (.085, .015), (.17, .10), (.18, .13), (.165, .13), (.15, .10), (0, .09)], sides=44)
    lathe(tint("c08a3c"), [(0, .112), (.156, .110), (.150, .100)], sides=40)
    for i in range(12):
        a = i * 2.4
        r = .13 * math.sqrt(i / 12)
        lathe(tint(("d8b060", "8a9a48", "b5562c")[i % 3]), [(0, -.012), (.018, 0), (0, .012)], (r * math.cos(a), r * math.sin(a), .116), sides=8)
    rod("oak_dark", (.05, .02, .11), (.22, .13, .25), .010, 12)


def tankard(liquid, tall):
    for i in range(12):
        a = i * pi / 6
        box("oak", (.056, .018, tall), (.10 * math.cos(a), .10 * math.sin(a), tall / 2), turned(0, 0, a + pi / 2), edge=.004)
    for z in (.03, tall - .035):
        tube("iron_forged", (0, 0, z - .012), (0, 0, z + .012), .116, .10, 40, .002)
    lathe(tint(liquid), [(0, tall - .02), (.094, tall - .02), (.09, tall - .04)], sides=32)
    lathe(tint("f0e4c4"), [(0, tall + .014), (.06, tall + .02), (.10, tall), (.08, tall - .02)], sides=24)
    sweep("oak_dark", [(.11, 0, tall * .85), (.19, 0, tall * .82), (.205, 0, tall * .5), (.18, 0, tall * .22), (.11, 0, tall * .2)], .014)


def ham(meat, fat, smoked):
    lathe(tint(meat), [(0, -.02), (.09, 0), (.125, .07), (.11, .16), (.06, .24), (.034, .29), (0, .30)], turn=turned(pi / 2, 0, .6), place=(0, 0, .12), sides=36)
    lathe(tint(fat), [(0, -.024), (.075, -.012), (.094, .004)], turn=turned(pi / 2, 0, .6), place=(0, 0, .12), sides=36)
    lathe(tint("e6dcc4"), [(0, .28), (.018, .29), (.018, .36), (.03, .37), (.024, .395), (0, .40)], turn=turned(pi / 2, 0, .6), place=(0, 0, .12), sides=18)
    if smoked:
        for u in (.07, .15):
            sweep("rope", [(math.cos(.6) * r * math.cos(a) + math.sin(.6) * u, math.sin(.6) * r * math.cos(a) - math.cos(.6) * u, .12 + r * math.sin(a))
                           for r in [.13 - (u - .07) * .15] for a in (i * pi / 16 for i in range(32))], .006, closed=True)


def spring():
    sweep("bronze", [(.10 * math.cos(a), .10 * math.sin(a), .02 + a * .0105) for a in (i * pi / 12 for i in range(24 * 5))], .015)
    for z in (0, .33):
        tube("steel", (0, 0, z), (0, 0, z + .022), .125, .05, 36, .003)


def leaf(at, turn, long, wide, lift, colour="4f7a24"):
    """A pointed leaf that bends over."""
    out, side, up = V((math.cos(turn), math.sin(turn), 0)), V((-math.sin(turn), math.cos(turn), 0)), V((0, 0, 1))
    at = V(at)
    middle = at + out * long * .5 + up * lift
    points = [at, middle + side * wide / 2, middle + up * wide * .12, middle - side * wide / 2, at + out * long + up * lift * .55]
    faces = [(0, 1, 2), (0, 2, 3), (1, 4, 2), (2, 4, 3)]
    finish(raw(points, faces + [f[::-1] for f in faces]), tint(colour), edge=0)


def seed_tray():
    for s in (-1, 1):
        box("oak", (.42, .025, .07), (0, s * .14, .035), edge=.004)
        box("oak", (.025, .28, .07), (s * .21, 0, .035), edge=.004)
    box(tint("3a2616"), (.40, .26, .04), (0, 0, .025), edge=.004)
    for i in range(5):
        for j in range(3):
            at = (-.16 + .08 * i, -.085 + .085 * j, .045)
            for k in range(2):
                leaf(at, k * pi + i + j, .045, .028, .04, "6ea02c")


def compost():
    lathe(tint("32210f"), [(0, 0), (.23, 0), (.20, .05), (.12, .10), (.05, .14), (0, .15)], sides=22)
    for i in range(30):
        a, r = i * 2.4, .19 * math.sqrt(i / 30)
        lathe(tint(("4a3018", "241608", "8a7038")[i % 3]), [(0, -.018), (.026, 0), (0, .016)], (r * math.cos(a), r * math.sin(a), .145 - .55 * r), turned(i, i, 0), sides=5)
    for k in range(3):
        leaf((.03 * k - .03, 0, .14), k * 2.2, .11, .055, .06, "7a8a28")


def pea():
    for x, y, turn in ((-.06, .05, .3), (.05, -.03, -.2), (0, -.11, .9)):
        with placed((x, y, .03), turned(0, 0, turn)):
            sweep(tint("4c8a22"), [(-.15, 0, .03), (-.08, 0, 0), (0, 0, -.008), (.08, 0, 0), (.15, 0, .035)], .024)
            for i in range(5):
                lathe(tint("8cc43c"), [(0, -.026), (.020, -.017), (.027, 0), (.020, .017), (0, .026)], (-.085 + .043 * i, 0, .022), sides=14)


def squash():
    for x, y, r, turn in ((-.08, .05, .13, 0), (.14, -.06, .095, 1)):
        for i in range(9):
            a = 2 * pi * i / 9 + turn
            lathe(tint("e8961c" if i % 2 else "d67e12"), [(0, 0), (r * .42, r * .1), (r * .55, r * .65), (r * .38, r * 1.15), (0, r * 1.22)],
                  (x + math.cos(a) * r * .48, y + math.sin(a) * r * .48, 0), sides=14)
        rod(tint("5c6a22"), (x, y, r * 1.1), (x + .02, y + .01, r * 1.55), r * .10, 8)


def turnip():
    for x, y, lean in ((-.09, .02, -.3), (.09, -.02, .35), (0, .11, 0)):
        with placed((x, y, .02), turned(0, lean, 0)):
            lathe(tint("e8e0cc"), [(0, -.02), (.012, 0), (.07, .05), (.09, .10), (.075, .15)], sides=28)
            lathe(tint("8a3a68"), [(.075, .15), (.05, .175), (0, .185)], sides=28)
            for k in range(3):
                leaf((0, 0, .175), k * 2.1, .13, .07, .11)


def egg():
    lathe("straw", [(0, 0), (.17, 0), (.20, .05), (.17, .06), (.11, .03), (0, .03)], sides=24)
    for i in range(36):
        a = i * 2.4
        rod("straw", (.15 * math.cos(a), .15 * math.sin(a), .05), (.19 * math.cos(a + .5), .19 * math.sin(a + .5), .06 + .02 * (i % 3)), .005, 5)
    for x, y, t in ((-.06, .03, .5), (.06, .02, -.4), (0, -.07, 1.3)):
        with placed((x, y, .085), turned(t, 1.2, t)):
            lathe(tint("eadfc4"), [(0, -.062), (.028, -.053), (.045, -.022), (.044, .014), (.030, .047), (0, .064)], sides=24)


def jug(liquid):
    lathe("lime", [(0, 0), (.09, 0), (.13, .06), (.135, .14), (.10, .22), (.065, .27), (.08, .31), (.066, .31), (.055, .27)], sides=36)
    lathe(tint(liquid), [(0, .295), (.066, .295), (0, .30)], sides=28)
    sweep("oak_dark", [(.075, 0, .29), (.17, 0, .26), (.18, 0, .18), (.125, 0, .10)], .017)


def honey():
    lathe(tint("e09a14"), [(0, 0), (.11, 0), (.14, .05), (.14, .15), (.10, .20), (.085, .20), (0, .20)], sides=36)
    lathe("linen", [(0, .235), (.06, .232), (.10, .215), (.115, .175), (.095, .20), (.085, .20)], sides=30)
    sweep("rope", [(.098 * math.cos(a), .098 * math.sin(a), .205) for a in (i * pi / 16 for i in range(32))], .007, closed=True)
    rod("oak", (.16, -.05, .02), (.30, -.10, .03), .012, 10)
    for i in range(4):
        lathe("oak", [(0, -.008), (.035, -.006), (.035, .006), (0, .008)], (.15 - .019 * i, -.046 + .0068 * i, .02), turned(0, pi / 2, -.33), sides=16)


def trout():
    for x, y, turn in ((0, .06, .15), (.02, -.07, -.1)):
        with placed((x, y, .045), turned(0, 0, turn)):
            for colour, z, flat in (("647a60", .012, .55), ("d8c8b0", -.012, .5)):
                lathe(tint(colour), [(0, -.19), (.035, -.13), (.062, -.02), (.052, .08), (.018, .16), (0, .175)], (0, 0, z), Y90, sides=20)
            plate(tint("7a6a48"), [(.16, 0), (.25, .055), (.22, 0), (.25, -.055)], .012, edge=.002)
            plate(tint("7a6a48"), [(-.03, .05), (.05, .095), (.07, .05)], .012, edge=.002)
            lathe(tint("101010"), [(0, -.012), (.012, 0), (0, .012)], (-.135, -.028, .022), sides=10)
            for i in range(9):
                lathe(tint("c4584a"), [(0, -.008), (.009, 0), (0, .008)], (-.08 + .023 * i, -.012 + .018 * (i % 2), .05), sides=6)


def curd():
    box("oak", (.42, .30, .035), (0, 0, .018), edge=.008)
    lathe(tint("f2e8c8"), [(0, .035), (.125, .035), (.135, .07), (.12, .13), (0, .14)], (-.03, 0, 0), sides=36)
    box(tint("f7efd4"), (.075, .09, .06), (.14, -.05, .065), turned(0, 0, .4), edge=.018)
    box("linen", (.13, .12, .012), (.11, .08, .042), turned(0, 0, -.3), edge=.004)


def whey():
    lathe("oak", [(0, 0), (.13, 0), (.16, .22), (.145, .22), (.12, .02), (0, .02)], sides=30)
    for z, r in ((.035, .137), (.18, .157)):
        tube("iron_forged", (0, 0, z - .012), (0, 0, z + .012), r, r - .015, 32, .002)
    lathe(tint("e4dc9c"), [(0, .185), (.147, .185), (0, .19)], sides=30)
    sweep("rope", [(-.155, 0, .19), (-.10, 0, .33), (0, 0, .37), (.10, 0, .33), (.155, 0, .19)], .008)


def cup(x, y, liquid):
    lathe("oak", [(0, 0), (.055, 0), (.07, .12), (.058, .12), (.048, .02), (0, .02)], (x, y, 0), sides=24)
    lathe(tint(liquid), [(0, .10), (.060, .10), (0, .104)], (x, y, 0), sides=24)


def whey_cup():
    cup(-.07, .03, "ecd874")
    cup(.08, -.05, "ecd874")
    lathe(tint("d8900c"), [(0, -.012), (.02, 0), (0, .014)], (.08, -.05, .115), sides=10)


def trail_tea():
    lathe("copper", [(0, 0), (.10, 0), (.14, .05), (.13, .13), (.07, .17), (.05, .175), (0, .18)], sides=36)
    sweep("copper", [(.12, 0, .07), (.20, 0, .12), (.23, 0, .19)], .018)
    sweep("oak_dark", [(-.09, 0, .15), (-.10, 0, .24), (0, 0, .28), (.08, 0, .23), (.07, 0, .16)], .016)
    for k in range(3):
        leaf((-.17, -.10, .01), k * 1.3 - 1, .12, .06, .03)


def pie(at, size, fish=False):
    with placed(at):
        lathe(tint("a4642a"), [(0, 0), (size * .8, 0), (size, size * .42), (size * .9, size * .45)], sides=36)
        lathe(tint("d99a48"), [(size * .9, size * .42), (size * .55, size * .66), (0, size * .72)], sides=36)
        for i in range(18):
            a = 2 * pi * i / 18
            lathe(tint("c08034"), [(0, -size * .09), (size * .10, 0), (0, size * .09)], (size * .94 * math.cos(a), size * .94 * math.sin(a), size * .45), sides=8)
        if fish:
            plate(tint("7a3e14"), [(-size * .45, 0), (-size * .1, size * .2), (size * .25, 0), (size * .45, size * .18), (size * .45, -size * .18), (size * .25, 0), (-size * .1, -size * .2)],
                  size * .08, (0, 0, size * .72), edge=.002)
        else:
            for t in (-.3, 0, .3):
                box(tint("7a3e14"), (size * .09, size * .5, size * .05), (size * t, 0, size * .7), turned(0, 0, -.4), edge=.003)


def marsh_pie():
    pie((0, 0, 0), .20, fish=True)


def game_pasties():
    for x, y, turn in ((-.08, .06, .4), (.09, -.04, -.5), (-.03, -.12, 2.8)):
        with placed((x, y, 0), turned(0, 0, turn)):
            half = [(math.cos(a) * .12, math.sin(a) * .095) for a in (pi * i / 14 for i in range(15))]
            plate(tint("c4802e"), half, .06, (0, 0, .032), edge=.026)
            for i in range(11):
                lathe(tint("8a4e1c"), [(0, -.012), (.016, 0), (0, .012)], (-.10 + .02 * i, .004, .035), sides=8)


def field_bowl():
    lathe("oak_dark", [(0, 0), (.08, 0), (.085, .015), (.18, .10), (.19, .13), (.175, .13), (.16, .10), (0, .09)], sides=44)
    lathe(tint("9a7a2c"), [(0, .108), (.166, .106), (.160, .098)], sides=40)
    for i in range(34):
        a, r = i * 2.4, .14 * math.sqrt(i / 34)
        at = (r * math.cos(a), r * math.sin(a), .118)
        if i % 3 == 0:
            box(tint("e8901c"), (.045, .04, .035), at, turned(.3, .2, a), edge=.008)
        elif i % 3 == 1:
            lathe(tint("7cb834"), [(0, -.018), (.018, 0), (0, .018)], at, sides=12)
        else:
            box(tint("f4ecd0"), (.035, .035, .03), at, turned(.2, .3, a), edge=.01)


def hamper(cloth, lid):
    for i in range(7):
        k = 1 + .025 * i
        tube("straw", (0, 0, .03 * i), (0, 0, .03 * i + .027), .16 * k, .14 * k, 32, .008)
    lathe("oak", [(0, 0), (.15, 0), (0, .02)], sides=32)
    lathe(tint(cloth), [(0, .24), (.10, .23), (.17, .20), (.20, .14), (.185, .14), (.16, .19), (0, .22)], sides=20)
    sweep("oak_dark", [(-.18, 0, .19), (-.13, 0, .34), (0, 0, .39), (.13, 0, .34), (.18, 0, .19)], .016)
    if lid == "herbs":
        for k in range(6):
            leaf((-.02, -.06, .235), k * 1.05, .10, .05, .035)
        lathe(tint("e09a14"), [(0, 0), (.035, .004), (.025, .06), (.014, .07), (0, .072)], (.09, -.02, .215), sides=14)
    else:
        lathe(tint("d99a48"), [(0, 0), (.07, .005), (.05, .05), (0, .06)], (-.06, -.04, .23), sides=20)
        rod("oak", (.06, -.02, .2), (.12, -.07, .32), .012, 10)


def snare_lure():
    for x, y, turn in ((-.07, .03, .3), (.05, -.04, -.5), (.02, .07, 1.4)):
        with placed((x, y, .045), turned(0, 0, turn)):
            lathe(tint("c4702c"), [(0, -.13), (.018, -.09), (.045, .02), (.038, .09), (0, .11)], turn=Y90, sides=20)
            leaf((.10, 0, 0), 0, .09, .05, .05)
    sweep("rope", [(.02 + .10 * math.cos(a), .10 * math.sin(a) * .9, .05 + .03 * math.cos(a * 2)) for a in (i * pi / 16 for i in range(32))], .008, closed=True)
    lathe(tint("e09a14"), [(0, 0), (.05, .004), (.03, .02), (0, .024)], (.13, -.10, 0), sides=16)


def folded_cloth(colour):
    """A length of cloth laid in folds and tied with a cord."""
    path, thick = [], .034
    for k in range(6):
        ends = (-.15, .15) if k % 2 == 0 else (.15, -.15)
        z = .02 + thick * k
        path += [(ends[0] + (ends[1] - ends[0]) * i / 8, 0, z + .004 * math.sin(i * 1.3 + k)) for i in range(9)]
        if k < 5:
            path += [(ends[1] + math.copysign(.017 * math.sin(a), ends[1]), 0, z + thick / 2 - thick / 2 * math.cos(a)) for a in (pi / 4, pi / 2, 3 * pi / 4)]
    sweep(colour, path, rect(.30, .024), edge=.006)
    top = path[-1][2] + .016
    for x in (-.07, .07):
        sweep("rope", [(x, -.157, .012), (x, -.160, top - .02), (x, -.14, top), (x, .14, top), (x, .160, top - .02), (x, .157, .012)], .006)
    lathe("rope", [(0, -.014), (.014, 0), (0, .014)], (.07, 0, top + .008), sides=12)


def grappling_hook():
    """Three forged claws on a ring, on the coil of its rope."""
    for k in range(5):
        r = .165 - .004 * (k % 2)
        sweep("rope", [(r * math.cos(a), r * math.sin(a), .016 + .024 * k + .012 * a / pi) for a in (i * pi / 20 for i in range(41))], .013)
    with placed((0, 0, .16), turned(1.25, 0, .5)):
        rod("iron_forged", (0, 0, -.13), (0, 0, .13), .014, 20)
        lathe("bronze", [(0, -.03), (.024, -.02), (.028, 0), (.024, .02), (0, .03)], (0, 0, -.10), sides=20)
        sweep("iron_forged", [(.028 * math.cos(a), 0, .155 + .028 * math.sin(a)) for a in (i * pi / 12 for i in range(24))], .007, closed=True)
        for k in range(3):
            c, d = math.cos(k * 2 * pi / 3), math.sin(k * 2 * pi / 3)
            sweep("iron_forged", [(c * u, d * u, z) for u, z in ((.008, -.09), (.045, -.135), (.095, -.13), (.125, -.085), (.130, -.03))], .010)
            lathe("steel", [(0, 0), (.0125, 0), (0, .04)], (c * .130, d * .130, -.032), sides=12)


def broad(at, turn, long, wide, colour):
    """A broad leaf with a toothed edge, folded along its rib and curling up at the edge."""
    out, side, up = V((math.cos(turn), math.sin(turn), 0)), V((-math.sin(turn), math.cos(turn), 0)), V((0, 0, 1))
    at, rib, edges = V(at), [], ([], [])
    for i in range(7):
        t = i / 6
        half = wide * .5 * math.sin(pi * min(1, t * .92 + .06) ** .8) * (1.12 if i % 2 else .92)
        rib.append(at + out * long * t + up * (.03 * math.sin(pi * t)))
        for k, s in enumerate((1, -1)):
            edges[k].append(rib[-1] + side * s * half + up * (.35 * half * (1 + .4 * math.sin(3 * t + k))))
    points, faces = rib + edges[0] + edges[1], []
    for i in range(6):
        faces += [(i, i + 1, 8 + i, 7 + i), (i + 1, i, 14 + i, 15 + i)]
    finish(raw(points, faces + [f[::-1] for f in faces]), tint(colour), edge=0)


def cap(at, r, lean, colour, under="e2d2b2"):
    """A mushroom: a stout stem, a domed cap that hangs over it, and pale gills below."""
    with placed(at, turned(lean, lean * .6, 0)):
        lathe(tint("e6dcc4"), [(0, 0), (r * .42, 0), (r * .46, r * .25), (r * .30, r * .8), (r * .28, r * 1.35), (0, r * 1.4)], sides=20)
        lathe(tint(under), [(0, r * 1.30), (r * .9, r * 1.22), (r * .93, r * 1.27), (0, r * 1.45)], sides=28)
        lathe(tint(colour), [(r * .90, r * 1.20), (r * 1.0, r * 1.25), (r * .96, r * 1.55), (r * .72, r * 1.88), (r * .36, r * 2.05), (0, r * 2.1)], sides=28)


def mushrooms():
    for x, y, r, lean, colour in ((-.06, .03, .085, -.10, "4e2c14"), (.09, .05, .066, .16, "5e3618"), (.02, -.10, .058, .10, "42230f"), (-.13, -.08, .040, -.22, "6a4220")):
        cap((x, y, 0), r, lean, colour)
    for k in range(3):
        broad((.12 - .1 * k, -.13 + .02 * k, .004), 2.2 * k + .4, .12, .07, "5a3612")


def speckled(at, r, lean, turn):
    """A pale cap with dark specks and two fine rings, on a stem that widens below."""
    with placed(at, turned(lean, lean * .5, turn)):
        lathe(tint("b9a67c"), [(0, 0), (r * .36, 0), (r * .38, r * .18), (r * .22, r * .6), (r * .20, r * 1.15), (0, r * 1.2)], sides=22)
        lathe(tint("a98f6a"), [(0, r * 1.10), (r * .9, r * 1.02), (r * .95, r * 1.08), (0, r * 1.3)], sides=36)
        dome = [(r * .92, r * 1.02), (r * 1.02, r * 1.08), (r * .97, r * 1.34), (r * .74, r * 1.62), (r * .40, r * 1.78), (0, r * 1.84)]
        lathe(tint("cdbd94"), dome, sides=40)
        for out, high in ((.985, 1.27), (.80, 1.56)):
            sweep(tint("8f6f3c"), [(r * out * math.cos(a), r * out * math.sin(a), r * high) for a in (i * pi / 20 for i in range(40))], r * .014, closed=True)
        for i in range(34):
            far = .16 + .78 * math.sqrt((i + .5) / 34)
            a = i * 2.4 + turn
            # On the dome: between the two corners of its line that lie about it.
            up = next(p[1] + (q[1] - p[1]) * (p[0] - far * r) / (p[0] - q[0]) for p, q in zip(dome[1:], dome[2:]) if q[0] <= far * r <= p[0] + 1e-9)
            size = r * (.030 + .022 * ((i * 7) % 5) / 4)
            lathe(tint("4a3526"), [(0, -size * .5), (size, 0), (0, size * .55)], (far * r * math.cos(a), far * r * math.sin(a), up), sides=9)


def millcaps():
    """Three speckled caps beside a piece of the fallen branch they grew under."""
    rod("bark", (-.24, .13, .035), (.22, .17, .045), .036, 14)
    rod("bark", (.05, .155, .05), (.13, .25, .12), .014, 9)
    for i in range(9):
        broad((-.2 + .05 * i, .15, .062), i * 2.4, .05, .034, ("5f7a2c", "76903a")[i % 2])
    for x, y, r, lean, turn in ((-.07, .01, .098, -.12, .4), (.105, .005, .074, .18, 1.9), (.01, -.125, .056, -.16, 3.1)):
        speckled((x, y, 0), r, lean, turn)


def millcap_bite():
    """A cap folded over a dark berry and pressed flat, held by a blade of grass: made by hand, no meal."""
    sides = 40
    for low, high, out, colour in ((0, .040, .150, "b9a67c"), (.052, .100, .146, "cdbd94")):
        mid = (low + high) / 2
        lathe(tint(colour), [(0, low), (out * .86, low), (out, mid), (out * .88, high), (out * .5, high + .012), (0, high + .016)], sides=sides)
    lathe(tint("2f1238"), [(0, .034), (.128, .034), (.142, .046), (.128, .060), (0, .060)], sides=sides)
    for i in range(20):
        a = i * 2 * pi / 20
        bead = .017 + .003 * (i % 3)
        lathe(tint(("3a1644", "1f0c28")[i % 2]), [(0, -bead), (bead * .87, -bead * .5), (bead * .87, bead * .5), (0, bead)], (.138 * math.cos(a), .138 * math.sin(a), .046), sides=9)
    for i in range(22):
        a, far = i * 2.4, .03 + .092 * math.sqrt((i + .5) / 22)
        size = .0045 + .003 * ((i * 7) % 5) / 4
        up = .117 - far * .055 if far < .073 else .113 - (far - .073) * .216
        lathe(tint("4a3526"), [(0, -size * .5), (size, 0), (0, size * .5)], (far * math.cos(a), far * math.sin(a), up), sides=9)
    for way in (0, pi / 2):
        c, s = math.cos(way + .5), math.sin(way + .5)
        sweep(tint("7f9a3a"), [(c * u, s * u, z) for u, z in ((-.10, .004), (-.155, .03), (-.155, .075), (-.125, .106), (-.06, .119), (0, .124), (.06, .119), (.125, .106), (.155, .075), (.155, .03), (.10, .004))], .0055)
    for turn in (.9, 2.6):
        broad((0, 0, .124), turn, .075, .030, "7f9a3a")


def berry(at, r, colour, seed):
    """Many small beads around a core."""
    x, y, z = at
    lathe(tint(colour), [(0, -r * .95), (r * .75, -r * .5), (r * .8, r * .3), (0, r)], at, sides=10)
    for i in range(18):
        up = 1 - 2 * (i + .5) / 18
        a, out = i * 2.4 + seed, math.sqrt(1 - up * up)
        bead = r * .40
        lathe(tint(colour), [(0, -bead), (bead * .87, -bead * .5), (bead * .87, bead * .5), (0, bead)],
              (x + math.cos(a) * out * r * .82, y + math.sin(a) * out * r * .82, z + up * r), sides=7)


def blackberries():
    for i, (x, y, z, ripe) in enumerate(((-.10, .03, .06, 1), (.02, .09, .06, 1), (.10, -.01, .06, 1), (-.02, -.08, .06, 1), (.0, .01, .145, 1), (-.13, -.09, .052, 0))):
        berry((x, y, z), .055 if ripe else .045, "2a1230" if i % 2 else "1c0f26" if ripe else "8a1c2c", i)
        if ripe:
            for k in range(4):
                leaf((x, y, z + .052), k * pi / 2 + i, .035, .016, .012, "6c8a34")
    for turn in (.6, 2.7, 4.6):
        broad((.06 * math.cos(turn), .06 * math.sin(turn), .02), turn, .18, .12, "3f6a22")


def nut(at, lean, turn, husk):
    with placed(at, turned(lean, 0, turn)):
        lathe(tint("6e3c16"), [(0, -.042), (.030, -.036), (.047, -.008), (.043, .018), (.022, .040), (.006, .052), (0, .054)], sides=22)
        lathe(tint("d2b48a"), [(0, -.046), (.024, -.042), (.031, -.034)], sides=18)
        if husk:
            for k in range(7):
                leaf((.020 * math.cos(k * .9), .020 * math.sin(k * .9), -.044), k * .9, .068, .036, .050, "7f9a3a")


def hazelnuts():
    for i, (x, y, z, lean, husk) in enumerate(((-.09, .03, .045, 1.2, False), (.03, .08, .050, .4, True), (.10, -.02, .045, 1.4, False), (.0, -.07, .050, -.5, True), (-.11, -.09, .045, 1.3, False), (.02, .01, .118, 1.0, False), (.13, .10, .045, -1.2, False))):
        nut((x, y, z), lean, i * 1.7, husk)
    broad((-.03, .09, .015), 2.0, .18, .14, "6f8a2c")
    broad((.05, -.09, .015), 5.2, .16, .12, "6a5a1c")


def bird_eggs():
    """A small nest of twigs and moss with four speckled eggs."""
    lathe("straw", [(0, 0), (.13, 0), (.19, .05), (.20, .10), (.165, .105), (.13, .06), (.06, .035), (0, .03)], sides=28)
    for i in range(54):
        a, r, z = i * 2.4, .165 + .028 * math.sin(i * 1.7), .035 + .075 * ((i * 7) % 11) / 10
        b = a + .75 + .2 * math.sin(i)
        rod(("oak_dark", "straw", "oak")[i % 3], (r * math.cos(a), r * math.sin(a), z), (r * math.cos(b), r * math.sin(b), z + .012 * math.cos(i * 3)), .0045, 5)
    for i in range(6):
        leaf((.15 * math.cos(i * 1.1), .15 * math.sin(i * 1.1), .09), i * 1.1 + 1.2, .06, .03, .015, "66802e")
    for i, (x, y, lean) in enumerate(((-.05, .035, 1.1), (.05, .04, -1.0), (.045, -.05, 1.3), (-.045, -.045, -1.2))):
        with placed((x, y, .078), turned(lean, 0, i * 1.4)):
            shape = [(0, -.048), (.022, -.042), (.036, -.016), (.035, .012), (.023, .037), (0, .050)]
            lathe(tint("a9c4bc" if i % 2 else "b8ccc0"), shape, sides=22)
            for k in range(9):
                up = -.03 + .0075 * k
                wide = .036 * math.sqrt(max(0, 1 - (up / .049) ** 2))
                a = k * 2.4 + i
                lathe(tint("4c3a2a"), [(0, -.0035), (.0035, 0), (0, .0035)], (wide * math.cos(a), wide * math.sin(a), up), sides=5)


def plain(build, *more):
    return partial(build, *more), 0, False


def keepsake():
    """A small brass wheel on a ribbon, with the maker's mark."""
    from kit import X90, gear, lathe, plate, rect, sweep, circle
    gear("brass", 18, .0060, .010, (0, 0, .070), X90, spokes=6, bore=.010)
    lathe("bronze", [(0, 0), (.020, 0), (.020, .008), (.012, .012), (0, .012)], (0, -.004, .070), X90, sides=32)
    plate("brass", [(-.008, -.006), (.008, -.006), (.011, .008), (.004, .003), (0, .011), (-.004, .003), (-.011, .008)], .004, (0, -.018, .069), X90, edge=.0008)
    sweep("iron_forged", [(.011 * math.cos(a), 0, .137 + .011 * math.sin(a)) for a in (2 * math.pi * i / 16 for i in range(16))], .0022, closed=True)
    for s in (-1, 1):
        sweep("linen", [(0, .001 * s, .146), (s * .012, .002 * s, .172), (s * .032, .002 * s, .190), (s * .036, .001, .214)], rect(.013, .002), edge=0)


def folded_hound():
    """The clockwork hound as it is carried: legs drawn in, head laid along the side, the key on top."""
    ribs = [(0, -.17), (.05, -.165), (.082, -.13), (.095, -.05), (.10, .03), (.090, .11), (.055, .155), (0, .165)]
    with placed((0, 0, .118), turned(0, pi / 2, 0)):
        lathe("brass", ribs, sides=36)
        for z, r in ((-.09, .094), (-.01, .104), (.07, .102)):
            tube("steel", (0, 0, z - .008), (0, 0, z + .008), r, r - .012, 36)
    for s in (-1, 1):
        for x in (-.115, .105):
            gear("brass", 18, .0052, .010, (x, s * .104, .125), turned(pi / 2, 0, 0), spokes=6, bore=.010)
            rod("steel", (x, s * .104, .125), (x + .075, s * .112, .055), .013, 12)
            rod("iron_forged", (x + .075, s * .112, .055), (x - .055, s * .116, .030), .009, 10)
            lathe("brass", [(0, 0), (.022, 0), (.024, .010), (.014, .022), (0, .024)], (x - .06, s * .116, .008), sides=16)
        box("leather", (.105, .036, .085), (-.005, s * .118, .125), edge=.010)
        box("oak_dark", (.110, .012, .040), (-.005, s * .136, .152), edge=.004)
    for i in range(5):
        lathe("steel", [(0, -.016), (.040 - .002 * i, -.012), (.042 - .002 * i, .010), (0, .016)], (.165 + .016 * math.sin(i * .6), -.02 * i, .150 + .018 * i), turned(.5 + .35 * i, .5, 0), sides=22)
    with placed((.150, -.135, .215), turned(0, .25, 2.75)):
        sweep("brass", [(0, 0, .010), (.045, 0, .012), (.100, 0, .002), (.150, 0, -.006)], .030, edge=0)
        box("iron_forged", (.120, .030, .012), (.085, 0, -.026), edge=.004)
        for s in (-1, 1):
            lathe("bronze", [(0, 0), (.011, 0), (.007, .006), (0, .008)], (.040, s * .027, .020), turned(-s * pi / 2, 0, 0), sides=14)
            box("brass", (.050, .004, .024), (-.030, s * .024, .034), turned(0, .5, 0), edge=.001)
    rod("steel", (-.02, 0, .21), (-.02, 0, .262), .007, 12)
    for s in (-1, 1):
        sweep("brass", [(-.02 + s * (.022 - .020 * math.cos(a)), 0, .272 + .017 * math.sin(a)) for a in (2 * pi * i / 18 for i in range(18))], .0052, closed=True)
    for x in (-.060, .052):
        sweep("leather", [(x, .108 * math.cos(a), .118 + .108 * math.sin(a)) for a in (2 * pi * i / 24 for i in range(24))], rect(.018, .005), closed=True, edge=0)


def sticks():
    """A handful of broken sticks, one with a twig left on it."""
    for i, (y, z, lean, long, thick) in enumerate(((-.075, .018, .10, .40, .014), (-.02, .016, -.06, .43, .013), (.035, .019, .04, .38, .015), (.085, .015, -.14, .36, .012), (-.045, .046, -.05, .39, .013), (.012, .045, .12, .41, .012), (.055, .047, -.02, .35, .012))):
        bends = [(-long / 2 + long * k / 6, y + lean * (k / 6 - .5) * long + .006 * math.sin(i * 2 + k * 1.7), z + .004 * math.sin(i + k * 2.1)) for k in range(7)]
        sweep("oak_dark" if i % 3 else "oak", bends, circle(thick, 9), edge=0)
        for end in (bends[0], bends[-1]):
            lathe(tint("d8b98a"), [(0, -.002), (thick * .82, -.002), (thick * .70, .002), (0, .003)], end, turned(0, pi / 2, 0), sides=9)
    rod("oak_dark", (.06, .055, .054), (.135, .118, .075), .0065, 7)
    leaf((.135, .118, .075), .7, .060, .030, .020, "6d8a30")


def stone(at, wide, seed, colour, flat_=.72, stretch=(1, 1, 1)):
    """A broken stone: a ball of 20 faces, its corners pushed in and out, every face flat."""
    g = (1 + math.sqrt(5)) / 2
    corners = [p for a in (-1, 1) for b in (-g, g) for p in ((0, a, b), (a, b, 0), (b, 0, a))]
    size = math.sqrt(1 + g * g)
    faces = []
    for a in range(12):
        for b in range(a + 1, 12):
            for c in range(b + 1, 12):
                p, q, r = corners[a], corners[b], corners[c]
                if max(math.dist(p, q), math.dist(q, r), math.dist(p, r)) < 2.01:
                    n = Vector(q) - Vector(p)
                    faces.append((a, b, c) if n.cross(Vector(r) - Vector(p)).dot(Vector(p)) > 0 else (a, c, b))
    points = []
    for k, p in enumerate(corners):
        far = wide / 2 * (.86 + .22 * math.sin(seed * 2.7 + k * 4.1)) / size
        points.append((p[0] * far * stretch[0], p[1] * far * stretch[1], p[2] * far * flat_ * stretch[2]))
    finish(raw(points, faces), tint(colour), Matrix.Translation(at) @ turned(0, 0, seed).to_4x4(), edge=.004, rounds=1, sharp=5)


def loose_stones():
    for i, (x, y, z, wide, colour) in enumerate(((-.10, -.05, .045, .135, "5a564d"), (.05, -.08, .043, .125, "4c483f"), (.12, .05, .040, .115, "625c50"), (-.03, .07, .046, .140, "544c41"), (-.14, .08, .032, .090, "6a6458"), (.01, -.005, .112, .115, "5d574c"))):
        stone((x, y, z), wide, i * 1.9 + 1, colour)


def lying(head, long=.46, haft="oak", binding=None):
    """A tool on its side, its handle along x, the head at the far end."""
    line = [(-long / 2 + long * k / 8, .010 * math.sin(k / 8 * pi), .030) for k in range(9)]
    sweep(haft, line, [(.0135 * math.cos(a), .0175 * math.sin(a)) for a in (2 * pi * i / 14 for i in range(14))], edge=0)
    lathe(haft, [(0, -.010), (.015, -.010), (.021, -.004), (.021, .006), (.015, .012), (0, .012)], (-long / 2, 0, .030), turned(0, pi / 2, 0), sides=14)
    if binding:
        for k in range(7):
            sweep(binding, [(-.115 + .012 * k + .003 * math.sin(a), .020 * math.cos(a), .030 + .0165 * math.sin(a)) for a in (2 * pi * i / 14 for i in range(14))], .0052, closed=True)
    head(long / 2 - .055)


def of_parts(tool, head):
    """A tool with the first of all parts, from tool_parts.py, on its side: the haft along x, the head at the far end."""
    import bpy
    import tool_parts
    shape = tool_parts.shape_of(tool, head)
    there = set(bpy.data.objects)
    tool_parts.HEADS[tool][head]()
    tool_parts.haft(shape, "oak")
    called = {"metal": "iron_forged", "edge": "steel", "wood": "oak", "fitting": "iron_forged"}
    made = [thing for thing in bpy.data.objects if thing not in there]
    bpy.context.view_layer.update()
    ends = [thing.matrix_world @ Vector(corner) for thing in made for corner in thing.bound_box]
    middle = (min(p.y for p in ends) + max(p.y for p in ends)) / 2
    low = min(p.z for p in ends)
    for thing in made:
        for slot in thing.material_slots:
            name = called[slot.material.name.split(".")[0]]
            slot.material = bpy.data.materials.get(name) or bpy.data.materials.new(name)
        thing.matrix_world = Matrix.Rotation(-pi / 2, 4, "Z") @ Matrix.Translation((0, -middle, .002 - low)) @ thing.matrix_world


def lashing(x):
    """Crossed cord that holds a stone in a split stick."""
    for s in (-1, 1):
        for k in range(3):
            sweep("rope", [(x + s * .030 * math.sin(a / 2) + .010 * (k - 1), .030 * math.cos(a), .030 + .030 * math.sin(a)) for a in (2 * pi * i / 16 for i in range(17))], .0045)


def stone_blade(x):
    edge = [(-.034, -.030), (.030, -.026), (.046, .020), (.058, .092), (.030, .128), (-.010, .134), (-.046, .104), (-.044, .030)]
    plate(tint("4e4a42"), edge, .030, (x, 0, .030), edge=.011, rounds=1)
    plate(tint("7a7468"), [(.050, .085), (.029, .121), (-.010, .127), (-.040, .100), (-.012, .104), (.026, .098)], .031, (x, 0, .030), edge=.006, rounds=1)
    lashing(x)


def stone_points(x):
    stone((x, .0, .034), .12, 2.2, "4e4a42", .70, (.62, 1.55, 1))
    for way in (-1, 1):
        lathe(tint("4e4a42"), [(0, 0), (.026, 0), (.019, .055), (.009, .098), (0, .108)], (x, way * .036, .034), turned(-way * pi / 2, 0, 0), sides=6, edge=.002)
        lathe(tint("7a7468"), [(0, 0), (.0125, 0), (.006, .024), (0, .028)], (x, way * .116, .034), turned(-way * pi / 2, 0, 0), sides=6)
    lashing(x)


def axe_head(body, bright, wide=1.0, ring="iron_forged"):
    def head(x):
        half = [(-.030, -.044), (.030, -.044), (.026, .018), (.034 * wide, .064), (.066 * wide, .118), (-.060 * wide, .118), (-.034 * wide, .064), (-.026, .018)]
        plate(body, half, .030, (x, 0, .030), edge=.008)
        plate(bright, [(.066 * wide, .114), (.074 * wide, .128), (.040 * wide, .142), (0, .147), (-.040 * wide, .142), (-.068 * wide, .128), (-.060 * wide, .114)], .009, (x, 0, .030), edge=.003)
        tube(ring, (x - .050, 0, .030), (x - .032, 0, .030), .024, .012, 18, .002)
        box("oak_dark", (.010, .024, .006), (x + .034, 0, .030), edge=.001)
    return head


def pick_head(body, bright, ring="iron_forged"):
    def head(x):
        def arm(s0, s1, surface):
            steps = [s0 + (s1 - s0) * k / 14 for k in range(15)]
            middle = [(x + .030 - .060 * s * s, .175 * s, .019 - .014 * abs(s) ** 1.4) for s in steps]
            plate(surface, [(u + w, v) for u, v, w in middle] + [(u - w, v) for u, v, w in reversed(middle)], .026, (0, 0, .032), edge=.006)
        arm(-.70, .70, body)
        arm(.70, 1, bright)
        arm(-1, -.70, bright)
        box(body, (.054, .056, .044), (x + .026, 0, .032), edge=.006)
        tube(ring, (x - .024, 0, .030), (x - .006, 0, .030), .024, .012, 18, .002)
    return head


def bog_oak():
    """Three black beams, split at the ends, on a crust of peat."""
    lathe(tint("3f3029"), [(0, 0), (.24, 0), (.22, .02), (.12, .035), (0, .04)], sides=16)
    for x, y, z, a in ((0, -.075, .085, .04), (.01, .075, .08, -.05), (-.01, .005, .185, .10)):
        with placed((x, y, z), turned(.12, 0, a)):
            box(tint("1f1b1c"), (.46, .115, .10), edge=.012)
            for s in (-1, 1):       # rings and a crack on the sawn ends
                for r in (.04, .024):
                    tube(tint("3f3029"), (s * .230, .005, 0), (s * .2325, .005, 0), r, r - .007, 14, 0)
                box(tint("1f1b1c"), (.012, .006, .07), (s * .229, .02, .01), turned(.5, 0, 0), edge=0)


def hone_stone():
    """Fine-grained slabs in two greys, and a small stone cut from them."""
    for i, (colour, a, x) in enumerate((("2f3a42", .05, 0), ("4b5852", -.12, .02), ("2f3a42", .16, -.01))):
        box(tint(colour), (.38 - .02 * i, .20, .055), (x, 0, .0285 + .058 * i), turned(0, 0, a), edge=.009)
    with placed((-.02, .01, .225), turned(0, 0, -.35)):          # a small one, ready for the bench
        box(tint("4b5852"), (.22, .055, .045), edge=.007)
    with placed((.02, -.16, .10), turned(1.05, 0, .1)):
        box(tint("4b5852"), (.30, .19, .045), edge=.009)


def fullers_earth():
    """Pale clay in a shallow tub, a crumbled heap with a wooden scoop."""
    lathe("oak", [(0, 0), (.185, 0), (.225, .13), (.205, .13), (.17, .03), (0, .03)], sides=22)
    for z, r in ((.035, .200), (.095, .219)):
        tube("iron_forged", (0, 0, z - .009), (0, 0, z + .009), r, r - .012, 22, 0)
    lathe(tint("9c9272"), [(.20, .10), (.15, .15), (.08, .205), (0, .23)], sides=18)
    for i in range(12):
        a, r = i * 2.4, .05 + .010 * i
        box(tint("9c9272"), (.045, .038, .034), (r * math.cos(a), r * math.sin(a), .225 - .55 * r), turned(i, i * .6, i * .8), edge=.008)
    rod("oak", (.04, -.05, .19), (.20, -.17, .27), .011, 8)


def sun_linen():
    """A white bolt with its loose end, tied with straw."""
    cloth = tint("f4f1e6")
    rod(cloth, (-.20, .03, .10), (.20, .03, .10), .098, 28)
    for s in (-1, 1):
        for r in (.075, .05, .025):
            tube(tint("9c9272"), (s * .199, .03, .10), (s * .203, .03, .10), r, r - .006, 20, 0)
    sweep(cloth, [(0, .03, .198), (0, -.05, .165), (0, -.085, .09), (0, -.12, .025), (0, -.17, .012), (0, -.215, .016)], [(-.195, -.005), (.195, -.005), (.195, .005), (-.195, .005)])
    for x in (-.10, .10):
        tube("straw", (x - .012, .03, .10), (x + .012, .03, .10), .104, .094, 28, .002)


def knee_timber():
    """Two trunks grown in a bend, one leaning in the other, the ends sawn."""
    for k, (y, r, turn_) in enumerate(((-.05, .052, 0), (.075, .046, .10))):
        with placed((-.02 + .03 * k, y, 0), turned(0, 0, turn_)):
            line = [(.21, 0, r), (.08, 0, r + .002), (-.05, 0, r + .018), (-.125, 0, r + .075), (-.155, 0, .24), (-.165, 0, .37)]
            sweep("bark", line, r, round_=3)
            rod("oak", (.209, 0, r), (.217, 0, r), r * .90, 14)
            rod("oak", (-.1645, 0, .368), (-.1655, 0, .378), r * .90, 14)
            rod("bark", (.05, 0, r), (.075, -.015, r * 2.1), r * .36, 8)
    for x in (.0, .035):
        sweep("rope", [(x, .012 + .122 * math.cos(a), .055 + .066 * math.sin(a)) for a in (2 * pi * i / 20 for i in range(20))], .010, closed=True)


def cold_set_steel():
    """Blue-white bars with rime on them and icicles at their ends."""
    for i in range(5):
        row, k = (0, i - 1) if i < 3 else (1, i - 3.5)
        box(tint("4a5862"), (.44, .070, .055), (.008 * (i % 2), k * .085, .03 + .06 * row), turned(0, 0, .015 * (i % 3 - 1)), edge=.008)
    for y, x, long in ((-.043, -.13, .15), (-.05, .06, .10), (.043, .09, .20), (.05, -.12, .09), (-.09, .13, .12)):
        box(tint("dfe9ef"), (long, .052, .016), (x, y, .120 if y > -.08 else .060), turned(0, 0, x * .3), edge=.0075, rounds=3)
    for s in (-1, 1):
        for k in range(3):
            lathe(tint("dfe9ef"), [(0, 0), (.012, .055), (0, .06)], (s * .205, -.06 + .055 * k, .035), sides=6)


def sheet_with_ends(wide, deep, open_):
    """A sheet of old paper that has been rolled: both ends still curl."""
    paper = tint("d9c59a")
    half = wide / 2
    line = [(-half + wide * i / 20, 0, .012 + .010 * math.sin(i / 20 * pi) * open_) for i in range(21)]
    for s in (-1, 1):
        curl = [(s * (half + .026 * math.sin(a)), 0, .012 + .026 * (1 - math.cos(a))) for a in (pi * i / 8 for i in range(1, 15))]
        line = line + curl if s > 0 else curl[::-1] + line
    sweep(paper, line, rect(deep, .0035), edge=0)


def ink(points, colour, wide=.004):
    sweep(tint(colour), points, rect(wide, .0016), edge=0)


def survey_map():
    sheet_with_ends(.36, .28, 1)
    up = .0265

    def at(x, y):
        return (x, y, .0142 + .010 * math.sin((x / .36 + .5) * pi))
    ink([at(-.17 + .34 * i / 24, -.03 + .045 * math.sin(i * .42) + .02 * math.sin(i * .9)) for i in range(25)], "3c6a86", .010)
    for r, x, y in ((.052, .085, .075), (.034, .085, .075), (.017, .085, .075), (.045, -.10, -.075), (.024, -.10, -.075)):
        sweep(tint("7a5a34"), [at(x + r * 1.25 * math.cos(a), y + r * math.sin(a)) for a in (2 * pi * i / 24 for i in range(24))], rect(.0032, .0016), closed=True, edge=0)
    for i in range(6):
        x, y = -.13 + .032 * i, .085 - .022 * i
        ink([at(x, y), at(x + .017, y - .011)], "a03020", .006)
    for s in (-1, 1):
        ink([at(.062 - .016, -.062 - .016 * s), at(.062 + .016, -.062 + .016 * s)], "a03020", .008)
    lathe("bronze", [(0, 0), (.040, 0), (.042, .012), (.036, .016), (.034, .012), (0, .012)], (.135, -.115, up), sides=36)
    lathe(tint("efe6cc"), [(0, .0125), (.033, .0125), (0, .0135)], (.135, -.115, up), sides=30)
    plate("iron_forged", [(-.004, -.026), (.004, -.026), (.007, 0), (0, .028), (-.007, 0)], .002, (.135, -.115, up + .016), turned(0, 0, .5), edge=.0005)


def old_drawing():
    sheet_with_ends(.32, .26, 1)

    def at(x, y):
        return (x, y, .0142 + .010 * math.sin((x / .32 + .5) * pi))

    def ring(x, y, r, wide=.0034, teeth=0):
        n = teeth * 4 if teeth else 30
        far = [r * (1 + (.09 if teeth and i % 4 in (1, 2) else 0)) for i in range(n)]
        sweep(tint("5a3a22"), [at(x + q * math.cos(2 * pi * i / n), y + q * math.sin(2 * pi * i / n)) for i, q in enumerate(far)], rect(wide, .0016), closed=True, edge=0)
    ring(-.045, .012, .066, teeth=16)
    ring(-.045, .012, .018)
    for i in range(6):
        a = i * pi / 3
        ink([at(-.045 + r * math.cos(a), .012 + r * math.sin(a)) for r in (.019, .058)], "5a3a22", .003)
    ring(.063, -.030, .040, teeth=10)
    ring(.063, -.030, .011)
    for i, long in enumerate((.075, .055, .065)):
        ink([at(.045, .085 - .015 * i), at(.045 + long, .085 - .015 * i)], "8a6a44", .003)
    ink([at(-.12, -.095), at(.05, -.095)], "a03020", .003)
    for x in (-.12, .05):
        ink([at(x, -.103), at(x, -.087)], "a03020", .003)


def flask():
    """A round bottle in a leather sling, corked."""
    lathe("glass_green", [(0, 0), (.075, .004), (.105, .045), (.110, .085), (.092, .130), (.045, .165), (.030, .185), (.028, .225), (.037, .230), (.037, .242), (0, .242)], sides=48)
    lathe("oak", [(0, 0), (.022, 0), (.026, .038), (0, .042)], (0, 0, .234), sides=20)
    lathe("leather", [(0, -.004), (.080, -.002), (.111, .044), (.113, .058), (.106, .058), (.10, .044), (0, .006)], sides=40)
    for k in range(4):
        a = k * pi / 2 + .5
        sweep("leather", [(r * math.cos(a), r * math.sin(a), z) for r, z in ((.112, .055), (.115, .085), (.097, .131), (.050, .168), (.034, .186))], rect(.016, .005), edge=0)
    tube("leather", (0, 0, .180), (0, 0, .194), .036, .028, 28, .002)
    sweep("leather", [(-.03, 0, .19), (-.10, .02, .25), (-.06, .03, .33), (.05, .03, .33), (.10, .02, .25), (.03, 0, .19)], rect(.014, .004), edge=0)
    lathe("brass", [(0, 0), (.014, 0), (.010, .008), (0, .009)], (.112 * math.cos(-1.6), .112 * math.sin(-1.6), .05), turned(pi / 2, 0, 0), sides=16)


def repeating_crossbow():
    """A crossbow with a box of bolts on top, a lever that draws it, and the drum of its spring at the side."""
    beam("oak_dark", (-.27, 0, .10), (.22, 0, .10), .050, .055, edge=.008)
    plate("oak_dark", [(-.40, -.075), (-.36, -.085), (-.25, -.030), (-.25, .030), (-.39, .022)], .042, (0, 0, .10), turned(pi / 2, 0, 0), edge=.008)
    bow = [(.205 - .55 * y * y, y, .115) for y in (-.27 + .54 * i / 18 for i in range(19))]
    sweep("steel", bow, rect(.012, .034), edge=.002)
    box("iron_forged", (.050, .075, .062), (.198, 0, .108), edge=.006)
    for s in (-1, 1):
        sweep("rope", [bow[0 if s < 0 else -1], (.02, s * .012, .138)], .0042)
        lathe("brass", [(0, -.012), (.011, -.008), (.011, .008), (0, .012)], bow[0 if s < 0 else -1], sides=14)
    box("oak", (.215, .058, .100), (.045, 0, .192), edge=.005)
    for x in (-.045, .135):
        box("iron_forged", (.014, .064, .106), (x, 0, .192), edge=.003)
    box("oak_dark", (.225, .064, .010), (.045, 0, .247), edge=.003)
    for i in range(3):
        rod("steel", (.152, -.016 + .016 * i, .165), (.176, -.016 + .016 * i, .165), .005, 8)
    sweep("iron_forged", [(.10, -.040, .215), (.02, -.046, .285), (-.12, -.046, .315), (-.21, -.046, .300)], .010)
    rod("oak", (-.19, -.046, .304), (-.29, -.046, .286), .017, 16)
    tube("brass", (-.09, -.028, .105), (-.09, -.072, .105), .058, .046, 36, .003)
    sweep("steel", [(-.09 + (.010 + .0055 * a / pi) * math.cos(a), -.066, .105 + (.010 + .0055 * a / pi) * math.sin(a)) for a in (i * pi / 10 for i in range(65))], rect(.0022, .010), edge=0)
    gear("bronze", 20, .0052, .010, (-.09, -.080, .105), turned(pi / 2, 0, 0), spokes=5, bore=.010)
    sweep("iron_forged", [(-.13, 0, .075), (-.135, 0, .035), (-.10, 0, .025), (-.075, 0, .072)], .006)


def coil_along(surface, a, b, radius, turns, wire):
    """A wound spring from a to b, both on a line along x."""
    n = turns * 14
    sweep(surface, [(a[0] + (b[0] - a[0]) * i / n, a[1] + (b[1] - a[1]) * i / n + radius * math.cos(2 * pi * turns * i / n), a[2] + (b[2] - a[2]) * i / n + radius * math.sin(2 * pi * turns * i / n)) for i in range(n + 1)], wire)


def cuff(z, long=.24, body="leather"):
    """A sleeve for the forearm along x, bound with straps and buckles."""
    lathe(body, [(.054, -long / 2), (.070, -long / 2 + .02), (.076, 0), (.088, long / 2 - .02), (.090, long / 2), (.080, long / 2), (.066, 0), (.046, -long / 2)], (-.09, 0, z), turned(0, -pi / 2, 0), sides=40)
    for x in (-.165, -.05):
        r = .078 - .10 * (x + .09)
        tube("oak_dark", (x - .012, 0, z), (x + .012, 0, z), r + .006, r - .006, 36, .002)
        box("brass", (.030, .008, .030), (x, -r - .005, z), edge=.003)


def spring_gauntlet():
    z = .11
    cuff(z)
    box("steel", (.150, .118, .030), (.085, 0, z + .022), turned(0, .12, 0), edge=.012)
    for i in range(4):
        y = -.045 + .030 * i
        box("steel", (.052, .026, .030), (.180, y, z + .010), turned(0, .35, 0), edge=.007)
        box("steel", (.046, .025, .030), (.205, y, z - .030), turned(0, 1.35, 0), edge=.007)
        box("leather", (.050, .024, .026), (.180, y, z - .052), turned(0, 2.6, 0), edge=.008)
        lathe("brass", [(0, 0), (.012, 0), (.009, .010), (0, .012)], (.158, y, z + .030), sides=16)
    box("leather", (.120, .105, .055), (.090, 0, z - .020), edge=.020)
    sweep("leather", [(.05, -.050, z - .02), (.10, -.082, z - .03), (.150, -.078, z - .035)], .017)
    for y in (-.030, .030):
        rod("iron_forged", (-.170, y, z + .098), (.075, y, z + .070), .0065, 12)
        coil_along("bronze", (-.150, y, z + .096), (.040, y, z + .074), .017, 9, .0042)
        lathe("brass", [(0, 0), (.022, 0), (.022, .014), (0, .016)], (-.165, y, z + .097), turned(0, pi / 2, 0), sides=20)
        lathe("brass", [(0, 0), (.022, 0), (.022, .014), (0, .016)], (.048, y, z + .073), turned(0, pi / 2, 0), sides=20)


def sprint_greaves():
    """A pair for the shins, each with a wound spring behind it."""
    for x, y, lean in ((-.085, .035, .06), (.085, -.045, -.05)):
        with placed((x, y, 0), turned(0, lean, -.45)):
            lathe("steel", [(.050, .02), (.056, .10), (.066, .20), (.070, .29), (.058, .36), (.052, .36), (.062, .29), (.058, .20), (.048, .10), (.042, .02)], sides=30, start=pi * .92, end=pi * 2.08)
            plate("brass", [(-.022, .315), (0, .400), (.022, .315), (0, .285)], .010, (0, -.066, 0), turned(pi / 2, 0, 0), edge=.003)
            for z in (.075, .185, .290):
                tube("leather", (0, 0, z - .011), (0, 0, z + .011), .050 + .055 * z, .043 + .055 * z, 34, .002)
                box("brass", (.024, .008, .026), (.030 + .02 * z, -.046 - .05 * z, z), turned(0, 0, .5), edge=.002)
            for s in (-1, 1):
                n = 9 * 14
                sweep("bronze", [(s * .072 + .013 * math.cos(2 * pi * 9 * i / n), .010 + .013 * math.sin(2 * pi * 9 * i / n), .10 + .17 * i / n) for i in range(n + 1)], .0036)
                rod("iron_forged", (s * .072, .010, .07), (s * .072, .010, .30), .005, 10)
            box("iron_forged", (.100, .120, .014), (0, -.020, .010), edge=.005)


def clock_arm(tool):
    """A forearm of clockwork along x, with something else than a hand at its end."""
    z = .12
    cuff(z, .16)
    tube("brass", (-.02, 0, z), (.115, 0, z), .066, .054, 40, .003)
    for x in (-.012, .108):
        tube("iron_forged", (x - .010, 0, z), (x + .010, 0, z), .072, .050, 40, .003)
        for k in range(8):
            a = k * pi / 4 + .2
            lathe("steel", [(0, 0), (.006, 0), (.004, .005), (0, .006)], (x, .071 * math.cos(a), z + .071 * math.sin(a)), turned(-pi / 2 + a, 0, 0), sides=10)
    gear("bronze", 18, .0050, .010, (.030, -.074, z + .012), turned(pi / 2, 0, 0), spokes=5, bore=.008)
    gear("steel", 11, .0050, .010, (.092, -.074, z - .024), turned(pi / 2, 0, 0), spokes=4, bore=.007)
    for s in (-1, 1):
        sweep("copper", [(-.12, s * .040, z + .085), (-.03, s * .042, z + .092), (.05, s * .036, z + .078), (.112, s * .030, z + .062)], .0075)
    lathe("iron_forged", [(.062, 0), (.050, .022), (.030, .032), (0, .034)], (.115, 0, z), turned(0, pi / 2, 0), sides=32)
    tool(z)


def hook_tool(z):
    rod("steel", (.14, 0, z), (.185, 0, z), .017, 20)
    line = [(.18, 0, z), (.215, 0, z)] + [(.225 + .058 * math.sin(a), 0, z - .058 + .058 * math.cos(a)) for a in (i * pi / 12 for i in range(1, 17))]
    sweep("steel", line, .0135)
    end, before = Vector(line[-1]), Vector(line[-2])
    way = (end - before).normalized()
    lathe("steel", [(0, 0), (.0135, 0), (0, .045)], end, way.to_track_quat("Z", "Y").to_matrix().to_4x4(), sides=16)


def claw_tool(z):
    for k in range(3):
        a = k * 2 * pi / 3 + .5
        c, d = math.cos(a), math.sin(a)
        path = [(.135 + u, c * r, z + d * r) for u, r in ((0, .030), (.035, .066), (.085, .080), (.130, .058), (.160, .020))]
        sweep("steel", path, rect(.026, .013), edge=.002)
        lathe("brass", [(0, -.016), (.012, -.012), (.012, .012), (0, .016)], path[1], turned(a, 0, 0), sides=16)


def drill_tool(z):
    tube("bronze", (.135, 0, z), (.158, 0, z), .050, .010, 36, .003)
    lathe("steel", [(0, 0), (.044, 0), (.042, .015), (0, .185)], (.156, 0, z), turned(0, pi / 2, 0), sides=36)
    for s in (0, pi):
        n = 60
        sweep("steel", [(.168 + .160 * i / n, (.043 * (1 - i / n) + .004) * math.cos(s + i * .30), z + (.043 * (1 - i / n) + .004) * math.sin(s + i * .30)) for i in range(n + 1)], .0055)


def clockwork_spider():
    lathe("brass", [(0, -.030), (.050, -.028), (.082, -.006), (.086, .012), (.068, .046), (.034, .064), (0, .068)], (-.03, 0, .105), sides=44)
    tube("iron_forged", (-.03, 0, .100), (-.03, 0, .112), .091, .078, 44, .002)
    for k in range(10):
        a = k * pi / 5
        lathe("steel", [(0, 0), (.005, 0), (.004, .004), (0, .005)], (-.03 + .085 * math.cos(a), .085 * math.sin(a), .112), sides=8)
    gear("bronze", 20, .0044, .008, (-.045, -.012, .172), spokes=6, bore=.007)
    rod("steel", (-.045, -.012, .165), (-.045, -.012, .205), .005, 12)
    for s in (-1, 1):
        sweep("steel", [(-.045 + s * (.016 - .015 * math.cos(a)), -.012, .214 + .013 * math.sin(a)) for a in (2 * pi * i / 18 for i in range(18))], .0040, closed=True)
    with placed((.072, 0, .108), turned(0, 1.35, 0)):
        lathe("iron_forged", [(0, 0), (.036, 0), (.040, .022), (.032, .036), (.026, .036), (.024, .028), (0, .028)], sides=32)
        lathe("glass_blue", [(0, .026), (.025, .028), (.016, .038), (0, .041)], sides=28)
    for side in (-1, 1):
        for k in range(4):
            a = side * (.55 + .56 * k)
            c, d = math.cos(a), math.sin(a)
            knee, foot = (-.03 + .165 * c, .165 * d, .165), (-.03 + .245 * c, .245 * d, .006)
            rod("steel", (-.03 + .075 * c, .075 * d, .100), knee, .0075, 14)
            sweep("iron_forged", [knee, (-.03 + .212 * c, .212 * d, .110), foot], .0060)
            lathe("brass", [(0, -.013), (.012, -.008), (.012, .008), (0, .013)], knee, turned(pi / 2, 0, a), sides=16)
            lathe("steel", [(0, 0), (.009, .004), (.006, .020), (0, .022)], (foot[0], foot[1], 0), sides=12)


SILVER = tint("d5d8dc")


def hazel_rod():
    """A forked twig, peeled where the hands hold it, bound with cord where it parts."""
    z = .026
    arms = [[(.030 - .235 * k / 12, s * (.010 + .098 * (k / 12) ** .72) + .003 * math.sin(k * 1.7 + s), z + .004 * math.sin(k * 1.1 + 2 * s)) for k in range(13)] for s in (-1, 1)]
    stem = [(.030 + .165 * k / 8, .005 * math.sin(k * .9), z + .003 * math.sin(k * 1.4)) for k in range(9)]
    sweep("oak_dark", stem, circle(.0105, 10), edge=0)
    lathe(tint("d8b98a"), [(0, -.002), (.0098, -.002), (.0090, .003), (0, .004)], stem[-1], turned(0, pi / 2, 0), sides=10)
    for s, line in zip((-1, 1), arms):
        sweep("oak_dark", line[:8], circle(.0092, 10), edge=0)
        # the bark is off where a hand goes round it
        sweep(tint("d2b07c"), line[7:], circle(.0080, 10), edge=0)
        lathe("oak_dark", [(0, -.004), (.0100, -.004), (.0100, .004), (0, .004)], line[7], turned(0, pi / 2, -s * .32), sides=10)
        lathe(tint("e6cfa0"), [(0, -.002), (.0074, -.002), (.0066, .002), (0, .003)], line[-1], turned(0, pi / 2, 0), sides=10)
    for k in range(6):
        x = .002 + .0085 * k
        wide = .0205 - .0016 * k
        sweep("rope", [(x + .002 * math.sin(a), wide * math.cos(a), z + .0135 * math.sin(a)) for a in (2 * pi * i / 18 for i in range(18))], .0043, closed=True)
    sweep("rope", [(.046, .010, z + .012), (.060, .024, z + .006), (.072, .040, .006), (.090, .046, .005)], .0036)
    rod("oak_dark", (.120, .004, z), (.140, .034, z + .012), .0042, 7)
    leaf((.140, .034, z + .012), .75, .062, .032, .020, "6d8a30")
    leaf((.132, .022, z + .008), -.10, .046, .024, .014, "5c7c28")
    lathe(tint("7a5a2c"), [(0, -.006), (.0072, -.002), (.0058, .008), (0, .013)], (.158, -.013, z + .002), turned(0, 1.2, -.7), sides=8)


def copper_rod():
    """Two drawn copper arms in turned grips, their ends twisted together, and a copper drop on a thread."""
    z = .030
    for s in (-1, 1):
        line = [(-.075 + .115 * k / 10, s * (.082 * (1 - k / 10) ** .8 + .004), z) for k in range(11)]
        sweep("copper", [(-.205, s * .100, z)] + line, circle(.0062, 12), edge=0)
        lathe("oak_dark", [(0, -.062), (.0110, -.062), (.0150, -.050), (.0128, -.020), (.0150, .010), (.0120, .046), (.0142, .054), (.0100, .062), (0, .062)], (-.150, s * .0935, z), turned(0, pi / 2, -s * .10), sides=22)
        for x in (-.060, .058):
            tube("brass", (-.150 + x - .005, s * (.0935 - .10 * x), z), (-.150 + x + .005, s * (.0935 - .10 * x), z), .0142, .006, 20, .001)
    n = 72
    for turn in (0, pi):
        sweep("copper", [(.036 + .125 * i / n, .0066 * math.cos(turn + 9 * pi * i / n), z + .0066 * math.sin(turn + 9 * pi * i / n)) for i in range(n + 1)], .0056)
    lathe("bronze", [(0, -.008), (.0150, -.008), (.0170, 0), (.0150, .008), (0, .010)], (.036, 0, z), turned(0, pi / 2, 0), sides=22)
    lathe("brass", [(0, 0), (.0105, 0), (.0115, .008), (.0060, .016), (0, .018)], (.160, 0, z), turned(0, pi / 2, 0), sides=20)
    sweep("linen", [(.170, 0, z + .012), (.182, .016, z + .004), (.176, .040, .004), (.150, .058, .003), (.128, .062, .012)], .0016)
    lathe("copper", [(0, -.030), (.0040, -.022), (.0135, -.002), (.0150, .008), (.0110, .018), (.0040, .023), (.0040, .030), (0, .031)], (.110, .066, .0150), turned(0, -pi / 2, .16), sides=26)


def silver_rod():
    """Silver arms with ivory-coloured grips, a coil that hums between them, and a needle over a small scale."""
    z = .034
    for s in (-1, 1):
        line = [(-.085 + .135 * k / 12, s * (.080 * math.cos(k / 12 * pi / 2) + .010), z) for k in range(13)]
        sweep(SILVER, [(-.210, s * .100, z)] + line, circle(.0056, 14), edge=0)
        lathe(tint("e6dcc2"), [(0, -.060), (.0118, -.060), (.0140, -.040), (.0126, 0), (.0140, .040), (.0118, .060), (0, .060)], (-.152, s * .0965, z), turned(0, pi / 2, -s * .05), sides=24)
        for x in (-.058, -.02, .02, .058):
            tube(SILVER, (-.152 + x - .003, s * (.0965 - .05 * x), z), (-.152 + x + .003, s * (.0965 - .05 * x), z), .0148, .006, 24, .0008)
        lathe("steel", [(0, -.007), (.0090, -.004), (.0090, .004), (0, .007)], (-.214, s * .100, z), turned(0, pi / 2, 0), sides=18)
    n = 150
    sweep(SILVER, [(-.060 + .085 * i / n, .021 * math.cos(2 * pi * 9 * i / n), z + .021 * math.sin(2 * pi * 9 * i / n)) for i in range(n + 1)], .0024)
    rod("brass", (-.074, 0, z), (.190, 0, z), .0046, 14)
    for x in (-.066, .031):
        lathe("brass", [(0, -.005), (.0240, -.005), (.0260, 0), (.0240, .005), (0, .005)], (x, 0, z), turned(0, pi / 2, 0), sides=30)
    # the scale: a bow of silver with its marks, the needle in front of it
    bow = [(.082 + .046 * math.cos(a), .046 * math.sin(a), z + .010) for a in (-1.25 + 2.5 * i / 20 for i in range(21))]
    sweep(SILVER, bow, rect(.0115, .0024), edge=0)
    for i in range(9):
        a = -1.1 + 2.2 * i / 8
        out = .046 if i % 4 else .049
        box("iron_forged", (.0012, .0075 if i % 4 else .0105, .0010), (.082 + out * math.cos(a), out * math.sin(a), z + .0118), turned(0, 0, a - pi / 2), edge=0)
    lathe("brass", [(0, 0), (.0115, 0), (.0115, .012), (.0070, .017), (0, .018)], (.082, 0, z), sides=26)
    plate("steel", [(-.012, -.0024), (.040, -.0006), (.040, .0006), (-.012, .0024)], .0016, (.082, 0, z + .0185), turned(0, 0, .42), edge=0)
    lathe(SILVER, [(0, -.014), (.0060, -.010), (.0110, .004), (.0070, .016), (0, .026)], (.196, 0, z), turned(0, pi / 2, 0), sides=26)


def star_rod():
    """A fork of sky steel strung with sky wire like a harp, and a ball of lodestone turning in two rings at its tip."""
    z = .046
    sky = tint("7f93b8")
    for s in (-1, 1):
        line = [(-.120 + .200 * k / 14, s * (.012 + .074 * (1 - (k / 14) ** 2.4)), z) for k in range(15)]
        sweep(sky, [(-.215, s * .092, z)] + line, rect(.0150, .0085), edge=0)
        lathe("leather", [(0, -.056), (.0125, -.056), (.0148, -.030), (.0148, .030), (.0125, .056), (0, .056)], (-.162, s * .0905, z), turned(0, pi / 2, -s * .05), sides=24)
        for k in range(8):
            x = -.162 - .046 + .0132 * k
            sweep("brass", [(x + .003 * math.sin(a), s * .0905 + .0156 * math.cos(a), z + .0156 * math.sin(a)) for a in (2 * pi * i / 20 for i in range(20))], .0011, closed=True)
        lathe("brass", [(0, -.008), (.0120, -.004), (.0120, .004), (0, .009)], (-.220, s * .092, z), turned(0, -pi / 2, 0), sides=22)
    for k in range(7):
        x = -.092 + .021 * k
        y = .012 + .074 * (1 - ((x + .120) / .200) ** 2.4)
        rod(tint("b9d2f4"), (x, -y, z), (x, y, z), .0011, 8)
        for s in (-1, 1):
            lathe("brass", [(0, 0), (.0040, 0), (.0040, .005), (0, .006)], (x, s * y, z + .006), sides=12)
    lathe("brass", [(0, -.012), (.0165, -.012), (.0185, 0), (.0165, .012), (0, .012)], (.086, 0, z), turned(0, pi / 2, 0), sides=28)
    middle = (.146, 0, z)
    for r, lean, wire in ((.046, (pi / 2, 0, 0), .0036), (.036, (.35, .5, 0), .0030)):
        turn = turned(*lean)
        ring = [turn @ Vector((r * math.cos(a), r * math.sin(a), 0)) for a in (2 * pi * i / 40 for i in range(40))]
        sweep("brass" if r > .04 else "steel", [tuple(p + Vector(middle)) for p in ring], wire, closed=True)
    lathe(tint("2a2e3a"), [(.0215 * math.sin(a), -.0215 * math.cos(a)) for a in (pi * i / 14 for i in range(15))], middle, turned(.35, .5, 0), sides=32)
    needle = turned(.35, .5, 0)
    for s, colour in ((1, "b9d2f4"), (-1, "b8402c")):
        a, b = needle @ Vector((s * .020, 0, 0)), needle @ Vector((s * .035, 0, 0))
        rod(tint(colour), tuple(a + Vector(middle)), tuple(b + Vector(middle)), .0028, 10)


GOODS = {
    "felling_hatchet": plain(of_parts, "axe", "felling"), "miners_pick": plain(of_parts, "pick", "mining"),
    "field_sickle": plain(of_parts, "sickle", "reaping_head"), "digging_spade": plain(of_parts, "spade", "digging_head"),
    "tuned_rod": plain(of_parts, "rod", "forked"),
    "survey_map": plain(survey_map), "old_drawing": plain(old_drawing), "flask": plain(flask), "repeating_crossbow": plain(repeating_crossbow),
    "spring_gauntlet": plain(spring_gauntlet), "sprint_greaves": plain(sprint_greaves), "clockwork_spider": plain(clockwork_spider),
    "arm_hook": plain(clock_arm, hook_tool), "arm_claw": plain(clock_arm, claw_tool), "arm_drill": plain(clock_arm, drill_tool),
    "stick": plain(sticks), "loose_stone": plain(loose_stones),
    "stone_axe": plain(lying, stone_blade), "stone_pick": plain(lying, stone_points),
    "iron_axe": plain(lying, axe_head("iron_forged", "steel"), .48, "oak", "leather"), "iron_pick": plain(lying, pick_head("iron_forged", "steel"), .48, "oak", "leather"),
    "steel_axe": plain(lying, axe_head("steel", "steel", 1.22, "brass"), .50, "oak_dark", "leather"), "steel_pick": plain(lying, pick_head("steel", "steel", "brass"), .50, "oak_dark", "leather"),
    "hazel_rod": plain(hazel_rod), "copper_rod": plain(copper_rod), "silver_rod": plain(silver_rod), "star_rod": plain(star_rod),
    "bog_oak": plain(bog_oak), "hone_stone": plain(hone_stone), "fullers_earth": plain(fullers_earth), "sun_linen": plain(sun_linen),
    "knee_timber": plain(knee_timber), "cold_set_steel": plain(cold_set_steel),
    "keepsake": (keepsake, 0, True), "folded_hound": plain(folded_hound), "washed_iron_ore": plain(ore, "6e3020", 3), "washed_copper_ore": plain(ore, "2c6a58", 4), "ore_mud": plain(mud), "casting_salt": plain(salt),
         "barley_bread": plain(bread), "barley_pottage": plain(bowl), "small_beer": plain(tankard, "c98a2c", .22), "strong_ale": plain(tankard, "5a2c12", .28),
         "raw_meat": plain(ham, "701a20", "e8c9b4", False), "smoked_meat": plain(ham, "42180e", "a8643a", True), "speed_spring": plain(spring),
         "wild_mushroom": plain(mushrooms), "millcap": plain(millcaps), "millcap_bite": plain(millcap_bite), "blackberries": plain(blackberries), "hazelnuts": plain(hazelnuts), "bird_eggs": plain(bird_eggs),
         "seed_tray": plain(seed_tray), "compost": plain(compost), "pea": plain(pea), "squash": plain(squash), "turnip": plain(turnip), "egg": plain(egg), "honey": plain(honey), "trout": plain(trout), "curd": plain(curd), "whey": plain(whey), "whey_cup": plain(whey_cup), "trail_tea": plain(trail_tea), "marsh_pie": plain(marsh_pie), "field_bowl": plain(field_bowl), "game_pasties": plain(game_pasties), "snare_lure": plain(snare_lure), "grappling_hook": plain(grappling_hook), "linen_cloth": plain(folded_cloth, "linen"),
         "milk": plain(jug, "f8f4e8"), "road_hamper": plain(hamper, "c8b896", "bread"), "ward_hamper": plain(hamper, "e8e4da", "herbs")}
