"""Walls and roofs that make a room light, airy or quiet, see docs/plan/HALLS.md. Metres, x east, y north, z up.

They belong to the walls and roofs beside them: the same posts, plinths and great pointed arch, and what is different is
what the arch holds: oiled linen laced to a lattice, louvres on a tilting bar, bricks with every other one left out, glass
in lead. What is open is really open, so light and smoke go through.
"""
import math

import kit
from building import roofs, walls
from building.roofs import R2, RAFTERS, bezier, brace, closing, courses, frame, mesh, peg, prism as timber, slope, trusses
from building.walls import (BOARD, BRACE, BRICK, CORE, FRAME, RAIL, anchor, arch_of_stones, ashlar, boards, both, cog, cornice, curve,
                            nails, pegs, plinth, prism, quad, quoins, rect, run_of_stones, timber_frame)
from kit import V, X90, at, pi, turned

# The great arch of the timber walls: curve(3.72, 1.02, .8, .15).
ROUND, OUT, SPRING = 3.72 * .8, 3.72 * .3, 1.02


def under_arch(x, by=0.0):
    """Height of the outer line of the great arch over x, or `by` metres inside of it."""
    return SPRING + math.sqrt(max(0.0, (ROUND - by) ** 2 - (abs(x) + OUT) ** 2))


def within_arch(z, by=0.0):
    """Half the width of that arch at the height z."""
    return math.sqrt(max(0.0, (ROUND - by) ** 2 - max(0.0, z - SPRING) ** 2)) - OUT


def spandrels(front=BOARD, wide=.265):
    """Upright boards between the great arch and the frame. Their feet lie behind the arch."""
    d, n = kit.dice(), round(3.72 / wide)
    step = 3.72 / n
    for side in (-1, 1):
        for i in range(n):
            a, b = -1.86 + i * step, -1.86 + (i + 1) * step
            foot = [(b + (a - b) * k / 4, max(1.16, under_arch(b + (a - b) * k / 4, .07))) for k in range(5)]
            prism("oak", [*foot, (a, 3.80), (b, 3.80)], side, .022, front + d.uniform(-.004, .002), .012, 2, foot=front - .016)


def timber_around(second=False):
    """All of a timber wall but what its arch holds."""
    timber_frame()
    both("oak_dark", rect(-1.86, 1.86, 1.02, 1.16), RAIL, .014)
    boards(-1.86, 1.86, .22, 1.02, .2 if second else .31, flat=second)
    spandrels()
    walls._great_arch()
    walls._corner_irons()
    cog("iron_forged", 0, 3.52, .13, 8, FRAME + .006, CORE, .004)
    pegs([(s * 1.93, z) for s in (-1, 1) for z in (.11, 1.09, 3.90)] + [(x, z) for x in (-1.72, -.09, .09, 1.72) for z in (3.90, .11)])


# ------------------------------------------------------------------------------------------------ oiled linen

def _cloth(x0, x1, z0, z1, belly, n=5):
    """A piece of cloth that stands a little full, seen from both sides."""
    points = [(x0 + (x1 - x0) * i / n, belly * math.sin(pi * i / n) * math.sin(pi * k / n), z0 + (z1 - z0) * k / n)
              for k in range(n + 1) for i in range(n + 1)]
    faces = [(k * (n + 1) + i, k * (n + 1) + i + 1, (k + 1) * (n + 1) + i + 1, (k + 1) * (n + 1) + i) for k in range(n) for i in range(n)]
    for side in (-1, 1):
        kit.finish(kit.raw([(x, y + side * .003, z) for x, y, z in points], faces if side < 0 else [f[::-1] for f in faces]), "linen_oiled", None, 0, grain=2)


