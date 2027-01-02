"""Cart Yard, the work: belt ends, the two hoods in which goods change their place, the loading arm with its stage, and what
carters use.

The arm stands at the way in from the west, where the bed of a cart comes to rest 3.5 m before it. Two beams hold the mast
between them; a trolley runs on them and carries the hook. The chain goes from the tip over the trolley, down to the hook
and up again, through the mast, over a pulley, down to a stone that weighs as much as a full crate: so one hand lifts it. It is parked
along the wall, over the stage, where it never hangs into the drive. No shaft comes here, and it does not move.
"""
from cart_stop.frame import *
from parts.machine import belt_in, belt_out, belt_trestle

MAST = (-4.86, -4.27)
STAGE = (-5.46, -4.225, -5.70, -3.93)
JIB, RUN = 2.47, 1.12                # height of the jib's middle; how far out the trolley stands
STONE = .47                         # length of the counterweight


def instead(build, was, now):
    """Builds something with one surface in place of another, so that the yard keeps to eight."""
    count = len(kit.parts)
    build()
    for thing, _ in kit.parts[count:]:
        if thing.name.split(".")[0] == was:
            thing.data = thing.data.copy()
            thing.data.materials[0] = bpy.data.materials.get(now) or bpy.data.materials.new(now)
            thing.name = now


def belts():
    belt_in("belt_in_1", 0, -8.5, .65)
    belt_out("belt_out_1", 0, 8.5, 2.45)
    with placed((0, 6.55, 0)):
        belt_trestle.make()


def strips(wide, top, low):
    """Leather strips in an opening, each a little differently."""
    count = max(3, round(wide / .115))
    for i in range(count):
        x = wide * ((i + .5) / count - .5)
        high = top(x)
        long, swing = high - low - dice().uniform(0, .03), dice().uniform(-.012, .012)
        coarse(sweep("leather", [(x + swing * t * t, (i % 2) * .009 + .008 * math.sin(3 * t + i), high - long * t) for t in (q / 4 for q in range(5))], rect(wide / count * .95, .006), edge=0))


