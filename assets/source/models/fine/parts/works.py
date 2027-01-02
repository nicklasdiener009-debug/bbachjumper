"""What tells at a glance whether a machine works, and the goods that run through it. For every machine.

    lever(x, y, turn)               the state of a machine: up it runs, level it waits for goods, down it is blocked, without
                                    power the handle is gone. Once a machine, where people come by. turn: which way its face looks,
                                    0 is south
    with while_runs("name"):        what is there only while the machine runs: falling water, mud, steam that hangs. It stands still
    falling(path, wide)             a sheet of water along a path, inside while_runs
    trough(path, wide, deep)        an open chute of boards along a path, iron bound
    lumps(key, count, way, turns)   a stream of stones that go the same way one behind the other; in moves.py:
                                        return stream(name, does, {"ore": way, ...})
                                    way(u) gives the place for u from 0 to 1, and a turn round x and y
"""
import random

import kit
from parts.craft import solid
from parts.shared import *

STILL = (0.0, 0.0, 0.0)     # a signal without an axis doesn't swing: it is there or not, see motion.hlsl


def while_runs(name, place=(0, 0, 0)):
    return moving(name, place, motion="signal", axis=STILL)


def lever(x, y, turn=0.0, z=0.0, big=1.0, name="signal_lever"):
    """A brass lever in a quadrant on a cut stone, its handle a ball of oak. It is free from straight up to straight down."""
    with placed((x, y, z), turned(0, 0, turn)):
        b = big
        box("stone_cut", (.62 * b, .46 * b, .22 * b), (0, 0, .11 * b), edge=.018)
        box("stone_cut", (.50 * b, .34 * b, .09 * b), (0, 0, .265 * b), edge=.012)
        for s in (-1, 1):           # two cheeks with the quadrant between them
            shape = [(-.17 * b, 0), (.17 * b, 0), (.10 * b, .16 * b), (.085 * b, .88 * b)] + \
                    [(.10 * b * math.cos(a), 1.22 * b + .10 * b * math.sin(a)) for a in (pi * i / 10 for i in range(11))] + [(-.085 * b, .88 * b), (-.10 * b, .16 * b)]
            plate("iron_forged", flat(shape), .035 * b, (0, s * .075 * b, .30 * b), FRONT, edge=.006)
            lathe("bronze", [(0, 0), (.075 * b, 0), (.06 * b, .03 * b), (0, .04 * b)], (0, s * .093 * b, 1.22 * b), towards((0, s, 0)), sides=20)
            for q in (-.12, .12):
                bolt((q * b, s * .15 * b, .31 * b), None, .035 * b, "bronze")
        box("bronze", (.42 * b, .20 * b, .03 * b), (0, 0, .315 * b), edge=.006)
        # the scale: three studs where the handle stands still
        arc = [(.30 * b * math.cos(a), .30 * b * math.sin(a)) for a in (-1.15 + 2.3 * i / 20 for i in range(21))]
        rim = [(.35 * b * math.cos(a), .35 * b * math.sin(a)) for a in (1.15 - 2.3 * i / 20 for i in range(21))]
        for s in (-1, 1):
            plate("bronze", arc + rim, .018 * b, (0, s * .050 * b, 1.22 * b), FRONT, edge=.003)
        for a in (-.9, 0, .9):
            rod("iron_forged", (.325 * b * math.cos(a), -.085 * b, (1.22 + .325 * math.sin(a)) * b), (.325 * b * math.cos(a), .085 * b, (1.22 + .325 * math.sin(a)) * b), .022 * b, 10)
        with moving(name, (0, 0, 1.22 * b), motion="signal", axis="y"):
            tube("iron_forged", (0, -.045 * b, 0), (0, .045 * b, 0), .07 * b, .02 * b, 20)
            beam("bronze", (.05 * b, 0, 0), (.52 * b, 0, 0), .05 * b, .065 * b, edge=.012)
            lathe("bronze", [(.045 * b, 0), (.055 * b, .02 * b), (.035 * b, .05 * b)], (.50 * b, 0, 0), Y90, sides=16)
            lathe("oak", [(0, 0)] + [(.095 * b * math.sin(a), .095 * b * (1 - math.cos(a))) for a in (pi * i / 10 for i in range(1, 10))] + [(0, .19 * b)], (.54 * b, 0, 0), Y90, sides=20)


