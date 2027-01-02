"""The Keepsake House and what its keepsakes pay for: made to be looked at, all of it. x east, y north, z up, metres."""
import math
import random

from mathutils import Vector as V

from hearth.drive import bent
from parts.house import *
from parts.house import flat
from parts.works import fill_dial
from parts.machine import belt_in

SOUTH, NORTH, EAST, WEST = 0, pi, pi / 2, -pi / 2


def wall_at(way, out, z=0):
    """The plane of a wall: x along it as seen from outside, y up, z out."""
    return at((0, 0, z), turned(0, 0, way)) @ at((0, -out, 0), X90)


def drop(surface, place, r, **more):
    """A ball."""
    n = 12
    lathe(surface, [(r * math.sin(pi * i / n), -r * math.cos(pi * i / n)) for i in range(n + 1)], place, sides=24, **more)


def ring_(surface, place, r, wire, turn=None, n=72, start=0.0, end=2 * pi):
    whole = end - start > 2 * pi - 1e-6
    steps = n if whole else n + 1
    path = [(r * math.cos(start + (end - start) * i / n), r * math.sin(start + (end - start) * i / n), 0) for i in range(steps)]
    sweep(surface, path, wire, place, turn, closed=whole)


# ------------------------------------------------------------------------------------------------ the house

def scales(place):
    """A pair of scales on a bracket: goods in one pan, a keepsake in the other."""
    with placed(place):
        beam("oak_dark", (0, .55, .10), (0, -.12, .10), .12, .14, edge=.008)
        sweep("iron_forged", [(0, .40, -.45), (0, .16, -.34), (0, 0, -.12), (0, -.05, .04)], .018)
        rod("iron_forged", (0, -.05, .04), (0, -.05, -.18), .014, 10)
        gear("bronze", 20, .013, .03, (0, -.05, -.20), X90, spokes=5, bore=.018)
        tilt = .07
        sweep("brass", [(x, -.10, -.20 + tilt * x + .05 * math.cos(x * 2.4)) for x in (i / 6 * .95 - .95 for i in range(13))], rect(.028, .05), edge=.003)
        for s in (-1, 1):
            top = V((s * .93, -.10, -.20 + tilt * s * .93 - .03))
            foot = top - V((0, 0, .62))
            for a in range(3):
                q = a * 2 * pi / 3 + .4
                rod("brass", top, foot + V((.21 * math.cos(q), .21 * math.sin(q), .02)), .005, 6)
            lathe("brass", [(0, -.05), (.12, -.035), (.22, .015), (.225, .03), (.21, .022), (.11, -.02), (0, -.035)], foot, sides=32)
            if s < 0:
                for x, y, z, w in ((-.06, .03, .02, .13), (.08, -.03, .015, .11), (.0, -.01, .12, .12)):
                    box("oak", (w, w * .8, w * .75), foot + V((x, y, z)), turned(0, 0, x * 7), edge=.006, rounds=1)
            else:
                gear("brass", 16, .013, .03, foot + V((0, 0, .09)), turned(1.25, .1, .3), spokes=5, bore=.02)


def shop_window(way, out, middle, wide=1.15, low=1.05, spring=1.95):
    """A pointed window of small golden panes with a stone sill and an oak frame."""
    plane = wall_at(way, out)
    hole = arch_hole(wide, low, spring, middle, .8)
    plate("glass_gold", hole, .014, turn=plane, edge=0)
    with placed(turn=plane):
        pointed_frame_flat("oak_dark", wide + .24, low, spring, .13, .16, middle, .8)
        for i in range(1, 4):
            x = middle - wide / 2 + wide * i / 4
            box("iron_forged", (.022, spring - low + .30 + .28 * (i == 2), .03), (x, (low + spring) / 2 + .15 + .14 * (i == 2), 0), edge=0)
        for i in range(1, 5):
            box("iron_forged", (wide, .02, .03), (middle, low + (spring - low + .25) * i / 4.2, 0), edge=0)
        box("stone_cut", (wide + .42, .10, .30), (middle, low - .05, .05), edge=.012, rounds=1)


