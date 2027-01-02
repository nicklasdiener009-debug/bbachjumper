"""The fractionating tower, 9 x 9 x 24 m. Three swelling copper drums, each slimmer than the one below, stand on a round fire
of cut stone. Each gives one product along a bough to a ball of glass on a pole of its own: lamp oil high in the north-west,
heavy oil in the middle in the north-east, pitch low in the south-east. In every ball it drips from a spout. The ball of the
tap that is open stands full, its valve wheel is raised and a lantern burns on it; the dial in front points to it.

Potash comes by belt from the south into the foot, raw oil by pipe; the western shaft pumps it up into the lowest drum. The
eastern shaft turns an upright spindle to the crown with its three flying balls. Pitch sets in the chute to the belt in the north.
"""
from blast_works.thrift import diet
from parts.machine import *
from parts.works import *
from scipy.interpolate import PchipInterpolator
from fractionating_tower.way import *
from power.common import bearing, pipe as tube_, pipe_end

SAME = {"oak_dark": "oak", "steel": "iron_forged", "heart": "fire"}      # near twins drawn as one surface

STATES = ("first", "second", "third")
PUMP = -3.15         # x of the pump
SPINDLE = 2.62       # x of the upright spindle
THROW = .22
DRUMS = ((3.15, 8.70, 1.95), (8.95, 13.55, 1.58), (13.80, 17.80, 1.22))       # foot, head, widest radius
CROWN = 19.30
MOD = 2 * SPINDLE / 96


def ring(surface, z, r, thick=.06, place=(0, 0, 0), sides=40):
    lathe(surface, [(r - thick, z - thick), (r, z - thick * .5), (r, z + thick * .5), (r - thick, z + thick)], place, sides=sides)


def furnace():
    lathe("stone_cut", [(0, 0), (2.50, 0), (2.50, .14), (2.34, .22), (0, .22)], sides=16)
    mouths = [-2.45, -.69]
    doors = {-pi / 2: (.46, 1.55), pi / 2: (.46, 2.05)}             # where potash goes in and pitch comes out
    round_wall("stone_cut", lambda t: (2.12 - .14 * t, .22 + 2.34 * t), 7, 26, deep=.34,
               leave=lambda a, z: z < 1.95 and any(abs(math.remainder(a - m, 2 * pi)) < .25 for m in mouths)
               or any(abs(math.remainder(a - m, 2 * pi)) < .21 and .75 < z < 1.9 for m in doors))
    for m in mouths:
        with placed((2.02 * math.cos(m), 2.02 * math.sin(m), .22), turned(0, 0, m + pi / 2)):
            pointed_frame("iron_forged", .92, 1.15, .10, .10, turn=X90)
            for x in (-.30, -.10, .10, .30):
                rod("iron_forged", (x, .03, 0), (x, .03, 1.45), .020, 8)
            box("iron_forged", (1.10, .14, .09), (0, 0, .02), edge=.01)
    for s in (-1, 1):
        with placed((0, s * 2.03, .90), turned(0, 0, 0 if s < 0 else pi)):
            pointed_frame("bronze", .80, .45, .09, .14, turn=X90)
            box("bronze", (.98, .16, .08), (0, 0, 0), edge=.01)
    lathe("fire", [(1.62, .22), (1.45, .55), (1.0, .95), (.5, 1.35), (0, 1.5)], sides=24)
    for k in range(5):                                              # billets on the fire
        a = .4 + k * 1.26
        rod("oak", (1.1 * math.cos(a), 1.1 * math.sin(a), .45), (.35 * math.cos(a + 2.6), .35 * math.sin(a + 2.6), 1.05), .11, 10)
    mark("fire_1", (0, -1.4, .8))
    lathe("stone_cut", [(1.5, 2.56), (2.14, 2.56), (2.14, 2.70), (2.02, 2.82), (2.02, 2.96), (1.5, 3.05)], sides=40)
    # the flue leaves the cornice in the north and stands close to the drum
    lathe("iron_forged", [(0, 2.9), (.24, 2.9), (.24, 6.4), (.30, 6.45), (.30, 6.56), (.18, 6.60), (0, 6.60)], (.85, 1.72, 0), sides=24)
    mark("smoke_1", (.85, 1.72, 6.7))


