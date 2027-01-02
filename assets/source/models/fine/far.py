"""Versions of a machine for greater distances: one .glb with four levels, and one set of pictures for levels 1 to 3.

    python far.py OUT AREA... --name hearth --to FOLDER             OUT holds the built areas, see make.py
    python far.py OUT AREA... --name hearth --to FOLDER --surfaces  also copies the pictures level 0 needs and writes layers.json

FOLDER/hearth.glb    hearth_lod0 .. hearth_lod3, each an empty node with its meshes below it. The still mesh is `body`, moving
                     things keep their name and extras; in levels 1 to 3 their names end in _lod1 .. _lod3.
FOLDER/hearth_moves.bin, .json    how its parts move, see moves.py
FOLDER/hearth_far_colour.png, _normal.png, _orm.png, _glow.png      for the material `hearth_far`

How it works. Rays from all sides tell how much of each part can be seen. Level 0 leaves out what is never seen and gives
details at eye height more triangles. Levels 1 to 3 start from a short hand-written list of simple shapes for the large
masses (far_shapes.py beside the areas: roof, tower, arches). Parts that stand clear of these masses are then added by
themselves, those first that show most for the fewest triangles: long ones as straight bars along their middle line,
others simplified. Of a row of equal thin bars only every second or third stays, and is that much wider: seen from
afar the row covers the same share of what lies behind it. In the end the full model is baked onto everything at once.

A machine's far_shapes.py holds, or for a small piece a class in it that has the name of the piece in capitals,
    near(area, node, low, high, size) -> metres a part may move in level 0, or None to leave it out
    OWN      {node: triangles} that stay nodes of their own in level 1; OWN_2 the same for level 2
    MARKS    {empty point in the model: its name in the file}, all others are left out
    POINTS   {name: (place, extras)} openings, the way of the goods, slots
    SIZE, GRID   width of the pictures, 2048 unless told; how fine the rays lie that tell what can be seen, 1 for a machine
    LEVELS   {level: (draw(d), triangles in all, thinning of rows, how far a bar's middle line may move)}; draw None:
             the large masses are not written by hand but found in the model, see masses()
"""
import argparse
import heapq
import importlib
import json
import math
import shutil
import sys
import time
from pathlib import Path

import bpy
import bmesh  # only there once bpy is
import meshoptimizer
import numpy as np
from mathutils import Matrix, Vector
from scipy import ndimage
from mathutils.bvhtree import BVHTree

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import levels  # noqa: E402
import make  # noqa: E402
import moves  # noqa: E402

SIZE = 2048
FINE = {1: 1.0, 2: .5, 3: .36}      # how finely the picture shows each level, against level 1
# What may be missing in a level that is not written by hand, see lost(): up to the first its parts by themselves do,
# beyond that a skin round the masses is made, and beyond the second even that is refused.
GAPS, HOLES = {1: .1, 2: .25}, {1: .2, 2: .35}
GLOW = 5.0                          # strength of the glow where its picture is white
V = Vector


# ------------------------------------------------------------------------------------------------ the full model

class Full:
    """All parts of the full model as arrays, in the model's own directions."""

    def __init__(self, things):
        self.things = [t for t in things if t.type == "MESH"]
        self.nodes, self.parts = {}, []
        points, tris, own, base = [], [], [], 0
        for thing in self.things:
            p, t, surface, _, _, piece = levels.arrays(thing.data)
            turn = np.array(thing.matrix_world)
            p = p @ turn[:3, :3].T + turn[:3, 3]
            _, part = np.unique(np.round(piece[:, 0] * 2 ** 22).astype("i8"), return_inverse=True)
            order = np.argsort(part, kind="stable")
            for some in np.split(order, np.nonzero(np.diff(part[order]))[0] + 1):
                used = p[np.unique(t[some])]
                self.parts.append(dict(thing=thing, node=node_of(thing), tris=t[some] + base, piece=int(round(piece[some[0], 0] * 2 ** 22)),
                                       surface=thing.data.materials[surface[some[0]]].name.split(".")[0], low=used.min(0), high=used.max(0)))
            points.append(p)
            tris.append(t + base)
            own.append(part + len(self.parts) - part.max() - 1)
            base += len(p)
        self.points, self.tris, self.own = np.concatenate(points), np.concatenate(tris), np.concatenate(own)
        self.low, self.high = self.points.min(0), self.points.max(0)
        self.tree = BVHTree.FromPolygons(self.points.tolist(), self.tris.tolist(), all_triangles=True)

    def seen(self, step, heights, turns, near=False):
        """Square metres of each part that show, as a mean over all directions. near: from eyes round the machine
        instead of from afar."""
        out = np.zeros(len(self.parts))
        middle, half = (self.low + self.high) / 2, (self.high - self.low) / 2
        wide = math.hypot(half[0], half[1])
        for height in heights:
            for k in range(turns):
                a = 2 * math.pi * (k + .3) / turns
                if near:
                    eye = V((middle[0] + math.cos(a) * (wide + 1.2), middle[1] + math.sin(a) * (wide + 1.2), height))
                    ahead = (V(middle) - eye)
                    ahead.z = 0
                    ahead.normalize()
                    side = V((-ahead.y, ahead.x, 0))
                    for i in np.arange(-1.1, 1.1, step):
                        for j in np.arange(-.9, 1.3, step):
                            hit = self.tree.ray_cast(eye, ahead + side * i + V((0, 0, j)))
                            if hit[2] is not None:
                                out[self.own[hit[2]]] += (step * hit[3]) ** 2
                else:
                    d = V((math.cos(a) * math.cos(height), math.sin(a) * math.cos(height), math.sin(height)))
                    side = V((-math.sin(a), math.cos(a), 0))
                    up, start = d.cross(side), V(middle) + d * 30
                    for i in np.arange(-wide, wide, step):
                        for j in np.arange(-half[2] - .8, half[2] + .8, step):
                            hit = self.tree.ray_cast(start + side * i + up * j, -d)
                            if hit[2] is not None:
                                out[self.own[hit[2]]] += step * step
        return out / (len(heights) * turns)


def seen_by_state(full, *more, **how):
    """Full.seen, but what is only there in one state doesn't hide what is only there in another."""
    of = {t: str(t.get("state", "")).split() for t in full.things}
    words = sorted({w for own in of.values() for w in own})
    if len(words) < 2:
        return full.seen(*more, **how)
    out, number = np.zeros(len(full.parts)), {(p["thing"], p["piece"]): i for i, p in enumerate(full.parts)}
    for word in words:
        one = Full([t for t in full.things if not of[t] or word in of[t]])
        for part, much in zip(one.parts, one.seen(*more, **how)):
            i = number[part["thing"], part["piece"]]
            out[i] = max(out[i], much)
    return out


def apart(full):
    """{node: how far up it is baked}: things of different states lie in the same place, and rays would find the wrong one."""
    sets = {node_of(t): str(t.get("state", "")) for t in full.things if t.get("state")}
    several = sorted(set(sets.values()))
    high = float(full.high[2] - full.low[2]) + 20
    return {node: high * (several.index(words) + 1) for node, words in sets.items()} if len(several) > 1 else {}


def node_of(thing):
    name = thing.name.split(".")[0]
    return "" if name == "still" else name


# ------------------------------------------------------------------------------------------------ simple shapes

