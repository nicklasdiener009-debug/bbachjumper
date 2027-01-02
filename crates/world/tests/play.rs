//! One player with nothing but hands, in the real content on the test map, up to a small
//! factory that works by itself.

mod common;

use common::*;
use ff_api::*;
use ff_content::How;

/// The game, and where it began: benches go up there, on ground that is nobody's.
struct Robot(Game, ff_base::Pos);

impl Robot {
    /// Gets the bag to hold `n` of an item: from the ground, or by hand from other things.
    fn get(&mut self, id: &str, n: u32) {
        let item = self.0.item(id);
        if self.0.has(id) >= n {
            return;
        }
        if let Some((deposit, at)) = self.0.deposit(item) {
            self.0.walk(at.x, at.z - 5500); // beside whatever may stand on it
            self.0.act(PlayerCommand::Mine { deposit });
            while self.0.has(id) < n {
                self.0.run(60);
            }
            return;
        }
        let c = self.0.w.content().clone();
        let mut by_hand = c.recipes.iter().enumerate().filter(|(_, r)| r.by_hand && r.outputs[0].0 == item);
        // The plain recipe carries the name of what it makes.
        let plain = by_hand.clone().find(|(_, r)| r.id == id);
        let made = plain.or_else(|| by_hand.next()).unwrap_or_else(|| panic!("{id}"));
        let (recipe, r) = (ff_content::RecipeId(made.0 as u16), made.1);
        let times = (n - self.0.has(id)).div_ceil(r.outputs[0].1);
        let inputs: Vec<(&str, u32)> =
            r.inputs.iter().map(|(i, n)| (c.item(*i).unwrap().id.as_str(), n * times)).collect();
        self.get_all(&inputs);
        let bench = r.hand_at.map(|at| self.put_up_a_bench(at, &inputs));
        for part in (0..times).step_by(100) {
            let times = (times - part).min(100) as u16;
            self.0.act(PlayerCommand::CraftByHand { recipe, times });
        }
        while self.0.has(id) < n {
            self.0.run(60);
        }
        if let Some(entity) = bench {
            self.0.act(PlayerCommand::Remove { entity });
        }
    }

    /// Hands alone get only sticks and loose stones. Those make the first axe and pickaxe.
    fn first_tools(&mut self) {
        for (at, loose, n) in [("oak_log", "stick", 10), ("iron_ore", "loose_stone", 13)] {
            let (deposit, pos) = self.0.deposit(self.0.item(at)).unwrap();
            self.0.walk(pos.x, pos.z - 5500);
            self.0.act(PlayerCommand::Mine { deposit });
            self.0.run(60 * n + 5);
            assert!(self.0.has(loose) >= n && self.0.has(at) == 0);
        }
        for id in ["stone_axe", "stone_pick"] {
            self.get(id, 1);
        }
    }

    /// Some things are made only at their bench: puts one up where it stands, to be taken down again, with what the
    /// recipe takes still in the bag beside it.
    fn put_up_a_bench(&mut self, at: ff_content::MachineId, inputs: &[(&str, u32)]) -> EntityId {
        let c = self.0.w.content().clone();
        let bench = c.machine(at).unwrap();
        let mut wanted: Vec<(&str, u32)> = inputs.to_vec();
        for (item, n) in &bench.build_cost {
            let id = c.item(*item).unwrap().id.as_str();
            match wanted.iter_mut().find(|(i, _)| *i == id) {
                Some(w) => w.1 += n,
                None => wanted.push((id, *n)),
            }
        }
        self.get_all(&wanted);
        self.0.walk(self.1.x, self.1.z);
        let at = self.0.pos();
        self.0.place(&bench.id, at.x + 2000, at.z, 0)
    }

    /// Making one thing can use up another, so it goes round until all are there.
    fn get_all(&mut self, items: &[(&str, u32)]) {
        while let Some((id, n)) = items.iter().find(|(id, n)| self.0.has(id) < *n) {
            self.get(id, *n);
        }
    }

    fn reach(&mut self, id: &str) {
        let unlock = self.0.unlock(id);
        let c = self.0.w.content().clone();
        let cost = &c.unlock(unlock).unwrap().cost;
        let cost: Vec<(&str, u32)> = cost.iter().map(|(i, n)| (c.item(*i).unwrap().id.as_str(), *n)).collect();
        self.get_all(&cost);
        for (item, amount) in cost {
            let item = self.0.item(item);
            self.0.act(PlayerCommand::GiveForUnlock { unlock, item, amount });
        }
        assert!(self.0.w.progress().team(TeamId(0)).unwrap().unlocked().contains(&unlock));
        assert!(self.0.w.take_events().contains(&Event::Unlocked { unlock }));
    }
}