def keepsake_house():
    """6 x 7 x 6 m. Two belts bring goods from the south into a tall timbered house; big scales hang over its front."""
    half, eaves, pitch = 2.30, 3.05, 52
    paving(-2.75, 2.75, -2.60, 2.75, top=.10)
    for x in (-1, 1):
        for y in (-1, 1):
            post(x * half, y * half, .10, eaves, .26, stone=.34)
    for y in (-1, 1):
        tie("oak_dark", (-half - .16, y * half, eaves + .02), (half + .16, y * half, eaves + .02), .24, .26)
        tie("oak_dark", (y * half, -half - .16, eaves - .10), (y * half, half + .16, eaves - .10), .22, .20)
    room = 2 * half - .26
    # The front: a hatch for either belt, and a window with keepsakes between them.
    hatches = [arch_hole(1.02, .72, 1.42, s * 1.5, .75) for s in (-1, 1)]
    show = arch_hole(1.15, 1.05, 1.95, 0, .8)
    filled(room, eaves - .10, wall_at(SOUTH, half), "brick_laid", "oak_dark", posts=1, foot=.55, arch=False, holes=[*hatches, show])
    for s in (-1, 1):
        with placed(turn=wall_at(SOUTH, half)):
            pointed_frame_flat("oak_dark", 1.28, .70, 1.42, .13, .26, s * 1.5, .75)
            box("oak_dark", (.17, eaves - .60, .22), (s * .78, (eaves + .60) / 2, 0), edge=.008, rounds=1)
        belt_in("belt_in_1" if s < 0 else "belt_in_2", s * 1.5, -3.0, .95)
        for i in range(5):                                      # leather strips in the hatch
            x = s * 1.5 - .40 + i * .20
            sweep("leather", [(x, -half - .02 - .012 * (i % 2), 2.12 - .19 * abs(i - 2)), (x, -half - .04, 1.45), (x, -half - .03, 1.12)], rect(.18, .008), edge=0)
    shop_window(SOUTH, half + .02, 0)
    for i, (r, x) in enumerate(((.17, -.34), (.24, .02), (.14, .36))):      # keepsakes in the window
        gear("brass", 14 + 2 * i, r / 8, .035, (x, -half - .11, 1.12 + r), X90, spokes=5, bore=.02)
    # The other walls: brick in arched frames, and a window east and west.
    for way in (EAST, WEST):
        filled(room, eaves - .10, wall_at(way, half), "brick_laid", "oak_dark", posts=3, foot=.55, holes=[show])
        shop_window(way, half + .02, 0)
    filled(room, eaves - .10, wall_at(NORTH, half), "brick_laid", "oak_dark", posts=3, foot=.55)
    # The roof, its ridge from south to north, and boards in both gables with a round light.
    with placed(turn=turned(0, 0, pi / 2)):
        ridge = gable_roof("shingle", 2 * half, 2 * half, eaves + .22, pitch, over=.42, ends=.42, most=9000, wood="oak_dark", seed=6)
        for face in (-1, 1):
            light = [(.42 * math.cos(q * pi / 8), 4.55 + .42 * math.sin(q * pi / 8)) for q in range(16)]
            gable(face * (half + .02), 2 * half, eaves + .22, pitch, face, low=eaves + .14, surface="oak", holes=[light])
            with placed(turn=at((face * (half + .02), 0, 4.55), turned(0, face * pi / 2, 0))):
                lathe("glass_gold", [(0, -.01), (.43, -.01), (.43, .01), (0, .01), (0, -.01)], sides=32)
                ring_("oak_dark", (0, 0, .02), .44, .055, n=40)
                gear("bronze", 26, .030, .03, (0, 0, .05), spokes=8, bore=.03)
    scales((0, -half - .42, 4.02))
    fill_dial(0, -half - .17, 2.52, .40)       # how full the house is
    # A bell turret would be too much; a bronze wheel on the ridge does it.
    lathe("bronze", [(.10, -.10), (.12, 0), (.05, .08), (.035, .34), (0, .36)], (0, -half - .2, ridge + .04), sides=16)
    for s in (-1, 1):
        with placed((s * 1.0, -half - .16, 2.55)):
            beam("iron_forged", (0, .10, 0), (0, -.24, 0), .03, .03, edge=.002)
            lantern((0, -.24, -.02), hang=.12, big=.85)
    crate((-2.35, -2.72 + .32, 0), (.42, .40, .36), .2, seed=4)


