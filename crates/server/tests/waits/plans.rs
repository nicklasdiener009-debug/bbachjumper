//! Areas, copies and steps back with two players on a real server, also over bad lines.

use crate::common::*;
use ff_api::*;
use ff_base::Pos;
use ff_client_core::{key, Choice, End, Fingers, Fittings, Left, Part, Rope, Run, Section, Setting, Shape, Tie};
use ff_content::{ItemId, StructureId};
use ff_net::clockwork::Relay;
use ff_net::relay::{Profile, AWFUL, MOBILE};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;

/// A player who looks down from above at a place this far east and north of the start.
struct Hands {
    who: usize,
    held: u32,
    start: [f64; 3],
    at: [f64; 2],
}

impl Hands {
    fn new(s: &Stage, who: usize) -> Self {
        Self { who, held: 0, start: s.players[who].client.me().feet, at: [0.0, 5000.0] }
    }

    fn frame(&mut self, s: &mut Stage, held: u32) {
        s.frame();
        let eye = [self.start[0] + self.at[0], self.start[1] + 12_000.0, self.start[2] + self.at[1] - 100.0];
        let fingers = Fingers { held, pressed: held & !self.held, raise: 0 };
        self.held = held;
        s.players[self.who].client.handle(eye, [0.0, -120.0, 1.0], Some(fingers), 1.0 / 60.0);
    }

    fn press(&mut self, s: &mut Stage, key: u32) {
        self.frame(s, key);
        self.frame(s, 0);
    }

    fn pull(&mut self, s: &mut Stage, from: [f64; 2], to: [f64; 2]) {
        self.at = from;
        self.frame(s, 0);
        self.frame(s, key::PLACE);
        self.at = to;
        self.frame(s, key::PLACE);
        self.frame(s, 0);
    }
}

fn floors(s: &Stage) -> Vec<(EntityId, Shape)> {
    let all = s.server().game().world.building().all();
    all.map(|(e, b)| (e, b.shape.clone())).collect()
}

fn known(s: &Stage, who: usize) -> Vec<(EntityId, Shape)> {
    s.players[who].client.building().all().map(|(e, b)| (e, b.shape.clone())).collect()
}

fn bag(s: &Stage, who: usize) -> BTreeMap<ItemId, u32> {
    let player = s.players[who].client.me().player.unwrap();
    let mut sum = BTreeMap::new();
    let world = &s.server().game().world;
    let slots = world.players().get(player).unwrap().bag.slots();
    slots.iter().flatten().for_each(|i| *sum.entry(i.item).or_default() += i.amount);
    sum
}

fn quiet(s: &Stage, who: usize) -> bool {
    s.players[who].client.left() == Left::default() && known(s, who) == floors(s)
}

