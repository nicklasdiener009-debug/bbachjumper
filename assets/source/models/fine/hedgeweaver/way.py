"""Places and measures of the Hedgeweaver, shared by its body and its moves."""
import math

HUB = (0.0, .42, 1.0)           # middle of the brass drum; its axle runs north to the shaft
TEETH, ROOT, OUTER = 14, .17, .22
PAWL = (.30, 1.25)              # x, z of the ratchet pawl's pin
COMB = (0.0, .55, 2.22)         # the axle the comb's arm swings about
REACH = 1.05                    # from that axle south to the comb


def lift(u):
    v = u % 1
    return .13 * (v / .9) if v < .9 else .13 * (1 - (v - .9) / .1)


def shuttle(n, u):
    """Place of shuttle n along x after the part u of a turn: they cross one after the other."""
    return .09 * math.sin(2 * math.pi * (u + n / 5))


def comb(u):
    return .17 * math.sin(2 * math.pi * u)


def bellows(u):
    return .20 * max(0.0, math.sin(2 * math.pi * u))
