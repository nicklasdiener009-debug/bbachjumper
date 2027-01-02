"""Yes/no checks. Each problem becomes one Finding with a stable code."""
from .flow import Network, makes_from_nothing
from .model import POWER, Finding


def reach(c, unlocked, optional=False, resources=None):
    """What can be made with these unlocks: (makeable items, usable process ids).

    It starts from nothing, so a loop that needs its own product to start never counts, and
    whatever it finds can be made in any amount.

    `resources` limits the raw resources to a set; None means the whole world.
    """
    made, usable = set(), set()
    todo = [p for _, p in sorted(c.processes.items())
            if p.needs <= unlocked and (optional or not p.optional)
            and (resources is None or p.resource is None or p.resource in resources)]
    changed = True
    while changed:
        changed = False
        for p in todo:
            if p.id not in usable and not _lacks(c, p, made):
                usable.add(p.id)
                made |= set(p.outputs)
                changed = True
    return made, usable


def _lacks(c, p, made):
    """Why this process can't run yet with the items in `made`, or an empty string."""
    if miss := sorted(set(p.inputs) - made):
        return f"'{p.id}' lacks {', '.join(miss)}"
    if p.power_kw and POWER not in made:
        return f"'{p.id}' has no power source"
    if p.machine and (miss := sorted(set(c.parts[p.machine].build_cost) - made)):
        return f"{p.machine} can't be built without {', '.join(miss)}"
    return ""


def why_not(c, item, unlocked, made):
    """One plain sentence on why an item can't be made yet."""
    reasons = []
    for _, p in sorted(c.processes.items()):
        if item not in p.outputs:
            continue
        if missing := sorted(p.needs - unlocked):
            reasons.append(f"{' and '.join(missing)} not unlocked yet")
        elif p.optional:
            reasons.append(f"'{p.id}' must be found by exploring")
        else:
            reasons.append(_lacks(c, p, made))
    return "; ".join(dict.fromkeys(reasons)) or "nothing makes it"


def timeline(c):
    """Yields (goal, unlocked before it), in play order."""
    unlocked = set(c.start_unlocks)
    for g in c.goals:
        yield g, frozenset(unlocked)
        unlocked |= g.unlocks


def check_progress(c):
    """Every goal can be paid with what is unlocked before it, without lucky finds."""
    out, jammed, late = [], set(), set()
    last = {g.stage: g for g in c.goals}
    for g, unlocked in timeline(c):
        made, usable = reach(c, unlocked)
        if last[g.stage] is g:
            for name in sorted(n for n in unlocked if n in c.parts and n not in late):
                if miss := sorted(c.parts[name].upkeep.union(c.parts[name].build_cost) - made):
                    late.add(name)
                    out.append(Finding("warning", "UNLOCKED_TOO_EARLY", name,
                                       f"still can't be built at the end of {g.stage}: no {', '.join(miss)}"))
        missing = [i for i in g.cost if i not in made]
        for i in missing:
            out.append(Finding("error", "GOAL_BLOCKED", g.id,
                               f"needs '{i}', which can't be made yet: {why_not(c, i, unlocked, made)}"))
        if missing or not g.cost:
            continue
        net = Network(c, usable)
        if net.solve(g.cost) is not None:
            continue
        for i in sorted(net.leftovers(g.cost)):
            if i in jammed:
                continue
            jammed.add(i)
            solid = c.items[i].form == "solid"
            out.append(Finding("warning" if solid else "error", "JAM", g.id,
                               f"left-over '{i}' has no use at this point, so it "
                               + ("fills up storage" if solid else "stops the line")))
    return out


