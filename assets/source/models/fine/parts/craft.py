"""What boats and wagons share: lofted planks of a hull, covers of canvas over a load, coils of rope, and the simple
shapes of all of these for far away."""
import math
from math import pi

import numpy as np
from scipy.interpolate import PchipInterpolator

from kit import *  # noqa: F403
from kit import _state


def solid(surface, rings, ends=True, sharp=50, edge=0):
    """A closed piece through rings of equally many corners, such as a plank bent along a hull. The grain runs from
    ring to ring."""
    n, m = len(rings[0]), len(rings)
    points = [V(p) for ring in rings for p in ring]
    faces = [(i * n + q, i * n + (q + 1) % n, (i + 1) * n + (q + 1) % n, (i + 1) * n + q) for i in range(m - 1) for q in range(n)]
    if ends:
        faces += [tuple(range(n - 1, -1, -1)), tuple(range((m - 1) * n, m * n))]
    mesh = raw(points, faces)
    across = [0]
    for q in range(n):
        across.append(across[-1] + (points[(q + 1) % n] - points[q]).length)
    run = [0]
    for i in range(1, m):
        run.append(run[-1] + (points[i * n] - points[(i - 1) * n]).length)
    layer = mesh.uv_layers.new(name="UVMap")
    du, dv, k = dice().random() * 7, dice().random() * 7, 0
    for i in range(m - 1):
        for q in range(n):
            for u, v in ((q, i), (q + 1, i), (q + 1, i + 1), (q, i + 1)):
                layer.data[k].uv = (across[u] + du, run[v] + dv)
                k += 1
    while k < len(layer.data):
        p = mesh.vertices[mesh.loops[k].vertex_index].co
        layer.data[k].uv = (p.x + du, p.z + dv)
        k += 1
    shape = bmesh.new()
    shape.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
    shape.to_mesh(mesh)
    shape.free()
    thing = finish(mesh, surface, None, edge, uv=False, sharp=sharp)
    thing["coarse"] = True
    return thing


class Hull:
    """A hull from a few ribs (half width at the bottom and at the rail, height of both, place along y)."""

    def __init__(self, ribs, full=.6):
        y = [r[4] for r in ribs]
        self.curves = [PchipInterpolator(y, [r[k] for r in ribs]) for k in range(4)]
        self.low, self.high, self.full = y[0], y[-1], full

    def at(self, y, up, out=0.0, side=1):
        """The place at this share of the height, `out` metres outside the planking's middle."""
        low, wide, keel, rail = (float(c(y)) for c in self.curves)
        return V((side * max(low + (wide - low) * max(up, 0) ** self.full + out, .004), y, keel + (rail - keel) * up))

    def inside(self, y, z):
        """Half width at this height."""
        low, wide, keel, rail = (float(c(y)) for c in self.curves)
        return low + (wide - low) * min(max((z - keel) / (rail - keel), 0), 1) ** self.full

    def stations(self, count, low=None, high=None):
        return [float(v) for v in np.linspace(self.low if low is None else low, self.high if high is None else high, count)]

    def strakes(self, boards, thick, stations, surfaces=("oak",)):
        """Planks that overlap like tiles, each a little over the one below it."""
        for side in (-1, 1):
            for n in range(boards):
                a, b = n / boards - (.05 if n else 0), (n + 1) / boards
                mid = (a + b) / 2
                rings = []
                for y in stations:
                    rings.append([self.at(y, a, thick * 1.1, side), self.at(y, mid, thick * .75, side), self.at(y, b, thick * .5, side),
                                  self.at(y, b, -thick * .5, side), self.at(y, mid, -thick * .25, side), self.at(y, a, thick * .1, side)])
                solid(surfaces[n % len(surfaces)], rings, sharp=40)

    def bottom(self, planks, thick, stations, surface="oak_dark"):
        for i in range(planks):
            a, b = -1 + 2 * i / planks, -1 + 2 * (i + 1) / planks
            rings = []
            for y in stations:
                low, keel = float(self.curves[0](y)) + .012, float(self.curves[2](y))
                rings.append([(low * a + .002, y, keel - thick / 2), (low * b - .002, y, keel - thick / 2),
                              (low * b - .002, y, keel + thick / 2), (low * a + .002, y, keel + thick / 2)])
            solid(surface, rings)

    def line(self, up, out, stations, side):
        return [self.at(y, up, out, side) for y in stations]

    def rail(self, surface, wide, high, stations, up=1.0, out=0.0, round_=0):
        for side in (-1, 1):
            sweep(surface, self.line(up, out, stations, side), rect(wide, high), round_=round_, edge=.006)

    def nails(self, up, out, step, radius=.011):
        """Rows of nail heads along a plank."""
        for side in (-1, 1):
            y = self.low + step / 2
            while y < self.high - .1:
                p = self.at(y, up, out, side)
                rivet(p, towards((side, 0, -.15)), radius)
                y += step