def falling(path, wide, thick=.05, seed=1, surface="liquid", across=None, folds=7):
    """Water along a path, a closed sheet whose sides and front run in strands. across: level direction of its width."""
    d = random.Random(seed)
    path = [V(p) for p in path]
    way = path[-1] - path[0]
    across = V(across) if across else (way.cross(V((0, 0, 1))).normalized() if V((way.x, way.y, 0)).length > .05 else V((1, 0, 0)))
    n, phase = folds * 2, [d.uniform(0, 6.3) for _ in range(folds * 2 + 1)]
    rings = []
    for k, p in enumerate(path):
        step = (path[min(k + 1, len(path) - 1)] - path[max(k - 1, 0)]).normalized()
        out = across.cross(step).normalized()
        t = k / (len(path) - 1)
        ring = []
        for side in (1, -1):
            for i in (range(n + 1) if side > 0 else range(n, -1, -1)):
                u = i / n * 2 - 1
                fat = (1 - abs(u) ** 3 * .85) * (.55 + .45 * (i % 2)) * (1 - .35 * t)
                wob = .012 * math.sin(phase[i] + 5 * t)
                ring.append(p + across * (u * wide / 2 * (1 - .10 * t * abs(u)) + wob * t) + out * (side * thick / 2 * fat + wob))
        rings.append(ring)
    return solid(surface, rings, sharp=70)


def trough(path, wide, deep=.22, thick=.05, surface="oak", bound=True):
    """Boards along a path that runs down, open at the top, with iron bands over each joint."""
    path = [V(p) for p in path]
    sides = []
    for k, p in enumerate(path):
        step = (path[min(k + 1, len(path) - 1)] - path[max(k - 1, 0)])
        sides.append(V((step.y, -step.x, 0)).normalized())
    w, up = wide / 2, V((0, 0, 1))
    solid(surface, [[p + s * -w, p + s * w, p + s * w - up * thick, p - s * w - up * thick][::-1] for p, s in zip(path, sides)], sharp=30, edge=.006)
    for q in (-1, 1):
        solid(surface, [[p + s * q * w - up * thick, p + s * q * (w + thick) - up * thick, p + s * q * (w + thick * 1.4) + up * deep, p + s * q * (w + thick * .4) + up * deep][::q]
                        for p, s in zip(path, sides)], sharp=30, edge=.006)
    if bound:
        for k in range(len(path) - 1):
            a, b = path[k], path[k + 1]
            for t in (.10, .90) if k == 0 else (.90,):
                p, s, step = a.lerp(b, t), sides[k].lerp(sides[k + 1], t).normalized(), (b - a).normalized() * .035
                line = [(-w - thick * 1.55, deep * .8), (-w - thick * 1.15, -thick - .008), (w + thick * 1.15, -thick - .008), (w + thick * 1.55, deep * .8)]
                for (x0, z0), (x1, z1) in zip(line, line[1:]):
                    m0, m1 = p + s * x0 + up * z0, p + s * x1 + up * z1
                    n = V((0, 0, -1)) if abs(z0 - z1) < .01 else s * (1 if x0 > 0 else -1)
                    solid("iron_forged", [[m - step, m + step, m + step + n * .012, m - step + n * .012] for m in (m0, m1)], sharp=30)


