"""Stud fold, 6 x 2 x 6 m. x east, y north, z up. A low post-and-rail fence with carved horses' heads on its corners and on
the two tall posts of the east gate, a horseshoe over the gate. A belt brings fodder from the south down a chute into a
long trough, where the heap rises with what is in it. In the north-west a low thatched foaling shelter with a deep bed of
straw, against the north fence a hay manger and bales, a stone water trough in the west, a saddle on the rail. The middle
is left free: the horses are the game's."""
import math
import random

from mathutils import Vector as V

from farmfar.yard import bucket
from parts.belt_trestle import make as trestle
from parts.house import *
from parts.machine import belt_in

E = 2.86                    # middle of the fence
GATE = .80                  # half width of the gate
TROUGH = -1.20              # y of the fodder trough


def both(surface, points):
    """A blade of straw, seen from either side."""
    coarse(sheet(surface, points, [tuple(range(len(points))), tuple(range(len(points) - 1, -1, -1))]))


def litter(x0, x1, y0, y1, count, z=.0, seed=3, long=.11):
    d, points, faces = random.Random(seed), [], []
    for _ in range(count):
        p = V((d.uniform(x0, x1), d.uniform(y0, y1), z + d.uniform(.004, .018)))
        a = d.uniform(0, 2 * pi)
        way, side = V((math.cos(a), math.sin(a), d.uniform(-.1, .12))) * d.uniform(.5, 1.1) * long, V((-math.sin(a), math.cos(a), 0)) * .005
        k = len(points)
        points += [p - side, p + side, p + way + side * .3, p + way - side * .3]
        faces.append((k + 3, k + 2, k + 1, k))
    coarse(sheet("straw", points, faces))


def heap(x, y, z, a, b, high, seed, tufts=500):
    """A heap of hay: a rough mound with stalks standing out of it."""
    d = random.Random(seed)
    rows, sides = [(1.0, 0), (.93, .35), (.72, .70), (.42, .92), (.10, 1.0)], 22
    points = []
    for r, h in rows:
        for i in range(sides):
            t = 2 * pi * i / sides
            c, s = math.cos(t), math.sin(t)
            c, s = math.copysign(abs(c) ** .6, c), math.copysign(abs(s) ** .8, s)      # nearer to a box, as a trough shapes it
            k = 1 + d.uniform(-.07, .07)
            points.append(V((x + a * r * c * k, y + b * r * s * k, z + high * h * (1 + d.uniform(-.1, .1)))))
    faces = [(j * sides + i, j * sides + (i + 1) % sides, (j + 1) * sides + (i + 1) % sides, (j + 1) * sides + i) for j in range(len(rows) - 1) for i in range(sides)]
    faces.append(tuple(range((len(rows) - 1) * sides, len(rows) * sides)))
    coarse(sheet("straw", points, faces)).data.shade_flat()
    for _ in range(tufts):
        p = points[d.randrange(len(points))].lerp(points[d.randrange(len(points))], .12)
        out = V(((p.x - x) / a, (p.y - y) / b, .7)).normalized()
        way = (out + V((d.uniform(-1, 1), d.uniform(-1, 1), d.uniform(-.6, .4)))).normalized() * d.uniform(.05, .13)
        side = way.cross(V((0, 0, 1))).normalized() * .005
        both("straw", [p - side, p + side, p + way])


# ------------------------------------------------------------------------------------------------ fence and gate

HEAD = [(-.075, 0), (.065, 0), (.075, .10), (.115, .17), (.235, .125), (.275, .165), (.245, .225), (.13, .30), (.085, .345),
        (.080, .43), (.040, .365), (.010, .36), (-.040, .34), (-.095, .24), (-.105, .12)]