# ------------------------------------------------------------------------------------------------ water

def fountain():
    """Water runs from a turning wheel over two bowls into an eight-sided basin."""
    out, inner = 1.62, 1.32
    tube("stone_cut", (0, 0, 0), (0, 0, .12), 1.70, .2, 8, .014)
    for i in range(8):                                          # the wall of the basin, a stone and a half to each side
        a = pi / 4 * i + pi / 8
        side = 2 * out * math.sin(pi / 8)
        with placed((0, 0, 0), turned(0, 0, a)):
            r = out * math.cos(pi / 8)
            for s in (-1, 1):
                box("stone_cut", (side / 2 - .006, .20, .40), (s * side / 4, -r + .13, .32), edge=.012, rounds=1, grain=0)
            o, q, k = r + .05, r - .30, math.tan(pi / 8)      # the coping, mitred at the corners
            plate("stone_cut", [(-o * k + .003, -o), (o * k - .003, -o), (q * k - .003, -q), (-q * k + .003, -q)], .10, (0, 0, .56), edge=.018, rounds=2, grain=0)
            box("stone_cut", (.70, .04, .20), (0, -r + .02, .31), edge=.012, rounds=1, grain=0)
        b = pi / 4 * i
        box("stone_cut", (.20, .26, .40), ((out - .05) * math.cos(b), (out - .05) * math.sin(b), .31), turned(0, 0, b), edge=.02, rounds=1)
    lathe("liquid", [(0, .49), (inner + .1, .49), (inner + .1, .485), (0, .485)], sides=48)
    lathe("stone_cut", [(.42, .10), (.42, .30), (.34, .36), (.20, .44), (.17, .60), (.21, .70), (.17, .80), (.15, 1.02), (.30, 1.14), (.62, 1.22), (.86, 1.36),
                        (.90, 1.44), (.84, 1.46), (.60, 1.36), (.10, 1.32)], sides=48)
    lathe("liquid", [(0, 1.425), (.80, 1.425), (.80, 1.42), (0, 1.42)], sides=40)
    lathe("stone_cut", [(.18, 1.32), (.16, 1.44), (.10, 1.54), (.09, 1.80), (.13, 1.86), (.10, 1.92), (.20, 2.00), (.40, 2.06), (.52, 2.15), (.54, 2.20), (.49, 2.21), (.34, 2.13), (.05, 2.10)], sides=40)
    lathe("liquid", [(0, 2.185), (.47, 2.185), (.47, 2.18), (0, 2.18)], sides=32)
    lathe("bronze", [(.10, 2.10), (.12, 2.20), (.05, 2.30), (.045, 2.62), (.07, 2.66), (.04, 2.72), (.03, 3.10), (.055, 3.14), (.03, 3.20), (0, 3.26)], sides=24)
    gear("bronze", 24, .030, .05, (0, 0, 2.80), spokes=6, bore=.045)
    gear("bronze", 12, .030, .05, (0, 0, 3.02), spokes=4, bore=.035)
    for i in range(6):                                          # from the wheel into the upper bowl
        a = 2 * pi * i / 6 + .2
        stream(a, ((.36, 2.76), (.42, 2.70), (.44, 2.48), (.43, 2.19)), .012)
    for i in range(8):                                          # over the lips of the bowls
        a = 2 * pi * i / 8
        stream(a, ((.50, 2.20), (.57, 2.18), (.63, 1.98), (.66, 1.43)), .014)
        stream(a + pi / 8, ((.86, 1.45), (.93, 1.42), (1.0, 1.15), (1.03, .49)), .017)
    for i in range(4):                                          # bronze heads on the lower bowl
        a = pi / 2 * i + pi / 4
        drop("bronze", (.88 * math.cos(a), .88 * math.sin(a), 1.44), .05)