def linen_window():
    timber_around()
    d = kit.dice()
    for x in (-.62, .62):
        both("oak_dark", rect(x - .055, x + .055, .22, 1.02), RAIL - .004, .012)
    ups, levels = (-1.24, -.62, 0, .62, 1.24), (1.16, 1.80, 2.44, 3.08, 3.72)
    for x in ups:
        both("oak_dark", rect(x - .035, x + .035, 1.16, under_arch(x, .07)), .070, .010)
    for z in levels[1:4]:
        wide = within_arch(z + .03, .07)
        both("oak_dark", rect(-wide, wide, z - .03, z + .03), .062, .010)
    lines = (-1.80, *ups, 1.80)
    for a, b in zip(lines, lines[1:]):
        for low, high in zip(levels, levels[1:]):
            if min(abs(a), abs(b)) < within_arch(low, .15):
                _cloth(a, b, low, high, d.choice((-1, 1)) * d.uniform(.010, .017))
    # The cloth is laced round the uprights.
    for x in ups:
        z = 1.23
        while z < under_arch(x, .21) - .06:
            if all(abs(z + .02 - one) > .055 for one in levels[1:4]):
                for side in (-1, 1):
                    kit.rod("rope", (x - .046, side * .060, z), (x - .030, side * .0745, z + .006), .0065, 5, edge=0)
                    kit.rod("rope", (x - .032, side * .0745, z + .005), (x + .032, side * .0745, z + .035), .0065, 5, edge=0)
                    kit.rod("rope", (x + .030, side * .0745, z + .034), (x + .046, side * .060, z + .040), .0065, 5, edge=0)
            z += .105


# ------------------------------------------------------------------------------------------------ louvres

def slatted_wall():
    timber_around(True)
    d = kit.dice()
    for s in (-1, 1):       # knees in the lower field, as in the second timber wall
        for x in (-.93, .93):
            both("oak_dark", [(x + s * .06, .22), (x + s * .20, .22), (x + s * .80, 1.02), (x + s * .66, 1.02)], RAIL - .008, .012, grain=2)
    for x in (-.93, .93):
        both("oak_dark", rect(x - .05, x + .05, 1.16, under_arch(x, .07)), RAIL - .004, .012)
    z, bar = 1.235, .078
    while z < 3.56:
        wide = within_arch(z + .05, .05)
        tilt = .72 + d.uniform(-.03, .03)
        kit.box("oak_dark" if d.random() < .3 else "oak", (2 * wide, .158, .020), (0, 0, z), turned(tilt, 0, 0), edge=.004, grain=0, rounds=1)
        if wide > .12:      # the eye that ties it to the bar
            kit.box("iron_forged", (.022, .030, .012), (0, .066, z + .048), edge=0)
        z += .125
    # All of them hang on one bar; a pull closes them.
    kit.box("oak_dark", (.046, .018, 2.10), (0, bar + .006, 2.32), edge=.004, grain=2, rounds=1)
    for z in (1.46, 2.32, 3.18):
        kit.box("iron_forged", (.056, .006, .030), (0, bar + .016, z), edge=0)
    ring = [(.052 * math.cos(2 * pi * i / 12), bar + .010, 1.225 + .052 * math.sin(2 * pi * i / 12)) for i in range(12)]
    kit.sweep("iron_forged", ring, [(-.007, -.007), (.007, -.007), (.007, .007), (-.007, .007)], closed=True)


# ------------------------------------------------------------------------------------------------ brick with gaps

def brick_lattice():
    wide, spring, sharp, band, foot = 3.20, 1.27, .86, .22, .42
    walls.stone_frame()
    r = wide * sharp
    c = r - wide / 2
    top = [(c - r * math.cos(a), spring + r * math.sin(a)) for a in [math.acos(c / r) * i / 14 for i in range(15)]]
    for s in (-1, 1):       # the full brickwork round the arch
        line = [(s * 1.82, .42), *((s * -x, z) for x, z in [(-wide / 2, foot), *top]), (0, 3.74), (s * 1.82, 3.74)]
        for side in (-1, 1):
            quad("brick_laid", line, side, BRICK)
    arch_of_stones(0, wide, spring, sharp, band, foot, back=0)
    for a, b in ((-1.38, 0), (0, 1.38)):
        ashlar(a, b, .42, .60, .082, .020)
    cog("iron_forged", 0, 3.62, .11, 8, .094, .08, .004)
    d = kit.dice()
    long, step, high, row = .30, .44, .104, .116
    for i in range(26):
        z = .60 + row * i
        half = wide / 2 - band if z < spring else math.sqrt(max(0, (r - band) ** 2 - (z - spring) ** 2)) - c
        for k in range(-4, 5):
            x = k * step + (step / 2 if i % 2 else 0)
            if abs(x) - long / 2 > half - .01 or half < .05:
                continue
            kit.box("brick_fire", (long + d.uniform(-.006, .004), .116 + d.uniform(-.006, .004), high), (x + d.uniform(-.003, .003), d.uniform(-.003, .003), z + high / 2 + .010),
                    turned(0, 0, d.uniform(-.012, .012)), edge=.006, rounds=1, grain=0)
            for s in (-1, 1):       # the mortar it lies in
                if abs(x + s * step / 4) < half:
                    kit.box("lime", (.088, .100, .014), (x + s * step / 4, 0, z + .005), edge=0)


