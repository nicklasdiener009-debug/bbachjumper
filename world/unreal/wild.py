"""Dead wood as it lies about, and the files of the rocks (rocks.py). Built with the hands of gear.py and named like its
things; in metres, y up, foot at 0."""
import numpy as np

import gear
import trees
from gear import BARK, LONG, ROCK
from rocks import ORES, STONES, ledge, rock, stone
from trees import unit


def branches(h, long, thick, twigs):
    """A dead branch that came down, with what is left of its twigs."""
    main = h.bough([-long / 2, thick, 0], 0, long, thick, .02)
    for k in range(twigs):
        at = main[int(len(main) * (.25 + .6 * (k + h.rng.random()) / twigs))]
        side = 1 if k % 2 else -1
        one = h.bough(at, side * h.rng.uniform(.5, 1.0), long * h.rng.uniform(.22, .40), thick * .5, h.rng.uniform(0, .5), .16, 6)
        if h.rng.random() < .6:
            h.bough(one[len(one) // 2], -side * h.rng.uniform(.1, .7), long * .16, thick * .28, h.rng.uniform(0, .4), .16, 5)


def shard(h, long, wide):
    """A piece of bark that fell off, hollow side down."""
    rng = h.rng
    x, a = np.linspace(-1, 1, 15), np.linspace(-1.05, 1.05, 11)
    half = wide / 2 * (1 - .75 * np.abs(x) ** 3) * (1 + .12 * np.sin(x * 9 + rng.uniform(0, 6)))
    for out in (1, -1):
        thick = .004 * out
        y = np.cos(a) * half[:, None] * .8 - half.max() * .30 + thick + .012 * np.sin(x * 3 + 1)[:, None]
        p = np.stack([np.broadcast_to(x[:, None] * long / 2, y.shape), y - y.min() * (out > 0), np.sin(a) * half[:, None]], -1)
        n = np.broadcast_to(np.stack([np.zeros(11), np.cos(a), np.sin(a)], 1) * out, p.shape)
        h.loft(BARK if out > 0 else gear.BEAM, p, n, a * .1 + .4, x[:, None] * long / 2 / LONG[BARK] + .3)


def stump(h):
    """Felled years ago: the cut a little aslant, feet that run out into the ground."""
    rng, sides = h.rng, 73
    a, t = np.linspace(0, 2 * np.pi, sides), np.linspace(0, 1, 20)
    foot = np.zeros((20, sides))
    turn = 0.0
    for _ in range(6):
        turn += rng.uniform(.8, 1.3)
        off = np.angle(np.exp(1j * (a - turn - .25 * (1 - t[:, None]) * rng.normal())))
        foot += rng.uniform(.22, .46) * np.exp(-(off / (.20 + .12 * t[:, None])) ** 2) * (1 - t[:, None]) ** 2.6
    r = .33 * (1 + .05 * np.sin(3 * a + 1) + .03 * np.sin(5 * a)) + .06 * (1 - t[:, None]) ** 2 + foot
    r[:, -1] = r[:, 0]
    up = -.06 + t[:, None] * (.50 + .05 * np.cos(a - .6))
    p = np.stack([np.cos(a) * r, up, np.sin(a) * r], -1)
    n = np.cross(np.gradient(p, axis=0), np.gradient(p, axis=1))
    n[:, 0] = n[:, -1] = n[:, 0] + n[:, -1]
    n = unit((n * np.sign((n * [1, 0, 1] * p).sum(-1, keepdims=True) + 1e-9)).reshape(-1, 3)).reshape(p.shape)
    h.loft(BARK, p, n, a / (2 * np.pi) * 2, t[:, None] * .5 / LONG[BARK])
    top = p[-1, :-1]
    middle = top.mean(0)
    q = np.concatenate([[middle], top])
    k = np.arange(sides - 1)
    out = unit(np.array([[-.10 * np.cos(.6), 1, -.10 * np.sin(.6)]]))
    # Its rings follow its outline.
    round_ = np.stack([np.cos(a[:-1]), np.sin(a[:-1])], 1) * .485 + .5
    h.add(gear.ENDS, q, np.tile(out, (sides, 1)), np.concatenate([[[.5, .5]], round_]), np.stack([0 * k, 1 + (k + 1) % (sides - 1), 1 + k], 1))


def trunk(h, long=4.0, thick=.27):
    """A tree that the wind threw long ago: broken at its thin end, stubs where branches were. It lies along z, a little in the ground."""
    rng, sides, many = h.rng, 41, 48
    a, t = np.linspace(0, 2 * np.pi, sides), np.linspace(0, 1, many)
    r = thick * (1 - .38 * t[:, None]) * (1 + .05 * np.sin(2 * a + 2 * t[:, None]) + .035 * np.sin(5 * a - 3 * t[:, None]) + .03 * np.sin(11 * t[:, None] + a))
    r[:, -1] = r[:, 0]
    line = np.stack([.07 * np.sin(t * 3.1), thick - .10 - .05 * t + .03 * np.sin(t * 5), (t - .5) * long], 1)
    p = line[:, None] + np.stack([np.cos(a) * r, np.sin(a) * r, 0 * r], -1)
    # The thin end is torn: it runs out in splinters.
    p[-1, :-1, 2] += rng.uniform(-.02, .30, sides - 1)
    p[-1, -1] = p[-1, 0]
    n = np.broadcast_to(np.stack([np.cos(a), np.sin(a), 0 * a], 1), p.shape)
    h.loft(BARK, p, n, a / (2 * np.pi) * 1.3, (t * long / LONG[BARK])[:, None], "round")
    for at, turn, far, wide in ((.35, 1.0, .42, .075), (.58, 2.3, .55, .060), (.74, .35, .34, .050)):
        k = int(at * many)
        way = np.array([np.cos(turn), np.sin(turn), .45])
        start = line[k] + way * [r[k, 0] * .7, r[k, 0] * .7, 0]
        h.round(start, start + unit(way[None])[0] * far, wide, 12, .006)


WOOD = {
    "stump": stump, "log": trunk, "branch_1": lambda h: branches(h, 1.3, .030, 5), "branch_2": lambda h: branches(h, 1.05, .024, 4), "branch_3": lambda h: branches(h, .80, .020, 3),
    "bark_1": lambda h: shard(h, .42, .17), "bark_2": lambda h: shard(h, .55, .13),
}


def main(to):
    """Returns {shape: (triangles, [materials])}."""
    made = {}
    for k, (name, make) in enumerate(WOOD.items()):
        heap = gear.Heap(500 + k)
        make(heap)
        made[name] = trees.write(heap.done(), to / f"{name}.glb"), list(heap.parts)
    for name in STONES:
        heap = gear.Heap(0)
        heap.add(ROCK, *stone(name))
        made[name] = trees.write(heap.done(), to / f"{name}.glb"), [ROCK]
    for name, (of, seed) in ORES.items():
        made[name] = trees.write(ledge(rock(**STONES[of] | dict(side=40)), seed), to / f"{name}.glb"), [ROCK]
    return made