def stream(a, line, r):
    """A thread of water. line: distance from the middle and height."""
    points = bent([(q * math.cos(a), q * math.sin(a), z) for q, z in line], .06, 4)
    sweep("liquid", points, circle(r, 6))


# ------------------------------------------------------------------------------------------------ the street clock

def street_clock():
    """4.2 m: four faces on a cast post, a lantern of gold glass on top."""
    lathe("stone_cut", [(0, 0), (.56, 0), (.56, .12), (.46, .16), (.44, .34), (.36, .40), (0, .40)], sides=8, edge=.012)
    lathe("iron_cast", [(.30, .38), (.30, .46), (.24, .52), (.20, .74), (.23, .80), (.17, .88), (.13, 1.02)], sides=8, edge=.006)
    lathe("iron_cast", [(.115, 1.00), (.095, 2.40), (.13, 2.46), (.15, 2.52), (.10, 2.58), (.10, 2.70)], sides=12)
    for i in range(8):                                          # ribs up the post
        a = 2 * pi * i / 8
        rod("iron_cast", (.115 * math.cos(a), .115 * math.sin(a), 1.02), (.097 * math.cos(a), .097 * math.sin(a), 2.40), .014, 8)
    for z in (1.04, 1.70, 2.36):
        lathe("bronze", [(.11, -.03), (.145, -.02), (.145, .02), (.11, .03)], (0, 0, z), sides=24)
    for i in range(4):                                          # leaves of iron that carry the case
        with placed(turn=turned(0, 0, pi / 2 * i)):
            sweep("iron_forged", bent([(.10, 0, 2.20), (.24, 0, 2.28), (.34, 0, 2.48), (.33, 0, 2.66)], .08, 5), rect(.03, .014), edge=.002)
            sweep("iron_forged", [(.24 + .05 * math.cos(q), 0, 2.20 + .05 * math.sin(q)) for q in (i_ * pi / 7 for i_ in range(12))], circle(.009, 6))
    low, high, w = 2.68, 3.40, .36
    box("oak_dark", (2 * w - .04, 2 * w - .04, high - low), (0, 0, (low + high) / 2), edge=.01)
    for z in (low, high):
        box("iron_cast", (2 * w + .10, 2 * w + .10, .07), (0, 0, z), edge=.014, rounds=2)
    for sx in (-1, 1):
        for sy in (-1, 1):
            rod("bronze", (sx * w, sy * w, low), (sx * w, sy * w, high), .032, 12)
            lathe("bronze", [(.04, 0), (.05, .03), (.02, .08), (0, .16)], (sx * w, sy * w, high + .03), sides=12)
    for i in range(4):
        with placed(turn=wall_at(pi / 2 * i, w - .02, (low + high) / 2)):
            lathe("enamel_white", [(0, 0), (.285, 0), (.285, .02), (0, .02)], sides=48)
            ring_("brass", (0, 0, .02), .295, .022, n=48)
            for h in range(12):
                q = 2 * pi * h / 12
                box("iron_forged", (.014 + .012 * (h % 3 == 0), .055, .006), (.235 * math.sin(q), .235 * math.cos(q), .023), turned(0, 0, -q), edge=0)
            for q, long, wide in ((-.95, .135, .026), (1.05, .20, .018)):
                plate("iron_forged", [(-wide / 2, -.03), (wide / 2, -.03), (wide, long * .55), (0, long), (-wide, long * .55)], .006, (0, 0, .032 + .008 * (long > .15)), turned(0, 0, -q), edge=0)
            lathe("brass", [(0, .05), (.02, .046), (.02, .02)], sides=12)
    roof = [(.44, 3.43), (.40, 3.46), (.24, 3.58), (.17, 3.70), (.16, 3.76)]
    lathe("copper_old", [(r * math.sqrt(2) * .82, z) for r, z in roof], sides=4, start=pi / 4, end=pi / 4 + 2 * pi, edge=.004)
    lathe("glass_gold", [(.12, 3.74), (.13, 3.96), (.10, 3.98)], sides=8)
    for i in range(8):
        a = 2 * pi * i / 8
        rod("bronze", (.125 * math.cos(a), .125 * math.sin(a), 3.74), (.135 * math.cos(a), .135 * math.sin(a), 3.97), .008, 6)
    lathe("copper_old", [(.18, 3.96), (.15, 4.0), (.05, 4.08), (.02, 4.12), (.03, 4.15), (0, 4.20)], sides=8)