def hood(y, chutes):
    """A small house over the rollers: goods go in through the leather and come out elsewhere."""
    wide, deep, top = 1.06, .96, 1.98
    with placed((0, y, 0)):
        for sx in (-1, 1):
            for sy in (-1, 1):
                timber("oak", (sx * wide / 2, sy * deep / 2, DECK), (sx * wide / 2, sy * deep / 2, top), .085, .085, .011, .10)
                shoe(sx * wide / 2, sy * deep / 2, .085, .085, DECK, .07, .005)
        for s in (-1, 1):
            timber("oak", (-wide / 2 - .09, s * deep / 2, top + .05), (wide / 2 + .09, s * deep / 2, top + .05), .095, .10, .012, .05)
            timber("oak", (s * wide / 2, -deep / 2 + .05, top + .05), (s * wide / 2, deep / 2 - .05, top + .05), .085, .10, .012, .05)
        for q in range(4):
            across = q % 2
            w, away = (deep, wide / 2) if across else (wide, deep / 2)
            w -= .085
            with placed(turn=turned(0, 0, pi / 2 * q)):
                with placed((0, -away, 0), X90):
                    outline = [(-w / 2, DECK), (w / 2, DECK), (w / 2, top), (-w / 2, top)]
                    if not across:
                        boards(outline, at((0, 0, .012)), .024, .13, "oak_dark", [arch_hole(.76, DECK - .1, 1.42, sharp=.72)], seed=int(y * 7) % 50 + q)
                        inner = [(-.38, DECK + .01)] + pointed(.76, 1.42, 9, .72) + [(.38, DECK + .01)]
                        outer = [(-.42, DECK + .01)] + outward(pointed(.76, 1.42, 9, .72), .04) + [(.42, DECK + .01)]
                        plate("iron_forged", flat(outer + inner[::-1]), .014, (0, 0, .020), edge=.002, rounds=1)
                        for x, z in outward(pointed(.76, 1.42, 9, .72), .02)[1::3]:
                            nail((x, z, .027), (0, 0, 1), .012)
                    elif chutes:
                        boards([(-w / 2, 1.46), (w / 2, 1.46), (w / 2, top), (-w / 2, top)], at((0, 0, .012)), .024, .13, "oak_dark", seed=q)
                        box("oak", (w, .06, .05), (0, 1.46, .010), edge=.005, rounds=1, grain=0)
                    else:
                        boards(outline, at((0, 0, .012)), .024, .13, "oak_dark", seed=q)
                        pointed_frame_flat("oak", w - .02, DECK + .04, 1.50, .050, .040, 0, .72)
                line = pointed(.76, 1.42, 24, .72)
                if not across:
                    with placed((0, -away + .035, 0)):
                        strips(.75, lambda x: next(b for a, b in line if a >= -abs(x) - .02) + .02, 1.012)
                elif chutes:
                    with placed((0, -away + .035, 0)):
                        strips(w - .02, lambda x: 1.44, 1.02)
        lathe("oak_dark", [(.86, top + .10), (.87, top + .125), (.50, top + .33), (.17, top + .62), (.155, top + .62)], sides=4, start=pi / 4, end=pi / 4 + 2 * pi, edge=.004, rounds=1)
        for i in range(4):                                  # iron on its four edges
            a = pi / 4 + pi / 2 * i
            coarse(sweep("iron_forged", [(r * math.cos(a), r * math.sin(a), z + .004) for r, z in ((.87, top + .125), (.50, top + .33), (.17, top + .62))], rect(.035, .008)))
        lathe("bronze", [(.17, top + .60), (.12, top + .64), (.03, top + .68), (.022, top + .72), (.045, top + .75), (.022, top + .785), (0, top + .83)], sides=16)
        if not chutes:
            return
        for s in (-1, 1):                                   # chutes down into the bins
            a, b = V((s * .50, 0, .975)), V((s * 2.32, 0, .800))
            turn = turned(0, math.atan2(a.z - b.z, abs(b.x - a.x)) * s)
            with placed(tuple((a + b) / 2), turn):
                long = (b - a).length
                for i in range(4):
                    box("oak", (long, .178, .024), (0, -.27 + .18 * i, -.012), edge=.003, rounds=1, grain=0)
                for q in (-1, 1):
                    box("oak", (long, .045, .150), (0, q * .385, .045), edge=.006, rounds=1, grain=0)
                    box("iron_forged", (long, .050, .006), (0, q * .385, .123), edge=0)
                for i in range(5):
                    box("iron_forged", (.03, .72, .005), (long * (i / 5 - .40), 0, .0015), edge=0)
        # a lever chooses the bin; its bronze arrow shows which
        x, z = .30, 1.70
        with placed((x + .02, -deep / 2 - .030, z), X90):
            lathe("iron_forged", [(.045, 0), (.045, .014), (.018, .020), (.018, .040), (0, .040)], sides=16)
            plate("iron_forged", [(-.012, -.26), (.012, -.26), (.016, .02), (-.016, .02)], .010, (0, 0, .030), turned(0, 0, .5), edge=.002, rounds=1)
            plate("bronze", [(-.05, -.012), (.045, -.012), (.045, -.032), (.105, 0), (.045, .032), (.045, .012), (-.05, .012)], .008, (0, 0, .042), edge=.0015, rounds=1)


def stage():
    x0, x1, y0, y1 = STAGE
    planks(x0, x1, y0, y1, DECK, .045, .19, along="x")
    for x in (x0 + .09, x1 - .12):
        timber("oak", (x, y0 + .03, DECK - .12), (x, y1 - .03, DECK - .12), .12, .145, .012, .08)
    for y in (y0 + .12, y1 - .12):
        post(x0 + .09, y, 0, DECK - .19, .13, stone=.14)
        brace((x0 + .09, y + (.065 if y < -5 else -.065), DECK - .19), (0, 1 if y < -5 else -1), .42, .42, .07, .055)
        timber("oak", (x0 + .15, y, DECK - .24), (x1 + .03, y, DECK - .24), .09, .10, .010, .06)
        for q in (.35, .85):
            peg((x0 + .09, y - .065, DECK - .19 - q * .1), (0, -1, 0), .010)
    box("iron_forged", (.010, y1 - y0, .055), (x0 - .004, (y0 + y1) / 2, DECK - .025), edge=.002, rounds=1)


