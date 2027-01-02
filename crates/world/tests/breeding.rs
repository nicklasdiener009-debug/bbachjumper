//! Two players breed horses at a stud fold: what the foal takes after, who may do what with it,
//! and that no item is ever copied or lost.

mod common;

use common::*;
use ff_api::*;

struct Stud {
    g: Game,
    ben: PlayerId,
    fold: EntityId,
    parents: [EntityId; 2],
}

fn horses(g: &Game) -> Vec<EntityId> {
    g.w.animals().all().map(|(id, _)| id).collect()
}

fn build(g: &mut Game, id: &str, x: i32, z: i32) -> EntityId {
    let kind = kind(g.w.content(), id);
    let pos = floor(&g.w, size(g.w.content(), &kind).unwrap(), x, z, 0);
    g.act(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) });
    match id {
        "riding_horse" => *horses(g).last().unwrap(),
        _ => g.newest(),
    }
}

/// Ada and Ben in one team. A stud fold and two bought horses beside it, no fodder in it yet.
fn stud() -> Stud {
    let mut content = easy_content(true);
    for (id, value) in [("breed_grow_seconds", 60), ("breed_rest_seconds", 120)] {
        assert!(content.balance.insert(id.into(), value).is_some(), "{id}");
    }
    let mut g = Game::new(content);
    let ben = g.join("Ben", 0);
    let costs = [("stud_fold", true), ("riding_horse", false)];
    let needed: Vec<String> = costs
        .into_iter()
        .flat_map(|(id, machine)| {
            let c = g.w.content();
            let cost = match machine {
                true => c.machine(c.find_machine(id).unwrap()).unwrap().build_cost.clone(),
                false => c.transport(c.find_transport(id).unwrap()).unwrap().build_cost.clone(),
            };
            cost.into_iter().map(|(i, _)| c.item(i).unwrap().id.clone()).collect::<Vec<_>>()
        })
        .collect();
    needed.iter().for_each(|id| g.conjure(&[id]));
    let at = g.pos();
    let fold = build(&mut g, "stud_fold", at.x, at.z + 5000);
    let parents = [-2000, 2000].map(|x| build(&mut g, "riding_horse", at.x + x, at.z));
    g.assert_balanced();
    Stud { g, ben, fold, parents }
}

impl Stud {
    fn fodder(&mut self, amount: u32) {
        while self.g.has("fodder") < amount {
            self.g.conjure(&["fodder"]);
        }
        let item = self.g.item("fodder");
        self.g.act(PlayerCommand::Put { entity: self.fold, item, amount });
    }
    /// The one that was born, if one was.
    fn foal(&self) -> Option<EntityId> {
        horses(&self.g).into_iter().find(|id| !self.parents.contains(id))
    }
    fn born(&mut self) -> EntityId {
        self.fodder(30);
        self.g.run(120);
        self.foal().expect("no foal")
    }
}

#[test]
fn two_horses_and_fodder_give_a_foal_that_takes_after_them() {
    let mut s = stud();
    s.g.run(300);
    assert_eq!(s.foal(), None, "without fodder");
    s.fodder(29);
    s.g.run(300);
    assert_eq!(s.foal(), None, "with too little");
    s.fodder(31);
    s.g.w.take_events();
    s.g.run(60);
    let foal = s.foal().expect("no foal");
    let told = s.g.w.take_events();
    assert!(told.contains(&Event::Foaled { entity: foal }));
    assert_eq!(s.g.inside(s.fold, "fodder"), 30);
    let animals = s.g.w.animals();
    assert!(animals.is_young(foal) && animals.is_bred(foal));
    let traits = animals.traits(foal);
    let all = [traits.pace, traits.hardy, traits.load];
    assert!(all.iter().all(|t| (100..=110).contains(t)), "{all:?}");
    s.g.assert_balanced();
    // The parents rest, though there is fodder for one more.
    s.g.run(60 * 60);
    assert_eq!(horses(&s.g).len(), 3);
    // It saves and goes on the same.
    let mut again = loaded(&s.g.w, &s.g.w.sections()).unwrap();
    assert_eq!(again.animals(), s.g.w.animals());
    for _ in 0..61 * 60 {
        again.advance();
        s.g.w.advance();
    }
    assert!(again.sections() == s.g.w.sections());
    assert_eq!(horses(&s.g).len(), 4, "rested, they have another");
    s.g.assert_balanced();
}