# ------------------------------------------------------------------------------------------------ two walls with sawdust between

def filled_wall():
    deep, skin = .190, .148
    for s in (-1, 1):
        a, b = sorted((s * 2.0, s * 1.86))
        both("oak_dark", rect(a, b, 0, 4.0), deep, .018)
    both("oak_dark", rect(-1.86, 1.86, 3.80, 4.0), deep - .002, .020)
    both("oak_dark", rect(-1.86, 1.86, 0, .22), deep - .002, .026)
    both("oak_dark", rect(-1.86, 1.86, 1.02, 1.16), deep - .010, .016)
    boards(-1.86, 1.86, .22, 1.02, .2, flat=True, front=skin)
    boards(-1.86, 1.86, 1.16, 3.80, .31, front=skin)
    joints = [-1.86 + 3.72 * i / 12 for i in range(1, 12)]
    for x in joints:        # no gap is left open: a strip over every joint
        both("oak_dark", rect(x - .030, x + .030, 1.16, 3.80), skin + .020, .008)
    for x in (-.93, 0, .93):
        both("oak_dark", rect(x - .05, x + .05, .22, 1.02), deep - .016, .012)
    for side in curve(3.72, 1.02, .8, .15, 10, foot=.22):
        both("oak_dark", side, deep - .004, .018, grain=2)
    # Iron ties go through and hold the two walls together against what presses between them.
    middles = [(a + b) / 2 for a, b in zip([-1.86, *joints], [*joints, 1.86])]
    for x in (middles[3], middles[8]):
        for z in (1.72, 2.60):
            anchor(x, z, .10, skin)
    anchor(middles[5] + .155, 2.16, .13, skin + .020)
    # The holes the sawdust went in through, under the plate, and those it is let out by, with their bungs.
    for x, z in [(s * m, 3.60) for s in (-1, 1) for m in (.775, 1.085, 1.395, 1.705)] + [(s * x, .36) for s in (-1, 1) for x in (.465, 1.395)]:
        for side in (-1, 1):
            kit._repeat("bung", lambda: kit.lathe("oak_dark", [(.062, 0), (.062, .010), (.050, .014), (.040, .034), (.030, .040), (0, .041)], sides=14),
                        kit.at((x, side * (skin - .003), z), kit.towards((0, side, 0), kit.dice().random())))
    for s in (-1, 1):
        line = [(s * 1.97, 3.93), (s * 1.62, 3.93), (s * 1.62, 3.87), (s * 1.91, 3.87), (s * 1.91, 3.58), (s * 1.97, 3.58)]
        both("iron_forged", line, deep + .004, .002, deep - .006)
        nails([(s * 1.66, 3.90), (s * 1.94, 3.90), (s * 1.94, 3.63)], deep + .003)
    pegs([(s * 1.93, z) for s in (-1, 1) for z in (.11, 1.09)] + [(x, z) for x in (-1.72, -.09, .09, 1.72) for z in (3.90, .11)], deep)


# ------------------------------------------------------------------------------------------------ glass in lead

def _pane(x0, x1, z0, z1, across, up):
    points = [(x0 + (x1 - x0) * i / across, z0 + (z1 - z0) * k / up) for k in range(up + 1) for i in range(across + 1)]
    w = across + 1
    faces = [(k * w + i, k * w + i + 1, (k + 1) * w + i + 1, (k + 1) * w + i) for k in range(up) for i in range(across)]
    for side in (-1, 1):
        thing = kit.finish(kit.raw([(x, side * .003, z) for x, z in points], faces if side < 0 else [f[::-1] for f in faces]), "glass_clear", None, 0, grain=2)
        thing["coarse"] = True


