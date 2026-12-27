//! Copying, pasting, areas and steps back, with the keys and without a server.

use ff_api::{BuildKind, EntityId, Ground, PlayerCommand, QuarterTurn, Signal};
use ff_base::Pos;
use ff_client_core::*;
use ff_content::StructureId;
use std::sync::Arc;

const FRAME: u64 = 16_667;

struct Hands {
    c: Client,
    held: u32,
    /// Seen from above, a little to the south of it.
    at: [f64; 2],
    felt: Vec<Felt>,
}

impl Hands {
    fn new() -> Self {
        let mut c = Client::offline(Arc::new(content().unwrap()));
        c.update(FRAME);
        let feet = c.me().feet;
        Self { c, held: 0, at: [feet[0], feet[2] + 5000.0], felt: vec![] }
    }

    fn frame(&mut self, held: u32) -> Sight {
        self.c.update(FRAME);
        let up = self.c.me().feet[1] + 12_000.0;
        let fingers = Fingers { held, pressed: held & !self.held, raise: 0 };
        self.held = held;
        let (sight, felt) =
            self.c.handle([self.at[0], up, self.at[1] - 100.0], [0.0, -120.0, 1.0], Some(fingers), 1.0 / 60.0);
        self.felt.extend(felt);
        sight
    }

    fn press(&mut self, key: u32) {
        self.frame(key);
        self.frame(0);
    }

    fn rest(&mut self, seconds: u32) {
        (0..seconds * 60).for_each(|_| _ = self.frame(0));
    }

    /// From here to there with the button down.
    fn pull(&mut self, east: f64, north: f64, with: u32) {
        self.frame(with);
        self.frame(with | key::PLACE);
        self.at = [self.at[0] + east, self.at[1] + north];
        self.frame(with | key::PLACE);
        self.frame(with);
        self.frame(0);
    }

    fn structure(&self, id: &str) -> Choice {
        let n = self.c.content().structures.iter().position(|s| s.id == id).unwrap();
        Choice::Block(BuildKind::Structure { id: StructureId(n as u16) })
    }

    fn all(&self) -> Vec<(EntityId, Shape)> {
        self.c.building().all().map(|(e, b)| (e, b.shape.clone())).collect()
    }

    /// What stands, without its names: kind, place and turn, or kind and way.
    fn picture(&self) -> Vec<String> {
        let mut all: Vec<String> = self
            .all()
            .into_iter()
            .map(|(e, s)| match s {
                Shape::Block { kind, pos, turn } => {
                    format!("{kind:?} {pos:?} {turn} {:?}", self.c.machine(e).and_then(|m| m.recipe))
                }
                Shape::Line { kind, points, .. } => format!("{kind:?} {points:?}"),
            })
            .collect();
        all.sort();
        all
    }

    fn act(&mut self, command: PlayerCommand) {
        let number = self.c.send(command);
        self.c.update(FRAME);
        let notes = self.c.notes();
        assert!(notes.contains(&Note::Done { number }), "{notes:?}");
    }

    fn machine(&mut self, id: &str, east: i32, north: i32) -> EntityId {
        let feet = self.c.me().pos;
        let kind = BuildKind::Machine { id: self.c.content().find_machine(id).unwrap() };
        let pos = Pos::new(feet.x + east, feet.y + 500, feet.z + north);
        self.act(PlayerCommand::Place { kind, pos, turn: QuarterTurn::default() });
        self.all().last().unwrap().0
    }

    /// A hearth between two chests, with its belts and a recipe.
    fn little_factory(&mut self) {
        let recipe = {
            let c = self.c.content();
            let hearth = c.find_machine("hearth").unwrap();
            c.recipes.iter().position(|r| r.machines.contains(&hearth)).unwrap()
        };
        let (a, b) = (self.machine("hearth", 0, 8000), self.machine("chest", 0, 14_500));
        self.act(PlayerCommand::SetRecipe { entity: a, recipe: Some(ff_content::RecipeId(recipe as u16)) });
        let belt = self.c.content().find_transport("belt_1").unwrap();
        // By looking at one and then at the other, from the south.
        self.c.hold(Some(Choice::Line(belt)));
        for entity in [a, b] {
            let around = self.c.building().solid(entity).unwrap();
            let middle = |a: i32, b: i32| f64::from(a + (b - a) / 2);
            let (x, y) = (middle(around.low.x, around.high.x), f64::from(around.high.y));
            self.c.look([x, y + 3000.0, f64::from(around.low.z) - 4000.0], [0.0, -4000.0, 4500.0]);
            self.c.click();
        }
        self.c.update(FRAME);
        self.c.hold(None);
        assert_eq!(self.c.building().removal(b).len(), 2, "a belt: {:?}", self.c.notes());
    }
}

#[test]
fn the_use_key_gets_on_a_horse_and_off_again() {
    let mut me = Hands::new();
    let feet = me.c.me().pos;
    let id = me.c.content().find_transport("riding_horse").unwrap();
    let (x, z) = (feet.x, feet.z + 1800);
    let y = [-700, 0, 700].map(|a| [-700, 0, 700].map(|b| me.c.land().height(x + a, z + b)));
    let pos = Pos::new(x, y.into_iter().flatten().max().unwrap(), z);
    me.act(PlayerCommand::Place { kind: BuildKind::Vehicle { id }, pos, turn: QuarterTurn::default() });
    let horse = me.c.vehicles()[0].entity;
    // From the player's own eyes, looking ahead and down at it; the second time anywhere.
    // What a hint on screen would offer, before the key is pressed.
    let would = |me: &mut Hands, way: [f64; 3]| {
        let at = me.c.me().feet;
        me.c.handle([at[0], at[1] + 1700.0, at[2]], way, Some(Fingers::default()), 0.0).0.use_would
    };
    assert_eq!(would(&mut me, [0.0, -600.0, 1800.0]), Use::GetOn);
    // A click opens what it carries.
    let click = |me: &mut Hands, way: [f64; 3]| {
        let at = me.c.me().feet;
        let fingers = Fingers { held: key::PLACE, pressed: key::PLACE, raise: 0 };
        me.c.handle([at[0], at[1] + 1700.0, at[2]], way, Some(fingers), 0.0).1
    };
    assert!(click(&mut me, [0.0, -600.0, 1800.0]).contains(&Felt::Uses(horse)));
    assert!(!click(&mut me, [1.0, -1.0, 0.0]).contains(&Felt::Uses(horse)), "looking away");
    let eyes = |me: &mut Hands| me.c.eyes(5.0, 0.0, 0).height - me.c.me().feet[1] / 1000.0;
    let on_foot = eyes(&mut me);
    let press = |me: &mut Hands, way: [f64; 3]| {
        for pressed in [key::USE, 0] {
            let at = me.c.me().feet;
            me.c.handle([at[0], at[1] + 1700.0, at[2]], way, Some(Fingers { held: pressed, pressed, raise: 0 }), 0.0);
            me.c.update(FRAME);
        }
    };
    press(&mut me, [0.0, -600.0, 1800.0]);
    assert_eq!(me.c.me().riding, Some(horse), "{:?}", me.c.notes());
    me.rest(2);
    assert!(eyes(&mut me) - on_foot > 0.4, "from the saddle one sees farther");
    assert!(click(&mut me, [1.0, -1.0, 0.0]).contains(&Felt::Uses(horse)), "the own saddlebags");
    assert_eq!(would(&mut me, [1.0, -1.0, 0.0]), Use::GetOff);
    press(&mut me, [1.0, -1.0, 0.0]);
    assert_eq!(me.c.me().riding, None, "{:?}", me.c.notes());
}

