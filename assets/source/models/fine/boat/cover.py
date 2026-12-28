"""The great cloth over the hold, shown while the load is somebody else's."""
from kit import *  # noqa: F403
from parts.craft import Cover

COVER = Cover(.62, 1.52, 1.33, -3.18, 3.36, hoops=4)


def make():
    with moving("cover", (0, 0, .55), motion="cover", axis="z"), placed((0, 0, -.55)):
        COVER.make(28, 72, hem=.07)
        COVER.ropes((-.75, -.25, .25, .75), .022)
