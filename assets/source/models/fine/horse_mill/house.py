"""The open gin frame over the ring, nothing that hides the walk or the wheel: four piers on the diagonals outside the
ring, each a post that rises into a pinnacle, and from each a great curved rib of oak, shod with iron. The four ribs meet
over the middle in a drum; from it the king post holds the two ties that carry the wheels, whose ends lie on two narrow
portals in the west and the east. In the south a pointed arch stands over the belt: the gate through which the fodder
comes, with the seat of the key part in its tip.
"""
from hearth import drive
from hearth import frame as smith
from horse_mill.sizes import *
from parts.shared import *

UP = V((0, 0, 1))


def side(k):
    """Seen from the middle: x looks out. 0 east, 2 north, 4 west, 6 south."""
    return placed((0, 0, 0), turned(0, 0, pi / 4 * k))


def soft(line, steps=5):
    """A smooth line through all these points."""
    out = []
    for i in range(len(line) - 1):
        a, b, c, d = (V(line[max(0, min(len(line) - 1, j))]) for j in (i - 1, i, i + 1, i + 2))
        out += [.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3) for t in (q / steps for q in range(steps))]
    return out + [V(line[-1])]


def opening():
    """The ring that the rafters press on, capped with lead, and a cresting of forged points on it."""
    low, high = RING
    for k in range(SIDES):
        length("oak", chamfered(OPEN, low, .105, high - low, .012), k, .003)
        length("iron_forged", [(OPEN - .066, high + .001), (OPEN + .066, high + .001), (OPEN + .074, high - .014), (OPEN + .080, high - .013), (OPEN + .070, high + .009), (OPEN, high + .022), (OPEN - .070, high + .009), (OPEN - .080, high - .013), (OPEN - .074, high - .014)], k, 0)
        half = OPEN * T8 - .045
        n = 8
        w = 2 * half / n
        with side(k):
            for z in (.030, .062):
                box("iron_forged", (.008, 2 * half, .010), (OPEN, 0, high + z), edge=0)
            for i in range(n):               # small arches that end in a point, a bead between them
                y = -half + w * (i + .5)
                line = [(y - w / 2 + .004, high + .062)] + [(y + p, q) for p, q in pointed(w - .008, high + .066, 4, 1.0)] + [(y + w / 2 - .004, high + .062)]
                smith.forged([V((OPEN, p, q)) for p, q in line], (1, 0, 0), .010, .007, edge=0)
                peak = high + .066 + (w - .008) * .866
                smith.loft("iron_forged", [[(OPEN + p * r, y + q * r, z) for p, q in ((1, 0), (0, 1), (-1, 0), (0, -1))] for z, r in ((peak - .004, .004), (peak + .016, .011), (peak + .052, .001))], edge=0)
            for s in (-1, 1):                # flat angles over the joints of the ring
                shape = [(0, -.017), (.17, -.017), (.19, -.026), (.225, 0), (.19, .026), (.17, .017), (0, .017)]
                end = (OPEN - .0555) * T8
                plate("iron_forged", [(s * (end - p), q) for p, q in shape][::-s], .006, (OPEN - .0555, 0, low + .085), SIDE, edge=.0012, rounds=1)
                for p in (.06, .15):
                    drive.nail((OPEN - .0585, s * (end - p), low + .085), towards((-1, 0, 0)), .017)


