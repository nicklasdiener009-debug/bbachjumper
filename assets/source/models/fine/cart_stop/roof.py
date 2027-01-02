"""Cart Yard, what stands high: the two gates over the ways into the drive, each a pointed arch with cart wheels in its
spandrels under a narrow tiled ridge, and the dispatch tower over the northern hood with its dial. Drive, bins and
platforms stay open to the sky, so that carts and goods are seen. x east, y north, z up, metres.

Why the drive looks as it does: a cart at a stop has the middle of the yard as the end of its road (crates/animals), and
is drawn 3.2 m behind it (crates/drawing/src/moving.rs). So one that comes from the west rests with its horse at x -1.5 and
its axle at x -5.2, one from the east the other way round. One that goes back where it came from turns on the spot and
then needs 3.41 m to each side. Hence nothing stands or hangs below 2.6 m within WIDE of the middle line.
"""
from parts.house import *

WIDE = 3.50                         # half the free width of the drive
PITCH = 36
T = math.radians(PITCH)
RIDGE = 5.83
HALL, DRIVE = 4.20, 3.60            # half the span of the long roof and of the short one
EAVES, HIGH = RIDGE - HALL * math.tan(T), RIDGE - DRIVE * math.tan(T)
OVER = .40
UNDER = (BOARD + RAFTER) / math.cos(T)              # from the top of the boards to the underside of the rafters, upright
SOUTH, NORTH, OUT_ = -7.80, 5.60, 5.00              # the last frames: of the hall, and of the short roof on both sides
POST_X, POST_Y = 4.10, 3.60
NORTH_X = 4.02                      # the posts on the northern platform stand a little further in
FRAMES = (SOUTH, -5.70, -POST_Y, POST_Y, NORTH)     # y of the posts of the hall
LONG, MIDDLE = NORTH - SOUTH, (NORTH + SOUTH) / 2
VALLEY = DRIVE + OVER * math.cos(T)                 # the valleys run from here at 45 degrees to the middle
HALL_TURN = turned(0, 0, pi / 2)                    # x of the long roof runs north, its y west


def under_rafters(away, wide, eaves):
    """Height of the underside of the rafters, `away` from the ridge."""
    return eaves - UNDER + (wide - abs(away)) * math.tan(T)


DECK = .935                         # top of the platforms; the rollers stand out .065 and lie as high as the belts
GATE_X = 4.06                       # x of the two gates
GATE = 3.92                         # underside of their plates
HOOD_S = -5.55                      # y of the southern hood, see frame.py
TOWER_Y = 4.72                      # the dispatch tower stands over the northern hood
TOWER_X, TOWER_D = 1.08, .80         # half the distance of its posts
BELFRY = 3.70                       # underside of the beams that carry the clock house
DIAL_Z = 4.42


def arch_line(reach, foot, top, steps=12):
    """One half of a pointed arch: from (reach, foot) at the post to (0, top)."""
    return [(reach - x, z + top) for x, z in quarter(reach, top - foot, steps)[0]]


def low_line(reach, foot, top, steps=12, bow=.20):
    """The same for a wide low opening: nearly straight, so that it follows the roof."""
    long = math.hypot(reach, top - foot)
    out = []
    for i in range(steps + 1):
        t = i / steps
        b = bow * 4 * t * (1 - t)
        out.append((reach * (1 - t) + b * (top - foot) / long, foot + (top - foot) * t + b * reach / long))
    return out


def arched_frame(inner, band_=.17, thick=.13):
    """Two curved timbers that meet in a point, standing in x, z, with the pegs of their joint. inner: one of the lines above."""
    (reach, foot), top = inner[0], inner[-1][1]
    for s in (-1, 1):
        outer = outward(inner, -band_)
        outer = [(max(x, .0012), z) for x, z in outer]
        outer[0] = (reach + band_ * .25, foot)
        ring = flat([(s * max(x, .0012), z) for x, z in inner + [(.0012, outer[-1][1] + .02)] + outer[::-1]])
        plate("oak", ring if area(ring) > 0 else ring[::-1], thick, turn=X90, edge=.007, rounds=1, grain=0)
        for q in (3, 9):
            x, z = ((a + b) / 2 for a, b in zip(inner[q], outer[q]))
            for f in (-1, 1):
                peg((s * x, f * thick / 2, z), (0, f, 0), .014)
    plate("oak_dark", [(-.085, top + .02), (0, top - .13), (.085, top + .02), (.085, top + .15), (0, top + .22), (-.085, top + .15)], thick + .03, turn=X90, edge=.006, rounds=1, grain=1)


ARCH_D = low_line(3.50, 2.66, 3.70)


def plain(build, *some, **more):
    """Boards and rafters under a roof need no points in between."""
    count = len(kit.parts)
    out = build(*some, **more)
    for thing, _ in kit.parts[count:]:
        coarse(thing)
    return out


