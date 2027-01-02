import json
import math
import time
from dataclasses import replace

import pytest

from content import good, item, large, machine, recipe, stacks, unlock
from content_checker.__main__ import main
from content_checker.checks import reach, run_checks
from content_checker.flow import Network
from content_checker.hours import WAITS, check_hours, check_pace, check_team_sizes, effort, estimate, load_assumptions
from content_checker.load import FORMAT_CHECKER, LoadError, convert, read_folder

A = load_assumptions()
TYPICAL = A["profiles"]["typical"]


def findings(data):
    c, found = convert(data)
    return [f for f in found + run_checks(c) if f.level != "info"]


def codes(data):
    return {(f.level, f.code, f.subject) for f in findings(data)}


def add(data, kind, entry):
    data[kind][entry["id"]] = entry


def test_good_content_has_no_findings():
    assert findings(good()) == []


# --- each kind of mistake is found, and named ---

def test_goal_blocked_says_why():
    d = good()
    d["unlocks"]["smelting"]["gives"]["recipes"].remove("charcoal")
    f = [f for f in findings(d) if f.code == "GOAL_BLOCKED"]
    assert f[0].subject == "one/delivery" and "charcoal" in f[0].text


def test_machine_that_needs_its_own_product():
    d = good()
    d["machines"]["cooperage"]["build_cost"] = stacks({"barrel": 1})
    assert ("error", "GOAL_BLOCKED", "two/delivery") in codes(d)
    assert ("error", "NOT_BUILDABLE", "machines/cooperage") in codes(d)


def test_no_power_source():
    d = good()
    d["unlocks"]["start"]["gives"]["machines"].remove("wheel")
    assert any("no power source" in f.text for f in findings(d))


def test_loop_that_loses_material():
    d = good()
    add(d, "items", item("yeast"))
    add(d, "recipes", recipe("yeast", "kiln", 1, {"yeast": 2}, {"yeast": 1}))
    add(d, "recipes", recipe("seed", "kiln", 1, {"log": 1, "yeast": 1}, {"yeast": 1}))
    d["unlocks"]["start"]["gives"]["recipes"] += ["yeast", "seed"]
    assert ("error", "NOT_MAKEABLE", "yeast") in codes(d)


def test_solver_refuses_a_loop_that_shrinks():
    d = good()
    for i in ("dough", "starter"):
        add(d, "items", item(i))
    add(d, "recipes", recipe("starter", "kiln", 1, {"dough": 2}, {"starter": 1}))
    add(d, "recipes", recipe("dough", "kiln", 1, {"starter": 1, "log": 1}, {"dough": 1}))
    d["unlocks"]["start"]["gives"]["recipes"] += ["starter", "dough"]
    c, _ = convert(d)
    ids = {"starter in kiln", "dough in kiln", "wood with drill", "power from wheel"}
    assert Network(c, ids).solve({"dough": 1}, strict=False) is None
    d["recipes"]["dough"]["outputs"] = stacks({"dough": 3})
    c, _ = convert(d)
    assert Network(c, ids).solve({"dough": 1}, strict=False) is not None


def test_fluid_left_over_stops_the_line_and_solid_fills_storage():
    for form, level in (("liquid", "error"), ("solid", "warning")):
        d = good()
        add(d, "items", item("whey", form))
        d["recipes"]["plank"]["outputs"].append({"item": "whey", "amount": 1, "by_product": True})
        assert (level, "JAM", "smelting") in codes(d)
        assert ("error", "DEAD_END", "whey") in codes(d)
        d["items"]["whey"]["disposable"] = True
        assert findings(d) == []


def test_jam_names_only_the_real_culprit():
    d = good()
    add(d, "items", item("whey", "liquid"))
    d["recipes"]["plank"]["outputs"].append({"item": "whey", "amount": 1, "by_product": True})
    assert {f.text.split("'")[1] for f in findings(d) if f.code == "JAM"} == {"whey"}


def test_products_that_only_come_together():
    d = good()
    # Too little iron per barrel for the slag that the bricks need: iron piles up.
    d["recipes"]["barrel"]["inputs"] = stacks({"plank": 8, "iron": 3, "tar": 2, "slag_brick": 1})
    assert codes(d) == {("warning", "JAM", "two/delivery")}