#[test]
fn from_bare_hands_to_a_working_factory() {
    let g = Game::new(real_content());
    let home = g.pos();
    let mut r = Robot(g, home);
    let c = r.0.w.content().clone();
    assert!(r.0.w.players().get(r.0.me).unwrap().bag.slots().iter().all(Option::is_none));

    r.first_tools();
    for unlock in ["first_tools", "the_first_field", "fire_and_iron", "first_mine", "moving_goods"] {
        r.reach(unlock);
        r.0.assert_balanced();
    }

    // Logs from a lodge go to a bench, planks from there to a chest. A horse mill turns both.
    r.get_all(&[
        ("barley", 60),
        ("peg", 40),
        ("rope", 6),
        ("iron_strap", 4),
        ("nail", 20),
        ("timber_beam", 20),
        ("iron_bar", 5),
        ("plank", 85),
    ]);
    let (_, grove) = r.0.deposit(r.0.item("oak_log")).unwrap();
    // The flat place around the grove is just large enough.
    let (x, z) = (grove.x, grove.z - 4000);
    r.0.walk(x + 9000, z + 8000);
    let lodge = r.0.place("foresters_lodge", x, z, 0);
    let bench = r.0.place("shaping_bench", x, z + 12_000, 0);
    let chest = r.0.place("chest", x, z + 19_000, 0);
    let mill = r.0.place("horse_mill", x + 12_500, z, 0);
    r.0.connect("belt_1", port(lodge, 0), port(bench, 0));
    r.0.connect("belt_1", port(bench, 1), port(chest, 0));
    r.0.connect("shaft_1", port(mill, 1), port(lodge, 2));
    r.0.connect("shaft_1", port(lodge, 1), port(bench, 2));
    r.0.walk(x + 7000, z + 8000);
    r.0.act(PlayerCommand::SetRecipe { entity: bench, recipe: Some(r.0.recipe("plank")) });
    r.0.act(PlayerCommand::Put { entity: mill, item: r.0.item("barley"), amount: 60 });

    r.0.run(60 * 120);
    let made = r.0.inside(chest, "plank");
    assert!(made >= 50, "{made} planks in two minutes");
    r.0.assert_balanced();

    let (plank, before) = (r.0.item("plank"), r.0.has("plank"));
    r.0.walk(x + 4000, z + 18_000);
    let made = r.0.inside(chest, "plank").min(100);
    r.0.act(PlayerCommand::Take { entity: chest, item: plank, amount: made });
    assert_eq!(r.0.has("plank"), before + made);

    // The planks are a first part of a later unlock.
    let unlock = r.0.unlock("stone_and_lime");
    r.0.act(PlayerCommand::GiveForUnlock { unlock, item: plank, amount: made });
    let goal = ff_progress::Goal::Unlock(unlock);
    let wanted = r.0.w.progress().wants(&c, TeamId(0), goal).unwrap();
    let all = c.unlock(unlock).unwrap().cost.iter().find(|(i, _)| *i == plank).unwrap().1;
    let left = wanted.iter().find(|(i, _)| *i == plank).map_or(0, |(_, n)| *n);
    assert_eq!(left, all - made);
    r.0.assert_balanced();

    // Everything can be taken down again, and nothing is lost.
    for entity in [lodge, bench, mill] {
        r.0.act(PlayerCommand::Remove { entity });
    }
    assert_eq!(r.0.w.building().all().count(), 1, "the lines went with the machines");
    r.0.assert_balanced();
    println!("{} minutes of play", r.0.w.step() / 3600);
}

#[test]
fn all_stages_can_be_reached_by_part_deliveries() {
    let mut g = Game::new(easy_content(false));
    let c = g.w.content().clone();
    let mut reached = vec![];
    while !g.w.progress().team(TeamId(0)).unwrap().finished() {
        let wanted = g.w.progress().wants(&c, TeamId(0), ff_progress::Goal::Stage).unwrap();
        let (item, n) = wanted[0];
        let id = &c.item(item).unwrap().id;
        if g.has(id) == 0 {
            g.conjure(&[id]);
        }
        g.w.take_events();
        g.act(PlayerCommand::GiveForStage { item, amount: n.min(g.has(id)).min(5) });
        reached.extend(g.w.take_events_with_audience());
    }
    let team = Audience::Team { team: TeamId(0) };
    let mut stages: Vec<_> = c.stages.iter().map(|s| (s.order, c.find_stage(&s.id).unwrap())).collect();
    stages.sort();
    let mut expected: Vec<Event> = stages[1..].iter().map(|(_, stage)| Event::StageReached { stage: *stage }).collect();
    expected.push(Event::Finished {});
    assert_eq!(reached, expected.into_iter().map(|e| (team.clone(), e)).collect::<Vec<_>>());
    assert_eq!(
        g.attempt(PlayerCommand::GiveForStage { item: ff_content::ItemId(0), amount: 0 }),
        Err(Refusal::Invalid {})
    );
    g.assert_balanced();
    assert!(c.unlocks.iter().any(|u| u.how != How::Start));
}