class Draw:
    """Collects simple shapes for one level. Every shape knows where it stands and, if that differs, where it is baked
    (`at`), so that one bar may stand for three."""

    def __init__(self, level, reach=.05):
        self.level, self.reach, self.node, self.shapes = level, reach, "", []

    def add(self, points, faces, charts, reach=None, bake=None, fine=1.0, deep=None):
        """charts: for each chart a list of (face, [(u, v) of its corners]) in metres. All faces are triangles.
        reach: how far outside the rays of the baking start. deep: how far inside they may still find something.
        fine: how finely its picture is drawn, against others of the level."""
        reach = self.reach if reach is None else reach
        points = np.array(points, "f8").reshape(-1, 3)
        bake = points if bake is None else np.array(bake, "f8").reshape(-1, 3)
        faces = np.array(faces, "i4").reshape(-1, 3)
        _, first = np.unique(np.sort(faces, 1), axis=0, return_index=True)
        for k in np.setdiff1d(np.arange(len(faces)), first):        # both sides of a thin sheet: each its own points
            points, bake = np.concatenate([points, points[faces[k]]]), np.concatenate([bake, bake[faces[k]]])
            faces[k] = np.arange(3) + len(points) - 3
        self.shapes.append(dict(points=points, bake=bake, faces=faces, charts=charts, reach=reach, deep=deep or reach * 2 + .03, node=self.node, level=self.level, fine=fine))

    def count(self, node=None):
        return sum(len(s["faces"]) for s in self.shapes if node is None or s["node"] == node)

    def face(self, *points, both=False, **more):
        """A flat polygon, seen from where its points run against the clock."""
        points = [V(p) for p in points]
        normal = sum(((points[i] - points[0]).cross(points[i + 1] - points[0]) for i in range(1, len(points) - 1)), V())
        normal.normalize()
        u = (points[1] - points[0]).normalized()
        flat = [(p.dot(u), p.dot(normal.cross(u))) for p in points]
        n = len(points)
        faces = [(0, i, i + 1) for i in range(1, n - 1)]
        self.add(points, faces, [[(k, [flat[c] for c in f]) for k, f in enumerate(faces)]], **more)
        if both:
            self.face(*points[::-1], **more)

    def skin(self, rings, closed=True, smooth_uv=True, bake=None, **more):
        """A skin over rings of points: seen from outside when the rings run against the clock as seen from the end of
        the path. One chart, unrolled."""
        n, m = len(rings[0]), len(rings)
        points = [V(p) for ring in rings for p in ring]
        shown = [V(p) for ring in (bake or rings) for p in ring]
        run = [0]
        for i in range(1, m):
            run.append(run[-1] + sum((shown[i * n + q] - shown[(i - 1) * n + q]).length for q in range(n)) / n)
        wide = [0]
        for q in range(1, n + 1):
            wide.append(wide[-1] + max((shown[i * n + q % n] - shown[i * n + q - 1]).length for i in range(m)))
        faces, chart = [], []
        for i in range(m - 1):
            for q in range(n if closed else n - 1):
                a, b, c, d = i * n + q, i * n + (q + 1) % n, (i + 1) * n + (q + 1) % n, (i + 1) * n + q
                ua, ub, va, vb = wide[q], wide[q + 1], run[i], run[i + 1]
                for f, uv in (((a, b, c), ((ua, va), (ub, va), (ub, vb))), ((a, c, d), ((ua, va), (ub, vb), (ua, vb)))):
                    if (points[f[1]] - points[f[0]]).cross(points[f[2]] - points[f[0]]).length > 1e-9:
                        chart.append((len(faces), uv))
                        faces.append(f)
        self.add(points, faces, [chart], bake=shown if bake else None, **more)

    def lathe(self, profile, middle=(0, 0, 0), sides=12, start=0.0, turn=None, split=(), **more):
        """A turned part round z. split: indices in the profile where the picture is cut, for sharp steps."""
        turn, middle = turn or Matrix(), V(middle)
        cuts = [0, *split, len(profile) - 1]
        for a, b in zip(cuts, cuts[1:]):
            rings = [[middle + turn @ V((r * math.cos(start + 2 * math.pi * q / sides), r * math.sin(start + 2 * math.pi * q / sides), z)) for q in range(sides)] for r, z in profile[a:b + 1]]
            self.skin(rings, **more)

    def disc(self, radius, middle, sides=8, start=0.0, down=False, turn=None, **more):
        turn = turn or Matrix()
        line = [V(middle) + turn @ V((radius * math.cos(start + 2 * math.pi * q / sides), radius * math.sin(start + 2 * math.pi * q / sides), 0)) for q in range(sides)]
        self.face(*(line[::-1] if down else line), **more)

    def bar(self, path, wide, high, across=(0, 0, 1), sides=4, ends=False, closed=False, bake=None, **more):
        """A bar along a path: `wide` along `across`, `high` square to it. bake: (path, wide, high) of what it shows."""
        def rings(path, wide, high):
            path, out = [V(p) for p in path], []
            n = len(path)
            wide, high = (w if hasattr(w, "__len__") else [w] * n for w in (wide, high))
            for i, p in enumerate(path):
                before = (p - path[i - 1]).normalized() if i or closed else None
                after = (path[(i + 1) % n] - p).normalized() if i < n - 1 or closed else None
                way = ((before or after) + (after or before)).normalized()
                x = V(across) - way * V(across).dot(way)
                if x.length < .05:
                    x = way.orthogonal()
                x.normalize()
                y = way.cross(x)
                long = 1 / max(.5, way.dot(after or before))        # stays as thick round a bend
                if sides == 4:
                    corners = ((.5, .5), (-.5, .5), (-.5, -.5), (.5, -.5))
                elif sides == 2:                                    # a flat band, seen from both sides
                    corners = ((.5, 0), (-.5, 0))
                elif sides == 3:                                    # covers as much as the full bar, as a mean over all sides
                    corners = ((.64, 0), (-.32, .55), (-.32, -.55))
                else:
                    corners = [(.5 * math.cos(2 * math.pi * q / sides), .5 * math.sin(2 * math.pi * q / sides)) for q in range(sides)]
                out.append([p + x * a * wide[i] + y * b * high[i] * long for a, b in corners])
            return out + out[:1] if closed else out
        if sides == 3:                      # its sides lie inside the bar it shows
            more["reach"] = max(more.get("reach") or self.reach, .45 * max(np.max(wide), np.max(high)) + .012)
        made = rings(path, wide, high)
        self.skin(made, bake=rings(*bake) if bake else None, **more)
        if ends:
            self.face(*made[0][::-1], **more)
            self.face(*made[-1], **more)

    def box(self, low, high, leave="", at=None, **more):
        """leave: sides left out, of "wensdu" (west, east, north, south, down, up). at: (low, high) of what it shows."""
        def corner(x, y, z, lo=low, hi=high):
            return ((lo, hi)[x][0], (lo, hi)[y][1], (lo, hi)[z][2])
        sides = dict(w=((0, 1, 0), (0, 0, 0), (0, 0, 1), (0, 1, 1)), e=((1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1)), s=((0, 0, 0), (1, 0, 0), (1, 0, 1), (0, 0, 1)),
                     n=((1, 1, 0), (0, 1, 0), (0, 1, 1), (1, 1, 1)), u=((0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)), d=((0, 1, 0), (1, 1, 0), (1, 0, 0), (0, 0, 0)))
        for side, line in sides.items():
            if side not in leave:
                self.face(*(corner(*c) for c in line), **more, **(dict(bake=[corner(*c, *at) for c in line]) if at else {}))

    def mesh(self, points, faces, **more):
        """Any triangles: cut into charts by the side they face, seen in their own main directions."""
        points, faces = np.asarray(points, "f8"), np.asarray(faces, "i4")
        used, back = np.unique(faces, return_inverse=True)
        points, faces = points[used], back.reshape(-1, 3)
        _, _, own = np.linalg.svd(points - points.mean(0), full_matrices=False)
        turned = points @ own.T
        normal = np.cross(turned[faces[:, 1]] - turned[faces[:, 0]], turned[faces[:, 2]] - turned[faces[:, 0]])
        axis = np.abs(normal).argmax(1)
        side = axis * 2 + (normal[np.arange(len(faces)), axis] > 0)
        # neighbours that face the same way form one chart
        chart = np.arange(len(faces))
        edges = {}
        for k, f in enumerate(faces):
            for i in range(3):
                edges.setdefault((min(f[i], f[i - 1]), max(f[i], f[i - 1])), []).append(k)

        def root(k):
            while chart[k] != k:
                chart[k] = chart[chart[k]]
                k = chart[k]
            return k
        for group in edges.values():
            for k in group[1:]:
                if side[k] == side[group[0]]:
                    chart[root(k)] = root(group[0])
        found = {}
        for k in range(len(faces)):
            across = [i for i in range(3) if i != axis[k]]
            found.setdefault(root(k), []).append((k, [tuple(turned[c][across]) for c in faces[k]]))
        self.add(points, faces, list(found.values()), **more)


