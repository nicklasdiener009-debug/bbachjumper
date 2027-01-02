"""The house of the Carving Shop below its roof lights: a stone floor on a step, slim gilded columns, the beams over them, and
walls of brick only in the north half. South, and beside the great wheel, it is open.

Columns stand in four lines from south to north. In front they are single, in the middle, where the shafts pass, there are
two close behind each other with the bearings between them. The beams over them carry the feet of the hoods."""
from carving_shop.common import *
from hearth import dial, frame

X0, X1, Y0, Y1 = -3.78, 4.88, -4.22, 3.86


def block(*a, **more):
    """A dressed stone of the walls and the floor."""
    return coarse(box(*a, **more))


def ground():
    """Flagstones in half bond inside a border, the edge moulded. Room is left for the trough of the great wheel."""
    d = random.Random(12)
    def stone(x0, x1, y0, y1, edge=False):
        if x1 < -1.9 and y1 > -3.40 and y0 < -2.64:     # under the trough only what looks out beside it
            if y0 > -3.42 and y1 < -2.62:
                return
        top = FLOOR - (0 if edge else d.uniform(.002, .008))
        g = .003
        a, b, c, e = x0 + g, x1 - g, y0 + g, y1 - g
        block("stone_cut", (b - a, e - c, top), ((a + b) / 2, (c + e) / 2, top / 2), edge=.010 if edge else .005, rounds=1, grain=0)
    w = .42
    n = 11
    for i in range(n):
        a, b = X0 + (X1 - X0) * i / n, X0 + (X1 - X0) * (i + 1) / n
        stone(a, b, Y0, Y0 + w, True)
        stone(a, b, Y1 - w, Y1, True)
    ys = [Y0 + w, -3.40, -2.64, -2.0, -1.34, -.68, 0, .68, 1.36, 2.04, 2.72, Y1 - w]
    for j, (c, e) in enumerate(zip(ys, ys[1:])):
        stone(X0, X0 + w, c, e, True)
        stone(X1 - w, X1, c, e, True)
        xs = [X0 + w] + [X0 + w + (i + (.5 if j % 2 else 1)) * .87 for i in range(9)] + [X1 - w]
        xs = [x for x in xs if x < X1 - w - .2] + [X1 - w]
        for a, b in zip(xs, xs[1:]):
            stone(a, b, c, e)
    for (a, b), turn_, at_ in (((X0, X1), 0, Y0), ((-X1, -X0), pi, -Y1), ((Y0, Y1), pi / 2, -X1), ((-Y1, -Y0), -pi / 2, X0)):
        # a hollow and a roll under the upper edge
        pass


def columns():
    for x in LINES:
        column(x, SOUTH)
    for x in LINES[1:]:
        for s in (-1, 1):
            column(x, s * .20, twin=1)
    column(LINES[0], .66)


def beams():
    for i, x in enumerate(LINES):
        y0, y1 = SOUTH - .20, NORTH + .12
        timber("oak", (x, y0, (HEAD + SPRING) / 2), (x, y1, (HEAD + SPRING) / 2), .20, SPRING - HEAD, .022, .30, edge=.004)
        for s in (-1, 1):
            if (i, s) in ((0, -1), (3, 1)):             # the outer sides show
                for z in (HEAD + .040, SPRING - .045):
                    sweep("gold", [(x + s * .101, y0 + .25, z), (x + s * .101, y1 - .25, z)], .008, round_=0)
        # carved head over the front column, with a gilded wheel on it
        with placed((x, y0, (HEAD + SPRING) / 2), X90):
            gear("gold", 12, .0150, .014, (0, 0, .004), spokes=6, bore=.012, hub=.024, rim=.014)
        # pierced gilded brackets from the columns to the beams
        for y, s in ((SOUTH, 1), (-.20 if i else .66, -1), (.20 if i else .66, 1), (NORTH - .16, -1)):
            reach, drop = .72, .82
            with placed((x, y + s * .085, HEAD), None if s > 0 else turned(0, 0, pi)):
                bracket("iron_forged", reach, drop, .040, .030, (0, 0, -.004), SIDE, bar=.030, edge=.002)
                for t in (-1, 1):
                    line = [(.040 + p, -.034 + q) for p, q in quarter_(reach - .040, drop - .030)]
                    sweep("gold", [(t * .016, p, q) for p, q in line], .0055, round_=-1)
    for y in (1.85,):                                   # ties behind the shafts
        timber("oak", (LINES[0], y, HEAD + .09), (LINES[3], y, HEAD + .09), .15, .18, .016, .25, edge=.004)
    timber("oak", (LINES[0] - .1, NORTH, 3.02), (LINES[3] + .1, NORTH, 3.02), .20, .16, .0, .1, edge=.006)


