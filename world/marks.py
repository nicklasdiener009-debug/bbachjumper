"""Things of the landscape that are worth seeing at both sizes: a mark from afar for who is tall, rooms, galleries and
ground to build on for who is a hand high. Each is written down once, piece by piece: `solid` (build_map.py) makes of it
the boxes that stop a body, world/unreal/marks_look.py what is seen. Metres from its middle, x east, y up, z north.

A piece of the kind "ledge" carries buildings (`Map::bearing` in crates/terrain). Heights keep to three classes for a
builder a twelfth as large (`CLASSES`): a step is walked over, a lip is jumped, a wall is neither, and nothing lies between.
"""
import math
import random

import great_oak

MODELS = "/Game/Made/Brook/Stand/"                        # where unreal/Make/brook.py puts them
# In metres of the land: a step up to here, a lip from .. to, a wall from here on.
CLASSES = (.040, (.050, .088), .125)
RISE, RUN = .036, .060                                     # of a stair for somebody small


class Mark:
    """The pieces of one thing. What `seen` is false for only stops; what `stops` is false for is only looked at."""

    def __init__(self, seed):
        self.pieces, self.lamps, self.springs, self.rng = [], [], [], random.Random(seed)

    def put(self, how, x0, y0, z0, x1, y1, z1, kind, seen=True, stops=True, **more):
        self.pieces.append(dict(how=how, low=(x0, y0, z0), high=(x1, y1, z1), kind=kind, seen=seen, stops=stops, **more))

    def stones(self, x0, y0, z0, x1, y1, z1, kind="stone", **more):
        """Squared stone, laid in courses."""
        self.put("stones", x0, y0, z0, x1, y1, z1, kind, **more)

    def beam(self, x0, y0, z0, x1, y1, z1, kind="timber", **more):
        """One piece of timber, its grain along its longest side."""
        self.put("beam", x0, y0, z0, x1, y1, z1, kind, **more)

    def boards(self, x0, y0, z0, x1, y1, z1, kind="ledge", along="x", **more):
        """A floor of boards that run `along` x or z."""
        self.put("boards", x0, y0, z0, x1, y1, z1, kind, along=along, **more)

    def iron(self, x0, y0, z0, x1, y1, z1, kind="timber", **more):
        self.put("iron", x0, y0, z0, x1, y1, z1, kind, **more)

    def cloth(self, x0, y0, z0, x1, y1, z1, stops=False, **more):
        self.put("cloth", x0, y0, z0, x1, y1, z1, "cover", stops=stops, **more)

    def look(self, how, x, y, z, size=1.0, **more):
        """Only to be seen: moss, fern, rubble, sack, crate, rope, pool and so on (marks_look.py)."""
        self.put(how, x, y, z, x, y, z, None, stops=False, size=size, **more)

    def stairs(self, x, z, way, y0, y1, wide=.34, how="stones", kind="ledge", rise=RISE, run=RUN, floor=None):
        """From the foot at x, z up towards `way` (E, N, W or S), steps of `rise`. `floor`: how low its steps are solid;
        without it each is as thick as two. Returns where it ends."""
        a, b = {"E": (1, 0), "N": (0, 1), "W": (-1, 0), "S": (0, -1)}[way]
        many = math.ceil((y1 - y0) / rise - 1e-9)
        for k in range(many):
            p, q = (x + a * run * k, z + b * run * k), (x + a * run * (k + 1), z + b * run * (k + 1))
            top = y0 + (y1 - y0) * (k + 1) / many
            low = top - rise * 2.2 if floor is None else floor
            self.put(how, min(p[0], q[0]) - abs(b) * wide / 2, low, min(p[1], q[1]) - abs(a) * wide / 2,
                     max(p[0], q[0]) + abs(b) * wide / 2, top, max(p[1], q[1]) + abs(a) * wide / 2, kind, step=True, along="z" if a else "x")
        return x + a * run * many, z + b * run * many

    def lamp(self, x, y, z):
        self.lamps.append((x, y, z))

    def spring(self, x, z):
        """Water to drink on the ground here (`Map::spring`)."""
        self.springs.append((x, z))


def fallen_trunk():
    """An oak that a storm threw long ago, along east and west: a hollow as long as a street, holes to both sides and to the
    sky, and a back worn flat enough to build on, with brackets grown up its side like a stair."""
    m = Mark(1)
    m.put("trunk", *TRUNK_LOW, *TRUNK_HIGH, None, stops=False)
    (x0, _, z0), (x1, top, z1) = TRUNK_LOW, TRUNK_HIGH
    many = 32
    for k in range(many):
        a, b = x0 + (x1 - x0) * k / many, x0 + (x1 - x0) * (k + 1) / many
        middle = (a + b) / 2
        for side in (-1, 1):
            if not any(abs(middle - at) < wide / 2 and s == side for at, wide, s in HOLES):
                lo, hi = sorted((side * .64, side * 1.02))
                m.put("-", a, -.4, lo, b, 1.18, hi, "ledge", seen=False)
            else:
                lo, hi = sorted((side * .64, side * 1.02))
                m.put("-", a, HOLE_HIGH, lo, b, 1.18, hi, "ledge", seen=False)
        if not SKY[0] < middle < SKY[1]:
            m.put("-", a, 1.18, -.86, b, top, .86, "ledge", seen=False)
        else:
            for lo, hi in ((-.86, -.45), (.45, .86)):
                m.put("-", a, 1.18, lo, b, top, hi, "ledge", seen=False)
    # Its root plate, torn up with earth in it: a wall to the east with a gap under it.
    for lo, hi, high in ((-2.1, -1.1, 1.5), (-1.1, -.64, 2.5), (.64, 1.1, 2.6), (1.1, 2.0, 1.7)):
        m.put("-", x1, -.4, lo, x1 + .55, high, hi, "ledge", seen=False)
    m.put("-", x1, 1.18, -.64, x1 + .55, 2.74, .64, "ledge", seen=False)
    # The brackets, from the west end up the south side.
    end, _ = m.stairs(-6.9, -1.20, "E", 0, top, wide=.30, how="bracket", floor=-.1)
    m.put("-", end, top - .08, -1.35, end + .5, top, -.84, "ledge", seen=False)
    m.look("bracket", end + .1, top - .04, -1.10, .8)
    for x, y, z, size in ((-5.2, 0, 1.5, 1), (2.1, 0, -1.6, 1.2), (6.0, 0, 1.7, .9), (-7.9, 0, -.9, 1.1)):
        m.look("fern", x, y, z, size)
    for x, z in ((-3.4, -1.25), (-1.2, 1.3), (3.9, 1.25), (5.1, -1.3)):
        m.look("moss", x, 0, z, 2.2)
    return m