def ties():
    """Two long ties, both ends carved, lying on the two portals."""
    wide, (low, high) = .150, TIE
    end, tall = smith.carved_end(high - low), high - low
    x0, x1 = GABLE_FRONT + .10, -GABLE_FRONT - .16
    line = [(x0 + p, low + q) for p, q in end[::-1]] + [(x1 - p, low + q) for p, q in end]
    for s in (-1, 1):
        plate("oak", line[::-1] if area(line) < 0 else line, wide, (0, s * TIE_Y, 0), FRONT, edge=.006, rounds=1, grain=0)
        for x in (-PORTAL, PORTAL):          # bolts down into the posts
            drive.bolt((x, s * TIE_Y, high), None, .028)
    # the cross piece that holds the head of the turning post, bronze in its middle
    inner = TIE_Y - wide / 2
    plate("oak_dark", rect(.26, 2 * inner - .001), .150, (0, 0, low + .078), holes=[circle(.062, 32)], edge=.005, rounds=1, grain=1)
    lathe("bronze", [(.0405, low - .012), (.092, low - .012), (.092, low + .002), (.062, low + .004), (.062, low + .152), (.084, low + .153), (.084, low + .165), (.0405, low + .165), (.0405, low - .012)], sides=32)
    for s in (-1, 1):
        for t in (-1, 1):
            peg((t * .06, s * (TIE_Y + wide / 2), low + .078), (0, s, 0), .013, .008)
    # the saddle that the king post holds
    timber("oak", (0, -TIE_Y - .17, high + .065), (0, TIE_Y + .17, high + .065), .150, .130, .014, .22)
    for s in (-1, 1):                        # forged stirrups round tie and saddle
        for x in (-.052, .052):
            for t in (-1, 1):
                rod("iron_forged", (x * 1.75, s * TIE_Y + t * (wide / 2 + .011), low - .012), (x * 1.75, s * TIE_Y + t * (wide / 2 + .011), high + .150), .0095, 10, edge=0)
                drive.nut((x * 1.75, s * TIE_Y + t * (wide / 2 + .011), high + .1435), None, .022)
        for x in (-.091, .091):
            box("iron_forged", (.036, wide + .060, .012), (x, s * TIE_Y, low - .007), edge=.002, rounds=1)
            box("iron_forged", (.036, wide + .060, .012), (x, s * TIE_Y, high + .1365), edge=.002, rounds=1)


# ------------------------------------------------------------------------------------------------ piers and ribs

RIB = [(PIER - .08, 2.22), (4.33, 2.80), (4.00, 3.25), (3.30, 3.57), (2.30, 3.74), (1.30, 3.84), (.46, 3.95)]


def pier(k):
    with side(k), placed((PIER, 0, 0)):
        smith.squared("stone_cut", [(0, 0), (.33, 0), (.33, .17), (.31, .20), (.26, .22), (.245, .25), (.225, .52), (.235, .55), (.235, .59), (.19, .64), (0, .64)], (0, 0, 0), .008)
        drive.stopped("oak", .23, .23, .64, 2.52, .032, .14)
        smith.squared("iron_forged", [(.113, .645), (.126, .645), (.126, .72), (.113, .72), (.113, .645)], edge=.002)
        for s in (-1, 1):                    # straps out of the stone, nailed to the oak
            for t in (0, 1):
                place, turn = ((0, s * .120, 0), FRONT) if t else ((s * .120, 0, 0), SIDE)
                leaf = [(-.026, .63), (.026, .63), (.021, .95), (.036, .99), (.030, 1.02), (0, 1.09), (-.030, 1.02), (-.036, .99), (-.021, .95)]
                plate("iron_forged", leaf, .009, place, turn, edge=.0015, rounds=1)
                way = V((0, s, 0)) if t else V((s, 0, 0))
                for z in (.78, .88, .99):
                    drive.nail(way * .125 + UP * z, towards(way), .022)
        for z in (1.72, 2.32):
            drive.band(.23, .23, .040, (0, 0, z), .007)
        # the head, and above it the pinnacle
        drive.stack("oak_dark", [(.050, 2.50), (.060, 2.55), (.040, 2.58), (.040, 2.62), (.055, 2.65), (0, 2.66)], .25, .25)
        drive.stopped("oak", .15, .15, 2.66, 3.22, .022, .07)
        drive.stack("oak_dark", [(.030, 3.20), (.052, 3.23), (.052, 3.27), (.022, 3.30), (0, 3.31)], .15, .15)
        smith.squared("thatch", [(0, 3.28), (.150, 3.28), (.140, 3.33), (.072, 3.50), (.022, 3.66), (0, 3.68)], edge=.006)
        smith.squared("iron_forged", [(0, 3.64), (.030, 3.64), (.028, 3.69), (0, 3.70)])
        lathe("bronze", [(0, 3.69), (.018, 3.70), (.012, 3.73), (.040, 3.77), (.036, 3.81), (.010, 3.84), (.007, 3.93), (0, 3.96)], sides=14)