fn a_floor_together(name: &str, line: Option<Profile>) {
    let mut s = Stage::clocked(name);
    let relay = line.map(|p| Relay::start(s.server().address(), p, 21));
    let direct = s.invitation();
    let secret = direct.split_once('#').unwrap().1.to_string();
    let ada = s.join_at(&relay.as_ref().map_or(direct, |r| format!("{}#{secret}", r.address)), "Ada", 0);
    let bob = s.join("Bob", 0);
    s.conjure(ada, &["plank", "plank", "plank", "peg", "nail", "timber_beam", "iron_strap"]);
    let before = bag(&s, ada);
    let floor = s.content.structures.iter().position(|d| d.id == "plank_floor").unwrap();
    let wide = f64::from(s.content.structures[floor].size.x);
    let floor = Choice::Block(BuildKind::Structure { id: StructureId(floor as u16) });

    // An area of twelve while the line breaks in the middle of it.
    let mut hands = Hands::new(&s, ada);
    s.players[ada].client.hold(Some(floor));
    s.players[ada].client.raise(2);
    hands.pull(&mut s, [0.0, 5000.0], [3.0 * wide, 5000.0 + 2.0 * wide]);
    if let Some(r) = &relay {
        r.switches.cut.store(true, Ordering::Relaxed);
        s.run(60 * 8);
        r.switches.cut.store(false, Ordering::Relaxed);
    }
    s.until(90, "a floor of twelve", |s| floors(s).len() == 12 && quiet(s, ada) && quiet(s, bob));
    let first = floors(&s);

    // A copy of four beside it. The other one takes one of them away before it is taken back.
    hands.press(&mut s, key::COPY);
    hands.pull(&mut s, [-wide / 2.0, 5000.0 - wide / 2.0], [1.4 * wide, 5000.0 + 1.4 * wide]);
    let copy = s.players[ada].client.grip().choice().cloned();
    let Some(Choice::Section(copy)) = copy else { panic!("{copy:?}") };
    assert_eq!(copy.parts.len(), 4);
    hands.at = [-2.0 * wide, 5000.0];
    hands.frame(&mut s, 0);
    hands.press(&mut s, key::PLACE);
    s.until(60, "a copy of four", |s| floors(s).len() == 16 && quiet(s, ada) && quiet(s, bob));
    let stolen = floors(&s).iter().map(|f| f.0).max().unwrap();
    s.act(bob, PlayerCommand::Remove { entity: stolen });
    hands.press(&mut s, key::UNDO);
    s.until(60, "the copy gone again", |s| floors(s) == first && quiet(s, ada) && quiet(s, bob));

    // And all of it. What Bob took is in his bag, nothing is lost and nothing doubled.
    hands.press(&mut s, key::UNDO);
    s.until(60, "nothing left", |s| floors(s).is_empty() && quiet(s, ada) && quiet(s, bob));
    let mut together = bag(&s, ada);
    bag(&s, bob).into_iter().for_each(|(item, n)| *together.entry(item).or_default() += n);
    assert_eq!(together, before);
    hands.press(&mut s, key::REDO);
    s.until(60, "the floor again", |s| floors(s).len() == 12 && quiet(s, ada) && quiet(s, bob));

    // All of it moves, partly onto where it stood, and back again. It costs nothing.
    let shapes = |s: &Stage| {
        let mut all: Vec<String> = floors(s).iter().map(|(_, shape)| format!("{shape:?}")).collect();
        all.sort();
        all
    };
    let (stood, had) = (shapes(&s), bag(&s, ada));
    hands.press(&mut s, key::COPY);
    hands.at = [-wide / 2.0, 5000.0 - wide / 2.0];
    hands.frame(&mut s, 0);
    hands.frame(&mut s, key::PLACE | key::MANY);
    hands.at = [3.4 * wide, 5000.0 + 2.4 * wide];
    hands.frame(&mut s, key::PLACE | key::MANY);
    hands.frame(&mut s, key::MANY);
    hands.press(&mut s, key::SAME);
    hands.at = [0.5 * wide, 5000.0 + 1.5 * wide];
    hands.frame(&mut s, 0);
    hands.press(&mut s, key::PLACE);
    s.until(90, "the floor elsewhere", |s| {
        floors(s).len() == 12 && shapes(s) != stood && quiet(s, ada) && quiet(s, bob)
    });
    assert_eq!(bag(&s, ada), had);
    hands.press(&mut s, key::UNDO);
    s.until(90, "the floor where it stood", |s| shapes(s) == stood && quiet(s, ada) && quiet(s, bob));
    assert_eq!(bag(&s, ada), had);
    assert_eq!([ada, bob].map(|p| s.players[p].client.differences()), [0, 0]);
}

#[test]
fn an_area_a_copy_and_steps_back() {
    a_floor_together("plans", None);
}

#[test]
fn the_same_over_a_mobile_line() {
    a_floor_together("plans-mobile", Some(MOBILE));
}

#[test]
fn the_same_over_an_awful_line() {
    a_floor_together("plans-awful", Some(AWFUL));
}

/// Conjures until the bag holds this many.
fn stock(s: &mut Stage, who: usize, item: &str, n: u32) {
    while s.players[who].has(item) < n {
        let before = s.players[who].has(item);
        s.conjure(who, &[item]);
        s.until(20, "more goods", |s| s.players[who].has(item) > before);
    }
}