def column():
    for i, (low, high, r) in enumerate(DRUMS):
        h = high - low
        profile = [(r * k, low + h * t) for t, k in ((0, .62), (.06, .80), (.18, .95), (.34, 1.0), (.55, .95), (.75, .80), (.90, .66), (1.0, .55))]
        bent_ = PchipInterpolator([z for _, z in profile], [q for q, _ in profile])
        profile = [(float(bent_(low + h * k / 20)), low + h * k / 20) for k in range(21)]
        lathe("copper", [(0, low)] + profile + [(0, high)], sides=48)
        lathe("bronze", [(r * .5, low - .24), (r * .74, low - .24), (r * .76, low - .10), (r * .66, low + .06), (r * .5, low + .06)], sides=40)
        for t, k in ((.06, .80), (.34, 1.0), (.75, .80)):
            ring("bronze", low + h * t, r * k + .045, .07)
        for a in range(12):                                    # ribs
            c, s = math.cos(pi * a / 6 + .13), math.sin(pi * a / 6 + .13)
            sweep("bronze", [(c * (x + .012), s * (x + .012), z) for x, z in profile], .022, round_=1)
        lathe("bronze", [(r * .52, high - .05), (r * .72, high), (r * .72, high + .12), (r * .5, high + .2)], sides=32)
        for a in (-pi / 2 - .75, -pi / 2 + .75):               # sight glasses
            where = (r * .99 * math.cos(a), r * .99 * math.sin(a), low + h * .34 + .42)
            turn = towards((math.cos(a), math.sin(a), .12))
            lathe("bronze", [(.15, -.08), (.21, -.02), (.21, .05), (.17, .08), (.15, .05)], where, turn, 24)
            lathe("glass", [(0, .05), (.08, .04), (.15, .03)][::-1], where, turn, 24)
    lathe("copper", [(0, 17.9), (.66, 17.9), (.78, 18.3), (.52, 18.8), (0, 18.9)], sides=36)
    ring("bronze", 18.3, .82, .06)
    rod("iron_forged", (0, 0, 18.7), (0, 0, 22.9), .08, 12)
    lathe("bronze", [(0, 22.3), (.10, 22.35), (.20, 22.6), (.06, 22.9), (.03, 23.3), (0, 23.8)], sides=20)


def bough(i):
    x, y, z, r = BALLS[i]
    low, high, wide = DRUMS[2 - i]
    way = V((x, y, 0)).normalized()
    reach = V((x, y, 0)).length
    start = low + (high - low) * .62
    bottom = z - r - .30
    at_ = lambda d, h: way * d + V((0, 0, h))
    pipe = .15 - .015 * i
    top = z + r + .34
    # out of the drum, up beside the ball and over into its crown: what it brings falls into the glass
    line = [at_(wide * .7, start), at_(reach - r - .42, start), at_(reach - r - .42, top + .36), at_(reach, top + .36), at_(reach, top - .1)]
    tube_(line, pipe, .26, "copper", rings=[(at_(wide + .14, start), way), (at_(reach - r - .42, z), (0, 0, 1)), (at_(reach, top + .05), (0, 0, 1))], sides=24)
    sweep("iron_forged", [at_(wide * .72, start - 1.15), at_(wide + .2, start - .85), at_(reach - r - .6, start - .25), at_(reach - r - .42, start - .1)], .045, round_=1)
    # cup and ball of leaded glass
    place = (x, y, z)
    lathe("bronze", [(0, -r - .32), (.2, -r - .3), (.14, -r - .12), (r * .55, -r * .86), (r * .80, -r * .62), (r * .74, -r * .58), (r * .45, -r * .84), (0, -r * .97)], place, sides=32)
    lathe("glass", [(r * math.sin(a), -r * math.cos(a)) for a in (pi * q / 16 for q in range(17))], place, sides=32)
    for a in range(8):
        c, s = math.cos(pi * a / 4), math.sin(pi * a / 4)
        sweep("bronze", [V(place) + V((c * math.sin(t), s * math.sin(t), -math.cos(t))) * (r + .012) for t in (pi * q / 16 for q in range(3, 16))], .02, round_=1)
    ring("bronze", 0, r + .04, .05, place, 32)
    lathe("bronze", [(.34, r * .93), (.36, r + .02), (.22, r + .12), (.19, r + .34), (.13, r + .36), (.13, r * .9), (.34, r * .90)], place, sides=24)
    rod("copper", (x, y, z + r), (x, y, z + r * .62), .07, 14)
    # what stands in it, and what drips in
    name = STATES[i]
    others = " ".join(s for s in STATES if s != name)
    for node, state, t in ((f"full_{i + 1}", name, .28), (f"low_{i + 1}", others, -.52)):
        with moving(node, state=state):
            q = math.acos(-t)
            lathe("liquid", [(0, -r * .955)] + [(r * .955 * math.sin(a), -r * .955 * math.cos(a)) for a in (q * k / 10 for k in range(1, 11))] + [(0, r * .955 * t)], place, sides=32)
    for k in range(3):
        with moving(f"drop_{i + 1}_{k + 1}", (x, y, z + r * .58), drop=i, phase=k / 3):
            lathe("liquid", [(0, -.16), (.065, -.10), (.055, -.04), (.015, .09), (0, .13)], sides=10)
    # pips: one, two, three, as on the dial
    for k in range(i + 1):
        lathe("iron_forged", [(0, 0), (.09, 0), (.05, .06), (0, .07)], (x + .22 * (k - i / 2), y - r - .02, z), X90, 12)
    # the pole: a pipe down to the way out, in three lengths
    foot_ = 2.5 if i < 2 else 1.35
    if i == 0:
        ends = [(x, 4.36, 2.5)]
    elif i == 1:
        ends = [(x, 3.45, 2.5), (1.0, 3.45, 2.5), (1.0, 4.36, 2.5)]
    else:
        ends = [tuple(way * 1.9 + V((0, 0, foot_)))]
    joints = [((x, y, h), (0, 0, 1)) for h in (3.3, 5.6, 8.0, 10.4, 12.8, 15.0) if h < bottom - .5]
    tube_([(x, y, bottom + .05), (x, y, foot_)] + ends, .155, .30, "copper", rings=joints, sides=28)
    if i < 2:
        pipe_end((ends[-1][0], 4.5, 2.5), (0, 1, 0))
    lathe("stone_cut", [(0, 0), (.50, 0), (.50, .24), (.42, .34), (0, .34)], (x, y, 0), sides=8, edge=.02)
    lathe("bronze", [(0, .34), (.26, .34), (.24, .44), (.13, .56), (.11, foot_ - .25), (.20, foot_ - .17), (0, foot_ - .1)], (x, y, 0), sides=20)
    for h in [k for k in (5.1, 7.5, 11.0, 14.6) if k < bottom - .8]:          # stays to the column
        beam("iron_forged", (x, y, h), way * .9 + V((0, 0, h)), .05, .09, edge=.008)
        ring("iron_forged", h, .21, .06, (x, y, 0), 16)
    valve(i, at_(wide + .42, start), pipe)


