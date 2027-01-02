#!/usr/bin/env python3
"""Writes content/source/walk.json from the machines' models, so that a body is only stopped
where there is something to see. Run again after a model changes, then build the content:

    python3 tools/content-format/walk_boxes.py FOLDER_OF_GLB_MODELS
    python3 content/source/build.py

Models are glTF: x east, y up, z south, metres. Needs numpy.
"""
import json
import struct
import sys
from pathlib import Path

import numpy as np

CONTENT = Path(__file__).resolve().parents[2] / "content"
MOST = 6  # boxes of one machine: a simple outline, on whose edges nobody catches
BODY = 0.6  # a person's width, metres
BAND = (0.15, 1.85)  # heights at which something stops a walking person
NOTCH = 1.5  # a recess narrower than this is filled, so that nobody catches on an edge
GAIN = 0.15  # less of the floor opened than this isn't worth the boxes


def triangles(path):
    data = path.read_bytes()
    n = struct.unpack_from("<I", data, 12)[0]
    doc, blob = json.loads(data[20 : 20 + n]), data[28 + n :]

    def read(i):
        a = doc["accessors"][i]
        view = doc["bufferViews"][a["bufferView"]]
        start = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        kind = {5121: np.uint8, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}[a["componentType"]]
        size = np.dtype(kind).itemsize * {"SCALAR": 1, "VEC3": 3}[a["type"]]
        stride = view.get("byteStride", size)
        raw = np.frombuffer(blob, np.uint8, stride * (a["count"] - 1) + size, start)
        at = (np.arange(a["count"])[:, None] * stride + np.arange(size)).ravel()
        return np.frombuffer(raw[at].tobytes(), kind).reshape(a["count"], -1)

    found = []

    def walk(i, outer):
        node, own = doc["nodes"][i], np.eye(4)
        if "matrix" in node:
            own = np.array(node["matrix"]).reshape(4, 4).T
        else:
            x, y, z, w = node.get("rotation", [0, 0, 0, 1])
            turn = np.array(
                [
                    [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                    [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                    [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
                ]
            )
            own[:3, :3] = turn * np.array(node.get("scale", [1, 1, 1]))
            own[:3, 3] = node.get("translation", [0, 0, 0])
        at = outer @ own
        if "mesh" in node:
            for part in doc["meshes"][node["mesh"]]["primitives"]:
                points = read(part["attributes"]["POSITION"]).astype(float) @ at[:3, :3].T + at[:3, 3]
                order = read(part["indices"]).ravel() if "indices" in part else np.arange(len(points))
                found.append(points[order].reshape(-1, 3, 3))
        for child in node.get("children", []):
            walk(child, at)

    for root in doc["scenes"][doc.get("scene", 0)]["nodes"]:
        walk(root, np.eye(4))
    return np.vstack(found)


def filled(found, wide, deep, cell):
    """Cells of the floor, x east and z north, above which something is in a walker's way."""
    nx, nz = round(wide / cell), round(deep / cell)
    grid = np.zeros((nx, nz), bool)
    for t in found:
        if t[:, 1].max() < BAND[0] or t[:, 1].min() > BAND[1]:
            continue
        longest = max(np.linalg.norm(t[a] - t[b]) for a, b in ((1, 0), (2, 0), (2, 1)))
        n = int(longest / 0.05) + 2
        u, v = np.meshgrid(np.linspace(0, 1, n), np.linspace(0, 1, n))
        keep = u + v <= 1
        q = t[0] + u[keep][:, None] * (t[1] - t[0]) + v[keep][:, None] * (t[2] - t[0])
        q = q[(q[:, 1] >= BAND[0]) & (q[:, 1] <= BAND[1])]
        x = np.clip(((q[:, 0] + wide / 2) * nx / wide).astype(int), 0, nx - 1)
        z = np.clip(((deep / 2 - q[:, 2]) * nz / deep).astype(int), 0, nz - 1)
        grid[x, z] = True
    return grid


def grown(grid, by):
    new = grid.copy()
    for dx in range(-by, by + 1):
        for dz in range(-by, by + 1):
            new |= np.roll(np.roll(grid, dx, 0), dz, 1)
    return new


def reached(grid, cell):
    """The free cells a person gets to from outside; a hollow nobody reaches stays solid."""
    by = int(np.ceil((BODY / cell - 1) / 2))
    edge = 2 * by + 2
    pad = np.pad(grid, edge)
    centre = ~grown(pad, by)
    seen = np.zeros_like(pad)
    seen[0, 0] = True
    while True:
        more = seen.copy()
        more[1:] |= seen[:-1]
        more[:-1] |= seen[1:]
        more[:, 1:] |= seen[:, :-1]
        more[:, :-1] |= seen[:, 1:]
        more &= centre
        if (more == seen).all():
            break
        seen = more
    return (grown(seen, by) & ~pad)[edge:-edge, edge:-edge]


def closed(grid, cell):
    """`grid` with its narrow recesses filled; never past its own outline."""
    by = int(np.ceil(NOTCH / cell / 2))
    pad = np.pad(grid, 2 * by)
    return (~grown(~grown(pad, by), by))[2 * by : -2 * by, 2 * by : -2 * by] | grid


def rectangles(need):
    """Few rectangles that together are exactly the cells of `need`, the largest first."""
    left, out = need.copy(), []
    nx, nz = need.shape
    while left.any() and len(out) <= MOST:
        sums = np.zeros((nx + 1, nz + 1), int)
        sums[1:, 1:] = left.cumsum(0).cumsum(1)
        best = (0,)
        for x0 in range(nx):
            run = np.ones(nz, bool)
            for x1 in range(x0 + 1, nx + 1):
                run &= need[x1 - 1]
                z = 0
                while z < nz:
                    if not run[z]:
                        z += 1
                        continue
                    end = z
                    while end < nz and run[end]:
                        end += 1
                    new = sums[x1, end] - sums[x0, end] - sums[x1, z] + sums[x0, z]
                    if new > best[0]:
                        best = (new, x0, x1, z, end)
                    z = end
        _, a, b, c, d = best
        left[a:b, c:d] = False
        out.append((a, b, c, d))
    return out


def boxes(found, size):
    wide, high, deep = (v / 100 for v in size)
    for cell in (1.0, 1.5):
        grid = filled(found, wide, deep, cell)
        open_ = reached(grid, cell)
        solid = closed(~open_, cell)
        some = rectangles(solid)
        if solid.mean() > 1 - GAIN or len(some) > MOST:
            continue
        nx, nz = grid.shape

        def x(i):
            return -(size[0] // 2) + round(i * size[0] / nx)

        def z(i):
            return -(size[2] // 2) + round(i * size[2] / nz)

        return [{"from": [x(a), 0, z(c)], "to": [x(b), size[1], z(d)]} for a, b, c, d in sorted(some)]
    return None


def main(folder):
    walk = {}
    for file in sorted((CONTENT / "data/machines").glob("*.json")):
        for machine in json.loads(file.read_text()):
            model = Path(folder) / f"{machine['id']}.glb"
            new = model.exists() and boxes(triangles(model), machine["size_cm"])
            if new:
                walk[machine["id"]] = new
                print(machine["id"], len(new))
    lines = [f"  {json.dumps(k)}: {json.dumps(walk[k])}" for k in sorted(walk)]
    (CONTENT / "source/walk.json").write_text("{\n" + ",\n".join(lines) + "\n}\n")


if __name__ == "__main__":
    main(sys.argv[1])