def test_by_product_whose_use_comes_later():
    d = good()
    d["unlocks"]["smelting"]["gives"]["recipes"].remove("slag_brick")
    d["unlocks"]["cooping"]["gives"]["recipes"].append("slag_brick")
    d["unlocks"]["cooping"]["cost"] = stacks({"iron": 200})
    d["stages"]["one"]["delivery"] = stacks({"iron": 500})
    assert ("warning", "JAM", "one/delivery") in codes(d) and ("error", "DEAD_END", "slag") not in codes(d)


def test_chain_that_leads_nowhere():
    d = good()
    for i in ("dye", "cloth"):
        add(d, "items", item(i))
    add(d, "recipes", recipe("dye", "kiln", 1, {"log": 1}, {"dye": 1}))
    add(d, "recipes", recipe("cloth", "kiln", 1, {"dye": 1}, {"cloth": 1}))
    d["unlocks"]["start"]["gives"]["recipes"] += ["dye", "cloth"]
    # The middle of the chain is reported too, although a recipe uses it.
    assert {("error", "DEAD_END", "dye"), ("error", "DEAD_END", "cloth")} <= codes(d)
    d["items"]["cloth"]["value"] = 5
    assert ("warning", "ONLY_SOLD", "cloth") in codes(d)


def test_things_that_players_use_themselves_are_not_only_sold():
    d = good()
    add(d, "items", item("cloth"))
    add(d, "recipes", recipe("cloth", "saw", 6, {"log": 2}, {"cloth": 1}))
    d["unlocks"]["smelting"]["gives"]["recipes"].append("cloth")
    d["items"]["cloth"]["value"] = 5
    assert ("warning", "ONLY_SOLD", "cloth") in codes(d)
    d["items"]["cloth"]["category"] = "treatment"
    assert ("warning", "ONLY_SOLD", "cloth") not in codes(d)


def test_walls_and_their_upkeep_use_items():
    d = good()
    add(d, "items", item("cloth"))
    add(d, "recipes", recipe("cloth", "saw", 6, {"log": 2}, {"cloth": 1}))
    d["unlocks"]["smelting"]["gives"]["recipes"].append("cloth")
    d["structures"] = {"wall": {"id": "wall", "build_cost": [{"item": "plank", "amount": 1}], "upkeep": [{"item": "cloth", "per_day": 1}]}}
    assert ("error", "DEAD_END", "cloth") in codes(d)       # nothing gives the wall yet
    d["unlocks"]["cooping"]["gives"]["structures"] = ["wall"]
    assert ("error", "DEAD_END", "cloth") not in codes(d)


def test_item_nobody_makes():
    d = good()
    add(d, "items", item("silk"))
    assert ("error", "NOT_MAKEABLE", "silk") in codes(d)


def test_only_a_lucky_find_makes_it():
    d = good()
    d["recipes"]["iron"]["alternate"] = True
    c = codes(d)
    assert ("error", "GOAL_BLOCKED", "one/delivery") in c and ("error", "ONLY_OPTIONAL", "iron") in c


def test_found_unlock_is_never_needed():
    d = good()
    add(d, "recipes", recipe("quick_plank", "saw", 3, {"log": 1}, {"plank": 4}, alternate=True))
    add(d, "unlocks", unlock("old_book", "found", ["quick_plank"]))
    assert findings(d) == []


def test_never_unlocked_recipe():
    d = good()
    add(d, "recipes", recipe("spare", "kiln", 1, {"log": 1}, {"plank": 1}))
    assert ("error", "NEVER_RUNS", "spare in kiln") in codes(d)


def test_items_out_of_nothing():
    d = good()
    add(d, "recipes", recipe("unplank", "saw", 1, {"plank": 4}, {"log": 2}))
    d["unlocks"]["start"]["gives"]["recipes"].append("unplank")
    assert "FREE_ITEMS" in {f.code for f in findings(d)}
    d["recipes"]["unplank"]["inputs"] = stacks({"plank": 5})
    assert "FREE_ITEMS" not in {f.code for f in findings(d)}


def test_raw_resource_without_a_machine():
    d = good()
    d["machines"]["drill"]["extracts"].remove("vein")
    assert ("error", "NOT_AUTOMATIC", "ore") in codes(d)


