"""Where the fodder comes in: the belt from the south ends over a coopered manger outside the kerb, out of which the horse
eats in passing. Two oak wings guide what falls. Between them hangs a flap that nods with every load, so that nothing flies
into the ring. The fodder in the manger rises and sinks with what is left.
"""
import kit
from hearth import dial, drive
from hearth import frame as smith
from horse_mill.sizes import *
from parts.shared import *
from power.common import belt_in

LONG = 2.30                                     # the manger, west to east
MID, HIGH, ROUND = -4.040, .580, .235           # middle of its round bottom (y, z) and its radius inside
THICK = .030
LIP, BACK = .820, .715                          # upper edges: to the horse, below the belt
FLAP = (-3.885, 1.235)                          # its hinge (y, z)
WING = .432


def bowl(more=0.0):
    """The inner line of the manger from its back edge under the round to the front lip, moved out by `more`."""
    r = ROUND + more
    line = [(MID - r, BACK), (MID - r, HIGH + .06)]
    line += [(MID - r * math.cos(a), HIGH - r * math.sin(a)) for a in (pi * i / 8 for i in range(9))]
    return line + [(MID + r + .008, HIGH + .115), (MID + r + .030, LIP)]


def trefoil(y, z, size, turn=pi / 2):
    """The outline of three leaves round a middle, for holes in boards."""
    return flat([(y + size * (.56 * math.cos(a) + .50 * math.cos(a + t)), z + size * (.56 * math.sin(a) + .50 * math.sin(a + t)))
                 for a in (turn + 2 * pi * i / 3 for i in range(3)) for t in (2.02 * (2 * j / 8 - 1) for j in range(9))])


def staves():
    inner, outer = bowl(), bowl(THICK)
    for i in range(len(inner) - 1):
        a, b, c, e = V(inner[i]), V(inner[i + 1]), V(outer[i + 1]), V(outer[i])
        g = (b - a).normalized() * .0008
        shape = [a + g, b - g, c - g, e + g]
        shape = [(p.x, p.y) for p in shape]
        plate("oak", shape if area(shape) > 0 else shape[::-1], LONG, (0, 0, 0), SIDE, edge=.0025, rounds=1, grain=2)
    y, z = bowl(THICK / 2)[-1]                  # a rail of iron where the horse rubs the edge
    sweep("iron_forged", [(-LONG / 2 - .03, y, z + .003), (LONG / 2 + .03, y, z + .003)], [(-.021, 0), (.021, 0), (.019, .007), (.010, .011), (-.010, .011), (-.019, .007)], edge=0)
    for x in (-1.02, -.47, .47, 1.02):          # forged bands, drawn to a leaf in front
        line = [V((x, p, q)) for p, q in bowl(THICK + .0035)]
        smith.forged(line, (1, 0, 0), smith.drawn(.034, 1.35, .06), .007)
        for p, q, way in ((*bowl(THICK + .007)[-2], (0, 1, .1)), (*bowl(THICK + .007)[1], (0, -1, 0))):
            drive.nail((x, p, q), towards(way), .018)


def ends():
    """Each end is one carved board that goes down to a stone and is the manger's leg."""
    for s in (-1, 1):
        r = ROUND + THICK + .045
        half = [(.215, .110), (.215, .165), (.180, .200), (.135, .235), (.125, .285), (.165, .350), (.225, .410), (r - .010, .500), (r, HIGH)]
        front = half + [(r + .012, HIGH + .115), (r + .045, LIP + .010), (r + .040, LIP + .040), (r + .010, LIP + .060), (r - .055, LIP + .050), (r - .13, LIP - .012), (.06, LIP - .075), (-.10, BACK + .008)]
        back = [(-r, BACK + .012), (-r, HIGH)] + [(-y, z) for y, z in half[-2::-1]]
        foot = [(-.13, .110), (-.095, .150), (0, .185), (.095, .150), (.13, .110)]
        shape = flat([(MID + y, z) for y, z in front + back + foot])
        plate("oak", shape if area(shape) > 0 else shape[::-1], .058, (s * (LONG / 2 + .029), 0, 0), SIDE, holes=[trefoil(MID, .400, .062)], edge=.006, rounds=1, grain=1)
        x = s * (LONG / 2 + .029)
        drive.stack("stone_cut", [(0, 0), (0, .078), (.012, .096), (.012, .110)], .190, .560, (x, MID, 0), edge=.006)
        for y, z in ((MID - .19, HIGH), (MID + .19, HIGH)):
            drive.bolt((x + s * .029, y, z), towards((s, 0, 0)), .024)
    timber("oak", (-LONG / 2, MID, .235), (LONG / 2, MID, .235), .060, .085, .010, .10)       # a rail ties the two boards
    for x in (-.47, .47):                       # saddles on it carry the round bottom
        r = ROUND + THICK + .007
        arc = [(MID + r * math.sin(a), HIGH - r * math.cos(a)) for a in (-.62 + 1.24 * i / 8 for i in range(9))]
        shape = [(MID - .060, .2775), (MID + .060, .2775), (MID + .080, .335)] + arc[::-1] + [(MID - .080, .335)]
        plate("oak_dark", flat(shape), .055, (x, 0, 0), SIDE, edge=.004, rounds=1, grain=1)


