"""The pieces a player builds houses from: floors and stairs, walls and doors, roofs. Each module has PIECES,
{id: a function that builds it}, and may have FINER, the share of the usual error that thinning may move it."""
from importlib import import_module

PIECES, FINER = {}, {}
for name in ("floors", "walls", "roofs", "foundations"):
    try:
        module = import_module(f"building.{name}")
    except ModuleNotFoundError as missing:
        if missing.name != f"building.{name}":
            raise
        continue
    PIECES.update(module.PIECES)
    FINER.update(getattr(module, "FINER", {}))
