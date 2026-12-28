"""The posts of the factory logic: the lever, the watcher and the signal gate. See posts.py."""
from .posts import PIECES
# Round things seen from a step away: thinned less, they are far below the limit.
FINER = {name: .3 for name in PIECES}
