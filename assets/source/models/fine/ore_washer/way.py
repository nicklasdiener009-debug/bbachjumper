"""How ore and mud go through the ore washer: the same numbers build the parts (body.py) and move the goods (moves.py)."""
import math

from mathutils import Vector as V

from parts.works import along, line

pi = math.pi
AXIS, R, TURN = 2.25, 1.60, .15                 # of the drum: height, outside of the slats, turns for a turn of the shaft
WEST, EAST, LINE = -2.148, 2.148, .50           # the two line shafts beside it and how fast they turn
SOUTH, NORTH = -3.30, 3.30                      # its two mouths
TRAY, BEND, WASHED = V((0, 2.15, 2.52)), V((0, 3.72, 2.12)), V((-2.0, 4.86, 1.13))    # the chute of the washed ore
WHEEL_Y, WHEEL_R = 3.92, .96                    # the scoop wheel for the mud
MUD, MUD_OUT = V((2.0, 3.86, 2.02)), V((2.0, 4.90, 1.13))


def ore(shift, deep, start):
    """In over the steel tongue; the drum lifts it on the west side and lets it roll back, a little further north each time;
    the scoops at the end carry it over the top into the tray. Gives the way and how long it takes."""
    r = R - .07 - deep

    def round_(y0, y1, share):
        return lambda t: (V((-r * math.sin(share * 2 * pi * t) * 1.0, y0 + (y1 - y0) * t, AXIS - r * math.cos(share * 2 * pi * t))), 0, share * 2 * pi * t)

    def back(y0, y1, share):
        a = share * 2 * pi
        p, q = V((-r * math.sin(a), y0, AXIS - r * math.cos(a))), V((0, y1, AXIS - r))

        def leg(t):
            spot = p.lerp(q, t)
            spot.z += .10 * math.sin(pi * t) * (1 - t)
            far = math.hypot(spot.x, spot.z - AXIS)
            if far > r:                         # it rolls down inside the drum
                spot.x, spot.z = spot.x * r / far, AXIS + (spot.z - AXIS) * r / far
            return spot, 0, a - (2 * pi * 1.0 + a) * t
        return leg
    share, legs = .19 + .02 * shift, [(.5, line((shift * .15, -3.62, 1.06), (0, start, AXIS - r), .04, .4))]
    cycles, goal = 5, 2.62 + .12 * shift
    step = (goal - start) / cycles
    for k in range(cycles):
        y = start + k * step
        legs += [(share / TURN, round_(y, y + step * .2, share)), (.55, back(y + step * .2, y + step, share))]
    lift = .405
    a = lift * 2 * pi
    drop = V((-r * math.sin(a), goal, AXIS - r * math.cos(a)))
    land = V((shift * .16, goal, TRAY.z + (BEND.z - TRAY.z) * (goal - TRAY.y) / (BEND.y - TRAY.y) + .11))
    up = V((0, 0, .11))
    legs += [(lift / TURN, round_(goal, goal, lift)), (.35, line(drop, land, .03, .3)), (.8, line(land, BEND + up, 0, .8)), (1.3, line(BEND + up, WASHED + up, 0, 1.4))]
    return along(legs), sum(s for s, _ in legs)


def mud():
    """Up in a scoop on the east side, out of it near the top, down the chute."""
    r, top = WHEEL_R - .12, .47
    spot = lambda t: (V((EAST + r * math.sin(top * 2 * pi * t), WHEEL_Y - .02, 1.5 - r * math.cos(top * 2 * pi * t))), 0, -top * 2 * pi * t)
    land = V((2.0, 3.98, MUD.z + .03))
    legs = [(top / LINE, spot), (.22, line(spot(1)[0], land)), (1.1, line(land, MUD_OUT + V((0, 0, .07)))), ]
    whole = sum(s for s, _ in legs)
    return along(legs), whole


WAYS = {"ore_a": ore(-1, .12, -2.9), "ore_b": ore(0, .16, -2.7), "ore_c": ore(1, .26, -2.8), "mud": mud()}
