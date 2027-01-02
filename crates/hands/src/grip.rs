use crate::join::Free;
use crate::section::{Section, Setting, MOST_PIECES};
use crate::{Choice, Ghost, Look, Moving, Proposal, Scene, Tool, What};
use ff_api::{EntityId, Ground, PlayerCommand, Refusal};
use ff_content::Content;
use std::sync::Arc;

/// Seconds that taking away takes.
const REMOVE_AFTER: f64 = 0.45;
/// Held longer than this, letting go of the key ends taking away; a short press keeps it on.
const SHORT: f64 = 0.25;
/// Seconds without a ghost after something was placed. Short, so that the next one can be aimed
/// at once: that one sees it land is the flash's part. A click counts during this time, too.
const CALM: f64 = 0.1;
/// A held key for turning, moving or height acts again after `WAIT` seconds, then every `AGAIN`.
const WAIT: f64 = 0.35;
const AGAIN: f64 = 0.09;
/// The keys that repeat, in the order of `Grip::since`.
const REPEATS: [u32; 8] =
    [key::TURN, key::TURN_BACK, key::RIGHT, key::LEFT, key::AWAY, key::NEAR, key::RAISE, key::LOWER];

/// The keys and buttons of building, as bits.
pub mod key {
    pub const PLACE: u32 = 1;
    pub const REMOVE: u32 = 1 << 1;
    /// With taking away: adds what is looked at to the things that go together. With a belt in hand:
    /// the whole line is laid anew, or the line that is being drawn comes to every pair of the row.
    /// While something is moved: its lines don't follow. With a sample in hand: the whole row is set like it. With
    /// anything else in hand: no lines come along by themselves.
    pub const MANY: u32 = 1 << 2;
    /// Quarter turns, clockwise and back.
    pub const TURN: u32 = 1 << 3;
    pub const TURN_BACK: u32 = 1 << 4;
    /// Between the normal and the fine grid.
    pub const GRID: u32 = 1 << 5;
    /// One step back, at last with empty hands.
    pub const BACK: u32 = 1 << 6;
    /// Keeps the ghost where it is, or lets it go.
    pub const LOCK: u32 = 1 << 7;
    /// Takes the same as what is looked at, set the same way; a click on others of its kind sets
    /// them so, too. With taking away: only this kind goes. With `MANY` it picks the thing itself up
    /// to set it down elsewhere, and while choosing what to copy, all that is chosen.
    pub const SAME: u32 = 1 << 8;
    /// With empty hands: opens what is looked at.
    pub const USE: u32 = 1 << 9;
    pub const RIGHT: u32 = 1 << 10;
    pub const LEFT: u32 = 1 << 11;
    pub const AWAY: u32 = 1 << 12;
    pub const NEAR: u32 = 1 << 13;
    /// Chooses what to copy: a click takes one thing, a pull everything in an area. The
    /// copy is in hand when the button is let go; with `MANY` more can be added first.
    pub const COPY: u32 = 1 << 14;
    /// Takes back what was built or taken away last, and does it again.
    pub const UNDO: u32 = 1 << 15;
    pub const REDO: u32 = 1 << 16;
    /// The keys for higher and lower, only to repeat while held: the notches are in `raise`.
    pub const RAISE: u32 = 1 << 17;
    pub const LOWER: u32 = 1 << 18;
}

/// What the fingers do in one frame.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Fingers {
    /// The keys that are down, and those that went down since the last frame. A key can have
    /// gone down and up again in between.
    pub held: u32,
    pub pressed: u32,
    /// Notches up or down, because a wheel can turn several in one frame.
    pub raise: i32,
}

/// What everything is judged by in one frame.
pub struct Sight<'a> {
    pub content: &'a Content,
    pub ground: &'a dyn Ground,
    pub scene: &'a Scene,
    pub look: Look,
    /// The direction of the look, 1/65536 of a turn clockwise from north.
    pub turn: u16,
    /// What a machine makes, as far as that is known.
    pub setting: &'a dyn Fn(EntityId) -> Setting,
    /// Whether a line may run there, for those that come along by themselves.
    pub free: Free<'a>,
}

