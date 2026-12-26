#!/usr/bin/env python3
"""Writes STAGES-1-2.md and STAGES-3-5.md from the data: what a player gets, pays, builds and learns, step by step."""
import json, math, pathlib, collections
H = pathlib.Path(__file__).resolve().parent
L = lambda k: {e["id"]: e for f in sorted((H/"data"/k).glob("*.json")) for e in json.loads(f.read_text())}
I,R,M,T,U,S = (L(k) for k in "items recipes machines transports unlocks stages".split())
main = {}
for r in R.values():
    if not r.get("alternate") and not r["id"].startswith(("fill_","empty_")): main.setdefault(r["outputs"][0]["item"], r)
for r in R.values():  # things that only exist as a by-product
    if not r.get("alternate") and not r["id"].startswith(("fill_","empty_")):
        for p in r["outputs"]: main.setdefault(p["item"], r)
out_of = lambda i: next(p["amount"] for p in main[i]["outputs"] if p["item"] == i)
nm = lambda i: I[i]["name"]
plist = lambda ps: ", ".join(f"{p['amount']:,} {nm(p['item'])}" for p in ps)
def line(cost, minutes):
    """Machines that make `cost` in `minutes` at normal speed, from raw material on. By-products are not counted as help."""
    m, raw = collections.Counter(), collections.Counter(); todo = collections.Counter({p["item"]: p["amount"]/minutes for p in cost})
    while todo:
        i, rate = todo.popitem()
        if I[i].get("raw"): raw[i] += rate; continue
        r = main[i]; out = out_of(i)*60000/r["duration_ms"]; m[r["machines"][0]] += rate/out
        for p in r["inputs"]: todo[p["item"]] += rate/out_of(i)*p["amount"]
    return m, raw
def hand(cost):
    m, raw = collections.Counter(), 0; todo = [(p["item"], p["amount"]) for p in cost]; sec = 0
    while todo:
        i, n = todo.pop()
        if I[i].get("raw"): raw += n; continue
        r = main[i]
        if not r.get("by_hand"): return None
        k = math.ceil(n/out_of(i)); sec += k*r["duration_ms"]/1000
        todo += [(p["item"], p["amount"]*k) for p in r["inputs"]]
    return sec/60, raw
ST = L("structures"); PARTS = {p["id"]: p for p in json.loads((H/"extra/machine_parts.json").read_text())["parts"]}; TXT = json.loads((H/"extra/texts/en.json").read_text())
def write(first, last, file):
  o = [f"# Stages {first} {'and' if last == first+1 else 'to'} {last}, step by step", "", "Made by `guide.py` from the data. Do not edit by hand. All numbers are starting values.", "",
       "\"To pay in 20 minutes\" counts the machines at normal speed that make the cost from raw material on. By-products are not counted as help. Mine heads and other extractors are left out."]
  us = [u for u in U.values() if u["how"] == "start" and first == 1] + sorted((u for u in U.values() if u["how"] == "milestone" and first <= S[u["stage"]]["order"] <= last), key=lambda u: (S[u["stage"]]["order"], u["order"]))
  cur = 0
  for u in us:
      st = S[u["stage"]]
      if st["order"] != cur:
          cur = st["order"]; o += ["", f"## Stage {cur}: {st['name']}", "", f"*{TXT['stage.'+st['id']+'.goal']}*", "", f"Target: {st['planned_hours']} hours for a team of 4. Ends with delivering {plist(st['delivery'])}."]
          m, raw = line(st["delivery"], 120); o += ["", "Delivery made in 2 hours: " + ", ".join(f"{math.ceil(n-1e-9)} {M[k]['name']}" for k, n in m.most_common()) + f". Power {sum(math.ceil(n-1e-9)*M[k]['power_w'] for k,n in m.items())//1000:,} kW. Raw a minute: " + ", ".join(f"{math.ceil(v)} {'l ' if I[i]['form']=='liquid' else ''}{nm(i)}" for i, v in raw.most_common()) + "."]
      o += ["", f"### {'Start' if u['how']=='start' else str(cur)+'.'+str(u['order'])} {u['name']}", "", TXT[f"unlock.{u['id']}.lesson"], ""] + [f"{n}. {TXT[k]}" for n in range(1, 4) if (k := f"unlock.{u['id']}.task_{n}") in TXT]
      if u.get("cost"):
          o += ["", f"- **Costs:** {plist(u['cost'])}"]; h = hand(u["cost"]); m, raw = line(u["cost"], 20)
          if h and u["order"] <= 6 and cur == 1: o += [f"- **By hand:** about {h[0]:.0f} minutes of making and {h[1]} raw pieces to gather, for one player"]
          else: o += ["- **To pay in 20 minutes:** " + ", ".join(f"{math.ceil(n-1e-9)} {M[k]['name']}" for k, n in m.most_common()) + f" ({sum(math.ceil(n-1e-9)*M[k]['power_w'] for k,n in m.items())//1000:,} kW)"]
      g = u["gives"]
      for x in g.get("machines", []):
          e = M[x]; bits = [f"built from {plist(e['build_cost'])}"]
          if e.get("power_w"): bits.append(f"uses {e['power_w']//1000} kW")
          if e.get("generates_w"): bits.append(f"gives {e['generates_w']//1000} kW" + (f" ({e['min_w']//1000} to {e['max_w']//1000} with the wind)" if "min_w" in e else ""))
          if e.get("extract_per_min"): bits.append(f"{e['extract_per_min']:,} a minute on a normal vein")
          if "floods" in e: bits.append(f"{e['floods']['litres_per_item']} l {nm(e['floods']['item'])} to pump out for each piece")
          for f in e.get("fuels", []): bits.append(f"burns {60000/f['duration_ms']:.4g} {nm(f['item'])} a minute")
          for n in e.get("needs", []): bits.append(f"needs {n['per_min']} l {nm(n['item'])} a minute")
          for k, t in (("slots","places"),("tank_l","litres")):
              if k in e: bits.append(f"holds {e[k]:,} {t}")
          o.append(f"- **Machine, {e['name']}:** " + "; ".join(bits))
      for x in g.get("transports", []):
          e = T[x]; b = [f"{plist(e['build_cost'])}" + (f" per {e['cost_per_cm']//100} m" if "cost_per_cm" in e else "")]
          if "per_min" in e: b.append(f"{e['per_min']:,} a minute")
          if "litres_per_min" in e: b.append(f"{e['litres_per_min']:,} litres a minute")
          if "lift_cm" in e: b.append(f"lifts {e['lift_cm']/100:g} m, uses {e['power_w']//1000} kW")
          if "max_power_w" in e: b.append(f"carries {e['max_power_w']//1000:,} kW")
          if "speed_cm_per_s" in e: b.append(f"{e['speed_cm_per_s']/100:g} m a second, {e.get('slots',0)} places")
          o.append(f"- **Transport, {e['name']}:** " + "; ".join(b))
      for x in g.get("structures", []):
          e = ST[x]; b = [f"{plist(e['build_cost'])}", f"{e['health']:,} health"]
          if e.get("upkeep"): b.append("eats " + ", ".join(f"{p['per_day']} {nm(p['item'])}" for p in e["upkeep"]) + " a day")
          o.append(f"- **To build, {e['name']}:** " + "; ".join(b))
      rs = [R[r] for r in g.get("recipes", [])]
      if rs:
          o += ["", "| Recipe | Machine | Uses a minute | Makes a minute |", "|---|---|---|---|"]
          for r in rs:
              f = lambda ps: ", ".join(f"{p['amount']*60000/r['duration_ms']:.4g} {'l ' if I[p['item']]['form']=='liquid' else ''}{nm(p['item'])}" for p in ps)
              o.append(f"| {r['name']}{' (also by hand)' if r.get('by_hand') else ''} | {M[r['machines'][0]]['name']} | {f(r['inputs'])} | {f(r['outputs'])} |")
      for x in (x for x in g.get("recipes", []) if x in PARTS): o.append(f"{chr(10) if x == next(y for y in g['recipes'] if y in PARTS) else ''}- **Part, {nm(x)}** ({ {'tool':'tool','drive':'gears','mount':'hub','works':'engine or sails'}[PARTS[x]['slot']]} slot): {TXT[f'item.{x}.description']}")
  (H/file).write_text("\n".join(o)+"\n"); print(file, len(us), "steps,", len(o), "lines")