def _leads(x0, x1, z0, z1, dx, dz):
    """The net of lead that holds small panes: slanting lines both ways, cut where the light ends."""
    lean, high = dz / dx, z1 - z0
    count = round((x1 - x0) / dx)
    for i in range(-count, int(high / dz) + 1):
        for way in (1, -1):
            a, b = (x0, x1) if way > 0 else (x1, x0)
            low = z0 + i * dz
            t0, t1 = max(0.0, (z0 - low) / (lean * (x1 - x0))), min(1.0, (z1 - low) / (lean * (x1 - x0)))
            if t1 - t0 > .02:
                ends = [(a + (b - a) * t, 0, low + lean * (x1 - x0) * t) for t in (t0, t1)]
                thing = kit.rod("lead", *ends, .0085, 4, edge=0)
                thing["coarse"] = True


def leaded_window():
    plinth()
    quoins(.42, 3.74, 8)
    cornice()
    foot, head, edge = .74, 3.74, 1.60
    for a, b in ((-1.82, 0), (0, 1.82)):
        for side in (-1, 1):
            quad("brick_laid", rect(a, b, .42, foot - .12), side, BRICK)
    run_of_stones((-1.72, -.62, .62, 1.72), foot - .13, foot, .097, .026)
    for s in (-1, 1):       # the jambs
        a, b = sorted((s * edge, s * 1.82))
        for i in range(4):
            both("stone_cut", rect(a, b, foot + .75 * i, foot + .75 * (i + 1)), .074, .014)
    bar = .10
    light = (2 * edge - 3 * bar) / 4
    middles = [-edge + light / 2 + i * (light + bar) for i in range(4)]
    for m in middles[:-1]:
        x = m + (light + bar) / 2
        for i in range(3):
            both("stone_cut", rect(x - bar / 2, x + bar / 2, foot + i, foot + i + 1), .070 if x else .080, .018)
    for m in middles:
        for side in curve(light + .012, 2.52, 1.0, .060, 7):
            both("stone_cut", walls.shifted(side, m), .058, .014, grain=2)
        # A ring stands on every point and carries the cornice.
        kit.lathe("stone_cut", [(.150, -.044), (.160, -.054), (.200, -.054), (.210, -.044), (.210, .044), (.200, .054), (.160, .054), (.150, .044), (.150, -.044)],
                  (m, 0, 3.535), X90, sides=24)
        x0, x1 = m - light / 2, m + light / 2
        _pane(x0, x1, foot, head, 2, 9)
        _leads(x0, x1, foot, head, light / 4, .25)
        for z in (1.36, 1.98):      # iron bars keep the wind from pressing it in
            for side in (-1, 1):
                kit.box("iron_forged", (light, .012, .020), (m, side * .016, z), edge=0)


# ------------------------------------------------------------------------------------------------ the roofs

CAP_LOW, CAP_TOP, CAP_OUT = 1.50, 2.085, 1.02       # of the cap over the smoke ridge: eave and ridge, and how far out it reaches


def smoke_ridge():
    """The top of a shingle roof that stops short of its ridge. A little roof on legs stands over the gap, with louvres
    under its eaves: smoke and heat go out, rain does not come in."""
    roofs._keep_size()
    import random
    d = random.Random(11)
    rise = 4 / 3
    pitch = math.atan2(CAP_TOP - CAP_LOW, CAP_OUT)
    long = math.hypot(CAP_TOP - CAP_LOW, CAP_OUT)
    eave = at((0, -CAP_OUT, CAP_LOW), turned(pitch))
    for turn in (0, pi):
        with kit.placed(turn=turned(0, 0, turn)):
            courses(rise, False, d)
            closing(rise, False)
            frame(rise)
            y, z = -2 + rise, rise + .06      # where the covering ends
            timber("oak_dark", -2, 2, [(y - .035, z - .13), (y + .035, z - .13), (y + .035, z + .075), (y - .035, z + .045)], .008)
            for x0, x1 in RAFTERS:            # the legs, on the rafters below
                a, b = x0 + (.012 if x0 > -2 else 0), x1 - (.012 if x1 < 2 else 0)
                timber("oak_dark", a, b, [(y + .036, z - .24), (y + .125, z - .24), (y + .125, z + .335), (y + .036, z + .285)], .008)
            for i in range(2):                # louvres between them
                for (_, a), (b, _) in zip(RAFTERS, RAFTERS[1:]):
                    kit.box("oak", (b - a - .012 + .03, .150, .018), ((a + b) / 2, y + .078, z + .125 + .105 * i), turned(.70), edge=.003, grain=0, rounds=1)
        with _onto(turned(0, 0, turn) @ eave @ slope().inverted()):
            courses(long / R2, False, d)
            closing(long / R2, False)
            for x0, x1 in RAFTERS:
                timber("oak_dark", x0, x1, [(.05, -.095), (long, -.095), (long, -.013), (.0, -.013)], .008, slope())
        # The end boards of the cap.
        for x, way in ((-2, -1), (2, 1)):
            points = [V((x, y, z)) for y, z in ((0, .012), (long, .012), (long, -.10), (.03, -.10))]
            place = turned(0, 0, turn) @ eave
            mesh("oak_dark", [place @ V((x, p.y, p.z)) for p in points], [(0, 1, 2, 3) if way > 0 else (3, 2, 1, 0)])
    trusses()
    with kit.placed((0, 0, CAP_TOP - 2.06 - .055)):
        _low_cap(pitch)