#[test]
/// The ore looked at is out of reach here, and the answer shows that the wish went out.
fn the_use_key_at_ore_asks_to_gather_it() {
    let mut me = Hands::new();
    let ore = me.c.land().deposits().next().expect("ore on the made-up land").1.pos;
    me.at = [f64::from(ore.x), f64::from(ore.z)];
    me.frame(0);
    me.c.notes();
    let seen = me.frame(key::USE);
    assert!(seen.ore.is_some() && seen.use_would == Use::Nothing, "too far for a hint");
    me.c.update(FRAME);
    let notes = me.c.notes();
    assert!(notes.iter().any(|n| matches!(n, Note::Refused { why: ff_api::Refusal::TooFar {}, .. })), "{notes:?}");
}

#[test]
fn a_pull_lays_a_whole_floor_and_one_key_takes_it_back() {
    let mut me = Hands::new();
    let floor = me.structure("plank_floor");
    me.c.hold(Some(floor));
    let size = me.c.content().structures.iter().find(|s| s.id == "plank_floor").unwrap().size;
    me.pull(f64::from(size.x) * 3.0, f64::from(size.z) * 2.0, 0);
    me.rest(1);
    assert_eq!(me.all().len(), 12, "{:?}", me.felt);
    let before = me.picture();
    me.press(key::UNDO);
    me.rest(1);
    assert_eq!(me.all().len(), 0);
    me.press(key::REDO);
    me.rest(1);
    assert_eq!(me.picture(), before);
    // Nothing more to do again.
    me.felt.clear();
    me.press(key::REDO);
    assert!(me.felt.contains(&Felt::Back { again: true, any: false }));
    me.press(key::UNDO);
    me.rest(1);
    assert_eq!((me.all().len(), me.c.undo(false)), (0, false));
}

#[test]
fn walls_rise_as_an_area_that_carries_itself() {
    let mut me = Hands::new();
    let wall = me.structure("timber_wall");
    me.c.hold(Some(wall));
    let feet = me.c.me().feet;
    let eye = [feet[0], feet[1] + 1700.0, feet[2]];
    let mut frame = |held, pressed, up: f64, east: f64| {
        me.c.update(FRAME);
        me.c.handle(eye, [east, up - 1700.0, 7000.0], Some(Fingers { held, pressed, raise: 0 }), 1.0 / 60.0).0
    };
    frame(0, 0, 0.0, 0.0);
    frame(key::PLACE, key::PLACE, 0.0, 0.0);
    let sight = frame(key::PLACE, 0, 9000.0, 8000.0);
    let plan = sight.ghost.unwrap();
    let Ghost::Block { places, .. } = &plan.ghost else { panic!() };
    let heights: std::collections::BTreeSet<i32> = places.iter().map(|p| p.y).collect();
    assert!(heights.len() >= 3 && places.len() >= 2 * heights.len(), "{places:?}");
    assert_eq!(plan.allowed, Ok(()));
    let many = places.len();
    frame(0, 0, 9000.0, 8000.0);
    me.rest(3);
    assert_eq!(me.all().len(), many);
}

/// Copied, turned and pasted, a piece of factory is the same: machines, recipe and belt.
#[test]
fn a_section_is_copied_with_its_belts_and_recipes() {
    let mut me = Hands::new();
    me.little_factory();
    let before = me.picture();
    let feet = me.c.me().feet;
    me.at = [feet[0] - 8000.0, feet[2] + 3000.0];
    me.press(key::COPY);
    me.pull(16_000.0, 14_000.0, 0);
    let Some(Choice::Section(copy)) = me.c.grip().choice().cloned() else { panic!("{:?}", me.felt) };
    assert_eq!((copy.parts.len(), copy.runs.len()), (2, 1));
    assert!(me.felt.contains(&Felt::Copied(3)));

    for (turn, at) in [(0, [0.0, -12_000.0]), (1, [-16_000.0, -4000.0])] {
        if turn > 0 {
            me.press(key::TURN);
        }
        me.at = [feet[0] + at[0], feet[2] + at[1]];
        let plan = me.frame(0).ghost.unwrap();
        assert_eq!((&plan.allowed, plan.ready), (&Ok(()), true), "{turn}");
        assert!(!plan.cost.is_empty());
        me.press(key::PLACE);
        me.rest(1);
        assert_eq!(me.c.left(), Left::default());
    }
    assert_eq!(me.all().len(), 9);
    let recipes =
        |me: &Hands| me.all().iter().filter(|(e, _)| me.c.machine(*e).is_some_and(|m| m.recipe.is_some())).count();
    assert_eq!(recipes(&me), 3);
    // Halfway into itself it doesn't fit.
    me.at[1] += 4500.0;
    assert_eq!(me.frame(0).ghost.unwrap().allowed, Err(ff_api::Refusal::Blocked {}));

    me.press(key::UNDO);
    me.press(key::UNDO);
    me.rest(2);
    assert_eq!(me.picture(), before);
}

/// What was taken away comes back with its belts, and older steps still find it.
#[test]
fn taking_away_is_taken_back_too() {
    let mut me = Hands::new();
    let chest = |c: &Client| Choice::Block(BuildKind::Machine { id: c.content().find_machine("chest").unwrap() });
    let hold = chest(&me.c);
    me.c.hold(Some(hold));
    me.at[0] += 6000.0;
    me.frame(0);
    me.press(key::PLACE);
    me.rest(1);
    me.c.hold(None);
    me.little_factory();
    let full = me.picture();
    assert_eq!(full.len(), 4);

    // All of it at once: chosen like a copy, then the key for taking away.
    me.press(key::COPY);
    let feet = me.c.me().feet;
    me.at = [feet[0] - 8000.0, feet[2] + 2000.0];
    me.pull(16_000.0, 14_000.0, key::MANY);
    me.press(key::REMOVE);
    (0..60).for_each(|_| _ = me.frame(key::PLACE));
    me.rest(1);
    assert_eq!(me.picture(), Vec::<String>::new());

    me.press(key::UNDO);
    me.rest(1);
    assert_eq!(me.picture(), full);
    // The chest has a new name now, but the step before knows it.
    me.press(key::UNDO);
    me.rest(1);
    assert_eq!(me.all().len(), 3);
    me.press(key::REDO);
    me.press(key::REDO);
    me.rest(1);
    assert_eq!(me.all().len(), 0);
}