/// What happened in the hands, for sounds, movements and lines of text.
#[derive(Clone, PartialEq, Debug)]
pub enum Felt {
    /// Something else is in hand now, or nothing.
    Holds(Option<Choice>),
    Uses(EntityId),
    /// The tool comes down.
    Strikes,
    /// A small sound: turned, raised, moved or kept.
    Ticks,
    /// The click can't work. Without a reason the line would run back over itself.
    Refuses(Option<Refusal>),
    /// The grid is fine now, or not.
    Fine(bool),
    /// Only one kind goes now, or everything.
    OnlySame(bool),
    /// So many pieces are copied.
    Copied(usize),
    /// So many pieces are picked up to be set down elsewhere.
    PickedUp(usize),
    /// A step was taken back, or done again; `any` is false when there was none.
    Back {
        again: bool,
        any: bool,
    },
}

/// What there is to show and to send after one frame.
#[derive(Default, Debug)]
pub struct Shown {
    /// `None` also for a moment after something was placed.
    pub proposal: Option<Proposal>,
    /// Why the click would be refused.
    pub why: Option<Refusal>,
    pub commands: Vec<PlayerCommand>,
    /// To be built as a whole. Never together with `commands`.
    pub section: Option<Arc<Section>>,
    /// These go first, because the section is what they were.
    pub moves: Option<Arc<Moving>>,
    /// How the machines of `commands` are set.
    pub set: Setting,
    pub felt: Vec<Felt>,
}

/// The hands of a player who builds: turns keys into what the tool does.
///
/// A click on a piece of a building may become a row and counts when the button is let go.
/// Taking away works in two ways: hold the key on something, or press it shortly and then
/// hold the button on whatever should go.
#[derive(Default)]
pub struct Grip {
    tool: Tool,
    row: bool,
    /// The key for many was down when the button went down: letting go of both counts as with it.
    row_many: bool,
    locked: bool,
    /// False after a screen closed until the button was let go: that click was for the screen.
    armed: bool,
    /// How long the key for taking away has been down, until it was let go once.
    key_down: Option<f64>,
    /// How long the same things have been about to go.
    removing: f64,
    marked: Vec<EntityId>,
    calm: f64,
    /// How long each key of `REPEATS` has been down since it was seen going down.
    since: [Option<f64>; REPEATS.len()],
}

impl Grip {
    /// Takes something in hand, or nothing.
    pub fn choose(&mut self, choice: Option<Choice>) {
        self.tool.choose(choice);
        (self.row, self.locked, self.key_down) = (false, false, None);
        self.removing = 0.0;
        self.marked.clear();
    }

    /// The same, but what is in hand already is put away: for the number keys.
    pub fn swap(&mut self, choice: Choice) {
        let same = self.tool.choice() == Some(&choice);
        self.choose((!same).then_some(choice));
    }

    /// For those who make every move themselves instead of calling `step`.
    pub fn tool(&self) -> &Tool {
        &self.tool
    }

    pub fn tool_mut(&mut self) -> &mut Tool {
        &mut self.tool
    }

    pub fn choice(&self) -> Option<&Choice> {
        self.tool.choice()
    }

    pub fn locked(&self) -> bool {
        self.locked
    }

    /// How far taking away has come: 0 to 1.
    pub fn removing(&self) -> f64 {
        self.removing / REMOVE_AFTER
    }

    /// Something was taken away.
    pub fn forget(&mut self, entity: EntityId) {
        self.tool.forget(entity);
    }

    /// A frame while a screen has the mouse: nothing that was begun goes on by itself.
    pub fn rest(&mut self) {
        if std::mem::take(&mut self.row) {
            self.tool.back();
        }
        (self.armed, self.removing) = (false, 0.0);
        self.key_down = None;
        self.since = Default::default();
    }