def test_picked_up_ingredient():
    """What people use up themselves may need wild food; what a machine waits for may not."""
    d = good()
    add(d, "items", item("berry", raw=True, category="food"))
    add(d, "items", item("snack", category="food"))
    add(d, "recipes", recipe("snack", "saw", 4, {"berry": 1}, {"snack": 1}, by_hand=True))
    d["unlocks"]["start"]["gives"]["recipes"].append("snack")
    assert not [f for f in codes(d) if f[0] == "error"]
    d["items"]["snack"]["category"] = "part"
    assert ("error", "NOT_AUTOMATIC", "snack") in codes(d)
    d["items"]["snack"]["category"] = "food"
    d["recipes"]["plank"]["inputs"] += [{"item": "snack", "amount": 1}]
    assert ("error", "NOT_AUTOMATIC", "snack") in codes(d)


def test_unlock_order():
    d = good()
    d["unlocks"]["smelting"]["needs"] = ["cooping"]
    assert ("error", "NEEDS_ORDER", "smelting") in codes(d)
    d = good()
    add(d, "unlocks", unlock("study", "research", cost={"iron": 5}, needs=["smelting"]))
    c, f = convert(d)
    assert not f and [g.id for g in c.goals][:3] == ["smelting", "study", "one/delivery"]


def test_machine_unlocked_too_early():
    d = good()
    d["unlocks"]["start"]["gives"]["machines"].append("cooperage")
    d["machines"]["cooperage"]["build_cost"] = stacks({"barrel": 1})
    assert ("warning", "UNLOCKED_TOO_EARLY", "machines/cooperage") in codes(d)


def test_regions_report_when_trade_starts():
    c, _ = convert(good())
    info = {f.subject: f.text for f in run_checks(c) if f.level == "info"}
    assert "without other regions" in info["hills"] and "one/delivery" in info["forest"]


# --- the production maths ---

def test_runs_match_a_calculation_by_hand():
    c, _ = convert(good())
    _, usable = reach(c, frozenset().union(c.start_unlocks, *(g.unlocks for g in c.goals)))
    runs = Network(c, usable).solve({"iron": 4, "slag_brick": 1})
    assert runs["iron in kiln"] == pytest.approx(2)          # 2 iron each, and 2 slag for 1 brick
    assert runs["charcoal in kiln"] == pytest.approx(4 / 3)  # 4 charcoal
    assert runs["vein with drill"] == pytest.approx(6 / 60)
    assert runs["wood with drill"] == pytest.approx((8 / 3) / 60)
    drill_kj = (runs["vein with drill"] + runs["wood with drill"]) * 60 * 5
    assert runs["power from wheel"] * 40 == pytest.approx(drill_kj)


# --- hours ---

def test_hours_of_one_goal_match_a_calculation_by_hand():
    d = good()
    d["stages"] = {"one": d["stages"]["one"]}
    d["unlocks"] = {"start": d["unlocks"]["start"]}
    d["stages"]["one"]["delivery"] = stacks({"log": 36000})
    c, _ = convert(d)
    a = {"design_min_per_goal": 60, "design_min_per_new_recipe": 0, "build_sec_per_machine": 36, "build_exponent": 1,
         "explore_min_per_new_raw": 30, "overhead": 1.0}
    g, = estimate(c, a, 1, 1).goals
    # 60 logs a minute per drill: 10 drill-hours, plus 8 drills to a wheel, 0.01 h to build each.
    drills = [math.ceil(10.03 / w) for w in WAITS]
    guess = min(w + 0.01 * (n + math.ceil(n / 8)) for w, n in zip(WAITS, drills))
    assert g.design == 1 and g.explore == 0.5
    assert g.build + g.wait == pytest.approx(guess, abs=0.05)


def test_hours_move_the_right_way():
    def total(data, team=3, who="typical"):
        return sum(estimate(convert(data)[0], A["profiles"][who], team, A["team_exponent"]).per_stage().values())

    base = total(good())
    more = good()
    more["stages"]["two"]["delivery"] = stacks({"barrel": 100000})
    assert total(more) > base * 1.5
    assert total(good(), team=1) > base > total(good(), team=5)
    assert total(good(), who="quick") < base < total(good(), who="slow")


