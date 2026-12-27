//! The whole factory on one page: what is made and used a minute, every kind of machine, the
//! force they take, and which of them stand and where.

use crate::{process, Screens};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Of one item, a minute: by the machines that run now, and if all that are switched on ran.
#[derive(Default)]
struct Flow {
    made: f64,
    used: f64,
    could_make: f64,
    could_use: f64,
    /// How many switched on machines make it, by kind.
    makers: BTreeMap<String, u32>,
}

/// Machines of one kind that do the same work.
#[derive(Default)]
struct Group {
    count: u32,
    working: u32,
    ids: Vec<u64>,
    /// What they are run for, and how much of it the running ones make a minute.
    main: String,
    made: f64,
}

/// Machines that stand for the same reason.
#[derive(Default)]
struct Trouble {
    count: u32,
    /// Metres and eighth of the compass (0 north, 2 east) to the closest one.
    nearest: Option<(f64, u8)>,
}

fn way(from: (f64, f64), to: [f64; 2]) -> (f64, u8) {
    let (east, north) = (to[0] - from.0, to[1] - from.1);
    let eighth = (east.atan2(north) / std::f64::consts::FRAC_PI_4).round().rem_euclid(8.0);
    (east.hypot(north), eighth as u8)
}

impl Screens {
    /// `record`: only what the menus keep count of, without the page.
    pub(crate) fn factory(&self, record: bool) -> Value {
        let mut flows = BTreeMap::<String, Flow>::new();
        let mut troubles = BTreeMap::<_, Trouble>::new();
        let mut groups = BTreeMap::<(&str, &str), Group>::new();
        let (mut all, mut working) = (0u32, 0u32);
        // Each machine that is switched on, and whether it works: the menus keep count of it.
        let mut each = vec![];
        let (mut force_used, mut force_given) = (0.0, 0.0);
        let me = (self.game.around.me.x, self.game.around.me.z);
        for at in &self.game.machines {
            let Some(machine) = self.all.machines.get(&at.machine) else { continue };
            if machine.kind == "storage" {
                continue;
            }
            all += 1;
            let runs = at.state == "working";
            let group = groups.entry((&at.machine, &at.work)).or_default();
            group.count += 1;
            group.ids.push(at.entity);
            if at.state != "off" {
                each.push(json!([at.entity, runs]));
            }
            if runs {
                working += 1;
                group.working += 1;
            } else {
                let trouble = troubles.entry((&at.machine, &at.state, &at.about)).or_default();
                trouble.count += 1;
                if let Some(there) = at.at.map(|to| way(me, to)) {
                    if trouble.nearest.is_none_or(|n| there.0 < n.0) {
                        trouble.nearest = Some(there);
                    }
                }
            }
            let Some(p) = process(&self.all, &at.work, &at.machine, &at.works_as(&self.all)) else { continue };
            if runs {
                force_used += p.power_kw;
                force_given += p.gives_kw;
            }
            // A rich vein gives more.
            let rich = if machine.kind == "extractor" { at.richness_pct / 100.0 } else { 1.0 };
            group.main.clone_from(&p.main);
            if at.state == "off" {
                continue;
            }
            for out in &p.outputs {
                let flow = flows.entry(out.item.clone()).or_default();
                flow.could_make += out.per_min * rich;
                *flow.makers.entry(at.machine.clone()).or_default() += 1;
                if runs {
                    flow.made += out.per_min * rich;
                    if out.item == p.main {
                        group.made += out.per_min * rich;
                    }
                }
            }
            for input in &p.inputs {
                let flow = flows.entry(input.item.clone()).or_default();
                flow.could_use += input.per_min;
                flow.used += if runs { input.per_min } else { 0.0 };
            }
        }
        if record {
            return json!({"each": each, "force_used_kw": force_used, "force_given_kw": force_given});
        }
        // What is missing most comes first. Something that is only used comes from elsewhere.
        let short = |f: &Flow| if f.could_make > 0.0 { (f.could_use - f.could_make).max(0.0) } else { 0.0 };
        let mut flows: Vec<_> = flows.into_iter().collect();
        flows.sort_by(|a, b| short(&b.1).total_cmp(&short(&a.1)).then(a.0.cmp(&b.0)));
        let items: Vec<Value> = flows
            .iter()
            .map(|(item, f)| {
                let lacks = short(f);
                // How many more of the kind that mostly makes it would close the gap, if each gave
                // as much as those that stand do on average.
                let more = f.makers.iter().max_by_key(|m| m.1).filter(|_| lacks > 1e-6).map(|(machine, _)| {
                    let each = f.could_make / f64::from(f.makers.values().sum::<u32>());
                    json!({"machine": machine, "count": (lacks / each - 1e-6).ceil()})
                });
                json!({"item": item, "made": f.made, "used": f.used, "short": lacks > 1e-6,
                "could_make": f.could_make, "could_use": f.could_use, "more": more})
            })
            .collect();
        let mut troubles: Vec<_> = troubles.into_iter().collect();
        troubles.sort_by(|a, b| b.1.count.cmp(&a.1.count).then(a.0.cmp(&b.0)));
        let troubles: Vec<Value> = troubles
            .into_iter()
            .map(|((machine, state, about), t)| {
                let nearest = t.nearest.map(|(m, eighth)| json!({"m": m, "eighth": eighth}));
                json!({"machine": machine, "state": state, "about": about, "count": t.count, "nearest": nearest})
            })
            .collect();
        let groups: Vec<Value> = groups
            .into_iter()
            .map(|((machine, work), g)| {
                json!({"machine": machine, "work": work, "count": g.count, "working": g.working,
                "item": g.main, "made": g.made, "ids": g.ids})
            })
            .collect();
        json!({"machines": all, "working": working, "items": items, "troubles": troubles, "groups": groups,
            "force_used_kw": force_used, "force_given_kw": force_given, "each": each, "noise": self.game.noise})
    }
}