    /// One frame of `seconds`. `can` asks the simulation whether a proposal would be refused.
    pub fn step(
        &mut self,
        sight: &Sight,
        fingers: Fingers,
        seconds: f64,
        can: &mut dyn FnMut(&Proposal) -> Option<Refusal>,
    ) -> Shown {
        let mut out = Shown::default();
        let had = self.tool.choice().cloned();
        let again = self.repeats(fingers, seconds);
        self.keys(sight.content, fingers, again, &mut out.felt);
        let mut many = fingers.held & key::MANY != 0;
        if fingers.pressed & key::PLACE != 0 && !self.row {
            self.row_many = many;
        }
        many |= self.row && self.row_many;
        self.tool.set_many(many);
        let proposal = self.tool.hand_on(sight, many);
        let mut proposal =
            proposal.or_else(|| self.tool.propose(sight.content, sight.ground, sight.scene, &sight.look));
        if let Some(p) = &mut proposal {
            self.tool.join(sight.content, sight.scene, p, sight.free);
        }
        out.why = proposal.as_ref().and_then(&mut *can);
        // Keeping needs the ghost that is seen now.
        if fingers.pressed & key::LOCK != 0 && matches!(self.tool.choice(), Some(Choice::Block(_) | Choice::Section(_)))
        {
            self.row = false;
            self.locked = self.tool.lock(proposal.as_ref());
            out.felt.push(Felt::Ticks);
        }
        self.button(sight, fingers, proposal.as_ref(), &mut out);
        self.nudge(sight.turn, fingers.pressed, again, &mut out.felt);
        self.take_away(sight, fingers, seconds, proposal.as_ref(), &mut out);
        self.calm = (self.calm - seconds).max(0.0);
        out.proposal = proposal.filter(|_| self.calm == 0.0);
        if self.tool.choice() != had.as_ref() {
            out.felt.push(Felt::Holds(self.tool.choice().cloned()));
        }
        out
    }

    /// How often each key of `REPEATS` acts again in this frame. It depends only on the time
    /// the key has been down, so that it is the same at every frame rate.
    fn repeats(&mut self, fingers: Fingers, seconds: f64) -> [i32; REPEATS.len()] {
        let due = |long: f64| if long < WAIT { 0 } else { 1 + ((long - WAIT) / AGAIN) as i32 };
        std::array::from_fn(|i| {
            let down = fingers.held & REPEATS[i] != 0;
            let since = &mut self.since[i];
            if !down || fingers.pressed & REPEATS[i] != 0 {
                *since = down.then_some(0.0);
                return 0;
            }
            let Some(long) = since else { return 0 };
            let before = due(*long);
            *long += seconds;
            due(*long) - before
        })
    }

    fn keys(&mut self, content: &Content, fingers: Fingers, again: [i32; REPEATS.len()], felt: &mut Vec<Felt>) {
        let pressed = |key| fingers.pressed & key != 0;
        let holds = self.tool.choice().is_some();
        for (key, more, quarters) in [(key::TURN, again[0], 1), (key::TURN_BACK, again[1], -1)] {
            let times = i32::from(pressed(key)) + if holds { more } else { 0 };
            // With the key for many down, turning back and forth mirrors a house in hand.
            if fingers.pressed & key != 0 && fingers.held & key::MANY != 0 && self.tool.mirror(content) {
                felt.push(Felt::Ticks);
            } else if times > 0 {
                self.tool.rotate((times % 4) as i8 * quarters);
                felt.extend(holds.then_some(Felt::Ticks));
            }
        }
        let raise = fingers.raise + again[6] - again[7];
        if raise != 0 && holds {
            if self.locked {
                self.tool.nudge(0, raise, 0, 0);
            } else if !self.tool.spread(raise) {
                self.tool.lift(raise);
            }
            felt.push(Felt::Ticks);
        }
        if pressed(key::GRID) {
            self.tool.set_fine(!self.tool.fine());
            felt.push(Felt::Fine(self.tool.fine()));
        }
        if pressed(key::BACK) && holds {
            self.tool.back();
            (self.row, self.locked, self.removing) = (false, false, 0.0);
        }
    }

