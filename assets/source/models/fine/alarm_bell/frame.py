"""The stand of the Great Alarm Bell, 5 x 5 m and 12 m high: four slim raking legs of oak that meet in four pointed
arches, and on the tips of the arches a small roof of lead with a lantern.

The legs stand on stone blocks 2.18 m from the middle and lean in to 1.45 m where the arches begin (z 7.30). In the
south and north a beam lies from leg to leg; the bell hangs on these two (its axle at z 7.15 runs north). East and west
have no beam, there the bell swings out between the legs. Every tip of an arch carries one corner of the roof, so the
roof stands turned by an eighth. Steel straps with gilded collars hold each joint; four stays below tie the legs to the
ring of the shutters, see shutters.py.
"""
from parts.shared import *
from alarm_bell.light import gear, rivet
from alarm_bell.light import slim

FLOOR = .24                                 # top of the stone floor
FOOT, LOW, HIGH = .62, 2.18, 1.45           # where the oak begins, how far out the legs stand there and at the spring
SPRING, SHARP = 7.30, .80
AXLE = 7.15
LEG = .225
TIP = tip(2 * HIGH, SPRING, SHARP)
EAVES = TIP + .16


def out(z):
    """How far the middle of a leg stands from the middle, in x and in y."""
    return LOW + (HIGH - LOW) * (z - FOOT) / (SPRING - FOOT)


def quarters():
    return [turned(0, 0, i * pi / 2) for i in range(4)]


def floor():
    """Dressed slabs in two steps, worn a little uneven, a drain of iron in the middle is not needed: they slope."""
    n = 6
    for ring, (half, low, high) in enumerate(((2.49, 0, .125), (2.20, .125, FLOOR))):
        for i, turn in enumerate(quarters()):
            for k in range(n):                          # the edge stones
                long = (2 * half - .42) / n
                x = -half + long * (k + .5)
                box("stone_cut", (long - .005, .42 - .005, high - low - .002), (0, 0, 0), None, edge=.010, rounds=1, grain=0).matrix_world = \
                    turn @ at((x, -half + .21, (low + high) / 2 + dice().uniform(-.0015, .0015)))
    inner = 2.20 - .42
    for i in range(5):
        shift = .33 * (i % 2)
        cuts = [-inner] + [x for x in (-inner + shift + .71 * k for k in range(1, 6)) if x < inner - .15] + [inner]
        for a, b in zip(cuts, cuts[1:]):
            row = 2 * inner / 5
            box("stone_cut", (b - a - .005, row - .005, .10), ((a + b) / 2, -inner + row * (i + .5), FLOOR - .052 + dice().uniform(-.002, .001)), edge=.008, rounds=1, grain=0)
    box("lime", (4.3, 4.3, .10), (0, 0, .06), edge=0)
    box("lime", (3.5, 3.5, .06), (0, 0, .16), edge=0)


def lean(z0, z1):
    """Turn of a leg in the south-west corner: z runs up along it."""
    way = V((-(out(z1) - out(z0)), -(out(z1) - out(z0)), z1 - z0)).normalized()
    side = V((0, 1, 0)).cross(way).normalized()
    return Matrix((side, way.cross(side), way)).transposed().to_4x4()


def on_leg(z):
    return at((-out(z), -out(z), z), lean(FOOT, SPRING))


def collar(z, high=.07, thick=.009, wide=LEG, gilded=True):
    """A forged band round a leg, a thin gilded line above and below, drawn tight by a wedge."""
    with placed((0, 0, 0), on_leg(z)):
        for s in (-1, 1):
            box("steel", (wide + 2 * thick, thick, high), (0, s * (wide + thick) / 2, 0), edge=.002, rounds=1)
            box("steel", (thick, wide, high), (s * (wide + thick) / 2, 0, 0), edge=.002, rounds=1)
            if gilded:
                for q in (-1, 1):
                    box("gold", (wide + 2 * thick + .008, thick + .004, .012), (0, s * (wide + thick) / 2 + s * .002, q * high / 2), edge=.003, rounds=1)
                    box("gold", (thick + .004, wide, .012), (s * (wide + thick) / 2 + s * .002, 0, q * high / 2), edge=.003, rounds=1)
        plate("iron_forged", [(-.010, -.045), (.010, -.045), (.016, .050), (-.016, .050)], .012, (-wide / 2 - thick - .006, -.03, 0), SIDE, edge=.002, rounds=1)