def horse_head(x, y, z, face, big=1.0):
    """A horse's head sawn from a thick plank, its mane in notches, a bronze eye. face: the way it looks, in degrees from east."""
    with placed((x, y, z), turned(0, 0, math.radians(face))):
        box("oak_dark", (.19, .10, .035), (0, 0, .0175), edge=.008)
        outline = [(u * big, v * big + .03) for u, v in HEAD]
        plate("oak_dark", flat(outline), .065, turn=X90, edge=.012)
        for s in (-1, 1):
            rivet((.075 * big, s * .033, .28 * big + .03), towards((0, s, 0)), .016, "bronze")
            for i in range(4):      # the mane
                a = V((-.095 + .022 * i, 0, .15 + .055 * i)) * big + V((0, s * .036, .03))
                beam("oak", a, a + V((.055, 0, -.030)) * big, .009, .016, edge=.002)


def fence_post(x, y, high=1.14, wide=.15):
    post(x, y, 0, high, wide, stone=.09)
    lathe("oak_dark", [(wide * .72, 0), (wide * .72, .03), (0, .13)], (x, y, high), turned(0, 0, pi / 4), sides=4, edge=.004)


def rails_between(a, b):
    a, b = V((*a, 0)), V((*b, 0))
    d = random.Random(int((a.x + 7) * 31 + (a.y + 7) * 101))
    for z in (.34, .66, .98):
        timber("oak", a + V((0, 0, z + d.uniform(-.012, .012))), b + V((0, 0, z + d.uniform(-.012, .012))), .055, .11, .012, .08)
    way = (b - a).normalized()
    for p, s in ((a, 1), (b, -1)):
        for z in (.34, .66, .98):
            q = p + way * s * .10 + V((0, 0, z))
            side = V((-way.y, way.x, 0))
            for t in (-1, 1):
                peg(q + side * t * .028, side * t, .011)


def fence():
    spans = {"south": [(-E, -E), (-1.55, -E), (-.55, -E), (.55, -E), (1.55, -E), (E, -E)],
             "north": [(E, E), (1.43, E), (0, E), (-1.43, E), (-E, E)],
             "west": [(-E, E), (-E, 1.43), (-E, 0), (-E, -1.43), (-E, -E)]}
    for line in spans.values():
        for a, b in zip(line, line[1:]):
            if not (a == (-.55, -E) and b == (.55, -E)):        # open where the belt comes in
                rails_between(a, b)
        for p in line[1:-1]:
            fence_post(*p, high=1.14)
    rails_between((E, -E), (E, -GATE))
    rails_between((E, GATE), (E, E))
    for y in (-1.83, 1.83):
        fence_post(E, y)
    for x, y, face in ((-E, -E, -45), (E, -E, 45), (E, E, 135), (-E, E, -135)):
        fence_post(x, y, 1.30, .17)
        horse_head(x, y, 1.41, face, .90)


def gate():
    for s in (-1, 1):
        post(E, s * GATE, 0, 1.55, .17, stone=.14)
        horse_head(E, s * GATE, 1.55, -90 * s, .95)
        brace((E, s * (GATE - .085), 1.46), (0, -s), .34, .36, .07, .06)
    tie("oak_dark", (E, -GATE - .12, 1.51), (E, GATE + .12, 1.51), .09, .11, chamfer=.012)
    # the horseshoe that hangs in the middle
    rod("iron_forged", (E, 0, 1.46), (E, 0, 1.40), .007, 8)
    shoe_ = [(E, .085 * math.sin(a), 1.30 + .095 * math.cos(a)) for a in (-2.55 + 5.1 * i / 16 for i in range(17))]
    sweep("iron_forged", shoe_, rect(.045, .014), edge=.002)
    # the leaf: five bars and a brace, on strap hinges
    with placed((E, 0, 0), turned(0, 0, pi / 2)):
        half = GATE - .12
        for z in (.22, .42, .62, .82, 1.02):
            beam("oak", (-half, 0, z), (half, 0, z), .045, .085, edge=.008)
        for u in (-half, 0, half):
            box("oak_dark", (.09, .065, .97), (u, 0, .62), edge=.01)
        for s in (-1, 1):
            beam("oak_dark", (-half + .05, s * .033, .24), (half - .05, s * .033, 1.00), .02, .08, edge=.004)
            for z in (.22, 1.02):
                box("iron_forged", (.40, .014, .045), (half - .14, s * .037, z), edge=.003)
                for u in (half - .02, half - .18, half - .30):
                    rivet((u, s * .044, z), towards((0, s, 0)), .013)