    fn button(&mut self, sight: &Sight, fingers: Fingers, proposal: Option<&Proposal>, out: &mut Shown) {
        let down = fingers.held & key::PLACE != 0;
        let pressed = |key| fingers.pressed & key != 0;
        self.armed |= !down;
        // Pressed once more while a row is open: at a low frame rate the button can go up and
        // down again between two frames.
        if self.row && (!down || pressed(key::PLACE)) {
            self.row = false;
            if self.tool.choice() == Some(&Choice::Copy) {
                self.copy(sight, fingers, proposal, out);
            } else if self.tool.choice() == Some(&Choice::Remove) {
                // What lies in the area is marked. Holding the button then takes it away.
                if let Some(Ghost::Mark { entities, .. }) = proposal.map(|p| &p.ghost) {
                    self.tool.pick_all(entities);
                }
                out.felt.push(Felt::Ticks);
            } else {
                self.place(proposal, out);
                // The new press is a click of its own, on one piece again.
                if pressed(key::PLACE) && matches!(self.tool.choice(), Some(Choice::Block(_) | Choice::Section(_))) {
                    let fresh = self.tool.propose(sight.content, sight.ground, sight.scene, &sight.look);
                    self.row = fresh.is_some_and(|p| self.tool.press(&p, &sight.look));
                }
            }
        } else if self.armed && pressed(key::PLACE) && self.tool.choice() == Some(&Choice::Remove) {
            // On the bare ground, with nothing marked yet, a pull opens an area.
            if self.tool.picked() == 0 && sight.look.hit.is_some_and(|h| h.entity.is_none()) {
                self.row = self.tool.open_area(&sight.look);
            }
        } else if self.armed && pressed(key::PLACE) {
            if let Some(p) = proposal {
                self.row = self.tool.press(p, &sight.look);
                if self.row && no_opening(p) {
                    // Heard at once. A pull from here chooses belts.
                    out.felt.push(Felt::Ticks);
                }
                if !self.row && self.tool.choice() != Some(&Choice::Copy) {
                    self.place(proposal, out);
                }
            }
        }
        if pressed(key::COPY) {
            let copies = self.tool.choice() == Some(&Choice::Copy);
            self.choose((!copies).then_some(Choice::Copy));
        }
        if pressed(key::SAME) {
            let chosen = match (self.tool.choice(), proposal.map(|p| &p.ghost)) {
                (Some(Choice::Remove), _) => vec![],
                (Some(Choice::Copy), Some(Ghost::Mark { entities, .. })) => entities.clone(),
                _ if fingers.held & key::MANY != 0 => sight.look.hit.and_then(|h| h.entity).into_iter().collect(),
                _ => vec![],
            };
            if !chosen.is_empty() {
                (self.row, self.locked) = (false, false);
                out.felt.push(match self.tool.pick_up(sight.content, sight.scene, &chosen, sight.setting) {
                    Some(n) => Felt::PickedUp(n),
                    None => Felt::Refuses(Some(Refusal::NotPossibleHere {})),
                });
                return;
            }
        }
        let Some(entity) = sight.look.hit.and_then(|h| h.entity) else { return };
        if pressed(key::USE) && self.tool.choice().is_none() {
            out.felt.push(Felt::Uses(entity));
        }
        if pressed(key::SAME) {
            if self.tool.choice() == Some(&Choice::Remove) {
                out.felt.push(Felt::OnlySame(self.tool.only_same(sight.scene, &sight.look)));
            } else if self.tool.next_opening(sight.content, sight.scene, &sight.look) {
                out.felt.push(Felt::Ticks);
            } else if let Some((id, socket)) = self.tool.port_at(sight.content, sight.scene, &sight.look) {
                self.choose(Some(Choice::Line(id)));
                self.tool.begin_at(socket);
            } else if let Some(thing) = sight.scene.get(entity) {
                self.choose(Some(thing.what.alike()));
                self.tool.set_like((sight.setting)(entity));
            }
        }
    }

    /// The button was let go over what is to be copied.
    fn copy(&mut self, sight: &Sight, fingers: Fingers, proposal: Option<&Proposal>, out: &mut Shown) {
        let Some(Ghost::Mark { entities, .. }) = proposal.map(|p| &p.ghost) else { return };
        if fingers.held & key::MANY != 0 {
            self.tool.pick_all(entities);
            out.felt.push(Felt::Ticks);
            return;
        }
        let chosen = entities.iter().copied().collect();
        let section = Section::of(sight.scene, &chosen, sight.setting).and_then(|s| s.loose(sight.content));
        match section {
            Some(s) if s.len() <= MOST_PIECES => {
                out.felt.push(Felt::Copied(s.len()));
                self.choose(Some(Choice::Section(Arc::new(s))));
            }
            Some(_) => {
                self.tool.back();
                out.felt.push(Felt::Refuses(Some(Refusal::TooLong {})));
            }
            None => {
                self.tool.back();
                out.felt.push(Felt::Ticks);
            }
        }
    }

