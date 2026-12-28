"""The pieces a player builds houses from: floors and stairs, walls and doors, roofs. Each module has PIECES,
{id: a function that builds it}, and may have FINER, the share of the usual error that thinning may move it, and OPEN,
those one looks through, of which no face is left out."""
from importlib import import_module

PIECES, FINER, OPEN = {}, {}, ()
for name in ("floors", "walls", "roofs", "foundations", "halls"):
    try:
        module = import_module(f"building.{name}")
    except ModuleNotFoundError as missing:
        if missing.name != f"building.{name}":
            raise
        continue
    PIECES.update(module.PIECES)
    FINER.update(getattr(module, "FINER", {}))
    OPEN += getattr(module, "OPEN", ())