def leg():
    """The one in the south-west; the others are turned."""
    # its block of stone, moulded, with a sloping shoulder
    x = -out(FOOT)
    with placed((x - .005, x - .005, 0)):
        rows = [(.300, .10), (.300, .30), (.292, .312), (.262, .330), (.250, .350), (.250, .505), (.232, .530), (.190, .552), (.186, FOOT)]
        for (h, a), (g, b) in ((rows[0], rows[1]), (rows[4], rows[5])):
            box("stone_cut", (2 * h, 2 * h, b - a), (0, 0, (a + b) / 2), edge=.010, rounds=1)
        points, faces = [], []
        for h, z in rows[1:5] + rows[5:]:
            points += [(-h, -h, z), (h, -h, z), (h, h, z), (-h, h, z)]
        for lo, hi in ((0, 3), (4, 7)):
            for i in range(lo, hi):
                faces += [(4 * i + q, 4 * i + (q + 1) % 4, 4 * i + 4 + (q + 1) % 4, 4 * i + 4 + q) for q in range(4)]
        faces += [(28, 29, 30, 31), (12, 13, 14, 15)]
        finish(raw(points, faces), "stone_cut", edge=.004, rounds=1)
    a, b = V((-out(FOOT), -out(FOOT), FOOT)), V((-out(SPRING + .10), -out(SPRING + .10), SPRING + .10))
    timber("oak", a, b, LEG, LEG, .026, .34, turn=lean(FOOT, SPRING), times=1.2)
    with placed((0, 0, 0), on_leg(FOOT)):               # shoe of steel, its plates end in points
        for i in range(4):
            with placed((0, 0, 0), turned(0, 0, i * pi / 2)):
                h = LEG / 2 + .010
                plate("steel", [(-h, .0), (h, .0), (h, .30), (h * .45, .345), (0, .50), (-h * .45, .345), (-h, .30)], .010, (0, -LEG / 2 - .005, 0), X90, edge=.002, rounds=1)
                sweep("gold", [(-h, -LEG / 2 - .010, .30), (-h * .45, -LEG / 2 - .010, .345), (0, -LEG / 2 - .010, .50), (h * .45, -LEG / 2 - .010, .345), (h, -LEG / 2 - .010, .30)], .0055, round_=0)
                box("gold", (2 * h + .012, .016, .016), (0, -LEG / 2 - .008, .02), edge=.004, rounds=1)
                for x_, z_ in ((-.06, .10), (.06, .10), (-.06, .24), (.06, .24), (0, .40)):
                    rivet((x_, -LEG / 2 - .010, z_), towards((0, -1, 0)), .012)
    for z in (2.05, 3.55, 5.55):
        collar(z)


