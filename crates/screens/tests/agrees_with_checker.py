#!/usr/bin/env python3
"""The planner in the game and the content checker give the same answer.

    python3 crates/screens/tests/agrees_with_checker.py <content folder> <ff-screens-standin>

For every product, at the end of every stage, with and without making the force: both can or
both can't make it, with the same number of machines. The planner's own books must balance too.
Two plans can be equally good, so it compares totals and not which recipes were picked.
"""
import json
import subprocess
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tools/content-checker"))
from content_checker.flow import Network  # noqa: E402
from content_checker.load import convert, read_folder  # noqa: E402

PER_MIN = 60.0
CLOSE = 1e-4


def near(a, b):
    return abs(a - b) <= CLOSE * max(1.0, abs(a), abs(b))


class Planner:
    def __init__(self, program, content, game):
        self.run = subprocess.Popen([program, content, game], stdin=subprocess.PIPE, stdout=subprocess.PIPE)

    def ask(self, question):
        self.run.stdin.write(json.dumps(question).encode() + b"\n")
        self.run.stdin.flush()
        return json.loads(self.run.stdout.read(int(self.run.stdout.readline())))


def books(plan):
    """What is wrong with the plan's own sums."""
    if plan["missing"]:
        return []
    net = {plan["product"]: -plan["per_min"]}
    for s in plan["steps"]:
        for sign, side in ((1, "outputs"), (-1, "inputs")):
            for x in s["process"][side]:
                net[x["item"]] = net.get(x["item"], 0) + sign * x["per_min"] * s["exact"]
    over = {x["item"]: x["per_min"] for x in plan["left_over"]}
    return [f"{i}: {n:.4f} a minute over, the plan says {over.get(i, 0):.4f}"
            for i, n in net.items() if abs(n - over.get(i, 0)) > 0.01 * max(1.0, abs(n))]


def compare(folder, program, stage_id, power):
    """All products at the end of one stage."""
    data = read_folder(Path(folder) / "data", ROOT / "tools/content-format/check_content.py")
    content, _ = convert(data)
    done = set(content.start_unlocks)
    for stage in content.stages:
        for goal in content.goals:
            if goal.stage == stage.id:
                done |= goal.unlocks
        if stage.id == stage_id:
            break
    pids = [p.id for p in content.processes.values() if p.machine and (p.local or not p.optional) and p.needs <= done
            and (power or not p.id.startswith("power from"))]
    # A machine that gives something for the worth of any goods has no recipe, so neither can plan it.
    for_worth = {f"{m['gives_for_worth']} from {m['id']}" for m in data["machines"].values() if "gives_for_worth" in m}
    pids = [p for p in pids if p not in for_worth]
    if not power:
        for p in pids:
            content.processes[p].power_kw = 0.0
    # What comes out right in one country only is planned where it is asked for, and never counted on otherwise.
    local = [p for p in pids if content.processes[p].local]
    pids = [p for p in pids if p not in local]
    network = Network(content, pids)
    problems, impossible = [], 0
    with tempfile.NamedTemporaryFile("w", suffix=".json") as game:
        game.write("{}")
        game.flush()
        planner = Planner(program, folder, game.name)
        for item in sorted(content.items):
            here = [p for p in local if item in content.processes[p].outputs]
            runs = (Network(content, pids + here) if here else network).solve({item: PER_MIN})
            plan = planner.ask({"ask": "plan", "reach": f"stage:{stage_id}",
                                "wish": {"product": item, "per_min": PER_MIN, "power": power}})
            where = f"{item}, stage {stage_id}, force {'made' if power else 'left out'}"
            problems += [f"{where}: {b}" for b in books(plan)]
            blocked = bool(plan["missing"]) or any(x["blocks"] for x in plan["left_over"])
            if (runs is None) != blocked:
                problems.append(f"{where}: checker {'cannot' if runs is None else 'can'}, planner says otherwise")
            elif runs is None:
                impossible += 1
            else:
                theirs = sum(n * content.processes[p].seconds for p, n in runs.items()) / 60
                ours = sum(s["exact"] for s in plan["steps"])
                if not near(theirs, ours):
                    problems.append(f"{where}: checker {theirs:.4f} machines, planner {ours:.4f}")
    return len(content.items), impossible, problems


def main(folder, program):
    stages = [s["id"] for f in (Path(folder) / "data/stages").glob("*.json") for s in json.loads(f.read_text())]
    with ProcessPoolExecutor() as pool:
        jobs = [pool.submit(compare, folder, program, s, power) for s in stages for power in ("any", "")]
        results = [j.result() for j in jobs]
    problems = [p for r in results for p in r[2]]
    print("\n".join(problems[:40]))
    print(f"{sum(r[0] for r in results)} plans compared, {sum(r[1] for r in results)} of them impossible for both, "
          f"{len(problems)} differences")
    return bool(problems)


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:3]))
