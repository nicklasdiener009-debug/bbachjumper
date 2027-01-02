"""Plain pieces for whatever can be built and has no finished model yet, so
that nothing in the running game is invisible. Every size and opening comes from content/data. A
finished model with the same id takes the place of its piece here without any other change.

A machine is a workshop: stone foot, oak frame with plaster between, a roof, and a dark doorway at
each opening, through which the goods go in and come out. What is much higher than wide stands on
four legs above a small workshop, and a gate is a gate. Nothing here moves. Places are metres,
east, up, north from the middle of the floor, as in the content.
"""
import json
import math

import clock

# Metres that one picture covers, see metres_per_picture in assets/style/looks.json.
WIDE = {"oak": 1.6, "dark_oak": 1.6, "pale_oak": 1.6, "black_wood": 1.6, "clay_tile": 1.6, "green_shingle": 1.6,
        "stone": 1.8, "brick": 1.8, "slate": 1.8, "ore": 1.8, "coal": 1.8,
        "iron": 0.9, "bronze": 0.9, "plaster": 2.4, "leather": 0.8, "straw": 0.5, "white_cloth": 0.5, "liquid": 1.0}
ROOFS = {"extractor": "clay_tile", "generator": "green_shingle"}
# Two piers with a way through.
GATES = ("raid_gate", "portal")
# Open ground with a fence, so that the animals in it are seen.
YARDS = ("pasture", "goose_pen", "kennel", "stud_fold")
# Horses and carts, which crates/drawing/src/moving.rs moves about.
MOVERS = ("cart", "hand_cart", "mount", "rail", "boat", "skiff", "steam_wagon", "airship")
WHEEL = 0.55
FACING = {"north": (0, 1), "south": (0, -1), "east": (1, 0), "west": (-1, 0)}
# What lies on belts, by the category of an item.
LIES_AS = {"ore": "lump", "by_product": "lump", "crop": "sack", "material": "box", "alchemy": "sack", "treatment": "sack",
           "metal": "bar", "wood": "log", "textile": "roll", "barrel": "barrel", "part": "gear", "machine_part": "gear", "food": "sack",
           "reagent": "sack"}


class Piece:
    """Corners and triangles per material, in the form that bake.write takes."""

    def __init__(self):
        self.out = {}
        self.moves = ((0.0, 0.0),) * 4

    def part(self, kind=0, at=(0.0, 0.0, 0.0), axis=(0.0, 0.0, 0.0), turns=0.0, phase=0.0):
        """What comes after this moves so, around `at`; without anything it stands still. See bake.py."""
        (e, u, n), (x, y, z) = at, axis
        self.moves = ((n, e), (u, kind + phase), (z, x), (y, turns))

    def face(self, material, corners, shade=1.0, normals=None):
        """A flat face; its corners go round against the clock, seen from outside. `normals`: which way each corner
        looks, for a face that is a piece of something round."""
        # The other name keeps them apart from scanned pictures that a finished model brings along.
        m = self.out.setdefault("plain_" + material, {"at": [], "normal": [], "tangent": [], "colour": [], "index": [],
                                           "uv": [[] for _ in range(7)]})
        # From east, up, north to the axes of the file, see bake.turned.
        p = [(n, u, e) for e, u, n in corners]
        a, b = ([p[i][k] - p[0][k] for k in range(3)] for i in (1, 2))
        normal = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
        size = math.hypot(*normal)
        normal = tuple(v / size for v in normal)
        # The picture lies level on walls. On floors it runs north.
        flat = math.hypot(normal[0], normal[2])
        along = (normal[2] / flat, 0.0, -normal[0] / flat) if flat > 0.1 else (1.0, 0.0, 0.0)
        across = (normal[1] * along[2] - normal[2] * along[1], normal[2] * along[0] - normal[0] * along[2],
                  normal[0] * along[1] - normal[1] * along[0])
        first, wide = len(m["at"]), WIDE[material]
        for c, own in zip(p, [(n, u, e) for e, u, n in normals] if normals else [normal] * len(p)):
            m["at"].append(c)
            m["normal"].append(own)
            m["tangent"].append((*along, 1.0))
            m["colour"].append((shade, shade, shade, 1.0))
            here = [sum(x * y for x, y in zip(c, way)) / wide for way in (along, across)]
            for i, uv in enumerate(m["uv"]):
                uv.append((here[0], -here[1]) if i == 0 else self.moves[i - 3] if i > 2 else (0.0, 0.0))
        for i in range(1, len(p) - 1):
            m["index"] += [first, first + i, first + i + 1]

    def solid(self, material, low, high, shade=1.0, ends=True):
        """Between two rings with the same number of corners, going round against the clock seen from above."""
        count = len(low)
        for i in range(count):
            j = (i + 1) % count
            self.face(material, [low[i], low[j], high[j], high[i]], shade)
        if ends:
            self.face(material, high, shade)
            self.face(material, low[::-1], shade)

    def turned(self, material, rings, shade=1.0):
        """Something round without edges: rings of equally many corners, going round against the clock seen from the
        last one, closed by flat ends."""
        count, looks = len(rings[0]), [[[0.0] * 3 for _ in ring] for ring in rings]
        sides = [(r, i, (i + 1) % count) for r in range(len(rings) - 1) for i in range(count)]
        for r, i, j in sides:
            a, b, c, d = rings[r][i], rings[r][j], rings[r + 1][j], rings[r + 1][i]
            u, v = ([y[k] - x[k] for k in range(3)] for x, y in ((a, c), (b, d)))
            # East, up, north is a left-handed order, so the other way round than usual.
            n = [u[2] * v[1] - u[1] * v[2], u[0] * v[2] - u[2] * v[0], u[1] * v[0] - u[0] * v[1]]
            for ring, k in ((r, i), (r, j), (r + 1, j), (r + 1, i)):
                looks[ring][k] = [x + y for x, y in zip(looks[ring][k], n)]
        looks = [[tuple(x / (math.hypot(*n) or 1.0) for x in n) for n in ring] for ring in looks]
        for r, i, j in sides:
            self.face(material, [rings[r][i], rings[r][j], rings[r + 1][j], rings[r + 1][i]], shade,
                      [looks[r][i], looks[r][j], looks[r + 1][j], looks[r + 1][i]])
        self.face(material, rings[-1], shade)
        self.face(material, rings[0][::-1], shade)

    def worn(self, material, low, high, by, shade=1.0):
        """A box whose edges are worn round by so many metres; its sides stay flat."""
        (a, b, c), (d, e, f) = low, high

        def ring(up, less):
            w, x, y, z = a + less, d - less, c + less, f - less
            return [(w + by, up, y), (x - by, up, y), (x, up, y + by), (x, up, z - by), (x - by, up, z), (w + by, up, z), (w, up, z - by), (w, up, y + by)]
        out = [(0, 0, -1)] * 2 + [(1, 0, 0)] * 2 + [(0, 0, 1)] * 2 + [(-1, 0, 0)] * 2
        rings = [(ring(b, by), [(0, -1, 0)] * 8), (ring(b + by, 0.0), out), (ring(e - by, 0.0), out), (ring(e, by), [(0, 1, 0)] * 8)]
        for (under, one), (over, other) in zip(rings, rings[1:]):
            for i in range(8):
                j = (i + 1) % 8
                self.face(material, [under[i], under[j], over[j], over[i]], shade, [one[i], one[j], other[j], other[i]])
        self.face(material, rings[-1][0], shade)
        self.face(material, rings[0][0][::-1], shade)

    def box(self, material, low, high, shade=1.0):
        (a, b, c), (d, e, f) = low, high
        self.solid(material, *([(a, u, c), (d, u, c), (d, u, f), (a, u, f)] for u in (b, e)), shade)

    def rod(self, material, start, end, radius, sides=8, shade=1.0):
        """Round, along east, up or north."""
        way = next(k for k in range(3) if abs(end[k] - start[k]) > 1e-6)
        # Two directions across, so that the ring goes round against the clock seen from its end.
        one, other = [(2, 1), (0, 2), (1, 0)][way]
        if end[way] < start[way]:
            start, end = end, start

        def ring(at):
            out = []
            for i in range(sides):
                p, turn = list(at), math.tau * i / sides
                p[one] += radius * math.cos(turn)
                p[other] += radius * math.sin(turn)
                out.append(tuple(p))
            return out
        (self.turned if sides > 4 else lambda m, rings, x: self.solid(m, *rings, x))(material, [ring(start), ring(end)], shade)


def metres(cm):
    return [v / 100.0 for v in cm]


def shade_of(number):
    """No two boards are quite alike."""
    return 0.86 + 0.14 * ((number * 37 % 11) / 10.0)


def spread(low, high, apart):
    """Places from one end to the other, not further apart than that."""
    count = max(1, math.ceil((high - low) / apart - 1e-6))
    return [low + (high - low) * i / count for i in range(count + 1)]


def workshop(size, ports, kind, level):
    """`level` 0 is the finest, 3 only a body with a roof."""
    p, (w, h, d) = Piece(), size
    x, z = w / 2 - 0.35, d / 2 - 0.35
    foot, eaves = min(0.4, h * 0.1), h * 0.62
    p.box("stone", (-x - 0.1, 0.0, -z - 0.1), (x + 0.1, foot, z + 0.1))
    p.box("plaster", (-x + 0.12, foot, -z + 0.12), (x - 0.12, eaves, z - 0.12))
    roof(p, ROOFS.get(kind, "slate"), x + 0.3, z + 0.3, eaves, h, level)
    if level < 3:
        thick = 0.13
        for at in spread(-x + thick, x - thick, max(3.2, w / 7) if level < 2 else 99.0):
            for side in (-z + thick, z - thick):
                p.box("dark_oak", (at - thick, foot, side - thick), (at + thick, eaves, side + thick))
        for at in spread(-z + thick, z - thick, max(3.2, d / 7) if level < 2 else 99.0)[1:-1]:
            for side in (-x + thick, x - thick):
                p.box("dark_oak", (side - thick, foot, at - thick), (side + thick, eaves, at + thick))
    if level < 2:
        for up in (foot, eaves - 0.24, *([(foot + eaves) / 2 + 0.6] if eaves > 3.5 else [])):
            for side in (-1, 1):
                a, b = sorted((side * (z - 0.03), side * (z - 0.22)))
                p.box("oak", (-x + 0.27, up, a), (x - 0.27, up + 0.22, b))
                a, b = sorted((side * (x - 0.03), side * (x - 0.22)))
                p.box("oak", (a, up, -z + 0.27), (b, up + 0.22, z - 0.27))
    for port in ports:
        opening(p, port, level)
    return p


