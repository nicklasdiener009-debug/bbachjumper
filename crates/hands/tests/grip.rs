use ff_api::{BuildKind, EntityId, Ground, PlayerCommand, Refusal};
use ff_base::Pos;
use ff_content::{Content, StructureId, TransportId, TransportKind};
use ff_hands::*;
use std::path::Path;
use std::sync::Arc;

const FRAME: f64 = 1.0 / 60.0;

struct Flat;
impl Ground for Flat {
    fn height(&self, _: i32, _: i32) -> i32 {
        0
    }
    fn inside(&self, _: i32, _: i32) -> bool {
        true
    }
}

/// A player who stands still and looks around, 1.7 m above flat ground.
struct Player {
    content: Content,
    scene: Scene,
    grip: Grip,
    at: [f64; 3],
    held: u32,
    refusal: Option<Refusal>,
}

impl Player {
    fn new() -> Self {
        let content = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
        let at = [0.0, 0.0, 6.0];
        Self { content, scene: Scene::default(), grip: Grip::default(), at, held: 0, refusal: None }
    }

    fn piece(&self, id: &str) -> BuildKind {
        let n = self.content.structures.iter().position(|s| s.id == id).unwrap();
        BuildKind::Structure { id: StructureId(n as u16) }
    }

    /// Puts a floor where the player looks.
    fn floor(&mut self, entity: u32) -> EntityId {
        let what = What::Block { kind: self.piece("plank_floor"), pos: Pos::new(0, 0, 6000), turn: 0 };
        self.scene.add(&self.content, EntityId(entity), what);
        EntityId(entity)
    }

    fn frame(&mut self, held: u32, raise: i32, seconds: f64) -> Shown {
        let fingers = Fingers { held, pressed: held & !self.held, raise };
        self.held = held;
        let eye = [0.0, 1700.0, 0.0];
        let d: [f64; 3] = std::array::from_fn(|i| self.at[i] * 1000.0 - eye[i]);
        let long = d.iter().map(|v| v * v).sum::<f64>().sqrt();
        let way = d.map(|v| v / long);
        let look = Look { eye, way, hit: self.scene.aim(&Flat, eye, way, REACH) };
        let sight = Sight {
            content: &self.content,
            ground: &Flat,
            scene: &self.scene,
            look,
            turn: 0,
            setting: &|_| Default::default(),
            free: &|_, _, _| true,
        };
        let no = self.refusal.clone();
        self.grip.step(&sight, fingers, seconds, &mut |_| no.clone())
    }

    /// The same keys for some time. Gives every wish.
    fn hold(&mut self, held: u32, seconds: f64) -> Vec<PlayerCommand> {
        (0..(seconds / FRAME).round() as i32).flat_map(|_| self.frame(held, 0, FRAME).commands).collect()
    }
}

#[test]
fn a_click_builds_when_the_button_is_let_go_and_a_pull_makes_a_row() {
    let mut me = Player::new();
    me.grip.choose(Some(Choice::Block(me.piece("plank_floor"))));
    assert_eq!(me.hold(0, 0.1), vec![]);
    assert_eq!(me.hold(key::PLACE, 0.1), vec![]);
    let up = me.frame(0, 0, FRAME);
    assert_eq!((up.commands.len(), up.felt), (1, vec![Felt::Strikes]));
    // The ghost waits a moment, then it is back.
    assert!(up.proposal.is_none() && me.frame(0, 0, FRAME).proposal.is_none());
    assert!(me.frame(0, 0, 0.1).proposal.is_some());

    me.hold(key::PLACE, 0.1);
    me.at[2] = 14.0;
    assert_eq!(me.hold(key::PLACE, 0.1), vec![]);
    let row = me.frame(0, 0, FRAME).commands.len();
    assert!(row >= 3, "{row}");
}

