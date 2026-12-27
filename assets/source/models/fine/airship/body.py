"""The whole airship, as one area. x east, y to the bow, z up; the one who flies it stands at the origin on the
deck, 0.9 m up, behind the wheel. It stays within 3.2 m from east to west and 6 m high, the room that the game
gives it, see `gait.rs`."""
import math
from math import pi

import bmesh

from kit import *  # noqa: F403

DECK = .9
# The envelope: (place along y, radius), its middle HIGH up.
SKIN = ((-3.15, .10), (-2.85, .52), (-2.3, .98), (-1.6, 1.30), (-.8, 1.47), (.1, 1.52), (1.0, 1.45), (1.8, 1.25),
        (2.45, .93), (2.95, .52), (3.25, .06))
HIGH, GORES = 5.0, 16      # high enough that the one at the wheel looks out under it
# The hull: (place along y, half width at the gunwale), a pointed arch to the bow and a square stern.
PLAN = ((-1.9, .70), (-1.45, .84), (-.8, .92), (0, .93), (.7, .88), (1.2, .74), (1.6, .52), (1.9, .28), (2.1, .04))
# Up the side: (height, share of the half width).
SIDE = ((.34, .58), (.52, .78), (.72, .90), (.93, .97), (1.12, 1.0), (1.31, 1.0))


def along(table, y):
    """The table's value at y."""
    for (a, va), (b, vb) in zip(table, table[1:]):
        if y <= b:
            return va + (vb - va) * (max(y, a) - a) / (b - a)
    return table[-1][1]


def lofted(surface, rows, faces_out=True, thick=.035, edge=.006):
    """A board bent along `rows` of two points each (lower edge, upper edge), as thick as told, inwards."""
    points = []
    for low, high in rows:
        low, high = V(low), V(high)
        inward = V((-1 if low.x > 0 else 1, 0, 0)) * thick
        points += [low, high, low + inward, high + inward]
    faces = []
    for i in range(len(rows) - 1):
        a, b = 4 * i, 4 * i + 4
        faces += [(a, b, b + 1, a + 1), (a + 2, a + 3, b + 3, b + 2), (a + 1, b + 1, b + 3, a + 3), (a, a + 2, b + 2, b)]
    n = 4 * (len(rows) - 1)
    faces += [(0, 1, 3, 2), (n, n + 2, n + 3, n + 1)]
    mesh = raw(points, faces)
    shape = bmesh.new()
    shape.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
    shape.to_mesh(mesh)
    shape.free()
    return finish(mesh, surface, edge=edge, grain=1)


def hull():
    stations = [-1.9 + 4.0 * i / 24 for i in range(25)]
    for side in (-1, 1):
        # Clinker built: each strake laps a finger over the one below.
        for n, ((z0, s0), (z1, s1)) in enumerate(zip(SIDE, SIDE[1:])):
            rows = [((side * (along(PLAN, y) * s0 + .018), y, z0 - .03), (side * along(PLAN, y) * s1, y, z1))
                    for y in stations]
            lofted("oak_dark" if n in (0, 4) else "oak", rows)
            for y in stations[1:-1:2]:
                x = along(PLAN, y) * s0 + .02
                rivet((side * x, y, z0 + .02), turned(0, side * pi / 2), .012, "bronze")
        # The gunwale and a rubbing strake below it.
        for z, wide, surface in ((1.33, .045, "oak_dark"), (1.11, .022, "bronze")):
            sweep(surface, [(side * (along(PLAN, y) + .012), y, z) for y in stations], wide, edge=.003)
    # The floor, the keel and two runners that it rests on.
    for i in range(-6, 7):
        x = i * .12
        ends = [y for y in stations if along(PLAN, y) * .9 > abs(x) + .05]
        box("oak", (.112, ends[-1] - ends[0], .05), (x, (ends[0] + ends[-1]) / 2, DECK - .025))
    box("oak_dark", (1.0, 3.3, .08), (0, -.15, .34))
    for side in (-1, 1):
        sweep("oak_dark", [(side * .5, -1.75, .30), (side * .55, -1.5, .07), (side * .55, 1.0, .07), (side * .45, 1.45, .14),
                           (side * .3, 1.62, .32)], .065)
        sweep("iron_forged", [(side * .55, -1.45, .02), (side * .55, 1.0, .02), (side * .45, 1.45, .08)], .022)
        for y in (-1.2, -.3, .6):
            beam("iron_forged", (side * .55, y, .1), (side * .42, y, .34), .05)
    # The stern board with a pointed arch in bronze.
    wide = along(PLAN, -1.9)
    plate("oak_dark", [(-wide * .6, .34), (wide * .6, .34), (wide, 1.34), (-wide, 1.34)], .07, (0, -1.9, 0), X90)
    pointed_frame("bronze", .62, .30, .045, .03, (0, -1.945, .55), turn=X90)
    # The stem: a curved post that ends in the guild's gear.
    sweep("oak_dark", [(0, 1.75, .28), (0, 2.05, .62), (0, 2.16, 1.05), (0, 2.17, 1.45), (0, 2.08, 1.72)], .07)
    gear("bronze", 16, .022, .05, (0, 2.08, 1.86), Y90, spokes=4)
    lathe("bronze", [(0, -.07), (.05, -.04), (.035, .04), (0, .07)], (0, 2.08, 1.86), Y90, 24)