# ------------------------------------------------------------------------------------------------ parts by themselves

def nets(solid):
    """The surface between full and empty cells of a grid, as points in cells and triangles that face outwards."""
    solid = np.pad(solid, 1).astype("i1")
    corners = [solid[x:solid.shape[0] - 1 + x, y:solid.shape[1] - 1 + y, z:solid.shape[2] - 1 + z] for x in (0, 1) for y in (0, 1) for z in (0, 1)]
    full = sum(corners)
    cells = np.argwhere((full > 0) & (full < 8))
    number = np.full(full.shape, -1, "i4")
    number[tuple(cells.T)] = np.arange(len(cells))
    # a point lies in the middle of the crossings of its cell
    sums, count = np.zeros((len(cells), 3)), np.zeros(len(cells))
    here = [c[tuple(cells.T)] for c in corners]
    for a in range(8):
        for axis, bit in enumerate((4, 2, 1)):
            if not a & bit:
                cross = here[a] != here[a | bit]
                place = np.array([a >> 2 & 1, a >> 1 & 1, a & 1], "f8")
                place[axis] = .5
                sums[cross] += place
                count += cross
    points = cells + sums / count[:, None] - .5
    faces = []
    for axis in range(3):
        u, v = (axis + 1) % 3, (axis + 2) % 3
        step = np.diff(solid, axis=axis)
        at = np.argwhere(step != 0)
        out = step[tuple(at.T)] < 0             # full before, empty after: faces along the axis
        quad = []
        for du, dv in ((1, 1), (0, 1), (0, 0), (1, 0)):
            c = at.copy()
            c[:, u] -= du
            c[:, v] -= dv
            quad.append(number[tuple(c.T)])
        a, b, c, d = quad
        for one, two, three in ((a, b, c), (a, c, d)):
            faces.append(np.where(out[:, None], np.stack([one, two, three], -1), np.stack([one, three, two], -1)))
    return points, np.concatenate(faces)


def masses(full):
    """The large masses of the model as one closed skin: roofs, walls, shafts and drums, also where they consist of a
    thousand tiles or bricks. Thin things that stand by themselves are left to by_themselves()."""
    cell = float(np.clip((full.high - full.low).max() / 110, .02, .05))
    cell = max(cell, (full.high - full.low).max() / 220)
    a, b, c = (full.points[full.tris[:, k]] for k in range(3))
    area = np.linalg.norm(np.cross(b - a, c - a), axis=1) / 2
    dice = np.random.default_rng(7)
    of = np.repeat(np.arange(len(area)), np.ceil(area / cell ** 2 * 6).astype(int) + 1)
    u, v = np.sqrt(dice.random(len(of))), dice.random(len(of))
    spots = a[of] * (1 - u)[:, None] + b[of] * (u * (1 - v))[:, None] + c[of] * (u * v)[:, None]
    base, wide = full.low - 4 * cell, 9
    grid = np.zeros(np.ceil((full.high - full.low) / cell).astype(int) + 9, bool)
    grid[tuple(((spots - base) / cell).astype(int).T)] = True
    grid = ndimage.binary_closing(grid, np.ones((3, 3, 3)))
    grid = ndimage.binary_fill_holes(grid)
    # A sheet or a lump has much round each of its cells, a thin bar has little.
    core = grid & (ndimage.uniform_filter(grid.astype("f4"), wide, mode="constant") * wide ** 3 > 1.15 * wide ** 2)
    grid &= ndimage.binary_dilation(core, np.ones((3, 3, 3)), iterations=3)
    names, count = ndimage.label(grid, np.ones((3, 3, 3)))
    size = np.bincount(names.ravel())
    size[0] = 0
    grid = (size > 96)[names]
    points, faces = nets(grid)
    points = points * cell + base
    pairs = np.concatenate([faces[:, (0, 1)], faces[:, (1, 2)], faces[:, (2, 0)]])
    for _ in range(4):                      # without the steps of the grid, so that a flat roof stays flat
        sums, count = np.zeros_like(points), np.bincount(pairs[:, 0], minlength=len(points))
        for k in range(3):
            sums[:, k] = np.bincount(pairs[:, 0], points[pairs[:, 1], k], minlength=len(points))
        points = np.where(count[:, None] > 0, sums / np.maximum(count, 1)[:, None], points)
    a, b, c = (points[faces[:, k]] for k in range(3))
    normal = np.cross(b - a, c - a)
    under = (normal[:, 2] < -.9 * np.linalg.norm(normal, axis=1)) & (np.maximum(np.maximum(a[:, 2], b[:, 2]), c[:, 2]) < full.low[2] + .15)
    return points.astype("f4"), faces[~under].astype("u4")


def add_masses(full, d, skin, most):
    """Draws the skin of masses() with at most so many triangles."""
    points, faces = skin
    if not len(faces):
        return
    error = (.02, .05, .1)[d.level - 1]
    out = np.zeros(faces.size, "u4")
    while True:
        got = meshoptimizer.simplify(out, np.ascontiguousarray(faces.reshape(-1)), np.ascontiguousarray(points), target_index_count=0, target_error=error,
                                     options=meshoptimizer.SIMPLIFY_ERROR_ABSOLUTE | meshoptimizer.SIMPLIFY_PRUNE)
        if got // 3 <= most or error > 4:
            break
        error *= 1.15
    print(f"level {d.level}: masses {got // 3} triangles, {error:.3f} m off", flush=True)
    if got:
        used, back = np.unique(out[:got], return_inverse=True)
        faces, stood = back.reshape(-1, 3), points[used].astype("f8")
        points = stood.copy()
        for i, p in enumerate(points):      # the grid stands a little outside: back onto the model
            place, _, _, _ = full.tree.find_nearest(V(p), .12)
            if place:
                points[i] = place

        def normals(points):
            n = np.cross(points[faces[:, 1]] - points[faces[:, 0]], points[faces[:, 2]] - points[faces[:, 0]])
            return n / np.maximum(np.linalg.norm(n, axis=1), 1e-12)[:, None]
        before = normals(stood)
        for _ in range(20):                 # but not where that would turn a face over or far round
            turned = (normals(points) * before).sum(1) < .7
            if not turned.any():
                break
            points[faces[turned]] = stood[faces[turned]]
        d.mesh(points, faces, reach=max(.2, error * 1.6), deep=.15 + error)