def arch():
    """The southern one: two bent timbers from the legs to the tip, a slim gilded line inside, the key that carries the roof."""
    y = -HIGH
    line = pointed(2 * HIGH, SPRING, 16, SHARP)
    half = len(line) // 2
    for s in (-1, 1):
        path = [V((s * -x, y, z)) for x, z in line[:half + 1]]
        path[-1] = V((s * .004, y, line[half][1]))
        path = [V((s * HIGH, y, SPRING - .02))] + path
        section = [(-.080, -.085), (-.066, -.099), (.066, -.099), (.080, -.085), (.080, .085), (.066, .099), (-.066, .099), (-.080, .085)]
        finer(sweep("oak", path, section, edge=.002, rounds=1), 1.2)
        inner = outward(line, -.088)[:half + 1]
        inner[-1] = (.001, inner[-1][1])
        sweep("steel", [(s * -x, y, z) for x, z in inner], rect(.014, .11), edge=.002, rounds=1)
        for d in (-.062, .062):
            sweep("gold", [(s * -x, y + d, z) for x, z in outward(line, -.090)[:half + 1]], .007, round_=0)
        for i in (4, 8, 12):                            # steel clasps across the bent timber
            p, q = V(line[i - 1]), V(line[i + 1])
            t = math.atan2(q.y - p.y, q.x - p.x)
            with placed((s * -line[i][0], y, line[i][1]), turned(0, s * (pi / 2 - t) * 1.0)):
                box("steel", (.186, .214, .046), edge=.004, rounds=1)
                for q_ in (-1, 1):
                    box("gold", (.192, .220, .008), (0, 0, q_ * .023), edge=.002, rounds=1)
        # the seat on the leg: two cheeks of steel in the shape of a leaf
        for f in (-1, 1):
            with placed((s * HIGH, y + f * .1035, SPRING)):
                plate("steel", [(-.10, -.20), (.0, -.34), (.10, -.20), (.11, .02), (.09, .20), (-s * .09, .42), (-.09, .20), (-.11, .02)], .008, (0, 0, 0), X90, edge=.002, rounds=1)
                for p in ((0, -.20), (-.06, -.04), (.06, -.04), (-s * .03, .16), (-s * .06, .28)):
                    rivet((p[0], f * .004, p[1]), towards((0, f, 0)), .012)
    # key: a block of steel both halves run into, with a gilded gear on it
    plate("steel", [(-.10, TIP - .17), (0, TIP - .23), (.10, TIP - .17), (.13, TIP + .08), (.10, TIP + .14), (-.10, TIP + .14), (-.13, TIP + .08)], .235, (0, y, 0), X90, edge=.006)
    for f in (-1, 1):
        gear("gold", 12, .0125, .014, (0, y + f * .122, TIP - .02), X90, spokes=0, bore=.022, hub=.036)


def beam_ns():
    """The beam that carries the bell, in the south, with its two half arches. The bearing is in bell.py."""
    y, top = -HIGH, AXLE - .115
    x = out(top) - .02
    timber("oak", (-x, y, top - .125), (x, y, top - .125), .19, .25, .020, .30, times=1.2)
    for s in (-1, 1):
        with placed((s * (x - LEG / 2 + .012), y, top - .252), turned(0, 0, 0 if s < 0 else pi)):
            bracket("oak", .62, .86, .070, .075, (0, 0, 0), X90, bar=.062, edge=.004)
        for f in (-1, 1):                               # straps round the joint
            plate("steel", [(0, -.030), (.40, -.022), (.44, -.040), (.52, 0), (.44, .040), (.40, .022), (0, .030)], .008, (s * -(x + .07) if s > 0 else -(x + .07), y + f * .099, top - .07), X90, edge=.0015, rounds=1) if s < 0 else \
                plate("steel", [(0, .030), (-.40, .022), (-.44, .040), (-.52, 0), (-.44, -.040), (-.40, -.022), (0, -.030)], .008, (x + .07, y + f * .099, top - .07), X90, edge=.0015, rounds=1)
            for q in (.16, .29, .40):
                rivet((s * (x + .07 - q), y + f * .103, top - .07), towards((0, f, 0)), .011)
    box("gold", (2 * (x - .55), .196, .010), (0, y, top - .246), edge=.003, rounds=1)