def sheave(place, radius, across, wide=.034):
    """A bronze wheel with a groove on an iron pin."""
    with placed(place, towards(across)):
        h = wide / 2
        lathe("bronze", [(.012, -h), (radius, -h), (radius, -h * .6), (radius - .012, 0), (radius, h * .6), (radius, h), (.012, h)], sides=20)
        rod("iron_forged", (0, 0, -h - .05), (0, 0, h + .05), .012, 10, edge=0)


def arm():
    """Seen from its mast: x to the side, y out along the jib. It is parked towards the south."""
    x, y = MAST
    box("stone_cut", (.52, .52, .22), (x, y, .11), edge=.014, rounds=2)
    lathe("bronze", [(.115, .22), (.115, .245), (.085, .262), (.06, .262)], (x, y, 0), sides=24)
    half, gap, long = .058, .150, 3.52
    with placed((x, y, 0), turned(0, 0, pi)):
        lathe("iron_forged", [(0, .240), (.052, .240), (.052, .300), (.088, .302), (.088, .330), (0, .330)], sides=20)
        timber("oak", (0, 0, .33), (0, 0, 2.70), .175, .175, .024, .16)
        for z in (.36, 1.22, 2.30, 2.64):
            for i in range(4):
                a = pi / 2 * i
                box("iron_forged", (.186, .008, .045), (.0905 * math.sin(a), -.0905 * math.cos(a), z), turned(0, 0, a), edge=.002, rounds=1)
        rod("iron_forged", (0, 0, 2.70), (0, 0, 2.90), .030, 16)
        lathe("bronze", [(.075, DECK), (.150, DECK + .001), (.150, DECK + .018), (.128, DECK + .030), (.128, DECK)], sides=24)
        for s in (-1, 1):
            bx = s * gap
            ring = [(-.36, -.070), (.55, -.080), (long - .25, -.055), (long, -.030), (long, .040), (long - .25, .058), (.55, .080), (-.30, .080), (-.36, .055)]
            plate("oak", ring, 2 * half * .78, (bx, 0, JIB), SIDE, edge=.008, rounds=2, grain=0)
            box("iron_forged", (.030, long - .62, .008), (bx, .40 + (long - .62) / 2, JIB + .082), turned(-.0075), edge=0)       # the trolley runs on it
            pts = [V((s * .125, .10 + 1.55 * (1 - math.cos(a)), 1.36 + 1.02 * math.sin(a))) for a in (pi / 2 * i / 10 for i in range(11))]
            sweep("oak", pts, rect(.055, .105), edge=.006, rounds=1)
            box("oak", (.055, .10, .30), (s * .125, .115, 1.32), edge=.008, rounds=1)
            for by, bz in ((0, JIB + .035), (0, JIB - .035), (1.52, JIB - .02)):
                nut((bx + s * half * .78, by, bz), towards((s, 0, 0)), .026)
            for bz in (1.24, 1.40):
                nut((s * .1525, .115, bz), towards((s, 0, 0)), .022)
        for by in (.62, 2.35, long - .04):                    # spreaders between the beams, forged ends
            rod("iron_forged", (-gap, by, JIB - (.0 if by > 3 else .045)), (gap, by, JIB - (.0 if by > 3 else .045)), .014, 12)
            for s in (-1, 1):
                nut((s * (gap + half * .78), by, JIB - (.0 if by > 3 else .045)), towards((s, 0, 0)), .024)
        for s in (-1, 1):
            box("iron_forged", (2 * half * .78 + .012, .10, .088), (s * gap, long - .02, JIB + .005), edge=.004, rounds=1)
        # trolley: a forged frame on four wheels, two sheaves in it
        top = JIB + .086
        for by in (RUN - .13, RUN + .13):
            rod("iron_forged", (-gap - .05, by, top + .045), (gap + .05, by, top + .045), .011, 10, edge=0)
            for s in (-1, 1):
                lathe("iron_forged", [(.011, -.016), (.052, -.016), (.052, -.010), (.043, -.008), (.043, .014), (.011, .014)], (s * gap, by, top + .045), Y90, sides=18)
        for s in (-1, 1):
            plate("iron_forged", [(-.17, .02), (.17, .02), (.15, .075), (-.15, .075)], .010, (s * .070, RUN, top), SIDE, edge=.002, rounds=1)
            plate("iron_forged", [(-.105, -.235), (.105, -.235), (.125, .03), (-.125, .03)], .009, (s * .036, RUN, top), SIDE, holes=[circle(.035, 12, (0, -.07))], edge=.002, rounds=1)
        low = JIB - .10
        for q in (-1, 1):
            sheave((0, RUN + q * .062, low), .048, (1, 0, 0), .028)
        hook = 1.90
        chain("iron_forged", (0, RUN + .11, low + .046), (0, long - .06, JIB - .005), .042, .0052)
        chain("iron_forged", (0, RUN - .11, low + .046), (0, .10, low + .046), .042, .0052)
        for q in (-1, 1):
            chain("iron_forged", (0, RUN + q * .018, low), (0, RUN + q * .018, hook + .14), .042, .0052)
        # the block with its sheave and hook, a ring, four chains round the crate
        for s in (-1, 1):
            plate("iron_forged", [(-.05, -.05), (0, -.085), (.05, -.05), (.055, .05), (0, .085), (-.055, .05)], .008, (s * .024, RUN, hook + .10), SIDE, edge=.002, rounds=1)
        sheave((0, RUN, hook + .11), .036, (1, 0, 0), .028)
        hooked(hook)
        with placed((0, RUN, 0), turned(0, 0, .12)):
            base, w, d, h = DECK + .17, .66, .54, .44
            crate((0, 0, base), (w, d, h), 0)
            ring = hook - .115
            for sx in (-1, 1):
                for sy in (-1, 1):
                    chain("iron_forged", (sx * .015, sy * .015, ring), (sx * (w / 2 + .012), sy * (d / 2 - .09), base + h - .06), .036, .0042)
                    rod("iron_forged", (sx * (w / 2 - .002), sy * (d / 2 - .09), base + h - .06), (sx * (w / 2 + .024), sy * (d / 2 - .09), base + h - .06), .010, 10, edge=0)
                coarse(sweep("iron_forged", [(sx * (w / 2 + .003), -.18, base + h - .02), (sx * (w / 2 + .003), -.18, base - .004), (sx * .1, -.18, base - .004)], rect(.03, .005)))
        # the counterweight behind the mast
        by = -.205
        for s in (-1, 1):
            plate("bronze", circle(.040, 16), .008, (0, s * .0905 + 0, low + .046), X90, holes=[circle(.022, 12)], edge=.001, rounds=1)
        chain("iron_forged", (0, -.10, low + .046), (0, by, low + .046), .042, .0052)
        sheave((0, by, low - .010), .056, (1, 0, 0), .030)
        for s in (-1, 1):
            plate("iron_forged", [(.10, .05), (-.02, .03), (-.045, 0), (-.02, -.03), (.10, -.05)], .008, (s * .026, by, low - .010), SIDE, edge=.0015, rounds=1)
        end, zs = by - .056, 1.10
        chain("iron_forged", (0, end, low - .01), (0, end, zs + STONE + .05), .042, .0052)
        lathe("stone_cut", [(0, zs), (.125, zs), (.140, zs + .015), (.140, zs + STONE - .05), (.105, zs + STONE - .005), (0, zs + STONE)], (0, end - .02, 0), sides=28, edge=0)
        for z in (zs + .07, zs + STONE - .11):
            tube("iron_forged", (0, end - .02, z - .018), (0, end - .02, z + .018), .145, .139, 28, edge=.001)
        sweep("iron_forged", [(0, end - .02 + .028 * math.cos(a), zs + STONE + .024 + .028 * math.sin(a)) for a in (2 * pi * i / 14 for i in range(14))], .007, closed=True, round_=0)
        for s in (-1, 1):                                   # two rods lead it
            rod("iron_forged", (s * .172, end + .03, .98), (s * .172, end + .03, 2.20), .009, 8, edge=0)
            for z in (.985, 2.19):
                box("iron_forged", (.016, .185, .026), (s * .172, end + .115, z), edge=.002, rounds=1)
                box("iron_forged", (.10, .012, .026), (s * .130, -.092, z), edge=.002, rounds=1)
            for z in (zs + .07, zs + STONE - .11):
                box("iron_forged", (.045, .020, .024), (s * .160, end + .024, z), edge=.002, rounds=1)
        # the bar to push it round, pointing at whoever works on the stage
        rod("iron_forged", (.05, .02, 1.72), (.62, .16, 1.60), .014, 12)
        rod("bronze", (.50, .1305, 1.6252), (.64, .165, 1.5958), .021, 14, edge=.004)
        box("iron_forged", (.012, .11, .11), (.0935, .03, 1.711), edge=.003, rounds=1)
    # two forged stays from the plate over the drive hold the head of the mast
    tube("iron_forged", (x, y, 2.755), (x, y, 2.815), .062, .031, 20)
    for q in (-.42, .36):
        rod("iron_forged", (x + q * .10, y + .05, 2.785), (x + q, -POST_Y - .09, 2.93), .015, 10)
        plate("iron_forged", circle(.055, 6), .012, (x + q, -POST_Y - .094, 2.93), X90, edge=.002, rounds=1)