/// Pressed and let go between two frames: it still counts, once.
#[test]
fn a_very_short_click_counts() {
    let mut me = Player::new();
    me.grip.choose(Some(Choice::Block(me.piece("plank_floor"))));
    me.hold(0, 0.1);
    let eye = [0.0, 1700.0, 0.0];
    let way = [0.0, -0.3, 0.954];
    let look = Look { eye, way, hit: me.scene.aim(&Flat, eye, way, REACH) };
    let sight = Sight {
        content: &me.content,
        ground: &Flat,
        scene: &me.scene,
        look,
        turn: 0,
        setting: &|_| Default::default(),
        free: &|_, _, _| true,
    };
    let click = Fingers { held: 0, pressed: key::PLACE, raise: 0 };
    let first = me.grip.step(&sight, click, FRAME, &mut |_| None).commands;
    let then = me.grip.step(&sight, Fingers::default(), FRAME, &mut |_| None).commands;
    let last = me.grip.step(&sight, Fingers::default(), FRAME, &mut |_| None).commands;
    assert_eq!((first.len(), then.len(), last.len()), (0, 1, 0));
}

#[test]
fn a_refused_click_sends_nothing_and_says_why() {
    let mut me = Player::new();
    me.grip.choose(Some(Choice::Block(me.piece("plank_floor"))));
    me.refusal = Some(Refusal::NotEnoughItems {});
    me.frame(0, 0, FRAME);
    me.hold(key::PLACE, 0.1);
    let up = me.frame(0, 0, FRAME);
    assert_eq!((up.commands, up.felt), (vec![], vec![Felt::Refuses(Some(Refusal::NotEnoughItems {}))]));
    // It is no row any more: the ghost follows the look again.
    me.at[2] = 14.0;
    me.refusal = None;
    let Some(Ghost::Block { places, .. }) = me.frame(0, 0, FRAME).proposal.map(|p| p.ghost) else { panic!() };
    assert_eq!(places.len(), 1);
    assert!(places[0].z > 10_000, "{places:?}");
}

/// The click that closed a screen builds nothing, and a row that a screen cut off is given up.
#[test]
fn a_screen_takes_the_button() {
    let mut me = Player::new();
    me.grip.choose(Some(Choice::Block(me.piece("plank_floor"))));
    me.grip.rest();
    assert_eq!(me.hold(key::PLACE, 0.2), vec![]);
    assert_eq!(me.hold(0, 0.2), vec![]);
    me.hold(key::PLACE, 0.2);
    me.grip.rest();
    assert_eq!(me.hold(0, 0.2), vec![]);
    me.hold(key::PLACE, 0.2);
    assert_eq!(me.hold(0, 0.1).len(), 1);
}

#[test]
fn holding_the_key_takes_away_and_letting_go_ends_it() {
    let mut me = Player::new();
    let floor = me.floor(7);
    assert_eq!(me.hold(key::REMOVE, 0.4), vec![]);
    assert!(me.grip.removing() > 0.5 && me.grip.removing() < 1.0);
    assert_eq!(me.hold(key::REMOVE, 0.2), vec![PlayerCommand::Remove { entity: floor }]);
    me.frame(0, 0, FRAME);
    assert_eq!((me.grip.choice(), me.grip.removing()), (None, 0.0));
}

#[test]
fn a_short_press_keeps_taking_away_for_the_button() {
    let mut me = Player::new();
    let floor = me.floor(7);
    me.hold(key::REMOVE, 0.1);
    me.hold(0, 0.5);
    assert_eq!(me.grip.choice(), Some(&Choice::Remove));
    assert_eq!(me.hold(key::PLACE, 0.4), vec![]);
    // Something else comes into view: the time starts anew.
    me.at[0] = 20.0;
    me.hold(key::PLACE, 0.1);
    me.at[0] = 0.0;
    assert_eq!(me.hold(key::PLACE, 0.4), vec![]);
    assert_eq!(me.hold(key::PLACE, 0.2), vec![PlayerCommand::Remove { entity: floor }]);
    me.hold(0, 0.1);
    me.hold(key::REMOVE, 0.1);
    assert_eq!(me.grip.choice(), None);
}

