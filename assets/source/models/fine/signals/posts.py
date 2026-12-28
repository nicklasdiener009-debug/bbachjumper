"""Lever, watcher and signal gate, each with an outline of its own: a long lever leaning out of a toothed arc, a round
eye with two ear trumpets, a roofed frame with three weights. Each stands on one square metre and ends in a rope eye
2 m up in its middle, where the game ties its signal ropes (the top of its box in crates/content)."""
import math

from kit import X90, Y90, beam, box, gear, lathe, plate, rivet, rod, sweep, towards, tube, turned

pi = math.pi
TOP = 2.0


def rope_eye(low):
    """The ring at (0, 0, TOP) that the ropes of the game run to, on an iron pin from `low` up."""
    rod("iron_forged", (0, 0, low), (0, 0, TOP - .07), .022, 10)
    lathe("brass", [(0, -.035), (.045, -.02), (.045, .0), (.025, .02), (0, .02)], (0, 0, TOP - .08), sides=12)
    sweep("iron_forged", [(.045 * math.cos(a), 0, TOP - .05 + .04 * math.sin(a)) for a in (i * pi / 8 for i in range(17))], .012)


def foot(radius=.44):
    lathe("stone_cut", [(0, 0), (radius, 0), (radius - .02, .09), (radius - .09, .13), (0, .13)], (0, 0, 0), sides=8)


def signal_lever():
    """A signalman's lever in its toothed quadrant, leaning, with a white knob and a heavy weight under it."""
    box("stone_cut", (.94, .62, .12), (0, 0, .06), edge=.02)
    px, pz, y, lean = -.14, .44, -.13, math.radians(24)
    way = (math.sin(lean), math.cos(lean))

    def on(r, side=0.0, dy=0.0):        # a point r along the lever from its pivot, `side` square to it
        return (px + way[0] * r + way[1] * side, y + dy, pz + way[1] * r - way[0] * side)

    # The quadrant: two cheeks with teeth along the arc, on oak blocks.
    arc = [math.radians(-37 + 74 * i / 16) for i in range(17)]
    outer = [(px + .55 * math.sin(a), pz + .55 * math.cos(a)) for a in arc]
    inner = [(px + .44 * math.sin(a), pz + .44 * math.cos(a)) for a in arc]
    ring = [(q[0], q[1]) for q in outer] + [(q[0], q[1]) for q in inner[::-1]]
    for s in (-1, 1):
        plate("iron_cast", ring, .03, (0, y + s * .075, 0), X90, edge=.004)
        for k in (0, -1):       # its two legs
            beam("iron_cast", (outer[k][0], y + s * .075, outer[k][1] - .03), (outer[k][0], y + s * .075, .11), .05, .03)
        for side in (-.17, .17):    # the bearing: two struts a side, with the weight swinging between them
            beam("iron_cast", (px + side, y + s * .125, .11), (px, y + s * .125, pz), .055, .03)
        rivet((px, y + s * .14, pz), towards((0, s, 0)), .045)
    for i in range(1, 16, 2):     # the notches, on the cheeks only: the lever goes between them
        a = arc[i]
        for s in (-1, 1):
            box("iron_forged", (.035, .045, .05), (px + .565 * math.sin(a), y + s * .075, pz + .565 * math.cos(a)), turned(0, a, 0), edge=.005)
    rod("iron_forged", (px, y - .15, pz), (px, y + .15, pz), .035, 14)
    # The lever, its grip and the catch beside it.
    beam("iron_forged", on(-.3), on(1.14), .075, .05)
    rod("brass", on(1.10), on(1.32), .042, 14)
    lathe("enamel_white", [(0, -.075), (.055, -.055), (.075, 0), (.055, .055), (0, .075)], on(1.37), sides=16)
    rod("iron_forged", on(.55, -.085), on(1.20, -.085), .012, 8)
    rod("brass", on(1.18, -.085), on(1.27, -.05), .016, 8)
    box("iron_cast", (.11, .1, .09), on(.535), edge=.012)
    # The weight on the short end, with a white band so that the slant shows from far off.
    c = on(-.27)
    rod("iron_cast", (c[0], y - .09, c[2]), (c[0], y + .09, c[2]), .15, 24)
    tube("enamel_white", (c[0], y - .095, c[2]), (c[0], y - .085, c[2]), .12, .07, 24)
    # A slim mast behind it, with the wheel over which the rope goes down to the lever.
    back = .13
    beam("oak_dark", (0, back, .12), (0, back, 1.72), .09)
    for x in (-.26, .26):
        rod("oak_dark", (x, back, .13), (0, back, .62), .03, 8)
    sweep("iron_forged", [(0, back, 1.70), (0, back, 1.80), (0, .07, 1.87), (0, 0, 1.86)], .022)
    gear("brass", 16, .014, .035, (0, back, 1.6), X90, spokes=4, bore=.02)
    sweep("rope", [(0, 0, 1.86), (-.10, back - .06, 1.64), (-.115, back - .06, 1.55), (-.13, .02, .9), (px - .02, y + .06, pz + .05)], .012)
    rope_eye(1.84)


