"""The cloth over the load behind the rower, shown while the load is somebody else's."""
from kit import *  # noqa: F403
from parts.craft import Cover

COVER = Cover(.36, .87, .46, -1.74, -.52, hoops=1, taper=.74)


def make():
    with moving("cover", (0, -1.1, .29), motion="cover", axis="z"), placed((0, 1.1, -.29)):
        COVER.make(20, 24, hem=.07)
        COVER.ropes((-.5, .45))