def stone(size, surface, kind):
    """A broken stone: a ball with flat faces. The same kind gives the same shape."""
    def build():
        mesh, shape, d = bpy.data.meshes.new("part"), bmesh.new(), random.Random(kind)
        bmesh.ops.create_icosphere(shape, subdivisions=2, radius=1)
        cuts = [(V((d.gauss(0, 1), d.gauss(0, 1), d.gauss(0, 1))).normalized(), d.uniform(.62, .9)) for _ in range(11)]
        for v in shape.verts:
            for n, far in cuts:
                v.co -= n * max(0, v.co.dot(n) - far)
            v.co *= size
        shape.to_mesh(mesh)
        shape.free()
        return finish(mesh, surface, edge=0, sharp=24)
    thing = kit._repeat(("stone", round(size, 3), surface, kind), build, Matrix())
    thing["coarse"] = True
    return thing


def lumps(key, count, way, size=.15, surface="cobble", seed=1):
    """`count` stones on the same way, evenly one behind the other. See `stream`."""
    d = random.Random(seed)
    for k in range(count):
        phase = (k + d.uniform(-.25, .25)) / count % 1
        with moving(f"{key}_{k + 1}", placed_at(way(phase)).translation, stream=key, phase=phase):
            stone(size * d.uniform(.75, 1.15), surface, (seed * 7 + k) % 5)


def placed_at(spot):
    place, *turn = spot
    rx, ry = turn + [0, 0][len(turn):]
    return Matrix.Translation(V(place)) @ turned(0, ry, 0) @ turned(rx, 0, 0)


def stream(name, does, ways, Row):
    """For special() in moves.py. ways: {key: (way, turns of the drive shaft for the whole way)}."""
    if "stream" not in does:
        return None
    way, turns = ways[does["stream"]]
    return Row(does["stream"], turns, lambda u: (placed_at(way(u)), 1.0), phase=does["phase"])


def along(legs):
    """A way made of legs [(share of the time, place(t) for t from 0 to 1)], one after the other. Gives way(u)."""
    whole = sum(share for share, _ in legs)

    def way(u):
        left = (u % 1) * whole
        for share, place in legs:
            if left <= share or place is legs[-1][1]:
                spot = place(min(1, left / share))
                return spot if isinstance(spot, tuple) and isinstance(spot[0], (Vector, tuple, list)) else (spot,)
            left -= share
    return way


def line(a, b, hop=0.0, roll=0.0):
    """A leg from a to b, with a hop in the middle and so many rolls round x."""
    a, b = V(a), V(b)
    return lambda t: (a.lerp(b, t) + V((0, 0, hop * 4 * t * (1 - t))), roll * 2 * pi * t)


def same(**surfaces):
    """Draws one surface as another in the whole machine, called last in make(): a machine has eight at most, and game.py
    would otherwise give up the one that shows least, such as the copper of a pipe. same(iron_cast="iron_forged")"""
    for mesh in {thing.data for thing, _ in kit.parts}:
        for slot, material in enumerate(mesh.materials):
            name = surfaces.get(material.name.split(".")[0])
            if name:
                mesh.materials[slot] = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    for thing, _ in kit.parts:
        name = surfaces.get(thing.name.split(".")[0])
        if name:
            thing.name = name


def pulley(x, r, wide=.16, spokes=5, bore=.05, surface="iron_forged"):
    """A belt pulley round x, its rims a little proud. Stands inside moving(...)."""
    w = wide / 2 + .03
    lathe(surface, [(r - .05, -w), (r + .012, -w), (r + .012, -w + .015), (r - .004, -w + .025), (r, 0), (r - .004, w - .025), (r + .012, w - .015), (r + .012, w), (r - .05, w), (r - .05, -w)], (x, 0, 0), Y90, sides=48, edge=.004)
    lathe("bronze", [(bore, -w - .03), (bore + .07, -w - .03), (bore + .08, 0), (bore + .07, w + .03), (bore, w + .03)], (x, 0, 0), Y90, sides=24)
    for k in range(spokes):
        a = 2 * pi * k / spokes
        beam(surface, (x, bore * math.cos(a), bore * math.sin(a)), (x, (r - .04) * math.cos(a), (r - .04) * math.sin(a)), .07, .035, edge=.006)