def tie(side):
    """Slim rods crossed between two legs in the west (side -1) or east, with a ring where they meet: they stop the stand from racking."""
    a, b = .95, 4.25
    y0, y1, x0, x1 = out(a) - .02, out(b) - .02, out(a), out(b)
    m = y0 / (y0 + y1)
    middle = V((side * (x0 + (x1 - x0) * m), 0, a + (b - a) * m))
    for s in (-1, 1):
        for p in (V((side * x0, s * y0, a)), V((side * x1, s * y1, b))):
            way = (p - middle).normalized()
            rod("steel", middle + way * .115, p, .012, 12, edge=0)
            lathe("gold", [(.012, 0), (.021, .004), (.023, .035), (.017, .060), (.012, .066)], middle + way * .150, towards(way), sides=14)
            lathe("iron_forged", [(.012, 0), (.030, .004), (.030, .016), (.012, .020)], p - way * .125, towards(way), sides=14)
    up = V((side * (x1 - x0), 0, b - a)).normalized()
    lathe("steel", [(.100, -.016), (.130, -.016), (.136, 0), (.130, .016), (.100, .016), (.100, -.016)], middle, towards(V((up.z, 0, -up.x))), sides=36, edge=.002, rounds=1)
    gear("gold", 12, .013, .012, middle, towards(V((up.z, 0, -up.x))), spokes=6, bore=.016, hub=.026, rim=.012)


def roof():
    """Four-sided, hollow like a tent, its corners on the tips of the arches, covered with sheets of lead."""
    ring = [V((HIGH * math.cos(i * pi / 2), HIGH * math.sin(i * pi / 2), 0)) for i in range(4)]
    for i in range(4):
        a, b = ring[i], ring[(i + 1) % 4]
        d = (b - a).normalized()
        n = V((d.y, -d.x, 0))
        z = EAVES
        timber("oak", a * .985 + V((0, 0, z)), b * .985 + V((0, 0, z)), .15, .17, .016, .16, times=1.2)
        m = (a + b) / 2
        # a pierced frill of steel below the eaves: a row of small pointed arches
        long = (b - a).length - .22
        k = 7
        pitch = long / k
        line = [(-long / 2, .06)]
        for j in range(k):
            line += [(-long / 2 + pitch * (j + .5) + x, z_) for x, z_ in [(-pitch * .41, -.115)] + pointed(pitch * .82, -.06, 6) + [(pitch * .41, -.115)]]
            line += [(-long / 2 + pitch * (j + 1), -.150)] if j < k - 1 else []
        line += [(long / 2, .06)]
        turn = Matrix((d, V((0, 0, 1)), n)).transposed().to_4x4()
        plate("steel", flat(line), .010, m * .985 + n * .083 + V((0, 0, z - .06)), turn, edge=.002, rounds=1)
        rod("gold", m * .985 + n * .092 + d * -long / 2 + V((0, 0, z - .02)), m * .985 + n * .092 + d * long / 2 + V((0, 0, z - .02)), .011, 10, edge=0)
    for v in ring:                                      # a short post from each tip, its foot in the key
        rod("steel", v * .985 + V((0, 0, TIP + .12)), v * .985 + V((0, 0, EAVES - .05)), .05, 16)
    # the sheets
    low, high, top = EAVES + .085, 10.98, .27
    reach = HIGH + .13

    def shape(t):
        """distance of a corner from the middle, height"""
        r = top + (reach - top) * (1 - t) ** 1.75
        return r, low + (high - low) * t
    n = 10
    for i in range(4):
        a0, a1 = i * pi / 2, (i + 1) * pi / 2
        c0, c1 = V((math.cos(a0), math.sin(a0), 0)), V((math.cos(a1), math.sin(a1), 0))
        across = 4
        for j in range(across):
            points = []
            for q in range(n + 1):
                r, z = shape(q / n)
                for f in (j / across, (j + 1) / across):
                    points.append(c0.lerp(c1, f) * r + V((0, 0, z)))
            skin = raw(points, [(2 * q, 2 * q + 1, 2 * q + 3, 2 * q + 2) for q in range(n)])
            thing = finish(skin, "lead", edge=0, grain=2)
            thick = thing.modifiers.new("thick", "SOLIDIFY")
            thick.thickness, thick.offset = .012, -1
            if j:                                       # the rolls where two sheets meet
                path = [c0.lerp(c1, j / across) * shape(q / n)[0] + V((0, 0, shape(q / n)[1])) for q in range(n + 1)]
                sweep("lead", path, .017, round_=0)
        ridge = [c0 * (shape(q / n)[0] + .008) + V((0, 0, shape(q / n)[1] + .004)) for q in range(n + 1)]
        sweep("gold", ridge, .021, round_=1)
        curl = ridge[0]
        lathe("gold", [(0, -.05), (.018, -.038), (.030, -.012), (.022, .010), (.012, .022), (0, .026)], curl + V((0, 0, -.028)), sides=14)
        # edge of the eaves
        rod("lead", c0 * reach + V((0, 0, low - .004)), c1 * reach + V((0, 0, low - .004)), .016, 10, edge=0)
    box("oak_dark", (1.6, 1.6, .03), (0, 0, EAVES + .060), turned(0, 0, pi / 4), edge=0)      # its ceiling
    for i in range(4):
        beam("oak", (0, 0, EAVES), V((HIGH * .96 * math.cos(i * pi / 2), HIGH * .96 * math.sin(i * pi / 2), EAVES)), .09, .12)
    lathe("gold", [(0, -.17), (.035, -.150), (.055, -.11), (.040, -.075), (.075, -.055), (.080, -.03), (0, -.03)], (0, 0, EAVES), sides=24)


