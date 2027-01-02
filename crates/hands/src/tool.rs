use crate::join::{self, Free, Lines};
use crate::moving::{Led, Moving};
use crate::onto;
use crate::route::{nearest_end, route, End, Route};
use crate::scene::{body_of, mm, real};
use crate::section::{End as RunEnd, Part, Run, Section, Setting, MOST_PIECES};
use crate::snap::{form, foundation, snap, Form};
use crate::{Hit, Scene, Socket, Thing, What};
use ff_api::{Box3, BuildKind, EntityId, Ground, PlayerCommand, PortRef, QuarterTurn};
use ff_base::Pos;
use ff_content::{Content, Flow, MachineKind, PortKind, TransportId, TransportKind};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Places snap to this grid, or to the fine one.
pub(crate) const GRID: i32 = 500;
const FINE: i32 = 100;
/// How far from the look a port still catches a line.
const CATCH: f64 = 1200.0;
/// So close to an opening one has to look to start a line there without one in hand.
const AT_PORT: f64 = 500.0;
/// A line without a port at hand runs this high above what is pointed at.
const LINE_HEIGHT: i32 = 1000;
/// The pieces of a row may stand so much farther apart than side by side.
const FARTHEST_APART: i32 = 20_000;
/// Room for a belt between copies that go on in each other.
const BETWEEN: i32 = 2000;
/// Moving less than this with the button down is no pull.
const CLICK: u32 = 500;
/// How many pieces a row holds to each side, and how many things are picked one by one.
pub const ROW: i32 = 10;
pub const MANY: usize = 50;
/// How far away things can be pointed at.
pub const REACH: f64 = 30_000.0;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Choice {
    Block(BuildKind),
    Line(TransportId),
    /// Taking things away.
    Remove,
    /// Choosing what to copy.
    Copy,
    /// A copied section, around its own middle.
    Section(Arc<Section>),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Ghost {
    /// One thing, or a row of the same.
    Block {
        kind: BuildKind,
        places: Vec<Pos>,
        turn: u8,
        size: Pos,
    },
    Line {
        kind: TransportId,
        points: Vec<Pos>,
        from: Option<Socket>,
        to: Option<Socket>,
    },
    /// The things that would go or be copied, and the corners of the area pulled open so far.
    Mark {
        entities: Vec<EntityId>,
        area: Option<[Pos; 2]>,
    },
    /// A copied section where it would stand, and its middle and turn there.
    Section {
        section: Arc<Section>,
        pos: Pos,
        turn: u8,
    },
}

/// What a click would do now.
#[derive(Clone, PartialEq, Debug)]
pub struct Proposal {
    pub ghost: Ghost,
    /// Empty when the click only adds a point to a line, or when it can't work.
    pub commands: Vec<PlayerCommand>,
    /// The line would run back over itself: a click does nothing.
    pub folded: bool,
    /// With it: the corner that can't be built, and the nearest end that would work.
    pub bend: Option<(Pos, Option<Pos>)>,
    /// Goes onto something that stands, so it is one click and never begins a row.
    pub single: bool,
    /// How a new machine or sorter is set.
    pub set: Setting,
    /// The same with the lines that come along by themselves, when there are any. It is built
    /// instead of `commands`.
    pub joined: Option<Arc<Section>>,
    /// The smallest [`Tool::apart`] that makes a difference here.
    pub least: i32,
}

impl Proposal {
    pub(crate) fn new(ghost: Ghost, commands: Vec<PlayerCommand>) -> Self {
        Self {
            ghost,
            commands,
            folded: false,
            bend: None,
            single: false,
            set: Setting::default(),
            joined: None,
            least: 0,
        }
    }

    /// The same, standing another way round.
    fn turned(&mut self, to: u8) {
        if let Ghost::Block { turn, .. } = &mut self.ghost {
            *turn = to;
        }
        for command in &mut self.commands {
            if let PlayerCommand::Place { turn, .. } = command {
                *turn = QuarterTurn::new(to);
            }
        }
    }

    /// The click asks for something, and doesn't only set a point.
    pub fn ready(&self) -> bool {
        !self.commands.is_empty() || matches!(self.ghost, Ghost::Section { .. })
    }

    /// The only wish, or the first of many.
    pub fn command(&self) -> Option<&PlayerCommand> {
        self.commands.first()
    }
}

/// Where the player looks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub eye: [f64; 3],
    pub way: [f64; 3],
    /// `None` when there is only sky.
    pub hit: Option<Hit>,
}

#[derive(Default)]
pub struct Tool {
    choice: Option<Choice>,
    turn: u8,
    lift_mm: i32,
    fine: bool,
    start: Option<Socket>,
    clicked: Vec<Pos>,
    /// The first piece of a row and the point that was looked at, while the button is down.
    row: Option<(Pos, [f64; 3])>,
    /// Where a thing stays while the player walks around it and moves it by hand.
    locked: Option<Pos>,
    /// Things already picked to go, and the only kind that may be picked.
    picked: Vec<EntityId>,
    only: Option<Choice>,
    /// The first corner of an area to copy, to take away or to lay anew, while the button is down.
    corner: Option<[f64; 3]>,
    /// How much farther apart than usual the pieces of a row stand, in millimetres.
    apart: i32,
    /// An opening chosen by key. It counts while its machine is looked at.
    opening: Option<PortRef>,
    /// What lines come along by themselves are made of.
    lines: Lines,
    /// How new machines are set, when they are the same as one that stands.
    pub(crate) like: Setting,
    /// What the section in hand was, when it is being moved, and the lines that follow it.
    moving: Option<Arc<Moving>>,
    led: Led,
    /// The key for many is down: what is done to one is done to all that belong to it.
    many: bool,
    /// The block or line that was in hand last and its height, for when it is taken again.
    before: Option<(Choice, i32)>,
}

