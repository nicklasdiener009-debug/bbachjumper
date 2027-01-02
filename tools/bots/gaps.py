"""What the real rules can't make yet, for each stage.

    python3 tools/bots/gaps.py

The content may be ahead of the simulation: a recipe with a liquid is no use while the factory
knows no pipes. This asks the factory itself which recipes it accepts, and follows the chains.
It doesn't know where machines may stand (water wheels need a river) nor other commands (raids).
"""

from alone import Alone
from real import ROOT, build
from standin import amounts, tables


def gaps(data, possible):
    """For each stage in order: goods nobody can make, with the recipe that is in the way; unlocks nobody can pay; what can't be delivered."""
    stages = sorted(data["stages"], key=lambda s: data["stages"][s]["order"])
    # Hands gather everything solid, also what no machine digs yet.
    have = {r["item"] for r in data["resources"].values() if r["id"] in possible["resources"] or data["items"][r["item"]]["form"] == "solid"}
    # And what lies about on the land, such as wild food: raw, solid and given by no resource.
    dug = {r["item"] for r in data["resources"].values()}
    have |= {i for i, item in data["items"].items() if item.get("raw") and item["form"] == "solid" and i not in dug}
    open_recipes = {r for u in data["unlocks"].values() if u["how"] == "start" for r in u["gives"].get("recipes", ())}
    machines = {m for u in data["unlocks"].values() if u["how"] == "start" for m in u["gives"].get("machines", ())}
    done, report = {u["id"] for u in data["unlocks"].values() if u["how"] == "start"}, {}
    for stage in stages:
        steps = [u for u in data["unlocks"].values() if u["how"] == "milestone" and u["stage"] == stage]
        news = True
        while news:
            news = False
            for r in data["recipes"].values():
                works = r["id"] in possible["recipes"] and any(m in machines and have.issuperset(amounts(data["machines"][m]["build_cost"])) for m in r["machines"])
                if r["id"] in open_recipes and (works or r.get("by_hand")) and have.issuperset(amounts(r["inputs"])):
                    more = set(amounts(r["outputs"])) - have
                    have |= more
                    news |= bool(more)
            for u in steps:
                if u["id"] not in done and done.issuperset(u.get("needs", ())) and have.issuperset(amounts(u["cost"])):
                    done.add(u["id"])
                    open_recipes |= set(u["gives"].get("recipes", ()))
                    machines |= set(u["gives"].get("machines", ()))
                    news = True
        goods = {o["item"] for r in data["recipes"].values() if r["stage"] == stage and not r["id"].startswith("alt_") for o in r["outputs"]}
        refused = [r for r in data["recipes"].values() if r["stage"] == stage and r["id"] not in possible["recipes"]]
        wet = [r["id"] for r in refused if any(data["items"][i]["form"] != "solid" for i in [*amounts(r["inputs"]), *amounts(r["outputs"])])]
        report[stage] = {"goods": len(goods), "missing": sorted(goods - have), "refused with a liquid": sorted(wet),
                         "refused for another reason": sorted(r["id"] for r in refused if r["id"] not in wet),
                         "closed unlocks": [u["id"] for u in sorted(steps, key=lambda u: u["order"]) if u["id"] not in done], "unlocks": len(steps),
                         "undeliverable": sorted(set(amounts(data["stages"][stage]["delivery"])) - have)}
    return report


def ask():
    world = Alone(build())
    try:
        return gaps(tables(ROOT / "content/data"), world.ask(possible=True))
    finally:
        world.close()


if __name__ == "__main__":
    for stage, r in ask().items():
        print(f"{stage}: {r['goods'] - len(r['missing'])} of {r['goods']} goods can be made, {r['unlocks'] - len(r['closed unlocks'])} of {r['unlocks']} unlocks can be paid"
              + (f", not to be delivered: {', '.join(r['undeliverable'])}" if r["undeliverable"] else ", the delivery can be made"))
        for what in ("refused with a liquid", "refused for another reason", "closed unlocks", "missing"):
            if r[what]:
                print(f"  {what}: {', '.join(r[what])}")
