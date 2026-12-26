"""The numbers of the horse mill that several areas share. Metres, z up, 0 in the middle of the ring.

The way of the force: horse, sweep, two drag rods, crown wheel (96 cogs), lantern pinion (12 staves), lying shaft to the
west, bevel pair, upright shaft, bevel pair, drive shaft at height 1.5. The horse goes round once in 8 turns.
"""
import math

pi = math.pi

# the ring the horse walks
INNER, OUTER, KERB = 2.35, 3.65, .16            # its two edges, width of the kerbs
KERB_HIGH, FLOOR = .13, .035

# the wheels
RATIO = -1 / 8                                  # rounds of post, crown wheel and horse; seen from above with the clock
COGS, STAVES = 96, 12
CROWN = 1.90                                    # pitch radius of the crown wheel
PINION = CROWN * STAVES / COGS                  # .2375, pitch radius of the lantern pinion
STAVE = .027                                    # radius of a stave
LAY = 2.93                                      # height of the lying shaft
PITCH = LAY - PINION                            # height at which cogs and staves touch
FELLOE = (2.47, 2.62)                           # under and upper side of the crown wheel
RIM = (1.785, 2.015)                            # inner and outer edge of its felloes
COG_TOP = PITCH + .036
UPRIGHT = -4.42                                 # x of the upright shaft
SHAFT = 1.5
BEVEL, BEVEL_M = 20, .0145                      # teeth and module of the four bevel wheels: pitch radius .145

# where the horse stands when T is 0
STAND = math.radians(228)                       # direction from the middle to the horse
WALK = 2.97                                     # radius of its way, at the shoulder's side
BEHIND = 1.66                                   # how far behind the middle of the horse the sweep lies
SWEEP = math.hypot(WALK, BEHIND)                # radius of the sweep's hook, 3.40
LAG = math.atan2(BEHIND, WALK)                  # the sweep trails by this angle (the horse goes with the clock)
SWEEP_AT = STAND + LAG                          # direction of the sweep when T is 0

# the frame over the ring: four piers on the diagonals, four great ribs that meet over the wheel, two portals
PIER = 4.45                                     # radius on which the piers stand
PORTAL = 4.42                                   # x of the two portals that carry the ties (west: the upright shaft)
TIE_Y, TIE = .42, (2.80, 2.98)                  # two ties run from west to east over the wheel
HUB = (3.84, 4.04)                              # the drum in which the ribs meet, under and upper side

# the little thatched gable in the west, over the bevel wheels
GABLE_RIDGE, GABLE_STEEP, GABLE_FRONT, GABLE_HALF = 4.40, 1.25, -4.86, .80
GABLE_BACK = -3.72