# ------------------------------------------------------------------------------------------------ the fodder

def feed():
    belt_in("belt_in_1", 0, -3.0, 1.05)                     # nose at y -1.80
    with placed((0, -2.30, 0)):
        trestle()
    # the slide from the nose into the trough
    a, b = V((0, -1.81, .955)), V((0, -1.40, .69))
    beam("oak", a, b, .56, .025, edge=.003)
    for s in (-1, 1):
        beam("oak_dark", a + V((s * .30, 0, .045)), b + V((s * .30, 0, .045)), .035, .11, edge=.006)
    y = TROUGH
    for s in (-1, 1):
        for k, z in enumerate((.36, .51)):
            out = .23 + .045 * k
            box("oak", (2.70, .045, .145), (0, y + s * out, z), turned(-s * .28, 0, 0), edge=.008, grain=0)
        box("oak_dark", (2.76, .075, .055), (0, y + s * .295, .605), edge=.012, grain=0)
        plate("oak_dark", [(-.31, .26), (.31, .26), (.34, .63), (.14, .72), (0, .80), (-.14, .72), (-.34, .63)], .07, (s * 1.36, y, 0),
              turned(0, 0, pi / 2) @ X90, edge=.01)
        rivet((s * 1.40, y, .66), towards((s, 0, 0)), .04, "bronze")
    box("oak_dark", (2.70, .42, .045), (0, y, .29), edge=.006, grain=0)
    for x in (-1.15, -.40, .40, 1.15):
        box("oak_dark", (.11, .72, .08), (x, y, .23), edge=.012)
        for s in (-1, 1):
            beam("oak_dark", (x, y + s * .30, 0), (x, y + s * .20, .22), .09, .09, edge=.01)
        box("iron_forged", (.045, .68, .012), (x, y, .642), edge=.002)
    with moving("fodder", (0, y, .34), motion="level", axis="z", rise=.27):
        heap(0, 0, -.02, 1.22, .20, .18, 14, 520)
    litter(-1.5, 1.5, y - .55, y - .25, 260, seed=15)
    litter(-1.5, 1.5, y + .22, y + .60, 320, seed=16)


def manger():
    """Against the north fence: a slanted rack of iron bars full of hay, under it a board for what falls."""
    y, x0, x1 = E - .08, -.10, 1.90
    for x in (x0, (x0 + x1) / 2, x1):
        beam("oak_dark", (x, y, .52), (x, y - .46, 1.14), .06, .06, edge=.008)
        beam("oak_dark", (x, y, .52), (x, y, 1.22), .07, .06, edge=.008)
    beam("oak_dark", (x0 - .05, y, .52), (x1 + .05, y, .52), .08, .07, edge=.01)
    beam("oak", (x0 - .05, y - .47, 1.15), (x1 + .05, y - .47, 1.15), .075, .075, edge=.012)
    for i in range(17):
        x = x0 + .08 + (x1 - x0 - .16) * i / 16
        rod("iron_forged", (x, y - .01, .53), (x, y - .455, 1.14), .011, 8)
    d = random.Random(21)
    for _ in range(750):
        x, z = d.uniform(x0 + .06, x1 - .06), d.uniform(.62, 1.22)
        front = y - .46 * min(1, (z - .52) / .62)
        p = V((x, d.uniform(front, y - .03), z))
        way = V((d.uniform(-1, 1), d.uniform(-1.2, .2), d.uniform(-.8, 1))).normalized() * d.uniform(.06, .15)
        side = way.cross(V((0, 0, 1))).normalized() * .006
        both("straw", [p - side, p + side, p + way])
    heap((x0 + x1) / 2, y - .17, .90, .90, .15, .24, 22, 420)
    box("oak", (x1 - x0 + .1, .34, .04), ((x0 + x1) / 2, y - .20, .34), edge=.008, grain=0)
    litter(x0, x1, y - .34, y - .06, 80, z=.36, seed=23)