def valve(i, place, pipe):
    name = STATES[i]
    others = " ".join(s for s in STATES if s != name)
    lathe("bronze", [(0, -.24), (pipe + .08, -.18), (pipe + .1, 0), (pipe + .06, .16), (.08, .26), (.07, .42), (0, .42)], place, sides=24)
    for node, state, lift in ((f"valve_open_{i + 1}", name, .86), (f"valve_shut_{i + 1}", others, .50)):
        with moving(node, state=state):
            top = place + V((0, 0, lift))
            rod("iron_forged", place + V((0, 0, .4)), top, .028, 10)
            sweep("bronze", [top + V((.34 * math.cos(a), .34 * math.sin(a), 0)) for a in (pi * q / 12 for q in range(24))], .03, closed=True, round_=1)
            for a in range(3):
                rod("bronze", top, top + V((.34 * math.cos(a * 2.1), .34 * math.sin(a * 2.1), 0)), .018, 8)
    # the lantern of the chosen one, on the elbow over the ball
    x, y, z, r = BALLS[i]
    with moving(f"lantern_{i + 1}", (x, y, z + r + .86), state=name):
        lathe("fire", [(0, .08), (.16, .16), (.20, .40), (.11, .62), (0, .70)], sides=16)
        for a in range(6):
            c, s = math.cos(pi * a / 3), math.sin(pi * a / 3)
            sweep("bronze", [(c * q, s * q, h) for q, h in ((.06, 0), (.27, .16), (.26, .55), (.05, .84))], .022, round_=1)
        lathe("bronze", [(0, 0), (.16, 0), (.14, .07), (0, .08)], sides=16)
        lathe("bronze", [(0, .78), (.17, .80), (.05, .98), (.03, 1.10), (0, 1.2)], sides=16)


def chooser():
    with placed((2.15, -3.95, 0), turned(0, 0, .25) @ Matrix.Scale(.80, 4)):
        dial()
    with placed((2.15, -3.95, 0), turned(0, 0, .25)):       # the hands move, and a moving part must not be scaled
        hands(.80)


def hands(k):
    pivot = V((0, -.04, 1.35)) * k
    for i, a in enumerate((-.85, 0, .85)):
        with moving(f"hand_{i + 1}", pivot, turned(0, a, 0), state=STATES[i]):
            line = [(-.05, -.22), (.05, -.22), (.028, .46), (.08, .55), (0, .75), (-.08, .55), (-.028, .46)]
            plate("iron_forged", [(x * k, z * k) for x, z in line], .03 * k, (0, -.02 * k, 0), X90)