impl Tool {
    /// Takes something in hand, or nothing. The turn stays, so a row of machines is quick. The
    /// height of the block or line held before comes back when it is taken again.
    pub fn choose(&mut self, choice: Option<Choice>) {
        let old = self.lift_mm;
        self.lift_mm = match &self.before {
            _ if choice.is_some() && choice == self.choice => old,
            Some((was, lift)) if Some(was) == choice.as_ref() => *lift,
            _ => 0,
        };
        if let Some(was @ (Choice::Block(_) | Choice::Line(_))) = &self.choice {
            self.before = Some((was.clone(), old));
        }
        // Another belt, pipe or shaft goes on from where the last one had got to. One that doesn't
        // fit the opening it began at starts anew, see `begun`.
        let lines = matches!((&self.choice, &choice), (Some(Choice::Line(_)), Some(Choice::Line(_))));
        self.choice = choice;
        if !lines {
            self.start = None;
            self.clicked.clear();
        }
        (self.row, self.locked, self.only) = (None, None, None);
        (self.corner, self.like, self.apart) = (None, Setting::default(), 0);
        self.opening = None;
        (self.moving, self.led) = (None, Led::default());
        self.picked.clear();
    }

    /// The pieces of a row closer together or farther apart, by whole grid steps. False when
    /// nothing is pulled whose pieces may stand apart: floors and walls never do.
    pub(crate) fn spread(&mut self, steps: i32) -> bool {
        let loose = match &self.choice {
            Some(Choice::Block(kind)) => !matches!(kind, BuildKind::Structure { .. }),
            Some(Choice::Section(_)) => true,
            _ => false,
        };
        if self.row.is_none() || !loose {
            return false;
        }
        let step = if self.fine { FINE } else { GRID };
        self.apart = (self.apart + steps * step).clamp(-FARTHEST_APART, FARTHEST_APART);
        true
    }

    /// The lines that come along with what is proposed, and the end of what the wheel can close.
    pub(crate) fn join(&mut self, content: &Content, scene: &Scene, proposal: &mut Proposal, free: Free) {
        if let (Some(Choice::Line(kind)), Some(_)) = (&self.choice, &self.start) {
            self.lines.used(content, *kind);
        }
        self.apart = self.apart.max(proposal.least);
        if let (Some(moving), Ghost::Section { section, pos, turn }) = (&self.moving, &mut proposal.ghost) {
            if !self.many {
                let runs = self.led.to(moving, content, scene, section, (*pos, *turn), free);
                Arc::make_mut(section).runs.extend(runs);
            }
            return;
        }
        if let (true, Ghost::Line { from: Some(from), to: Some(to), .. }) = (self.many, &proposal.ghost) {
            let ends = [from.port.entity, to.port.entity];
            proposal.joined = proposal.commands.first().and_then(|c| along_the_row(scene, ends, c, free));
            return;
        }
        if self.many || proposal.single {
            return;
        }
        let mut whole = match &proposal.ghost {
            Ghost::Block {
                kind: kind @ (BuildKind::Machine { .. } | BuildKind::Junction { .. }),
                places,
                turn,
                ..
            } => {
                let part =
                    |pos: &Pos| Part { kind: kind.clone(), pos: *pos, turn: *turn, set: self.like.clone(), was: None };
                Section { parts: places.iter().map(part).collect(), ..Section::default() }
            }
            Ghost::Section { section, .. } => (**section).clone(),
            _ => return,
        };
        let new = join::joins(content, scene, &whole, self.lines, free);
        if new.is_empty() {
            return;
        }
        whole.runs.extend(new);
        let whole = Arc::new(whole);
        match &mut proposal.ghost {
            Ghost::Section { section, .. } => *section = whole,
            _ => proposal.joined = Some(whole),
        }
    }

    /// Takes these things in hand to set them down elsewhere. How many pieces that is, lines
    /// included, or `None` when there is nothing to take or too much.
    pub(crate) fn pick_up(
        &mut self,
        content: &Content,
        scene: &Scene,
        chosen: &[EntityId],
        setting: &dyn Fn(EntityId) -> Setting,
    ) -> Option<usize> {
        let (section, moving) = Moving::of(content, scene, chosen, setting)?;
        let many = section.parts.len() + moving.gone.len() - moving.from.len();
        if many > MOST_PIECES {
            return None;
        }
        self.choose(Some(Choice::Section(Arc::new(section))));
        // As it stands, whatever was built before.
        self.turn = 0;
        self.moving = Some(Arc::new(moving));
        Some(many)
    }

    /// What is being moved, while the section in hand is no copy.
    pub fn moving(&self) -> Option<&Arc<Moving>> {
        self.moving.as_ref()
    }

    /// Machines built from now on are set like this, until something else is in hand.
    pub fn set_like(&mut self, set: Setting) {
        // Ropes are copied with a plan, not with a sample.
        self.like = Setting { tied: vec![], ..set };
    }

    /// Whether what is done to one thing is done to all that belong to it.
    pub fn set_many(&mut self, many: bool) {
        self.many = many;
    }

    /// Nothing is held in place, and no row is being pulled.
    pub(crate) fn is_loose(&self) -> bool {
        self.row.is_none() && self.locked.is_none()
    }

    pub fn choice(&self) -> Option<&Choice> {
        self.choice.as_ref()
    }

    /// Turns the house in hand left for right. False when what is held has a side that matters.
    pub(crate) fn mirror(&mut self, content: &Content) -> bool {
        let Some(Choice::Section(section)) = &self.choice else { return false };
        let Some(other) = section.mirrored(content).filter(|_| self.moving.is_none()) else { return false };
        self.choice = Some(Choice::Section(Arc::new(other)));
        true
    }

    pub fn rotate(&mut self, quarters: i8) {
        self.turn = (i16::from(self.turn) + i16::from(quarters)).rem_euclid(4) as u8;
    }

    /// Higher or lower by whole grid steps, for building in the air or in rough land.
    pub fn lift(&mut self, steps: i32) {
        let step = if self.fine { FINE } else { GRID };
        self.lift_mm = (self.lift_mm + steps * step).clamp(-20_000, 20_000);
    }

    pub fn set_fine(&mut self, fine: bool) {
        self.fine = fine;
    }

    pub fn fine(&self) -> bool {
        self.fine
    }