#[test]
fn a_planned_row_of_hearths_is_set_down_and_fed() {
    let mut s = Stage::new("planned-row", FAST);
    let ada = s.join("Ada", 0);
    s.join("Bob", 0);
    let c = s.content.clone();
    let machine = c.find_machine("hearth").unwrap();
    let recipe = c.find_recipe("iron_bar").unwrap();
    let find = |id| c.find_transport(id).unwrap();
    let with = Fittings { belt: find("belt_1"), splitter: find("splitter"), merger: find("merger") };
    let row = Section::row(&c, recipe, machine, 3, with).unwrap();
    // Three machines, three splitters and three mergers; their feeds and the two buses.
    assert_eq!((row.parts.len(), row.runs.len()), (9, 10));
    for (item, n) in
        [("plank", 90), ("peg", 10), ("iron_strap", 30), ("limestone", 60), ("cog_wheel", 30), ("rope", 10)]
    {
        stock(&mut s, ada, item, n);
    }

    let mut hands = Hands::new(&s, ada);
    hands.at = [0.0, 14_000.0];
    s.players[ada].client.hold(Some(Choice::Section(Arc::new(row))));
    hands.frame(&mut s, 0);
    hands.press(&mut s, key::PLACE);
    s.until(90, "the whole row", |s| floors(s).len() == 19 && quiet(s, ada));

    // Ore from a chest at the open end of the bus reaches every hearth.
    let splitter = BuildKind::Junction { id: with.splitter };
    let mut entrances: Vec<(Pos, EntityId)> = floors(&s)
        .into_iter()
        .filter_map(|(e, shape)| match shape {
            Shape::Block { kind, pos, .. } if kind == splitter => Some((pos, e)),
            _ => None,
        })
        .collect();
    entrances.sort_by_key(|(pos, _)| pos.x);
    let (at, first) = entrances[0];
    let chest = c.find_machine("chest").unwrap();
    let chest = PlayerCommand::Place {
        kind: BuildKind::Machine { id: chest },
        pos: Pos::new(at.x - 5000, at.y, at.z),
        turn: QuarterTurn::new(1),
    };
    let chest = s.build(ada, chest);
    let from = PortRef { entity: chest, port: 1 };
    let to = PortRef { entity: first, port: 0 };
    s.act(ada, PlayerCommand::PlaceLine { kind: with.belt, from, to, via: vec![] });
    stock(&mut s, ada, "iron_ore", 30);
    // To the chest, to put it in by hand.
    for _ in 0..60 * 30 {
        let me = s.players[ada].client.me().pos;
        let (x, z) = (f64::from(at.x - 5000 - me.x), f64::from(at.z - 3000 - me.z));
        if x.hypot(z) < 500.0 {
            break;
        }
        let part = 127.0 / x.hypot(z).max(1.0);
        s.players[ada].client.send(walk((x * part) as i8, (z * part) as i8));
        s.run(1);
    }
    s.players[ada].client.send(walk(0, 0));
    s.run(60);
    let n = s.players[ada].has("iron_ore");
    let put = s.players[ada].put(chest, "iron_ore", n);
    s.act(ada, put);
    let hearths: Vec<EntityId> = floors(&s)
        .into_iter()
        .filter_map(|(e, shape)| match shape {
            Shape::Block { kind: BuildKind::Machine { id }, .. } if id == machine => Some(e),
            _ => None,
        })
        .collect();
    assert_eq!(hearths.len(), 3);
    s.until(90, "ore in every hearth", |s| hearths.iter().all(|h| s.players[ada].inside(*h, "iron_ore") > 0));
}