def rail():
    """Bronze posts with a handrail and small pointed arches between them; open amidships to board."""
    for side in (-1, 1):
        for stretch in ((-1.85, -1.4, -.95, -.5), (.55, 1.0, 1.45)):
            tops = []
            for y in stretch:
                x = side * (along(PLAN, y) - .02)
                rod("iron_forged", (x, y, 1.33), (x, y, 1.72), .018, 12)
                lathe("bronze", [(0, 0), (.028, .01), (.02, .035), (0, .05)], (x, y, 1.76), sides=16)
                tops.append((x, y))
            sweep("oak_dark", [(x, y, 1.74) for x, y in tops], .028)
            for (xa, ya), (xb, yb) in zip(tops, tops[1:]):
                half = [((xa + (xb - xa) * t / 2), ya + (yb - ya) * t / 2, 1.34 + .34 * math.sin(t * pi / 2) ** .6)
                        for t in (0, .25, .5, .75, 1)]
                other = [(xb - (p[0] - xa), yb - (p[1] - ya), p[2]) for p in half]
                sweep("bronze", half, .008, round_=1)
                sweep("bronze", other, .008, round_=1)


def helm():
    """A ship's wheel on a post in front of the one who flies it."""
    beam("oak_dark", (0, .52, DECK), (0, .52, 1.66), .11)
    box("bronze", (.16, .15, .05), (0, .52, 1.67))
    hub = V((0, .40, 1.80))
    rod("iron_forged", hub, hub + V((0, .15, 0)), .028)
    gear("bronze", 12, .014, .035, hub + V((0, .09, 0)), X90, spokes=4)
    ring = [(hub.x + .26 * math.cos(2 * pi * i / 32), hub.y, hub.z + .26 * math.sin(2 * pi * i / 32)) for i in range(32)]
    sweep("oak", ring, .026, closed=True)
    for i in range(8):
        a = 2 * pi * i / 8
        way = V((math.cos(a), 0, math.sin(a)))
        rod("oak_dark", hub, hub + way * .34, .015, 10)
        rod("bronze", hub + way * .33, hub + way * .37, .02, 10)


def stove():
    """The firebox that warms the air: brick foot, iron drum with a glowing door to the helm, a brass flue."""
    for k, z in enumerate((.94, 1.02)):
        for i in range(4):
            box("iron_forged", (.145, .5, .072), (-.23 + .152 * i + .01 * (k % 2), -.72, z))
    lathe("iron_forged", [(0, 1.06), (.27, 1.06), (.29, 1.14), (.29, 1.52), (.22, 1.66), (.09, 1.74), (0, 1.74)],
          (0, -.72, 0), sides=32)
    for z in (1.16, 1.48):
        tube("iron_forged", (0, -.72, z), (0, -.72, z + .045), .305, .28)
    pointed_frame("bronze", .2, .14, .03, .04, (0, -.425, 1.18))
    plate("fire", [(-.09, 0), (.09, 0), (.09, .14), (0, .25), (-.09, .14)], .02, (0, -.43, 1.19), X90)
    for x in (-.05, 0, .05):
        rod("iron_forged", (x, -.41, 1.19), (x, -.41, 1.40), .007, 8)
    rod("bronze", (0, -.72, 1.72), (0, -.72, 3.2), .08)
    for z in (1.9, 2.5, 3.0):
        tube("bronze", (0, -.72, z), (0, -.72, z + .05), .097, .075)
    lathe("bronze", [(.08, 3.17), (.1, 3.2), (.19, 3.4), (.2, 3.43), (.17, 3.43), (.08, 3.25)], (0, -.72, 0), sides=32)


def radius(y):
    return along(SKIN, y)


def skin(y, angle, swell=1.0):
    r = radius(y) * swell
    return (r * math.sin(angle), y, HIGH + r * math.cos(angle))