def wings():
    """Two carved boards from the cheeks of the belt over the manger, with the axle of the flap."""
    for s in (-1, 1):
        rise = lambda t: (-4.52 + .56 * t, .955 + .295 * (t * t * (3 - 2 * t)))      # the upper edge climbs in one soft line
        head = [(-3.885 + .052 * math.cos(a), 1.235 + .052 * math.sin(a)) for a in (math.radians(140 - 215 * i / 10) for i in range(11))]
        line = [rise(i / 10) for i in range(10)] + head + [(-3.852, 1.150), (-3.868, 1.060), (-3.872, .960), (-3.850, .860), (-3.812, .790), (-3.808, .745), (-3.842, .712), (-3.90, .705), (-4.16, .705), (-4.225, .722), (-4.290, .762), (-4.330, .772), (-4.52, .772)]
        holes = [trefoil(-4.045, .985, .078, pi / 2), circle(.019, 14, (-3.985, 1.125))]
        plate("oak", line if area(line) > 0 else line[::-1], .032, (s * WING, 0, 0), SIDE, holes=holes, edge=.005, rounds=1, grain=0)
        # a flat iron along the climbing edge, nailed
        edge_ = [V((s * WING, y, z + .0025)) for y, z in (rise(i / 10) for i in range(10))]
        smith.forged(edge_, (1, 0, 0), .030, .005, edge=.001)
        for i in (1, 4, 7):
            drive.nail(edge_[i] + V((0, 0, .0025)), towards((0, -.3, 1)), .013)
        for y, z in ((-4.44, .84), (-4.44, .94)):   # bolts into the belt's cheek, with a block between
            drive.bolt((s * (WING + .017), y, z), towards((s, 0, 0)), .026)
        box("oak_dark", (WING - .017 - .3765, .10, .17), (s * (WING - .017 + .3765) / 2, -4.44, .865), edge=.003, rounds=1)
        # an iron foot stands on the back edge of the manger
        smith.forged([V((s * (WING + .020), -4.205, .930)), V((s * (WING + .020), -4.205, .760)), V((s * (WING + .020), MID - ROUND - THICK - .005, .680)), V((s * (WING + .020), MID - ROUND - THICK - .005, .600))], (1, 0, 0), .030, .007)
        drive.nail((s * (WING + .020), MID - ROUND - THICK - .009, .625), towards((0, -1, 0)), .016)
        lathe("bronze", [(.0095, 0), (.024, 0), (.024, .006), (.016, .012), (.0095, .012)], (s * (WING + .017), *FLAP), towards((s, 0, 0)), sides=16)


def flap():
    y, z = FLAP
    with moving("flap", (0, y, z), swings="flap"):
        rod("steel", (-WING - .050, 0, 0), (WING + .050, 0, 0), .0092, 14)
        for s in (-1, 1):
            lathe("iron_forged", [(.0, 0), (.015, 0), (.015, .010), (.010, .015), (0, .016)], (s * (WING + .034), 0, 0), towards((s, 0, 0)), sides=12)
        half, drop = WING - .024, .320
        for i in range(5):                      # five boards whose lower ends are cut to points
            a, b = -half + 2 * half * i / 5 + .001, -half + 2 * half * (i + 1) / 5 - .001
            w = b - a
            shape = [(a, -.020), (a, -drop)] + [(a + w * t, -drop - .050 * math.sin(pi * t) ** .8) for t in (.15, .3, .5, .7, .85)] + [(b, -drop), (b, -.020)]
            plate("oak", shape if area(shape) > 0 else shape[::-1], .016, (0, 0, 0), FRONT, edge=.002, rounds=1, grain=1)
        for x in (-.26, .26):                   # hinges: a strap round the axle, a leaf on the boards
            for t in (-1, 1):
                leaf = [(-.017, .010), (.017, .010), (.014, -.200), (.022, -.222), (.018, -.245), (0, -.275), (-.018, -.245), (-.022, -.222), (-.014, -.200)]
                plate("iron_forged", [(x + p, q) for p, q in leaf][::-1], .005, (0, t * .0108, 0), FRONT, edge=.001, rounds=1)
                for q in (-.06, -.14, -.235):
                    drive.nail((x, t * .0132, q), towards((0, t, 0)), .013)
            tube("iron_forged", (x - .018, 0, 0), (x + .018, 0, 0), .0155, .009, 14, .001, rounds=1)
        # outside, a short arm with a bronze weight brings it back
        x = WING + .042
        sweep("iron_forged", [(x, 0, 0), (x, -.02, -.10), (x, -.03, -.16)], rect(.009, .016), edge=.001)
        lathe("bronze", [(0, -.030), (.014, -.026), (.026, -.010), (.028, .004), (.022, .018), (.010, .026), (0, .028)], (x, -.034, -.185), sides=16)