/// What is too far away waits for the player, and can be given up.
#[test]
fn far_parts_wait_until_the_player_comes() {
    let mut me = Hands::new();
    let floor = me.structure("plank_floor");
    me.c.hold(Some(floor));
    let feet = me.c.me().feet;
    me.at = [feet[0], feet[2] + 4000.0];
    me.pull(0.0, 28_000.0, 0);
    me.rest(1);
    let stands = me.all().len();
    let left = me.c.left();
    assert!(stands > 3 && stands + left.parts.len() == 8, "{stands} {left:?} {:?}", me.felt);
    assert_eq!(left.why, Some(ff_api::Refusal::TooFar {}));
    me.c.send(PlayerCommand::Move {
        right: ff_api::Axis::new(0),
        forward: ff_api::Axis::new(127),
        turn: 0,
        jump: false,
        sprint: false,
    });
    me.rest(4);
    assert_eq!((me.all().len(), me.c.left()), (8, Left::default()));

    // Empty hands and the key for back: what still waits is given up.
    me.rest(5);
    me.press(key::UNDO);
    me.rest(1);
    let left = me.c.left().going.len();
    assert!(left > 0, "the first ones are out of reach now");
    me.c.hold(None);
    me.press(key::BACK);
    me.rest(1);
    assert_eq!((me.all().len(), me.c.left()), (left, Left::default()));
}

/// More than the server does in a second, so it goes out bit by bit.
#[test]
fn seventy_machines_at_once() {
    let mut me = Hands::new();
    let chest = Choice::Block(BuildKind::Machine { id: me.c.content().find_machine("chest").unwrap() });
    me.c.hold(Some(chest));
    let feet = me.c.me().feet;
    me.at = [feet[0] - 14_000.0, feet[2] + 3000.0];
    me.pull(27_000.0, 18_000.0, 0);
    me.rest(5);
    let many = me.all().len();
    assert_eq!(many, 70, "{:?} {:?}", me.c.left().why, me.felt);
    me.press(key::COPY);
    me.at = [feet[0] - 16_000.0, feet[2] + 1000.0];
    me.pull(32_000.0, 22_000.0, 0);
    me.at = [feet[0], feet[2] - 14_000.0];
    me.press(key::PLACE);
    me.rest(6);
    assert_eq!((me.all().len(), me.c.left()), (140, Left::default()), "{:?}", me.felt);
}

impl Hands {
    fn hold(&mut self, id: &str) {
        let choice = match self.c.content().find_machine(id) {
            Some(id) => Choice::Block(BuildKind::Machine { id }),
            None => self.structure(id),
        };
        assert!(self.c.hold(Some(choice)));
        self.frame(0);
    }

    fn look_at(&mut self, east: f64, north: f64) {
        let feet = self.c.me().feet;
        self.at = [feet[0] + east, feet[2] + north];
        self.frame(0);
    }

    fn undo(&mut self, seconds: u32) {
        self.press(key::UNDO);
        self.rest(seconds);
    }

    fn count(&self, machines: bool) -> usize {
        let machine = |s: &Shape| matches!(s, Shape::Block { kind: BuildKind::Machine { .. }, .. });
        self.all().iter().filter(|(_, s)| machine(s) == machines).count()
    }
}

/// The last click goes back first, also when an older one still waits.
#[test]
fn steps_go_back_in_the_order_of_the_clicks() {
    let mut me = Hands::new();
    me.hold("plank_floor");
    me.look_at(0.0, 4000.0);
    me.pull(0.0, 28_000.0, 0);
    me.rest(1);
    let floors = me.count(false);
    assert!((4..8).contains(&floors) && !me.c.left().parts.is_empty());
    me.hold("chest");
    me.look_at(8000.0, 0.0);
    me.press(key::PLACE);
    me.rest(1);
    assert_eq!((me.count(true), me.count(false)), (1, floors));
    me.undo(1);
    assert_eq!((me.count(true), me.count(false)), (0, floors));
    me.undo(1);
    assert_eq!(me.all().len(), 0);
    assert!(!me.c.undo(false));
}

/// Two that end in the same moment keep their order.
#[test]
fn what_is_given_up_together_goes_back_one_by_one() {
    let mut me = Hands::new();
    me.hold("plank_floor");
    for east in [-8000.0, 8000.0] {
        me.look_at(east, 4000.0);
        me.pull(0.0, 28_000.0, 0);
        me.rest(1);
    }
    me.c.hold(None);
    me.press(key::BACK);
    me.rest(1);
    assert_eq!(me.c.left(), Left::default());
    me.undo(2);
    let feet = me.c.me().pos;
    let all = me.all();
    let west = |s: &Shape| matches!(s, Shape::Block { pos, .. } if pos.x < feet.x);
    assert!(!all.is_empty() && all.iter().all(|(_, s)| west(s)), "{all:?}");
}

/// However fast the key is pressed, nothing is left over.
#[test]
fn a_hasty_second_step_back_cuts_nothing_off() {
    for wait in [0, 1, 5, 20, 38, 40, 41, 43, 46, 60, 90] {
        let mut me = Hands::new();
        me.hold("chest");
        me.look_at(0.0, -6000.0);
        me.press(key::PLACE);
        me.rest(1);
        me.look_at(-14_000.0, 3000.0);
        me.pull(27_000.0, 18_000.0, 0);
        me.rest(3);
        assert_eq!(me.all().len(), 71);
        me.press(key::UNDO);
        (0..wait).for_each(|_| _ = me.frame(0));
        me.press(key::UNDO);
        me.rest(6);
        assert_eq!(me.all().len(), 0, "after {wait} frames");
    }
}

/// The upper wall can't come back before the lower one, and so it comes back with it.
#[test]
fn what_stood_on_something_comes_back_with_it() {
    let mut me = Hands::new();
    let feet = me.c.me().pos;
    let Choice::Block(kind) = me.structure("timber_wall") else { panic!() };
    for up in [0, 4000] {
        let pos = Pos::new(feet.x, feet.y + up, feet.z + 5000);
        me.act(PlayerCommand::Place { kind: kind.clone(), pos, turn: QuarterTurn::default() });
    }
    let before = me.picture();
    for (entity, _) in me.all() {
        me.c.hold(Some(Choice::Remove));
        let around = me.c.building().solid(entity).unwrap();
        let up = f64::from(around.low.y) + 2000.0;
        let look = [f64::from(feet.x), up, f64::from(feet.z)];
        let mut frame = |held, pressed| {
            me.c.update(FRAME);
            me.c.handle(look, [0.0, 0.0, 1.0], Some(Fingers { held, pressed, raise: 0 }), 1.0 / 60.0);
        };
        frame(0, 0);
        (0..60).for_each(|_| frame(key::PLACE, 0));
        me.c.hold(None);
        me.rest(1);
        assert!(me.c.building().get(entity).is_none());
    }
    me.felt.clear();
    me.undo(1);
    assert_eq!(me.all().len(), 0);
    assert!(me.felt.iter().any(|f| matches!(f, Felt::Refuses(Some(_)))), "it says so: {:?}", me.felt);
    me.undo(1);
    assert_eq!(me.picture(), before);
}