def _onto(matrix):
    """kit.placed for a whole matrix."""
    from contextlib import contextmanager

    @contextmanager
    def moved():
        before = kit._state["place"]
        kit._state["place"] = before @ matrix
        try:
            yield
        finally:
            kit._state["place"] = before
    return moved()


def _low_cap(pitch):
    """Two boards along the ridge of the cap and a roll on their joint, with iron bands."""
    top = 2.06 + .075
    for turn in (0, pi):
        place = turned(0, 0, turn) @ at((0, 0, top), turned(pitch))
        for x0, x1 in ((-2, -.003), (.003, 2)):
            timber("oak_dark", x0, x1, [(-.20, -.012), (.02, -.012), (.02, .012), (-.20, .012)], .005, place, coarse=True)
        for x in (-1.5, -.5, .5, 1.5):
            mesh("iron_forged", [(x - .026, -.205, .015), (x + .026, -.205, .015), (x + .026, .01, .015), (x - .026, .01, .015)], [(0, 1, 2, 3)], place)
            peg(place @ V((x, -.165, .016)), place.to_3x3() @ V((0, 0, 1)), .017, "iron_forged")

    def ring(r):
        return [(r * math.cos(pi / 4 * i + pi / 8), top + .012 + r * math.sin(pi / 4 * i + pi / 8)) for i in range(8)]
    timber("oak_dark", -2, 2, ring(.040), 0, coarse=True)
    for x in (-1.5, -.5, .5, 1.5):
        timber("iron_forged", x - .028, x + .028, ring(.046), 0, coarse=True)