def signal_sensor():
    """A watching lens in a brass drum on a post, under a copper brow, with a listening trumpet to each side."""
    foot(.42)
    box("oak", (.19, .19, 1.0), (0, 0, .62), edge=.02)
    for x, y in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        rod("iron_forged", (x * .28, y * .28, .12), (x * .09, y * .09, .7), .022, 8)
    for z in (.3, .95):
        box("iron_forged", (.22, .22, .055), (0, 0, z), edge=.006)
    box("oak", (.34, .24, .1), (0, 0, 1.12), edge=.015)
    z = 1.49
    lathe("brass", [(0, -.14), (.31, -.14), (.345, -.11), (.345, .11), (.31, .14), (0, .14)], (0, 0, z), X90, sides=32)
    for s, turn in ((-1, X90), (1, X90.inverted())):
        here = (0, s * .14, z)
        lathe("iron_forged", [(.235, 0), (.30, 0), (.29, .045), (.245, .045), (.235, 0)], here, turn, sides=32)
        # A ground lens, deep in stepped rings of iron and brass.
        lathe("iron_forged", [(.24, 0), (.235, .012), (.19, .014), (0, .014)], here, turn, sides=32)
        lathe("brass", [(.19, .012), (.19, .042), (.17, .05), (.15, .042), (.15, .012)], here, turn, sides=32)
        lathe("glass_green", [(.15, .014), (.125, .034), (.08, .05), (0, .058)], here, turn, sides=28)
        for i in range(6):          # the leaves that narrow the sight
            a = i * pi / 3
            rivet((.213 * math.cos(a), s * .155, z + .213 * math.sin(a)), towards((0, s, 0)), .016, "brass")
        for i in range(8):
            a = i * pi / 4 + pi / 8
            rivet((.322 * math.cos(a), s * .14, z + .322 * math.sin(a)), towards((0, s, 0)), .022, "brass")
    # The brow over both faces, open to the lenses below it.
    lathe("copper", [(.343, -.23), (.40, -.23), (.40, .23), (.343, .23), (.343, -.23)], (0, 0, z), X90, sides=40,
          start=pi * .14, end=pi * .86)
    # The ears: trumpets that widen outwards.
    for s, turn in ((1, Y90), (-1, Y90.inverted())):
        lathe("copper", [(.05, 0), (.045, .06), (.075, .11), (.155, .155), (.14, .158), (.06, .11), (.028, .05), (.028, 0)],
              (s * .335, 0, z), turn, sides=24)
        tube("brass", (s * .335, 0, z), (s * .375, 0, z), .07, .02, 20)
    for s in (-1, 1):       # the cog that works its switch, on both sides of the post
        gear("brass", 14, .016, .03, (.0, s * .125, .98), X90, spokes=5, bore=.02)
    sweep("rope", [(.02, .02, 1.9), (.19, .02, 1.82), (.3, .02, 1.36), (.14, .08, 1.14), (.1, .09, .99)], .011)
    rope_eye(1.82)


def signal_gate():
    """A roofed frame: three weights for what comes in, meshed cogs that weigh them up."""
    for x in (-.40, .40):
        box("oak_dark", (.14, .66, .11), (x, 0, .055), edge=.015)
        box("oak_dark", (.12, .12, 1.56), (x, 0, .86), edge=.015)
        for s in (-1, 1):
            rod("oak", (x, s * .29, .1), (x, s * .05, .55), .032, 8)
    box("oak_dark", (.92, .14, .12), (0, 0, 1.57), edge=.015)
    box("oak", (.70, .09, .09), (0, 0, .24), edge=.012)
    # The roof, ridge along x, with a gable of boards at both ends.
    low, high, half = 1.58, 1.88, .42
    slope = math.atan2(high - low, half)
    long = math.hypot(half, high - low)
    for s in (-1, 1):       # boards, and on them rows of shingles that overlap
        box("oak_dark", (.96, long, .03), (0, s * half / 2, (low + high) / 2), turned(-s * slope, 0, 0), edge=.006)
        for k in range(3):
            t = (k + .5) / 3
            box("shingle_laid", (.99, long / 3 + .03, .028), (0, s * half * (1 - t), low + (high - low) * t + .034 + .004 * k),
                turned(-s * (slope - .03), 0, 0), edge=.006)
    for x in (-.43, .43):
        plate("oak", [(-.36, 0), (.36, 0), (0, high - low - .02)], .04, (x, 0, low + .02),
              turned(0, 0, pi / 2) @ X90, edge=.006)
    box("oak_dark", (1.0, .07, .05), (0, 0, high + .03), edge=.012)
    rope_eye(high)
    # The cogs, a large and a small one that mesh, on a rail between the posts.
    box("iron_forged", (.70, .04, .06), (0, .05, 1.26), edge=.006)
    for x, teeth, spokes in ((-.11, 20, 6), (.196, 14, 5)):
        gear("brass", teeth, .018, .045, (x, -.02, 1.26), X90, spokes=spokes, bore=.025,
             phase=0 if teeth == 20 else pi / 14)
        rod("iron_forged", (x, -.075, 1.26), (x, .06, 1.26), .025, 12)
    # The three weights on their cords, one of them drawn up.
    for x, z in ((-.22, .60), (0, .78), (.22, .60)):
        sweep("rope", [(x, .06, 1.52), (x, .0, 1.04), (x, 0, z + .14)], .012)
        lathe("bronze", [(0, -.15), (.07, -.15), (.092, -.12), (.092, .09), (.055, .13), (0, .14)], (x, 0, z), sides=20)
        lathe("enamel_white", [(.093, -.06), (.098, -.05), (.098, .03), (.093, .04)], (x, 0, z), sides=20)
        rod("iron_forged", (x, .02, 1.51), (x, .10, 1.51), .022, 8)


PIECES = {"signal_lever": signal_lever, "signal_sensor": signal_sensor, "signal_gate": signal_gate}
