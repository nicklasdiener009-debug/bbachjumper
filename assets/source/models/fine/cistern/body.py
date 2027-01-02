"""A tall round copper vessel on a stepped stone drum, bound with forged hoops, under a domed lid with a small lantern.
Six half pointed arches of iron rise from stone feet and meet in a collar over the lid. Three broad lancet windows, south-east, north-east
and west, show how full it is, each beside a brass scale with a pointer.

The liquid and the pointer are nodes of kind `level`: they stand at empty and rise by RISE.
"""
from power.common import *

R, WALL = 1.90, .030                        # outside of the copper, its thickness
FLOOR, BRIM = .80, 4.40                     # bottom and top of the vessel
LOW, RISE = 2.10, 2.16                      # where the window begins and how high it is; the water waits below, so LOW > RISE - .16
FACES = [math.radians(a) for a in (-60, 60, 180)]       # the windows look this way
HALF = math.radians(11)                     # half the angle of the window
FEET, FOOT_R, TOP = 6, 2.72, 5.80


def around(r, a, z):
    return r * math.cos(a), r * math.sin(a), z


def make():
    base()
    vessel()
    for face in FACES:
        window(face)
    levels()
    lid()
    for k in range(FEET):
        rib(math.pi / FEET + 2 * math.pi * k / FEET)
    pipes()
    drain()


def base():
    """Two courses of dressed stones, the upper one standing back."""
    for z0, z1, r, n in ((0, .36, 2.35, 24), (.364, FLOOR, 2.10, 22)):
        round_wall("stone_cut", lambda t, z0=z0, z1=z1, r=r: (r - .04 * (t > .9), z0 + (z1 - z0) * t), 1, n, deep=.35, edge=.012)
    lathe("stone_cut", [(0, FLOOR - .02), (1.80, FLOOR - .02), (1.80, FLOOR - .002), (0, FLOOR - .002)], sides=48)


def vessel():
    shell = lathe("copper_old", [(R - WALL, FLOOR), (R, FLOOR), (R, BRIM), (R - WALL, BRIM), (R - WALL, FLOOR)], sides=72)
    for face in FACES:
        cut(shell, box("copper_old", (.5, 2 * R * math.sin(HALF), RISE - .16), around(R, face, LOW + (RISE - .16) / 2), turned(0, 0, face), edge=0))
    lathe("iron_forged", [(R - .16, FLOOR), (R - .16, BRIM)], sides=48)       # the dark behind the windows
    for z in (FLOOR + .10, LOW - .14, BRIM - .09):
        lathe("iron_forged", [(R - .002, z - .055), (R + .016, z - .050), (R + .016, z + .050), (R - .002, z + .055)], sides=72)
        for k in range(36):
            a = 2 * math.pi * (k + .5) / 36
            rivet(around(R + .016, a, z), towards(around(1, a, 0)), .016)
    for k in range(12):                      # seams of the sheets
        a = 2 * math.pi * (k + .25) / 12
        if all(abs(math.remainder(a - face, 2 * pi)) > .28 for face in FACES):
            beam("copper_old", around(R + .006, a, FLOOR), around(R + .006, a, BRIM), .05, .014, edge=.004, roll=a + pi / 2)


def window(FACE):
    """Bronze frame round the slot, three staples over it, the scale beside it."""
    lo, hi = LOW, LOW + RISE - .16
    for s in (-1, 1):
        beam("bronze", around(R + .012, FACE + s * HALF, lo), around(R + .012, FACE + s * HALF, hi), .05, edge=.006, roll=FACE)
    for z in (lo, hi):
        sweep("bronze", [around(R + .012, FACE + HALF * (i / 4 - 1), z) for i in range(9)], rect(.05, .05), edge=.004)
    sweep("bronze", [around(R + .012, FACE + HALF * (1 - i / 6), hi + .16 * (i / 6) ** .7) for i in range(7)], rect(.04, .04), edge=.004)
    sweep("bronze", [around(R + .012, FACE - HALF * (1 - i / 6), hi + .16 * (i / 6) ** .7) for i in range(7)], rect(.04, .04), edge=.004)
    for i in range(1, 4):
        z = lo + (hi - lo) * i / 4
        sweep("iron_forged", [around(R + .048, FACE + HALF * (i_ / 4 - 1) * 1.15, z) for i_ in range(9)], rect(.014, .010), edge=.002)
    s = FACE + HALF + math.radians(5)
    beam("brass", around(R + .03, s, lo - .05), around(R + .03, s, hi + .10), .13, .014, edge=.004, roll=s + pi / 2)
    for i in range(11):
        z = lo + (hi - lo) * i / 10
        box("iron_forged", (.012, .09 if i % 5 == 0 else .05, .016), around(R + .044, s, z), turned(0, 0, s))