def hooked(z):
    """The hook below the block; the ring of the four chains hangs in it."""
    r = .034
    pts = [(0, RUN, z + .03), (0, RUN, z - .02)] + [(0, RUN - r + r * math.cos(a), z - .045 - r * math.sin(a)) for a in (pi * 1.15 * i / 9 for i in range(10))]
    drawn("iron_forged", [V(p) + V((0, .5 * r, 0)) for p in pts], circle(.011, 10), lambda t: 1.1 - .65 * max(0, t - .55) / .45)
    sweep("iron_forged", [(.030 * math.sin(a), RUN - .5 * r, z - .098 + .030 * math.cos(a)) for a in (2 * pi * i / 14 for i in range(14))], .006, closed=True, round_=0)


def goods():
    """What lies in the bins: crates below, barrels and small crates on them. They come up out of the floor of the bin as the
    boards rise, so that from above, too, one sees how full the yard is."""
    d = random.Random(11)
    for n, (s, y) in enumerate(BINS):
        with moving(f"store_{n + 1}", (s * 3.35, y, .357 - BOARD_HIGH), None if s > 0 else turned(0, 0, pi), motion="level", axis="z", rise=BOARD_HIGH):
            kind = (int(abs(y) * 10) + (s > 0)) % 2
            for i in range(3):                              # the row at the board: 1.05 m deep, all that anybody sees
                yy = -.60 + .60 * i
                if kind:
                    barrel((.18, yy, 0), .275, .66)
                else:
                    crate((.15, yy, 0), (.62, .56, .52), d.uniform(-.03, .03))
            for i in range(3):
                yy = -.60 + .60 * i + d.uniform(-.02, .02)
                if kind:
                    crate((.18, yy, .665), (.52, .54, .40), d.uniform(-.05, .05))
                elif i != 1:
                    crate((.13, yy, .545), (.56, .54, .50), d.uniform(-.05, .05))
                else:
                    barrel((.15, yy, .545), .26, .62)

    # on the northern platform: a load that waits, and one that has come
    crate((-3.25, 5.08, DECK), (.72, .56, .50), .03)
    crate((-2.45, 5.10, DECK), (.72, .56, .50), -.05)
    crate((-2.90, 5.09, DECK + .52), (.66, .54, .44), .10)
    crate((1.95, 5.05, DECK), (.72, .56, .50), 1.60)
    barrel((2.62, 5.22, DECK))
    barrel((2.60, 4.55, DECK), .27, .74)