    /// The button goes down on something. True when it may become a row: then the click
    /// comes when the button is let go.
    pub fn press(&mut self, proposal: &Proposal, look: &Look) -> bool {
        if self.choice == Some(Choice::Copy) {
            return self.open_area(look);
        }
        if proposal.single || self.moving.is_some() {
            return false;
        }
        // A belt that begins nowhere yet: a pull chooses the belts that become this one.
        if let (Some(Choice::Line(_)), Ghost::Line { from: None, .. } | Ghost::Mark { .. }) =
            (&self.choice, &proposal.ghost)
        {
            return self.open_area(look);
        }
        if let (Ghost::Section { pos, .. }, None) = (&proposal.ghost, self.locked) {
            self.row = look.hit.map(|h| (*pos, h.point));
            return self.row.is_some();
        }
        if let Ghost::Block { kind, places, turn, .. } = &proposal.ghost {
            // A row goes on the way its first piece was turned by what it joined.
            self.turn = *turn;
            if matches!(kind, BuildKind::Vehicle { .. }) {
                return false;
            }
            let first = places.first().filter(|_| self.locked.is_none());
            self.row = first.and_then(|p| Some((*p, look.hit?.point)));
        }
        self.row.is_some()
    }

    /// The first corner of an area lies where the player looks. False when there is only sky.
    pub(crate) fn open_area(&mut self, look: &Look) -> bool {
        self.corner = look.hit.map(|h| h.point);
        self.corner.is_some()
    }

    /// Keeps the thing in hand where it is now, or lets it follow the look again.
    pub fn lock(&mut self, proposal: Option<&Proposal>) -> bool {
        self.locked = match (self.locked, proposal.map(|p| &p.ghost)) {
            (None, Some(Ghost::Block { places, .. })) => places.first().copied(),
            (None, Some(Ghost::Section { pos, .. })) => Some(*pos),
            _ => None,
        };
        self.row = None;
        self.locked.is_some()
    }

    /// Gives up the row or area that is being pulled. What is in hand stays there.
    pub(crate) fn let_go(&mut self) {
        (self.row, self.locked, self.corner) = (None, None, None);
    }

    /// Moves a locked thing by grid steps, as seen by someone who looks in the direction `turn`.
    pub fn nudge(&mut self, right: i32, up: i32, forward: i32, turn: u16) -> bool {
        let step = if self.fine { FINE } else { GRID };
        let Some(pos) = &mut self.locked else { return false };
        let quarters = (turn.wrapping_add(1 << 13) >> 14) as u8;
        *pos = pos.plus(Pos::new(right * step, up * step, forward * step).quarter_turns(quarters));
        true
    }

    /// Adds what the player looks at to the things that go together.
    pub fn pick(&mut self, scene: &Scene, look: &Look) {
        if self.choice != Some(Choice::Remove) || self.picked.len() >= MANY {
            return;
        }
        if let Some(entity) = self.goes(scene, look).filter(|e| !self.picked.contains(e)) {
            self.picked.push(entity);
        }
    }

    /// The same for many at once. When something else was in hand, taking away is now.
    pub fn pick_all(&mut self, entities: &[EntityId]) {
        self.corner = None;
        let have: BTreeSet<EntityId> = self.picked.iter().copied().collect();
        let left = MOST_PIECES.saturating_sub(self.picked.len());
        self.picked.extend(entities.iter().filter(|e| !have.contains(e)).take(left));
    }

    pub fn picked(&self) -> usize {
        self.picked.len()
    }

    /// From now on only things like the one in view go, or everything again.
    pub fn only_same(&mut self, scene: &Scene, look: &Look) -> bool {
        let seen = look.hit.and_then(|h| h.entity).and_then(|e| scene.get(e));
        self.only = if self.only.is_some() { None } else { seen.map(|t| t.what.alike()) };
        self.only.is_some()
    }

    fn goes(&self, scene: &Scene, look: &Look) -> Option<EntityId> {
        let entity = look.hit?.entity?;
        let what = scene.get(entity)?.what.alike();
        (self.only.is_none() || self.only == Some(what)).then_some(entity)
    }

    /// One step back: the last point, then the start, then the choice. False when empty.
    pub fn back(&mut self) -> bool {
        let held = self.row.take().is_some() || self.locked.take().is_some() || self.corner.take().is_some();
        let held = held || (self.choice == Some(Choice::Copy) && !std::mem::take(&mut self.picked).is_empty());
        if held || self.clicked.pop().is_some() || self.start.take().is_some() {
            return true;
        }
        let had = self.choice.is_some();
        self.choose(None);
        // Put away on purpose: the next time it starts on the ground.
        self.before = None;
        had
    }

    /// Something was taken away: a line that started there starts anew.
    pub fn forget(&mut self, entity: EntityId) {
        self.picked.retain(|e| *e != entity);
        if self.start.is_some_and(|s| s.port.entity == entity) {
            self.start = None;
            self.clicked.clear();
        }
    }

    /// What the tool shows for this look.
    pub fn propose(&self, content: &Content, ground: &dyn Ground, scene: &Scene, look: &Look) -> Option<Proposal> {
        match self.choice.as_ref()? {
            Choice::Remove => {
                let mut entities = self.picked.clone();
                if self.corner.is_some() {
                    let (found, area) = self.within(scene, look);
                    let kind = |e: &EntityId| scene.get(*e).map(|t| t.what.alike());
                    let fits = |e: &EntityId| self.only.is_none() || self.only == kind(e);
                    entities.extend(found.into_iter().filter(fits).take(MOST_PIECES));
                    return Some(Proposal::new(Ghost::Mark { entities, area }, vec![]));
                }
                entities.extend(self.goes(scene, look).filter(|e| !entities.contains(e) && entities.len() < MANY));
                if entities.is_empty() {
                    return None;
                }
                // Lines first: they would go with their machine, and then be missing.
                let line = |e: &EntityId| matches!(scene.get(*e).map(|t| &t.what), Some(What::Line { .. }));
                entities.sort_by_key(|e| !line(e));
                let commands = entities.iter().map(|e| PlayerCommand::Remove { entity: *e }).collect();
                Some(Proposal::new(Ghost::Mark { entities, area: None }, commands))
            }
            Choice::Block(kind) => {
                let (size, _) = body_of(content, kind)?;
                if let Some(refit) = refit(content, scene, look, kind) {
                    return Some(refit);
                }
                if self.row.is_some() {
                    let (places, least) = self.row_from(content, scene, look, kind, size);
                    return Some(Proposal { least, ..self.placed(kind, places, size) });
                }
                if let Some(pos) = self.locked {
                    return Some(self.placed(kind, vec![pos], size));
                }
                self.block(content, ground, scene, look, kind)
            }
            Choice::Line(kind) => self.line(content, scene, look, *kind),
            Choice::Copy => {
                let (found, area) = self.within(scene, look);
                Some(Proposal::new(Ghost::Mark { entities: found.into_iter().collect(), area }, vec![]))
            }
            Choice::Section(section) => self.section(content, ground, scene, look, section),
        }
    }