def quarter_(reach, drop):
    from parts.shared import quarter
    return quarter(reach, drop)[0]


def arched(w, low, spring, sharp=1.0, steps=10):
    return flat([(-w / 2, low), (w / 2, low)] + pointed(w, spring, steps, sharp)[::-1])


def wall(long, high, holes, place, turn, inside=1):
    """Brick between a plinth and a cornice of dressed stone; openings with a frame of single stones. Looks to -y.
    holes: (x, wide, low, spring, sharp)."""
    with placed(place, turn):
        thick = .24
        plinth = .52
        cuts = [[(x + a, b) for a, b in arched(w, lo, sp, sh)] for x, w, lo, sp, sh in holes]
        parts_ = [(-long / 2, long / 2)]
        for x, w, lo, sp, sh in holes:                  # a door cuts the plinth
            if lo < plinth:
                parts_ = [q for a, b in parts_ for q in ((a, min(b, x - w / 2 - .12)), (max(a, x + w / 2 + .12), b)) if q[1] - q[0] > .02]
        for a, b in parts_:
            n = max(1, round((b - a) / .62))
            for i in range(n):
                p, q = a + (b - a) * i / n + .002, a + (b - a) * (i + 1) / n - .002
                for z0, z1, more in ((0, .27, .045), (.274, plinth - .05, .030)):
                    block("stone_cut", (q - p, thick + 2 * more, z1 - z0), ((p + q) / 2, 0, (z0 + z1) / 2), edge=.007, grain=0)
            block("stone_cut", (b - a, thick + .12, .046), ((a + b) / 2, 0, plinth - .024), edge=.012, grain=0)
        # brick, open under doors
        outline = [(-long / 2, plinth), (long / 2, plinth), (long / 2, high), (-long / 2, high)]
        inner = []
        for (x, w, lo, sp, sh), c in sorted(zip(holes, cuts), key=lambda h: -h[0][0]):      # from the east, so that the outline stays in order
            if lo < plinth:
                c = [(x + a, b) for a, b in arched(w, plinth - .002, sp, sh)]
                outline[1:1] = [c[0]] + c[1:][::-1] + []
            else:
                inner.append(c)
        plate("brick_laid", flat(outline), thick, turn=FRONT, holes=inner, edge=0)
        plate("lime", flat(outline), .012, (0, inside * (thick / 2 + .004), 0), FRONT, holes=inner, edge=0)
        for x, w, lo, sp, sh in holes:
            pointed_stones("stone_cut", w, sp, .12, thick + .07, (x, 0, 0), None, sh, 6, edge=.007)
            for s in (-1, 1):
                n = max(2, round((sp - lo) / .34))
                for i in range(n):
                    a, b = lo + (sp - lo) * i / n, lo + (sp - lo) * (i + 1) / n
                    wd = .12 if i % 2 else .17
                    block("stone_cut", (wd, thick + .07, b - a - .004), (x + s * (w / 2 + wd / 2), 0, (a + b) / 2), edge=.007)
            for s in (-1, 1):
                beaded((x, s * (thick / 2 + .037), 0), None, [(-w / 2 - .012, lo)] + outward(pointed(w, sp, 10, sh), .012) + [(w / 2 + .012, lo)], .009)
            if lo >= plinth:
                block("stone_cut", (w + .36, thick + .16, .075), (x, 0, lo - .036), edge=.012)
        for z, more, tall in ((high - .10, .05, .10), (high - .17, .025, .066)):
            n = round(long / .8)
            for i in range(n):
                block("stone_cut", (long / n - .003, thick + 2 * more, tall - .003), (-long / 2 + long * (i + .5) / n, 0, z + tall / 2), edge=.010, grain=0)