/// A bus is copied, pulled into three copies that join by themselves, and paid from a chest that
/// is emptied with the use key: first for one copy, then for what is still to come.
#[test]
fn copies_join_and_a_chest_pays_for_them() {
    let mut s = Stage::new("joined-copies", FAST);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let c = s.content.clone();
    let (belt, splitter) = (c.find_transport("belt_1").unwrap(), c.find_transport("splitter").unwrap());
    let chest = {
        let me = s.players[ada].client.me().pos;
        build_paid(&mut s, ada, "chest", me.x, me.z + 2500)
    };
    for (item, n) in [("cog_wheel", 12), ("plank", 40), ("rope", 10)] {
        stock(&mut s, ada, item, n);
        let all = s.players[ada].has(item);
        let put = s.players[ada].put(chest, item, all);
        s.act(ada, put);
    }
    let stood = floors(&s);
    let cogs = |s: &Stage| s.players[ada].has("cog_wheel") + s.players[ada].inside(chest, "cog_wheel");
    let had = cogs(&s);
    let moved = |s: &Stage, i: &str| s.players[ada].has(i) == 0 && s.players[ada].inside(chest, i) > 0;
    s.until(20, "all of it in the chest", |s| ["plank", "cog_wheel", "rope"].iter().all(|i| moved(s, i)));

    // Two splitters with a belt between them, as a copy would hold them.
    let part = |x| Part {
        kind: BuildKind::Junction { id: splitter },
        pos: Pos::new(x, 0, 0),
        turn: 1,
        set: Setting::default(),
        was: None,
    };
    let port = |i: usize| c.transport(splitter).unwrap().ports[i].pos.quarter_turns(1);
    let points = vec![port(2), port(0).plus(Pos::new(4000, 0, 0))];
    let run = Run { kind: belt, from: End::Part(0, 2), to: End::Part(1, 0), points, was: None };
    let bus = Section { parts: vec![part(0), part(4000)], runs: vec![run], ropes: vec![] };
    let mut hands = Hands::new(&s, ada);
    s.players[ada].client.hold(Some(Choice::Section(Arc::new(bus))));

    hands.at = [0.0, 2500.0];
    hands.frame(&mut s, 0);
    hands.press(&mut s, key::USE);
    s.until(20, "enough for one copy", |s| s.players[ada].has("cog_wheel") == 4 && s.players[ada].has("rope") > 0);

    hands.pull(&mut s, [-8000.0, 7000.0], [8000.0, 7000.0]);
    s.until(30, "the first copy", |s| floors(s).len() >= stood.len() + 2 && s.players[ada].has("cog_wheel") == 0);
    assert_eq!(s.players[ada].client.left().why, Some(Refusal::NotEnoughItems {}));
    hands.at = [0.0, 2500.0];
    hands.frame(&mut s, 0);
    hands.press(&mut s, key::USE);
    // Six splitters, the three belts of the copies and two that joined them.
    let whole = stood.len() + 6 + 5;
    s.until(60, "three copies as one bus", |s| floors(s).len() == whole && quiet(s, ada) && quiet(s, bob));

    // Bob sees the same, and one step back takes all of it away again.
    s.players[ada].client.hold(None);
    hands.press(&mut s, key::UNDO);
    s.until(60, "only the chest", |s| floors(s) == stood && quiet(s, ada) && quiet(s, bob));
    s.until(20, "all cog wheels back", |s| cogs(s) == had);
    assert_eq!([ada, bob].map(|p| s.players[p].client.differences()), [0, 0]);
}