#[cfg(test)]
mod tests {
    use crate::{Catalogue, Game, Screens};
    use serde_json::{json, Value};
    use std::path::Path;

    #[test]
    fn what_is_short_says_how_many_more_are_needed() {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let one = |entity: u32, work: &str| json!({"entity": entity, "machine": "shaping_bench", "work": work});
        let all = Catalogue::load(&content, "en").unwrap();
        // Six benches that make pegs out of planks, and one that makes the planks.
        let mut machines: Vec<Value> = (1..=6).map(|n| one(n, "peg")).collect();
        machines.push(one(7, "plank"));
        let game: Game = serde_json::from_value(json!({"stage": "settlement", "machines": machines})).unwrap();
        let shown = Screens::new(all, game).ask(&json!({"ask": "factory"}));
        let plank = shown["items"].as_array().unwrap().iter().find(|i| i["item"] == "plank").unwrap();
        // One bench saws 45 a minute, six benches of pegs want 120: two more.
        assert_eq!(plank["short"], true, "{shown}");
        assert_eq!(plank["more"], json!({"machine": "shaping_bench", "count": 2.0}));
    }

    #[test]
    fn the_page_sums_the_machines_and_names_what_stands() {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        // They stand in a row to the east of the player, ten metres apart.
        let bench = |entity: u32, state: &str, about: &str| {
            json!({"entity": entity, "machine": "shaping_bench", "work": "peg", "state": state, "about": about,
                "at": [10.0 * f64::from(entity), 0.0]})
        };
        let game: Game = serde_json::from_value(json!({"stage": "settlement", "machines": [
            bench(1, "working", ""), bench(2, "waiting", "plank"), bench(3, "waiting", "plank"), bench(4, "off", ""),
        ]}))
        .unwrap();
        let shown = Screens::new(Catalogue::load(&content, "en").unwrap(), game).ask(&json!({"ask": "factory"}));
        assert_eq!((&shown["machines"], &shown["working"]), (&json!(4), &json!(1)), "{shown}");
        assert_eq!(
            shown["troubles"][0],
            json!({"machine": "shaping_bench", "state": "waiting", "about": "plank", "count": 2,
                "nearest": {"m": 20.0, "eighth": 2}})
        );
        let group = &shown["groups"][0];
        assert_eq!((&group["count"], &group["working"], &group["item"]), (&json!(4), &json!(1), &json!("peg")));
        assert_eq!(
            group["made"],
            shown["items"].as_array().unwrap().iter().find(|i| i["item"] == "peg").unwrap()["made"]
        );
        assert!(shown["force_used_kw"].as_f64().unwrap() > 0.0);
        let items = shown["items"].as_array().unwrap();
        let of = |id: &str| items.iter().find(|i| i["item"] == id).unwrap();
        // One of the three benches that are on runs.
        assert!(of("peg")["made"].as_f64().unwrap() > 0.0);
        assert_eq!(of("peg")["short"], false);
        assert!(of("plank")["used"].as_f64().unwrap() > 0.0);
        // Nobody here makes planks: they come from elsewhere.
        assert_eq!(of("plank")["short"], false);
        assert_eq!(of("plank")["more"], json!(null));
    }
}