def envelope():
    """Gores of silk that swell between their seams, hoops of bronze, a brass nose and four fins."""
    stations = [-3.15 + 6.4 * i / 32 for i in range(33)]
    across = 4
    for g in range(GORES):
        points, faces = [], []
        for y in stations:
            for k in range(across + 1):
                t = k / across
                points.append(skin(y, 2 * pi * (g + t) / GORES, 1 + .045 * math.sin(pi * t)))
        for i in range(len(stations) - 1):
            for k in range(across):
                a = i * (across + 1) + k
                faces.append((a, a + across + 1, a + across + 2, a + 1))
        mesh = raw(points, faces)
        shape = bmesh.new()
        shape.from_mesh(mesh)
        for face in shape.faces:
            middle = face.calc_center_median()
            face.normal_update()
            if face.normal.dot(V((middle.x, 0, middle.z - HIGH))) < 0:
                face.normal_flip()
        shape.to_mesh(mesh)
        shape.free()
        finish(mesh, "leather" if g % 4 == 1 else "linen", edge=0, grain=1)
        sweep("rope", [skin(y, 2 * pi * g / GORES, 1.006) for y in stations[::2]], .016, round_=0)
    for y in (-2.3, -.8, 1.0, 2.45):
        hoop = [skin(y, 2 * pi * i / 48, 1.028) for i in range(48)]
        sweep("bronze", hoop, .028, closed=True, round_=1)
        for i in range(16):
            rivet(skin(y, 2 * pi * (i + .5) / 16, 1.05), turned(0, 2 * pi * (i + .5) / 16), .02, "bronze")
    for end, way in ((3.22, 1), (-3.12, -1)):
        lathe("bronze", [(0, -.05), (.17, -.02), (.11, .08), (.03, .2), (.045, .24), (0, .3)], (0, end, HIGH),
              turned(-way * pi / 2), 32)
    # Fins: an oak frame with a pointed edge, cloth in it.
    outline = [(-3.45, .25), (-3.55, .9), (-3.15, 1.5), (-2.55, 1.15), (-1.85, .9), (-2.2, .25)]
    for k in range(4):
        a = k * pi / 2
        out = V((math.sin(a), 0, math.cos(a)))
        spot = [V((0, y, HIGH)) + out * r for y, r in outline]
        for p, q in zip(spot, spot[1:] + spot[:1]):
            rod("oak_dark", p, q, .03, 10)
        rod("oak", spot[0], spot[3], .02, 8)
        # A fan round its middle: the corners lie inside the frame, and a face with none in the open is left out.
        sides = V((math.cos(a), 0, -math.sin(a))) * .008
        n = len(spot)
        heart = sum(spot, V()) / n
        points = [p + sides for p in spot] + [p - sides for p in spot] + [heart + sides, heart - sides]
        faces = []
        for i in range(n):
            j = (i + 1) % n
            faces += [(2 * n, i, j), (2 * n + 1, j + n, i + n), (i, i + n, j + n, j)]
        mesh = raw(points, faces)
        shape = bmesh.new()
        shape.from_mesh(mesh)
        bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
        shape.to_mesh(mesh)
        shape.free()
        finish(mesh, "leather", edge=0)


def keel():
    """What the pilot sees overhead: a keel along the belly of the envelope, ribs that hug it, and two lamps."""
    under = [(0, y, HIGH - radius(y) * 1.05 - .03) for y in (-2.6, -2.0, -1.4, -.7, 0, .7, 1.4, 2.0, 2.5)]
    sweep("oak", under, .06)
    for y in (-2.0, -1.4, -.7, 0, .7, 1.4, 2.0):
        rib = [skin(y, pi + .8 * (i / 6 - 1), 1.065) for i in range(13)]
        sweep("oak_dark", rib, .028)
        rivet((0, y, HIGH - radius(y) * 1.05 - .09), turned(pi), .03, "bronze")
    for y in (-1.4, 1.4):
        low = HIGH - radius(y) * 1.05 - .09
        rod("iron_forged", (0, y, low), (0, y, low - .22), .008, 6)
        lathe("bronze", [(0, 0), (.09, -.03), (.095, -.05), (0, -.05)], (0, y, low - .22), sides=16)
        lathe("fire", [(0, -.05), (.07, -.07), (.075, -.17), (0, -.18)], (0, y, low - .22), sides=16)
        lathe("bronze", [(0, -.18), (.08, -.18), (.05, -.22), (0, -.23)], (0, y, low - .22), sides=16)