# The trunk's outside: from its broken end in the west to the root plate; its holes: where along it, how wide, which side.
TRUNK_LOW, TRUNK_HIGH = (-7.5, -.5, -1.02), (6.5, 1.62, 1.02)
HOLES, HOLE_HIGH, SKY = ((-3.0, .9, -1), (3.6, 1.3, 1), (.4, .9, -1)), .74, (1.2, 2.6)


def old_wall():
    """What is left of a wall that once went round an estate, along north and south: two faces of stone with a passage for
    the watch between them, its floor half way up still there, and a top wide enough for a yard."""
    m = Mark(2)
    end = 7.0
    outer, inner = .95, .42
    # Both faces with what has fallen out of them: (from, to, how high).
    west = [(-end, -5.2, 1.0), (-5.2, -1.4, 2.3), (-.5, 2.2, 2.3), (2.2, 4.6, 1.2), (4.6, end, 2.3)]
    east = [(-end, -3.4, 2.3), (-3.4, -1.9, 1.2), (-1.9, 1.4, 2.3), (2.3, 5.4, 2.3), (5.4, end, .7)]
    for side, parts in ((-1, west), (1, east)):
        for a, b, high in parts:
            lo, hi = sorted((side * inner, side * outer))
            m.stones(lo, -.4, a, hi, high, b, "ledge", worn=high < 2)
    # Lintels over the two gaps: one goes in by the west, the other out to the east.
    m.stones(-outer, .95, -1.4, -inner, 2.3, -.5, "ledge")
    m.stones(inner, .95, 1.4, outer, 2.3, 2.3, "ledge")
    # The floor of the watch, and where it is gone.
    m.boards(-inner, 1.13, -3.9, inner, 1.20, 1.0, along="x")
    m.boards(-inner, 1.13, 2.6, inner, 1.20, 5.2, along="x")
    for z in (-3.7, -2.1, -.3, .9, 2.8, 5.0):
        m.beam(-inner, 1.00, z - .06, inner, 1.13, z + .06)
    m.boards(-.10, 1.16, 1.0, .10, 1.20, 2.6, along="z")                       # a plank over the gap
    m.stairs(-.15, -6.0, "N", 0, 1.20, wide=.44, floor=-.2)
    m.stairs(.20, 3.02, "N", 1.20, 2.30, wide=.36, floor=None, how="boards")
    # The roof of the passage, whole in the middle: the widest place to build.
    for a, b in ((-3.3, 1.2), (4.85, end)):
        m.stones(-inner, 2.10, a, inner, 2.30, b, "ledge")
    m.boards(-.10, 2.26, 1.2, .10, 2.30, 2.3, along="z", stops=True)
    # Two buttresses, and its stones about it.
    for side, z in ((-1, -3.6), (1, 4.0)):
        for far, high in ((.5, .80), (.95, .42)):
            lo, hi = sorted((side * outer, side * (outer + far)))
            m.stones(lo, -.4, z - .45, hi, high, z + .45, "ledge")
    for k in range(16):
        side = m.rng.choice((-1, 1))
        m.look("rubble", side * m.rng.uniform(1.3, 2.9), 0, m.rng.uniform(-7, 7), m.rng.uniform(.10, .24))
    for x, y, z, size in ((-1.2, 0, 2.9, .9), (1.3, 0, -2.6, 1), (-1.25, 0, -6.0, .8), (.7, 1.2, -2.6, .5)):
        m.look("fern", x, y, z, size)
    for x, y, z in ((-.7, 1.0, -6.1), (.7, .7, 6.2), (-.7, 1.2, 3.4), (1.2, .8, 4.0), (-1.2, .8, -3.6)):
        m.look("moss", x, y, z, 1.8)
    return m


def stump_steps():
    """Brackets that have grown up the stump beside the great oak (`STUMP` in great_oak.py): its stair for somebody small."""
    m = Mark(4)
    _, _, wide, high = great_oak.STUMP
    long = math.ceil(high / RISE) * RUN
    m.stairs(-wide * .93 - long, 0, "E", 0, high, wide=.34, how="bracket", floor=-.1)
    m.look("moss", -wide - .5, 0, .35, 1.4)
    return m