def test_hours_are_compared_with_the_plan():
    c, _ = convert(good())
    est = estimate(c, TYPICAL, 3, 0.8)
    for s in c.stages:
        s.planned_hours = est.per_stage()[s.id]
    assert check_hours(c, est, 0.3, 0) == []
    c.stages[1].planned_hours *= 3
    f, = check_hours(c, est, 0.3, 0)
    assert (f.code, f.subject) == ("HOURS_OFF", "two") and "shorter" in f.text
    assert "TOO_SHORT" in {f.code for f in check_hours(c, est, 0.3, 100)}


def test_wrong_hours_are_an_error():
    c, _ = convert(good())
    est = estimate(c, TYPICAL, 3, 0.8)
    c.stages[0].planned_hours = 1000
    assert {f.level for f in check_hours(c, est, 0.3, 100)} == {"error"}


def test_a_long_step_and_a_late_landmark_are_found():
    c, _ = convert(good())
    est = estimate(c, TYPICAL, 3, 0.8)
    name = min(c.goals[0].unlocks)
    ends = est.goals[0].hours
    assert check_pace(c, est, 1000, 1, {name: (0, ends + 1)}) == []
    assert ("STEP_TOO_LONG", c.goals[0].id) in {(f.code, f.subject) for f in check_pace(c, est, 0, 1, {})}
    assert ("STEP_TOO_LONG", "two/delivery") in {(f.code, f.subject) for f in check_pace(c, est, 1000, 0, {})}
    assert [f.code for f in check_pace(c, est, 1000, 1, {name: (ends + 1, 1000)})] == ["LANDMARK"]
    assert "never opens" in check_pace(c, est, 1000, 1, {"machines/none": (0, 1000)})[0].text


def test_a_small_team_brings_a_share_of_the_delivery():
    d = good()
    whole = estimate(convert(d)[0], TYPICAL, 1, 0.8)
    d["balance"] = {"team_delivery_pct_1": {"id": "team_delivery_pct_1", "value": 30}}
    share = estimate(convert(d)[0], TYPICAL, 1, 0.8)
    assert sum(share.per_stage().values()) < sum(whole.per_stage().values())


def test_work_by_hand_and_a_better_mine_need_no_plan():
    c, _ = convert(good())
    c.processes["plank by hand"] = replace(next(p for p in c.processes.values() if p.machine), id="plank by hand", machine=None)
    assert effort(c, "plank by hand") == 0


def test_expensive_machines_slow_the_growth():
    cheap, dear = good(), good()
    for m in dear["machines"].values():
        for s in m["build_cost"]:
            s["amount"] *= 200
    waits = [sum(g.wait for g in estimate(convert(d)[0], TYPICAL, 3, 0.8).goals) for d in (cheap, dear)]
    assert waits[1] > 2 * waits[0]


def test_fuel_that_leaves_something_and_needs_water():
    d = good()
    add(d, "items", item("ash"))
    add(d, "items", item("water", "liquid"))
    add(d, "resources", {"id": "river", "item": "water", "basic": True})
    d["machines"]["drill"]["extracts"].append("river")
    d["regions"] = {}
    add(d, "machines", machine("engine", {"iron": 5}, "generator", generates_w=80000, source="fuel",
                               fuels=[{"item": "charcoal", "duration_ms": 3000, "leaves": [{"item": "ash", "amount": 1, "per_fuel": 2}]}],
                               needs=[{"item": "water", "per_min": 400}]))
    d["unlocks"]["cooping"]["gives"]["machines"].append("engine")
    c, _ = convert(d)
    p = c.processes["power from charcoal in engine"]
    assert p.inputs == {"charcoal": 1, "water": pytest.approx(20)}
    assert p.outputs["ash"] == 0.5 and p.outputs["$power"] == 240
    assert codes(d) == {("error", "DEAD_END", "ash")}


def test_better_tiers_count_as_a_use_and_open_with_their_stage():
    d = good()
    add(d, "items", item("part"))
    add(d, "recipes", recipe("part", "kiln", 1, {"iron": 1, "slag_brick": 1}, {"part": 1}))
    d["unlocks"]["cooping"]["gives"]["recipes"].append("part")
    assert ("error", "DEAD_END", "part") in codes(d)
    tier = {"name": "x", "stage": "two", "speed_pct": 150, "power_pct": 200, "build_cost": stacks({"iron": 2}), "key_part": "part"}
    d["machines"]["saw"]["tiers"] = [tier]
    assert codes(d) == set()
    tier["stage"] = "one"
    assert codes(d) == {("warning", "UNLOCKED_TOO_EARLY", "machines/saw tier 2")}