/// The near ones go at once, the far ones when the player comes.
#[test]
fn a_large_area_goes_though_not_all_of_it_is_near() {
    let mut me = Hands::new();
    me.hold("plank_floor");
    me.look_at(0.0, 4000.0);
    me.pull(0.0, 28_000.0, 0);
    let forward = |n| PlayerCommand::Move {
        right: ff_api::Axis::new(0),
        forward: ff_api::Axis::new(n),
        turn: 0,
        jump: false,
        sprint: false,
    };
    me.c.send(forward(127));
    me.rest(9);
    me.c.send(forward(0));
    assert_eq!(me.all().len(), 8);
    me.press(key::COPY);
    let feet = me.c.me().feet;
    me.at = [feet[0] - 4000.0, 0.0];
    let ends = me.all().iter().fold((i32::MAX, i32::MIN), |(low, high), (_, s)| match s {
        Shape::Block { pos, .. } => (low.min(pos.z), high.max(pos.z)),
        Shape::Line { .. } => (low, high),
    });
    me.at[1] = f64::from(ends.0) - 1000.0;
    me.pull(8000.0, f64::from(ends.1 - ends.0) + 2000.0, key::MANY);
    me.press(key::REMOVE);
    (0..60).for_each(|_| _ = me.frame(key::PLACE));
    me.rest(1);
    let stands = me.all().len();
    assert!(stands > 0 && stands < 8 && me.c.left().going.len() == stands, "{stands} {:?}", me.felt);
}

/// Kept as text and read again, a section is the same, and text from strangers does no harm.
#[test]
fn a_blueprint_is_kept_as_text() {
    let mut me = Hands::new();
    me.little_factory();
    let feet = me.c.me().feet;
    me.at = [feet[0] - 8000.0, feet[2] + 3000.0];
    me.press(key::COPY);
    me.pull(16_000.0, 14_000.0, 0);
    let copy = me.c.grip().choice().cloned();
    let text = me.c.blueprint().unwrap();
    me.c.hold(None);
    assert_eq!(me.c.blueprint(), None);
    assert_eq!(me.c.hold_blueprint(&text), Ok(()));
    assert_eq!(me.c.grip().choice().cloned(), copy);
    assert_eq!(me.c.hold_blueprint(&text.replace('\n', "\r\n")), Ok(()));

    let head = "factory fighter blueprint 1\n";
    let chest = "machine chest 0 0 0 0\n";
    for (bad, why) in [
        (String::new(), Unread::NoBlueprint),
        ("hello".into(), Unread::NoBlueprint),
        (head.into(), Unread::NoBlueprint),
        ("factory fighter blueprint 3\n".into(), Unread::TooNew),
        (format!("{head}machine dragon 0 0 0 0"), Unread::Unknown("dragon".into())),
        (format!("{head}machine chest 0 0 0 0 dragon"), Unread::Unknown("dragon".into())),
        (format!("{head}machine chest 0 0 0 4"), Unread::Line(2)),
        (format!("{head}machine chest 0 2000000 0 0"), Unread::Line(2)),
        (format!("{head}junction belt_1 0 0 0 0"), Unread::Line(2)),
        (format!("{head}{chest}line splitter 0 1 0 0"), Unread::Line(3)),
        (format!("{head}{chest}line belt_1 0 1 1 0"), Unread::Line(3)),
        (format!("{head}{chest}line belt_1 0 1 0 99"), Unread::Line(3)),
        (format!("{head}{chest}line belt_1 0 1 0 0 5 5"), Unread::Line(3)),
        (format!("{head}{}", chest.repeat(401)), Unread::TooLarge),
    ] {
        assert_eq!(me.c.hold_blueprint(&bad), Err(why), "{bad:.80}");
    }
    assert_eq!(me.c.grip().choice().cloned(), copy, "the hands keep what they had");

    // Cut and garbled at every place: an answer, never a crash.
    for at in 0..text.len() {
        _ = me.c.hold_blueprint(&text[..at]);
        for with in ["-", "9", " ", "\n"] {
            _ = me.c.hold_blueprint(&format!("{}{with}{}", &text[..at], &text[at + 1..]));
        }
        me.frame(0);
    }
}

#[test]
fn a_faster_belt_in_hand_takes_the_place_of_a_slower_one() {
    let mut h = Hands::new();
    let [slow, fast] = ["belt_1", "belt_2"].map(|id| h.c.content().find_transport(id).unwrap());
    let chest = Choice::Block(BuildKind::Machine { id: h.c.content().find_machine("chest").unwrap() });
    let [east, north] = h.at;
    for at in [north, north + 5000.0] {
        h.at = [east, at];
        assert!(h.c.hold(Some(chest.clone())));
        h.frame(0);
        h.press(key::PLACE);
        h.rest(1);
    }
    assert!(h.c.hold(Some(h.c.choice_of(slow))));
    for at in [north, north + 5000.0] {
        h.at = [east, at];
        h.press(key::PLACE);
        h.rest(1);
    }
    let line = |h: &Hands| {
        let lines = h.all().into_iter().filter_map(|(e, s)| match s {
            Shape::Line { kind, .. } => Some((e, kind)),
            _ => None,
        });
        lines.collect::<Vec<_>>()
    };
    let [(first, was)] = line(&h)[..] else { panic!("{:?}", h.all()) };
    assert_eq!(was, slow);

    // On the long way back past the chests. The same kind in hand does nothing to it.
    h.at = [east - 2000.0, north + 2500.0];
    assert!(!h.frame(0).ghost.is_some_and(|g| g.ready));

    assert!(h.c.hold(Some(h.c.choice_of(fast))));
    let ghost = h.frame(0).ghost.unwrap();
    assert!(matches!(&ghost.ghost, Ghost::Line { kind, .. } if *kind == fast));
    assert_eq!((ghost.ready, &ghost.allowed), (true, &Ok(())));
    assert!(!ghost.cost.is_empty());
    h.press(key::PLACE);
    h.rest(1);
    let [(new, now)] = line(&h)[..] else { panic!("{:?}", h.all()) };
    assert!(new != first && now == fast);

    // A step back lays the old kind, a step on the new one, and after that the belt and the
    // chests can still be taken back, whatever the belt is now called.
    for (key, want) in [(key::UNDO, slow), (key::REDO, fast), (key::UNDO, slow)] {
        h.press(key);
        h.rest(1);
        assert!(matches!(line(&h)[..], [(_, kind)] if kind == want), "{:?}", h.all());
    }
    h.press(key::UNDO);
    h.rest(1);
    assert!(line(&h).is_empty(), "{:?}", h.all());
    assert_eq!(h.all().len(), 2);
}