def strap(a, r0, b, r1, wide=.14, thick=.01, surface="leather"):
    """An open belt of leather round two pulleys whose shafts run along x; a and b are their middles."""
    a, b, across = V(a), V(b), V((wide / 2, 0, 0))
    way, long = (b - a).normalized(), (b - a).length
    side, lean = V((0, -way.z, way.y)), math.asin((r1 - r0) / long)
    ends = [side * s * math.cos(lean) - way * math.sin(lean) for s in (1, -1)]
    strip = lambda m, n: [m - across, m + across, m + across + n * thick, m - across + n * thick]
    for s, n in zip((1, -1), ends):
        solid(surface, [strip(p + n * (r + .004), n) for p, r in ((a, r0), (b, r1))], sharp=30)
    for centre, r, flip in ((a, r0, -1), (b, r1, 1)):
        middle = math.atan2(way.z * flip, way.y * flip)
        d0, d1 = (math.remainder(math.atan2(n.z, n.y) - middle, 2 * pi) for n in ends)
        ring = []
        for i in range(17):
            t = middle + d0 + (d1 - d0) * i / 16
            n = V((0, math.cos(t), math.sin(t)))
            ring.append(strip(centre + n * (r + .004), n))
        solid(surface, ring, sharp=40)


def flag(x, y, high=2.3, name="signal_flag", side=1):
    """A red arm on a post: level while goods are missing, up while the machine runs."""
    box("stone_cut", (.36, .36, .20), (x, y, .10), edge=.025)
    timber("oak", (x, y, .2), (x, y, high + .18), .13, .13, .018, .12)
    lathe("bronze", [(0, 0), (.10, 0), (.05, .06), (.08, .14), (0, .26)], (x, y, high + .18), sides=14)
    with moving(name, (x, y - .09, high), motion="signal", axis="y", side=side):
        plate("tile_clay", [(.10, -.10), (.86, -.17), (.76, 0), (.86, .17), (.10, .10)][::1], .035, turn=FRONT, edge=.006)
        beam("bronze", (-.12, -.025, 0), (.72, -.025, 0), .03, .045, edge=.006)
        lathe("bronze", [(0, -.05), (.09, -.05), (.09, .03), (0, .05)], turn=towards((0, -1, 0)), sides=20, edge=.006)


def fill_dial(x, y, z, r=.5, name="fill_hand"):
    """A dial on a face that looks south: a brass ring with its marks on oak, and a hand that tells how full a store is."""
    with placed((x, y, z), X90):
        lathe("oak_dark", [(0, -.03), (r * 1.1, -.03), (r * 1.1, .03), (0, .03)], sides=40, edge=0)
        tube("bronze", (0, 0, .03), (0, 0, .062), r * 1.1, r * .94, 44, edge=.002)
        for i in range(9):
            a = math.radians(-135 + 270 * i / 8)
            big = 1.6 if i % 4 == 0 else 1.0
            with placed((r * .74 * math.sin(a), r * .74 * math.cos(a), .03), turned(0, 0, -a)):
                plate("brass", [(-.035 * r * big, -.13 * r * big), (.035 * r * big, -.13 * r * big), (.035 * r * big, .11 * r), (-.035 * r * big, .11 * r)], .012, (0, 0, .008), edge=0)
    with moving(name, (x, y - .085, z), motion="level", axis="y", amplitude=270.0):
        with placed(turn=X90):
            with placed(turn=turned(0, 0, 2.356)):      # empty: down and to the left
                plate("bronze", [(-.05 * r, -.2 * r), (.05 * r, -.2 * r), (.035 * r, .6 * r), (.14 * r, .6 * r), (0, .9 * r), (-.14 * r, .6 * r), (-.035 * r, .6 * r)], .016, edge=.002, rounds=1)
            lathe("iron_forged", [(0, .01), (.11 * r, .008), (.1 * r, .03), (0, .045)], sides=20)