def finial(x, y, z, high=.42):
    """An iron spike with a small bronze wheel and a pointed tip."""
    rod("iron_forged", (x, y, z - .12), (x, y, z + high - .06), .013, 8, edge=0)
    lathe("bronze", [(0, 0), (.040, .02), (.048, .05), (.018, .085), (0, .09)], (x, y, z + .02), sides=10, edge=0)
    gear("bronze", 12, .012, .014, (x, y, z + high * .55), X90, spokes=4, bore=.012)
    lathe("iron_forged", [(0, 0), (.024, .03), (0, .11)], (x, y, z + high - .10), sides=4, edge=0)


def crest():
    """Over the sorting hood in the south, where the goods change their place: the guild's wheel in a pointed frame, toward the
    player. It is what tells the hood from a crate from far off."""
    with placed((0, HOOD_S - .50, 0)):
        for s in (-1, 1):
            timber("oak", (s * .52, 0, 1.98), (s * .52, 0, 2.78), .085, .085, .010, .06)
        arched_frame(arch_line(.56, 2.70, 3.55), band_=.10, thick=.09)
        timber("oak", (-.56, 0, 2.66), (.56, 0, 2.66), .09, .09, .010, .04)
        gear("bronze", 28, .025, .055, (0, 0, 3.02), X90, spokes=6, bore=.035)
        for s in (-1, 1):
            rod("iron_forged", (s * .52, 0, 3.02), (s * .03, 0, 3.02), .016, 8, edge=0)
        finial(0, 0, 3.66, .34)


def goods_gate():
    """The same arch, wide and light, over the southern end, where the belt comes in."""
    with placed((0, SOUTH, 0)):
        arched_frame(arch_line(4.0, 2.36, 3.62), band_=.15, thick=.12)
        finial(0, 0, 3.78, .40)


def gates():
    """Seen from the road: a great arch, a cart wheel in each corner, a tiled ridge, the horseshoe."""
    for s in (-1, 1):
        x = s * GATE_X
        with placed((x, 0, 0), turned(0, 0, pi / 2)):
            arched_frame(ARCH_D, band_=.20, thick=.15)
            timber("oak", (-3.84, 0, GATE + .11), (3.90, 0, GATE + .11), .22, .22, .016, .22)
            timber("oak_dark", (0, 0, 3.74), (0, 0, GATE + .02), .15, .15, .012, .04)
        for q in (-1, 1):
            y = q * 2.93 + .03
            z = 3.44
            wheel_small((x, y, z), .40)
            timber("oak", (x, y, z + .36), (x, y, GATE + .02), .075, .075, .008, .03)
            rod("iron_forged", (x, y + q * .42, z), (x, q * POST_Y - q * .08 + .03, z), .018, 8, edge=0)
        with placed((x, .03, 0), HALL_TURN):
            plain(gable_roof, "tile", 7.55, .72, 4.34, 50, .22, .16, step=.62, seed=3 + s)
            for e in (-1, 1):
                plain(gable, e * 3.86, .72, 4.34, 50, e, GATE + .20, each=.14)
        for y in (-3.86, .03, 3.92):
            finial(x, y, 4.80, .50 if y == .03 else .40)
        horseshoe(s)


def wheel_small(place, radius):
    """A spoked wheel of bronze and iron in the spandrel of a gate, in the plane y z: the sign of carts and of the guild."""
    with placed(place, turned(0, 0, pi / 2) @ X90):
        gear("bronze", 28, radius * 2 / 30, .05, spokes=8, bore=.035)
        tube("iron_forged", (0, 0, -.045), (0, 0, .045), radius * .60, radius * .52, 28, edge=0)


def house_face(wide, window):
    """A side of the clock house: boards, a frame round them; window: a pointed opening with a wheel behind it."""
    h0, h1 = BELFRY + .16, 4.94
    outline = [(-wide / 2, h0), (wide / 2, h0), (wide / 2, h1), (-wide / 2, h1)]
    holes = [arch_hole(.66, h0 + .14, 4.40, sharp=.85)] if window else []
    boards(outline, at((0, 0, 0), X90), .03, .14, "oak_dark", holes, seed=5)
    if window:
        pointed_frame("oak", .66, 4.40 - h0 - .14, .075, .07, (0, -.03, h0 + .14), X90, sharp=.85, steps=8, edge=.006, rounds=1)
        gear("bronze", 20, .028, .03, (0, .05, 4.36), X90, spokes=5, bore=.025)
    for x in (-wide / 2 + .04, wide / 2 - .04):
        timber("oak", (x, -.045, h0), (x, -.045, h1), .085, .06, .008, .08)