def pane(w, low, spring, sharp, place, turn, colour):
    """A slender window: lozenges in lead with one coloured rim."""
    from carving_shop import roof
    with placed(place, turn), placed((0, -roof.GLASS_Y, 0)):
        roof.leaded(arched(w, low, spring, sharp), colour, 0)
        for z in (low + (spring - low) * .33, low + (spring - low) * .72):
            box("iron_forged", (w + .02, .012, .014), (0, roof.GLASS_Y - .018, z), edge=.002)


def walls():
    high = 2.94 - FLOOR
    x0, x1 = LINES[0] - .02, LINES[3] + .02
    mid = (x0 + x1) / 2
    # north: a door for each of the two belts, a blind arch with the guild's wheel between them
    wall(x1 - x0, high, [(-2.5 - mid, 1.06, .30, 1.45, 1.0), (2.5 - mid, 1.06, .30, 1.45, 1.0), (COPY - mid, .92, .95, 1.62, 1.1)], (mid, NORTH, FLOOR), None, -1)
    pane(.92, .95, 1.62, 1.1, (COPY, NORTH, FLOOR), None, 1)
    for x in LINES:                                     # piers that go on up between the windows
        stack("stone_cut", [(-.04, FLOOR), (-.04, FLOOR + .46), (-.02, FLOOR + .52), (0, FLOOR + .54), (0, 2.90), (-.03, 2.96), (-.03, 3.06), (.012, 3.12), (.012, HEAD - .12), (-.02, HEAD - .06), (-.02, HEAD)], .34, .42, (x, NORTH, 0), edge=.008)
        for s in (-1, 1):
            beaded((x, NORTH + s * .235, 0), None, [(-.19, 3.01), (.19, 3.01)], .012)
    # west and east: brick from the middle columns to the north
    for x, y0, turn_, lights_ in ((LINES[0], .86, -pi / 2, 2), (LINES[3], .40, pi / 2, 2)):
        y1 = NORTH - .17
        long = y1 - y0
        w = .62
        spots = [(-long * .25, w, .98, 2.10, 1.15), (long * .25, w, .98, 2.10, 1.15)]
        wall(long, HEAD - FLOOR, spots, (x, (y0 + y1) / 2, FLOOR), turned(0, 0, turn_))
        for i, s in enumerate(spots):
            with placed((x, (y0 + y1) / 2, FLOOR), turned(0, 0, turn_)):
                pane(w, s[2], s[3], s[4], (s[0], 0, 0), None, (i * 2 + (x > 0)) % 3)


def heart():
    """The key part in its cage, on the south-eastern column at eye height."""
    with placed((LINES[3] - .105 - 1.37, SOUTH + 1.95, 0)):
        frame.key_cage()
        frame.key_clock()
    i = next(i for i, m in enumerate(kit.marks) if m[0] == "light_1")      # above the cage, not inside the part in it
    name, place, extras = kit.marks[i]
    kit.marks[i] = (name, V(place) + V((0, 0, .31)), extras)
    mark("slot_key_part", (LINES[3] - .105 - 1.37 + frame.KEY[0], SOUTH + 1.95 + frame.KEY[1], frame.KEY[2]))
    x = LINES[1]
    with placed((x + .085, SOUTH, 2.86)):
        line = [(0, -.26), (.03, -.14), (.10, -.04), (.20, 0), (.27, -.005)]
        sweep("iron_forged", [(0, 0, .03), (.12, 0, .025), (.27, 0, .010)], rect(.016, .020), edge=.002)
        sweep("iron_forged", [(p, 0, q - .01) for p, q in line], rect(.010, .014), edge=.001)
        lathe("gold", [(0, 0), (.012, 0), (.014, .008), (0, .022)], (.27, 0, .012), towards((1, 0, 0)), sides=12)
    dial.lantern((x + .33, SOUTH, 2.845))
    name, place, extras = kit.marks[-1]
    kit.marks[-1] = ("light_2", place, extras)
    mark("slot_mount", (LINES[2] + .12, SOUTH, 1.3))


def make():
    ground()
    columns()
    beams()
    walls()
    heart()


from carving_shop.slim import lighten  # noqa: E402
make = lighten(make)