write(1, 2, "STAGES-1-2.md"); write(3, 5, "STAGES-3-5.md")

# --- sizes, ports and part slots of the machines, for models and menus
def machines(first, last):
    P = json.loads((H/"extra/machine_parts.json").read_text()); slots = collections.defaultdict(list); data = []
    for s in P["slots"]: slots[s["machine"]].append(s)
    o = [f"# Machines of stages {first} and {last}: sizes, ports and part slots", "", f"Made by `guide.py`. The same list as data: `extra/machines_{first}_{last}.json`.", "",
         "Sizes and positions are in cm: x east, y up, z north, measured from the middle of the machine's floor. Goods come in on the south side and leave on the north side; turning force comes in on the west or the east side and passes through, so one shaft can drive a row of machines. Every opening sits on a 50 cm grid. Parts that need a supply add an opening on the east side."]
    for m in M.values():
        if not first <= S[m["stage"]]["order"] <= last: continue
        x, y, z = m["size_cm"]; o += ["", f"## {m['name']} (`{m['id']}`)", "", f"{m['kind']}, stage {S[m['stage']]['order']}, {x} wide, {y} high, {z} deep."]
        if m["ports"]: o += ["", "| Port | Kind | Flow | Position x, y, z | Faces |", "|---|---|---|---|---|"] + [f"| {p['id']} | {p['kind']} | {p['flow']} | {', '.join(map(str, p['pos_cm']))} | {p['facing']} |" for p in m["ports"]]
        o.append("")
        for s in slots[m["id"]]:
            s["parts"] = [p["id"] for p in P["parts"] if p["slot"] == s["slot"] and m["id"] in p["fits"]]
            o.append(f"- Slot **{s['slot']}**, " + (f"from tier {s['from_tier']} ({m['tiers'][s['from_tier']-1]['name']})" if s["from_tier"] else "on the plain machine") + f": {', '.join(s['parts'])}"
                     + "".join(f"; supply opening for a {q['kind']} at {', '.join(map(str, q['pos_cm']))}" for q in s.get("supply_ports", [])))
        if m.get("tiers"): o.append("- Better tiers: " + ", ".join(f"{t['name']}" + (f" (key part {t['key_part']})" if 'key_part' in t else "") + f"" for t in m["tiers"]))
        data.append({**{k: m[k] for k in ("id", "name", "kind", "stage", "size_cm", "ports")}, "tiers": [{k: t[k] for k in ("name", "key_part") if k in t} for t in m.get("tiers", [])], "slots": [{k: v for k, v in s.items() if k != "machine"} for s in slots[m["id"]]]})
    (H/f"MACHINES-{first}-{last}.md").write_text("\n".join(o)+"\n"); (H/f"extra/machines_{first}_{last}.json").write_text(json.dumps(data, indent=1)+"\n")
machines(1, 2)