def lost(full, d):
    """What share of the model, seen from afar from all round, is missing in this level or shows only what lies far
    behind it: holes in roofs, a chimney without its shaft."""
    shapes = [s for s in d.shapes if s["node"] == d.node or d.level == 1]
    shift = np.cumsum([0] + [len(s["points"]) for s in shapes[:-1]])
    tree = BVHTree.FromPolygons(np.concatenate([s["points"] for s in shapes]).tolist(), np.concatenate([s["faces"] + k for s, k in zip(shapes, shift)]).tolist(), all_triangles=True)

    def first(tree, eye, way):          # a face seen from behind is not drawn
        run = 0
        for _ in range(12):
            place, normal, _, far = tree.ray_cast(eye + way * run, way)
            if place is None:
                return None
            run += far + .002
            if normal.dot(way) < 0:
                return run
        return None
    middle, wide = V((full.low + full.high) / 2), float(np.linalg.norm(full.high - full.low)) / 2
    shown = gone = 0
    for height in (.15, .6):
        for k in range(8):
            a = 2 * math.pi * (k + .3) / 8
            back = V((math.cos(a) * math.cos(height), math.sin(a) * math.cos(height), math.sin(height)))
            side = V((-math.sin(a), math.cos(a), 0))
            up = back.cross(side)
            for i in np.linspace(-wide, wide, 60):
                for j in np.linspace(-wide, wide, 60):
                    eye = middle + back * (wide + 1) + side * i + up * j
                    want = first(full.tree, eye, -back)
                    if want is not None:
                        got = first(tree, eye, -back)
                        shown += 1
                        gone += got is None or got > want + max(.25, wide * .06)
    return gone / max(1, shown)


def middle_line(points, tris):
    """The middle line of a long thin part and its size across it, or None if it is no such part.
    Gives (path, wide, high, across)."""
    used, back = np.unique(tris, return_inverse=True)
    p, t = points[used], back.reshape(-1, 3)
    centre = p.mean(0)
    _, _, own = np.linalg.svd(p - centre, full_matrices=False)
    size = np.ptp((p - centre) @ own.T, axis=0)
    if size[2] < 1e-5 or size[0] < 5 * size[2]:
        return None
    # the way along the surface from one end
    key, same = np.unique(np.round(p * 2e4).astype("i8"), axis=0, return_inverse=True)
    same = same.reshape(-1)
    spot = np.zeros((len(key), 3))
    spot[same] = p
    near = [[] for _ in key]
    for a, b, c in same[t]:
        for i, j in ((a, b), (b, c), (c, a)):
            long = float(np.linalg.norm(spot[i] - spot[j]))
            near[i].append((j, long))
            near[j].append((i, long))

    def walk(start):
        far, heap = np.full(len(key), np.inf), [(0.0, int(start))]
        far[start] = 0
        while heap:
            d, i = heapq.heappop(heap)
            if d > far[i]:
                continue
            for j, long in near[i]:
                if d + long < far[j]:
                    far[j] = d + long
                    heapq.heappush(heap, (d + long, j))
        return far
    first = walk(np.argmax((spot - centre) @ own[0]))
    if not np.isfinite(first).all():        # several shells: only a straight bar can be told
        first = (spot - centre) @ own[0]
        first = first - first.min()
        if size[1] > .2 * size[0]:
            return None
    else:
        first = walk(np.argmax(first))
    whole = first.max()
    if whole < 6 * size[2]:
        return None
    # points spread evenly over the surface tell the middle, corners alone do not
    a, b, c = spot[same[t[:, 0]]], spot[same[t[:, 1]]], spot[same[t[:, 2]]]
    area = np.linalg.norm(np.cross(b - a, c - a), axis=1)
    count = max(3, min(24, int(whole / max(size[2] * 1.5, .05))))
    dice = np.random.default_rng(1)
    pick = dice.choice(len(t), 260 * count, p=area / area.sum())
    u, v = dice.random((2, len(pick), 1))
    u, v = np.where(u + v > 1, 1 - u, u), np.where(u + v > 1, 1 - v, v)
    some = a[pick] * (1 - u - v) + b[pick] * u + c[pick] * v
    d = first[same[t[pick]]]
    way = d[:, :1] * (1 - u - v) + d[:, 1:2] * u + d[:, 2:] * v
    bin_ = np.minimum((way[:, 0] / whole * count).astype(int), count - 1)
    across = own[2]
    path, wide, high = [], [], []
    for k in range(count):
        q = some[bin_ == k]
        if len(q) < 8:
            return None
        path.append((q.max(0) + q.min(0)) / 2 if count < 4 else q.mean(0))
    path = np.array(path)
    for k in range(count):
        q = some[bin_ == k] - path[k]
        line = path[min(k + 1, count - 1)] - path[max(k - 1, 0)]
        line /= np.linalg.norm(line)
        n = np.cross(line, across)
        x, y = q @ across, q @ (n / max(np.linalg.norm(n), 1e-6))
        wide.append(np.ptp(np.percentile(x, (4, 96))))
        high.append(np.ptp(np.percentile(y, (4, 96))))
        path[k] += across * (np.percentile(x, 4) + np.percentile(x, 96)) / 2
    wide, high = np.array(wide), np.array(high)
    if max(np.median(wide), np.median(high)) > whole * .2 or high.max() > 3.2 * np.median(high) + .01 or wide.max() > 3.2 * np.median(wide) + .01:
        return None
    # out to the true ends
    for end, to in ((0, 1), (-1, -2)):
        line = path[end] - path[to]
        line /= np.linalg.norm(line)
        mine = some[bin_ == (0 if end == 0 else count - 1)]
        path[end] += line * max(0, ((mine - path[end]) @ line).max())
    return path, wide, high, across


def straighter(path, by):
    """The fewest points of a path that keep it within `by`."""
    keep, todo = {0, len(path) - 1}, [(0, len(path) - 1)]
    while todo:
        a, b = todo.pop()
        if b - a < 2:
            continue
        line = path[b] - path[a]
        line = line / max(np.linalg.norm(line), 1e-9)
        off = path[a + 1:b] - path[a]
        far = np.linalg.norm(off - np.outer(off @ line, line), axis=1)
        if far.max() > by:
            k = a + 1 + int(far.argmax())
            keep.add(k)
            todo += [(a, k), (k, b)]
    return sorted(keep)


def rows(parts, picked):
    """Groups of equal bars that run the same way: {part: (place in its row, count)}."""
    found = {}
    for i in picked:
        bar = parts[i]["bar"]
        if not bar or len(bar[0]) < 2:
            continue
        line = bar[0][-1] - bar[0][0]
        long = np.linalg.norm(line)
        line = np.abs(line / long)
        thick = max(np.median(bar[1]), np.median(bar[2]))
        if thick > .035:
            continue
        found.setdefault((parts[i]["node"], parts[i]["surface"], round(long / .12), round(thick / .008), *np.round(line * 2.5).astype(int)), []).append(i)
    return found