def bale(x, y, z, turn):
    with placed((x, y, z), turned(0, 0, turn)):
        box("straw", (.78, .46, .42), (0, 0, .21), edge=.07)
        for q in (-.20, .20):
            box("leather", (.028, .474, .434), (q, 0, .21), edge=.014)
    d = random.Random(int(100 * (x + 5)))
    with placed((x, y, z), turned(0, 0, turn)):
        for _ in range(130):
            p = V((d.uniform(-.38, .38), d.uniform(-.21, .21), .415))
            way = V((d.uniform(-1, 1), d.uniform(-1, 1), d.uniform(.1, .6))).normalized() * d.uniform(.04, .09)
            side = way.cross(V((0, 0, 1))).normalized() * .005
            both("straw", [p - side, p + side, p + way])


def bales():
    bale(2.30, 2.34, 0, .12)
    bale(2.36, 1.80, 0, -.20)
    bale(2.33, 2.10, .42, 1.50)


# ------------------------------------------------------------------------------------------------ the foaling shelter

def shelter():
    x0, x1, y0, y1 = -2.66, -.62, 1.20, 2.66
    for x in (x0, x1):
        post(x, y0, 0, 1.40, .12, stone=.11)
        post(x, y1, 0, 1.68, .12, stone=.11)
        brace((x, y0 + .06, 1.34), (0, 1), .34, .34, .06, .05)
        beam("oak_dark", (x, y0 - .14, 1.385), (x, y1 + .12, 1.75), .09, .10, edge=.01)
    for s, x in ((1, x0), (-1, x1)):
        brace((x + s * .06, y0, 1.33), (s, 0), .62, .40, .07, .05)
    tie("oak_dark", (x0 - .12, y0, 1.40), (x1 + .12, y0, 1.40), .09, .10, chamfer=.012)
    tie("oak_dark", (x0 - .12, y1, 1.70), (x1 + .12, y1, 1.70), .09, .10, chamfer=.012)
    # walls of boards on the weather sides, half high
    for x in (x0,):
        for i in range(7):
            box("oak", (.035, .19, .86 + .02 * (i % 3)), (x, y0 + .16 + .19 * i, .47), edge=.007, grain=2)
        beam("oak_dark", (x + .025, y0, .80), (x + .025, y1, .80), .03, .08, edge=.006)
    for i in range(10):
        box("oak", (.195, .035, .90 + .02 * (i % 3)), (x0 + .11 + .197 * i, y1, .49), edge=.007, grain=2)
    beam("oak_dark", (x0, y1 - .025, .82), (x1, y1 - .025, .82), .03, .08, edge=.006)
    # the roof of thatch, falling to the front
    d = random.Random(31)
    lo, hi = V((0, y0 - .24, 1.40)), V((0, y1 + .20, 1.85))
    left, right, n = x0 - .24, x1 + .24, 20
    rows = 8
    grid = []
    for i in range(n + 1):
        x = left + (right - left) * i / n
        for r in range(rows + 1):
            p = lo.lerp(hi, r / rows)
            z = p.z + .09 + d.uniform(-.014, .014) - (.05 * (i % 2) if r == 0 else 0)
            grid.append(V((x, p.y - (.05 * (i % 2) if r == 0 else 0), z)))
    w = rows + 1
    top = [(i * w + r, (i + 1) * w + r, (i + 1) * w + r + 1, i * w + r + 1) for i in range(n) for r in range(rows)]
    coarse(sheet("straw", grid, top)).data.shade_flat()
    under = [V((left, lo.y + .03, lo.z + .0)), V((right, lo.y + .03, lo.z)), V((right, hi.y - .02, hi.z)), V((left, hi.y - .02, hi.z))]
    sheet("oak_dark", under, [(3, 2, 1, 0)])
    # its edges
    for i0, i1, flip in ((0, 0, 1), (n, n, 0)):
        edge = [grid[i0 * w + r] for r in range(w)]
        low = [V((p.x, p.y, lo.z + (hi.z - lo.z) * r / rows)) for r, p in enumerate(edge)]
        for r in range(rows):
            both("straw", [edge[r], edge[r + 1], low[r + 1], low[r]])
    for r, z in ((0, lo.z), (rows, hi.z)):
        for i in range(n):
            a, b = grid[i * w + r], grid[(i + 1) * w + r]
            both("straw", [a, b, V((b.x, b.y, z)), V((a.x, a.y, z))])
    for _ in range(700):
        p = grid[d.randrange(len(grid))].lerp(grid[d.randrange(n * w, len(grid))], 0)
        way = V((d.uniform(-.25, .25), -1, -.30 + d.uniform(-.1, .2))).normalized() * d.uniform(.07, .15)
        side = V((.006, 0, 0))
        q = p + V((0, 0, .015))
        both("straw", [q - side, q + side, q + way])
    for t in (.28, .68):
        p = lo.lerp(hi, t) + V((0, 0, .125))
        rod("oak_dark", (left + .03, p.y, p.z), (right - .03, p.y, p.z), .017, 8)
        for i in range(7):
            x = left + .15 + (right - left - .3) * i / 6
            rod("oak_dark", (x - .06, p.y - .05, p.z - .05), (x + .06, p.y + .05, p.z + .04), .010, 6)
    # the bed
    heap((x0 + x1) / 2 - .10, (y0 + y1) / 2 + .14, -.01, .78, .52, .13, 33, 500)
    litter(x0, x1 + .2, y0 - .25, y1 - .1, 700, seed=34)