def oak_mill():
    """The saw shed on the bank west of the great oak. Its wheel stands over the brook with its brake jammed; behind it runs
    the old race, a street of timber for somebody small, and the spare takeoff ends in the shed with nothing on it."""
    m = Mark(3)
    # From its middle the brook runs south, `BROOK` metres to the east.
    b = MILL_BROOK
    # The footing and the floor of the shed: two bays, open to the brook.
    for z in (-3.0, 0, 3.0):
        m.stones(-3.3, -.9, z - .25, 1.3, .22, z + .25, "stone")
    m.boards(-3.3, .22, -3.25, 1.3, .30, 3.25, along="x")
    for x in (-3.15, 1.15):
        for z in (-3.1, 0, 3.1):
            m.beam(x - .11, .30, z - .11, x + .11, 2.7, z + .11)
        m.beam(x - .10, 2.7, -3.5, x + .10, 2.92, 3.5)
    for z in (-3.1, 0, 3.1):
        m.beam(-3.6, 2.92, z - .09, 1.6, 3.12, z + .09)
    m.put("roof", -3.9, 3.12, -3.7, 1.9, 4.5, 3.7, None, stops=False)
    for k in range(6):
        m.put("-", -3.9 + k * .48, 3.12 + k * .22, -3.7, 1.9 - k * .48, 3.34 + k * .22, 3.7, "roof", seen=False)
    for z in (-3.1, 0):                                                        # the back wall, one bay still boarded
        m.boards(-3.28, .30, z + .11, -3.20, 2.1, z + 2.99 if z else z + 1.9, "timber", along="z", upright=True)
    # The wheel over the brook, and its axle on two footings.
    wheel, high, mid = 1.75, 1.15, 0.0
    m.put("wheel", b - .45, high - wheel, mid - wheel, b + .45, high + wheel, mid + wheel, None, stops=False)
    for k in range(-3, 4):
        half = math.sqrt(max(.1, wheel ** 2 - (k * .5) ** 2))
        m.put("-", b - .45, high - half, mid + k * .5 - .25, b + .45, high + half, mid + k * .5 + .25, "timber", seen=False)
    m.stones(b - 1.35, -1.6, mid - .35, b - .75, high - .14, mid + .35)
    m.stones(b + .80, -1.6, mid - .35, b + 1.35, high - .14, mid + .35)
    m.beam(-1.9, high - .13, mid - .13, b + 1.3, high + .13, mid + .13)        # the axle goes on into the shed
    # The brake: a beam with a shoe, fallen against the wheel's rim.
    m.beam(b - .74, .55, mid + 1.15, b - .58, .71, mid + 3.0)
    m.iron(b - .76, .50, mid + 1.55, b - .50, .76, mid + 1.75)
    # The takeoff: a pegged wheel on the axle and an upright shaft that ends in the air.
    m.put("cog", -1.25, high - .75, mid - .75, -1.07, high + .75, mid + .75, "timber")
    m.beam(-.92, .30, mid + .62, -.72, 2.6, mid + .82)
    m.put("cog", -1.12, .98, mid + .42, -.52, 1.16, mid + 1.02, "timber", flat=True)
    # The saw bench with its frame, and a log on it.
    m.boards(-2.9, .62, -2.6, -1.9, .70, -.5, along="z")
    for z in (-2.5, -.6):
        m.beam(-2.85, .30, z - .07, -1.95, .62, z + .07)
    m.beam(-2.62, .70, -2.4, -2.18, 1.10, -.7, round=True)
    m.look("sawdust", -2.4, .30, -1.5, .8)
    for z in (-1.1, -1.0):
        m.iron(-2.78, .72, z - .012, -2.02, 1.34, z + .012, blade=True)
    # The race: a trough on trestles from the bank above to the wheel, dry, broken off short of it.
    r0, r1, low = 1.95, 7.4, .96
    m.boards(b - .42, low, r0, b + .42, low + .06, r1, along="z")
    for x, a, c in ((b + .36, r0, r1), (b - .42, r0, 4.30), (b - .42, 4.76, r1)):    # a board is out where the landing is
        m.boards(x, low + .06, a, x + .06, low + .42, c, "timber", along="z", upright=True)
    for z in (2.6, 4.9, 7.1):
        m.beam(b - .62, low - .14, z - .08, b + .62, low, z + .08)
        for x in (b - .56, b + .44):
            m.beam(x, -1.4, z - .07, x + .12, low - .14, z + .07)
    # Its way in for somebody small: a plank from the shed's floor to a landing, steps up to the race.
    m.boards(1.3, .24, 2.3, b - .62, .30, 2.9, along="x")
    _, end = m.stairs(b - .78, 2.9, "N", .30, low + .06, wide=.30, how="boards", floor=None)
    m.boards(b - .95, low, end, b - .42, low + .06, 4.9, along="x")
    # And up to the shed from the land on the far side.
    m.stairs(-5.0 + .34, 2.2, "E", -.06, .30, wide=.50, floor=-.9, run=.135)
    for z in (1.6, 2.5):
        m.look("sack", -2.7, .30, z, .8)
    m.look("crate", -2.6, .30, .7, .7)
    m.look("rope", .6, .30, -2.7, .8)
    for x, z in ((-4.2, -2.0), (1.9, -3.3), (-4.0, 3.9)):
        m.look("fern", x, 0, z, 1)
    m.look("boards_heap", -4.6, 0, -.6, 1)
    m.lamp(-.9, 2.5, 2.2)
    return m


def iron_ridge():
    """A dark split ridge with a furnace under an arch. Somebody small finds the warm flue under the furnace's stonework,
    and up on the east half a windy top, reached by the old incline on which full carts once pulled empty ones back up."""
    m = Mark(5)
    # The two halves of the ridge, split to the ground. The west one is bare rock and climbs to nothing.
    for a, b, south, high in ((-9.0, -6.6, 2.6, 3.4), (-6.6, -3.6, 2.2, 5.6), (-3.6, -1.4, 2.4, 4.4)):
        m.put("crag", a, -.4, south, b, high, 7.0, "crag")
    m.put("crag", 1.4, -.4, 2.4, 9.0, TOP - .25, 7.0, "crag")
    # The top of the east half is flat: the room up here is where the wind is.
    m.stones(1.4, TOP - .25, 2.0, 9.0, TOP, 7.0, "ledge", worn=True)
    for a, b in ((2.0, 3.2), (4.0, 5.4)):
        m.put("crag", a, TOP, 6.2, b, TOP + .9, 7.0, "crag")
    # The incline: a ramp of masonry up the south face, its steps fit for somebody small, with two lines of rail.
    x0, x1 = 6.2, 7.9
    m.stairs((x0 + x1) / 2, FOOT, "N", 0, TOP, wide=x1 - x0, floor=-.2)
    m.put("rails", x0 + .1, 0, FOOT, x1 - .1, TOP, 2.0, None, stops=False)
    # Its two carts: a full one that came down and stands at the foot, an empty one left at the head.
    for x, y, z in ((x0 + .15, 0, FOOT - 1.6), (x0 + .95, TOP, 2.4)):
        m.boards(x, y + .18, z, x + .6, y + .24, z + .9, "timber", along="z")
        for wall in ((x, z, x + .06, z + .9), (x + .54, z, x + .6, z + .9), (x + .06, z, x + .54, z + .06), (x + .06, z + .84, x + .54, z + .9)):
            m.boards(wall[0], y + .24, wall[1], wall[2], y + .56, wall[3], "timber", along="x" if wall[2] - wall[0] > .1 else "z", upright=True)
        for dx in (-.03, .57):
            for dz in (.08, .58):
                m.put("cog", x + dx, y, z + dz, x + dx + .06, y + .24, z + dz + .24, None, stops=False)
        m.put("-", x, y, z, x + .6, y + .18, z + .9, "timber", seen=False)
    m.look("rubble", x0 + .45, .40, FOOT - 1.15, .16)
    # The winding drum over the head of the incline, with its brake.
    for x in (x0 - .10, x1 - .06):
        m.beam(x, TOP, 3.5, x + .16, TOP + 1.3, 3.66)
    m.beam(x0 - .2, TOP + .9, 3.45, x1 + .2, TOP + 1.12, 3.70, round=True)
    m.beam(x0 - .3, TOP + .5, 3.40, x0 - .14, TOP + .66, 4.6)
    # The furnace: a block of stonework with an arch over its mouth and a stack.
    for a, b, south, north, low, high in ((-7.0, -3.0, -3.0, -1.9, -.4, 2.4),      # south of the flue
                                          (-7.0, -5.6, -1.5, 2.0, -.4, 2.4), (-4.4, -3.0, -1.5, 2.0, -.4, 2.4), (-5.6, -4.4, -.9, 2.0, -.4, 2.4),
                                          (-7.0, -3.0, -1.9, -1.5, .32, 2.4), (-5.6, -4.4, -1.5, -.9, .45, 2.4)):
        m.stones(a, low, south, b, high, north, "stone")
    # The flue runs right through, widens half way, and there lies the platform where the sweeper sat.
    m.stones(-5.4, -.1, -1.2, -4.6, .07, -.9, "ledge")
    m.look("sawdust", -5.0, .07, -1.05, .25)
    for x in (-6.0, -4.7):
        m.stones(x, -.4, -3.5, x + .7, 1.6, -3.0, "stone")
    m.stones(-6.0, 1.6, -3.5, -4.0, 2.1, -3.0, "stone")
    m.put("arch", -5.3, 1.24, -3.54, -4.7, 1.6, -3.46, None, stops=False)
    m.stones(-5.6, 2.4, -.2, -4.4, 5.2, 1.0, "stone")
    m.iron(-5.34, .10, -3.04, -4.66, .90, -3.0, "stone")
    m.lamp(-5.0, .35, -1.1)
    # Red spoil from the furnace, tipped in terraces to the west.
    for a, b, south, high in ((-13.0, -9.6, -5.0, .40), (-12.4, -9.6, -2.6, .80), (-11.8, -9.6, -.6, 1.20)):
        m.put("spoil", a, -.4, south, b, high, 3.0, "ledge")
    for z, y0, y1 in ((-5.0, 0, .40), (-2.6, .40, .80), (-.6, .80, 1.20)):
        m.stairs(-10.6, z - math.ceil((y1 - y0) / RISE - 1e-9) * RUN, "N", y0, y1, wide=.5, how="spoil", floor=y0 - .2 if y0 else -.2)
    for x, z, size in ((-3.5, -5.6, .22), (-2.1, -3.8, .16), (.4, -2.4, .24), (3.3, -1.6, .18), (9.6, -2.0, .26), (-12.0, 4.4, .3), (10.2, 4.0, .34)):
        m.look("rubble", x, 0, z, size)
    return m


