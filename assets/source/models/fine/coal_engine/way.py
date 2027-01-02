"""The way of the coal: off the belt's nose, down the chute, over the steps of the grate into the fire."""
from parts.works import along, line

COAL = along([(.10, line((0, -10.30, .86), (0, -10.08, .84), .02, .2)), (.50, line((0, -10.08, .84), (0, -9.44, .58), 0, .4)),
              (.15, line((0, -9.44, .58), (0, -9.30, .66), .05, .4)), (.25, line((0, -9.30, .66), (0, -8.95, .86), 0, .3))])
TURNS = 6                               # of the drive shaft from belt to fire
