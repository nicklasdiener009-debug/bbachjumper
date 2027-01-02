"""The mooring lines of the river dock: a rope of one length between the quay and a float that the stream moves."""
import math

from mathutils import Vector as V

EDGE = 8.4                              # the face of the quay
ROPE = 1.42                             # half the length of a line
# the mooring post, the fairlead on the coping, the way the stream takes the float
LINES = [(V((EDGE - .75, -8.2, .48)), V((EDGE - .02, -8.2, .40)), V((.62, -.78, 0)).normalized()),
         (V((EDGE - .75, 3.6, .48)), V((EDGE - .02, 3.6, .40)), V((.62, .78, 0)).normalized())]
WATER = -.52


def float_at(n, u):
    """Mostly the stream holds the line taut; then the float comes back a little and the line hangs."""
    _, lead, way = LINES[n]
    u = (u + .4 * n) % 1
    slack = max(0.0, math.sin(2 * math.pi * u)) ** 2
    high = WATER + .035 * math.sin(6 * math.pi * u)
    out = math.sqrt((2 * ROPE * (.995 - .10 * slack)) ** 2 - (high - lead.z) ** 2)
    return V((lead.x, lead.y, high)) + way * out


def hangs(n, u):
    """Where the middle of the rope is."""
    a, b = LINES[n][1], float_at(n, u)
    along = (b - a).normalized()
    down = V((0, 0, -1))
    down = (down - along * down.dot(along)).normalized()
    return (a + b) / 2 + down * math.sqrt(max(0.0, ROPE ** 2 - ((b - a).length / 2) ** 2))


def rope(n, half, u):
    """Place and turn of one half of a line, which is drawn along x."""
    start, end = (LINES[n][1] if half == 0 else float_at(n, u)), hangs(n, u)
    return start, V((1, 0, 0)).rotation_difference(end - start).to_matrix().to_4x4()