def dial():
    """The dispatch dial, facing south: a toothed bronze ring, twelve pointed marks, and a hand that tells how full the
    stores of the yard are."""
    y = TOWER_Y - TOWER_D - .10
    with placed((0, y, DIAL_Z), X90):
        gear("bronze", 44, .029, .05, (0, 0, 0), spokes=0, bore=.03)
        lathe("oak_dark", [(0, .026), (.53, .026), (.53, .044), (0, .044)], sides=40, edge=0)
        tube("iron_forged", (0, 0, .028), (0, 0, .062), .560, .520, 44, edge=.002)
        tube("bronze", (0, 0, .03), (0, 0, .052), .25, .22, 32, edge=0)
        for i in range(12):
            a = 2 * pi * i / 12
            with placed((.41 * math.sin(a), .41 * math.cos(a), .044), turned(0, 0, -a)):
                big = 2.3 if i % 3 == 0 else 1.6
                plate("bronze", [(-.018 * big, -.04 * big), (.018 * big, -.04 * big), (.018 * big, .005), (0, .045 * big), (-.018 * big, .005)], .012, (0, 0, .006), edge=0)
    with moving("dial_hand", (0, y - .075, DIAL_Z), motion="level", axis="y", amplitude=270.0):
        with placed(turn=X90):
            with placed(turn=turned(0, 0, 2.356)):
                plate("bronze", [(-.022, -.10), (.022, -.10), (.016, .30), (.07, .30), (0, .47), (-.07, .30), (-.016, .30)], .012, edge=.0015, rounds=1)
            lathe("iron_forged", [(0, .012), (.055, .008), (.050, .028), (.022, .045), (0, .048)], sides=20)


def tower():
    """The dispatch tower: four posts round the northern hood, pointed braces, the bell that calls the carts, the clock
    house with its dial and a steep tiled hat."""
    y0, y1 = TOWER_Y - TOWER_D, TOWER_Y + TOWER_D
    for x in (-TOWER_X, TOWER_X):
        for y in (y0, y1):
            post(x, y, DECK, BELFRY + .02, .18, stone=.12)
    for y in (y0, y1):
        timber("oak", (-TOWER_X - .17, y, BELFRY + .09), (TOWER_X + .17, y, BELFRY + .09), .19, .18, .014, .10)
        for s in (-1, 1):
            brace((s * (TOWER_X - .09), y, BELFRY), (-s, 0), .74, .85, .11, .08)
    for x in (-TOWER_X, TOWER_X):
        timber("oak", (x, y0 + .09, BELFRY + .09), (x, y1 - .09, BELFRY + .09), .17, .17, .012, .08)
        for y, way in ((y0 + .09, 1), (y1 - .09, -1)):
            brace((x, y, BELFRY), (0, way), .66, .80, .10, .07)
    box("oak_dark", (2 * TOWER_X, 2 * TOWER_D, .05), (0, TOWER_Y, BELFRY + .15), edge=0)
    # the clock house
    for turn_, away, wide, window in ((0, TOWER_D, 2 * TOWER_X, False), (pi, TOWER_D, 2 * TOWER_X, True),
                                      (pi / 2, TOWER_X, 2 * TOWER_D, True), (-pi / 2, TOWER_X, 2 * TOWER_D, True)):
        with placed((0, TOWER_Y, 0), turned(0, 0, turn_)):
            with placed((0, -away, 0)):
                house_face(wide, window)
    for y in (y0 - .02, y1 + .02):
        timber("oak", (-TOWER_X - .10, y, 4.95), (TOWER_X + .10, y, 4.95), .12, .10, .010, .06)
    with placed((0, TOWER_Y, 0)):
        plain(hip_roof, "tile", 2.30, 1.76, 4.98, 46, .17, step=.45, seed=9)
    finial(0, TOWER_Y, 5.82, .23)
    dial()
    # the bell
    z = BELFRY - .06
    timber("oak", (-TOWER_X, y0 + .0, z), (TOWER_X, y0 + .0, z), .09, .10, .008, .05)
    with placed((0, y0, 0)):
        lathe("bronze", [(.215, z - .52), (.222, z - .50), (.175, z - .44), (.130, z - .33), (.118, z - .19), (.085, z - .12), (0, z - .11)], sides=28, edge=0)
        tube("iron_forged", (0, 0, z - .12), (0, 0, z - .02), .030, .012, 10, edge=0)
        rod("iron_forged", (0, 0, z - .20), (0, 0, z - .56), .012, 8, edge=0)
        lathe("iron_forged", [(0, z - .60), (.035, z - .57), (0, z - .54)], sides=10, edge=0)


def horseshoe(s):
    """The sign of the yard over both gates."""
    ring = [(r * math.sin(a), r * 1.12 * math.cos(a)) for r, sweep_ in ((.20, 1), (.125, -1)) for a in (sweep_ * 2.55 * (1 - 2 * i / 16) for i in range(17))]
    with placed((s * (GATE_X + .13), 0, 4.30), turned(0, 0, s * pi / 2) @ X90):
        plate("bronze", ring if area(ring) > 0 else ring[::-1], .022, (0, 0, .011), edge=.005, rounds=1)
        for a in (-2.0, -1.4, -.8, .8, 1.4, 2.0):
            nail((.163 * math.sin(a), .182 * math.cos(a), .022), (0, 0, 1), .018)


def make():
    crest()
    goods_gate()
    gates()
    tower()