def levels():
    """The liquid behind the windows, and the pointers."""
    lo, hi = LOW, LOW + RISE - .16
    with moving("fill", (0, 0, 0), motion="level", axis="z", rise=RISE - .16):
        for FACE in FACES:
            a0, a1 = FACE - HALF * 1.2, FACE + HALF * 1.2
            lathe("liquid", [(R - .11, LOW - RISE + .16), (R - .05, LOW - RISE + .16), (R - .05, LOW), (R - .11, LOW), (R - .11, LOW - RISE + .16)],
                  sides=10, start=a0, end=a1)
    with moving("pointer", (0, 0, lo), motion="level", axis="z", rise=hi - lo):
        for FACE in FACES:
            s = FACE + HALF + math.radians(5)
            with placed(around(R + .06, s, 0), turned(0, 0, s)):
                plate("bronze", [(-.16, 0), (-.04, .06), (.04, .06), (.04, -.06), (-.04, -.06)], .024, (0, 0, 0), turned(0, pi / 2) @ turned(0, 0, pi / 2), edge=.003)


def lid():
    """A low dome of copper in gores, with ribs, and a lantern vent."""
    dome = [(R + .06, BRIM), (R + .02, BRIM + .09), (1.72, BRIM + .20), (1.40, BRIM + .45), (.90, BRIM + .66), (.42, BRIM + .76), (.40, BRIM + .80)]
    lathe("copper_old", dome + [(0, BRIM + .80)], sides=72)
    for k in range(12):
        a = 2 * math.pi * (k + .25) / 12
        sweep("iron_forged", [around(r + .012, a, z + .006) for r, z in dome[1:]], rect(.045, .016), edge=.003)
    for k in range(8):
        a = 2 * math.pi * k / 8
        rod("bronze", around(.33, a, BRIM + .80), around(.33, a, BRIM + 1.04), .022, 8)
    lathe("bronze", [(.28, BRIM + .80), (.40, BRIM + .80), (.40, BRIM + .84), (.28, BRIM + .84), (.28, BRIM + .80)], sides=32)
    lathe("slate", [(.46, BRIM + 1.04), (.20, BRIM + 1.22), (0, BRIM + 1.34)], sides=8)


def rib(a):
    """Half a pointed arch of square iron from a stone foot, meeting its fellows in a collar over the lantern."""
    pts = [around(FOOT_R, a, .30), around(FOOT_R + .02, a, 2.2), around(FOOT_R - .12, a, 3.6), around(2.14, a, 4.75),
           around(1.45, a, 5.40), around(.70, a, 5.72), around(.14, a, TOP)]
    sweep("iron_forged", drive.bent([V(p) for p in pts], .9, 6), rect(.09, .07), edge=.008)
    lathe("stone_cut", [(.24, 0), (.24, .10), (.18, .14), (.14, .34), (0, .36)], around(FOOT_R, a, 0), sides=8, edge=.01)
    for z, out in ((1.75, 2.72), (BRIM - .09, 2.34)):   # stays to the hoops, as far out as the rib stands there
        r = R
        beam("iron_forged", around(r + .01, a, z), around(out, a, z), .04, .03, edge=.004)
        nut(around(r + .02, a, z), towards(around(1, a, 0)), .03)
    lathe("bronze", [(0, TOP - .05), (.2, TOP - .05), (.2, TOP + .05), (.06, TOP + .10), (0, TOP + .2)], sides=16) if a < 1 else None


def pipes():
    y = math.sqrt(R * R - 1.5 ** 2)
    for s, _ in ((-1, "in"), (1, "out")):
        pipe_end((-1.5, s * 3.0, 2.5), (0, s, 0))
        pipe([(-1.5, s * 2.87, 2.5), (-1.5, s * (y - .06), 2.5)], rings=[((-1.5, s * 2.2, 2.5), (0, 1, 0))])
        lathe("iron_forged", [(.18, -.03), (.30, -.03), (.30, .03), (.18, .03)], (-1.5, s * (y + .06), 2.5), towards((0, 1, 0)), sides=40)


def drain():
    """A cock at the foot with its lever and a stone bowl below."""
    a = math.radians(0)
    rod("bronze", around(R - .02, a, FLOOR + .32), around(R + .42, a, FLOOR + .32), .07, 24)
    rod("bronze", around(R + .36, a, FLOOR + .32), around(R + .36, a, FLOOR + .12), .05, 16)
    rod("iron_forged", around(R + .24, a, FLOOR + .32), around(R + .24, a, FLOOR + .54), .025, 12)
    beam("iron_forged", around(R + .24, a, FLOOR + .54), around(R + .24, a + .12, FLOOR + .56), .04, edge=.006)
    lathe("stone_cut", [(0, 0), (.30, 0), (.34, .10), (.42, .38), (.34, .40), (.28, .24), (0, .20)], around(R + .46, a, 0), sides=32, edge=.012)