def by_themselves(full, d, seen, budget, thin, bend, own):
    """Adds parts that stand clear of the masses to the drawing d, the most telling ones first."""
    tree = None
    masses = [s for s in d.shapes if s["node"] == d.node]
    if masses:
        points = np.concatenate([s["points"] for s in masses])
        shift = np.cumsum([0] + [len(s["points"]) for s in masses[:-1]])
        tree = BVHTree.FromPolygons(points.tolist(), np.concatenate([s["faces"] + k for s, k in zip(masses, shift)]).tolist(), all_triangles=True)
    dice, picked = np.random.default_rng(3), []
    for i, part in enumerate(full.parts):
        if seen[i] < 2e-4 or (part["node"] in own) != (d.node != "") or (d.node and part["node"] != d.node):
            continue
        if tree:
            some = full.points[np.unique(part["tris"])]
            for p in some[dice.permutation(len(some))[:50]]:
                place, normal, _, far = tree.find_nearest(V(p))
                if far > .075 and (V(p) - place).dot(normal) > 0:
                    break
            else:
                continue
        if "bar" not in part:
            part["bar"] = middle_line(full.points, part["tris"])
        picked.append(i)
    wider, gone = {}, set()
    if thin > 1:
        for group in rows(full.parts, picked).values():
            if len(group) < 5:
                continue
            place = np.array([full.parts[i]["bar"][0].mean(0) for i in group])
            _, _, way = np.linalg.svd(place - place.mean(0), full_matrices=False)
            turn = np.arctan2(*((place - place.mean(0)) @ way[:2].T).T) if np.ptp((place - place.mean(0)) @ way[1]) > .5 else (place - place.mean(0)) @ way[0]
            for k, q in enumerate(np.argsort(turn)):
                if k % thin == thin // 2:
                    wider[group[q]] = thin
                else:
                    gone.add(group[q])
    choice = []
    for i in picked:
        if i in gone:
            continue
        part, bar = full.parts[i], full.parts[i]["bar"]
        if bar:
            keep = straighter(np.column_stack([bar[0], bar[1] * .7, bar[2] * .7]), bend)
            size = max(np.median(bar[1]), np.median(bar[2]))
            sides = 4 if size > (.03 if d.level == 1 else .14) else 3
            choice.append((seen[i] * wider.get(i, 1), (len(keep) - 1) * sides * 2, i, (keep, sides)))
        else:
            tris = part["tris"]
            size = np.sort(np.linalg.svd((q := full.points[np.unique(tris)]) - q.mean(0), full_matrices=False)[1] / math.sqrt(len(q)) * 3.4)
            index, back = np.unique(np.round(full.points[tris].reshape(-1, 3) * 2e4).astype("i8"), axis=0, return_inverse=True)
            spot = (index / 2e4).astype("f4")
            error = float(np.clip(size[0] * .4, bend * .4, bend * 2))
            for _ in range(4):              # coarser, if it would cost more than it shows
                out = np.zeros(back.size, "u4")
                got = meshoptimizer.simplify(out, np.ascontiguousarray(back.reshape(-1).astype("u4")), np.ascontiguousarray(spot), target_index_count=0, target_error=error,
                                             options=meshoptimizer.SIMPLIFY_ERROR_ABSOLUTE)
                if got // 3 <= max(12, seen[i] * (4500 if d.level == 1 else 1200)):
                    break
                error *= 1.5
            if got >= 6:
                choice.append((seen[i], got // 3, i, (spot, out[:got].reshape(-1, 3).astype("i4"))))
    left = budget
    for value, cost, i, how in sorted(choice, key=lambda c: -c[0] / (c[1] + 3)):
        if cost > left:
            continue
        left -= cost
        part = full.parts[i]
        if part["bar"]:
            (keep, sides), (path, wide, high, across), k = how, part["bar"], wider.get(i, 1)
            line, w, h = path[keep], np.maximum(wide[keep], .004), np.maximum(high[keep], .004)
            # wider in both directions, so that it covers as much from every side
            d.bar(line, w * k, h * k, across, sides, reach=.02, bake=(line, w, h) if k > 1 else None)
        else:
            d.mesh(*how, reach=.02)
    return budget - left


# ------------------------------------------------------------------------------------------------ pictures

def placed_charts(shapes):
    """Gives every chart its place in the picture: long flat rectangles on shelves. Sets shape["uv"]. The picture gets
    twice as wide if a metre of level 1 would have fewer than 20 pixels."""
    global SIZE
    charts = []
    for shape in shapes:
        shape["uv"] = np.zeros((len(shape["faces"]), 3, 2))
        for chart in shape["charts"]:
            faces = np.array([f for f, _ in chart])
            uv = np.array([c for _, c in chart], "f8")
            low, high = uv.reshape(-1, 2).min(0), uv.reshape(-1, 2).max(0)
            size = np.maximum(high - low, 1e-6)
            uv = (uv - low) / size
            if size[0] < size[1]:           # lie down, without mirroring
                uv, size = np.stack([uv[..., 1], 1 - uv[..., 0]], -1), size[::-1]
            charts.append((shape, faces, uv, size * FINE[shape["level"]] * shape["fine"]))
    sizes, best = np.array([c[3] for c in charts]), None
    for pad in (5, 3, 2):                   # closer together if there are too many
        if best:
            break
        low, high = 1.0, 900.0
        for _ in range(18):
            scale = (low + high) / 2
            pixels = np.ceil(np.clip(sizes * scale, (6, 3), SIZE - 2 * pad)).astype(int) + 1
            x, y, shelf, places = pad, pad, 0, np.zeros((len(charts), 2), int)
            for k in np.lexsort((-pixels[:, 0], -pixels[:, 1])):
                w, h = pixels[k]
                if x + w + pad > SIZE:
                    x, y, shelf = pad, y + shelf + pad, 0
                shelf = max(shelf, h)
                places[k] = x, y
                x += w + pad
            if y + shelf + pad <= SIZE:
                low, best = scale, (pixels, places)
            else:
                high = scale
    if SIZE < 2048 and (not best or low < 20):
        SIZE *= 2
        return placed_charts(shapes)
    if not best:
        raise SystemExit(f"{len(charts)} pieces do not fit in a picture of {SIZE}")
    pixels, places = best
    for (shape, faces, uv, _), size, place in zip(charts, pixels, places):
        shape["uv"][faces] = (place + .5 + uv * (size - 1)) / SIZE
    print(f"pictures: {len(charts)} pieces, {low:.0f} pixels a metre in level 1")


def mesh_of(name, shapes, which="points", back=None):
    """One mesh of these shapes, its corners sharp where they should be."""
    points = np.concatenate([s[which] for s in shapes])
    if back is not None:
        turn = np.array(back)
        points = points @ turn[:3, :3].T + turn[:3, 3]
    shift = np.cumsum([0] + [len(s["points"]) for s in shapes[:-1]])
    faces = np.concatenate([s["faces"] + k for s, k in zip(shapes, shift)])
    mesh = bpy.data.meshes.new(name)
    mesh.vertices.add(len(points))
    mesh.vertices.foreach_set("co", points.astype("f4").ravel())
    mesh.loops.add(len(faces) * 3)
    mesh.loops.foreach_set("vertex_index", faces.astype("i4").ravel())
    mesh.polygons.add(len(faces))
    mesh.polygons.foreach_set("loop_start", np.arange(0, len(faces) * 3, 3, dtype="i4"))
    mesh.uv_layers.new(name="UVMap").data.foreach_set("uv", np.concatenate([s["uv"] for s in shapes]).astype("f4").ravel())
    mesh.update(calc_edges=True)
    mesh.shade_smooth()
    mesh.set_sharp_from_angle(angle=math.radians(46))
    thing = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(thing)
    return thing


def shining(kind):
    """Shows one property of every surface as light, so that Cycles can bake it without noise."""
    for material in bpy.data.materials:
        if not material.node_tree or material.name.startswith(("hearth_far", "far ")):
            continue
        tree = material.node_tree
        nodes, links = tree.nodes, tree.links
        bsdf = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
        out = next(n for n in nodes if n.type == "OUTPUT_MATERIAL")
        light = nodes.get("far light") or nodes.new("ShaderNodeEmission")
        light.name = "far light"

        def give(slot, to):
            if bsdf.inputs[slot].is_linked:
                links.new(bsdf.inputs[slot].links[0].from_socket, to)
            else:
                value = bsdf.inputs[slot].default_value
                for link in list(to.links):
                    links.remove(link)
                to.default_value = value if hasattr(value, "__len__") or not hasattr(to.default_value, "__len__") else (value,) * 3 + (1,)
        for link in list(light.inputs[0].links):
            links.remove(link)
        light.inputs[1].default_value = 1
        if kind == "normal":
            links.new(bsdf.outputs[0], out.inputs[0])
            continue
        links.new(light.outputs[0], out.inputs[0])
        if kind == "colour":
            give("Base Color", light.inputs[0])
        elif kind == "glow":
            light.inputs[1].default_value = bsdf.inputs["Emission Strength"].default_value / GLOW
            give("Emission Color", light.inputs[0])
        elif kind == "place":
            place = nodes.get("far place") or nodes.new("ShaderNodeNewGeometry")
            place.name = "far place"
            links.new(place.outputs["Position"], light.inputs[0])
        elif kind == "orm":
            three = nodes.get("far three") or nodes.new("ShaderNodeCombineColor")
            three.name = "far three"
            give("Roughness", three.inputs[1])
            give("Metallic", three.inputs[2])
            shade = nodes.get("far shade") or nodes.new("ShaderNodeSeparateColor")
            shade.name = "far shade"
            masks = nodes.get("far masks") or nodes.new("ShaderNodeAttribute")
            masks.name, masks.attribute_name = "far masks", "masks"
            links.new(masks.outputs["Color"], shade.inputs[0])
            links.new(shade.outputs[1], three.inputs[0])            # 0 open to 1 shut, turned round later
            links.new(three.outputs[0], light.inputs[0])


def bake(full, shapes):
    """The four pictures as arrays, first row at the bottom."""
    scene = bpy.context.scene
    known = json.loads((make.SURFACES / "materials.json").read_text("utf-8"))
    for thing in full.things:
        for material in thing.data.materials:
            if not material.node_tree or not material.node_tree.nodes.get("far light"):
                name = material.name.split(".")[0]
                make.surface(material, name, known.get(name, {}).get("metres", 1.0))
    # All in one, for the search along each ray goes through the things one after the other.
    copies, up = [], apart(full)
    shapes = [s | {"bake": s["bake"] + (0, 0, up[s["node"]])} if s["node"] in up else s for s in shapes]
    for thing in full.things:
        other = thing.copy()
        other.matrix_world = Matrix.Translation((0, 0, up.get(node_of(thing), 0))) @ thing.matrix_world
        other.data = thing.data.copy()
        scene.collection.objects.link(other)
        thing.hide_render = True
        copies.append(other)
    with bpy.context.temp_override(active_object=copies[0], object=copies[0], selected_objects=copies, selected_editable_objects=copies):
        bpy.ops.object.join()
    whole = copies[0]
    target = mesh_of("far target", shapes, "bake")
    material = bpy.data.materials.new("far target")
    material.use_nodes = True
    image = bpy.data.images.new("far", SIZE, SIZE, alpha=True, float_buffer=True)
    image.colorspace_settings.name = "Non-Color"
    node = material.node_tree.nodes.new("ShaderNodeTexImage")
    node.image = image
    material.node_tree.nodes.active = node
    target.data.materials.append(material)
    # The rays start on a second skin a little further out, how far differs from shape to shape.
    cage = target.copy()
    cage.data = target.data.copy()
    scene.collection.objects.link(cage)
    count = len(target.data.vertices)
    co, no = np.empty(count * 3, "f4"), np.empty(count * 3, "f4")
    target.data.vertices.foreach_get("co", co)
    target.data.vertices.foreach_get("normal", no)
    reach = np.repeat([s["reach"] for s in shapes], [len(s["points"]) for s in shapes])[:, None]
    cage.data.vertices.foreach_set("co", (co.reshape(-1, 3) + no.reshape(-1, 3) * reach).astype("f4").ravel())
    scene.render.engine, scene.cycles.device = "CYCLES", "CPU"
    scene.cycles.use_denoising, scene.cycles.use_adaptive_sampling = False, False
    scene.render.use_persistent_data = True
    for other in bpy.context.view_layer.objects:
        other.select_set(other in (whole, target))
    bpy.context.view_layer.objects.active = target
    out = {}
    for kind in ("place", "colour", "orm", "glow", "normal"):
        shining(kind)
        start = time.time()
        scene.cycles.samples = 1 if kind == "place" else 6
        image.pixels.foreach_set(np.zeros(SIZE * SIZE * 4, "f4"))
        bpy.ops.object.bake(type="NORMAL" if kind == "normal" else "EMIT", use_selected_to_active=True, use_cage=True, cage_object=cage.name,
                            margin=0, use_clear=False, normal_space="TANGENT")
        got = np.empty(SIZE * SIZE * 4, "f4")
        image.pixels.foreach_get(got)
        out[kind] = got.reshape(SIZE, SIZE, 4).copy()
        print(f"pictures: {kind} {time.time() - start:.0f} s", flush=True)
    # A ray that went past its part and hit something far behind it does not count.
    want, deep = np.zeros((SIZE, SIZE, 3), "f4"), np.zeros((SIZE, SIZE), "f4")
    for shape in shapes:
        for corners, uv in zip(shape["bake"][shape["faces"]], shape["uv"] * SIZE - .5):
            a, b = np.floor(uv.min(0)).astype(int), np.ceil(uv.max(0)).astype(int) + 1
            x, y = np.meshgrid(np.arange(a[0], b[0]), np.arange(a[1], b[1]))
            e1, e2 = uv[1] - uv[0], uv[2] - uv[0]
            under = e1[0] * e2[1] - e1[1] * e2[0]
            if abs(under) < 1e-9:
                continue
            px, py = x - uv[0][0], y - uv[0][1]
            v, w = (px * e2[1] - py * e2[0]) / under, (e1[0] * py - e1[1] * px) / under
            inside = (v > -.02) & (w > -.02) & (v + w < 1.02)
            spot = corners[0] + v[inside][:, None] * (corners[1] - corners[0]) + w[inside][:, None] * (corners[2] - corners[0])
            want[y[inside], x[inside]] = spot
            deep[y[inside], x[inside]] = shape["deep"]
    off = np.linalg.norm(out["place"][..., :3] - want, axis=-1)
    good = (out["place"][..., 3] > .5) & (deep > 0) & (off < deep)
    print(f"pictures: {(deep > 0).mean():.0%} used, {good.sum() / max(1, (deep > 0).sum()):.0%} of that hit")
    for thing in (target, cage, whole):
        bpy.data.objects.remove(thing)
    out["good"] = good
    return out


def spread(picture, good):
    """Fills what is empty from its surroundings, so that nothing foreign shines in when the picture is drawn small."""
    sums, weights = [picture * good[..., None]], [good.astype("f4")]
    while sums[-1].shape[0] > 1:
        s, w = sums[-1], weights[-1]
        sums.append(s[::2, ::2] + s[1::2, ::2] + s[::2, 1::2] + s[1::2, 1::2])
        weights.append(w[::2, ::2] + w[1::2, ::2] + w[::2, 1::2] + w[1::2, 1::2])
        high = np.maximum(weights[-1], 1)
        sums[-1], weights[-1] = sums[-1] / high[..., None], weights[-1] / high
    whole = sums[-1] / max(weights[-1].item(), 1e-6)
    for s, w in zip(sums[-2::-1], weights[-2::-1]):
        whole = whole.repeat(2, 0).repeat(2, 1)
        whole = np.where(w[..., None] > 0, s / np.maximum(w, 1e-6)[..., None], whole)
    return whole


def save(out, folder, name):
    good = out["good"]
    colour, orm, glow, normal = (spread(out[k][..., :3], good) for k in ("colour", "orm", "glow", "normal"))
    normal[normal[..., 2] < .72] = .5, .5, 1    # more than about 64 degrees off its face: would be black, so plain
    orm = np.stack([1 - np.clip(orm[..., 0], 0, 1) * .8, orm[..., 1], orm[..., 2]], -1)

    def srgb(c):
        c = np.clip(c, 0, 1)
        return np.where(c <= .0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - .055)
    for end, data in (("colour", srgb(colour)), ("normal", normal), ("orm", orm), ("glow", srgb(glow))):
        image = bpy.data.images.new("out", SIZE, SIZE, alpha=False)
        image.colorspace_settings.name = "Non-Color"
        image.pixels.foreach_set(np.concatenate([np.clip(data, 0, 1), np.ones((SIZE, SIZE, 1))], -1).astype("f4").ravel())
        image.filepath_raw, image.file_format = str(folder / f"{name}_{end}.png"), "PNG"
        image.save()
        bpy.data.images.remove(image)


# ------------------------------------------------------------------------------------------------ level 0

def only(thing, keep):
    """A copy of a thing with only those faces."""
    other = thing.copy()
    other.data = thing.data.copy()
    shape = bmesh.new()
    shape.from_mesh(other.data)
    shape.faces.ensure_lookup_table()
    bmesh.ops.delete(shape, geom=[shape.faces[i] for i in np.nonzero(~keep)[0]], context="FACES")
    shape.to_mesh(other.data)
    shape.free()
    return other


def near(full, seen, area_of, shapes):
    """Level 0: every part with as many triangles as its place deserves. Equal parts of what moves count alike: a link
    that is hidden now comes into sight as soon as the chain runs."""
    out, alike, seen = [], {}, seen.copy()
    for i, p in enumerate(full.parts):
        if p["node"]:
            alike.setdefault((p["node"].rstrip("0123456789"), p["surface"], len(p["tris"])), []).append(i)
    for equal in alike.values():
        seen[equal] = seen[equal].max()
    for thing in full.things:
        mine = [(i, p) for i, p in enumerate(full.parts) if p["thing"] is thing]
        allowed = {p["piece"]: shapes.near(area_of[thing], p["node"], p["low"], p["high"], seen[i]) for i, p in mine}
        mesh = thing.data
        piece, start = np.empty(len(mesh.loops) * 2, "f4"), np.empty(len(mesh.polygons), "i4")
        mesh.uv_layers["piece"].data.foreach_get("uv", piece)
        mesh.polygons.foreach_get("loop_start", start)
        number = np.round(piece[::2][start].astype("f8") * 2 ** 22).astype("i8")
        names, back = np.unique(number, return_inverse=True)
        error = np.array([allowed.get(n) or 0 for n in names])[back]
        made = []
        for e in np.unique(error[error > 0]):
            some = only(thing, error == e)
            # HIDDEN: what counts as never seen. Above 1 nothing does: for what is walked under and into.
            new = levels.lighter(some, float(e), hidden=getattr(shapes, "HIDDEN", .97), keep=make.GLOW)
            if new:
                bpy.context.scene.collection.objects.link(new)
                make.even(new)
                made.append(new)
            bpy.data.objects.remove(some)
        if made:
            with bpy.context.temp_override(active_object=made[0], object=made[0], selected_objects=made, selected_editable_objects=made):
                bpy.ops.object.join()
            made[0]["was"] = node_of(thing)
            out.append(made[0])
    still = [t for t in out if not t["was"]]
    if len(still) > 1:
        with bpy.context.temp_override(active_object=still[0], object=still[0], selected_objects=still, selected_editable_objects=still):
            bpy.ops.object.join()
    return still[:1] + [t for t in out if t not in still and t["was"]] if len(still) > 1 else out


def as_job(things):
    """Surfaces, places in the scans and corner colours as make.py's job writes them. Gives the surfaces in use."""
    known, used, one = json.loads((make.SURFACES / "materials.json").read_text("utf-8")), set(), {}
    done = set()
    for thing in things:
        mesh = thing.data
        if mesh in done:                    # equal parts may share one mesh
            continue
        done.add(mesh)
        names = [m.name.split(".")[0] for m in mesh.materials]
        used |= set(names)
        for slot, name in enumerate(names):
            final = make.MELT.get(name, (name,))[0]
            if final not in one:
                one[final] = bpy.data.materials.new("final " + final)
                one[final].use_nodes = True
            mesh.materials[slot] = one[final]
        metres = np.array([known.get(n, {}).get("metres", .5) for n in names])
        of = np.empty(len(mesh.polygons), "i4")
        mesh.polygons.foreach_get("material_index", of)
        places, piece, masks = np.empty(len(mesh.loops) * 2, "f4"), np.empty(len(mesh.loops) * 2, "f4"), np.empty(len(mesh.loops) * 4, "f4")
        mesh.uv_layers["UVMap"].data.foreach_get("uv", places)
        mesh.uv_layers["piece"].data.foreach_get("uv", piece)
        mesh.color_attributes["masks"].data.foreach_get("color", masks)
        mesh.uv_layers["UVMap"].data.foreach_set("uv", (places.reshape(-1, 2) / np.repeat(metres[of], 3)[:, None]).astype("f4").ravel())
        masks = masks.reshape(-1, 4)
        masks[:, 1], masks[:, 3] = 1 - masks[:, 1], piece[::2]
        mesh.color_attributes["masks"].data.foreach_set("color", masks.ravel())
        mesh.color_attributes.active_color = mesh.color_attributes["masks"]
        mesh.uv_layers.remove(mesh.uv_layers["piece"])
    return used, one


# ------------------------------------------------------------------------------------------------ all of it

def far(out, areas, name, folder, surfaces):
    begin = time.time()

    def told(what):
        print(f"{time.time() - begin:5.0f} s  {what}", flush=True)
    global SIZE
    machine = areas[0].split("/")[0]
    shapes_of = importlib.import_module(machine + ".far_shapes")
    shapes_of = getattr(shapes_of, name.upper(), shapes_of)
    SIZE = getattr(shapes_of, "SIZE", SIZE)
    grid = getattr(shapes_of, "GRID", 1)
    things = make.fetch(out, areas)
    area_of, k = {}, 0
    for area in areas:                  # fetch gives them area by area
        with bpy.data.libraries.load(str(out / (area.replace("/", "-") + ".blend"))) as (source, _):
            for thing in things[k:k + len(source.objects)]:
                area_of[thing] = area.split("/")[-1]
            k += len(source.objects)
    marks = [t for t in things if t.type != "MESH"]
    states = next((t["states"].split() for t in things if "states" in t), [])     # the part that names them may show nothing
    full = Full(things)
    afar = seen_by_state(full, .03 * grid, (.12, .6), 12)
    close = seen_by_state(full, .014 * grid, (.9, 1.7, 3.2, 5.2), 14, near=True)
    told(f"{len(full.parts)} parts, {len(full.tris)} triangles")

    drawings, skin = {}, None
    for level, (draw, budget, thin, bend) in shapes_of.LEVELS.items():
        found = []
        for skinned in (False, True):
            d = Draw(level)
            if draw:
                draw(d)
            elif skinned or level == 3:
                skin = skin or masses(full)
                add_masses(full, d, skin, budget if level == 3 else budget * .6)
                if not d.shapes:            # a thin thing without masses, for the horizon
                    d.box(tuple(full.low), tuple(full.high), "d", reach=.3, deep=1.0) if level == 3 else None
            if budget and level < 3:
                told(f"level {level}: {d.count()} triangles before the parts by themselves")
                own = shapes_of.OWN if level == 1 else getattr(shapes_of, "OWN_2", {})
                if own:
                    for node, most in own.items():
                        d.node = node
                        if most > 0:
                            by_themselves(full, d, afar, most - d.count(node), 1, bend, own)
                        elif most < 0:      # a simple outline round the whole node
                            used = np.unique(np.concatenate([p["tris"] for p in full.parts if p["node"] in (node, *shapes_of.INSIDE.get(node, ()))]))
                            hull(d, full.points[used], -most)
                    d.node = ""
                by_themselves(full, d, afar, budget - d.count(), thin, bend, own)
            if draw or level == 3:
                break
            found.append((lost(full, d), skinned, d))
            if found[-1][0] <= GAPS[level]:
                break
        share, _, d = min(found, default=(0, False, d))     # thin wires do better without a skin
        drawings[level] = d
        told(f"level {level}: {d.count()} triangles")
        if found and share > HOLES[level]:
            raise SystemExit(f"level {level} misses {share:.0%} of what level 0 shows, at most {HOLES[level]:.0%} is allowed")
    shapes = [s for d in drawings.values() for s in d.shapes]
    placed_charts(shapes)
    folder.mkdir(parents=True, exist_ok=True)
    start = time.time()
    save(bake(full, shapes), folder, f"{name}_far")
    told(f"baked in {time.time() - start:.0f} s")

    zero = near(full, close + afar * .3, area_of, shapes_of)
    for thing in full.things:
        thing.name = "full"
    for thing in zero:
        thing.name = thing["was"] or "body"
        del thing["was"]
    run = moves.Moves(machine, zero, film=False)
    run.rest()
    extras = moves.for_game({t.name: (row, dict(t.items())) for t, row in run.rows.items()}, folder / f"{name}_moves")
    for thing in zero:                  # what waits for the game: a lid, the hand of a scale
        does = dict(thing.items())
        if "motion" in does and "axis" in does and thing.name not in extras:
            axis = does["axis"]
            way = {"x": (1, 0, 0), "y": (0, 0, -1), "z": (0, 1, 0)}[axis] if isinstance(axis, str) else (axis[0], axis[2], -axis[1])
            # of a node that stands upright, the script's z; a turned one has its own directions
            if "rise" in does and does["motion"] == "level" and thing.matrix_world.to_3x3().col[2].z > .99 and abs(way[1]) < .99:
                raise ValueError(f"{thing.name}: the axis is in the directions of the script, and this level moves sideways")
            extras[thing.name] = does | {"axis": [float(v) for v in way]}
    for thing in zero:                  # in which states a part is there, whether it moves or not
        does = dict(thing.items())
        kept = {k: does[k] for k in ("state", "states", "runs", "once") if k in does}
        if kept:
            extras[thing.name] = kept | extras.get(thing.name, {})
    told(f"level 0: {sum(len(t.data.polygons) for t in zero)} triangles")
    places = {t.name: t.matrix_world.copy() for t in zero}
    used, one = as_job(zero)
    for thing in full.things:
        bpy.data.objects.remove(thing)
    for mesh in [m for m in bpy.data.meshes if not m.users]:
        bpy.data.meshes.remove(mesh)
    for material in list(bpy.data.materials):
        if not material.name.startswith("final "):
            bpy.data.materials.remove(material)
    for final, material in one.items():
        material.name = final
    plain = bpy.data.materials.new(f"{name}_far")
    plain.use_nodes = True
    roots = []
    for level in range(4):
        root = bpy.data.objects.new(f"{name}_lod{level}", None)
        bpy.context.scene.collection.objects.link(root)
        roots.append(root)
    if states:                          # all states of the machine, the usual one first
        roots[0]["states"] = " ".join(states)
    for thing in zero:
        thing.data.name = thing.name
        for key in list(thing.keys()):
            del thing[key]
        for key, value in extras.get(thing.name, {}).items():
            thing[key] = value
        thing.parent = roots[0]
    for thing in marks:                                     # these stand beside the levels, not in one
        final = shapes_of.MARKS.get(thing.name)
        if final:
            thing.name = final
        else:
            bpy.data.objects.remove(thing)
    for mark, (place, does) in shapes_of.POINTS.items():
        empty = bpy.data.objects.new(mark, None)
        bpy.context.scene.collection.objects.link(empty)
        empty.location = place
        for key, value in does.items():
            empty[key] = value
    for level, d in drawings.items():
        for node in dict.fromkeys(s["node"] for s in d.shapes):
            place = places.get(node, Matrix())
            thing = mesh_of(f"{node or 'body'}_lod{level}", [s for s in d.shapes if s["node"] == node], back=place.inverted())
            thing.data.materials.append(plain)
            thing.matrix_world = place
            for key, value in extras.get(node, {}).items():
                thing[key] = value
            thing.parent = roots[level]
    if hasattr(shapes_of, "LIQUID"):                        # its colour comes from the game, so it can't be in the picture
        for level in drawings:
            shown = shapes_of.LIQUID(level)
            if shown:
                mesh = bpy.data.meshes.new(f"liquid_lod{level}")
                mesh.from_pydata([p for one_ in shown for p in one_], [], [f for k in range(len(shown)) for f in ((4 * k, 4 * k + 1, 4 * k + 2), (4 * k, 4 * k + 2, 4 * k + 3))])
                mesh.uv_layers.new(name="UVMap")
                mesh.materials.append(one["liquid"])
                thing = bpy.data.objects.new(mesh.name, mesh)
                bpy.context.scene.collection.objects.link(thing)
                thing.parent = roots[level]
    bpy.ops.export_scene.gltf(filepath=str(folder / f"{name}.glb"), export_format="GLB", export_yup=True, export_extras=True, export_tangents=True, export_vertex_color="ACTIVE",
                              export_all_vertex_colors=False, export_active_vertex_color_when_no_material=True, export_animations=False)
    if surfaces:
        for surface in used - make.GLOW.keys() - {"liquid"}:
            for end in ("colour", "normal", "orm"):
                shutil.copyfile(make.SURFACES / f"{surface}_{end}.png", folder / f"{surface}_{end}.png")
        file = folder / "layers.json"                       # a folder may hold several models
        layers = json.loads(file.read_text("utf-8")) if file.exists() else {}
        known = json.loads((HERE / "layers.json").read_text("utf-8"))
        layers |= {k: v for k, v in known.items() if k in used} | {f"{name}_far": {"Vary": 0, "Wear": 0, "Dirt": 0, "Soot": 0, "Damp": 0, "Glow": GLOW}}
        file.write_text(json.dumps(layers, indent=1), "utf-8")
        if used - known.keys() - make.GLOW.keys() - {"liquid"}:
            told(f"not in layers.json, so without wear and dirt: {sorted(used - known.keys() - make.GLOW.keys() - {'liquid'})}")
    told(f"{folder / name}.glb, surfaces {sorted(used)}")


def hull(d, points, most):
    """A convex outline with at most so many triangles."""
    shape = bmesh.new()
    for p in points[np.random.default_rng(5).permutation(len(points))[:4000]]:
        shape.verts.new(p)
    got = bmesh.ops.convex_hull(shape, input=shape.verts)
    bmesh.ops.delete(shape, geom=list({v for v in got["geom_interior"] + got["geom_unused"] if isinstance(v, bmesh.types.BMVert)}), context="VERTS")
    bmesh.ops.triangulate(shape, faces=shape.faces)
    bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
    shape.verts.index_update()
    spot = np.array([v.co[:] for v in shape.verts], "f4")
    index = np.array([[v.index for v in f.verts] for f in shape.faces], "u4").ravel()
    shape.free()
    out = np.zeros(len(index), "u4")
    count = meshoptimizer.simplify(out, index, spot, target_index_count=most * 3, target_error=1.0)
    d.mesh(spot, out[:count].reshape(-1, 3).astype("i4"), reach=.03)


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("out", type=Path)
    ask.add_argument("areas", nargs="+")
    ask.add_argument("--name", required=True)
    ask.add_argument("--to", type=Path, required=True)
    ask.add_argument("--surfaces", action="store_true", help="also copy the pictures that level 0 needs")
    a = ask.parse_args()
    far(a.out, a.areas, a.name, a.to, a.surfaces)


if __name__ == "__main__":
    main()