# ------------------------------------------------------------------------------------------------ the statue

def robe(surface, rows, folds, place, deep=.8, steps=88, seed=2):
    """Cloth that falls in folds. rows: (height, radius, depth of the folds, how far it leans to the south)."""
    d = random.Random(seed)
    shift = [d.uniform(0, 2 * pi) for _ in range(3)]
    points, faces = [], []
    for z, r, fold, lean in rows:
        for i in range(steps):
            a = 2 * pi * i / steps
            wave = math.sin(folds * a + shift[0]) * .6 + math.sin((folds + 3) * a + shift[1] + z) * .4
            q = r + fold * wave
            points.append((q * math.cos(a), q * math.sin(a) * deep - lean, z))
    n = len(rows)
    for k in range(n - 1):
        for i in range(steps):
            j = (i + 1) % steps
            faces.append((k * steps + i, k * steps + j, (k + 1) * steps + j, (k + 1) * steps + i))
    faces.append(tuple(range(steps))[::-1])
    faces.append(tuple(range((n - 1) * steps, n * steps)))
    finish(raw(points, faces), surface, at(place), 0)


def founders_statue():
    """4.8 m: somebody in a long coat on a stepped stone, a hammer lowered in one hand and a wheel held up in the other."""
    for w, z0, z1 in ((2.50, 0, .20), (2.06, .20, .40)):
        for s in (-1, 1):
            for t in (-1, 1):
                box("stone_cut", (w / 2 - .005, w / 2 - .005, z1 - z0), (s * w / 4, t * w / 4, (z0 + z1) / 2), edge=.018, rounds=1, grain=0)
    lathe("stone_cut", [(.0, .40), (1.12, .40), (1.12, .50), (1.02, .56), (.94, .60), (.94, 1.72), (1.0, 1.76), (1.10, 1.84), (1.10, 1.92), (.98, 1.96), (0, 1.96)], sides=4, start=pi / 4, end=pi / 4 + 2 * pi, edge=.014)
    for i in range(4):                                          # panels: a plaque in front, wheels on the other sides
        with placed(turn=wall_at(pi / 2 * i, .665, 0)):
            plate("bronze", arch_hole(.86, .74, 1.22, 0, .85), .03, edge=.008)
            if i:
                gear("brass", 24, .022, .03, (0, 1.10, .03), spokes=6, bore=.03)
            else:
                for k, wide in enumerate((.42, .60, .52, .58, .34)):
                    box("brass", (wide, .030, .012), (0, 1.26 - k * .095, .02), edge=.003)
    m, z = "marble", 1.96
    box(m, (.98, .84, .10), (0, 0, z + .05), edge=.02, rounds=2)
    z += .10
    for s in (-1, 1):                                           # boots
        with placed((s * .15, -.20 - .06 * (s > 0), z)):
            lathe(m, [(0, 0), (.09, 0), (.10, .06), (.075, .15), (.07, .30)], (0, .08, 0), sides=20)
            sweep(m, [(0, .08, .055), (0, -.03, .055), (0, -.12, .045), (0, -.17, .035)], .058, round_=6)
    robe(m, [(.10, .40, .045, -.05), (.14, .41, .045, -.05), (.45, .36, .038, -.02), (.80, .30, .026, 0), (1.02, .245, .014, 0), (1.08, .235, .006, 0)], 11, (0, 0, z))
    lathe(m, [(.245, 1.03), (.262, 1.05), (.262, 1.12), (.245, 1.14)], (0, 0, z), turned(), sides=40)
    robe(m, [(1.10, .235, .008, 0), (1.30, .265, .010, .01), (1.48, .29, .010, .01), (1.60, .27, .006, 0), (1.68, .17, .002, 0), (1.72, .10, 0, 0)], 7, (0, 0, z), .72)
    # a cloak down the back, from the shoulders to the heels
    points, faces, wide, tall = [], [], 25, 12
    for k in range(tall + 1):
        f = k / tall
        for i in range(wide):
            u = i / (wide - 1) * 2 - 1
            a = pi / 2 - u * (1.25 + .25 * f)
            r = .31 + .19 * f ** 1.3 + .035 * f * math.sin(9 * u + 1.5 * f)
            points.append((r * math.cos(a) * 1.02, r * math.sin(a) * .86 + .02, z + 1.62 - 1.50 * f))
    for k in range(tall):
        for i in range(wide - 1):
            p = k * wide + i
            faces += [(p, p + 1, p + wide + 1, p + wide)]
    back = [tuple(V(p) * 1) for p in points]
    inner = [(x * .95, y * .95, h) for x, y, h in points]
    n = len(points)
    faces += [tuple(n + q for q in f[::-1]) for f in faces]
    rim = [k * wide for k in range(tall + 1)] + [tall * wide + i for i in range(1, wide)] + [k * wide + wide - 1 for k in range(tall - 1, -1, -1)] + list(range(wide - 2, 0, -1))
    faces += [(a, b, n + b, n + a) for a, b in zip(rim, rim[1:] + rim[:1])]
    finish(raw(back + inner, faces), m, None, 0)
    sweep(m, [(.23 * math.sin(q), -.19 * math.cos(q) + .01, z + 1.60 + .05 * math.cos(q) ** 2) for q in (2 * pi * i / 28 for i in range(28))], .038, closed=True)
    # the head, with a beard and a flat cap
    head = V((0, -.03, z + 1.90))
    lathe(m, [(.075, -.22), (.07, -.10), (.08, 0)], head, sides=20)
    with placed(head):
        n = 14
        lathe(m, [(.118 * math.sin(pi * i / n) ** .85, -.15 * math.cos(pi * i / n)) for i in range(n + 1)], sides=28)
        plate(m, [(-.016, -.03), (.016, -.03), (.010, .045), (-.010, .045)], .05, (0, -.125, .0), X90, edge=.008, rounds=2)
        for s in (-1, 1):
            sweep(m, [(s * .085, -.075, .042), (s * .05, -.112, .056), (s * .018, -.120, .046)], .012)
            lathe(m, [(0, -.022), (.022, 0), (0, .022)], (s * .042, -.103, .022), sides=10)
            lathe(m, [(0, -.03), (.02, 0), (0, .035)], (s * .118, 0, .0), sides=10)
        for i in range(9):
            q = (i - 4) / 4
            sweep(m, [(q * .09, -.075 + .03 * abs(q), -.045), (q * .085, -.120 + .04 * abs(q), -.11), (q * .045, -.125 + .02 * abs(q), -.19 - .05 * (1 - abs(q)))], .024)
        lathe(m, [(.122, .040), (.135, .055), (.132, .075), (.165, .10), (.17, .125), (.12, .155), (0, .165)], (0, .008, 0), turned(-.10), sides=32)
    # the arms: one up with a brass wheel, one down on a hammer
    sweep(m, bent([(.22, -.02, z + 1.55), (.42, -.08, z + 1.48), (.50, -.20, z + 1.74), (.47, -.24, z + 1.98)], .10, 6), circle(.078, 18), round_=0)
    lathe(m, [(.080, -.03), (.10, 0), (.095, .06), (.07, .08)], (.475, -.235, z + 1.90), sides=20)
    drop(m, (.465, -.245, z + 2.06), .062)
    gear("brass", 22, .024, .045, (.46, -.25, z + 2.38), turned(pi / 2, 0, .15), spokes=6, bore=.03)
    sweep(m, bent([(-.22, -.02, z + 1.55), (-.38, -.02, z + 1.30), (-.40, -.16, z + 1.08), (-.36, -.32, z + 1.02)], .10, 6), circle(.076, 18), round_=0)
    drop(m, (-.355, -.36, z + 1.02), .062)
    rod("bronze", (-.355, -.36, z + 1.16), (-.355, -.36, z + .16), .022, 12)
    box("bronze", (.30, .13, .15), (-.355, -.36, z + .10), edge=.014, rounds=2)