#[test]
fn a_foal_is_neither_ridden_nor_loaded_until_grown_and_gives_nothing_back() {
    let mut s = stud();
    let foal = s.born();
    let at = s.g.w.animals().get(foal).unwrap().pos;
    s.g.walk(at.x, at.z - 1500);
    s.g.conjure(&["plank"]);
    let plank = s.g.item("plank");
    let load = PlayerCommand::Put { entity: foal, item: plank, amount: 1 };
    let ride = PlayerCommand::Mount { entity: foal };
    assert_eq!(s.g.attempt(load.clone()), Err(Refusal::NotPossibleHere {}));
    assert_eq!(s.g.attempt(ride.clone()), Err(Refusal::Busy {}));
    s.g.run(60 * 60);
    assert!(!s.g.w.animals().is_young(foal));
    s.g.act(load);
    // Ben rides what Ada bred.
    let me = std::mem::replace(&mut s.g.me, s.ben);
    s.g.walk(at.x, at.z - 1500);
    s.g.act(ride);
    s.g.act(PlayerCommand::Dismount {});
    s.g.me = me;
    // Given back, only what it carried comes back: nobody paid for it.
    let bag = |s: &Stud| s.g.w.players().get(s.g.me).unwrap().bag.clone();
    let before = bag(&s);
    s.g.walk(at.x, at.z - 1500);
    s.g.act(PlayerCommand::Remove { entity: foal });
    let after = bag(&s);
    for (id, item) in s.g.w.content().items.iter().enumerate() {
        let id = ff_content::ItemId(id as u16);
        assert_eq!(after.count(id), before.count(id) + u32::from(id == plank), "{}", item.id);
    }
    assert_eq!(s.g.w.animals().get(foal), None);
    s.g.assert_balanced();
}

#[test]
fn a_horse_that_is_ridden_or_far_off_breeds_nothing() {
    let mut s = stud();
    let at = s.g.w.animals().get(s.parents[0]).unwrap().pos;
    s.g.walk(at.x, at.z - 1500);
    s.g.act(PlayerCommand::Mount { entity: s.parents[0] });
    s.fodder(30);
    s.g.run(600);
    assert_eq!(s.foal(), None);
    s.g.act(PlayerCommand::Dismount {});
    s.g.run(120);
    assert!(s.foal().is_some());
}

#[test]
fn a_faster_horse_covers_more_ground() {
    let s = stud();
    let c = s.g.w.content().clone();
    let rules = ff_animals::Rules::new(&c, 1).unwrap();
    let kind = s.g.w.animals().get(s.parents[0]).unwrap().kind;
    let plain = rules.limits(&c, kind);
    assert_eq!(plain.paced(100), plain);
    assert!(plain.paced(140).fastest > plain.fastest);
    // Traits of a line are bounded, and what a line has least of gives way.
    let breeding = ff_animals::Breeding::new(&c);
    let mut line = ff_animals::Traits::default();
    for n in 0..60 {
        let fast = ff_animals::Traits { pace: line.pace, ..line };
        line = breeding.child(fast, line, n);
        let sum: u32 = [line.pace, line.hardy, line.load].iter().map(|t| u32::from(*t) - 100).sum();
        assert!(sum <= 60 && line.pace <= 140, "{line:?}");
    }
    assert!(line.pace > 100 || line.hardy > 100 || line.load > 100);
    s.g.assert_balanced();
}