#[test]
fn a_kept_ghost_stays_and_moves_by_hand() {
    let mut me = Player::new();
    me.grip.choose(Some(Choice::Block(me.piece("plank_floor"))));
    let place = |shown: Shown| match shown.proposal.map(|p| p.ghost) {
        Some(Ghost::Block { places, .. }) => places[0],
        other => panic!("{other:?}"),
    };
    let start = place(me.frame(0, 0, FRAME));
    me.frame(key::LOCK, 0, FRAME);
    me.at = [3.0, 0.0, 12.0];
    assert_eq!(place(me.frame(0, 0, FRAME)), start);
    me.frame(key::RIGHT, 0, FRAME);
    let moved = place(me.frame(0, 2, FRAME));
    assert_eq!(moved, start.plus(Pos::new(500, 1000, 0)));
    // One step back lets it go, the next empties the hands.
    let back = me.frame(key::BACK, 0, FRAME);
    assert!(!me.grip.locked() && back.felt.is_empty());
    me.frame(0, 0, FRAME);
    assert_eq!(me.frame(key::BACK, 0, FRAME).felt, vec![Felt::Holds(None)]);
}

#[test]
fn the_same_as_there_comes_into_empty_hands() {
    let mut me = Player::new();
    let floor = me.floor(7);
    assert_eq!(me.frame(key::USE, 0, FRAME).felt, vec![Felt::Uses(floor)]);
    let same = Choice::Block(me.piece("plank_floor"));
    assert_eq!(me.frame(key::SAME, 0, FRAME).felt, vec![Felt::Holds(Some(same.clone()))]);
    // With something in hand nothing opens. The number key of what is in hand puts it away.
    assert_eq!(me.frame(key::USE, 0, FRAME).felt, vec![]);
    me.grip.swap(same.clone());
    assert_eq!(me.grip.choice(), None);
    me.grip.swap(same.clone());
    assert_eq!(me.grip.choice(), Some(&same));
}

/// The pick key on an opening starts the plainest belt there; beside it, it takes the machine.
#[test]
fn a_belt_starts_from_the_opening_looked_at() {
    let mut me = Player::new();
    let id = me.content.find_machine("chest").unwrap();
    let what = What::Block { kind: BuildKind::Machine { id }, pos: Pos::new(0, 0, 10_000), turn: 0 };
    me.scene.add(&me.content, EntityId(3), what);
    let belt = Choice::Line(me.content.find_transport("belt_1").unwrap());
    me.at = [0.0, 1.0, 8.5];
    assert_eq!(me.frame(key::SAME, 0, FRAME).felt, vec![Felt::Holds(Some(belt.clone()))]);
    let ghost = me.frame(0, 0, FRAME).proposal.unwrap().ghost;
    let Ghost::Line { from: Some(from), .. } = ghost else { panic!("{ghost:?}") };
    assert_eq!(from.port.entity, EntityId(3));
    // A better belt in hand goes on from the same opening; a shaft can't and starts anew.
    let line = |me: &Player, id: &str| Choice::Line(me.content.find_transport(id).unwrap());
    me.grip.swap(line(&me, "belt_2"));
    let ghost = me.frame(0, 0, FRAME).proposal.unwrap().ghost;
    assert!(matches!(ghost, Ghost::Line { from: Some(f), .. } if f == from), "{ghost:?}");
    me.grip.swap(line(&me, "shaft_1"));
    let ghost = me.frame(0, 0, FRAME).proposal.unwrap().ghost;
    assert!(matches!(ghost, Ghost::Line { from: None, .. }), "{ghost:?}");

    me.grip.choose(None);
    me.at = [0.0, 2.8, 8.5];
    let taken = Choice::Block(BuildKind::Machine { id });
    assert_eq!(me.frame(key::SAME, 0, FRAME).felt, vec![Felt::Holds(Some(taken))]);
}