    /// Everything whose middle lies in the area pulled open, however high, with the lines
    /// that begin and end there. Without an area, what is looked at.
    fn within(&self, scene: &Scene, look: &Look) -> (BTreeSet<EntityId>, Option<[Pos; 2]>) {
        let area = self.area(look);
        let mut found: BTreeSet<EntityId> = self.picked.iter().copied().collect();
        // A click means what is looked at, a pull only what lies inside.
        let click = area.is_none_or(small);
        found.extend(look.hit.and_then(|h| h.entity).filter(|_| click));
        if let Some([a, b]) = area {
            let low = Pos::new(a.x.min(b.x), i32::MIN, a.z.min(b.z));
            let high = Pos::new(a.x.max(b.x), i32::MAX, a.z.max(b.z));
            let near = scene.near(&Box3 { low, high });
            let inside = |e: &EntityId| {
                scene.get(*e).is_some_and(|t| match &t.what {
                    What::Block { pos, .. } => (low.x..=high.x).contains(&pos.x) && (low.z..=high.z).contains(&pos.z),
                    What::Line { .. } => false,
                })
            };
            found.extend(near.iter().copied().filter(inside));
            let both = |e: &EntityId| match scene.get(*e).map(|t| &t.what) {
                Some(What::Line { from, to, .. }) => found.contains(&from.entity) && found.contains(&to.entity),
                _ => false,
            };
            let lines: Vec<EntityId> = near.iter().copied().filter(both).collect();
            found.extend(lines);
        }
        (found, area)
    }

    /// The two corners of the area that is being pulled open.
    fn area(&self, look: &Look) -> Option<[Pos; 2]> {
        let corner = self.corner?;
        let other = look.hit.map(|h| h.point).or_else(|| meets(look, corner, [0.0, 1.0, 0.0]))?;
        Some([mm(corner), mm(other)])
    }

    fn section(
        &self,
        content: &Content,
        ground: &dyn Ground,
        scene: &Scene,
        look: &Look,
        section: &Section,
    ) -> Option<Proposal> {
        let pos = match self.row.map(|(first, _)| first).or(self.locked) {
            Some(pos) => pos,
            None => {
                // What moves is as good as gone.
                let goes = |e: EntityId| self.moving.as_ref().is_some_and(|m| m.gone.contains(&e));
                let skips = |e: EntityId, t: &Thing| goes(e) || is_line(t);
                let hit = look.hit?;
                let skipped = hit.entity.is_some_and(|e| scene.get(e).is_some_and(|t| skips(e, t)));
                let hit = if skipped { scene.aim_at(ground, look.eye, look.way, REACH, &skips)? } else { hit };
                let (x, z) = (self.snap(hit.point[0]), self.snap(hit.point[2]));
                let floor = match hit.entity.and_then(|e| scene.get(e)) {
                    Some(thing) if hit.side.y > 0 => thing.bounds.high.y,
                    Some(thing) => thing.bounds.low.y,
                    None => {
                        let there = section.at(Pos::new(x, 0, z), self.turn);
                        let spaces = (0..there.parts.len()).filter_map(|i| there.space(content, i));
                        let corners = spaces.filter(|b| b.low.y == 0).flat_map(|b| {
                            let middle =
                                Pos::new(b.low.x + (b.high.x - b.low.x) / 2, 0, b.low.z + (b.high.z - b.low.z) / 2);
                            let (l, h) = (b.low, b.high);
                            [(l.x, l.z), (l.x, h.z), (h.x, l.z), (h.x, h.z), (middle.x, middle.z)]
                        });
                        let y = hit.point[1] as i32;
                        self.on_land(corners.map(|(x, z)| ground.bearing(Pos::new(x, y, z))).max()?)
                    }
                };
                Pos::new(x, floor + self.lift_mm, z)
            }
        };
        let there = section.at(pos, self.turn);
        let (there, least) = match self.row {
            Some((_, point)) => self.repeated(content, there, look, point)?,
            None => (there, 0),
        };
        let ghost = Ghost::Section { section: Arc::new(there), pos, turn: self.turn };
        Some(Proposal { least, ..Proposal::new(ghost, vec![]) })
    }

    /// The same copy again and again, side by side, from `point` to where the player looks. Copies
    /// that go on in each other leave room for a belt between them.
    fn repeated(&self, content: &Content, one: Section, look: &Look, point: [f64; 3]) -> Option<(Section, i32)> {
        let around = one.bounds(content)?;
        let points = || one.runs.iter().flat_map(|r| &r.points);
        let wide = |low: i32, high: i32, of: &dyn Fn(&Pos) -> i32| {
            let low = points().map(of).fold(low, i32::min);
            points().map(of).fold(high, i32::max) - low
        };
        let sides = [wide(around.low.x, around.high.x, &|p| p.x), wide(around.low.z, around.high.z, &|p| p.z)];
        let at = meets(look, point, [0.0, 1.0, 0.0]).unwrap_or(point);
        let (mut counts, mut steps, mut least) = ([0; 2], [Pos::default(); 2], 0);
        for (i, axis) in [0, 2].into_iter().enumerate() {
            let flush = (sides[i] + GRID - 1) / GRID * GRID;
            let to = |by: i32| if i == 0 { Pos::new(by, 0, 0) } else { Pos::new(0, 0, by) };
            let mut two = one.clone();
            two.join(one.at(to(flush + BETWEEN), 0));
            let goes_on = !join::joins(content, &Scene::default(), &two, self.lines, &|_, _, _| true).is_empty();
            let usual = flush + if goes_on { BETWEEN } else { 0 };
            let step = (usual + self.apart).max(flush);
            least = least.min(flush - usual);
            let far = at[axis] - point[axis];
            counts[i] = ((far.abs() / f64::from(step)).round() as i32).min(ROW - 1);
            steps[i] = to(if far < 0.0 { -step } else { step });
        }
        // No more than one plan may hold: the longer side gives way.
        while (counts[0] + 1) as usize * (counts[1] + 1) as usize * one.len() > MOST_PIECES && counts != [0; 2] {
            counts[usize::from(counts[1] > counts[0])] -= 1;
        }
        let mut all = Section::default();
        for k in 0..=counts[1] {
            for i in 0..=counts[0] {
                all.join(one.at(Pos::new(steps[0].x * i, 0, steps[1].z * k), 0));
            }
        }
        Some((all, least))
    }