def test_planning_effort_grows_with_the_connections():
    c, _ = convert(good())
    assert effort(c, "plank in saw") == 1
    assert effort(c, "tar in kiln") == 1.5      # a pipe counts twice
    assert effort(c, "barrel in cooperage") == 3


def test_expeditions():
    d = good()
    add(d, "recipes", recipe("easy_barrel", "cooperage", 2, {"plank": 1}, {"barrel": 2}, alternate=True))
    add(d, "unlocks", unlock("old_book", "found", ["easy_barrel"]))
    d["stages"]["two"]["delivery"] = stacks({"barrel": 50000})
    c, _ = convert(d)
    trips = {"minutes": 25, "success": 1, "share": 0.3, "finds_per_success": 1}
    never = estimate(c, TYPICAL, 1, 0.8)
    empty = estimate(c, TYPICAL, 1, 0.8, {**trips, "finds_per_success": 0})
    lucky = estimate(c, TYPICAL, 1, 0.8, trips)

    def factory(e):
        return sum(g.hours - g.expedition for g in e.goals)

    assert factory(empty) == pytest.approx(factory(never)) and sum(g.expedition for g in empty.goals) > 0
    assert factory(lucky) < factory(never)


def test_same_input_gives_the_same_result():
    c, _ = convert(good())
    assert estimate(c, TYPICAL, 3, 0.8) == estimate(c, TYPICAL, 3, 0.8)


def test_full_size_content_is_fast_enough():
    start = time.perf_counter()
    c, _ = convert(large())
    found = run_checks(c)
    est = estimate(c, TYPICAL, 3, 0.8)
    took = time.perf_counter() - start
    print(f"{len(c.processes)} processes, {len(c.goals)} goals: {took:.1f} s")
    assert not [f for f in found if f.level == "error"] and est.blocked is None
    assert took < 60


# --- command line and the real format ---

needs_format = pytest.mark.skipif(not FORMAT_CHECKER.is_file(), reason="format checker not beside this folder")


@needs_format
def test_example_of_the_format(tmp_path, capsys):
    out = tmp_path / "r.json"
    code = main([str(FORMAT_CHECKER.parent / "example"), "--min-total", "0", "--json", str(out)])
    assert code in (0, 1) and "settlement" in capsys.readouterr().out
    assert set(json.loads(out.read_text())["hours"]) == {"quick", "typical", "slow"}


@needs_format
def test_broken_folder_is_exit_code_2(tmp_path, capsys):
    assert main([str(tmp_path)]) == 2
    assert "format.json" in capsys.readouterr().err


def test_missing_format_checker():
    with pytest.raises(LoadError):
        read_folder(".", "/nowhere.py")


def with_help(start, pct=0):
    d = good()
    numbers = {"goods_start_1": start, "goods_pct_1": pct, "machines_stage_1": 4, "machines_stage_2": 6}
    d["balance"] = {f"village_{i}": {"id": f"village_{i}", "value": v} for i, v in numbers.items()}
    return convert(d)[0]


def test_villages_help_a_small_team_only():
    hours = lambda c, team: sum(estimate(c, TYPICAL, team, 0.8).per_stage().values())
    alone = [hours(with_help(start), 1) for start in (0, 1, 3)]
    assert alone[1] < alone[0] and alone[2] <= alone[1]
    assert hours(with_help(0, 100), 1) < alone[0], "with every step one more"
    assert hours(with_help(1), 2) == hours(with_help(0), 2)


def test_what_a_great_delivery_asks_for_the_villages_do_not_make():
    assert [i for p in with_help(1).brought.values() for i in p.outputs] == ["charcoal"]


def test_a_smaller_team_must_not_be_quicker():
    c = convert(good())[0]
    one, two = (estimate(c, TYPICAL, n, 0.8) for n in (1, 2))
    assert check_team_sizes({1: one}, two) == []
    assert [f.code for f in check_team_sizes({1: two}, one)] == ["SMALLER_IS_QUICKER"]