def coil(middle, radius, turns=3, thick=.02):
    path = []
    for i in range(turns * 14 + 1):
        a, r = 2 * pi * i / 14, radius * (1 - .12 * i / 14)
        path.append((middle[0] + r * math.cos(a), middle[1] + r * math.sin(a), middle[2] + thick * .9 * i / 14))
    sweep("rope", path, thick, round_=0)


# ------------------------------------------------------------------------------------------------ covers

class Cover:
    """A heavy cloth over a load: highest along the middle, hanging at the sides, with folds and ropes over it."""

    def __init__(self, low, high, hx, y0, y1, hoops=2, taper=1.0):
        self.low, self.high, self.hx, self.y0, self.y1, self.hoops, self.taper = low, high, hx, y0, y1, hoops, taper

    def at(self, u, v, more=0.0, wrinkle=True):
        y = (self.y0 + self.y1) / 2 + v * (self.y1 - self.y0) / 2
        x = u * self.hx * (1 - (1 - self.taper) * max(0, -v))
        round_ = (max(0, 1 - abs(u) ** 2.6) ** .55) * (max(0, 1 - abs(v) ** 7) ** .45)
        sag = 1 - .11 * math.sin(pi * (v + 1) / 2 * self.hoops) ** 2
        z = self.low + (self.high - self.low) * round_ * sag
        if wrinkle and round_ > 0:
            z += .018 * math.sin(11 * u + 5 * v) * math.sin(9 * v - 3 * u) * min(1, round_ * 3)
        return V((x, y, z + more))

    def make(self, nx=24, ny=40, hem=.05):
        def point(i, j):
            u, v = -math.cos(pi * i / nx), -math.cos(pi * j / ny)      # closer together towards the edges
            return self.at(u, v)
        top = [point(i, j) for j in range(ny + 1) for i in range(nx + 1)]
        around = ([(i, 0) for i in range(nx)] + [(nx, j) for j in range(ny)] + [(i, ny) for i in range(nx, 0, -1)]
                  + [(0, j) for j in range(ny, 0, -1)])
        points = list(top)
        under = []
        for i, j in around:
            p = top[j * (nx + 1) + i]
            under.append(len(points))
            points.append(V((p.x, p.y, self.low - hem)))
        faces = [(j * (nx + 1) + i, j * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i)
                 for j in range(ny) for i in range(nx)]
        ring = [j * (nx + 1) + i for i, j in around]
        for k in range(len(ring)):
            l = (k + 1) % len(ring)
            faces.append((ring[l], ring[k], under[k], under[l]))
        mesh = raw(points, faces + [tuple(under[::-1])])
        shape = bmesh.new()
        shape.from_mesh(mesh)
        bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
        # The underside only tells which way is out. It is never seen, and far pictures of the floor would show it.
        shape.faces.ensure_lookup_table()
        bmesh.ops.delete(shape, geom=[shape.faces[-1]], context="FACES_ONLY")
        shape.to_mesh(mesh)
        shape.free()
        thing = finish(mesh, "linen", None, 0, sharp=60)
        thing["coarse"] = True

    def ropes(self, across, thick=.018, along=True):
        for v in across:
            path = [self.at(-math.cos(pi * i / 30), v, thick * .8) for i in range(31)]
            path = [(path[0].x, path[0].y, self.low - .05)] + path + [(path[-1].x, path[-1].y, self.low - .05)]
            sweep("rope", path, thick, round_=0)
        if along:
            sweep("rope", [self.at(0, -math.cos(pi * i / 40), thick * .8) for i in range(41)], thick, round_=0)

    def far(self, d, nx, ny):
        for j in range(ny):
            for i in range(nx):
                p = [self.at(-math.cos(pi * a / nx), -math.cos(pi * b / ny), .012, False) for a, b in ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1))]
                quad(d, p, (0, 0, 1), reach=.2, deep=.45)     # flat faces cut far inside a round cloth
        edge = ([(-math.cos(pi * i / nx), -1) for i in range(nx)] + [(1, -math.cos(pi * j / ny)) for j in range(ny)]
                + [(-math.cos(pi * i / nx), 1) for i in range(nx, 0, -1)] + [(-1, -math.cos(pi * j / ny)) for j in range(ny, 0, -1)])
        for (a, b), (c, e) in zip(edge, edge[1:] + edge[:1]):
            p, q = self.at(a, b, .012, False), self.at(c, e, .012, False)
            out = V(((a + c) / 2, (b + e) / 2, 0))
            quad(d, [V((p.x, p.y, self.low - .05)), V((q.x, q.y, self.low - .05)), q, p], out, reach=.07, deep=.2)


