"""The ratchet of the weight tower: the wheel turns half as fast as the drive, its pawl drops behind every tooth."""
import math

TEETH, ROOT, OUTER = 16, .60, .74       # of the ratchet wheel
RATCHET = 1.95                          # x where it stands
BAYS = 4                                # of the frame
PAWL = (1.18, 3.353)                     # y, z of the pawl's pin
_contact = (ROOT + .035) * math.cos(.353), 3.0 + (ROOT + .035) * math.sin(.353)
REST = (_contact[0] - PAWL[0], _contact[1] - PAWL[1])      # from the pin to its tip


def lift(u):
    """Angle of the pawl after the part u of a tooth: it climbs the back of a tooth and drops."""
    reach = math.hypot(*REST)
    up = (OUTER - ROOT) / reach
    v = u % 1
    return up * (v / .90) if v < .90 else up * (1 - (v - .90) / .10)