def rib(k):
    """One great rib: two layers of bent oak pinned together, a flat iron on its back with buds, and below it a brace
    with a forged wheel in the corner."""
    line = soft(RIB, 6)
    with side(k):
        path = [V((p.x, 0, p.y)) for p in line]
        n = len(path) - 1
        rings = []
        for i, p in enumerate(path):
            way = (path[min(i + 1, n)] - path[max(i - 1, 0)]).normalized()
            out = way.cross(V((0, 1, 0))).normalized()
            out = out if out.z + out.x > 0 else -out
            t = i / n
            w, hh = .165 - .035 * t, .215 - .065 * t
            rings.append([p + V((0, 1, 0)) * a + out * b for a, b in smith.eight(w, hh, .022)])
        smith.loft("oak", rings, edge=.002, grain=2)
        back, outs = [], []
        for i, p in enumerate(path):
            way = (path[min(i + 1, n)] - path[max(i - 1, 0)]).normalized()
            out = way.cross(V((0, 1, 0))).normalized()
            out = out if out.z + out.x > 0 else -out
            back.append(p + out * ((.215 - .065 * i / n) / 2 + .006))
            outs.append(out)
        smith.forged(back, (0, 1, 0), .085, .014, edge=.002)
        for i in range(3, n - 4, 3):
            drive.nail(back[i] + outs[i] * .008, towards(outs[i]), .024)
        for i in (12, 18, 24, 30):           # buds along the back
            out, way = outs[i], (path[i + 1] - path[i - 1]).normalized()
            lathe("bronze", [(.020, 0), (.025, .018), (.015, .032), (.038, .062), (.030, .090), (.010, .118), (0, .128)], back[i], towards(out - way * .5), sides=8)
        for i in (9, 21):                    # the two layers held by bands
            way = (path[i + 1] - path[i - 1]).normalized()
            smith.band(path[i], way, (0, 1, 0), .165 - .035 * i / n, .215 - .065 * i / n, .045, .009)
        # brace: from the post up to the rib
        arc = soft([(PIER - .11, 1.55), (4.25, 2.12), (4.05, 2.66), (3.68, 3.10), (3.22, 3.46)], 5)
        smith.forged([V((p.x, 0, p.y)) for p in arc], (0, 1, 0), .085, .080, "oak_dark", edge=.008)
        smith.forged([V((p.x - .040, 0, p.y - .025)) for p in arc[2:-2]], (0, 1, 0), .050, .010)
        # a forged wheel with a pointed quatrefoil fills the corner between post, brace and rib
        place, r = (4.135, 0, 2.90), .150
        tube("iron_forged", (4.135, -.016, 2.90), (4.135, .016, 2.90), r, r - .024, 32, .002, rounds=1)
        hole = []
        for i in range(4):
            a = pi / 2 * i + pi / 4
            q = r - .022
            hole += [(.42 * q * math.cos(a) + .40 * q * math.cos(a + t), .42 * q * math.sin(a) + .40 * q * math.sin(a + t)) for t in (1.95 * (2 * j / 8 - 1) for j in range(9))]
        plate("bronze", circle(r - .018, 32), .009, place, FRONT, holes=[flat(hole)], edge=0)


def tracery_under(k):
    """A thin forged chord under the rib and in the gap a row of rings that grow smaller towards the drum, each with a
    pointed quatrefoil: the rib becomes a girder as fine as a window."""
    line = soft(RIB, 6)

    def under(r, deep):
        for a, b in zip(line, line[1:]):
            if b.x <= r <= a.x:
                t = (a.x - r) / (a.x - b.x)
                z = a.y + (b.y - a.y) * t
                slope = (b.y - a.y) / (b.x - a.x)
                return z - deep * math.sqrt(1 + slope * slope)
        raise ValueError(r)
    with side(k):
        gap = lambda r: .07 + .36 * min(1, max(0, (r - .5) / 3.0))
        chord = [V((r, 0, under(r, .09 + gap(r)))) for r in (3.66 - 3.16 * i / 24 for i in range(25))]
        smith.forged(chord, (0, 1, 0), .050, .030, edge=.002)
        r = 3.50
        while r > .85:
            size = gap(r) / 2 + .006
            middle = (r, 0, under(r, .085 + size))
            tube("iron_forged", (r, -.014, middle[2]), (r, .014, middle[2]), size, size - .020, 24, .002, rounds=1)
            if size > .07:
                hole = []
                for i in range(4):
                    a = pi / 2 * i + pi / 4
                    q = size - .018
                    hole += [(.42 * q * math.cos(a) + .40 * q * math.cos(a + t), .42 * q * math.sin(a) + .40 * q * math.sin(a + t)) for t in (1.95 * (2 * j / 8 - 1) for j in range(9))]
                plate("bronze", circle(size - .014, 24), .008, middle, FRONT, holes=[flat(hole)], edge=0)
            r -= size * 2 + .012