def stone_viaduct():
    """A viaduct that ends in the air over an unfinished span, by the pale walls of the quarry that fed it. Somebody small
    finds the stair inside its buttress up to the deck, and a roofed cistern that still holds water."""
    m = Mark(6)
    high, deck = DECK, DECK - .35
    # The piers and the half arches that spring from them; the deck on top ends where the masons stopped.
    for x in (-9.6, -4.6, .4):
        m.stones(x - .6, -.4, -.9, x + .6, deck, .9, "stone")
    for a, b in ((-9.0, -5.2), (-4.0, -.2)):
        m.put("arch", a, deck - (b - a) / 2, -.95, b, deck, .95, None, stops=False)
    m.stones(-12.95, deck, -1.0, 2.6, high, 1.2, "ledge")
    m.stones(1.6, deck - .3, -.7, 3.1, deck, .7, "stone", worn=True)            # the first stones of an arch that never closed
    for z in (-1.0, .88):
        m.stones(-12.9, high, z, 2.4, high + .45, z + .12, "stone")
    m.stones(6.6, -.4, -.9, 7.8, 2.4, .9, "stone", worn=True)                   # the next pier, left half built
    for x, z, size in ((3.8, .4, .3), (5.1, -.9, .22), (5.6, 1.3, .18)):
        m.look("rubble", x, 0, z, size)
    # The buttress: a hollow tower against the first pier, in it a stair there, a landing and a stair back up to the deck.
    m.stones(-13.15, -.4, 1.2, -12.95, high, 2.35, "stone")
    m.stones(-13.15, -.4, 2.95, -12.95, high, 3.2, "stone")
    m.stones(-13.15, .7, 2.35, -12.95, high, 2.95, "stone")                      # the door is under this
    m.stones(-8.4, -.4, 1.2, -8.2, high, 3.2, "stone")
    m.stones(-12.95, -.4, 3.0, -8.4, high, 3.2, "stone")
    m.stones(-12.95, -.4, 1.2, -8.4, deck, 1.4, "stone")
    half = high / 2
    m.stairs(-12.4, 2.65, "E", 0, half, wide=.5, floor=-.2)
    m.boards(-12.4 + math.ceil(half / RISE) * RUN, half - .06, 1.4, -8.4, half, 3.0, "ledge", along="z")
    m.stairs(-8.9, 1.75, "W", half, high, wide=.5, how="boards")
    m.boards(-12.95, high - .06, 1.2, -8.9 - math.ceil(half / RISE) * RUN, high, 2.0, "ledge", along="x")
    m.lamp(-10.6, half + .5, 2.2)
    # The cistern under the middle arch: thick walls, a low roof, a door to the south and water inside.
    x0, x1, z0, z1 = -3.9, -1.9, -3.6, -1.5
    for a, b, c, d in ((x0, x0 + .2, z0, z1), (x1 - .2, x1, z0, z1), (x0 + .2, x1 - .2, z1 - .2, z1),
                       (x0 + .2, -3.2, z0, z0 + .2), (-2.6, x1 - .2, z0, z0 + .2)):
        m.stones(a, -.4, c, b, 1.0, d, "stone")
    m.stones(x0, 1.0, z0, x1, 1.2, z1, "ledge")
    m.stones(-3.2, .5, z0, -2.6, 1.0, z0 + .2, "stone")
    m.spring(-2.9, -3.1)                                                      # just inside, so that tall hands reach it too
    m.look("moss", -3.5, 0, -2.0, 1.2)
    m.look("fern", -4.3, 0, -3.0, .8)
    # The quarry's face, cut in benches, pale where it was last worked.
    for k, (a, b, h) in enumerate(((9.0, 10.6, 1.4), (10.6, 12.0, 2.8), (12.0, 13.6, 4.4))):
        for c, d, off in ((-6.5, -2.2, 0), (-2.2, 2.6, .25), (2.6, 7.0, -.2)):
            m.stones(a + off * (k < 2), -.4, c, b + off * (k < 1), h, d, "ledge", worn=True)
    m.stairs(8.6 - math.ceil(1.4 / RISE) * RUN + .4, -5.0, "E", 0, 1.4, wide=.5, floor=-.2)
    for x, z, size in ((8.4, -.5, .26), (8.0, 3.4, .34), (7.6, -3.2, .2), (8.6, 5.8, .3)):
        m.look("rubble", x, 0, z, size)
    # Where carts were unloaded under a roof, and the paved way that went round.
    for x in (2.6, 6.2):
        for z in (-6.2, -3.4):
            m.beam(x - .09, -.4, z - .09, x + .09, 2.2, z + .09)
    m.put("roof", 2.1, 2.2, -6.6, 6.7, 3.1, -3.0, None, stops=False)
    for k in range(5):
        m.put("-", 2.1 + k * .18, 2.2 + k * .18, -6.6, 6.7 - k * .18, 2.38 + k * .18, -3.0, "roof", seen=False)
    m.boards(2.8, -.04, -6.0, 6.0, .03, -3.6, along="x")
    m.look("crate", 3.3, .03, -4.1, .7)
    m.look("sack", 5.4, .03, -5.5, .8)
    for k in range(20):
        x = -12.6 + k * 1.05
        m.stones(x, -.3, -8.4, x + .98, .035, -7.1, "ledge", worn=True)
    return m