# ------------------------------------------------------------------------------------------------ the orrery

def great_orrery():
    """5.2 m wide, 5.6 m high: sun, moon and planets on arms of brass over a round floor, inside two great rings."""
    for r, z0, z1 in ((2.52, 0, .16), (2.18, .16, .32)):
        for i in range(16):
            a, b = 2 * pi * i / 16, 2 * pi * (i + 1) / 16
            line = [(r * math.cos(a + .003), r * math.sin(a + .003)), (r * math.cos((a + b) / 2), r * math.sin((a + b) / 2)), (r * math.cos(b - .003), r * math.sin(b - .003)), (.5 * math.cos(b), .5 * math.sin(b)), (.5 * math.cos(a), .5 * math.sin(a))]
            plate("stone_cut", line, z1 - z0, (0, 0, (z0 + z1) / 2), edge=.014, rounds=1, grain=0)
    tube("enamel_blue", (0, 0, .30), (0, 0, .335), 1.90, 1.40, 96, .002)          # a blue band with the twelve signs
    for r in (1.38, 1.92):
        ring_("brass", (0, 0, .335), r, .018, n=96)
    for i in range(12):
        a = 2 * pi * i / 12
        star([.10, .13, .115][i % 3], [4, 5, 6][i % 3], (1.65 * math.cos(a), 1.65 * math.sin(a), .345), a)
        box("brass", (.48, .018, .012), (1.65 * math.cos(a + pi / 12), 1.65 * math.sin(a + pi / 12), .342), turned(0, 0, a + pi / 12), edge=0)
    # the foot, with the wheels that would drive it
    lathe("bronze", [(.62, .32), (.62, .40), (.54, .46), (.36, .52), (.26, .66), (.22, .90), (.27, .96), (.20, 1.04), (.13, 1.20), (.11, 1.9)], sides=48)
    for i in range(3):
        with placed(turn=turned(0, 0, 2 * pi * i / 3 + pi / 6)):
            sweep("bronze", bent([(.20, 0, 1.10), (.62, 0, 1.0), (.92, 0, .60), (1.18, 0, .36)], .20, 7), rect(.08, .10), edge=.008)
            drop("bronze", (1.18, 0, .40), .085)
    heights = (1.36, 1.52, 1.68, 1.84, 2.0)
    for k, z in enumerate(heights):
        gear("brass", 40 - 6 * k, .024, .045, (0, 0, z), spokes=6, bore=.09, phase=k * .3)
    with placed((.62, .20, 0)):                                 # a lay shaft whose wheels mesh with them
        rod("steel", (0, 0, 1.12), (0, 0, 2.16), .028, 12)
        reach_ = math.hypot(.62, .20)
        for k, z in enumerate(heights):
            teeth = round(2 * reach_ / .024) - (40 - 6 * k)
            gear("bronze", teeth, .024, .04, (0, 0, z), spokes=5, bore=.028)
    rod("steel", (0, 0, 1.9), (0, 0, 3.02), .035, 16)
    drop("gold", (0, 0, 3.12), .36)                             # the sun and its rays
    for i in range(16):
        a = 2 * pi * i / 16
        for tilt in (0,):
            u = V((math.cos(a), math.sin(a), 0))
            long = .62 if i % 2 else .52
            lathe("gold", [(.045, 0), (.030, (long - .33) * .5), (0, long - .33)], V((0, 0, 3.12)) + u * .34, turned(0, pi / 2, a) if tilt == 0 else None, sides=6)
    worlds = (("copper", .85, .085, 2.35, .5, 0), ("enamel_white", 1.10, .115, 2.50, 2.7, 0), ("enamel_blue", 1.40, .13, 2.62, 4.6, 1),
              ("copper_old", 1.68, .10, 2.74, 1.5, 0), ("marble", 1.98, .22, 2.86, 3.5, 2))
    for k, (surface, r, size, z, a, more) in enumerate(worlds):
        with placed(turn=turned(0, 0, a)):
            tube("brass", (0, 0, z - .30), (0, 0, z - .24), .09, .036, 24)
            sweep("brass", bent([(.08, 0, z - .27), (r * .72, 0, z - .27), (r, 0, z - .16), (r, 0, 3.12 - size)], .10, 6), circle(.020, 10), round_=0)
            sweep("brass", [(-.08, 0, z - .27), (-.42, 0, z - .27)], .020)
            drop("bronze", (-.46, 0, z - .27), .07)             # the counterweight
            drop(surface, (r, 0, 3.12), size)
            lathe("brass", [(.018, -size - .05), (.045, -size - .02), (.03, -size + .01)], (r, 0, 3.12), sides=12)
            if more == 1:                                       # the moon
                sweep("brass", [(r, 0, 3.12 - size - .02), (r + .20, 0, 3.12 - size), (r + .25, 0, 3.06)], .008)
                drop("enamel_white", (r + .25, 0, 3.12), .045)
            if more == 2:                                       # a world with a ring
                with placed((r, 0, 3.12), turned(.42, .15, 0)):
                    tube("gold", (0, 0, -.006), (0, 0, .006), .38, .27, 64, .001)
    # two great rings that cross, with a scale on one
    middle = (0, 0, 3.10)
    for turn, r, w in ((turned(pi / 2, 0, .35), 2.42, .11), (turned(.41, 0, .35), 2.30, .09)):
        with placed(middle, turn):
            tube("bronze", (0, 0, -w / 2), (0, 0, w / 2), r + .035, r - .035, 128, .006)
            for i in range(72):
                a = 2 * pi * i / 72
                long = w * (.9 if i % 6 == 0 else .5)
                box("brass", (.008, .012, long), ((r + .038) * math.cos(a), (r + .038) * math.sin(a), 0), turned(0, 0, a), edge=0)
    with placed((0, 0, 0), turned(0, 0, .35)):                  # what holds the upright ring
        for s in (-1, 1):
            sweep("bronze", bent([(s * 2.0, 0, .32), (s * 2.12, 0, .80), (s * 1.92, 0, 1.45), (s * 2.02, 0, 1.78)], .16, 6), rect(.10, .08), edge=.008)
            lathe("bronze", [(.15, .32), (.15, .38), (.08, .44), (.06, .50)], (s * 2.0, 0, 0), sides=20)
    lathe("gold", [(.05, 0), (.07, .03), (.02, .08), (0, .06 + .06)], (0, 0, 3.10 + 2.455), sides=16)


def star(r, rays, place, turn):
    line = [((r if k % 2 == 0 else r * .42) * math.cos(pi * k / rays), (r if k % 2 == 0 else r * .42) * math.sin(pi * k / rays)) for k in range(2 * rays)]
    plate("gold", line, .014, place, turned(0, 0, turn), edge=.002)