/// A machine with two openings that fit: the pick key goes from one to the other.
#[test]
fn the_pick_key_steps_through_the_openings_of_a_machine() {
    let mut me = Player::new();
    let id = me.content.find_machine("chest").unwrap();
    let what = What::Block { kind: BuildKind::Machine { id }, pos: Pos::new(0, 0, 10_000), turn: 0 };
    me.scene.add(&me.content, EntityId(3), what);
    let belt = me.content.find_transport("belt_1").unwrap();
    me.grip.choose(Some(Choice::Line(belt)));
    me.at = [0.0, 2.8, 8.5];
    let caught = |me: &mut Player| match me.frame(0, 0, FRAME).proposal.unwrap().ghost {
        Ghost::Line { to, from, .. } => to.or(from).map(|s| s.port),
        other => panic!("{other:?}"),
    };
    let first = caught(&mut me);
    assert_eq!(me.frame(key::SAME, 0, FRAME).felt, vec![Felt::Ticks]);
    let second = caught(&mut me);
    assert!(second.is_some() && second != first, "{first:?} {second:?}");
    // The belt is still in hand: nothing was taken as a sample.
    assert_eq!(me.grip.choice(), Some(&Choice::Line(belt)));
}

#[test]
fn a_belt_click_without_an_opening_does_nothing() {
    let mut me = Player::new();
    let belt = me.content.transports.iter().position(|t| t.kind == TransportKind::Belt).unwrap();
    me.grip.choose(Some(Choice::Line(TransportId(belt as u16))));
    me.frame(0, 0, FRAME);
    let click = me.frame(key::PLACE, 0, FRAME);
    assert_eq!((click.commands, click.felt), (vec![], vec![Felt::Ticks]));
    assert!(click.proposal.is_some());
}

/// Clicks that come while the ghost is still away, or with no frame between letting go and
/// pressing again, all count.
#[test]
fn quick_clicks_are_not_missed() {
    let mut me = Player::new();
    me.grip.choose(Some(Choice::Block(me.piece("plank_floor"))));
    me.frame(0, 0, FRAME);
    let mut built = 0;
    // One frame down, one up: the second click comes while there is no ghost.
    for z in [6.0, 8.0, 10.0] {
        me.at[2] = z;
        built += me.frame(key::PLACE, 0, FRAME).commands.len();
        let up = me.frame(0, 0, FRAME);
        assert!(up.proposal.is_none());
        built += up.commands.len();
    }
    assert_eq!(built, 3);
    // A slow frame: let go and pressed again within it, so the button only seems to stay down.
    me.frame(key::PLACE, 0, FRAME);
    me.at[2] = 12.0;
    me.held = 0;
    let first = me.frame(key::PLACE, 0, 0.1).commands;
    let second = me.frame(0, 0, 0.1).commands;
    assert_eq!((first.len(), second.len()), (1, 1));
}

#[test]
fn held_keys_repeat_alike_at_every_frame_rate() {
    // Seconds held, and how often it acts then: once at once, again from 0.35 s every 0.09 s.
    for (long, times) in [(0.2, 1), (0.4, 2), (1.0, 9)] {
        for rate in [30.0, 120.0] {
            for held in [key::RAISE, key::LOWER, key::RIGHT, key::TURN] {
                let mut me = Player::new();
                me.grip.choose(Some(Choice::Block(me.piece("plank_floor"))));
                me.frame(0, 0, FRAME);
                me.frame(key::LOCK, 0, FRAME);
                let place = |shown: Shown| match shown.proposal.map(|p| p.ghost) {
                    Some(Ghost::Block { places, turn, .. }) => (places[0], turn),
                    other => panic!("{other:?}"),
                };
                let (start, _) = place(me.frame(0, 0, FRAME));
                // The notch of the key that goes down comes on its own, as from the game.
                let notch = if held == key::RAISE { 1 } else { -i32::from(held == key::LOWER) };
                let mut ticks = me.frame(held, notch, 1.0 / rate).felt.len();
                for _ in 0..(long * rate) as i32 {
                    ticks += me.frame(held, 0, 1.0 / rate).felt.len();
                }
                let (end, turn) = place(me.frame(0, 0, 1.0 / rate));
                let steps = match held {
                    key::RAISE => (end.y - start.y) / 500,
                    key::LOWER => (start.y - end.y) / 500,
                    key::RIGHT => (end.x - start.x) / 500,
                    _ => ticks as i32,
                };
                assert!((steps - times).abs() <= 1, "{held} {long} {rate}: {steps}");
                if held == key::TURN {
                    assert_eq!(i32::from(turn), steps % 4);
                }
            }
        }
    }
}