    /// Rough land: on its highest point below, on a full step, so that neighbours end up level.
    fn on_land(&self, top: i32) -> i32 {
        let step = if self.fine { FINE } else { GRID };
        top.div_euclid(step) * step + if top.rem_euclid(step) > step / 10 { step } else { 0 }
    }

    /// Carries out a click. Gives the wishes to send.
    pub fn click(&mut self, proposal: &Proposal) -> Vec<PlayerCommand> {
        if proposal.folded {
            return vec![];
        }
        (self.row, self.locked, self.corner) = (None, None, None);
        self.picked.clear();
        self.opening = None;
        if let Ghost::Line { from, points, .. } = &proposal.ghost {
            // The opening of a line of another sort is forgotten.
            if self.start.is_some() && *from != self.start {
                self.start = None;
                self.clicked.clear();
            }
            if !proposal.commands.is_empty() {
                self.start = None;
                self.clicked.clear();
            } else if self.start.is_none() {
                self.start = *from;
            } else if let Some(p) = points.last().copied() {
                if self.clicked.last() != Some(&p) {
                    self.clicked.push(p);
                }
            }
        }
        proposal.commands.clone()
    }

    /// The pieces from the first one towards the look. Which way a row can go depends on
    /// the piece: floors to all sides, walls along and up, stairs on and up or side by side.
    fn row_from(&self, content: &Content, scene: &Scene, look: &Look, kind: &BuildKind, size: Pos) -> (Vec<Pos>, i32) {
        let Some((first, point)) = self.row else { return (vec![], 0) };
        let turned = |x, y, z| Pos::new(x, y, z).quarter_turns(self.turn);
        let (x, z) = (turned(size.x, 0, 0), turned(0, 0, size.z));
        let back = |p: Pos| Pos::new(-p.x, -p.y, -p.z);
        let up = Pos::new(0, size.y, 0);
        let along = if size.x >= size.z { x } else { z };
        let ways = match form(content, kind) {
            Some(Form::Slab) => vec![x, back(x), z, back(z)],
            Some(Form::Wall) => vec![along, back(along), up],
            Some(Form::Stairs) => vec![turned(0, size.y, size.z), turned(0, -size.y, -size.z), x, back(x)],
            _ if matches!(kind, BuildKind::Structure { .. }) => vec![up],
            _ => vec![x, back(x), z, back(z)],
        };
        let place = |way: Pos, n: i32| first.plus(Pos::new(way.x * n, way.y * n, way.z * n));
        // The point that was looked at goes along to every piece: how far beside the look?
        let beside = |way: Pos, n: i32| {
            let step = real(way).map(|v| v * f64::from(n));
            let d: [f64; 3] = std::array::from_fn(|i| point[i] + step[i] - look.eye[i]);
            let far = (0..3).map(|i| d[i] * look.way[i]).sum::<f64>();
            let long = d.iter().map(|v| v * v).sum::<f64>().sqrt().max(1.0);
            if far <= 0.0 {
                f64::MAX
            } else {
                (1.0 - (far / long).powi(2)).max(0.0).sqrt()
            }
        };
        // Floors and machines fill an area on their own height, walls one that stands up.
        let machine = |v: i32| if self.fine { v } else { (v + GRID - 1) / GRID * GRID };
        let sides = match (kind, form(content, kind)) {
            (_, Some(Form::Slab)) => Some((x, z)),
            (_, Some(Form::Wall)) => Some((along, up)),
            (BuildKind::Machine { .. } | BuildKind::Junction { .. }, _) => {
                Some((turned(machine(size.x), 0, 0), turned(0, 0, machine(size.z))))
            }
            _ => None,
        };
        let level = match form(content, kind) {
            Some(Form::Wall) => real(if size.x >= size.z { turned(0, 0, 1) } else { turned(1, 0, 0) }),
            _ => [0.0, 1.0, 0.0],
        };
        if let Some((a, b, at)) = sides.and_then(|(a, b)| Some((a, b, meets(look, point, level)?))) {
            let part = Part { kind: kind.clone(), pos: first, turn: self.turn, set: Setting::default(), was: None };
            let one = Section { parts: vec![part], ..Section::default() };
            let mut least = 0;
            // Machines and what joins belts may stand apart; before a row of machines a
            // splitter comes to each of them.
            let mut spaced = |side: Pos| {
                if matches!(kind, BuildKind::Structure { .. }) {
                    return side;
                }
                let flush = side.x.abs().max(side.z.abs());
                let to = |i: usize| at[i] - point[i];
                let ahead = to(0) * f64::from(side.x) + to(2) * f64::from(side.z) >= 0.0;
                let sign = if ahead { 1 } else { -1 };
                let way = Pos::new(side.x.signum() * sign, 0, side.z.signum() * sign);
                let junction = matches!(kind, BuildKind::Junction { .. });
                let beside = junction.then(|| join::step_beside(content, scene, &one, way, flush)).flatten();
                let usual = beside.unwrap_or(flush);
                least = least.min(flush - usual);
                let step = (usual + self.apart).max(flush);
                Pos::new(way.x * step, 0, way.z * step)
            };
            let (a, b) = (spaced(a), spaced(b));
            let steps = |side: Pos| {
                let side = real(side);
                let long = side.iter().map(|v| v * v).sum::<f64>().max(1.0);
                let far = (0..3).map(|i| (at[i] - point[i]) * side[i]).sum::<f64>() / long;
                (far.round() as i32).clamp(1 - ROW, ROW - 1)
            };
            let (i, k) = (steps(a), steps(b));
            let piece = |i: i32, k: i32| first.plus(Pos::new(a.x * i + b.x * k, a.y * i + b.y * k, a.z * i + b.z * k));
            let all = (0..=k.abs()).flat_map(|n| (0..=i.abs()).map(move |m| (m, n)));
            return (all.map(|(m, n)| piece(m * i.signum(), n * k.signum())).collect(), least);
        }
        let (_, way, n) = ways
            .iter()
            .flat_map(|w| (1..ROW).map(move |n| (*w, n)))
            .chain([(up, 0)])
            .map(|(w, n)| (beside(w, n), w, n))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((0.0, up, 0));
        ((0..=n).map(|i| place(way, i)).collect(), 0)
    }