def tower(size, ports, kind, level):
    """A workshop as high as its openings need, and above it a cabin on four leaning legs."""
    w, h, d = size
    low = min(h * 0.45, 7.0)
    p = workshop((w, low, d), ports, kind, level)
    deck, thick = h * 0.74, 0.22 if level < 3 else 0.3
    x, z = w / 2 - 0.7, d / 2 - 0.7

    def corners(up):
        """The middle of the four legs at this height; they lean inwards."""
        part = 1.0 - 0.4 * up / deck
        return [(i * x * part, up, k * z * part) for i, k in ((-1, -1), (1, -1), (1, 1), (-1, 1))]

    def ring(at, half):
        return [(at[0] + i * half, at[1], at[2] + k * half) for i, k in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    start = low * 0.5
    for a, b in zip(corners(start), corners(deck)):
        p.solid("dark_oak", ring(a, thick), ring(b, thick), ends=False)
    if level < 2:
        for up in (low + (deck - low) * k / 3 for k in (1, 2)):
            (a, _, c), _, (e, _, f), _ = corners(up)
            for side in (c, f):
                p.box("oak", (a, up, side - 0.1), (e, up + 0.24, side + 0.1))
            for side in (a, e):
                p.box("oak", (side - 0.1, up + 0.26, c), (side + 0.1, up + 0.5, f))
    (a, _, c), _, (e, _, f), _ = corners(deck)
    if level < 3:
        p.box("oak", (a - 0.6, deck, c - 0.6), (e + 0.6, deck + 0.2, f + 0.6))
    p.box("plaster", (a, deck + (0.2 if level < 3 else 0.0), c), (e, h * 0.88, f))
    roof(p, ROOFS.get(kind, "slate"), e + 0.5, f + 0.5, h * 0.88, h, level)
    return p


def gate(size, ports, level):
    """Two stone piers and a lintel; an iron band around each."""
    p, (w, h, d) = Piece(), size
    thick, top = w * 0.2, h * 0.78
    for i, side in enumerate((-1, 1)):
        a, b = sorted((side * (w / 2 - 0.1), side * (w / 2 - thick)))
        p.box("stone", (a, 0.0, -d / 2 + 0.1), (b, top, d / 2 - 0.1), shade_of(i))
        for up in (top * 0.3, top * 0.7) if level < 2 else ():
            p.box("iron", (a - 0.05, up, -d / 2 + 0.05), (b + 0.05, up + 0.25, d / 2 - 0.05))
    p.box("stone", (-w / 2 + 0.1, top, -d / 2 + 0.1), (w / 2 - 0.1, h * 0.92, d / 2 - 0.1), shade_of(3))
    p.box("dark_oak", (-w / 2, h * 0.92, -d / 2), (w / 2, h, d / 2))
    for port in ports:
        opening(p, port, level)
    return p


# What a plain workshop gives off while it works. A finished model brings its own marks instead.
WORKS = {
    "hearth": "fire smoke", "kiln": "fire smoke", "crucible": "fire smoke sparks", "boiling_vat": "fire steam",
    "still": "fire steam", "blast_works": "fire smoke sparks", "coal_engine": "fire smoke steam",
    "wood_engine": "fire smoke", "oil_engine": "smoke", "great_engine": "smoke steam",
    "shaping_bench": "sparks", "masters_hall": "sparks",
    "mill": "dust", "horse_mill": "dust", "joiner_bench": "dust", "cooperage": "dust", "grand_workshop": "dust",
    "carving_shop": "dust", "mine_head_1": "dust", "mine_head_2": "dust", "mine_head_3": "dust",
    "deep_shaft": "dust",
}


def spots(one):
    """(mark, place, more) of what a working machine gives off: flames, sparks and dust in front of the
    south wall, beside the opening, and smoke and steam at the top of their own chimney."""
    w, h, d = metres(one["size_cm"])
    front, aside = -d / 2 + 0.15, w * 0.28
    where = {
        "fire": [("fire_1", (aside, 0.45, front), " size 1.5"), ("light_1", (aside, 1.2, front - 0.4), "")],
        "smoke": [("smoke_1", (w * 0.3, h, -d * 0.25), "")],
        "steam": [("steam_1", (-w * 0.3, h, -d * 0.25), "")],
        # One stroke for each turn of the shaft.
        "sparks": [("sparks_1", (-aside, 1.3, front), " per 24 at 0.5")],
        "dust": [("dust_1", (-aside, 0.3, front), " size 1.5")],
    }
    return [spot for kind in WORKS.get(one["id"], "").split() for spot in where[kind]]


def marks_of_work(one):
    return [f"{name} {x:.4f} {y:.4f} {z:.4f}{more}" for name, (x, y, z), more in spots(one)]


def chimneys(p, one, level):
    """Not on the farthest level, which is only a body with a roof."""
    if level > 2:
        return
    for name, (x, top, z), _ in spots(one):
        if name.startswith(("smoke_", "steam_")):
            p.box("stone", (x - 0.3, top * 0.4, z - 0.3), (x + 0.3, top, z + 0.3))


def post(size, level):
    """Where a clockwork guard stands: a flat stone with a bronze rim. The guard itself is drawn with the people, so
    nothing here may rise past its ankles."""
    p, sides = Piece(), (16, 12, 8, 8)[level]
    half = min(size[0], size[2]) / 2
    p.turned("stone", [ring(0, 0, 0, half, sides), ring(0, 0.03, 0, half - 0.02, sides)], 0.8)
    if level < 3:
        p.turned("bronze", [ring(0, 0.03, 0, half - 0.07, sides), ring(0, 0.045, 0, half - 0.09, sides)])
        p.turned("stone", [ring(0, 0.045, 0, half - 0.15, sides), ring(0, 0.05, 0, half - 0.16, sides)], 0.65)
    if level < 2:
        # Iron studs like the hours of a dial: the guard is a work of clockwork.
        for x, y, z in ring(0, 0, 0, half - 0.115, 12):
            p.box("iron", (x - 0.025, 0.045, z - 0.025), (x + 0.025, 0.065, z + 0.025))
    return p


def arm(p, size, level):
    """A mast on the front corner with an arm that says how the machine does: motion.hlsl moves it, and its paint comes
    from there too. It stays within what stops a body, in front of the roof."""
    w, h, d = size
    x, z, top, long = -w / 2 + 0.2, -d / 2 + 0.1, h - 0.1, min(1.3, w * 0.3)
    p.box("dark_oak", (x - 0.08, h * 0.35, z - 0.05), (x + 0.08, top, z + 0.08))
    p.part(4, (x, top - 0.25, z), (0.0, 0.0, 1.0))
    # Narrow at the mast and wide at its end, so it is plain which way it points.
    p.solid("oak", *([(x, up - 0.07, z - s), (x + long, up - 0.2, z - s), (x + long, up + 0.2, z - s), (x, up + 0.07, z - s)]
                     for up, s in ((top - 0.25, 0.05), (top - 0.25, 0.09))))
    p.part()


def machine(one, level):
    """What works has an arm that says how it does."""
    p = body(one, level)
    if one["kind"] in ("crafter", "extractor", "generator", "power_storage") and one["id"] not in YARDS and level < 3:
        arm(p, metres(one["size_cm"]), level)
    return p


def body(one, level):
    size, ports = metres(one["size_cm"]), one["ports"]
    w, h, d = size
    if one["id"] in GATES:
        return gate(size, ports, level)
    if one["id"] in YARDS:
        return yard(size, ports, level)
    if one["id"] in NEW:
        return newcomer(one, level)
    if one["id"] == "trencher_table":
        return table(one, level)
    if one["id"] == "clockwork_guard":
        return post(size, level)
    if h <= 4.0:
        return coffer(size, ports, level)
    # A workshop on the ground takes at least 5 m up to the top of its openings.
    if h > 1.4 * max(w, d) and h > 12.0:
        p = tower(size, ports, one["kind"], level)
        chimneys(p, one, level)
        return p
    p = workshop(size, ports, one["kind"], level)
    chimneys(p, one, level)
    if (glass := gauge(one)) and level < 3:
        (x, up, z), high = glass
        # The glass itself comes from the game, as high as the tank is full.
        for at in (up - 0.12, up + high):
            p.box("bronze", (x - 0.14, at, z - 0.14), (x + 0.14, at + 0.12, z + 0.14))
        for side in (-0.11, 0.11) if level < 2 else ():
            p.box("bronze", (x - 0.02, up, z + side - 0.02), (x + 0.02, up + high, z + side + 0.02))
    return p


def only(p, states, names, kind=0, at=(0.0, 0.0, 0.0), axis=(0.0, 0.0, 0.0), turns=0.0):
    """What comes after this is seen only in the named states of `states`, and may turn; see bake.seen."""
    p.part(kind + 32 * sum(1 << states.index(n) for n in names.split()), at, axis, turns)


def ring(x, y, z, radius, sides):
    return [(x + radius * math.cos(math.tau * i / sides), y, z + radius * math.sin(math.tau * i / sides)) for i in range(sides)]


def wheel(p, x, y, z, radius, level, material="oak"):
    """A wheel whose axle runs east, as spokes and a rim of short boards."""
    for i in range((10, 8, 6, 4)[level]):
        a = math.tau * i / (10, 8, 6, 4)[level]
        for r, half in ((radius * 0.5, 0.12), (radius, 0.3)):
            up, north = y + r * math.cos(a), z + r * math.sin(a)
            p.box(material, (x - 0.15, up - half, north - half), (x + 0.15, up + half, north + half))
    p.box("iron", (x - 0.3, y - 0.2, z - 0.2), (x + 0.3, y + 0.2, z + 0.2))


# Which states each new machine has, the usual one first; docs/plan/DRAWING-MACHINES.md.
STATED = {"charcoal_clamp": "banked burning drawn", "tunnel_oven": "cold warm hot", "waste_heat_forge": "alone heated",
          "millpond_wheel": "filling surging", "treadwheel_crane": "idle lifting", "glasshouse": "bare sprouting grown",
          "deep_shaft": "working flooded", "fractionating_tower": "first second third", "pattern_loom": "first second third"}
NEW = (*STATED, "ore_washer", "rendering_vat", "clockwork_assembler")


def newcomer(one, level):
    """The plain piece of one of the new machines: a low house and on it what tells them apart."""
    name, size, ports = one["id"], metres(one["size_cm"]), one["ports"]
    w, h, d = size
    states = STATED.get(name, "").split()
    low = h * 0.55
    if name == "charcoal_clamp":
        p, sides = Piece(), (12, 10, 8, 6)[level]
        half = min(w, d) / 2 - 0.1
        rings = [ring(0.0, h * k, 0.0, half * r, sides) for k, r in ((0.0, 1.0), (0.35, 0.82), (0.55, 0.5))]
        for a, b in zip(rings, rings[1:]):
            p.solid("leather", a, b, ends=False)
        only(p, states, "banked burning")
        p.solid("straw", rings[-1], ring(0.0, h * 0.7, 0.0, half * 0.15, sides))
        only(p, states, "drawn")
        p.solid("coal", rings[-1], ring(0.0, h * 0.62, 0.0, half * 0.3, sides))
        for port in ports:
            opening(p, port, level)
        return p
    p = workshop((w, low, d), ports, one["kind"], level)
    x, z = w / 2 - 0.5, d / 2 - 0.5
    # Furthest away it is only a house.
    if level == 3:
        return p

    def box(material, a, b, shade=1.0):
        p.box(material, a, b, shade)

    if name == "ore_washer":
        p.part(1, (0.0, h * 0.8, 0.0), (0.0, 0.0, 1.0), 1.0)
        p.rod("oak", (0.0, h * 0.8, -z), (0.0, h * 0.8, z), min(x, h * 0.18), (12, 8, 6, 4)[level])
        p.rod("iron", (0.0, h * 0.8, -z - 0.2), (0.0, h * 0.8, z + 0.2), 0.2, 4)
    elif name == "tunnel_oven":
        arch = [(x * math.cos(math.pi * i / 6), low + x * 0.6 * math.sin(math.pi * i / 6)) for i in range(7)]
        for (a, u), (b, v) in zip(arch, arch[1:]):
            p.face("brick", [(a, u, -z), (b, v, -z), (b, v, z), (a, u, z)][::-1])
        p.face("brick", [(a, u, z) for a, u in arch])
        for names, glow in (("warm", 0.3), ("hot", 0.7)):
            only(p, states, names)
            box("bronze", (-x * glow, low, -z - 0.15), (x * glow, low + x * 0.4 * glow, -z - 0.05))
    elif name == "waste_heat_forge":
        box("brick", (-x, low, -z), (-x + 1.2, h, -z + 1.2))
        for names, material in (("alone", "iron"), ("heated", "bronze")):
            only(p, states, names)
            box(material, (-w / 2, low * 0.7, -0.4), (-x + 0.3, low * 0.7 + 0.8, 0.4))
    elif name == "rendering_vat":
        r, sides = min(x, z) * 0.8, (12, 10, 8, 6)[level]
        p.solid("oak", ring(0.0, low, 0.0, r, sides), ring(0.0, h * 0.8, 0.0, r, sides), ends=False)
        p.face("black_wood", ring(0.0, h * 0.76, 0.0, r * 0.95, sides)[::-1])
        p.part(1, (0.0, h * 0.8, 0.0), (0.0, 1.0, 0.0), 1.0)
        box("dark_oak", (-r, h * 0.78, -0.2), (r, h * 0.84, 0.2))
        box("iron", (-0.12, h * 0.7, -0.12), (0.12, h, 0.12))
    elif name == "millpond_wheel":
        r = min(h * 0.4, z)
        p.part(1, (x, h - r, 0.0), (1.0, 0.0, 0.0), 1.0)
        wheel(p, x, h - r, 0.0, r - 0.3, level)
        p.part()
        box("stone", (-x, low, -z), (0.2, low + 0.5, z))
        box("black_wood", (-x + 0.3, low + 0.5, -z + 0.3), (-0.1, low + 0.6, z - 0.3))
        for names, up in (("filling", 0.6), ("surging", 1.6)):
            only(p, states, names)
            box("oak", (0.2, low + up - 0.5, -0.8), (0.45, low + up + 0.5, 0.8))
    elif name == "treadwheel_crane":
        r = min(h * 0.22, z)
        for names, kind, turns in (("idle", 0, 0.0), ("lifting", 1, 1.0)):
            only(p, states, names, kind, (-x, low + r, 0.0), (1.0, 0.0, 0.0), turns)
            wheel(p, -x, low + r, 0.0, r - 0.3, level)
        p.part()
        box("dark_oak", (0.3, low, -0.25), (0.8, h - 0.4, 0.25))
        box("dark_oak", (0.3, h - 0.4, -0.2), (x, h, 0.2))
        for names, up in (("idle", h - 1.4), ("lifting", low + 0.6)):
            only(p, states, names)
            box("oak", (x - 0.8, up, -0.4), (x, up + 0.8, 0.4))
            box("iron", (x - 0.42, up + 0.8, -0.04), (x - 0.34, h - 0.4, 0.04))
    elif name == "glasshouse":
        ridge = [(-x, low), (0.0, h), (x, low)]
        for at in spread(-z, z, max(2.0, d / 5) if level < 2 else d):
            for (a, u), (b, v) in zip(ridge, ridge[1:]):
                p.solid("oak", *([(a, u + k, at - 0.08), (b, v + k, at - 0.08), (b, v + k, at + 0.08), (a, u + k, at + 0.08)] for k in (-0.16, 0.0)))
        for names, up in (("sprouting", 0.3), ("grown", 1.0)):
            only(p, states, names)
            for side in (-0.5, 0.5):
                box("green_shingle", (side * x - 0.4, low, -z + 0.4), (side * x + 0.4, low + up, z - 0.4))
    elif name == "deep_shaft":
        for a in (-x * 0.6, x * 0.6):
            box("dark_oak", (a - 0.18, low, -0.2), (a + 0.18, h - 0.3, 0.2))
        box("dark_oak", (-x * 0.6 - 0.3, h - 0.5, -0.25), (x * 0.6 + 0.3, h - 0.2, 0.25))
        p.part(1, (0.0, h - 0.6, 0.0), (0.0, 0.0, 1.0), 1.0)
        box("iron", (-0.5, h - 0.7, -0.15), (0.5, h - 0.5, 0.15))
        only(p, states, "working")
        box("oak", (-0.5, low + 0.6, -0.5), (0.5, low + 1.4, 0.5))
        only(p, states, "flooded")
        box("black_wood", (-x * 0.55, low, -z * 0.55), (x * 0.55, low + 0.35, z * 0.55))
    elif name == "fractionating_tower":
        r, sides = min(x, z) * 0.45, (12, 8, 6, 4)[level]
        p.solid("bronze", ring(0.0, low, 0.0, r, sides), ring(0.0, h, 0.0, r * 0.8, sides))
        for i, state in enumerate(states):
            up = low + (h - low) * (0.25 + 0.27 * i)
            box("iron", (r * 0.7, up, -0.15), (r + 0.5, up + 0.3, 0.15))
            only(p, states, state)
            box("white_cloth", (r + 0.5, up - 0.1, -0.3), (r + 0.9, up + 0.5, 0.3))
            p.part()
    elif name == "pattern_loom":
        for a in (-x * 0.7, x * 0.7):
            box("oak", (a - 0.15, low, -0.3), (a + 0.15, h - 0.6, 0.3))
        p.part(1, (0.0, h - 0.6, 0.0), (1.0, 0.0, 0.0), 1.0)
        p.rod("dark_oak", (-x * 0.6, h - 0.6, 0.0), (x * 0.6, h - 0.6, 0.0), 0.5, (8, 6, 6, 4)[level])
        for i, state in enumerate(states):
            only(p, states, state)
            for k in range(i + 1):
                at = -x * 0.5 + k * 0.6
                box("white_cloth", (at, low + 0.1, -z), (at + 0.35, low + 1.3, -z + 0.1))
    elif name == "clockwork_assembler":
        for i, side in enumerate((-1, 1)):
            p.part(2, (side * x * 0.6, h - 0.8, 0.0), (0.0, 0.0, side * 0.6), 2.0, 0.5 * i)
            box("iron", (side * x * 0.6 - 0.15, h - 2.0, -0.15), (side * x * 0.6 + 0.15, h - 0.8, 0.15))
        p.part(1, (0.0, h - 0.9, -z), (0.0, 0.0, 1.0), 1.0)
        for turn in ((0.9, 0.15), (0.15, 0.9)):
            box("bronze", (-turn[0], h - 0.9 - turn[1], -z - 0.1), (turn[0], h - 0.9 + turn[1], -z + 0.1))
    p.part()
    return p


def table(one, level):
    """A Trencher Table: a long board on four legs, with bowls and a jug."""
    w, h, d = metres(one["size_cm"])
    p = Piece()
    x, z, top = w / 2 - 0.1, d / 2 - 0.25, 0.8
    p.box("oak", (-x, top, -z), (x, top + 0.1, z))
    for a in (-x + 0.15, x - 0.15):
        for b in (-z + 0.15, z - 0.15):
            p.box("dark_oak", (a - 0.07, 0.0, b - 0.07), (a + 0.07, top, b + 0.07))
    if level < 3:
        sides = (10, 8, 6, 4)[level]
        for a, b in ((-0.5, -0.2), (0.15, 0.25), (0.6, -0.15)):
            p.solid("pale_oak", ring(a, top + 0.1, b, 0.11, sides), ring(a, top + 0.19, b, 0.17, sides))
        p.solid("bronze", ring(-0.1, top + 0.1, -0.1, 0.12, sides), ring(-0.1, top + 0.45, -0.1, 0.08, sides))
    for port in one["ports"]:
        opening(p, port, level, porch=False)
    return p


def gauge(one):
    """Where a tank shows how full it is: the foot of the glass on its east side, and how high it is."""
    if one["kind"] != "storage" or not any(p["kind"] == "pipe" for p in one["ports"]):
        return None
    w, h, _ = metres(one["size_cm"])
    return (w / 2 - 0.16, 0.8, 0.0), min(h * 0.62 - 1.4, 5.0)


def roof(p, material, x, z, eaves, top, level):
    """Four slopes with a ridge along the longer side."""
    ridge = max(x, z) - min(x, z) * 0.75
    ends = ((0.0, ridge), (ridge, 0.0))[x >= z]
    board = 0.14 if level < 2 else 0.0
    if board:
        p.box("dark_oak", (-x, eaves, -z), (x, eaves + board, z))
    up = eaves + board
    a, b, c, d = (-x, up, -z), (x, up, -z), (x, up, z), (-x, up, z)
    if x >= z:
        west, east = (-ends[0], top, 0.0), (ends[0], top, 0.0)
        faces = [[a, b, east, west], [b, c, east], [c, d, west, east], [d, a, west]]
    else:
        south, north = (0.0, top, -ends[1]), (0.0, top, ends[1])
        faces = [[a, b, south], [b, c, north, south], [c, d, north], [d, a, south, north]]
    for face in faces:
        p.face(material, face)
    p.face("dark_oak", [d, c, b, a])


def opening(p, port, level, porch=True):
    """A doorway with a dark inside where a belt arrives, an iron collar for a shaft or a pipe."""
    x, y, z = metres(port["pos_cm"])
    out_x, out_z = FACING[port["facing"]]

    def box(material, across, up, depth):
        """`across` and `up` from the opening, `depth` inwards from its outer edge."""
        a = [(x - out_x * f + out_z * s, z - out_z * f - out_x * s) for f, s in zip(depth, across)]
        (e0, e1), (n0, n1) = (sorted(v) for v in zip(*a))
        p.box(material, (e0, y + up[0], n0), (e1, y + up[1], n1))
    if port["kind"] != "belt":
        if level < 3:
            radius = 0.28 if port["kind"] == "shaft" else 0.38
            p.rod("iron" if port["kind"] == "shaft" else "bronze", (x, y, z), (x - out_x * 0.6, y, z - out_z * 0.6), radius, 8 if level < 2 else 4)
        return
    if not porch:
        box("black_wood", (-0.55, 0.55), (-0.15, 0.6), (0.11, 0.3))
        if level < 3:
            box("dark_oak", (-0.65, 0.65), (0.6, 0.72), (0.06, 0.3))
        return
    box("black_wood", (-0.62, 0.62), (-0.2, 0.85), (0.2, 0.7))
    if level < 3:
        for side in (-1, 1):
            box("oak", sorted((side * 0.6, side * 0.8)), (-y, 0.85), (0.1, 0.6))
        box("oak", (-0.95, 0.95), (0.85, 1.07), (0.04, 0.66))
        box("oak", (-0.62, 0.62), (-0.42, -0.16), (0.06, 0.6))


def coffer(size, ports, level):
    """A bound box, for what is not higher than a person can reach."""
    p, (w, h, d) = Piece(), size
    x, z = w / 2 - 0.15, d / 2 - 0.15
    p.box("oak", (-x, 0.1, -z), (x, h - 0.15, z))
    if level < 3:
        p.box("dark_oak", (-x - 0.06, h - 0.15, -z - 0.06), (x + 0.06, h, z + 0.06))
        p.box("dark_oak", (-x - 0.06, 0.0, -z - 0.06), (x + 0.06, 0.16, z + 0.06))
        for at in spread(-x + 0.25, x - 0.25, 1.2) if level < 2 else ():
            p.box("iron", (at - 0.05, 0.16, -z - 0.03), (at + 0.05, h - 0.15, z + 0.03))
    for port in ports:
        opening(p, port, level, False)
    return p


def yard(size, ports, level):
    """A fence you can look over, with a gap on the east side and a trough along the side that has no belt."""
    p, (w, _, d) = Piece(), size
    x, z = w / 2 - 0.15, d / 2 - 0.15
    gap = (z * 0.3, z * 0.3 + 1.4)
    runs = [(0, side * z, -x, x) for side in (-1, 1)] + [(1, -x, -z, z), (1, x, -z, gap[0]), (1, x, gap[1], z)]
    for way, at, start, end in runs:
        def box(material, a, b, low, high, thick, shade=1.0):
            ends = [(a, at - thick), (b, at + thick)] if way == 0 else [(at - thick, a), (at + thick, b)]
            (e0, n0), (e1, n1) = ends
            p.box(material, (e0, low, n0), (e1, high, n1), shade)
        for up in (0.85, 0.45)[:1 if level == 3 else 2]:
            box("pale_oak", start, end, up, up + 0.14, 0.04)
        for i, along in enumerate(spread(start, end, 2.0 if level < 2 else 99.0) if level < 3 else ()):
            along = max(start + 0.08, min(end - 0.08, along))
            box("oak", along - 0.08, along + 0.08, 0.0, 1.15, 0.08, shade_of(i))
    north = -1 if any(q["kind"] == "belt" and q["facing"] == "north" for q in ports) else 1
    if level < 3:
        a, b = sorted((north * (z - 0.2), north * (z - 0.7)))
        p.box("dark_oak", (-x * 0.4, 0.15, a), (x * 0.4, 0.55, b))
    for port in ports:
        if port["kind"] != "belt":
            opening(p, port, level)
            continue
        # A low chute where the belt comes through the fence.
        east, up, n = metres(port["pos_cm"])
        out_e, out_n = FACING[port["facing"]]
        a, b = (east - abs(out_n) * 0.55, n - abs(out_e) * 0.55), (east - out_e * 0.6, n - out_n * 0.6)
        c = (east + abs(out_n) * 0.55, n + abs(out_e) * 0.55)
        es, ns = sorted((a[0], b[0], c[0])), sorted((a[1], b[1], c[1]))
        p.box("black_wood", (es[0], up - 0.2, ns[0]), (es[-1], up + 0.15, ns[-1]))
    return p


def leaf(p, low, high, level):
    """What shuts a door: hinged on its west side it opens to the north, and a wide one is a grate that is wound up.
    See OPEN and RAISE in bake.py."""
    (a, up, south), (b, top, north) = low, high
    if b - a < 1.5:
        p.part(10, (a, 0.0, 0.0), (0.0, -math.pi / 2, 0.0))
        for i, (c, d) in enumerate(zip(places := spread(a, b, 0.24), places[1:])):
            p.box("pale_oak", (c + 0.004, up + 0.02, south), (d - 0.004, top - 0.02, north), shade_of(i))
        for at in (0.4, top - 0.5) if level < 3 else ():
            p.box("iron", (a + 0.02, at, south - 0.02), (b - 0.1, at + 0.1, north + 0.02))
    else:
        # It vanishes in the wall above, but for its spikes.
        p.part(11, (a, 0.0, 0.0), (0.0, (top - up) * 0.88, 0.0))
        for c in spread(a, b, 0.3 if level < 2 else 0.7)[1:-1]:
            p.box("iron", (c - 0.04, up + 0.02, south + 0.01), (c + 0.04, top, north - 0.01))
        for at in (0.4, 1.0, 1.6, 2.2, 2.8) if level < 2 else (0.4, 1.6, 2.8):
            p.box("iron", (a + 0.02, at, south), (b - 0.02, at + 0.07, north))
    p.part()


def structure(one, level):
    """Exactly what stops a body: its boxes, or the whole of it."""
    p, (w, h, d) = Piece(), metres(one["size_cm"])
    if one["kind"] == "alarm" and h > 4.0:
        return tower((w, h, d), (), None, level)
    if one["kind"] == "alarm":
        for side in (-1, 1):
            a, b = sorted((side * w / 2, side * (w / 2 - 0.1)))
            p.box("oak", (a, 0.0, -0.05), (b, h, 0.05))
        p.box("iron", (-w / 2 + 0.1, h * 0.6, -0.01), (w / 2 - 0.1, h * 0.6 + 0.02, 0.01))
        return p
    stony = one["id"].startswith(("stone", "brick", "bound", "bastion", "gravel"))
    body, frame = ("brick" if one["id"].startswith("brick") else "stone", "stone") if stony else ("oak", "dark_oak")
    boxes = [(metres(b["from"]), metres(b["to"])) for b in one.get("boxes_cm", ())]
    if boxes:
        if level == 3 and len(boxes) > 8:  # far away two steps are one, as high as the lower of them
            boxes = [(tuple(map(min, a[0], b[0])), (max(a[1][0], b[1][0]), min(a[1][1], b[1][1]), max(a[1][2], b[1][2])))
                     for a, b in zip(boxes[::2], boxes[1::2] + boxes[-1:])]
        for i, (low, high) in enumerate(boxes):
            p.box(body, low, high, shade_of(i))
        if one.get("leaf_cm"):
            leaf(p, *(metres(one["leaf_cm"][k]) for k in ("from", "to")), level)
    elif level > 1 or stony or one["kind"] not in ("floor", "wall"):
        p.box(body, (-w / 2, 0.0, -d / 2), (w / 2, h, d / 2))
    elif one["kind"] == "floor":
        places = spread(-w / 2, w / 2, 0.29)
        for i, (a, b) in enumerate(zip(places, places[1:])):
            p.box(body, (a + 0.004, 0.0, -d / 2), (b - 0.004, h, d / 2), shade_of(i))
    else:
        places = spread(-w / 2, w / 2, 0.29)
        for i, (a, b) in enumerate(zip(places, places[1:])):
            p.box(body, (a + 0.004, 0.0, -d / 2 + 0.05), (b - 0.004, h, d / 2 - 0.05), shade_of(i))
        for up in (0.15, h / 2 - 0.1, h - 0.35):
            p.box(frame, (-w / 2, up, -d / 2), (w / 2, up + 0.2, d / 2))
    return p


def line(kind, level):
    """One metre of it, along north from 0 to 1."""
    p = Piece()
    if kind == "lift":
        # A metre of its tower, lying on its back. Chains run up and down in it.
        for x in (-0.85, 0.85):
            for y in (-0.85, 0.85):
                p.box("oak", (x - 0.08, y - 0.08, 0.0), (x + 0.08, y + 0.08, 1.0))
            if level < 3:
                p.box("dark_oak", (x - 0.05, -0.85, 0.46), (x + 0.05, 0.85, 0.56))
        for x in (-0.47, 0.47) if level < 2 else ():
            for y in (-0.51, 0.51):
                p.box("iron", (x - 0.015, y - 0.015, 0.0), (x + 0.015, y + 0.015, 1.0))
    elif kind == "belt":
        p.box("leather", (-0.36, -0.06, 0.0), (0.36, 0.0, 1.0))
        for side in (-1, 1):
            a, b = sorted((side * 0.36, side * 0.48))
            p.box("oak", (a, -0.22, 0.0), (b, 0.09, 1.0))
    elif kind == "track":
        # Two iron rails on oak sleepers, low enough that everything drives over them.
        for side in (-1, 1):
            a, b = sorted((side * 0.42, side * 0.52))
            p.box("iron", (a, 0.06, 0.0), (b, 0.14, 1.0))
        for north in (0.1, 0.6) if level < 3 else (0.35,):
            p.box("dark_oak", (-0.75, 0.0, north), (0.75, 0.06, north + 0.22))
    elif kind in ("rope", "rope_on"):
        # A signal rope. While it says "on" it is bright and has knots, so that nobody depends on colour.
        on = kind == "rope_on"
        p.rod("bronze" if on else "leather", (0.0, 0.0, 0.0), (0.0, 0.0, 1.0), 0.025, (6, 6, 4, 4)[level])
        if on and level < 2:
            p.box("bronze", (-0.05, -0.05, 0.45), (0.05, 0.05, 0.55))
    elif kind == "shaft":
        p.rod("iron", (0.0, 0.0, 0.0), (0.0, 0.0, 1.0), 0.09, (12, 8, 6, 4)[level])
    else:
        p.rod("bronze", (0.0, 0.0, 0.0), (0.0, 0.0, 1.0), 0.2, (12, 8, 6, 4)[level])
        if level < 2:
            p.rod("bronze", (0.0, 0.0, 0.0), (0.0, 0.0, 0.07), 0.25, (12, 8)[level])
        # A slit on each side, in which the liquid is seen running.
        for side in (-1, 1) if level < 3 else ():
            a, b = sorted((side * 0.16, side * 0.215))
            p.box("liquid", (a, -0.045, 0.2), (b, 0.045, 0.87))
            a, b = sorted((side * 0.16, side * 0.225))
            for low, high in ((-0.075, -0.045), (0.045, 0.075)) if level < 2 else ():
                p.box("dark_oak", (a, low, 0.17), (b, high, 0.9))
    return p


# The way of goods in a lift: onto a tray, up and over the wheel. The finished models have the same.
FOOT_WAY = ((1.0, -0.9), (1.0, -0.5093), (2.0, -0.5093))
HEAD_WAY = ((0.0, -0.5093), *((0.99 + 0.5093 * math.sin(math.pi * i / 12), -0.5093 * math.cos(math.pi * i / 12)) for i in range(13)),
            (1.0, 0.5093), (1.0, 0.9))


def lift_end(end, level):
    """The foot of a lift, 2 m high, or its head, both with an opening at 1 m."""
    p, high = Piece(), 2.0 if end == "foot" else 2.4
    for x in (-0.85, 0.85):
        for z in (-0.85, 0.85):
            p.box("oak", (x - 0.08, 0.0, z - 0.08), (x + 0.08, high, z + 0.08))
        p.rod("iron", (x - 0.06, 1.0, 0.0), (x + 0.06, 1.0, 0.0), 0.5, (16, 10, 6, 4)[level])
    side = -1 if end == "foot" else 1
    # The comb from which a tray takes goods, or on which it lays them.
    for x in (-0.3, 0.0, 0.3) if level < 3 else ():
        a, b = sorted((side * 0.35, side * 0.95))
        p.box("oak", (x - 0.04, 0.9, a), (x + 0.04, 0.99, b))
    if end == "foot":
        p.box("stone", (-0.95, 0.0, -0.95), (0.95, 0.12, 0.95))
    else:
        p.box("dark_oak", (-0.95, high, -0.95), (0.95, high + 0.12, 0.95))
    return p


def marks_of_lift(end):
    way, flow, z = (FOOT_WAY, "in", -1.0) if end == "foot" else (HEAD_WAY, "out", 1.0)
    return [f"port_belt_{flow}_1 0 1 {z}", *(f"way_{flow}_1_{n} 0 {up:.4f} {north:.4f}" for n, (up, north) in enumerate(way, 1))]


def joint(level, high=0.0, wide=0.29):
    """A ball that covers the bend of a pipe."""
    p, sides = Piece(), (12, 8, 6, 4)[level]
    tall = (6, 4, 2, 2)[level]
    rings = []
    for k in range(tall + 1):
        turn = math.pi * (k / tall - 0.5) * 0.92
        r, up = wide * math.cos(turn), high + wide * math.sin(turn)
        rings.append([(r * math.cos(math.tau * i / sides), up, r * math.sin(math.tau * i / sides)) for i in range(sides)])
    for low, high in zip(rings, rings[1:]):
        p.solid("bronze", low, high, ends=False)
    p.face("bronze", rings[-1])
    p.face("bronze", rings[0][::-1])
    return p


def pipe_cross(level):
    """Two pipes through each other a metre above the ground, on a stone foot; its openings are 2 m apart."""
    p, sides = joint(level, 1.0, 0.42), (12, 8, 6, 4)[level]
    p.box("stone", (-0.45, 0.0, -0.45), (0.45, 0.25, 0.45))
    p.box("dark_oak", (-0.2, 0.25, -0.2), (0.2, 0.7, 0.2))
    p.rod("bronze", (-1.0, 1.0, 0.0), (1.0, 1.0, 0.0), 0.2, sides)
    p.rod("bronze", (0.0, 1.0, -1.0), (0.0, 1.0, 1.0), 0.2, sides)
    for side in (-1, 1) if level < 2 else ():
        a, b = sorted((side * 0.9, side * 1.0))
        p.rod("bronze", (a, 1.0, 0.0), (b, 1.0, 0.0), 0.27, sides)
        p.rod("bronze", (0.0, 1.0, a), (0.0, 1.0, b), 0.27, sides)
    return p


def pipe_leg(level):
    """Holds a pipe 2.5 m above the ground."""
    p = Piece()
    p.box("dark_oak", (-0.09, 0.0, -0.09), (0.09, 2.3, 0.09))
    if level < 3:
        p.box("oak", (-0.32, 2.16, -0.11), (0.32, 2.3, 0.11))
        p.box("stone", (-0.17, 0.0, -0.17), (0.17, 0.14, 0.17))
    for side in (-0.27, 0.27) if level < 2 else ():
        p.box("iron", (side - 0.03, 2.3, -0.05), (side + 0.03, 2.55, 0.05))
    return p


def glass(level):
    """A metre of the liquid in a tank's gauge; the game makes it as high as the tank is full."""
    p = Piece()
    p.rod("liquid", (0.0, 0.0, 0.0), (0.0, 1.0, 0.0), 0.075, (12, 8, 6, 4)[level])
    return p


def good(shape, level):
    p, sides = Piece(), (16, 10, 6, 4)[level]

    def round_(*rings, x=0.0, z=0.0, dents=0.0, flat=1.0):
        """Rings around an upright line: how high, how wide. `dents`: how uneven."""
        return [[(x + w * r * math.cos(a), up, z + flat * w * r * math.sin(a))
                 for k in range(sides) for a in (math.tau * k / sides,) for w in (1 + dents * math.sin(2 * a + 7 * up + 20 * x) + dents * math.sin(3 * a + 31 * z),)]
                for up, r in rings]

    if shape == "lump":
        for i, (x, z, r) in enumerate(((-0.1, -0.08, 0.15), (0.12, -0.04, 0.13), (0.0, 0.12, 0.14), (0.02, 0.0, 0.17))[:4 if level < 2 else 1]):
            high = r * (1.3 + 0.2 * (i % 3))
            rings = ((0.0, 0.8 * r), (0.35 * high, r), (0.75 * high, 0.8 * r), (high, 0.3 * r)) if level < 2 else ((0.0, r), (high, 0.55 * r))
            p.turned("stone", round_(*rings, x=x, z=z, dents=0.06), shade_of(i))
    elif shape == "bar":
        for x in (-0.14, 0.02) if level < 2 else (-0.14,):
            low = [(x, 0.0, -0.24), (x + 0.14, 0.0, -0.24), (x + 0.14, 0.0, 0.24), (x, 0.0, 0.24)]
            high = [(x + 0.03, 0.09, -0.21), (x + 0.11, 0.09, -0.21), (x + 0.11, 0.09, 0.21), (x + 0.03, 0.09, 0.21)]
            p.solid("iron", low, high)
    elif shape == "gear":
        if level > 1:
            p.rod("iron", (0.0, 0.0, 0.0), (0.0, 0.1, 0.0), 0.24, sides)
            return p
        p.rod("iron", (0.0, 0.0, 0.0), (0.0, 0.09, 0.0), 0.2, sides)
        p.rod("bronze", (0.0, 0.09, 0.0), (0.0, 0.14, 0.0), 0.07, sides)
        for k in range(10):
            a = math.tau * k / 10
            ring = [(r * math.cos(a) - w * math.sin(a), r * math.sin(a) + w * math.cos(a)) for r, w in ((0.17, -0.04), (0.26, -0.022), (0.26, 0.022), (0.17, 0.04))]
            p.solid("iron", *([(x, up, z) for x, z in ring] for up in (0.01, 0.08)))
    elif shape == "log":
        p.rod("oak", (0.0, 0.16, -0.27), (0.0, 0.16, 0.27), 0.16, sides)
    elif shape == "roll":
        p.rod("white_cloth", (-0.26, 0.15, 0.0), (0.26, 0.15, 0.0), 0.15, sides)
    elif shape == "barrel":
        p.turned("oak", round_(*((0.0, 0.165), (0.13, 0.2), (0.25, 0.212), (0.37, 0.2), (0.5, 0.165)) if level < 2 else ((0.0, 0.19), (0.5, 0.19))))
        for low, wide in ((0.07, 0.193), (0.38, 0.206)) if level < 2 else ():
            other = 0.206 if low < 0.2 else 0.193
            p.turned("iron", round_((low, wide), (low + 0.05, other)))
    elif shape == "sack":
        rings = ((0.0, 0.18), (0.05, 0.235), (0.16, 0.25), (0.28, 0.19), (0.34, 0.07), (0.40, 0.11)) if level < 2 else ((0.0, 0.2), (0.16, 0.25), (0.36, 0.1))
        p.turned("white_cloth", round_(*rings, dents=0.03 if level < 2 else 0.0, flat=0.8))
    elif level < 2:
        p.box("pale_oak", (-0.2, 0.01, -0.2), (0.2, 0.31, 0.2))
        for up in (0.0, 0.26):
            p.worn("oak", (-0.215, up, -0.215), (0.215, up + 0.06, 0.215), 0.01)
        for x, z in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            a, b, c, d = *sorted((x * 0.212, x * 0.165)), *sorted((z * 0.212, z * 0.165))
            p.box("oak", (a, 0.055, c), (b, 0.265, d))
    else:
        p.box("pale_oak", (-0.2, 0.0, -0.2), (0.2, 0.32, 0.2))
    return p


def cart(level, pushed):
    """Two wheels and a bed. The one that is pushed has its wheels a metre ahead of the player's feet."""
    p, north = Piece(), 1.0 if pushed else 0.0
    wide, half, floor = (0.42, 0.75, 0.68) if pushed else (0.5, 1.3, 0.8)
    p.box("oak", (-wide, floor, north - half), (wide, floor + 0.1, north + half))
    if level < 3:
        for side in (-1, 1):
            a, b = sorted((side * wide, side * (wide - 0.05)))
            p.box("dark_oak", (a, floor + 0.1, north - half), (b, floor + 0.4, north + half))
            a, b = sorted((side * (wide - 0.12), side * (wide - 0.2)))
            far = (0.15, north) if pushed else (north, 2.4)
            p.box("dark_oak", (a, floor - 0.1, far[0]), (b, floor, far[1]))
        for end in (-1, 1):
            a, b = sorted((north + end * half, north + end * (half - 0.05)))
            p.box("dark_oak", (-wide + 0.05, floor + 0.1, a), (wide - 0.05, floor + 0.3, b))
        p.rod("iron", (-0.62, WHEEL, north), (0.62, WHEEL, north), 0.04, 6)
    for side in (-1, 1):
        middle = (side * 0.6, WHEEL, north)
        p.part(7, middle, (1.0, 0.0, 0.0), 1.0)
        thin = 0.04
        p.rod("dark_oak", (middle[0] - thin, WHEEL, north), (middle[0] + thin, WHEEL, north), WHEEL, (18, 12, 8, 6)[level])
        # Boards across it, so that one sees it turn.
        for across in ((0.5, 0.05), (0.05, 0.5)) if level < 2 else ():
            p.box("pale_oak", (middle[0] - thin - 0.015, WHEEL - across[0], north - across[1]),
                  (middle[0] + thin + 0.015, WHEEL + across[0], north + across[1]))
    p.part(9, (0.0, floor + 0.1, north))
    low = [(e, floor + 0.35, north + n) for e, n in ((-wide, -half), (wide, -half), (wide, half), (-wide, half))]
    high = [(e * 0.6, floor + 0.85, north + (n - north) * 0.85) for e, _, n in low]
    p.solid("white_cloth", low, high)
    return p


def wagon(level):
    """A rail cart: an iron bound box on four wheels."""
    p = Piece()
    p.box("dark_oak", (-0.62, 0.8, -1.55), (0.62, 0.95, 1.55))
    for side in (-1, 1) if level < 3 else ():
        a, b = sorted((side * 0.72, side * 0.66))
        p.box("oak", (a, 0.95, -1.55), (b, 1.55, 1.55))
    for end in (-0.95, 0.95):
        for side in (-1, 1):
            middle = (side * 0.6, WHEEL, end)
            p.part(7, middle, (1.0, 0.0, 0.0), 1.0)
            p.rod("iron", (middle[0] - 0.05, WHEEL, end), (middle[0] + 0.05, WHEEL, end), WHEEL, (16, 12, 8, 4)[level])
            for across in ((0.45, 0.05), (0.05, 0.45)) if level < 2 else ():
                p.box("pale_oak", (middle[0] - 0.065, WHEEL - across[0], end - across[1]),
                      (middle[0] + 0.065, WHEEL + across[0], end + across[1]))
    p.part(9, (0.0, 0.95, 0.0))
    low = [(e, 1.5, n) for e, n in ((-0.66, -1.5), (0.66, -1.5), (0.66, 1.5), (-0.66, 1.5))]
    p.solid("white_cloth", low, [(e * 0.6, 2.0, n * 0.85) for e, _, n in low])
    return p


def barge(level):
    """A flat hull with a pointed bow; its bottom lies a little under the water."""
    p = Piece()

    def outline(wide, up, long):
        return [(-wide, up, -long), (wide, up, -long), (wide, up, long), (-wide, up, long)]
    p.solid("dark_oak", outline(1.1, -0.2, 3.6), outline(1.5, 0.45, 4.0))
    p.solid("oak", [(-1.5, 0.1, 4.0), (1.5, 0.1, 4.0), (0.15, 0.1, 5.0), (-0.15, 0.1, 5.0)],
            [(-1.5, 0.6, 4.0), (1.5, 0.6, 4.0), (0.15, 0.75, 5.2), (-0.15, 0.75, 5.2)])
    for side in (-1, 1) if level < 3 else ():
        a, b = sorted((side * 1.5, side * 1.4))
        p.box("oak", (a, 0.45, -4.0), (b, 0.75, 4.0))
    if level < 2:
        p.box("oak", (-1.5, 0.45, -4.0), (1.5, 0.75, -3.9))
        p.rod("dark_oak", (0.0, 0.45, -3.6), (0.0, 1.6, -3.6), 0.08, 6)
    p.part(9, (0.0, 0.55, 0.0))
    p.solid("white_cloth", outline(1.35, 0.6, 3.2), outline(0.8, 1.5, 2.8))
    return p


def skiff(level):
    """A rowing boat of overlapping boards, with two benches and its oars out. Its keel is where the
    rower stands, a quarter of a metre under the water."""
    p = Piece()
    # From stern to bow: half the width at the keel and at the rail, how high both are, how far north.
    ribs = ((0.3, 0.55, 0.1, 0.92, -1.9), (0.4, 0.74, 0.0, 0.79, -0.9), (0.4, 0.78, 0.0, 0.77, 0.3),
            (0.24, 0.56, 0.03, 0.85, 1.4), (0.03, 0.06, 0.25, 1.12, 2.2))
    ribs = ribs if level < 3 else (ribs[0], ribs[2], ribs[4])
    boards = (3, 2, 1, 1)[level]

    def at(rib, up):
        low, wide, keel, rail, north = rib
        return low + (wide - low) * up ** 0.6, keel + (rail - keel) * up, north
    for a, b in zip(ribs, ribs[1:]):
        p.solid("dark_oak", [(-a[0], a[2] - 0.05, a[4]), (a[0], a[2] - 0.05, a[4]), (b[0], b[2] - 0.05, b[4]), (-b[0], b[2] - 0.05, b[4])],
                [(-a[0], a[2] + 0.02, a[4]), (a[0], a[2] + 0.02, a[4]), (b[0], b[2] + 0.02, b[4]), (-b[0], b[2] + 0.02, b[4])])
        for side in (-1, 1):
            for n in range(boards):
                low, high = ([at(r, k / boards) for r in (a, b)] for k in (n, n + 1))
                # Each board stands out a little over the one below it.
                out = 0.03 * (1.0 if boards > 1 else 0.0)

                def ring(ends, more, thick=0.05):
                    (x, y, z), (x2, y2, z2) = ends
                    inner = [(side * max(x + more - thick, 0.0), y, z), (side * max(x2 + more - thick, 0.0), y2, z2)]
                    outer = [(side * (x2 + more), y2, z2), (side * (x + more), y, z)]
                    corners = inner + outer
                    return corners if side < 0 else corners[::-1]
                p.solid("oak", ring(low, out), ring(high, 0.0), shade_of(n))
            if level < 2:
                (x, y, z), (x2, y2, z2) = at(a, 1.0), at(b, 1.0)
                p.rod("dark_oak", (side * x, y, z), (side * x2, y2, z2), 0.035, 6)
    stern = ribs[0]
    p.solid("dark_oak", [(-stern[0], stern[2], -1.93), (stern[0], stern[2], -1.93), (stern[0], stern[2], -1.87), (-stern[0], stern[2], -1.87)],
            [(-stern[1], stern[3], -1.93), (stern[1], stern[3], -1.93), (stern[1], stern[3], -1.87), (-stern[1], stern[3], -1.87)])
    if level < 3:
        # Boards to stand on, over the water outside.
        for a, b in zip(ribs, ribs[1:]):
            (x, _, z), (x2, _, z2) = (at(r, max(0.0, 0.29 - r[2]) / (r[3] - r[2])) for r in (a, b))
            p.solid("oak", [(-x, 0.26, z), (x, 0.26, z), (x2, 0.26, z2), (-x2, 0.26, z2)], [(-x, 0.29, z), (x, 0.29, z), (x2, 0.29, z2), (-x2, 0.29, z2)], 0.85)
        bow = ribs[-1]
        p.solid("dark_oak", [(-0.05, bow[2] - 0.08, bow[4] - 0.06), (0.05, bow[2] - 0.08, bow[4] - 0.06), (0.03, bow[2] - 0.08, bow[4] + 0.03), (-0.03, bow[2] - 0.08, bow[4] + 0.03)],
                [(-0.09, bow[3] + 0.05, bow[4] - 0.06), (0.09, bow[3] + 0.05, bow[4] - 0.06), (0.05, bow[3] + 0.05, bow[4] + 0.05), (-0.05, bow[3] + 0.05, bow[4] + 0.05)])
        for north, half in ((-0.15, 0.66), (1.05, 0.54)):
            p.box("pale_oak", (-half, 0.57, north - 0.13), (half, 0.62, north + 0.13))
        for side in (-1, 1):
            if level < 2:
                p.rod("iron", (side * 0.76, 0.73, 0.45), (side * 0.76, 0.97, 0.45), 0.022, 6)
        # Each oar goes round a slanted axis like a wheel, so its blade goes back through the water and forward
        # over it. `OarAt` in FFPersonPose.cpp puts the hands there.
        slant, opens = 0.40, 0.21
        for side in (-1, 1):
            pin = (side * 0.76, 0.97, 0.45)
            p.part(7, pin, (math.cos(slant), -side * math.sin(slant), 0.0), 1.0)
            way = (side * math.cos(slant + opens), -math.sin(slant + opens))

            def on(far, up=0.0):
                return pin[0] + way[0] * far - side * way[1] * up, pin[1] + way[1] * far + abs(way[0]) * up, pin[2]
            sides = (10, 6, 4)[level]
            p.rod("pale_oak", on(-0.62), on(1.3), 0.024, sides)
            if level < 2:
                p.rod("dark_oak", on(-0.07), on(0.07), 0.03, sides)
            # The blade: narrow where it leaves the shaft, wide and thin at its end.
            parts = ((1.25, 0.03, 0.022), (1.45, 0.075, 0.012), (1.68, 0.085, 0.009))
            for (far, wide, thick), (far2, wide2, thick2) in zip(parts, parts[1:]):
                def ring(f, w, t):
                    corners = [(*on(f, up)[:2], pin[2] + n) for up, n in ((-w, 0.0), (0.0, -t), (w, 0.0), (0.0, t))]
                    return corners[::-1] if side > 0 else corners
                p.solid("pale_oak", ring(far, wide, thick), ring(far2, wide2, thick2))
        p.part()
    p.part(9, (0.0, 0.29, -1.1))
    low = [(e, 0.29, n) for e, n in ((-0.32, -1.7), (0.32, -1.7), (0.42, -0.55), (-0.42, -0.55))]
    p.solid("white_cloth", low, [(e * 0.7, 0.87, -1.12 + (n + 1.12) * 0.75) for e, _, n in low])
    return p


def steam_wagon(level):
    """An upright boiler on iron wheels: the chimney in front, the deck where the driver stands with a
    tiller, and a bed behind with low sides. The driver's feet are 0.9 m up, at the origin."""
    p = Piece()
    deck = 0.9
    p.box("dark_oak", (-0.7, 0.72, -1.75), (0.7, deck, 1.0))
    if level < 3:
        p.box("iron", (-0.55, 0.62, -1.6), (0.55, 0.72, 1.6))
    for side in (-1, 1):
        for north, radius in ((-1.1, WHEEL), (1.25, 0.42)):
            middle = (side * 0.82, radius, north)
            p.part(7, middle, (1.0, 0.0, 0.0), 1.0 if radius == WHEEL else WHEEL / radius)
            if level < 3:
                p.rod("iron", (middle[0] - 0.09, radius, north), (middle[0] + 0.09, radius, north), radius, (20, 14, 8)[level])
            else:
                p.box("iron", (middle[0] - 0.09, 0.0, north - radius), (middle[0] + 0.09, 2 * radius, north + radius))
            for across in ((radius - 0.08, 0.05), (0.05, radius - 0.08)) if level < 2 else ():
                p.box("bronze", (middle[0] - 0.11, radius - across[0], north - across[1]),
                      (middle[0] + 0.11, radius + across[0], north + across[1]))
    p.part(0)
    # The boiler: a drum with bronze bands, its firebox door to the driver, the chimney over the front.
    p.rod("iron", (0.0, 1.22, 0.45), (0.0, 1.22, 1.65), 0.46, (20, 14, 8, 6)[level])
    for north in (0.55, 1.05, 1.55) if level < 3 else ():
        p.rod("bronze", (0.0, 1.22, north - 0.03), (0.0, 1.22, north + 0.03), 0.485, (20, 14, 8, 6)[level])
    p.rod("iron", (0.0, 1.6, 1.35), (0.0, 2.75, 1.35), 0.13, (14, 10, 8, 4)[level])
    if level < 3:
        p.box("brick", (-0.3, deck, 0.38), (0.3, 1.45, 0.5))
        p.box("iron", (-0.17, 1.0, 0.34), (0.17, 1.28, 0.38))
        p.rod("bronze", (0.0, 2.68, 1.35), (0.0, 2.82, 1.35), 0.18, (14, 10, 8, 4)[level])
    if level < 2:
        p.rod("bronze", (0.0, 1.62, 0.8), (0.0, 1.88, 0.8), 0.14, 10)
        # The tiller, from the front axle up into the driver's hands.
        p.rod("iron", (0.28, deck, 0.3), (0.2, 1.85, 0.1), 0.025, 6)
        p.rod("pale_oak", (0.02, 1.86, 0.1), (0.38, 1.86, 0.1), 0.035, 6)
    if level < 3:
        for side in (-1, 1):
            a, b = sorted((side * 0.7, side * 0.63))
            p.box("oak", (a, deck, -1.75), (b, 1.35, -0.4))
        p.box("oak", (-0.63, deck, -1.75), (0.63, 1.35, -1.68))
    p.part(9, (0.0, deck, -1.0))
    low = [(e, 1.3, -1.0 + n) for e, n in ((-0.6, -0.65), (0.6, -0.65), (0.6, 0.55), (-0.6, 0.55))]
    if level < 3:
        p.solid("white_cloth", low, [(e * 0.6, 1.75, -1.0 + (n + 1.0) * 0.8) for e, _, n in low])
    return p


def airship(level):
    """A boat-shaped gondola under a long silk envelope, roped to it, with a fin and a screw at the stern.
    The one who flies it stands on the deck, 0.9 m up at the origin, like the wagon's driver."""
    p = Piece()
    deck, sides = 0.9, (12, 10, 8, 6)[level]
    # The hull: a flat keel, a deck, rails along both sides.
    p.box("dark_oak", (-0.75, 0.3, -1.5), (0.75, 0.62, 1.4))
    p.box("oak", (-0.9, 0.62, -1.7), (0.9, deck, 1.6))
    if level < 3:
        for side in (-1, 1):
            a, b = sorted((side * 0.9, side * 0.83))
            p.box("oak", (a, deck, -1.7), (b, 1.3, -0.35))
            p.box("oak", (a, deck, 0.6), (b, 1.3, 1.6))
        p.box("oak", (-0.83, deck, -1.7), (0.83, 1.3, -1.63))
        # The firebox behind the helm, its pipe leading the hot air up into the silk.
        p.box("iron", (-0.28, deck, -0.95), (0.28, 1.45, -0.45))
        p.rod("bronze", (0.0, 1.45, -0.7), (0.0, 3.0, -0.7), 0.09, sides)
    if level < 2:
        p.rod("iron", (0.0, deck, 0.45), (0.0, 1.8, 0.3), 0.03, 6)
        p.rod("pale_oak", (-0.2, 1.82, 0.3), (0.2, 1.82, 0.3), 0.035, 6)
    # The envelope, in rings from nose to tail, with bronze hoops between.
    rings = ((-3.1, 0.25), (-2.2, 1.05), (-0.8, 1.55), (0.8, 1.55), (2.2, 1.1), (3.2, 0.2))
    if level == 3:
        rings = (rings[0], rings[2], rings[3], rings[5])
    for (a, wide_a), (b, wide_b) in zip(rings, rings[1:]):
        steps = 1
        for k in range(steps):
            north = a + (b - a) * (k + 0.5) / steps
            radius = wide_a + (wide_b - wide_a) * (k + 0.5) / steps
            p.rod("white_cloth", (0.0, 4.2, a + (b - a) * k / steps), (0.0, 4.2, a + (b - a) * (k + 1) / steps),
                  radius, sides)
        if level < 2 and wide_a > 0.5:
            p.rod("bronze", (0.0, 4.2, a - 0.04), (0.0, 4.2, a + 0.04), wide_a + 0.03, sides)
    if level < 3:
        for side in (-1, 1):
            for north in (-1.5, 1.4):
                p.rod("dark_oak", (side * 0.86, 1.3 if north < 0 else deck, north), (side * 1.0, 3.2, north * 0.9), 0.025, 5)
        p.box("dark_oak", (-0.04, 4.3, -3.4), (0.04, 5.6, -2.4))
        p.box("dark_oak", (-1.4, 4.16, -3.3), (1.4, 4.24, -2.6))
        p.rod("iron", (0.0, 0.75, -1.7), (0.0, 0.75, -2.05), 0.05, 6)
        p.box("pale_oak", (-0.65, 0.68, -2.1), (0.65, 0.82, -2.05))
        p.box("pale_oak", (-0.07, 0.1, -2.1), (0.07, 1.4, -2.05))
    return p


def horse(level):
    """Only its size and its steps; a real one takes its place."""
    p = Piece()

    def bent(material, low, high):
        """Between two level or upright rings given as (east half, up, north from, north to)."""
        rings = [[(-w, u, a), (w, u, a), (w, u, b), (-w, u, b)] for w, u, a, b in (low, high)]
        p.solid(material, *rings)
    bent("leather", (0.2, 0.85, -0.78, 0.72), (0.27, 1.15, -0.88, 0.82))
    bent("leather", (0.27, 1.15, -0.88, 0.82), (0.17, 1.52, -0.8, 0.72))
    bent("leather", (0.15, 1.2, 0.5, 0.86), (0.08, 2.02, 0.92, 1.2))
    bent("leather", (0.06, 1.72, 1.3, 1.5), (0.1, 2.1, 0.95, 1.22))
    if level < 3:
        p.box("dark_oak", (-0.02, 1.5, 0.35), (0.02, 1.58, 0.75))
        bent("dark_oak", (0.03, 0.75, -1.06, -0.98), (0.05, 1.4, -0.9, -0.82))
        p.box("oak", (-0.24, 1.5, -0.3), (0.24, 1.58, 0.25))
    # A walk sets down one hoof after the other, on the same side first.
    for east, north, phase in ((-0.16, -0.62, 0.0), (-0.16, 0.56, 0.25), (0.16, -0.62, 0.5), (0.16, 0.56, 0.75)):
        p.part(8, (east, 1.0, north), (0.62, 0.0, 0.0), 0.0, phase)
        ring = [[(east + i * r, u, north + k * r) for i, k in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
                for u, r in ((0.0, 0.055), (0.45, 0.05), (1.05, 0.1))]
        if level < 3:
            p.solid("leather", ring[0], ring[1])
            p.solid("leather", ring[1], ring[2])
        else:
            p.solid("leather", ring[0], ring[2], ends=False)
    return p


def movers(data):
    return [one["id"] for one in read(data, "transports") if one["kind"] in MOVERS]


def crossing(kind, level):
    """A two metre cube that shares goods out or brings them together. Ports as in crates/content/src/load.rs."""
    def port(facing, what="belt"):
        x, z = FACING[facing]
        return {"kind": what, "pos_cm": [x * 100, 100, z * 100], "facing": facing}
    if kind in ("gearbox", "pump"):
        ports = [port(f, "shaft" if kind == "gearbox" else "pipe") for f in FACING]
    else:
        ports = [port(f) for f in FACING]
    return coffer((2.0, 2.0, 2.0), ports, level)


def signaller(kind, level):
    """A lever, a watcher or a signal gate: a post that shows from afar which of them it is."""
    p = Piece()
    p.box("dark_oak", (-0.3, 0.0, -0.3), (0.3, 0.15, 0.3))
    p.box("oak", (-0.1, 0.15, -0.1), (0.1, 1.2, 0.1))
    if kind == "lever":
        p.box("iron", (-0.16, 1.0, -0.16), (0.16, 1.2, 0.16))
        p.rod("oak", (0.0, 1.1, 0.0), (0.3, 1.85, 0.0), 0.04, 8 if level < 2 else 4)
    elif kind == "sensor":
        p.box("oak", (-0.25, 1.2, -0.25), (0.25, 1.7, 0.25))
        p.rod("iron", (0.0, 1.45, 0.25), (0.0, 1.45, 0.4), 0.15, 12 if level < 2 else 6)
    else:
        p.box("oak", (-0.4, 1.2, -0.15), (0.4, 1.8, 0.15))
        if level < 3:
            for east in (-0.24, 0.0, 0.24):
                p.box("iron", (east - 0.06, 1.35, 0.15), (east + 0.06, 1.65, 0.2))
    return p


def read(data, folder):
    """All of one kind, the first stage first."""
    return [one for file in sorted((data / folder).glob("*.json")) for one in json.loads(file.read_text("utf-8"))]


def outside(data, name, baked, slack=0.15):
    """The first corner of a structure that stands out of what stops a body, or None. Stairs that rise
    the wrong way would be walked against, not up."""
    one = next((s for file in sorted((data / "structures").glob("*.json")) for s in json.loads(file.read_text("utf-8"))
                if s["id"] == name), None)
    if not one:
        return None
    w, h, d = metres(one["size_cm"])
    # The leaves of a door fill the way through; whether they are open is nothing the boxes say.
    parts = one.get("boxes_cm", ()) if one["kind"] != "gate" else ()
    boxes = [(metres(b["from"]), metres(b["to"])) for b in parts] or [((-w / 2, 0.0, -d / 2), (w / 2, h, d / 2))]
    for m in baked.values():
        for north, up, east in m["at"]:
            if not any(all(low[k] - slack <= v <= high[k] + slack for k, v in enumerate((east, up, north))) for low, high in boxes):
                return east, up, north
    return None


def marks_of(ports):
    """The openings for belts, as crates/drawing/src/marks.rs reads them. Without a way in between,
    goods go through the middle, where the walls hide them."""
    counts, lines = {}, []
    for port in ports:
        if port["kind"] == "belt":
            counts[port["flow"]] = counts.get(port["flow"], 0) + 1
            x, y, z = metres(port["pos_cm"])
            lines.append(f"port_belt_{port['flow']}_{counts[port['flow']]} {x:.4f} {y:.4f} {z:.4f}")
    return lines


def marks_of_tank(one):
    if not (glass_ := gauge(one)):
        return []
    (x, up, z), high = glass_
    return [f"gauge_1 {x:.4f} {up:.4f} {z:.4f} high {high:.4f}"]


def marks_of_new(one):
    """Its states, and where a burning one smokes and glows."""
    if one["id"] not in NEW:
        return []
    w, h, d = metres(one["size_cm"])
    lines = [f"states {STATED[one['id']]}"] if one["id"] in STATED else []
    if one["id"] == "charcoal_clamp":
        lines.append(f"smoke_1 0 {h * 0.72:.4f} 0")
    if one["id"] == "tunnel_oven":
        lines.append(f"fire_1 0 {h * 0.6:.4f} {-d / 2 + 0.6:.4f}")
    return lines


def sign(rows, level):
    """A team's maker's mark, in bronze nails on a round of oak with a bronze rim. Both sides show it, so it reads from
    either way."""
    p = Piece()
    high, sides = 1.0, (20, 14, 8, 6)[level]
    p.box("dark_oak", (-0.04, 0.0, -0.04), (0.04, high, 0.04))
    p.rod("bronze", (0.0, high, -0.03), (0.0, high, 0.03), 0.27, sides)
    p.rod("dark_oak", (0.0, high, -0.045), (0.0, high, 0.045), 0.245, sides)
    if level < 3:
        apart, head = 0.07, 0.031
        for row, line in enumerate(rows):
            for column, nail in enumerate(line):
                if nail == "#":
                    for front in (-1, 1):
                        # Seen from behind the columns run the other way, and the mark stays the same.
                        at = (front * apart * (2 - column), high + apart * (2 - row))
                        p.rod("bronze", (*at, front * 0.045), (*at, front * 0.06), head, (7, 6, 4)[level])
    return p


def rank(bands, level):
    """How often a machine was improved: a post of dark oak with as many broad brass bands, under a brass cap."""
    p = Piece()
    p.box("dark_oak", (-0.06, 0.0, -0.06), (0.06, 1.16, 0.06))
    for band in range(bands):
        up = 0.98 - 0.22 * band
        p.box("bronze", (-0.085, up, -0.085), (0.085, up + 0.11, 0.085))
    if level < 3:
        p.box("bronze", (-0.075, 1.16, -0.075), (0.075, 1.2, 0.075))
    return p


def fitted(kind, level):
    """What hangs on the post of a machine for a part in one of its slots. Each kind keeps to its own
    height and side, so any of them can hang together."""
    p = Piece()
    if kind == "tool":
        # A hammer on a peg.
        p.box("dark_oak", (0.06, 0.24, -0.015), (0.09, 0.44, 0.015))
        p.box("iron", (0.05, 0.4, -0.06), (0.11, 0.47, 0.06))
    elif kind == "drive":
        # A toothed wheel: a square with a second one across it.
        p.box("bronze", (-0.17, 0.27, -0.015), (-0.06, 0.38, 0.015))
        if level < 2:
            p.box("bronze", (-0.14, 0.25, -0.012), (-0.09, 0.4, 0.012))
            p.box("bronze", (-0.19, 0.3, -0.012), (-0.04, 0.35, 0.012))
    elif kind == "mount":
        # A broad iron foot.
        p.box("iron", (-0.13, 0.0, -0.13), (0.13, 0.07, 0.13))
    else:
        # Two weights of a governor above the cap.
        p.box("iron", (-0.1, 1.23, -0.012), (0.1, 1.25, 0.012))
        p.box("iron", (-0.012, 1.18, -0.012), (0.012, 1.25, 0.012))
        for side in (-0.1, 0.1):
            p.box("bronze", (side - 0.035, 1.2, -0.035), (side + 0.035, 1.28, 0.035))
    return p


def all_of(data, finished):
    """What `finished` lacks. Pieces: {id: (four levels, its marks)}. Same: {id: id of what is drawn in
    its place}. Goods: {item: id of its piece}."""
    pieces, same, goods = {}, {}, {}

    def add(name, make, marks=()):
        if name not in finished:
            pieces[name] = ([make(n).out for n in range(4)], list(marks))

    for one in read(data, "machines"):
        add(one["id"], lambda n, o=one: machine(o, n), marks_of(one["ports"]) + marks_of_tank(one) + marks_of_new(one) + marks_of_work(one))
    for one in read(data, "structures"):
        add(one["id"], lambda n, o=one: structure(o, n))
    # The house of the great clock is nothing that anybody builds, so the content doesn't name it.
    for name, levels, marks in clock.all_of(Piece):
        if name not in finished:
            pieces[name] = (levels, marks)
    for name, make in (("pipe_joint", joint), ("pipe_leg", pipe_leg), ("gauge", glass)):
        add(name, make)
    for number, rows in json.loads((data.parent / "crests.json").read_text("utf-8")).items():
        add(f"makers_mark_{number}", lambda n, r=rows: sign(r, n))
    for bands in (0, 1, 2, 3):
        add(f"tier_mark_{bands}", lambda n, b=bands: rank(b, n))
    for kind in ("tool", "drive", "mount", "speed"):
        add(f"part_mark_{kind}", lambda n, k=kind: fitted(k, n))
    add("rail_track", lambda n: line("track", n))
    add("signal_rope", lambda n: line("rope", n))
    add("signal_rope_on", lambda n: line("rope_on", n))
    first = {}
    for one in read(data, "transports"):
        kind = one["kind"]
        if kind in ("belt", "lift", "shaft", "pipe"):
            # A better belt looks like the first one until it has its own model.
            drawn = first.setdefault(kind, one["id"])
            if drawn == one["id"]:
                for end in ("foot", "head") if kind == "lift" else ():
                    add(f"{drawn}_{end}", lambda n, e=end: lift_end(e, n), marks_of_lift(end))
                add(drawn, lambda n, k=kind: line(k, n))
            elif one["id"] not in finished:
                same[one["id"]] = drawn
        elif kind == "hound":
            continue  # it has bones, FFPeople draws it
        elif kind in MOVERS:
            # The first stage has a cart that is pushed, whether the content has a word for it or not.
            pushed = kind == "hand_cart" or one["stage"] == "settlement"
            piece = {"mount": horse, "rail": wagon, "boat": barge, "skiff": skiff, "steam_wagon": steam_wagon, "airship": airship}.get(kind)
            add(one["id"], piece or (lambda n, by=pushed: cart(n, by)))
        else:
            if kind in ("lever", "sensor", "gate"):
                add(one["id"], lambda n, k=kind: signaller(k, n))
                continue
            what = kind if kind in ("gearbox", "pump", "pipe_cross") else "crossing"
            drawn = first.setdefault(what, one["id"])
            if drawn == one["id"]:
                add(drawn, pipe_cross if kind == "pipe_cross" else lambda n, k=kind: crossing(k, n))
            elif one["id"] not in finished:
                same[one["id"]] = drawn
    for file in sorted((data / "items").glob("*.json")):
        for one in json.loads(file.read_text("utf-8")):
            if one["form"] == "solid" and "item_" + one["id"] not in finished:
                goods[one["id"]] = "item_any_" + LIES_AS.get(one["category"], "box")
    for name in sorted(set(goods.values())):
        add(name, lambda n, s=name.removeprefix("item_any_"): good(s, n))
    return pieces, same, goods
