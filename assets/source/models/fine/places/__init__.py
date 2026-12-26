"""What stands on the big map: houses, towers, ruins, camps and the yard's things. Each model is made to the boxes
that world/specs.py lists for it, which are what stops a body. Each module has PIECES, {id: a function that
builds it}, and may have FINER, the share of the usual error that thinning may move it."""
import sys
from importlib import import_module
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parents[5] / "world"))

PIECES, FINER = {}, {}
for name in ("houses", "ruins", "camps", "yard"):
    try:
        module = import_module(f"places.{name}")
    except ModuleNotFoundError as missing:
        if missing.name != f"places.{name}":
            raise
        continue
    PIECES.update(module.PIECES)
    FINER.update(getattr(module, "FINER", {}))