def glass_roof():
    """Panes in lead on iron ribs. Every rib is a bow strung with a rod, so little stands in the light."""
    roofs._keep_size()
    long = 4 * R2
    rows = 8
    e = long / rows
    S = slope()
    for x0, x1 in RAFTERS:          # the ribs: a web, and the bar the panes lie under
        m, w = (x0 + x1) / 2, (x1 - x0) / 2
        a, b = max(-2, m - min(w, .026)), min(2, m + min(w, .026))
        if x0 <= -2:
            a, b = -2, -1.974
        if x1 >= 2:
            a, b = 1.974, 2
        timber("iron_forged", a, b, [(.060, -.145), (long - .145, -.145), (long - .004, -.004), (-.045, -.004)], .004, S)
        a, b = max(-2, a - .020), min(2, b + .020)
        timber("iron_forged", a, b, [(-.05, .030), (long + .010, .030), (long + .010, .044), (-.05, .044)], .003, S, coarse=True)
        timber("iron_forged", a, b, [(.076, -.160), (long - .160, -.160), (long - .145, -.145), (.061, -.145)], .003, S, coarse=True)
        for s in (.09, long - .09, *(e * k for k in range(1, rows))):
            peg(S @ V(((a + b) / 2, s, .044)), S.to_3x3() @ V((0, 0, 1)), .011, "iron_forged")
    for (_, a), (b, _) in zip(RAFTERS, RAFTERS[1:]):
        a, b = a - .05 if a > -1.9 else -1.974, b + .05 if b < 1.9 else 1.974
        m = (a + b) / 2
        timber("lead", m - .013, m + .013, [(-.04, -.010), (long, -.010), (long, .034), (-.04, .034)], .003, S, coarse=True)
        for k in range(rows):       # the panes, each over the next one below
            lo, hi = k * e - (.03 if k == 0 else .025), (k + 1) * e + (.03 if k < rows - 1 else 0)
            for x0, x1 in ((a + .004, m - .013), (m + .013, b - .004)):
                corners = [(x0, lo, .022), (x1, lo, .022), (x1, hi, .008), (x0, hi, .008)]
                for up in (1, -1):
                    points = [(x, s, h + (0 if up > 0 else -.005)) for x, s, h in corners] + [((x0 + x1) / 2, (lo + hi) / 2, .015 - (0 if up > 0 else .005))]
                    tris = [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)]
                    mesh("glass_clear", points, tris if up > 0 else [t[::-1] for t in tris], S)
                mesh("glass", [(x0, lo, .017), (x1, lo, .017), (x1, lo, .022), (x0, lo, .022)], [(0, 1, 2, 3)], S)
    for k in (2, 4, 6):             # bars across, under the glass
        s = k * e
        timber("iron_forged", -2, 2, [(s - .024, -.062), (s + .024, -.062), (s + .024, -.012), (s - .024, -.012)], .004, S)

    def plane(x, s, h):
        return S @ V((x, s, h))
    for (_, a), (b, _) in zip(RAFTERS, RAFTERS[1:]):        # the pointed bows that keep the ribs upright
        a, b = a - .055 if a > -1.9 else -1.976, b + .055 if b < 1.9 else 1.976
        m = (a + b) / 2
        for foot, side in ((a, 1), (b, -1)):
            line = bezier((foot, 4 * e - .86), (foot + side * .015, 4 * e - .48), (m - side * .24, 4 * e - .17), (m, 4 * e - .03), 6)
            brace("iron_forged", line, .034, -.075, -.045, plane)
    for x in (-1.0, 0.0, 1.0):      # the rod that strings each rib, with its struts
        line = [(.12, -.150), (long * .33, -.46), (long * .67, -.46), (long - .20, -.150)]
        for (s0, h0), (s1, h1) in zip(line, line[1:]):
            kit.rod("iron_forged", S @ V((x, s0, h0)), S @ V((x, s1, h1)), .013, 8, edge=0)
        for s, h in line[1:3]:
            kit.rod("iron_forged", S @ V((x, s, -.150)), S @ V((x, s, h)), .018, 8, edge=0)
            kit.rod("iron_forged", S @ V((x - .030, s, h)), S @ V((x + .030, s, h)), .032, 10, edge=.004)
    # The gutter along the eave, and the bar the glass ends at above.
    timber("lead", -2, 2, [(-2.0, 0), (-1.90, 0), (-1.86, .055), (-1.86, .075), (-1.875, .075), (-1.905, .018), (-1.975, .018), (-1.975, .10), (-2.0, .10)], .003)
    timber("iron_forged", -2, 2, [(1.925, 3.84), (2.0, 3.84), (2.0, 4.085), (1.925, 4.01)], .006)


# ------------------------------------------------------------------------------------------------ from further off

def _wall_far(name):
    """From some way off a wall is its own parts, thinned; further away a closed slab with what stands proud of it."""
    from parts import auto_far
    made, deep = list(walls._todo), .150 if name == "filled_wall" else .045

    def draw(d):
        walls._slab(d, rect(-1.999, 1.999, .001, 3.999), deep)
        if d.level < 3:
            for t in made:
                wide = max(max(p[i] for p in t["line"]) - min(p[i] for p in t["line"]) for i in (0, 1))
                if t["sides"] and t["front"] > deep + .025 and wide > .45:
                    walls._relief(d, t, False)
    auto_far.levels = lambda *masses: {1: (None, 9000, 1, .008), 2: (draw, 0, 1, 0), 3: (draw, 0, 1, 0)}


def _wall(build):
    def make():
        walls._todo.clear()
        build()
        walls._make()
        _wall_far(build.__name__)
    return make


PIECES = {f.__name__: _wall(f) for f in (linen_window, slatted_wall, brick_lattice, filled_wall, leaded_window)}
PIECES.update(smoke_ridge=smoke_ridge, glass_roof=glass_roof)
# Looked through, so no face counts as never seen.
OPEN = ("linen_window", "slatted_wall", "brick_lattice", "leaded_window", "smoke_ridge", "glass_roof")