def dye_terraces():
    """Cloth bleaching on terraces over a millpond. Somebody small finds the hollow reel shaft above the damp channel and
    the dry loft under the shed's eaves."""
    m = Mark(7)
    # Three terraces, each a wall high, with steps between them at the east end.
    for a, b, high in ((-2.0, 0, .45), (0, 2.0, .90), (2.0, 4.6, 1.35)):
        m.stones(-6.0, -.4, a, 6.0, high, b, "ledge", worn=True)
    for z, y0, y1 in ((-2.0, 0, .45), (0, .45, .90), (2.0, .90, 1.35)):
        m.stairs(6.55, z + .4 - math.ceil((y1 - y0) / RISE - 1e-9) * RUN, "N", y0, y1, wide=.8, floor=y0 - .2)
        m.stones(6.0, -.4, z + .4, 6.95, y1, z + 2.0, "ledge")
    # The drying frames with their lengths of cloth, the dyes' colours on them.
    for z, y in ((-1.0, .45), (1.0, .90)):
        for x in (-5.4, -1.8, 1.8, 5.4):
            m.beam(x - .07, y, z - .07, x + .07, y + 2.4, z + .07)
        m.beam(-5.5, y + 2.4, z - .05, 5.5, y + 2.53, z + .05)
        for k, x in enumerate((-4.6, -3.1, -.8, .9, 2.6, 4.2)):
            m.cloth(x - .55, y + .9 + .25 * (k % 3), z - .01, x + .55, y + 2.4, z + .01, dye=k % 4)
    # The millpond below: a low rim with a gap, and water to drink in it.
    for a, b, c, d in ((-5.0, -2.2, -5.4, -5.2), (-5.0, -2.2, -3.0, -2.8), (-5.0, -4.8, -5.2, -3.0), (-2.4, -2.2, -5.2, -4.1)):
        m.stones(a, -.4, c, b, .07, d, "ledge", worn=True)
    m.spring(-3.6, -4.1)
    m.put("pool", -4.8, 0, -5.2, -2.4, .02, -3.0, None, stops=False)
    # The damp channel that leads from it, and over it the reel shaft: a drum as long as a lane, hollow all through.
    for z in (-4.9, -3.95):
        m.stones(-2.2, -.4, z, 1.6, .06, z + .12, "ledge", worn=True)
    for k, x in enumerate((-1.5, -.3, .9)):
        m.beam(x - .07, -.4, -5.05, x + .07, .52, -4.9)
        m.beam(x - .07, -.4, -3.68, x + .07, .52, -3.53)
    m.boards(-2.0, .40, -5.0, 1.4, .46, -3.6, along="x")
    m.boards(-2.0, .76, -4.8, 1.4, .82, -3.8, along="x")
    for z in (-4.86, -3.80):
        m.boards(-2.0, .46, z, 1.4, .76, z + .06, "timber", along="x", upright=True)
    for x in (-2.0, 1.34):
        m.put("cog", x, .24, -4.75, x + .06, .96, -3.9, None, stops=False)
    # The shed with its loft under the eaves, reached by a stair along its back.
    x0, x1, z0, z1 = 2.6, 6.2, -6.6, -4.2
    for x in (x0, x1):
        for z in (z0, z1):
            m.beam(x - .09, -.4, z - .09, x + .09, 2.2, z + .09)
    m.boards(x0, .04, z0, x1, .06, z1, along="x")
    m.boards(x0, 1.20, z0, x1, 1.26, z1, along="x")
    m.stairs(x0 + .1, z0 - .25, "E", 0, 1.26, wide=.4, floor=-.2)
    m.put("roof", x0 - .4, 2.2, z0 - .5, x1 + .4, 3.3, z1 + .4, None, stops=False)
    for k in range(5):
        m.put("-", x0 - .4 + k * .2, 2.2 + k * .22, z0 - .5, x1 + .4 - k * .2, 2.42 + k * .22, z1 + .4, "roof", seen=False)
    for x, z in ((3.4, -5.2), (4.6, -4.8)):
        m.look("sack", x, 1.26, z, .6)
    m.look("crate", 5.4, .06, -5.0, .7)
    for x, z in ((-5.8, -5.8), (-1.6, -2.7), (.6, -6.1)):
        m.look("fern", x, 0, z, .9)
    return m