# ------------------------------------------------------------------------------------------------ far away

def quad(d, points, out, **more):
    """A face of a far shape, seen from the side that `out` points to. Corners that fall together are left out."""
    p = [V(c) for c in points]
    p = [c for i, c in enumerate(p) if (c - p[i - 1]).length > 1e-4]
    if len(p) < 3:
        return
    normal = sum(((p[i] - p[0]).cross(p[i + 1] - p[0]) for i in range(1, len(p) - 1)), V())
    if normal.length < 1e-7:
        return
    d.face(*(p if normal.dot(V(out)) > 0 else p[::-1]), **more)


def far_hull(d, hull, stations, ups, thick, floor=None, keel=True, reach=.06, inner=.03):
    """Both sides of a hull, its bottom and, at `floor`, what one stands on."""
    for a, b in zip(stations, stations[1:]):
        for side in (-1, 1):
            for u, w in zip(ups, ups[1:]):
                quad(d, [hull.at(a, u, thick, side), hull.at(b, u, thick, side), hull.at(b, w, thick * .6, side), hull.at(a, w, thick * .6, side)],
                     (side, 0, 0), reach=reach)
                quad(d, [hull.at(a, u, -thick * .5, side), hull.at(b, u, -thick * .5, side), hull.at(b, w, -thick * .6, side), hull.at(a, w, -thick * .6, side)],
                     (-side, 0, .1), reach=inner)
        if keel:
            quad(d, [hull.at(a, 0, thick, -1), hull.at(a, 0, thick, 1), hull.at(b, 0, thick, 1), hull.at(b, 0, thick, -1)], (0, 0, -1), reach=reach)
        if floor is not None:
            p = [V((s * hull.inside(y, floor), y, floor)) for y, s in ((a, -1), (a, 1), (b, 1), (b, -1))]
            quad(d, p, (0, 0, 1), reach=.05, deep=.15)
    for y, way in ((stations[0], -1), (stations[-1], 1)):
        ring = [hull.at(y, u, thick * .6, 1) for u in ups] + [hull.at(y, u, thick * .6, -1) for u in ups[::-1]]
        if hull.at(y, 1, 0, 1).x > .08:
            quad(d, ring, (0, way, 0), reach=reach)
