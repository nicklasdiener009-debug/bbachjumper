"""The boxes each model of the places is drawn over (yard_blocks.Thing.model), on flat ground, for who makes the
models: {name: [(kind, x0, y0, z0, x1, y1, z1)]} in metres from the model's origin, x east, y up, z north.

    python3 world/specs.py [name...]
"""
import sys

import places_blocks
import small_places
import yard_blocks


def specs():
    models, blocks = [], []
    for part in _parts(models):
        blocks += part
    out = {}
    for name, x, y, z, turn, mine in models:
        if name in out:
            continue
        rows = []
        for k in mine:
            kind, a = blocks[k]
            box = [a[i] / 1000 - (x, y, z)[i % 3] for i in range(6)]
            for _ in range(-turn // 90 % 4):                 # back to how it was built, facing north
                box = [-box[5], box[1], box[0], -box[2], box[4], box[3]]
            rows.append((yard_blocks.KINDS[kind], *(round(v, 3) for v in box)))
        out[name] = rows
    return out


def _parts(models):
    """Every kind of thing once per variant, its models counted on from what came before."""
    flat = lambda x, z: 0.0
    done = 0

    def part(blocks, drawn):
        nonlocal done
        models.extend(yard_blocks.shift(drawn, done))
        done += len(blocks)
        return blocks

    drawn = []
    yield part(yard_blocks.build({"x": 0, "z": 0}, flat, drawn), drawn)
    drawn = []
    kinds = [k for k in places_blocks.MAKERS if k != "cave"]
    places = [(k, 200 * i, 0, 2) for i, k in enumerate(k for k in kinds for _ in range(places_blocks.VARIANTS.get(k, 1)))]
    yield part(places_blocks.build(places, flat, drawn)[0], drawn)
    drawn = []
    found = [{"kind": k, "x": 200 * i, "z": 500, "turn": 0} for i, k in enumerate(small_places.MAKERS)]
    yield part(small_places.build(found, flat, drawn)[0], drawn)
    for i, make in enumerate(small_places.BESIDE):
        t = small_places.Turned("wayside", 200 * i, 900, flat, 1, 1, 0)
        with t.model(f"wayside{make.__name__}"):
            make(t)
        yield part(t.blocks, t.models)


if __name__ == "__main__":
    for name, rows in specs().items():
        if not sys.argv[1:] or name in sys.argv[1:]:
            print(name, len(rows))
            if sys.argv[1:]:
                for row in rows:
                    print(" ", row)
