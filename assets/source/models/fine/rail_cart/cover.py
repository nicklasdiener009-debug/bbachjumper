"""The cloth over the box, shown while the load is somebody else's."""
from kit import *  # noqa: F403
from parts.craft import Cover

COVER = Cover(1.568, 2.0, .737, -1.58, 1.58, hoops=2)


def make():
    with moving("cover", (0, 0, 1.05), motion="cover", axis="z"), placed((0, 0, -1.05)):
        COVER.make(20, 40, hem=0.0)
        COVER.ropes((-.62, 0, .62))