#[test]
fn the_height_comes_back_with_the_same_piece_until_it_is_put_away() {
    let mut me = Player::new();
    let (floor, wall) = (Choice::Block(me.piece("plank_floor")), Choice::Block(me.piece("timber_wall")));
    let height = |me: &mut Player| match me.frame(0, 0, FRAME).proposal.map(|p| p.ghost) {
        Some(Ghost::Block { places, .. }) => places[0].y,
        other => panic!("{other:?}"),
    };
    me.grip.choose(Some(floor.clone()));
    let low = height(&mut me);
    me.frame(0, 2, FRAME);
    me.grip.swap(wall.clone());
    me.grip.swap(floor.clone());
    assert_eq!(height(&mut me), low + 1000);
    me.grip.swap(floor.clone());
    me.grip.swap(floor.clone());
    assert_eq!(height(&mut me), low + 1000);
    me.frame(key::BACK, 0, FRAME);
    me.grip.choose(Some(floor));
    assert_eq!(height(&mut me), low);
}

/// In a tight room a post just in front of an opening does not keep a line from it.
#[test]
fn an_opening_behind_a_post_is_reached() {
    let mut me = Player::new();
    let hearth = me.content.find_machine("hearth").unwrap();
    // Turned until the exit looks at the player.
    let (turn, port) = (0..4u8)
        .find_map(|t| {
            let ports = &me.content.machine(hearth).unwrap().ports;
            let toward = |p: &&ff_content::Port| p.flow == ff_content::Flow::Out && p.out.quarter_turns(t).z == -1;
            ports.iter().find(toward).map(|p| (t, p.pos.quarter_turns(t)))
        })
        .expect("a hearth has an exit");
    let pos = Pos::new(-port.x, 0, 9000 - port.z);
    let kind = BuildKind::Machine { id: hearth };
    me.scene.add(&me.content, EntityId(1), What::Block { kind, pos, turn });
    // A post half way along the look at the exit.
    let exit = [0.0, f64::from(port.y) / 1000.0, 9.0];
    let post = What::Block { kind: me.piece("timber_post"), pos: Pos::new(0, 0, 8000), turn: 0 };
    me.scene.add(&me.content, EntityId(2), post);
    me.at = exit;
    me.grip.choose(Some(Choice::Line(me.content.find_transport("belt_1").unwrap())));
    let shown = me.frame(0, 0, FRAME);
    let ghost = shown.proposal.map(|p| p.ghost);
    let Some(Ghost::Line { from: Some(from), .. }) = ghost else { panic!("{ghost:?}") };
    assert_eq!(from.port.entity, EntityId(1));
}

/// The key for many with the turn key mirrors a house in hand, and never a machine.
#[test]
fn a_house_in_hand_is_mirrored_and_a_machine_is_not() {
    let mut me = Player::new();
    let part = |kind, pos, turn| Part { kind, pos, turn, set: Default::default(), was: None };
    let stairs = me.piece("timber_stairs");
    let house = Section { parts: vec![part(stairs, Pos::new(3000, 0, 1000), 1)], ..Section::default() };
    let gable = me.piece("timber_gable_half");
    let end = Section { parts: vec![part(gable, Pos::new(3000, 0, 1000), 0)], ..Section::default() };
    assert_eq!(end.mirrored(&me.content).map(|s| s.parts[0].turn), Some(2));
    me.grip.choose(Some(Choice::Section(Arc::new(house))));
    let held = |me: &Player| match me.grip.tool().choice() {
        Some(Choice::Section(s)) => (s.parts[0].pos, s.parts[0].turn),
        other => panic!("{other:?}"),
    };
    me.frame(key::MANY, 0, FRAME);
    me.frame(key::MANY | key::TURN, 0, FRAME);
    assert_eq!(held(&me), (Pos::new(-3000, 0, 1000), 3));

    let hearth = BuildKind::Machine { id: me.content.find_machine("hearth").unwrap() };
    let works = Section { parts: vec![part(hearth, Pos::new(3000, 0, 1000), 0)], ..Section::default() };
    assert!(works.mirrored(&me.content).is_none());
}