# ------------------------------------------------------------------------------------------------ the yard

def water():
    x, y = -2.38, -.20
    with placed((x, y, 0), turned(0, 0, pi / 2)):
        box("stone_cut", (1.30, .60, .12), (0, 0, .18), edge=.02)
        for s in (-1, 1):
            box("stone_cut", (1.30, .09, .26), (0, s * .255, .36), edge=.02)
            box("stone_cut", (.09, .42, .26), (s * .605, 0, .36), edge=.02)
            box("stone_cut", (.20, .50, .13), (s * .42, 0, .062), edge=.02)
            box("iron_forged", (.05, .615, .27), (s * .33, 0, .36), edge=.004)
        box("liquid", (1.14, .42, .02), (0, 0, .43), edge=0)
    bucket(-2.20, .72)


def saddle():
    """Hung over the south rail, with its blanket."""
    with placed((-2.10, -E, 1.03)):
        for s in (-1, 1):
            box("leather", (.56, .012, .34), (0, s * .085, -.14), turned(-s * .20, 0, 0), edge=.004)
        box("leather", (.56, .15, .014), (0, 0, .035), edge=.005)
        seat = [(-.24, .04), (.24, .04), (.26, .17), (.20, .19), (.10, .11), (-.08, .10), (-.18, .16), (-.22, .15)]
        plate("leather", seat, .15, turn=X90, edge=.035)
        for s in (-1, 1):
            plate("leather", [(-.16, .06), (.14, .06), (.11, -.20), (-.02, -.26), (-.13, -.19)], .022, (0, s * .115, 0), turned(-s * .2, 0, 0) @ X90, edge=.006)
            rod("leather", (0, s * .13, -.16), (0, s * .16, -.44), .008, 6)
            sweep("iron_forged", [(.045 * math.cos(t), s * .162, -.50 + .06 * math.sin(t)) for t in (2 * pi * i / 12 for i in range(12))], .008, closed=True)
            rivet((.20, s * .078, .14), towards((0, s, 0)), .018, "bronze")


def ground():
    litter(-2.75, 2.75, -2.75, 2.75, 1300, seed=41)


def make():
    fence()
    gate()
    feed()
    manger()
    bales()
    shelter()
    water()
    saddle()
    ground()
    mark("port_belt_in_1", (0, -3.0, 1.0))
    mark("way_in_1_1", (0, -1.80, 1.0))
    mark("way_in_1_2", (0, TROUGH - .1, .65))