def dial():
    y = 0
    stack("stone_cut", [(0, 0), (0, .18), (.1, .28), (.14, .95), (.06, 1.05)], 1.7, .60, (0, y, 0))
    pointed_frame("bronze", 2.0, .45, .1, .16, (0, y, 1.05), X90, sharp=.7)
    inner = [(-1.0, 0)] + pointed(2.0, .45, 14, .7) + [(1.0, 0)]
    plate("oak", inner, .07, (0, y + .05, 1.05), X90)
    pivot = V((0, y - .04, 1.35))
    for i, a in enumerate((-.85, 0, .85)):
        end = pivot + V((math.sin(a), 0, math.cos(a))) * .98
        lathe("bronze", [(0, -.01), (.2, -.01), (.2, .03), (.16, .05), (.14, .02)], end, X90, 24)
        lathe("glass", [(0, .03), (.14, .03)], end, X90, 24)
        for k in range(i + 1):
            a_, b_ = .075 * (k - i / 2), 0
            lathe("iron_forged", [(0, 0), (.028, 0), (.018, .03), (0, .04)], end + V((a_, -.04, b_)), X90, 8)
    lathe("bronze", [(0, 0), (.11, 0), (.09, .08), (0, .11)], pivot + V((0, -.02, 0)), X90, 24)
    for i in range(3):                      # a rod for each valve goes back to the wall of the fire
        rod("iron_forged", (.25 * (i - 1), .06, 1.75), (.25 * (i - 1) - .55, 2.25, 2.1), .03, 8)


def lines():
    """The rods of the valves, up from the fire beside the drums."""
    for i in range(3):
        x, y, _, _ = BALLS[i]
        low, high, wide = DRUMS[2 - i]
        way = V((x, y, 0)).normalized()
        across = V((-way.y, way.x, 0)) * (.20 + .0 * i)
        end = way * (wide + .42) + V((0, 0, low + (high - low) * .62 - .2))
        rod("iron_forged", way * 2.02 + across + V((0, 0, 2.9)), way * (2.02 if i == 2 else 2.25 - .2 * i) + across + V((0, 0, min(end.z, 7.5))), .026, 8)
        if end.z > 7.5:
            rod("iron_forged", way * (2.25 - .2 * i) + across + V((0, 0, 7.5)), end, .026, 8)


def pump():
    with placed((PUMP, 0, 0)):
        # a round eccentric on the shaft in a level yoke, which the guides let only rise and fall
        for y in (-.62, .62):
            rod("iron_forged", (0, y, .2), (0, y, 3.0), .035, 10)
            box("stone_cut", (.34, .30, .22), (0, y, .11), edge=.02)
        box("oak", (.20, 1.56, .18), (0, 0, 3.05), edge=.02)
        with moving("pump_head", (0, 0, SHAFT + THROW), slide="z", amount=THROW, ratio=1.0, phase=.25):
            for h in (-.33, .33):
                box("bronze", (.09, 1.15, .09), (0, 0, h), edge=.01)
            for y in (-.62, .62):
                tube("bronze", (0, y, -.39), (0, y, .39), .065, .039, 16)
            rod("iron_forged", (0, 0, .33), (0, 0, 1.35), .04, 10)
        lathe("copper", [(.05, 3.14), (.27, 3.14), (.27, 4.05), (.18, 4.16), (.05, 4.16)], (0, 0, 0), sides=28)
        for h in (3.2, 3.98):
            tube("bronze", (0, 0, h - .05), (0, 0, h + .05), .31, .25, 28, .006)
    pipe_end((-2.5, -4.5, 2.5), (0, -1, 0))
    tube_([(-2.5, -4.36, 2.5), (-2.5, -3.5, 2.5), (-2.5, -3.5, 3.6), (PUMP, -3.5 + 2.2, 3.6), (PUMP, -.2, 3.6)], .14, .24, "copper", rings=(((-2.5, -3.5, 3.05), (0, 0, 1)),), sides=24)
    tube_([(PUMP, 0, 4.1), (PUMP, 0, 5.0), (-1.7, 0, 5.0)], .14, .28, "copper", rings=(((PUMP, 0, 4.5), (0, 0, 1)), ((-2.15, 0, 5.0), (1, 0, 0))), sides=24)
    beam("iron_forged", (-2.5, -3.5, 2.3), (-2.5, -3.5, .2), .07, edge=.01)
    box("stone_cut", (.40, .40, .22), (-2.5, -3.5, .11), edge=.025)