def rigging():
    """A spar under the silk and the ropes by which the gondola hangs from it."""
    for side in (-1, 1):
        spar = [(side * radius(y) * .62, y, HIGH - radius(y) * .83) for y in (-2.0, -1.4, -.7, 0, .7, 1.4, 2.0)]
        sweep("oak_dark", spar, .04)
        for y, to in ((-1.75, -1.4), (-1.75, -.7), (-.55, -.7), (-.55, .0), (.6, .0), (.6, .7), (1.45, .7), (1.45, 1.4)):
            x = side * (along(PLAN, y) + .03)
            top = (side * radius(to) * .62, to, HIGH - radius(to) * .83)
            rod("rope", (x, y, 1.34), top, .012, 8)
        for y in (-1.75, -.55, .6, 1.45):
            x = side * (along(PLAN, y) + .03)
            lathe("iron_forged", [(0, -.04), (.045, -.03), (.045, .03), (0, .04)], (x, y, 1.36), sides=12)


def fittings():
    """A lantern at the bow, an anchor on the side, coils of rope."""
    sweep("iron_forged", [(0, 2.14, 1.5), (0, 2.36, 1.62), (0, 2.42, 1.5)], .014)
    lathe("bronze", [(0, 1.46), (.07, 1.44), (.075, 1.42), (0, 1.42)], (0, 2.42, 0), sides=16)
    lathe("fire", [(0, 1.42), (.06, 1.40), (.065, 1.30), (0, 1.29)], (0, 2.42, 0), sides=16)
    lathe("bronze", [(0, 1.29), (.065, 1.29), (.04, 1.25), (0, 1.24)], (0, 2.42, 0), sides=16)
    for i in range(4):
        a = pi / 4 + i * pi / 2
        rod("iron_forged", (.065 * math.cos(a), 2.42 + .065 * math.sin(a), 1.28), (.065 * math.cos(a), 2.42 + .065 * math.sin(a), 1.43), .007, 6)
    x = along(PLAN, .2) + .09
    rod("iron_forged", (x, .2, .62), (x, .2, 1.3), .025, 12)
    rod("oak_dark", (x, .0, 1.22), (x, .4, 1.22), .022, 10)
    sweep("iron_forged", [(x, -.04, .86), (x, .04, .68), (x, .2, .6), (x, .36, .68), (x, .44, .86)], .028)
    sweep("rope", [(x, .2, 1.3), (x - .02, .24, 1.38), (x - .1, .26, 1.34)], .014)
    for n in range(3):
        coil = [(-.55 + (.17 - .03 * n) * math.cos(2 * pi * i / 24), .75 + (.17 - .03 * n) * math.sin(2 * pi * i / 24),
                 DECK + .02 + .035 * n) for i in range(24)]
        sweep("rope", coil, .022, closed=True, round_=1)


def screw():
    """The stern screw on its shaft. It turns with the way made, as a wheel does."""
    hub = V((0, -2.22, .86))
    rod("iron_forged", (0, -1.93, .86), hub, .035)
    lathe("bronze", [(0, 0), (.07, .02), (.06, .09), (0, .1)], (0, -1.93, .86), X90, 24)
    with moving("screw", hub, motion="wheel", axis="y"):
        lathe("bronze", [(0, -.07), (.085, -.05), (.085, .06), (0, .07)], (0, 0, 0), X90, 24)
        lathe("bronze", [(0, 0), (.06, .02), (0, .13)], (0, -.06, 0), X90, 24)
        for k in range(4):
            a = k * pi / 2 + pi / 4
            with placed(turn=turned(0, a)):
                plate("oak", [(-.04, .07), (.04, .07), (.14, .36), (.13, .55), (0, .66), (-.12, .52), (-.11, .32)],
                      .025, turn=turned(pi / 2) @ turned(0, .5))
                beam("bronze", (0, 0, .06), (0, 0, .3), .04, .03)


def cargo():
    """Sacks and a chest under a net in the stern. They show when something is carried."""
    with moving("cover", (0, -1.4, DECK), motion="cover", axis="z"):
        box("oak", (.55, .4, .3), (-.3, 0, .15))
        for z in (.05, .25):
            box("iron_forged", (.57, .42, .035), (-.3, 0, z))
        for x, y, z, s in ((.28, -.1, 0, 1.0), (.3, .22, 0, .85), (.02, -.05, .28, .7)):
            lathe("linen", [(0, 0), (.15 * s, .02), (.19 * s, .12 * s), (.16 * s, .28 * s), (.06 * s, .36 * s),
                            (.08 * s, .42 * s), (0, .43 * s)], (x, y, z), sides=20)
            tube("rope", (x, y, z + .34 * s), (x, y, z + .37 * s), .085 * s, .05 * s, 16)


def make():
    hull()
    rail()
    helm()
    stove()
    envelope()
    keel()
    rigging()
    fittings()
    screw()
    cargo()
    # All of these have corners close enough together for the masks: cutting them finer would only weigh.
    for thing, _ in parts:
        thing["coarse"] = True