    fn nudge(&mut self, turn: u16, pressed: u32, again: [i32; REPEATS.len()], felt: &mut Vec<Felt>) {
        let ways = [(key::RIGHT, 1, 0), (key::LEFT, -1, 0), (key::AWAY, 0, 1), (key::NEAR, 0, -1)];
        for (i, (key, right, forward)) in ways.into_iter().enumerate() {
            let times = i32::from(pressed & key != 0) + again[2 + i];
            if self.locked && times > 0 {
                self.tool.nudge(right * times, 0, forward * times, turn);
                felt.push(Felt::Ticks);
            }
        }
    }

    fn place(&mut self, proposal: Option<&Proposal>, out: &mut Shown) {
        let Some(proposal) = proposal else { return };
        if proposal.folded || out.why.is_some() {
            // A row that can't be built is given up, the piece stays in hand.
            if !self.locked {
                self.tool.let_go();
            }
            out.felt.push(Felt::Refuses(out.why.clone()));
            return;
        }
        if no_opening(proposal) {
            self.tool.let_go();
            return;
        }
        if matches!(proposal.ghost, Ghost::Mark { .. }) && proposal.commands.is_empty() {
            // Nothing in the area that could be better.
            self.tool.let_go();
            out.felt.push(Felt::Ticks);
            return;
        }
        let commands = self.tool.click(proposal);
        out.section = proposal.joined.clone();
        out.commands.extend(commands.into_iter().filter(|_| out.section.is_none()));
        out.set = proposal.set.clone();
        if let Ghost::Section { section, .. } = &proposal.ghost {
            out.section = Some(section.clone());
        }
        out.felt.push(Felt::Strikes);
        self.locked = false;
        out.moves = self.tool.moving().cloned();
        if out.moves.is_some() {
            // It stands only once.
            self.choose(None);
        }
        if matches!(proposal.ghost, Ghost::Block { .. } | Ghost::Section { .. }) {
            self.calm = CALM;
        }
    }

    fn take_away(
        &mut self,
        sight: &Sight,
        fingers: Fingers,
        seconds: f64,
        proposal: Option<&Proposal>,
        out: &mut Shown,
    ) {
        let down = fingers.held & key::REMOVE != 0;
        let removes = self.tool.choice() == Some(&Choice::Remove);
        if fingers.pressed & key::REMOVE != 0 {
            // What was chosen for copying can go as well.
            let chosen = match (self.tool.choice(), proposal.map(|p| &p.ghost)) {
                (Some(Choice::Copy), Some(Ghost::Mark { entities, .. })) => entities.clone(),
                _ => vec![],
            };
            self.choose((!removes).then_some(Choice::Remove));
            self.tool.pick_all(&chosen);
            self.key_down = (!removes).then_some(0.0);
            return;
        }
        if !removes {
            return;
        }
        match &mut self.key_down {
            Some(long) if down => *long += seconds,
            Some(long) => {
                let long = *long > SHORT;
                self.key_down = None;
                if long {
                    self.choose(None);
                    return;
                }
            }
            None => {}
        }
        if fingers.held & key::MANY != 0 {
            self.tool.pick(sight.scene, &sight.look);
        }
        let marked = match proposal.map(|p| &p.ghost) {
            Some(Ghost::Mark { entities, .. }) => entities.as_slice(),
            _ => &[],
        };
        let going = !self.row && (down || (self.armed && fingers.held & key::PLACE != 0));
        if !going || marked.is_empty() || marked != self.marked {
            self.removing = 0.0;
        } else {
            self.removing += seconds;
            if self.removing >= REMOVE_AFTER {
                self.removing = 0.0;
                self.place(proposal, out);
            }
        }
        self.marked = marked.to_vec();
    }
}

/// A line in hand, and no opening in view to start at.
fn no_opening(p: &Proposal) -> bool {
    matches!(p.ghost, Ghost::Line { from: None, .. }) && p.commands.is_empty()
}

impl What {
    /// What to take in hand to build the same.
    pub fn alike(&self) -> Choice {
        match self {
            What::Block { kind, .. } => Choice::Block(kind.clone()),
            What::Line { kind, .. } => Choice::Line(*kind),
        }
    }
}