    fn snap(&self, v: f64) -> i32 {
        let grid = if self.fine { FINE } else { GRID };
        (v / f64::from(grid)).round() as i32 * grid
    }

    /// The middle of something `size` wide, so that its sides lie on the grid.
    fn snap_middle(&self, v: f64, size: i32) -> i32 {
        let half = size / 2;
        self.snap(v - f64::from(half)) + half
    }

    fn block(
        &self,
        content: &Content,
        ground: &dyn Ground,
        scene: &Scene,
        look: &Look,
        kind: &BuildKind,
    ) -> Option<Proposal> {
        let (size, _) = body_of(content, kind)?;
        let (wide, deep) = if self.turn.is_multiple_of(2) { (size.x, size.z) } else { (size.z, size.x) };
        let mut hit = look.hit?;
        if self.lift_mm == 0 {
            if let Some((pos, turn)) = onto::into_belt(content, scene, &hit, kind, self.turn, &|v| self.snap(v)) {
                let mut new = self.placed(kind, vec![pos], size);
                new.turned(turn);
                new.single = true;
                return Some(new);
            }
        }
        if hit.entity.and_then(|e| scene.get(e)).is_some_and(is_line) {
            // Nothing stands on a belt: what lies behind it counts.
            hit = scene.aim_at(ground, look.eye, look.way, REACH, &|_, t| is_line(t))?;
        }
        let target = hit.entity.and_then(|e| scene.get(e));
        let mut at = hit.point;
        // The place along x and z when a neighbour decides it, not the grid.
        let mut exact = [None; 2];
        let mut floor = None;
        if let Some(thing) = target {
            let (low, high) = (thing.bounds.low, thing.bounds.high);
            let same = matches!((&thing.what, kind),
                (What::Block { kind: a, .. }, b) if a == b && matches!(b, BuildKind::Structure { .. }));
            if hit.side.y > 0 {
                // On top of it.
                floor = Some(high.y);
            } else if hit.side.y < 0 {
                floor = Some(low.y - size.y);
            } else {
                // Beside it, at the same height: rows of walls and floors join up.
                at[0] += f64::from(hit.side.x * wide / 2);
                at[2] += f64::from(hit.side.z * deep / 2);
                floor = Some(low.y);
            }
            if same {
                // The next piece lines up with this one, not with the grid.
                let middle = |a: i32, b: i32| a + (b - a) / 2;
                let (x, z) = (middle(low.x, high.x), middle(low.z, high.z));
                let face =
                    |side: i32, low: i32, high: i32, wide: i32| if side > 0 { high + wide / 2 } else { low - wide / 2 };
                if hit.side.x != 0 {
                    exact = [Some(face(hit.side.x, low.x, high.x, wide)), Some(z)];
                } else if hit.side.z != 0 {
                    exact = [Some(x), Some(face(hit.side.z, low.z, high.z, deep))];
                } else if (high.x - low.x, high.z - low.z) == (wide, deep) {
                    exact = [Some(x), Some(z)];
                }
            }
        }
        // With the fine grid the player places by hand, and nothing pulls the piece away.
        if let Some((place, turn)) = (!self.fine).then(|| snap(content, scene, look, &hit, kind, self.turn)).flatten() {
            let pos = place.plus(Pos::new(0, self.lift_mm, 0));
            let mut new = self.placed(kind, vec![pos], size);
            new.turned(turn);
            return Some(new);
        }
        let mut x = exact[0].unwrap_or_else(|| self.snap_middle(at[0], wide));
        let mut z = exact[1].unwrap_or_else(|| self.snap_middle(at[2], deep));
        let mine = matches!(kind, BuildKind::Machine { .. } | BuildKind::Junction { .. });
        // Beside another machine, the front or back edges come flush when they are nearly so.
        if let Some(thing) = target.filter(|_| mine && !self.fine && hit.side.y == 0) {
            let (low, high) = (thing.bounds.low, thing.bounds.high);
            let flush = |v: i32, low: i32, high: i32, wide: i32| {
                let edges = [low + wide / 2, high - wide / 2];
                edges.into_iter().filter(|e| (e - v).abs() < GRID).min_by_key(|e| (e - v).abs()).unwrap_or(v)
            };
            let standing = matches!(&thing.what, What::Block { kind: BuildKind::Machine { .. }, .. });
            if standing && hit.side.x != 0 && exact[1].is_none() {
                z = flush(z, low.z, high.z, deep);
            } else if standing && hit.side.z != 0 && exact[0].is_none() {
                x = flush(x, low.x, high.x, wide);
            }
        }
        let floor = floor.unwrap_or_else(|| {
            let mut top = i32::MIN;
            for i in 0..=4 {
                for k in 0..=4 {
                    let at = Pos::new(x - wide / 2 + wide / 4 * i, hit.point[1] as i32, z - deep / 2 + deep / 4 * k);
                    top = top.max(ground.bearing(at));
                }
            }
            // A foundation sits half in the land, so that the next ones reach into a rise.
            let sunk = if foundation(content, kind) { size.y / 2 } else { 0 };
            self.on_land(top) - sunk
        });
        let mut pos = Pos::new(x, floor + self.lift_mm, z);
        // Openings are lined up, not only middles.
        if mine && !self.fine {
            pos = join::line_up(content, scene, kind, pos, self.turn).unwrap_or(pos);
        }
        Some(self.placed(kind, vec![pos], size))
    }

    fn placed(&self, kind: &BuildKind, places: Vec<Pos>, size: Pos) -> Proposal {
        let place =
            |pos: &Pos| PlayerCommand::Place { kind: kind.clone(), pos: *pos, turn: QuarterTurn::new(self.turn) };
        let commands = places.iter().map(place).collect();
        let ghost = Ghost::Block { kind: kind.clone(), places, turn: self.turn, size };
        Proposal { set: self.like.clone(), ..Proposal::new(ghost, commands) }
    }