def fodder():
    """What is left to eat: at rest nearly nothing, `rise` higher when the manger is full."""
    d = random.Random(11)
    with moving("fodder", (0, MID, .455), motion="level", axis="z", rise=.27):
        nx, ny, half, w = 46, 8, LONG / 2 - .010, .208
        def top(x, y):
            bank = 1 - (y / w) ** 2
            return .010 + .050 * bank * (.65 + .35 * math.cos(x * 5.1 + 1)) + .012 * math.sin(x * 23 + y * 31) * bank + d.uniform(-.006, .006) * (bank > .1)
        points = [(-half + 2 * half * i / nx, -w + 2 * w * j / ny) for i in range(nx + 1) for j in range(ny + 1)]
        points = [(x, y, top(x, y)) for x, y in points]
        faces = [(i * (ny + 1) + j, (i + 1) * (ny + 1) + j, (i + 1) * (ny + 1) + j + 1, i * (ny + 1) + j + 1) for i in range(nx) for j in range(ny)]
        finish(raw(points, faces), "rope", None, 0, grain=0)
        for _ in range(230):                    # loose stalks
            x, y, a, long = d.uniform(-half + .08, half - .08), d.uniform(-w + .07, w - .07), d.uniform(0, pi), d.uniform(.07, .15)
            way = V((math.cos(a), math.sin(a) * .5, d.uniform(-.12, .25))).normalized()
            m = V((x, y, .016 + .050 * (1 - (y / w) ** 2)))
            side_ = way.cross(V((0, 0, 1))).normalized() * .0022
            p, q, mid = m - way * long / 2, m + way * long / 2, m + V((0, 0, .008))
            finish(raw([p - side_, p + side_, mid + side_, mid - side_, q + side_, q - side_], [(0, 1, 2, 3), (3, 2, 4, 5)]), "rope", None, 0, grain=0)


def lantern_arm(foot, way, z, name):
    """A lantern on a forged arm, z the height of its plate."""
    across = V((-way.y, way.x, 0))
    out = lambda r, up: foot + way * r + V((0, 0, z + up))
    plate("iron_forged", [(-.018, -.12), (.018, -.12), (.024, 0), (.018, .12), (0, .15), (-.018, .12), (-.024, 0)], .007, out(.003, 0), Matrix((across, V((0, 0, 1)), across.cross(V((0, 0, 1))))).transposed().to_4x4(), edge=.0015, rounds=1)
    for up in (-.08, .09):
        drive.nail(out(.0065, up), towards(way), .018)
    arm = [out(.004 + .010 * i, .03 + .0008 * i) for i in range(3)] + [out(.05 + .16 * i / 5, .032 + .020 * math.sin(pi / 2 * i / 5)) for i in range(6)]
    arm += [V(q) for q in scroll(out(.225, .052), way, V((0, 0, -1)), .026, 1.1, 12, .4)]
    smith.forged(arm, across, .016, smith.thin_end(.010))
    smith.forged([out(.004, -.09), out(.05, -.080), out(.105, -.030), out(.145, .038)], across, .013, .008)
    dial.lantern(tuple(out(.180, .022)))
    kit.marks.pop()                             # its light gets a name of our own
    mark(name, tuple(out(.180, -.190)))


def lights():
    """One on the gate of the fodder, one at the gear in the west."""
    way = V((-1, 0, 0))
    lantern_arm(V((-.77, -4.66, 0)), way, 1.62, "light_1")
    lantern_arm(V((UPRIGHT, -TIE_Y - .0575, 0)), V((0, -1, 0)), 2.36, "light_2")


def make():
    belt_in(5, .75, surface="oak")
    staves()
    ends()
    wings()
    flap()
    fodder()
    lights()