def tar_landing():
    """A causeway over black pools with lanterns, and a pitch barrel on trestles. Somebody small finds the barge landing
    under the planks, out of sight of anybody who is tall."""
    m = Mark(8)
    # The causeway: stone, a step high, with lamp posts.
    for k in range(16):
        x = -9.0 + k * 1.15
        m.stones(x, -.4, 2.0, x + 1.1, .035, 4.4, "ledge", worn=True)
    for x in (-8.6, -4.0, .6, 5.2, 8.6):
        m.beam(x - .06, -.4, 4.4, x + .06, 1.6, 4.52)
        m.iron(x - .10, 1.6, 4.36, x + .10, 1.86, 4.56)
        m.lamp(x, 1.5, 4.2)
    for x0, z0, x1, z1 in ((-10.5, -6.5, -7.0, -2.0), (2.8, -6.4, 6.8, -3.4), (-6.5, 5.2, -1.5, 8.0)):
        m.put("pool", x0, 0, z0, x1, .02, z1, None, stops=False, of="Tar")
    # The planks of the landing over the water's edge, a man's knee high, and the hidden quay beneath them.
    m.boards(-6.0, .50, -2.4, 3.0, .56, 2.0, along="x")
    for x in (-5.8, -3.6, -1.4, .8, 2.8):
        for z in (-2.2, 0, 1.8):
            m.beam(x - .07, -.6, z - .07, x + .07, .50, z + .07)
    m.stairs(3.0 + math.ceil(.56 / RISE) * RUN, .6, "W", 0, .56, wide=.6, floor=-.2)
    for a in (-4.6, -2.4, -.2):
        m.boards(a, -.04, -1.9, a + 1.4, .035, -.5, along="x")
        m.look("rope", a + .4, .035, -1.2, .6)
    m.look("sack", -3.3, .035, -1.0, .6)
    m.look("crate", 1.4, .035, -1.4, .5)
    # A barge drawn up beside it, its hold open.
    m.boards(-5.0, -.4, -4.4, 2.0, .035, -2.9, "ledge", along="x")
    for x0, x1, z in ((-5.0, 2.0, -4.46), (-5.0, -2.0, -2.96), (-1.0, 2.0, -2.96)):       # a gap to step in by
        m.boards(x0, .035, z, x1, .62, z + .10, "timber", along="x", upright=True)
    for x in (-5.06, 2.0):
        m.boards(x, .035, -4.4, x + .08, .62, -2.9, "timber", along="z", upright=True)
    # The sealed barrel of pitch on its trestles, high over the quay.
    for x in (3.9, 5.7):
        for z in (-2.4, -.6):
            m.beam(x - .09, -.4, z - .09, x + .09, 1.5, z + .09)
        m.beam(x - .12, 1.5, -2.6, x + .12, 1.7, -.4)
    m.put("cask", 3.6, 1.7, -2.5, 6.0, 3.3, -.5, None, stops=False)
    m.put("-", 3.7, 1.7, -2.4, 5.9, 3.2, -.6, "timber", seen=False)
    for x, z in ((-7.8, -1.0), (-7.0, -3.6), (7.0, -2.8), (3.6, 1.0), (-8.6, .8), (8.0, .6)):
        m.look("fern", x, 0, z, 1.1)
    for x, z in ((-7.2, -2.4), (5.4, -4.2), (.2, -5.6)):
        m.look("moss", x, 0, z, 1.8)
    return m


def slab(m, x0, z0, x1, z1):
    """A flat stone, a step high, on which something small is to be seen."""
    m.stones(x0, -.3, z0, x1, .035, z1, "ledge", worn=True)


def line(m, x0, y0, z0, x1, y1, z1):
    """A mark cut or stained into something: only to be seen."""
    m.iron(x0, y0, z0, x1, y1, z1, stops=False, blade=True)


def trace_foresters():
    """The measure at which the foresters marked timber, cut at two heights; below it tiny parallel saw marks that stop at
    a brass impression. Whoever is tall reads the two cuts, whoever is small the saw."""
    m = Mark(11)
    m.beam(-.5, -.4, -.08, -.34, 1.8, .08)
    for y in (.58, 1.27):
        line(m, -.505, y, -.085, -.335, y + .025, .085)
    slab(m, -.1, -.35, .6, .35)
    for k in range(6):
        line(m, -.02, .035, -.22 + k * .08, .36, .038, -.214 + k * .08)
    m.put("disc", .38, .035, -.08, .52, .05, .06, None, stops=False)
    m.look("moss", -.62, 0, .2, .7)
    return m


def trace_under_mountain():
    """A bell hung from a frame nobody squared, and on the stone below a key sheared through and a second pin drawn out
    clean: one broke, the other was taken."""
    m = Mark(12)
    for x in (-.55, .38):
        m.beam(x, -.4, -.08, x + .17, 1.55, .08, round=True)
    m.beam(-.7, 1.55, -.09, .72, 1.75, .09, round=True)
    m.put("bell", -.22, 1.05, -.22, .22, 1.50, .22, None, stops=False)
    slab(m, -.35, -.75, .45, -.25)
    line(m, -.22, .035, -.55, -.04, .062, -.50)
    m.iron(-.04, .035, -.545, -.025, .072, -.505, stops=False, blade=True)         # the ragged end
    line(m, .01, .035, -.50, .10, .060, -.455)
    m.put("disc", -.30, .035, -.56, -.22, .055, -.48, None, stops=False)
    m.put("beam", .20, .035, -.52, .40, .058, -.497, None, stops=False)            # the pin, whole and smooth
    m.put("disc", .38, .035, -.54, .43, .066, -.48, None, stops=False)
    return m


def trace_echo():
    """A water line runs above the highest flood and on under a small arch; beside it the ground swells over a dry chamber,
    with steps up into it for who is small."""
    m = Mark(13)
    for x in (-1.0, -.35):
        m.stones(x, -.4, -.28, x + .22, 1.0, .28, "stone")
    m.stones(-1.05, 1.0, -.32, -.08, 1.18, .32, "stone")
    m.put("arch", -.78, .745, -.30, -.35, .96, .30, None, stops=False)
    for x in (-1.0, -.35):
        line(m, x - .004, .70, -.285, x + .224, .722, .285)
    # The mound: walls round a chamber, its floor above the line a hand-high flood would reach.
    for a, b, c, d in ((.15, .35, -.55, .55), (1.15, 1.35, -.55, .55), (.35, 1.15, .35, .55)):
        m.stones(a, -.4, c, b, .55, d, "stone", worn=True)
    m.stones(.15, .55, -.55, 1.35, .70, .55, "ledge", worn=True)
    m.stairs(.75, -.55, "N", 0, .08, wide=.34, floor=-.2)
    m.stones(.35, -.4, -.55 + 3 * RUN, 1.15, .08, .35, "ledge")
    m.put("disc", .62, .08, .05, .88, .097, .31, None, stops=False)
    m.look("moss", 1.45, 0, .1, 1.1)
    return m


def trace_flax():
    """Cloth hung so that its lengths count like the strokes of hours, and on a stone a loom's card with one tooth gone:
    not broken off, left out."""
    m = Mark(14)
    for x in (-1.0, .92):
        m.beam(x, -.4, -.06, x + .08, 2.0, .06)
    m.beam(-1.04, 2.0, -.05, 1.04, 2.13, .05)
    x = -.88
    for count, dye in ((1, 0), (2, 1), (3, 2)):
        for _ in range(count):
            m.cloth(x, 1.1, -.008, x + .13, 2.0, .008, dye=dye)
            x += .18
        x += .14
    slab(m, -.35, -.72, .35, -.28)
    m.boards(-.24, .035, -.62, .24, .055, -.46, "timber", stops=False)
    for k in range(9):
        if k != 6:
            line(m, -.22 + k * .052, .055, -.46, -.19 + k * .052, .062, -.40)
    for k in range(5):
        for r in range(2):
            m.put("disc", -.18 + k * .08, .055, -.59 + r * .07, -.155 + k * .08, .058, -.565 + r * .07, None, stops=False)
    return m


