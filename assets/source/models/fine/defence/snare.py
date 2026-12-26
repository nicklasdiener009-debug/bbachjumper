"""Snare: 1 x 1 m and a hand high. A noose of laid rope round a slatted treadle, its knot, a toggle on the line held by a
notched trigger peg that the treadle's cord pulls, and the anchor peg with the line wound round it."""
import math

from parts.shared import *

LOOP, RADIUS = (-.07, -.07), .33
ANCHOR = V((.40, .40, 0))
TRIGGER = V((.34, .17, 0))


def along(points, step=.014):
    """The points of a line through `points`, smooth and about `step` apart."""
    p = [V(q) for q in points]
    p = [p[0] * 2 - p[1]] + p + [p[-1] * 2 - p[-2]]
    out = [p[1]]
    for a, b, c, e in zip(p, p[1:], p[2:], p[3:]):
        n = max(1, round((c - b).length / step))
        for i in range(1, n + 1):
            t = i / n
            out.append((b * 2 + (c - a) * t + (a * 2 - b * 5 + c * 4 - e) * t * t + (b * 3 - a - c * 3 + e) * t ** 3) / 2)
    return out


def laid(points, radius=.021, pitch=.11):
    """Three strands twisted round each other along the line."""
    line, run = along(points), 0.0
    strands = [[], [], []]
    for i, p in enumerate(line):
        way = (line[min(i + 1, len(line) - 1)] - line[max(i - 1, 0)]).normalized()
        side = way.cross(V((0, 0, 1))).normalized()
        up = side.cross(way)
        run += (p - line[max(i - 1, 0)]).length
        for k in range(3):
            a = 2 * pi * (run / pitch + k / 3)
            strands[k].append(p + (side * math.cos(a) + up * math.sin(a)) * radius * .47)
    for s in strands:
        sweep("rope", s, radius * .55, round_=-1)


def ring(x, y, z, r, thick, surface="rope"):
    sweep(surface, [(x + r * math.cos(2 * pi * i / 20), y + r * math.sin(2 * pi * i / 20), z) for i in range(20)], thick, closed=True, round_=-1)


def peg_stake(at_, wide, high, surface="oak"):
    """A split peg driven into the ground, its head battered to a low point."""
    x, y = at_.x, at_.y
    h = wide / 2
    foot = [(x - h, y - h), (x + h, y - h), (x + h, y + h), (x - h, y + h)]
    points = [(a, b, 0) for a, b in foot] + [(a, b, high - .022) for a, b in foot] + [(x, y, high)]
    faces = [(i, (i + 1) % 4, 4 + (i + 1) % 4, 4 + i) for i in range(4)] + [(4 + i, 4 + (i + 1) % 4, 8) for i in range(4)]
    finish(raw(points, faces), surface, None, .005, rounds=1, sharp=20)


def make():
    cx, cy = LOOP
    z = .023
    knot = V((cx + RADIUS * math.cos(pi / 4), cy + RADIUS * math.sin(pi / 4), z))
    d = dice()
    noose = [knot] + [(cx + (RADIUS + d.uniform(-.008, .008)) * math.cos(pi / 4 + 2 * pi * i / 24),
                       cy + (RADIUS + d.uniform(-.008, .008)) * math.sin(pi / 4 + 2 * pi * i / 24), z) for i in range(1, 24)] + [knot]
    laid(noose)
    laid([knot, (.235, .215, z + .006), (.275, .285, .040), (.33, .335, .050), (ANCHOR.x - .045, ANCHOR.y - .03, .052)])
    for k in range(4):                                  # the running knot: turns of rope round both parts
        q = knot + V((.707, .707, 0)) * (.006 + k * .017)
        u = V((-.707, .707, 0))
        sweep("rope", [q + u * .030 * math.cos(2 * pi * i / 14) + V((0, 0, .026 * math.sin(2 * pi * i / 14))) for i in range(14)], .0085, closed=True, round_=-1)
    # the anchor peg, its iron band and ring, the line wound round it
    peg_stake(ANCHOR, .066, .099, "oak")
    ring(ANCHOR.x, ANCHOR.y, .058, .040, .006, "iron_forged")
    for h in (.018, .037):
        ring(ANCHOR.x, ANCHOR.y, h, .044, .010)
    # the trigger: a peg with a notch, the toggle caught under its nose, the toggle's middle tied to the line
    peg_stake(TRIGGER, .060, .060)
    box("oak", (.055, .085, .024), (TRIGGER.x - .004, TRIGGER.y + .022, .077), turned(0, 0, .5), edge=.006)
    box("oak", (.034, .030, .022), (TRIGGER.x + .006, TRIGGER.y - .002, .060), turned(0, 0, .5), edge=.003)
    rod("oak_grey", (TRIGGER.x - .045, TRIGGER.y + .030, .052), (.245, .300, .052), .013, 10)
    ring(.268, .278, .048, .026, .006)
    nail((TRIGGER.x - .004, TRIGGER.y + .022, .089), (0, 0, 1), .018)
    # the treadle: three slats on two battens, bound with iron, and the cord from it to the trigger
    with placed((cx, cy, 0), turned(0, 0, .12)):
        for y in (-.075, .075):
            box("oak_dark", (.29, .035, .016), (0, y, .008), edge=.003)
        for i in (-1, 0, 1):
            box("oak", (.085, .25 - abs(i) * .03, .020), (i * .092, 0, .026), edge=.005, grain=1)
        for y in (-.075, .075):
            box("iron_forged", (.285, .020, .006), (0, y, .038), edge=.0015)
            for i in (-1, 0, 1):
                nail((i * .092, y, .041), (0, 0, 1), .014)
        ring(.15, 0, .030, .014, .004, "iron_forged")
    sweep("rope", along([(cx + .158, cy + .019, .032), (.19, -.015, .052), (.275, .075, .050), (TRIGGER.x - .01, TRIGGER.y - .02, .060)], .03), .007, round_=-1)
    ring(TRIGGER.x, TRIGGER.y, .052, .037, .0065)