#[test]
fn a_splitter_goes_into_a_belt_and_out_again_and_the_whole_line_is_laid_anew() {
    let mut h = Hands::new();
    let [slow, fast] = ["belt_1", "belt_2"].map(|id| h.c.content().find_transport(id).unwrap());
    let splitter = h.c.content().find_transport("splitter").unwrap();
    let chest = Choice::Block(BuildKind::Machine { id: h.c.content().find_machine("chest").unwrap() });
    let [east, north] = h.at;
    // The belt runs between the openings that face each other.
    let ways = [(chest, [north, north + 9000.0]), (h.c.choice_of(slow), [north + 1500.0, north + 7500.0])];
    for (choice, ends) in ways {
        for at in ends {
            h.at = [east, at];
            // A belt that is begun stays in hand.
            if at == ends[0] || matches!(choice, Choice::Block(_)) {
                assert!(h.c.hold(Some(choice.clone())));
            }
            h.frame(0);
            h.press(key::PLACE);
            h.rest(1);
        }
    }
    let lines = |h: &Hands| {
        let kinds = h.all().into_iter().filter_map(|(_, s)| match s {
            Shape::Line { kind, .. } => Some(kind),
            _ => None,
        });
        kinds.collect::<Vec<_>>()
    };
    assert_eq!(lines(&h), [slow], "{:?}", h.all());
    let before = h.picture();

    // Turned any way, it finds the one in which goods run through, in the middle of the belt.
    assert!(h.c.hold(Some(h.c.choice_of(splitter))));
    h.at = [east, north + 4500.0];
    h.press(key::TURN);
    let ghost = h.frame(0).ghost.unwrap();
    assert_eq!((ghost.ready, &ghost.allowed), (true, &Ok(())), "{ghost:?}");
    h.press(key::PLACE);
    h.rest(1);
    assert_eq!((lines(&h), h.all().len()), (vec![slow, slow], 5), "{:?}", h.all());
    let cut = h.picture();

    for (key, want) in [(key::UNDO, &before), (key::REDO, &cut), (key::UNDO, &before), (key::REDO, &cut)] {
        h.press(key);
        h.rest(3);
        assert_eq!(&h.picture(), want);
    }

    // With the key for many, both halves become the better kind; one step takes both back.
    assert!(h.c.hold(Some(h.c.choice_of(fast))));
    h.at = [east, north + 2200.0];
    let ghost = h.frame(key::MANY).ghost.unwrap();
    assert!(matches!(&ghost.ghost, Ghost::Mark { entities, .. } if entities.len() == 2), "{ghost:?}");
    assert_eq!((ghost.ready, &ghost.allowed), (true, &Ok(())));
    h.press(key::MANY | key::PLACE);
    h.rest(2);
    assert_eq!(lines(&h), [fast, fast]);
    for (key, want) in [(key::UNDO, slow), (key::REDO, fast), (key::UNDO, slow)] {
        h.press(key);
        h.rest(2);
        assert_eq!(lines(&h), [want, want]);
    }
    // Further back: the splitter goes, the belt is whole, and then the belt goes.
    h.press(key::UNDO);
    h.rest(3);
    assert_eq!(h.picture(), before);
    h.press(key::UNDO);
    h.rest(2);
    assert_eq!((lines(&h), h.all().len()), (vec![], 2));
}

#[test]
fn a_sample_in_hand_sets_the_others_of_its_kind() {
    let mut h = Hands::new();
    let hearth = h.c.content().find_machine("hearth").unwrap();
    let recipes: Vec<_> = (0u16..)
        .zip(&h.c.content().recipes)
        .filter(|(_, r)| r.machines.contains(&hearth))
        .map(|(i, _)| ff_content::RecipeId(i))
        .collect();
    let all = [-7000, 0, 7000].map(|east| h.machine("hearth", east, 9000));
    h.act(PlayerCommand::SetRecipe { entity: all[1], recipe: Some(recipes[0]) });
    let look = |h: &mut Hands, e: EntityId, keys: u32| {
        let around = h.c.building().solid(e).unwrap();
        let at = [around.low, around.high].map(|p| [p.x, p.y, p.z].map(f64::from));
        let middle: [f64; 3] = std::array::from_fn(|i| (at[0][i] + at[1][i]) / 2.0);
        let eye = [middle[0], at[1][1] + 3000.0, at[0][2] - 4000.0];
        let way = std::array::from_fn(|i| middle[i] - eye[i]);
        let fingers = |held, pressed| Some(Fingers { held, pressed, raise: 0 });
        let ghost = h.c.handle(eye, way, fingers(keys & key::MANY, keys), 1.0 / 60.0).0.ghost;
        h.c.handle(eye, way, fingers(0, 0), 1.0 / 60.0);
        h.c.update(FRAME);
        ghost
    };
    let makes = |h: &Hands| all.map(|e| h.c.machine(e).unwrap().recipe);
    look(&mut h, all[1], key::SAME);
    let ghost = look(&mut h, all[0], 0).unwrap();
    assert!(matches!(&ghost.ghost, Ghost::Mark { entities, .. } if entities[..] == [all[0]]), "{ghost:?}");
    look(&mut h, all[0], key::PLACE);
    assert_eq!(makes(&h), [Some(recipes[0]), Some(recipes[0]), None]);

    // Another sample, and the whole row at once.
    h.act(PlayerCommand::SetRecipe { entity: all[2], recipe: Some(recipes[1]) });
    h.c.hold(None);
    look(&mut h, all[2], key::SAME);
    look(&mut h, all[1], key::PLACE | key::MANY);
    assert_eq!(makes(&h), [Some(recipes[1]); 3]);
    assert_eq!(h.all().len(), 3);
    // One key sets the row back, and the next one the click before it.
    let first = [Some(recipes[0]), Some(recipes[0]), Some(recipes[1])];
    look(&mut h, all[1], key::UNDO);
    assert_eq!(makes(&h), first);
    look(&mut h, all[1], key::REDO);
    assert_eq!(makes(&h), [Some(recipes[1]); 3]);
    look(&mut h, all[1], key::UNDO);
    look(&mut h, all[1], key::UNDO);
    assert_eq!(makes(&h), [None, Some(recipes[0]), Some(recipes[1])]);
}