def trace_drowned():
    """Two posts with the water's stain higher on the sheltered side than on the open one, and a by-pass gate that stands
    open, its bell still hanging: it was opened first."""
    m = Mark(15)
    for x, high in ((-1.0, .92), (-.45, .52)):
        m.beam(x, -.4, -.08, x + .16, 1.35, .08)
        for k, y in enumerate((high, high - .09, high - .22)):
            line(m, x - .004, y, -.085, x + .164, y + .02 - .005 * k, .085)
    for x in (.2, .82):
        m.beam(x, -.4, -.08, x + .14, 1.1, .08)
    m.beam(.16, 1.1, -.07, 1.0, 1.23, .07)
    m.boards(.34, .55, -.03, .82, .97, .03, "timber", upright=True)                  # the gate, drawn up
    m.put("bell", .46, .24 + .66, .10, .64, 1.10, .28, None, stops=False)
    m.stones(.20, -.3, -.75, .34, .035, .75, "stone", worn=True)
    m.stones(.82, -.3, -.75, .96, .035, .75, "stone", worn=True)
    m.put("disc", 1.05, 0, -.1, 1.25, .12, .1, None, stops=False)                   # the winding peg
    return m


def stamp(m, district):
    """A district's stamp as a relief on a small stone: nested wedge, broken border, divided wheel, paired axle, hanging
    drop. Shapes only, none of them a crest sign."""
    m.stones(-.95, -.3, -.85, -.60, .03, -.50, "ledge", worn=True)
    at = lambda x0, z0, x1, z1: line(m, -.775 + x0, .03, -.675 + z0, -.775 + x1, .042, -.675 + z1)
    if district == 0:                                                               # nested wedge
        for size in (.14, .07):
            for k in range(6):
                w = size * (1 - k / 6)
                at(-w, -size / 2 + k * size / 6, -w + .02, -size / 2 + (k + 1) * size / 6)
                at(w - .02, -size / 2 + k * size / 6, w, -size / 2 + (k + 1) * size / 6)
            at(-size, -size / 2 - .015, size, -size / 2)
    elif district == 1:                                                             # broken border
        for a, b, c, d in ((-.13, -.13, .13, -.11), (-.13, .11, -.02, .13), (.05, .11, .13, .13), (-.13, -.11, -.11, .11), (.11, -.11, .13, .11)):
            at(a, b, c, d)
    elif district == 2:                                                             # divided wheel
        m.put("disc", -.915, .03, -.815, -.635, .036, -.535, None, stops=False)
        at(-.14, -.012, .14, .012)
        at(-.012, -.14, .012, .14)
    elif district == 3:                                                             # paired axle
        at(-.14, -.01, .14, .01)
        for x in (-.09, .09):
            m.put("disc", -.825 + x, .03, -.725, -.725 + x, .046, -.625, None, stops=False)
    else:                                                                           # hanging drop
        at(-.01, .02, .01, .14)
        m.put("disc", -.835, .03, -.765, -.715, .045, -.645, None, stops=False)
        at(-.025, -.02, .025, .03)


# What a tall eye reads at the other twenty-five clocks, and what a small one does. Each stands for the five named places'
# kinds of thing, but no pair of the twenty-five is theirs or another's.
def measure(m, n):
    m.beam(-.5, -.4, -.08, -.34, 1.8, .08)
    for k in range(2 + n % 3):
        line(m, -.505, .45 + k * .31 + n % 4 * .03, -.085, -.335, .475 + k * .31 + n % 4 * .03, .085)


def bell_frame(m, n):
    for x in (-1.1, -.17):
        m.beam(x, -.4, -.08, x + .17, 1.55, .08, round=True)
    m.beam(-1.25, 1.55, -.09, .17, 1.75, .09, round=True)
    for x in ((-.55,), (-.78, -.32))[n % 2]:
        m.put("bell", x - .18, 1.10, -.18, x + .18, 1.50, .18, None, stops=False)


def water_line(m, n):
    for x in (-1.0, -.35):
        m.stones(x, -.4, -.28, x + .22, 1.0, .28, "stone")
        line(m, x - .004, .52 + n % 4 * .09, -.285, x + .224, .542 + n % 4 * .09, .285)
    m.stones(-1.05, 1.0, -.32, -.08, 1.18, .32, "stone")