def drive():
    with moving("main_shaft_west", (0, 0, SHAFT), spin="x", ratio=-1.0):
        rod("iron_forged", (-2.75, 0, 0), (-4.46, 0, 0), .0465, 16)
        coupling(-1, 4.5)
        lathe("iron_forged", [(0, -.06), (.285, -.06), (.285, .06), (0, .06)], (PUMP, 0, THROW), Y90, 32)
    for x in (-2.75, -3.75):
        stand(x, 0, braced=False)
    small, large, cut_ = 16, 24, .034
    with moving("main_shaft_east", (0, 0, SHAFT), spin="x", ratio=-1.0):
        rod("iron_forged", (SPINDLE + .25, 0, 0), (4.46, 0, 0), .0465, 16)
        bevel("bronze", small, large, cut_, (SPINDLE, 0, 0), (1, 0, 0), (0, 0, 1), bore=.045)
        coupling(1, 4.5)
    stand(3.75, 0, braced=False)
    with moving("spindle", (SPINDLE, 0, 0), spin="z", ratio=-small / large):
        rod("iron_forged", (0, 0, .34), (0, 0, CROWN + .25), .065, 12)
        bevel("iron_forged", large, small, cut_, (0, 0, SHAFT), (0, 0, 1), (1, 0, 0), gap=True, bore=.06)
        gear("bronze", 24, MOD, .16, (0, 0, CROWN), spokes=6, bore=.06)
        lathe("bronze", [(0, .2), (.12, .2), (.10, .34), (.065, .36)], (0, 0, CROWN), sides=20)
    box("stone_cut", (.50, .50, .34), (SPINDLE, 0, .17), edge=.03)
    for h, i in ((5.0, 0), (9.8, 1), (14.6, 2), (18.3, 2)):
        beam("iron_forged", (.7, 0, h), (SPINDLE - .09, 0, h), .07, .12, edge=.01)
        tube("bronze", (SPINDLE, 0, h - .12), (SPINDLE, 0, h + .12), .13, .066, 20)
    with moving("crown", (0, 0, CROWN), spin="z", ratio=small / large / 3):
        gear("bronze", 72, MOD, .16, spokes=8, bore=.09)
        for a in range(3):
            c, s = math.cos(a * 2 * pi / 3), math.sin(a * 2 * pi / 3)
            sweep("iron_forged", [(c * .09, s * .09, 2.5), (c * .75, s * .75, 2.1), (c * 1.35, s * 1.35, 1.3)], .045, round_=1)
            rod("iron_forged", (c * .09, s * .09, .7), (c * .85, s * .85, 2.0), .028, 8)
            lathe("bronze", [(0, -.30), (.21, -.21), (.30, 0), (.21, .21), (0, .30)], (c * 1.42, s * 1.42, 1.15), sides=24)
        lathe("bronze", [(.085, .06), (.20, .1), (.16, .8), (.14, 2.5), (.18, 2.62), (.085, 2.7)], sides=20)


def goods():
    belt_in("belt_in_1", 0, -4.5, 1.45)
    belt_out("belt_out_1", 0, 4.5, 1.05)
    solid("iron_forged", [[(-.34, y, z), (.34, y, z), (.34, y, z - .03), (-.34, y, z - .03)][::-1] for y, z in ((-3.03, .97), (-2.6, .96), (-1.75, .94))], sharp=30)
    trough([(0, 1.75, 1.72), (0, 2.6, 1.42), (0, 3.45, 1.13)], .62, .20, surface="iron_forged", bound=False)
    for s in (-1, 1):
        beam("iron_forged", (s * .34, 3.0, 0), (s * .34, 3.0, 1.22), .06, edge=.01)
    lumps("pitch", 5, WAYS["pitch"][0], .15, "oak", 5)
    mark("port_belt_in_1", (0, -4.5, 1.0))
    mark("way_in_1_1", (0, -2.95, 1.0), wait=True)
    mark("way_in_1_2", (0, -1.8, .96))
    mark("port_belt_out_1", (0, 4.5, 1.0))
    mark("way_out_1_1", (0, 1.9, 1.70))
    mark("way_out_1_2", (0, 3.45, 1.16))


def make():
    furnace()
    column()
    for i in range(3):
        bough(i)
    chooser()
    lines()
    goods()
    pump()
    drive()
    first = dict(states=" ".join(STATES))
    with moving("states_mark", (0, 0, .1), **first):       # nothing to see: it only tells the states, inside the stone
        ring("bronze", 0, .1, .02)
    diet(SAME, small=.2, thin=.004, grid=.35)