#[test]
fn the_use_key_takes_the_goods_off_a_belt() {
    let mut me = Hands::new();
    let chest = me.machine("chest", 0, 4000);
    let splitter = {
        let feet = me.c.me().pos;
        let id = me.c.content().find_transport("splitter").unwrap();
        let pos = Pos::new(feet.x, feet.y + 500, feet.z + 10_000);
        me.act(PlayerCommand::Place { kind: BuildKind::Junction { id }, pos, turn: QuarterTurn::default() });
        me.all().last().unwrap().0
    };
    let c = me.c.content().clone();
    let port = |me: &Hands, entity, flow| {
        let is = |p: &u8| {
            let found = me.c.building().port(&c, ff_api::PortRef { entity, port: *p });
            found.is_some_and(|f| f.kind == ff_content::PortKind::Belt && f.flow == flow)
        };
        ff_api::PortRef { entity, port: (0..20).find(is).unwrap() }
    };
    let (from, to) = (port(&me, chest, ff_content::Flow::Out), port(&me, splitter, ff_content::Flow::In));
    let kind = c.find_transport("belt_1").unwrap();
    me.act(PlayerCommand::PlaceLine { kind, from, to, via: vec![] });
    let (belt, shape) = me.all().pop().unwrap();
    let plank = c.find_item("plank").unwrap();
    me.act(PlayerCommand::Put { entity: chest, item: plank, amount: 3 });
    me.rest(20);
    // From above the middle of the belt.
    let Shape::Line { points, .. } = shape else { panic!() };
    me.at = [0, 2].map(|i| {
        let (a, b) = (points[0], points[points.len() - 1]);
        f64::from([a.x + b.x, a.y, a.z + b.z][i]) / 2.0
    });
    let seen = me.frame(0);
    assert_eq!((seen.hit.and_then(|h| h.entity), seen.use_would), (Some(belt), Use::Take));
    me.felt.clear();
    me.press(key::USE);
    me.c.update(FRAME);
    assert!(me.c.notes().iter().any(|n| matches!(n, Note::Done { .. })));
    // The splitter keeps one, the belt had the rest; and a belt opens no screen.
    assert_eq!(me.frame(0).use_would, Use::Nothing);
    assert!(!me.felt.contains(&Felt::Uses(belt)), "{:?}", me.felt);
}

impl Hands {
    fn transport(&self, id: &str) -> Choice {
        self.c.choice_of(self.c.content().find_transport(id).unwrap())
    }

    /// Somebody who has laid belts before: the last one comes along by itself.
    fn knows(&mut self, id: &str, from: EntityId, to: EntityId) {
        let line = self.transport(id);
        self.c.hold(Some(line));
        for (entity, side) in [(from, 1), (to, -1)] {
            let around = self.c.building().solid(entity).unwrap();
            let z = if side > 0 { around.high.z } else { around.low.z };
            self.at = [f64::from(around.low.x + (around.high.x - around.low.x) / 2), f64::from(z + side * 300)];
            self.frame(0);
            self.press(key::PLACE);
        }
        self.rest(1);
    }

    fn number(&self, lines: bool) -> usize {
        self.all().iter().filter(|(_, s)| matches!(s, Shape::Line { .. }) == lines).count()
    }

    fn wheel(&mut self, held: u32, raise: i32) -> Sight {
        self.c.update(FRAME);
        let up = self.c.me().feet[1] + 12_000.0;
        let fingers = Fingers { held, pressed: held & !self.held, raise };
        self.held = held;
        self.c.handle([self.at[0], up, self.at[1] - 100.0], [0.0, -120.0, 1.0], Some(fingers), 1.0 / 60.0).0
    }
}

/// Splitters pulled along a row of machines stand before each of them, and all belts come with
/// the click: into every machine and from one splitter to the next. One key takes it all back.
#[test]
fn splitters_pulled_along_machines_are_a_bus() {
    let mut me = Hands::new();
    let feet = me.c.me().pos;
    let (a, b) = (me.machine("chest", -14_000, 2000), me.machine("chest", -14_000, 10_000));
    me.knows("belt_1", a, b);
    assert_eq!(me.number(true), 1, "{:?}", me.felt);
    let hearths = [-4000, 4500, 13_000].map(|x| me.machine("hearth", x, 9000));
    let before = me.picture();

    let splitter = me.transport("splitter");
    me.c.hold(Some(splitter));
    me.c.rotate(1);
    me.at = [f64::from(feet.x - 4000), f64::from(feet.z + 2500)];
    me.frame(0);
    me.pull(17_000.0, 0.0, 0);
    me.rest(2);
    assert_eq!(me.c.left(), Left::default());
    // Three splitters, three belts to the hearths and two between the splitters.
    assert_eq!((me.number(false), me.number(true)), (2 + 3 + 3, 1 + 5), "{:#?}", me.picture());
    for hearth in hearths {
        assert_eq!(me.c.building().removal(hearth).len(), 2, "a belt into each");
    }
    me.press(key::UNDO);
    me.rest(2);
    assert_eq!(me.picture(), before);
}

/// With the key for many held, nothing comes along.
#[test]
fn lines_stay_away_when_told_so() {
    let mut me = Hands::new();
    let feet = me.c.me().pos;
    let (a, b) = (me.machine("chest", -14_000, 2000), me.machine("chest", -14_000, 10_000));
    me.knows("belt_1", a, b);
    me.machine("hearth", 0, 9000);
    let splitter = me.transport("splitter");
    me.c.hold(Some(splitter));
    me.c.rotate(1);
    me.at = [f64::from(feet.x), f64::from(feet.z + 2500)];
    assert!(matches!(me.frame(0).ghost.unwrap().ghost, Ghost::Section { .. }));
    assert!(matches!(me.frame(key::MANY).ghost.unwrap().ghost, Ghost::Block { .. }));
    me.press(key::MANY | key::PLACE);
    me.rest(1);
    assert_eq!((me.number(false), me.number(true)), (4, 1));
}

/// A copy pulled along the ground is built again and again, and the wheel moves the copies apart.
#[test]
fn a_copy_is_pulled_into_a_row() {
    let mut me = Hands::new();
    me.little_factory();
    let feet = me.c.me().feet;
    me.at = [feet[0] - 8000.0, feet[2] + 3000.0];
    me.press(key::COPY);
    me.pull(16_000.0, 14_000.0, 0);
    assert!(matches!(me.c.grip().choice(), Some(Choice::Section(_))));
    let one = me.frame(0).ghost.unwrap().cost;

    me.at = [feet[0] - 14_000.0, feet[2] - 12_000.0];
    me.frame(0);
    me.frame(key::PLACE);
    me.at[0] += 14_000.0;
    let wide = |s: &Sight| {
        let Some(Planned { ghost: Ghost::Section { section, .. }, .. }) = &s.ghost else { panic!() };
        let xs: std::collections::BTreeSet<i32> = section.parts.iter().map(|p| p.pos.x).collect();
        (section.len(), xs.last().unwrap() - xs.first().unwrap())
    };
    let close = me.frame(key::PLACE);
    let apart = me.wheel(key::PLACE, 1);
    let (n, far) = wide(&close);
    assert!(n == 9 && wide(&apart).1 == far + 1000, "{n} {far} {:?}", wide(&apart));
    // Never closer than side by side, however far the wheel was turned.
    me.wheel(key::PLACE, -9);
    me.wheel(key::PLACE, 1);
    assert_eq!(wide(&me.wheel(key::PLACE, 0)).1, far + 1000);
    let plan = close.ghost.unwrap();
    assert_eq!(plan.allowed, Ok(()));
    assert!(plan.cost.iter().all(|(item, n)| one.contains(&(*item, n / 3))), "{one:?} {:?}", plan.cost);
    me.frame(0);
    me.rest(2);
    assert_eq!((me.all().len(), me.c.left()), (3 + 9, Left::default()));
    me.press(key::UNDO);
    me.rest(2);
    assert_eq!(me.all().len(), 3);
}