def hung_cloth(m, n):
    for x in (-1.5, -.08):
        m.beam(x, -.4, -.06, x + .08, 2.0, .06)
    m.beam(-1.54, 2.0, -.05, .04, 2.13, .05)
    for k in range(3 + n % 4):
        m.cloth(-1.36 + k * .2, 1.0 + k % 2 * .2, -.008, -1.23 + k * .2, 2.0, .008, dye=(n + k // 2) % 3)


def raised_gate(m, n):
    for x in (-.95, -.33):
        m.beam(x, -.4, -.08, x + .14, 1.1, .08)
    m.beam(-.99, 1.1, -.07, -.15, 1.23, .07)
    rise = .25 + n % 3 * .14                                                        # how far it was drawn up
    m.boards(-.81, rise, -.03, -.33, rise + .42, .03, "timber", upright=True)


def saw_cuts(m, n):
    for k in range(5 + n % 3):
        line(m, -.18, .035, -.70 + k * .055, .16, .038, -.694 + k * .055)
    m.put("disc", .22, .035, -.56, .36, .05, -.42, None, stops=False)


def sheared_key(m, n):
    line(m, -.22, .035, -.55, -.04, .062, -.50)
    m.iron(-.04, .035, -.545, -.025, .072, -.505, stops=False, blade=True)
    line(m, .01, .035, -.50, .10, .060, -.455)
    for k in range(1 + n % 2):
        m.put("beam", .18, .035, -.52 - k * .11, .38, .058, -.497 - k * .11, None, stops=False)
        m.put("disc", .36, .035, -.54 - k * .11, .41, .066, -.48 - k * .11, None, stops=False)


def dry_step(m, n):
    m.stones(-.22, .035, -.38, .22, .07, -.30, "ledge", worn=True)
    m.stones(-.22, .035, -.30, .22, .105, -.24, "ledge", worn=True)
    m.put("disc", -.08, .105, -.33, .08, .12, -.17, None, stops=False)              # the lid over what lies under
    line(m, -.3 + n % 3 * .2, .035, -.72, -.26 + n % 3 * .2, .05, -.45)


def loom_card(m, n):
    m.boards(-.24, .035, -.62, .24, .055, -.46, "timber", stops=False)
    for k in range(9):
        if k != 1 + n % 7:
            line(m, -.22 + k * .052, .055, -.46, -.19 + k * .052, .062, -.40)


def stain_posts(m, n):
    for x, high in ((-.2, .16 + n % 3 * .02), (.08, .07)):
        m.beam(x, -.3, -.62, x + .07, .24, -.55)
        line(m, x - .003, high, -.623, x + .073, high + .012, -.547)
    m.put("disc", .22, .035, -.52, .34, .075, -.40, None, stops=False)


def tally(m, n):
    for k in range(4 + n % 5):
        m.put("disc", -.2 + k % 5 * .085, .035, -.62 + k // 5 * .09, -.16 + k % 5 * .085, .075, -.58 + k // 5 * .09, None, stops=False)
    line(m, -.22, .035, -.50, .2, .04, -.47)


TALL = (measure, bell_frame, water_line, hung_cloth, raised_gate)
SMALL = (saw_cuts, sheared_key, dry_step, loom_card, stain_posts, tally)
# (clock, district): the order of content/source/guild_clocks.txt.
CLOCKS = [(name, district) for district, names in enumerate((
    "wreckers beacon pilgrim deep_hall hammer under_mountain", "masons spring echo shepherds white_cave garnet",
    "flax harvest bleachers red_vat quicksilver mirror", "lantern drowned pitch wax blackfire salt",
    "foresters sawyers wheelwrights silkworm carvers amber")) for name in names.split()]
NAMED = {"foresters": trace_foresters, "under_mountain": trace_under_mountain, "echo": trace_echo, "flax": trace_flax, "drowned": trace_drowned}
# The diagonal is left to the named five: tall and small of one kind only there.
PAIRS = [(t, s) for s in range(6) for t in range(5) if s != t]


def traces():
    """One maker for each of the thirty clocks."""
    makers, number = [], 0
    for clock, district in CLOCKS:
        if clock in NAMED:
            def make(named=NAMED[clock], district=district):
                m = named()
                stamp(m, district)
                return m
        else:
            def make(pair=PAIRS[number], number=number, district=district):
                m = Mark(20 + number)
                slab(m, -.35, -.75, .45, -.22)
                TALL[pair[0]](m, number)
                SMALL[pair[1]](m, number)
                stamp(m, district)
                return m
            number += 1
        make.__name__ = "trace_" + clock
        makers.append(make)
    return makers


TOP, FOOT, DECK = 4.8, -6.0, 4.2
MILL_BROOK = 3.0

def quarry_arch():
    """A dry chamber cut back into a quarry step, for who is a hand high: a paved floor, a roof that closes in two steps,
    a mouth to the south and a hole in the roof for daylight. Room inside for a saw line; too low for a tall body."""
    m = Mark(13)
    m.stones(-3.2, -.4, -3.0, 3.2, .01, 2.6, "ledge")                           # the paving, in and before the mouth
    for x0, x1 in ((-3.0, -2.5), (2.5, 3.0)):                                   # the side walls
        m.stones(x0, -.4, -2.4, x1, .8, 2.0, "stone")
    m.stones(-3.0, -.4, 2.0, 3.0, .8, 2.5, "stone")                             # the back
    for x0, x1 in ((-2.5, -.6), (.6, 2.5)):                                     # the front, each side of the mouth
        m.stones(x0, -.4, -2.4, x1, .8, -2.0, "stone")
    m.stones(-3.0, .8, -2.4, -1.8, .95, 2.5, "stone")                           # the roof closes in two steps
    m.stones(1.8, .8, -2.4, 3.0, .95, 2.5, "stone")
    m.stones(-3.0, .95, -2.4, -1.0, 1.1, 2.5, "stone")
    m.stones(1.0, .95, -2.4, 3.0, 1.1, 2.5, "stone")
    m.stones(-.6, .72, -2.4, .6, 1.1, -2.0, "stone")                            # the lintel over the mouth
    m.put("arch", -.62, .42, -2.46, .62, 1.04, -2.38, None, stops=False)
    # The cap, with the daylight hole left in it and a low collar round the hole.
    for a, b, c, d in ((-3.0, .2, -2.4, 2.5), (.6, 3.0, -2.4, 2.5), (.2, .6, -2.4, .4), (.2, .6, .8, 2.5)):
        m.stones(a, 1.1, c, b, 1.3, d, "ledge")
    for a, b, c, d in ((.1, .2, .3, .9), (.6, .7, .3, .9), (.2, .6, .3, .4), (.2, .6, .8, .9)):
        m.stones(a, 1.3, c, b, 1.5, d, "stone")
    # The quarry's face behind, cut in benches, and what was left lying.
    for c, d, high in ((2.5, 3.4, 1.7), (3.4, 4.4, 2.5)):
        for a, b, off in ((-3.6, -1.2, 0), (-1.2, 1.4, .16), (1.4, 3.6, -.14)):
            m.stones(a, -.4, c, b, high + off, d, "stone", worn=True)
    for x, z, size in ((-3.9, -1.6, .34), (3.8, -.4, .28), (3.6, -2.8, .22), (-3.7, 2.2, .3)):
        m.look("rubble", x, 0, z, size)
    m.look("moss", -2.0, 1.3, 1.4, 1.6)
    m.look("fern", -3.9, 0, -2.9, .8)
    m.lamp(-1.6, .6, 1.2)
    return m


MARKS = {make.__name__: make for make in (fallen_trunk, old_wall, stump_steps, oak_mill, iron_ridge, stone_viaduct, dye_terraces, tar_landing, *traces(), quarry_arch)}


def solid(mark, thing):
    """Its boxes and lamps, put into a `Thing` of places_blocks.py."""
    for p in mark.pieces:
        if p["stops"]:
            (x0, y0, z0), (x1, y1, z1) = p["low"], p["high"]
            thing.box(p["kind"], x0, z0, x1, z1, y0, y1)
    for x, y, z in mark.lamps:
        thing.lamp(x, z, y)
    for x, z in mark.springs:
        thing.spot("spring", x, z, 0)