    fn line(&self, content: &Content, scene: &Scene, look: &Look, kind: TransportId) -> Option<Proposal> {
        let transport = content.transport(kind)?;
        let port = match transport.kind {
            TransportKind::Belt | TransportKind::Lift => PortKind::Belt,
            TransportKind::Pipe => PortKind::Pipe,
            TransportKind::Shaft => PortKind::Shaft,
            _ => return None,
        };
        if let Some(area) = self.area(look).filter(|a| self.start.is_none() && !small(*a)) {
            return Some(onto::swap_all(content, scene, area, kind));
        }
        let caught = self.catch(scene, look, port);
        let Some(start) = self.begun(port) else {
            if let Some(swap) = caught.is_none().then(|| self.over(content, scene, look, kind)).flatten() {
                return Some(swap);
            }
            let points = caught.map(|s| s.pos).into_iter().collect();
            let ghost = Ghost::Line { kind, points, from: caught, to: None };
            return Some(Proposal::new(ghost, vec![]));
        };
        let end = match caught {
            Some(s) => End { pos: s.pos, out: Some(s.out) },
            None => {
                let p = mm(look.hit?.point);
                let y = self.snap(f64::from(p.y + LINE_HEIGHT + self.lift_mm));
                // Openings may lie off the grid: straight on from the last point stays straight.
                let last = self.clicked.last().copied().unwrap_or(start.pos);
                let near = |v: i32, old: i32| {
                    let snapped = self.snap(f64::from(v));
                    if (snapped - old).abs() < GRID {
                        old
                    } else {
                        snapped
                    }
                };
                End { pos: Pos::new(near(p.x, last.x), y, near(p.z, last.z)), out: None }
            }
        };
        let from = End { pos: start.pos, out: Some(start.out) };
        let lift = transport.kind == TransportKind::Lift;
        let Route { points, clean, bend } = route(scene, from, &self.clicked, end, lift);
        let commands = caught.filter(|_| clean && points.len() > 1).map(|to| {
            // Goods run from an exit to an entrance, whichever was clicked first.
            let mut via: Vec<Pos> = points[1..points.len() - 1].to_vec();
            let (mut a, mut b) = (start.port, to.port);
            let forth = start.flow.fits(Flow::Out) && to.flow.fits(Flow::In);
            if !forth && port != PortKind::Shaft {
                std::mem::swap(&mut a, &mut b);
                via.reverse();
            }
            PlayerCommand::PlaceLine { kind, from: a, to: b, via }
        });
        let ghost = Ghost::Line { kind, points, from: Some(start), to: caught };
        // At an opening the end is the opening: nothing to move.
        let bend = bend
            .map(|at| (at, caught.is_none().then(|| nearest_end(scene, from, &self.clicked, end.pos, lift)).flatten()));
        Some(Proposal { folded: !clean, bend, ..Proposal::new(ghost, commands.into_iter().collect()) })
    }

    fn over(&self, content: &Content, scene: &Scene, look: &Look, kind: TransportId) -> Option<Proposal> {
        onto::swap(content, scene, look.hit?.entity?, kind, self.many)
    }

    /// The free port the player means: of the machine they look at, or close to the look.
    /// The free opening looked right at, and the plainest belt, pipe or shaft that fits it: the
    /// first of its kind in the content, so that nothing dearer is ever chosen for the player.
    pub(crate) fn port_at(&self, content: &Content, scene: &Scene, look: &Look) -> Option<(TransportId, Socket)> {
        if !matches!(self.choice, None | Some(Choice::Block(_))) {
            return None;
        }
        let point = look.hit?.point;
        // Where the look meets the thing, not what lies behind it on the way.
        let off = |s: &Socket| {
            let aside = (0..3).map(|i| (real(s.pos)[i] - point[i]).powi(2)).sum::<f64>().sqrt();
            (aside <= AT_PORT).then_some(aside)
        };
        let kinds = [
            (TransportKind::Belt, PortKind::Belt),
            (TransportKind::Pipe, PortKind::Pipe),
            (TransportKind::Shaft, PortKind::Shaft),
        ];
        let mut best: Option<(f64, TransportId, Socket)> = None;
        for (transport, port) in kinds {
            let Some(id) = content.transports.iter().position(|t| t.kind == transport) else { continue };
            // Only the opening the look would catch for a belt already in hand.
            let Some(socket) = self.catch(scene, look, port) else { continue };
            if let Some(aside) = off(&socket).filter(|a| best.as_ref().is_none_or(|b| *a < b.0)) {
                best = Some((aside, TransportId(id as u16), socket));
            }
        }
        best.map(|(_, id, socket)| (id, socket))
    }

    /// With a line in hand, the next opening of the machine looked at that the line could use:
    /// for those that are hidden behind it or close together. False when there is no choice.
    pub(crate) fn next_opening(&mut self, content: &Content, scene: &Scene, look: &Look) -> bool {
        let Some(Choice::Line(id)) = self.choice else { return false };
        let kind = match content.transport(id).map(|t| t.kind) {
            Some(TransportKind::Belt | TransportKind::Lift) => PortKind::Belt,
            Some(TransportKind::Pipe) => PortKind::Pipe,
            Some(TransportKind::Shaft) => PortKind::Shaft,
            _ => return false,
        };
        let Some(entity) = look.hit.and_then(|h| h.entity) else { return false };
        let Some(thing) = scene.get(entity) else { return false };
        let mut all: Vec<Socket> = scene.sockets(&thing.bounds, kind);
        all.retain(|s| s.port.entity == entity && self.fits(s, kind));
        all.sort_by_key(|s| s.port.port);
        if all.len() < 2 {
            return false;
        }
        // After the one that is caught now, whether by key or by the look.
        let now = self.catch(scene, look, kind).map(|s| s.port);
        let next = all.iter().position(|s| Some(s.port) == now).map_or(0, |n| (n + 1) % all.len());
        self.opening = Some(all[next].port);
        true
    }

    /// Whether a line from where it begins could end at this opening.
    fn fits(&self, s: &Socket, kind: PortKind) -> bool {
        self.begun(kind).is_none_or(|a| {
            a.port.entity != s.port.entity && (kind == PortKind::Shaft || a.flow != s.flow || a.flow == Flow::Both)
        })
    }

    /// A line in hand begins at this opening, as if it had been clicked.
    pub(crate) fn begin_at(&mut self, socket: Socket) {
        self.start = Some(socket);
    }

