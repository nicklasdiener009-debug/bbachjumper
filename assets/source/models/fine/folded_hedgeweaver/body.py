"""The Hedgeweaver folded for carrying, 1 x 0.8 x 1 m: the drum on a pallet of oak, the posts and the antler comb laid
over it, the shuttles in a basket, all held by leather straps."""
import math

from parts.house import *
from parts.works import strap


def make():
    for y in (-.28, .28):
        beam("oak", (-.50, y, .04), (.50, y, .04), .09, .08, edge=.012)
    for i in range(6):
        box("oak", (.155, .74, .035), (-.42 + .168 * i, 0, .0975), edge=.006, rounds=1, grain=1)
    # the drum, on its side against the posts
    for q in (-.10, .10):
        tube("brass", (-.20, q - .016, .50), (-.20, q + .016, .50), .38, .32, 40, .004)
        for k in range(6):
            a = 2 * pi * k / 6 + .2
            beam("bronze", (-.20, q, .50), (-.20 + .34 * math.cos(a), q, .50 + .34 * math.sin(a)), .035, .026, edge=.004)
    for k in range(14):
        a = 2 * pi * k / 14
        box("brass", (.09, .19, .012), (-.20 + .35 * math.cos(a), 0, .50 + .35 * math.sin(a)), turned(0, -a - .55, 0), edge=.002)
    rod("iron_forged", (-.20, -.24, .50), (-.20, .24, .50), .038, 12)
    for y in (-.24, -.31):                              # the four posts, bundled behind and before
        beam("oak", (.25, y, .16), (.18, y, 1.00), .085, .075, edge=.012)
    for y in (.24, .31):
        beam("oak", (.38, y, .16), (.31, y, .96), .085, .075, edge=.012)
    sweep("lime", [(-.46, -.34, .80), (-.22, -.38, .95), (.06, -.38, .97), (.30, -.36, .88)], circle(.028, 10))
    for i in range(9):
        x = -.40 + .08 * i
        z = .93 + .04 * math.sin(pi * i / 8) - (.08 if i == 0 else 0)
        sweep("lime", [(x, -.39, z), (x, -.42, z - .09), (x + .006, -.40, z - .16)], circle(.01, 8))
    basket((.30, -.02, .115), .15, .20, "straw")
    for k in range(5):
        a = 1.3 * k
        lathe("oak", [(0, -.10), (.025, -.07), (.038, 0), (.025, .07), (0, .10)], (.30 + .06 * math.cos(a), -.02 + .06 * math.sin(a), .36), turned(.2 * math.cos(a), .2 * math.sin(a), 0), sides=12)
    for x in (-.40, .06):                               # the straps that hold it
        sweep("leather", [(x, -.33, .12), (x, -.22, .84), (x, 0, .93), (x, .22, .84), (x, .33, .12)], rect(.07, .012), edge=0)
        box("bronze", (.09, .02, .09), (x, -.29, .48), turned(-.16, 0, 0), edge=.004)