def hoop():
    """Four forged rods bind the ribs to each other, a lantern-shaped drop in the middle of each."""
    r, z = 2.30, 3.69
    for k in range(4):
        a, b = (V((r * math.cos(pi / 4 + pi / 2 * q), r * math.sin(pi / 4 + pi / 2 * q), z)) for q in (k, k + 1))
        rod("iron_forged", a, b, .014, 8, edge=0)
        m = (a + b) / 2
        lathe("bronze", [(0, -.11), (.012, -.095), (.034, -.055), (.028, -.020), (.016, -.008), (.024, 0), (.016, .010), (0, .020)], m, sides=10)
        for end, other in ((a, b), (b, a)):
            way = (other - end).normalized()
            lathe("iron_forged", [(.016, 0), (.030, .004), (.030, .040), (.016, .046)], end + way * .05, towards(way), sides=10)


def drum():
    """The eight-sided drum of oak in which the ribs meet, a toothed ring of bronze round its foot."""
    low, high = HUB
    lathe("oak", [(0, low), (.40, low), (.47, low + .045), (.47, high - .045), (.42, high), (0, high)], sides=8, turn=turned(0, 0, pi / 8), edge=.008, rounds=1, sharp=25)
    for z in (low + .050, high - .070):
        lathe("iron_forged", [(.512, z), (.522, z), (.522, z + .030), (.512, z + .030), (.512, z)], sides=8, turn=turned(0, 0, pi / 8), edge=.002, rounds=1)
    with placed((0, 0, low - .012)):
        drive.gear("bronze", 48, .0205, .030, spokes=8, bore=.16, hub=.22)


def king():
    foot, head = TIE[1] + .130, HUB[0] + .02
    drive.stopped("oak", .15, .15, foot, head, .022, .10)
    for s in (-1, 1):                        # straps hold the saddle to the king post
        plate("iron_forged", [(-.024, TIE[1] - .004), (.024, TIE[1] - .004), (.019, 3.38), (.030, 3.41), (0, 3.48), (-.030, 3.41), (-.019, 3.38)], .008, (s * .090, 0, 0), SIDE, edge=.0015, rounds=1)
        for z in (3.06, 3.20, 3.30, 3.40):
            drive.nail((s * .094, 0, z), towards((s, 0, 0)), .020)
    for k in range(4):                       # four struts under the drum
        a = pi / 2 * k
        way = V((math.cos(a), math.sin(a), 0))
        timber("oak", way * .075 + UP * 3.46, way * .36 + UP * (HUB[0] + .015), .065, .085, .010, .10)
    drive.band(.15, .15, .036, (0, 0, head - .10), .007)


# ------------------------------------------------------------------------------------------------ the east portal

def portal_east():
    """Two posts under the east ends of the ties, a rail between them and two braces that make a pointed arch."""
    x = PORTAL
    for s in (-1, 1):
        y = s * TIE_Y
        smith.squared("stone_cut", [(0, 0), (.150, 0), (.150, .14), (.135, .16), (.105, .19), (.100, .26), (0, .26)], (x, y, 0), .006)
        drive.stopped("oak", .15, .15, .26, TIE[0], .022, .12, (x, y, 0))
        for z in (.33, 2.20, TIE[0] - .045):
            drive.band(.15, .15, .034, (x, y, z), .006)
    inner = TIE_Y - .075
    for z in (1.30, 2.42):
        timber("oak", (x, -inner - .01, z), (x, inner + .01, z), .10, .11, .012, .05)
    for s in (-1, 1):
        smith.brace((x, s * inner, 1.96), (0, -s, 0), 2.365, None, .055, .055, R=.62)
    for s in (-1, 1):                        # an iron cross below, against racking
        rod("iron_forged", (x, -s * inner, 1.35), (x, s * inner, 1.90), .012, 8, edge=0)