    /// Where the line in hand begins, if that opening fits it.
    fn begun(&self, kind: PortKind) -> Option<Socket> {
        self.start.filter(|s| s.kind == kind)
    }

    fn catch(&self, scene: &Scene, look: &Look, kind: PortKind) -> Option<Socket> {
        let (seen, entity) = look.hit.map_or((REACH, None), |h| (h.distance, h.entity));
        let end: [f64; 3] = std::array::from_fn(|i| look.eye[i] + look.way[i] * (seen + 1500.0));
        let r = 3.0 * CATCH;
        let area = Box3 {
            low: mm(std::array::from_fn(|i| look.eye[i].min(end[i]) - r)),
            high: mm(std::array::from_fn(|i| look.eye[i].max(end[i]) + r)),
        };
        let score = |s: &Socket| {
            let d: [f64; 3] = std::array::from_fn(|i| real(s.pos)[i] - look.eye[i]);
            let far = (0..3).map(|i| d[i] * look.way[i]).sum::<f64>();
            let off = (0..3).map(|i| (d[i] - look.way[i] * far).powi(2)).sum::<f64>().sqrt();
            // The machine in view offers its ports from further away than the ones behind it.
            let mine = entity == Some(s.port.entity);
            let hidden = far > seen + 1500.0 && !mine;
            (far > 0.0 && !hidden && off < if mine { 3.0 * CATCH } else { CATCH }).then_some({
                // Of two in one line the one that faces the player, then the nearer one.
                let away = (0..3).map(|i| real(s.out)[i] * look.way[i]).sum::<f64>() > 0.0;
                off + far * 0.05 + if away { CATCH } else { 0.0 }
            })
        };
        let chosen = self.opening.filter(|p| entity == Some(p.entity));
        if let Some(socket) = scene.sockets(&area, kind).into_iter().find(|s| Some(s.port) == chosen) {
            if self.fits(&socket, kind) {
                return Some(socket);
            }
        }
        scene
            .sockets(&area, kind)
            .into_iter()
            .filter(|s| self.fits(s, kind))
            .filter_map(|s| score(&s).map(|d| (d, s)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, s)| s)
    }
}

fn is_line(thing: &Thing) -> bool {
    matches!(thing.what, What::Line { .. })
}

/// The line that was drawn, and the same one again between all pairs that stand to each other as
/// its two ends do: one belt from a hearth to its chest, and every hearth of the row has one.
/// `None` when there is no other such pair.
fn along_the_row(scene: &Scene, ends: [EntityId; 2], line: &PlayerCommand, free: Free) -> Option<Arc<Section>> {
    let PlayerCommand::PlaceLine { kind, from, to, via } = line else { return None };
    let place = |e: EntityId| match &scene.get(e)?.what {
        What::Block { kind, pos, turn } => Some((kind, *pos, *turn)),
        What::Line { .. } => None,
    };
    let port = |e: EntityId, port: u8| scene.get(e)?.ports.get(usize::from(port)).map(|p| p.pos);
    let points: Vec<Pos> = [port(from.entity, from.port)?]
        .into_iter()
        .chain(via.iter().copied())
        .chain([port(to.entity, to.port)?])
        .collect();
    let (first, second) = (place(ends[0])?, place(ends[1])?);
    let mine = Run { kind: *kind, from: RunEnd::Thing(*from), to: RunEnd::Thing(*to), points, was: None };
    let mut runs = vec![mine];
    for entity in onto::row(scene, ends[0]) {
        let Some(other) = place(entity).filter(|o| entity != ends[0] && o.2 == first.2) else { continue };
        let by = Pos::new(other.1.x - first.1.x, other.1.y - first.1.y, other.1.z - first.1.z);
        let there = second.1.plus(by);
        let partner = scene.near(&Box3 { low: there, high: there }).into_iter();
        let Some(partner) = partner.filter(|e| place(*e) == Some((second.0, there, second.2))).min() else { continue };
        let moved = |end: PortRef| PortRef { entity: if end.entity == ends[0] { entity } else { partner }, ..end };
        let (a, b) = (moved(*from), moved(*to));
        let points: Vec<Pos> = runs[0].points.iter().map(|p| p.plus(by)).collect();
        if scene.is_free(a) && scene.is_free(b) && free(*kind, &points, [Some(a.entity), Some(b.entity)]) {
            runs.push(Run { kind: *kind, from: RunEnd::Thing(a), to: RunEnd::Thing(b), points, was: None });
        }
    }
    (runs.len() > 1).then(|| Arc::new(Section { runs, ..Section::default() }))
}

/// A mine in hand, pointed at one of another kind: a click sets it over the old one, which
/// keeps its place, belts and shafts.
fn refit(content: &Content, scene: &Scene, look: &Look, kind: &BuildKind) -> Option<Proposal> {
    let BuildKind::Machine { id } = *kind else { return None };
    let entity = look.hit?.entity?;
    let What::Block { kind: BuildKind::Machine { id: was }, pos, turn } = &scene.get(entity)?.what else {
        return None;
    };
    let digs = |m| content.machine(m).is_some_and(|m| m.kind == MachineKind::Extractor);
    (digs(id) && digs(*was) && id != *was).then(|| {
        let size = content.machine(id).map(|m| m.size).unwrap_or_default();
        let ghost = Ghost::Block { kind: kind.clone(), places: vec![*pos], turn: *turn, size };
        Proposal { single: true, ..Proposal::new(ghost, vec![PlayerCommand::Refit { entity, kind: id }]) }
    })
}

/// Whether the button went down and up at the same place.
fn small([a, b]: [Pos; 2]) -> bool {
    a.x.abs_diff(b.x).max(a.z.abs_diff(b.z)) < CLICK
}

/// Where the look goes through a level that holds `point`. `None` when it looks along it
/// or away from it.
fn meets(look: &Look, point: [f64; 3], level: [f64; 3]) -> Option<[f64; 3]> {
    let dot = |f: &dyn Fn(usize) -> f64| (0..3).map(|i| f(i) * level[i]).sum::<f64>();
    let far = dot(&|i| point[i] - look.eye[i]) / dot(&|i| look.way[i]);
    (far > 0.0 && far <= 2.0 * REACH).then(|| std::array::from_fn(|i| look.eye[i] + look.way[i] * far))
}