def cask():
    """Water for the trough: a cask on a stand behind it, with a pipe to the spout."""
    x, y = NICHE, 4.44
    for s in (-1, 1):
        timber("oak", (x + s * .22, y - .30, DECK + .10), (x + s * .22, y + .30, DECK + .10), .09, .20, .010, .06)
    barrel((x, y, DECK + .20), .34, .86)
    lathe("bronze", [(.026, 0), (.026, .05), (.018, .055), (.018, .09), (0, .09)], (x, y - .285, DECK + .30), X90, sides=12)
    coarse(sweep("iron_forged", [(x, y - .36, DECK + .30), (x, y - .36, DECK + .05)], .015, round_=0))
    box("iron_forged", (.012, .012, .07), (x, y - .335, DECK + .36), edge=.002, rounds=1)


def harness():
    """A rail between two posts of the northern platform, with collars, reins and a bridle on turned pegs."""
    x, a, b, z = -NORTH_X, POST_Y + .16, NORTH - .10, DECK + 1.20
    timber("oak", (x, a, z), (x, b, z), .060, .13, .010, .08)
    for i in range(5):
        y = a + (b - a) * (i + .5) / 5
        lathe("oak_dark", [(.017, 0), (.012, .05), (.013, .085), (.022, .10), (.017, .112), (0, .116)], (x - .030, y, z), towards((-1, 0, .22)), sides=10, edge=0)
        if i in (0, 2, 4):                                  # a collar: stuffed leather, two iron hames with bronze knobs
            line = [(x - .085 - .02 * math.cos(t), y + .205 * math.sin(t) * (1 - .20 * math.cos(t)), z - .275 + .30 * math.cos(t)) for t in (2 * pi * q / 28 for q in range(28))]
            sweep("leather", line, [(.052 * math.cos(t), .040 * math.sin(t)) for t in (2 * pi * q / 10 for q in range(10))], closed=True)
            for s in (-1, 1):
                hame = [(x - .140, y + s * .215 * math.sin(t) * (1 - .20 * math.cos(t)), z - .275 + .31 * math.cos(t)) for t in (.18 + 2.7 * q / 12 for q in range(13))]
                coarse(sweep("iron_forged", hame, rect(.022, .010)))
                lathe("bronze", [(.006, -.03), (.008, 0), (.018, .016), (.012, .032), (0, .036)], hame[0], turned(-s * .15), sides=10, edge=0)
                tube("bronze", (x - .150, hame[5][1] - .0, hame[5][2]), (x - .158, hame[5][1], hame[5][2]), .026, .018, 14, edge=0)
        else:                                               # reins, hung up in loops
            for k in range(3):
                deep, off = .46 + .05 * k, .012 * k
                loop = [(x - .055 - off, y + (.055 + .008 * k) * math.sin(t), z + .025 - deep / 2 + (deep / 2) * math.cos(t)) for t in (2 * pi * q / 20 for q in range(20))]
                coarse(sweep("leather", loop, rect(.005, .024), closed=True))