# ------------------------------------------------------------------------------------------------ the gate of the fodder

GATE_X, GATE_Y, SPRING = .70, -4.66, 1.95


def gate():
    """Two posts beside the belt and a pointed arch over it, shod with iron, a small thatched cope on each post. In the
    tip sits the seat of the key part, a toothed bronze ring that faces the player."""
    for s in (-1, 1):
        x = s * GATE_X
        smith.squared("stone_cut", [(0, 0), (.150, 0), (.150, .13), (.135, .155), (.100, .18), (.095, .28), (0, .28)], (x, GATE_Y, 0), .006)
        drive.stopped("oak", .14, .14, .28, SPRING + .02, .022, .10, (x, GATE_Y, 0))
        for z in (.36, 1.20, SPRING - .06):
            drive.band(.14, .14, .034, (x, GATE_Y, z), .006)
    wide, band = 2 * GATE_X - .14, .14
    line = pointed(wide, SPRING, 18, .88)
    out = outward(line, band)
    with placed((0, GATE_Y, 0), FRONT):
        plate("oak", flat([*out, *line[::-1]])[::-1], .10, (0, 0, 0), edge=.008, rounds=1, grain=0)
    for dy in (-.056, .056):                 # iron along both edges of the arch
        for part, lift in ((line, .012), (out, -.012)):
            path = [V((p, GATE_Y + dy, q)) for p, q in outward(part, lift)]
            smith.forged(path, (0, 1, 0), .010, .022, edge=0)
        for i in range(3, len(out) - 3, 3):
            p = (V(line[i]) + V(out[i])) / 2
            drive.nail((p.x, GATE_Y + dy * .93, p.y), towards((0, dy, 0)), .022)
    top = tip(wide, SPRING, .88)
    # tie across the springing and the ring of the key part above it
    z = SPRING + .26
    half = .50
    rod("iron_forged", (-half, GATE_Y, z), (half, GATE_Y, z), .014, 8, edge=0)
    heart = (0, GATE_Y - .02, z + .25)
    rod("iron_forged", (0, GATE_Y, z), (0, GATE_Y, z + .05), .016, 8, edge=0)
    rod("iron_forged", (0, GATE_Y, z + .47), (0, GATE_Y, top + .02), .016, 8, edge=0)
    with placed((0, GATE_Y, z + .25), FRONT):
        drive.gear("bronze", 30, .016, .040, spokes=0, bore=.160, rim=.05)
        tube("bronze", (0, 0, -.032), (0, 0, .032), .180, .150, 40, .004)
        plate("iron_forged", circle(.160, 32), .008, (0, 0, -.022), edge=0)
        for i in range(8):                   # eight pointed leaves round the seat
            with placed((0, 0, -.006), turned(0, 0, pi / 4 * i + pi / 8)):
                plate("bronze", [(.190, -.034), (.232, -.026), (.285, 0), (.232, .026), (.190, .034)], .012, edge=.002, rounds=1)
    mark("slot_key_part", (0, GATE_Y - .045, z + .25))
    # the tip: a bronze bud over the arch
    lathe("bronze", [(0, 0), (.040, .005), (.026, .040), (.052, .085), (.040, .130), (.012, .170), (.008, .230), (0, .250)], (0, GATE_Y, top + band * 1.05), sides=16)
    for s in (-1, 1):
        x = s * GATE_X
        drive.stack("oak_dark", [(.050, SPRING + .01), (.062, SPRING + .06), (.040, SPRING + .09), (0, SPRING + .10)], .15, .15, (x, GATE_Y, 0))
        smith.squared("thatch", [(0, SPRING + .09), (.145, SPRING + .09), (.130, SPRING + .15), (.050, SPRING + .34), (0, SPRING + .37)], (x, GATE_Y, 0), .006)
        lathe("bronze", [(0, SPRING + .35), (.014, SPRING + .36), (.026, SPRING + .41), (.008, SPRING + .45), (0, SPRING + .49)], (x, GATE_Y, 0), sides=12)


def make():
    for k in (1, 3, 5, 7):
        pier(k)
        rib(k)
        tracery_under(k)
    hoop()
    drum()
    king()
    ties()
    portal_east()
    gate()
