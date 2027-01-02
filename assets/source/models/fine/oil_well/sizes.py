"""Where the axles and pins of the oil well stand, metres. All axles run along x."""
import math

PIVOT = (0.0, -.6, 7.0)          # of the walking beam
REAR, HEAD = 2.1, 2.4            # from the pivot to the rear pin and to the arc of the head
CRANK = (0.0, 1.5, 2.75)         # crank axle
THROW = .55
ROD = PIVOT[2] - CRANK[2]        # length of the connecting rod
M, PINION, WHEEL = .075, 13, 39  # teeth: one stroke in three turns of the shaft

TROUGH = (-1.75, -2.35)          # middle of the settling trough
SPOUT = (-1.16, PIVOT[1] - HEAD - .03, 1.84)


def pin(u):
    """Crank pin after u of a stroke."""
    a = 2 * math.pi * u
    return CRANK[1] + THROW * math.cos(a), CRANK[2] + THROW * math.sin(a)


def beam(u):
    """Tilt of the beam (radians, rear end up is positive) that keeps the rod its length."""
    y, z = pin(u)
    low, high = -.6, .6
    for _ in range(40):
        t = (low + high) / 2
        far = math.hypot(PIVOT[1] + REAR * math.cos(t) - y, PIVOT[2] + REAR * math.sin(t) - z)
        low, high = (t, high) if far < ROD else (low, t)
    return t