def routes():
    """The board of the routes, at the drive: every row is a road, a bronze peg stands for a cart, small tags for what it brings."""
    with placed((3.00, -POST_Y + .055, 1.28), turned(0, 0, pi) @ X90):
        w, h = 1.36, .92
        boards([(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)], at((0, 0, .012)), .022, .155, "oak_dark", upright=False, seed=2)
        for s in (-1, 1):
            box("oak", (w + .10, .058, .034), (0, s * (h / 2 + .012), .014), edge=.005, rounds=1, grain=0)
            box("oak", (.058, h, .034), (s * (w / 2 + .012), 0, .013), edge=.005, rounds=1, grain=1)
        d = random.Random(5)
        for r in range(4):
            y = h / 2 - .14 - .215 * r
            stops = [(-w / 2 + .12 + (w - .24) * i / 5, y + (d.uniform(-.045, .045) if 0 < i < 5 else 0)) for i in range(6)]
            coarse(sweep("iron_forged", [(a, b, .0145) for a, b in stops], .0035, round_=0))
            for a, b in stops:
                lathe("oak", [(.011, .012), (.011, .022), (0, .024)], (a, b, 0), sides=8, edge=0)
            i = (r * 2 + 1) % 5
            a, b = stops[i]
            lathe("bronze", [(.010, .02), (.008, .050), (.017, .058), (.017, .070), (0, .078)], (a, b, 0), sides=12, edge=0)
            plate("leather", [(-.022, -.075), (.022, -.075), (.022, -.012), (0, .008), (-.022, -.012)], .003, (a, b - .012, .040), edge=0)
        for i in range(5):                                  # pegs that wait
            lathe("bronze", [(.010, .02), (.008, .050), (.017, .058), (.017, .070), (0, .078)], (-.40 + .055 * i, -h / 2 + .012, .012), sides=12, edge=0)