def check_items(c):
    """Every item can be made by machines and leads to something, once all is unlocked."""
    out = []
    unlocked = c.start_unlocks.union(*(g.unlocks for g in c.goals))
    everything = unlocked | c.found_unlocks
    made, usable = reach(c, unlocked)
    made_opt, usable_opt = reach(c, everything, optional=True)
    automatic = Network(c, {p for p in usable if c.processes[p].machine})
    anywhere = Network(c, {p for p in usable_opt if c.processes[p].machine})
    # What people use up themselves may need something picked up off the land, as long as nothing else waits for it.
    picked = Network(c, {p for p in usable if c.processes[p].machine or p.endswith(" off the land")})
    wanted = {i for p in c.processes.values() for i in p.inputs} | {i for g in c.goals for i in g.cost}
    wanted |= {i for p in c.parts.values() for i in p.upkeep.union(p.build_cost)}
    of_a_country = {i for p in usable_opt if c.processes[p].local for i in c.processes[p].outputs}
    for i in sorted(c.items):
        if i not in made:
            if i in made_opt and i in of_a_country:
                if anywhere.solve({i: 1}, strict=False) is None:
                    out.append(Finding("error", "NOT_AUTOMATIC", i, "can't be made in its own country, or not without loss, unless people work by hand"))
            elif i in made_opt:
                out.append(Finding("error", "ONLY_OPTIONAL", i, "can only be made with something found by exploring"))
            else:
                out.append(Finding("error", "NOT_MAKEABLE", i, why_not(c, i, unlocked, made)))
        elif f"{i} off the land" not in c.processes and automatic.solve({i: 1}, strict=False) is None:
            if c.items[i].used_by_player and i not in wanted and picked.solve({i: 1}, strict=False) is not None:
                continue
            out.append(Finding("error", "NOT_AUTOMATIC", i, "can't be made, or not without loss, unless people work by hand"))

    # Walk back from the goals: which items end up in something the player needs?
    useful = {i for g in c.goals for i in g.cost}
    useful |= {i for n, p in c.parts.items() if p.always_useful and n in everything for i in p.upkeep.union(p.build_cost)}
    useful |= {i for i, item in c.items.items() if item.used_by_player}
    runs = [c.processes[p] for p in usable_opt]
    before = -1
    while before != len(useful):
        before = len(useful)
        for p in runs:
            if POWER in p.outputs or useful & (set(p.outputs) - p.byproducts):
                useful |= set(p.inputs)
                if p.machine:
                    useful |= set(c.parts[p.machine].build_cost)
    main = {i for p in runs for i in p.outputs if i not in p.byproducts}
    for i in sorted((set(c.items) & made_opt) - useful):
        item = c.items[i]
        if item.sellable:
            if i in main:
                out.append(Finding("warning", "ONLY_SOLD", i, "has no use except selling it"))
        elif i in main:
            out.append(Finding("error", "DEAD_END", i, "is made, but never leads to a goal, a building or power"))
        elif not item.disposable:
            out.append(Finding("error", "DEAD_END", i, "is a by-product with no use and no way to get rid of it"))

    for p in sorted(set(c.processes) - usable_opt):
        never = sorted(c.processes[p].needs - everything)
        why = f"{', '.join(never)} is never unlocked" if never else _lacks(c, c.processes[p], made_opt)
        out.append(Finding("error", "NEVER_RUNS", p, why))
    for n in sorted(c.parts):
        part = c.parts[n]
        if miss := sorted(set(part.build_cost) - made_opt):
            out.append(Finding("error", "NOT_BUILDABLE", n, f"no {', '.join(miss)}"))
        if not part.always_useful and not any(p.machine == n for p in c.processes.values()):
            out.append(Finding("warning", "MACHINE_UNUSED", n, "nothing runs in this machine"))
    if loop := makes_from_nothing(c, usable_opt):
        out.append(Finding("error", "FREE_ITEMS", ", ".join(loop), "together make items out of nothing"))
    return out


def check_regions(c):
    """For each region: from which goal on does a team there depend on other regions?"""
    out = []
    for name, resources in sorted(c.regions.items()):
        for g, unlocked in timeline(c):
            made, _ = reach(c, unlocked, resources=resources)
            if foreign := sorted(set(g.cost) - made):
                out.append(Finding("info", "TRADE_FROM", name, f"needs other regions from {g.id} on, for {', '.join(foreign)}"))
                break
        else:
            out.append(Finding("info", "TRADE_FROM", name, "can finish the game without other regions"))
    return out


def run_checks(c):
    return check_progress(c) + check_items(c) + check_regions(c)
