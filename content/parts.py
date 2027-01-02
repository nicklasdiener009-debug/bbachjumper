"""Reads source/parts.txt and works out which machine has which slots. Used by extras.py, setups.py and verify.py."""
import pathlib
H = pathlib.Path(__file__).resolve().parent
KEY = {"speed": "speed_pct", "power": "power_pct", "by_product": "by_product_pct", "free": "free_run_every", "limit": "max_setting_pct", "pull": "key_part_pull_pct",
       "buffer": "buffer_pct", "bell": "bell", "output": "output_pct", "fuel_time": "fuel_time_pct", "min": "min_w_pct", "max": "max_w_pct"}
FAMILY = {"bench": "shaping_bench joiner_bench mill weaving_shed waste_heat_forge grand_workshop printing_house carving_shop masters_hall", "fire": "hearth kiln tunnel_oven crucible blast_works", "wet": "boiling_vat still",
          "dig": "mine_head_1 mine_head_2 mine_head_3 deep_shaft foresters_lodge farmstead pasture water_intake oil_well", "engine": "horse_mill wood_engine coal_engine oil_engine great_engine", "wind": "windmill"}
FAMILY = {k: v.split() for k, v in FAMILY.items()}
def load(I, M, order):
    """I items, M machines by id; order: stage id -> number. Returns (parts, slots)."""
    crafts = [m for m, e in M.items() if e["kind"] in ("crafter", "extractor") and e["power_w"]]   # what needs no force has no gears
    slots = {}
    for m, e in M.items():
        tiers = [order[t["stage"]] for t in e.get("tiers", [])]
        if any(m in FAMILY[f] for f in ("bench", "fire", "wet", "dig")): slots[m, "tool"] = 0
        if m in crafts:   # gears: at once for machines from stage 2 on, else with the first better tier
            slots[m, "drive"] = 0 if order[e["stage"]] >= 2 else 1
            mount = next((n for n, s in enumerate(tiers, 1) if s >= 3), None)
            if mount: slots[m, "mount"] = mount
        if any(m in FAMILY[f] for f in ("engine", "wind")): slots[m, "works"] = 0
    parts = {}
    for l in (H/"source/parts.txt").read_text().splitlines():
        if not l or l[0] == "#": continue
        i, slot, fits, eff, price = [x.strip() for x in l.split("|")]; e = {}
        for x in eff.split(", "):
            w = x.split()
            if w[0] == "supply": e["supply"] = [{"item": w[2], "per_min": int(w[1])}]
            elif w[0] == "bell": e["bell"] = True
            else: e[KEY[w[0]]] = int(w[1])
        ms = [m for f in fits.split() for m in (FAMILY[f] if f in FAMILY else [f] if f in M else [m for m, s in slots if s == f])]
        assert all((m, slot) in slots for m in ms) and ms, i
        assert e.get("free_run_every", 2) >= 2 and 0 <= e.get("by_product_pct", 100) <= 400, i
        parts[i] = {"id": i, "stage": I[i]["stage"], "slot": slot, "fits": ms, "effects": e, "price": price}
    return parts, slots