/// With a better belt in hand a pull over the ground lays every slower one in the area anew.
#[test]
fn an_area_gets_better_belts() {
    let mut me = Hands::new();
    let mut ends = vec![];
    for x in [-6000, 0, 6000] {
        ends.push((me.machine("chest", x, 2000), me.machine("chest", x, 10_000)));
    }
    for (kind, (a, b)) in ["belt_1", "belt_1", "belt_3"].into_iter().zip(ends) {
        me.knows(kind, a, b);
    }
    let kinds = |me: &Hands| {
        let kind = |(_, s): (EntityId, Shape)| match s {
            Shape::Line { kind, .. } => Some(me.c.content().transport(kind).unwrap().id.clone()),
            _ => None,
        };
        let mut all: Vec<String> = me.all().into_iter().filter_map(kind).collect();
        all.sort();
        all
    };
    assert_eq!(kinds(&me), ["belt_1", "belt_1", "belt_3"]);
    let better = me.transport("belt_2");
    me.c.hold(Some(better));
    let feet = me.c.me().feet;
    me.at = [feet[0] - 9500.0, feet[2] + 500.0];
    me.pull(19_000.0, 13_000.0, 0);
    me.rest(2);
    assert_eq!(kinds(&me), ["belt_2", "belt_2", "belt_3"]);
    me.press(key::UNDO);
    me.rest(2);
    assert_eq!(kinds(&me), ["belt_1", "belt_1", "belt_3"]);
}

/// Taking away: a pull from the bare ground marks an area, and holding the button takes it away.
#[test]
fn an_area_is_taken_away() {
    let mut me = Hands::new();
    me.little_factory();
    let far = me.machine("chest", -14_000, 10_000);
    let feet = me.c.me().feet;
    me.at = [feet[0] - 8000.0, feet[2] + 3000.0];
    me.press(key::REMOVE);
    me.pull(16_000.0, 14_000.0, 0);
    let marked = |s: &Sight| match s.ghost.as_ref().map(|p| &p.ghost) {
        Some(Ghost::Mark { entities, .. }) => entities.len(),
        _ => 0,
    };
    assert_eq!((marked(&me.frame(0)), me.all().len()), (3, 4), "marked, and still there");
    (0..60).for_each(|_| _ = me.frame(key::PLACE));
    me.rest(1);
    assert_eq!(me.all().iter().map(|(e, _)| *e).collect::<Vec<_>>(), [far]);
}

impl Hands {
    /// The middle of the top of something.
    fn over(&mut self, entity: EntityId) {
        let around = self.c.building().solid(entity).unwrap();
        let middle = |a: i32, b: i32| f64::from(a + (b - a) / 2);
        self.at = [middle(around.low.x, around.high.x), middle(around.low.z, around.high.z)];
        self.frame(0);
    }

    fn blocks(&self) -> Vec<(String, Pos)> {
        let name = |s: Shape| match s {
            Shape::Block { kind: BuildKind::Machine { id }, pos, .. } => {
                Some((self.c.content().machine(id).unwrap().id.clone(), pos))
            }
            _ => None,
        };
        self.all().into_iter().filter_map(|(_, s)| name(s)).collect()
    }

    fn belts(&self) -> Vec<Vec<Pos>> {
        let points = |s| if let Shape::Line { points, .. } = s { Some(points) } else { None };
        self.all().into_iter().filter_map(|(_, s)| points(s)).collect()
    }
}

/// A machine is picked up and set down, also half over its old place. Its belt follows, its recipe
/// stays, and one key brings everything back.
#[test]
fn a_machine_moves_and_its_belt_follows() {
    let mut me = Hands::new();
    me.little_factory();
    let before = me.picture();
    // Far off, and then so little that the belt only has room for one flowing curve.
    for east in [-9000.0, 1000.0] {
        let old = me.blocks().into_iter().find(|b| b.0 == "hearth").unwrap().1;
        let on = me.all().into_iter().find(|(_, s)| matches!(s, Shape::Block { pos, .. } if *pos == old)).unwrap().0;
        me.over(on);
        me.press(key::MANY | key::SAME);
        assert!(me.felt.contains(&Felt::PickedUp(2)), "{:?}", me.felt);
        me.at[0] = f64::from(old.x) + east;
        let plan = me.frame(0).ghost.unwrap();
        assert_eq!((&plan.allowed, plan.goes.len()), (&Ok(()), 2), "{east}");
        assert_eq!(me.all().len(), 3, "still there");
        me.press(key::PLACE);
        me.rest(2);
        assert_eq!(me.c.left(), Left::default());
        assert!(me.c.grip().choice().is_none(), "set down, and nothing in hand");
        let new = me.blocks().into_iter().find(|b| b.0 == "hearth").unwrap().1;
        assert_eq!((me.all().len(), me.belts().len()), (3, 1), "{:?}", me.felt);
        assert!((f64::from(new.x - old.x) - east).abs() <= 500.0, "{old:?} {new:?}");
        let moved = me.picture();
        assert!(moved.iter().any(|t| t.contains("Some(RecipeId")), "{moved:?}");

        me.press(key::UNDO);
        me.rest(2);
        assert_eq!(me.picture(), before, "one key");
        me.press(key::REDO);
        me.rest(2);
        assert_eq!(me.picture(), moved);
        me.press(key::UNDO);
        me.rest(2);
        assert_eq!(me.picture(), before);
    }
}

/// Chosen like a copy, a whole piece of factory moves. A step back in the middle of it leaves
/// nothing half done.
#[test]
fn an_area_moves_and_can_be_stopped_halfway() {
    let mut me = Hands::new();
    me.little_factory();
    let before = me.picture();
    let feet = me.c.me().feet;
    for wait in 0..8 {
        me.at = [feet[0] - 8000.0, feet[2] + 3000.0];
        me.press(key::COPY);
        me.pull(16_000.0, 14_000.0, key::MANY);
        me.press(key::SAME);
        assert!(matches!(me.c.grip().choice(), Some(Choice::Section(_))), "{:?}", me.felt);
        me.at = [feet[0] - 14_000.0, feet[2] + 9000.0];
        assert_eq!(me.frame(0).ghost.unwrap().allowed, Ok(()));
        me.press(key::PLACE);
        (0..wait).for_each(|_| _ = me.frame(0));
        me.press(key::UNDO);
        me.rest(3);
        assert_eq!((me.picture(), me.c.left()), (before.clone(), Left::default()), "after {wait} frames");
        me.c.hold(None);
    }
}