def wheel(place, turn, radius=.55):
    """A cart wheel as the carts have them: a turned hub, twelve spokes, six felloes, an iron tyre."""
    with placed(place, turn):
        lathe("oak_dark", [(.030, -.15), (.062, -.15), (.066, -.10), (.094, -.05), (.094, .05), (.066, .10), (.062, .15), (.030, .15), (.030, -.15)], sides=20)
        for z in (-.125, -.068, .068, .125):
            r = .066 if abs(z) > .1 else .087
            tube("iron_forged", (0, 0, z - .012), (0, 0, z + .012), r + .004, r - .004, 20, edge=0)
        tube("bronze", (0, 0, -.153), (0, 0, .153), .032, .024, 14, edge=0)
        for i in range(12):
            a = 2 * pi * (i + .5) / 12
            beam("oak", (.085 * math.cos(a), .085 * math.sin(a), 0), ((radius - .07) * math.cos(a), (radius - .07) * math.sin(a), 0), .034, .046, edge=.007, rounds=1, roll=0)
        for i in range(6):
            a0, a1 = 2 * pi * i / 6 + .004, 2 * pi * (i + 1) / 6 - .004
            lathe("oak", [(radius - .078, -.028), (radius - .010, -.028), (radius - .010, .028), (radius - .078, .028), (radius - .078, -.028)], sides=6, start=a0, end=a1)
        tube("iron_forged", (0, 0, -.031), (0, 0, .031), radius, radius - .0098, 40, edge=.001)


def yard():
    """North of the platform: two spare wheels in a rack, the jack, boards for repairs."""
    y = OUT_Y + .035
    lean = .13
    for x, t in ((-1.55, .1), (-2.80, .35)):
        wheel((x, y + .175, .556), turned(0, 0, 0) @ turned(pi / 2 + lean) @ turned(0, 0, t))
        for s in (-1, 1):
            box("oak", (.09, .34, .07), (x + s * .20, y + .20, .035), edge=.008, rounds=1, grain=1)
    # the wheel jack: a slotted post on a foot, a lever on a pin, its step under the axle
    with placed((-3.45, 7.25, 0), turned(0, 0, .5)):
        box("oak", (.22, .78, .075), (0, 0, .0375), edge=.010, rounds=1, grain=1)
        for s in (-1, 1):
            timber("oak", (s * .058, .10, .07), (s * .058, .10, .80), .050, .13, .010, .06)
            brace_ = [(s * .058, -.28, .075), (s * .058, .045, .42)]
            beam("oak", *brace_, .045, .07, edge=.006, rounds=1)
        for i in range(5):
            tube("iron_forged", (-.086, .10, .36 + .09 * i), (-.082, .10, .36 + .09 * i), .017, .009, 10, edge=0)
            tube("iron_forged", (.082, .10, .36 + .09 * i), (.086, .10, .36 + .09 * i), .017, .009, 10, edge=0)
        rod("bronze", (-.12, .10, .63), (.12, .10, .63), .0095, 10)
        a, b = V((0, .42, .70)), V((0, -.95, .335))
        beam("oak", a, b, .050, .085, edge=.010, rounds=2)
        box("iron_forged", (.075, .10, .014), (0, .38, .738), turned(.26), edge=.003, rounds=1)
        rod("iron_forged", (0, -.86, .30), (0, -.86, .02), .006, 8, edge=0)
    # boards and shafts for the next cart, on two bearers
    for x in (1.55, 3.05):
        box("oak_dark", (.10, .92, .09), (x, 6.55, .045), edge=.008, rounds=1, grain=1)
    d = random.Random(9)
    for layer in range(3):
        for i in range(4 - layer):
            long = 2.2 + d.uniform(-.2, .15)
            box("oak", (long, .20, .042), (2.3 + d.uniform(-.06, .06), 6.22 + .22 * i + .02 * layer, .112 + .046 * layer), turned(0, 0, d.uniform(-.008, .008)), edge=.004, rounds=1, grain=0)


def lights():
    for n, x, y in ((1, -.95, -POST_Y - .02), (2, .95, POST_Y + .08)):
        z = HIGH - UNDER - .20
        instead(lambda: lantern((x, y, z), n, .16, 1.0), "lime", "oak")


def make():
    belts()
    hood(HOOD_S, True)
    hood(HOOD_N, False)
    stage()
    arm()
    goods()
    cask()
    harness()
    routes()
    yard()
    lights()