def lantern():
    """Eight slim gilded ribs round a flame, a pointed cap and a gilded spike. z 10.98 to 12."""
    z = 10.96
    lathe("lead", [(.0, -.02), (.31, -.02), (.315, .0), (.29, .025), (.24, .045), (.235, .07), (.25, .08), (.25, .095), (0, .10)], (0, 0, z), sides=32)
    for i in range(8):
        a = i * pi / 4 + pi / 8
        c = V((math.cos(a), math.sin(a), 0))
        rod("gold", c * .215 + V((0, 0, z + .09)), c * .215 + V((0, 0, z + .43)), .0095, 10, edge=0)
        half = pi / 8
        line = pointed(2 * .215 * math.sin(half) - .012, .30, 6)
        with placed(V((math.cos(a + half), math.sin(a + half), 0)) * .215 * math.cos(half) + V((0, 0, z + .09)), turned(0, 0, a + half + pi / 2)):
            sweep("gold", [(x, 0, q) for x, q in line], .0065, round_=0)
            plate("glass_gold", arch_outline(2 * .215 * math.sin(half) - .02, .005, .30), .005, (0, -.004, 0), X90, edge=0)
    lathe("gold", [(.205, 0), (.235, 0), (.238, .012), (.225, .026), (.205, .026), (.205, 0)], (0, 0, z + .425), sides=32)
    lathe("lead", [(.0, .445), (.262, .440), (.268, .450), (.235, .475), (.165, .540), (.105, .635), (.060, .745), (.030, .830), (0, .835)], (0, 0, z), sides=8, start=pi / 8, end=pi / 8 + 2 * pi)
    lathe("gold", [(0, .81), (.034, .81), (.040, .822), (.026, .836), (.036, .856), (.036, .872), (.022, .890), (.010, .902), (.007, .96), (.0, 1.04)], (0, 0, z), sides=16)
    lathe("fire", [(0, 0), (.030, .02), (.042, .06), (.030, .12), (.010, .18), (0, .20)], (0, 0, z + .15), sides=12)
    lathe("bronze", [(0, 0), (.06, 0), (.066, .02), (.045, .045), (0, .05)], (0, 0, z + .10), sides=16)
    mark("light_1", (0, 0, z + .385))


@slim()
def make():
    floor()
    for turn in quarters():
        with placed((0, 0, 0), turn):
            leg()
            arch()
    for turn in (Matrix(), turned(0, 0, pi)):
        with placed((0, 0, 0), turn):
            beam_ns()
    for side in (-1, 1):
        tie(side)
    roof()
    lantern()