/// One belt drawn with the key for many held comes between every pair of the two rows.
#[test]
fn one_belt_for_the_whole_row() {
    let mut me = Hands::new();
    let xs = [-8000, 0, 8000];
    let hearths = xs.map(|x| me.machine("hearth", x, 3500));
    let chests = xs.map(|x| me.machine("chest", x, 11_000));
    let before = me.picture();
    let belt = me.transport("belt_1");
    me.c.hold(Some(belt));
    let near = |me: &mut Hands, e: EntityId, side: i32| {
        let around = me.c.building().solid(e).unwrap();
        let z = if side > 0 { around.high.z } else { around.low.z };
        me.at = [f64::from(around.low.x + (around.high.x - around.low.x) / 2), f64::from(z + side * 300)];
    };
    near(&mut me, hearths[1], 1);
    me.frame(0);
    me.press(key::PLACE);
    near(&mut me, chests[1], -1);
    let one = me.frame(0).ghost.unwrap();
    assert!(matches!(one.ghost, Ghost::Line { .. }));
    let all = me.frame(key::MANY).ghost.unwrap();
    assert_eq!(all.allowed, Ok(()));
    assert!(all.cost.iter().all(|(item, n)| one.cost.contains(&(*item, n / 3))), "{:?} {:?}", one.cost, all.cost);
    me.frame(key::MANY | key::PLACE);
    me.frame(0);
    me.rest(1);
    assert_eq!(me.belts().len(), 3, "{:?}", me.felt);
    for chest in chests {
        assert_eq!(me.c.building().removal(chest).len(), 2);
    }
    me.press(key::UNDO);
    me.rest(1);
    assert_eq!(me.picture(), before);
}

/// Belts of two kinds that became one in one pull go back with one key, and so do the settings
/// that a sample gave.
#[test]
fn one_click_is_one_step_back() {
    let mut me = Hands::new();
    let ends = [-6000, 0].map(|x| (me.machine("chest", x, 2000), me.machine("chest", x, 10_000)));
    for (kind, (a, b)) in ["belt_1", "belt_2"].into_iter().zip(ends) {
        me.knows(kind, a, b);
    }
    let before = me.picture();
    let better = me.transport("belt_3");
    me.c.hold(Some(better));
    let feet = me.c.me().feet;
    me.at = [feet[0] - 9500.0, feet[2] + 500.0];
    me.pull(14_000.0, 13_000.0, 0);
    me.rest(2);
    let after = me.picture();
    assert_ne!(before, after);
    me.press(key::UNDO);
    me.rest(2);
    assert_eq!(me.picture(), before);
    me.press(key::REDO);
    me.rest(2);
    assert_eq!(me.picture(), after);
}

/// What the ropes are, told by what each end is, and what the watchers and gates wait for.
fn logic(me: &Hands) -> Vec<String> {
    let name = |e: EntityId| match &me.c.building().get(e).unwrap().shape {
        Shape::Block { kind, .. } => format!("{kind:?}"),
        Shape::Line { kind, .. } => format!("{kind:?}"),
    };
    let mut all = vec![];
    for (to, _) in me.all() {
        let Some(s) = me.c.signals(to) else { continue };
        if !s.inputs.is_empty() || s.signal.is_some() {
            let mut from: Vec<String> = s.inputs.iter().map(|e| name(*e)).collect();
            from.sort();
            all.push(format!("{} {:?} from {from:?}", name(to), s.signal));
        }
    }
    all.sort();
    all
}

/// Copied, a set of machines keeps the ropes among it, the belt that is watched included, and what its watchers
/// and gates wait for. A rope out of the set stays behind. A step back and forth keeps them too, and as a
/// blueprint they are the same.
#[test]
fn a_section_is_copied_with_its_ropes() {
    let mut me = Hands::new();
    me.little_factory();
    let (belt, hearth) = {
        let belt = me.all().into_iter().find(|(_, s)| matches!(s, Shape::Line { .. })).unwrap().0;
        let kind = me.c.content().find_machine("hearth").unwrap();
        let is = |s: &Shape| matches!(s, Shape::Block { kind: BuildKind::Machine { id }, .. } if *id == kind);
        (belt, me.all().into_iter().find(|(_, s)| is(s)).unwrap().0)
    };
    let device = |me: &mut Hands, id: &str, east: i32| {
        let kind = BuildKind::Junction { id: me.c.content().find_transport(id).unwrap() };
        let feet = me.c.me().pos;
        let pos = Pos::new(feet.x + east, feet.y + 500, feet.z + 11_000);
        me.act(PlayerCommand::Place { kind, pos, turn: QuarterTurn::default() });
        me.all().last().unwrap().0
    };
    let (sensor, gate) = (device(&mut me, "signal_sensor", 2500), device(&mut me, "signal_gate", -2500));
    let plank = me.c.content().find_item("plank").unwrap();
    me.act(PlayerCommand::SetSignal { entity: sensor, signal: Signal::Carries { item: Some(plank) } });
    me.act(PlayerCommand::SetSignal { entity: gate, signal: Signal::Neither {} });
    let wire = |from, to| PlayerCommand::Wire { from, to, on: true };
    me.act(wire(belt, sensor));
    me.act(wire(sensor, gate));
    me.act(wire(gate, hearth));
    me.rest(1);
    let (before, things) = (logic(&me), me.all().len());
    assert_eq!(before.len(), 3, "{before:?}");

    let feet = me.c.me().feet;
    me.at = [feet[0] - 8000.0, feet[2] + 3000.0];
    me.press(key::COPY);
    me.pull(16_000.0, 14_000.0, 0);
    let Some(Choice::Section(copy)) = me.c.grip().choice().cloned() else { panic!("{:?}", me.felt) };
    assert_eq!(copy.ropes.len(), 3, "{copy:?}");
    let text = copy.text(me.c.content()).unwrap();
    assert!(text.starts_with("factory fighter blueprint 2\n"), "{text}");
    assert_eq!(me.c.read_blueprint(&text).unwrap(), *copy);

    me.at = [feet[0], feet[2] - 12_000.0];
    assert_eq!(me.frame(0).ghost.unwrap().allowed, Ok(()));
    me.press(key::PLACE);
    me.rest(2);
    assert_eq!(me.c.left(), Left::default());
    assert_eq!(me.all().len(), 2 * things);
    let twice: Vec<String> = before.iter().flat_map(|l| [l.clone(), l.clone()]).collect();
    assert_eq!(logic(&me), twice);

    me.c.hold(None);
    me.press(key::UNDO);
    me.rest(3);
    assert_eq!((me.all().len(), logic(&me)), (things, before.clone()));
    me.press(key::REDO);
    me.rest(3);
    assert_eq!((me.all().len(), logic(&me)), (2 * things, twice));
}