/// Where things are raised by hand: a floor larger than a team may set out at once, raised with the key held, and
/// steps back that never wait for somebody's hammer.
#[test]
fn a_plan_of_outlines_loses_nothing_and_goes_back() {
    let mut content = easy_content();
    content.balance.insert("raise_by_hand".into(), 1);
    content.balance.insert("tools_needed".into(), 0);
    content.balance.insert("raise_most".into(), 2);
    let mut s = Stage::with("outlines", REAL, content).on_the_clock();
    let ada = s.join("Ada", 0);
    let floor = StructureId(s.content.structures.iter().position(|f| f.id == "plank_floor").unwrap() as u16);
    let outlines = |s: &Stage| s.server().game().world.outlines().len();
    let mut hands = Hands::new(&s, ada);
    s.players[ada].client.hold(Some(Choice::Block(BuildKind::Structure { id: floor })));
    hands.pull(&mut s, [0.0, 3000.0], [0.0, 13_000.0]);
    s.until(20, "as many outlines as there may be", |s| outlines(s) == 2);
    let waits = 2;
    // Long enough for a wish that fails to be given up.
    s.run(60 * 12);
    let left = s.players[ada].client.left();
    assert_eq!((left.parts.len(), left.why), (waits, Some(Refusal::NoRoom {})), "{:?}", s.players[ada].notes);

    // Raised with the key held: the ones that wait come after it.
    s.players[ada].client.hold(None);
    s.conjure(ada, &["plank", "peg", "nail", "oak_log"]);
    hands.at = [0.0, 3000.0];
    for _ in 0..60 * 4 {
        hands.frame(&mut s, key::USE);
    }
    hands.frame(&mut s, 0);
    assert!(!floors(&s).is_empty(), "one stands");
    s.until(20, "the next outline", |s| {
        outlines(s) + floors(s).len() > 2 && s.players[ada].client.left().parts.len() < waits
    });

    // One key takes the whole plan back, what stands and what doesn't.
    hands.press(&mut s, key::UNDO);
    s.until(20, "all of it gone", |s| outlines(s) == 0 && floors(s).is_empty() && quiet(s, ada));

    // Two chests stand and are taken away one after the other. A step back puts both up again, as their goods are in the bag.
    s.conjure(ada, &["plank", "peg"]);
    let at = s.players[ada].client.me().pos;
    for x in [-4000, 4000] {
        let place = s.players[ada].placing("chest", at.x + x, at.z);
        s.act(ada, place);
        // With all its goods in the bag it stands at once.
        assert_eq!(outlines(&s), 0);
    }
    let both = floors(&s).len();
    s.players[ada].client.hold(Some(Choice::Remove));
    for x in [-4000.0, 4000.0] {
        hands.at = [x, 0.0];
        hands.frame(&mut s, 0);
        let left = floors(&s).len();
        for _ in 0..90 {
            hands.frame(&mut s, key::PLACE);
        }
        hands.frame(&mut s, 0);
        s.until(10, "a chest gone", |s| floors(s).len() < left);
    }
    hands.press(&mut s, key::UNDO);
    hands.press(&mut s, key::UNDO);
    s.until(20, "both chests", |s| floors(s).len() == both && quiet(s, ada));
    // And forth again: they are taken away.
    hands.press(&mut s, key::REDO);
    hands.press(&mut s, key::REDO);
    s.until(20, "none", |s| floors(s).len() == both - 2 && outlines(s) == 0);
}

/// A copy brings its ropes and what its gate waits for, and the other player has them too.
#[test]
fn a_pasted_copy_is_wired_for_both() {
    let mut s = Stage::with("wired_copy", FAST, easy_content());
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let c = s.content.clone();
    let find = |id| c.find_transport(id).unwrap();
    let part = |id, x, signal| Part {
        kind: BuildKind::Junction { id: find(id) },
        pos: Pos::new(x, 0, 0),
        turn: 0,
        set: Setting { signal, ..Setting::default() },
        was: None,
    };
    for id in ["signal_lever", "signal_gate"] {
        for (item, n) in &c.transport(find(id)).unwrap().build_cost {
            stock(&mut s, ada, &c.item(*item).unwrap().id, *n);
        }
    }
    let copy = Section {
        parts: vec![part("signal_lever", 0, None), part("signal_gate", 3000, Some(Signal::Any {}))],
        ropes: vec![Rope { from: Tie::Part(0), to: 1 }],
        ..Section::default()
    };
    let mut hands = Hands::new(&s, ada);
    s.players[ada].client.hold(Some(Choice::Section(Arc::new(copy))));
    hands.frame(&mut s, 0);
    hands.press(&mut s, key::PLACE);
    let wired = |s: &Stage, who: usize| {
        let client = &s.players[who].client;
        client.building().all().any(|(e, _)| {
            client.signals(e).is_some_and(|x| x.signal == Some(Signal::Any {}) && x.inputs.len() == 1 && x.on)
        })
    };
    s.until(60, "both see the rope", |s| wired(s, ada) && wired(s, bob) && quiet(s, ada));
    assert_eq!([ada, bob].map(|p| s.players[p].client.differences()), [0, 0]);
}
