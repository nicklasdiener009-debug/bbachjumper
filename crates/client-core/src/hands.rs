//! What the player looks at, holds and would build with a click. `ff-hands` finds out what
//! is meant; whether it is allowed says the same code as for every other wish.

use crate::grasp::Grasp;
use crate::view::{Outline, View, HAND_REACH_MM};
use crate::work::Game;
use crate::work::{section_of, Left, Work};
use crate::{Client, Shape, Source};
use ff_api::{
    Box3, BuildKind, DepositId, EntityId, GroundAct, Help, Marked, PlayerCommand, PlayerId, Refusal, SignedOn, Stack,
    GATHER_REACH_MM,
};
use ff_base::Pos;
use ff_content::{Amounts, ByHand, ItemId, MachineId, MachineKind, TransportId, TransportKind};
use ff_hands::{
    key, Choice, Eyes, Felt, Fingers, Ghost, Grip, Hit, Look, Moving, Proposal, Scene, Section, Setting, Step, Unread,
    REACH,
};
use ff_protocol::Doing;
use ff_terrain::ThingKind;
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// An ore place this close to what is looked at is meant, too.
const ORE_MM: u64 = 12_000;
/// How far off a horse or cart may be looked at to get on; the server says if it is too far.
const MOUNT_MM: f64 = 4000.0;
/// The server says which signs are seen; from so far one can at most tell on whom.
const SIGNS_MM: f64 = 30_000.0;
/// From the saddle one looks this much higher than on foot, in metres.
const SADDLE_M: f64 = 0.55;
/// So far the head comes down for whoever lies on the ground.
const LIES_M: f64 = 1.3;
/// The driver of a steam wagon stands on its deck.
const DECK_M: f64 = 0.9;
/// Whoever rows sits on the bench, so much lower than they stand.
const BENCH_M: f64 = -0.24;
/// Who crouches has the eyes so much lower.
const CROUCH_M: f64 = 0.5;
/// The lens of a clockwork spider is so much lower than the eyes of somebody who stands.
const SPIDER_M: f64 = 1.3;
/// So much beside it a look still means the spider: it is small, and it runs.
const BESIDE_MM: i32 = 200;
/// Farther out there is no land, and whole numbers would overflow.
const FARTHEST_MM: f64 = 100_000_000.0;
/// So many seconds the key is held to turn the hour of the world.
const TURN_SECONDS: f64 = 1.5;
/// While the key is held, each step of raising something comes so many seconds after the last.
const NEXT_STEP: f64 = 0.3;
/// A body that is looked at to treat its wounds. A little wider than it is.
const MATE_MM: Pos = Pos::new(800, 1900, 800);
/// Half the width of a parcel when looking at it.
const PARCEL_MM: i32 = 500;
/// The use key at a chest fetches enough for so many of the thing in hand, or for such a line.
const FETCH_PIECES: u32 = 10;
const FETCH_LINE: Pos = Pos::new(50_000, 0, 0);

#[derive(Default)]
pub struct Hands {
    pub scene: Scene,
    pub grip: Grip,
    pub eyes: Eyes,
    /// What the last look showed and a click will do.
    proposal: Option<Proposal>,
    /// What is looked at with empty hands.
    pub seen: Option<EntityId>,
    /// What is still being built or taken away, and what can be taken back.
    pub work: Work,
    /// The eye and the look of the last frame, millimetres and a unit way.
    looking: Option<([f64; 3], [f64; 3])>,
    /// Seconds until the next step at an outline, while the key is held.
    rests: f64,
    /// What the use key went down at, until it is let go: a held key does no other thing than that.
    from: Use,
    /// What is gathered while a key is held.
    pub(crate) grasp: Option<crate::grasp::Grasp>,
    /// Seconds for which the key has been held at the great clock.
    turning: f64,
    /// The tick in which the hand last struck at nothing, and with which tool.
    pub(crate) swung: Option<(u64, Option<ItemId>)>,
    /// The button went down where nothing is to be had, and still is.
    strikes: bool,
    /// The tool that worked last and waits in the hand.
    pub(crate) tool: Option<ItemId>,
}

/// What a look shows.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Sight {
    pub hit: Option<Hit>,
    pub ore: Option<DepositId>,
    pub ghost: Option<Planned>,
    /// What the use key would do with empty hands, for a hint.
    pub use_would: Use,
    /// What the use key, or a click, would gather by hand.
    pub gathers: Option<ItemId>,
    /// The simplest tool that would get what is really there, if the bag has none that does.
    pub lacks_tool: Option<ItemId>,
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Use {
    #[default]
    Nothing,
    Open,
    Gather,
    GetOn,
    GetOff,
    /// Pull the key part out of another team's machine.
    Steal,
    /// One blow against another team's wall, floor, door or gate.
    Strike,
    /// Put down the key part that is carried.
    Drop,
    /// Take up the key part that lies here, or send it home.
    PickUp,
    /// Use the raid tool in the bag against another team's defence.
    Beat,
    /// Take from another team's cart, in a raid on it.
    Rob,
    /// One blow of mending on an own wall while the team is raided.
    Repair,
    /// Put the false key part into an own switched-off machine whose key part is out.
    Decoy,
    /// Leave an expedition at the way out, or take its stairs.
    Leave,
    /// Take what is in the chest of an expedition that is within reach.
    Loot,
    /// Take the goods off a belt or lift: all of the sort that is nearest its end.
    Take,
    /// Take out of an own chest what the thing in hand still needs.
    Fetch,
    /// Climb over another team's wall with the hook in the bag.
    Climb,
    /// Throw cold water on the hot rock behind a Fire Stack.
    Quench,
    /// Fit the next goods into the outline of something that is being raised.
    Fit,
    /// Everything is in it: a blow of the hammer.
    Hammer,
    /// Open a Flood Gate.
    Flood,
    /// Let the logs in the bag go down a Log Slide.
    Drive,
    /// Tell a clockwork hound to follow.
    Heel,
    /// Tell it to stay.
    Stay,
    /// Wind it up.
    Wind,
    /// Ride the cage of a mine down a level.
    CageDown,
    /// Ride the cage of a mine up.
    CageUp,
    /// Knock on another team's floor: a hollow one has a cellar, and its goods go into the sack.
    Knock,
    /// Dig a cellar under an own floor.
    Dig,
    /// Wind up an own clockwork guard with the winding key in the bag.
    WindGuard,
    /// Let go of the clockwork spider: it waits there, and one is back in the own body.
    LetGo,
    /// Lay a hand on another team's clockwork spider, and it stops.
    Catch,
    /// Take another team's clockwork spider apart that lies there.
    TakeApart,
    /// Take a clockwork spider of the own team back into the bag.
    PickUpSpider,
    /// Pick up a small find, or empty a chest of the land.
    PickFind,
    /// Show a clockwork apprentice a round of work.
    Teach,
    /// It has seen the whole round.
    Learnt,
    /// Treat the wounded player of the own team who is looked at.
    Bandage,
    /// Everything is in it, and it is heavy: one heave.
    Heave,
    /// The same, and what pulled along at the last one: a horse or hand cart, a crane, somebody of the team.
    HeaveBeast,
    HeaveCrane,
    HeaveTogether,
    /// Offer fodder to a sheep of a wild flock: it follows.
    Lead,
    /// Offer fodder to a wild horse: it is the team's.
    Tame,
    /// Call an early night at the great clock, with the key held; the key that raises calls a storm.
    TurnHour,
    /// The same, while the clock still rests.
    HourRests,
    /// Drink from the open water one stands at.
    Drink,
    /// Hand over what the great event asks for that one stands at.
    Give,
}

impl Use {
    /// A step at an outline. Held, the key goes from one step to the next.
    fn raises(self) -> bool {
        use Use::{Fit, Hammer, Heave, HeaveBeast, HeaveCrane, HeaveTogether};
        matches!(self, Fit | Hammer | Heave | HeaveBeast | HeaveCrane | HeaveTogether)
    }
}

/// What a click would do.
#[derive(Clone, PartialEq, Debug)]
pub struct Planned {
    pub ghost: Ghost,
    /// The click sends a wish. Otherwise it sets a point of a line.
    pub ready: bool,
    /// The line would run back over itself, and a click does nothing.
    pub turns_back: bool,
    pub allowed: Result<(), Refusal>,
    /// Also what can't be paid or isn't allowed has a price.
    pub cost: Amounts,
    /// What would be taken away for it, because it moves. Of blocks that find no room: what
    /// stands in their way, to be lit up.
    pub goes: Vec<EntityId>,
}

impl Client {
    /// Takes something in hand, or nothing. False, and nothing in hand, when a kind of
    /// transport can't be laid as a line, or doesn't exist.
    pub fn hold(&mut self, choice: Option<Choice>) -> bool {
        let content = &self.view.content;
        let exists = match &choice {
            None | Some(Choice::Remove | Choice::Copy | Choice::Section(_)) => true,
            Some(Choice::Block(BuildKind::Machine { id })) => content.machine(*id).is_some(),
            Some(Choice::Block(BuildKind::Structure { id })) => content.structure(*id).is_some(),
            Some(Choice::Block(BuildKind::Junction { id })) => {
                content.transport(*id).is_some_and(|t| t.kind.is_junction())
            }
            Some(Choice::Block(BuildKind::Vehicle { id })) => ff_animals::is_mount(content, *id),
            Some(Choice::Line(id)) => {
                use TransportKind::{Belt, Lift, Pipe, Shaft};
                content.transport(*id).is_some_and(|t| matches!(t.kind, Belt | Lift | Pipe | Shaft))
            }
        };
        let hands = &mut self.view.hands;
        hands.proposal = None;
        hands.grip.choose(choice.filter(|_| exists));
        exists
    }

    /// The way to hold a transport: some stand on the ground, others run between openings.
    pub fn choice_of(&self, id: TransportId) -> Choice {
        use TransportKind::{Belt, HandCart, Lift, Mount, Pipe, Shaft, Skiff};
        match self.view.content.transport(id).map(|t| t.kind) {
            Some(Belt | Lift | Pipe | Shaft) => Choice::Line(id),
            Some(Mount | HandCart | Skiff) => Choice::Block(BuildKind::Vehicle { id }),
            _ => Choice::Block(BuildKind::Junction { id }),
        }
    }

    pub fn rotate(&mut self, quarters: i32) {
        self.view.hands.grip.tool_mut().rotate((quarters % 4) as i8);
    }

    /// Higher or lower by whole steps of the grid.
    pub fn raise(&mut self, steps: i32) {
        self.view.hands.grip.tool_mut().lift(steps.clamp(-1000, 1000));
    }

    pub fn fine_grid(&mut self, fine: bool) {
        self.view.hands.grip.tool_mut().set_fine(fine);
    }

    /// One step back: the last point of a line, its start, then what is in hand. Gives
    /// whether something is still in hand.
    pub fn back(&mut self) -> bool {
        let hands = &mut self.view.hands;
        hands.proposal = None;
        hands.grip.tool_mut().back();
        hands.grip.choice().is_some()
    }

    /// What the use key does with empty hands. The false key part comes first: it needs to
    /// know what is inside the machine, which only the client's copy of the factory says.
    fn used(
        &self,
        look: &Look,
        eye: [f64; 3],
        direction: [f64; 3],
        ore: Option<DepositId>,
    ) -> (Use, Option<PlayerCommand>) {
        match look.hit.and_then(|h| h.entity).and_then(|e| self.decoy(e)) {
            Some(place) => (Use::Decoy, Some(place)),
            None => used(&self.view, &self.source, look, eye, direction, ore),
        }
    }

    /// Putting the false key part into this machine, when that is what the hands are for:
    /// an own machine that is off, lacks its key part and is worth a raider's while, with a
    /// hollow heart in the bag and no real part.
    fn decoy(&self, entity: EntityId) -> Option<PlayerCommand> {
        let view = &self.view;
        // From the first sign-up to the end of the raid the server lets nobody touch key parts.
        let raid = &view.progress.raid;
        if raid.raided || raid.raiding || !raid.agreed.is_empty() {
            return None;
        }
        let built = view.building.get(entity).filter(|b| b.team == view.team)?;
        if !matches!(built.shape, Shape::Block { kind: BuildKind::Machine { .. }, .. }) {
            return None;
        }
        let near = view.building.distance(&view.content, entity, view.walker.pos)?;
        let item = view.content.find_item(crate::HOLLOW_HEART)?;
        let inside = self.machine(entity)?;
        let tier = *view.content.balance.get("raid_steal_tier")?;
        let wanted = inside.key_part.filter(|part| view.count(*part) == 0)?;
        let fits = near <= HAND_REACH_MM && inside.part_missing && !inside.on && i64::from(inside.shown_tier()) >= tier;
        (fits && wanted != item && view.count(item) > 0).then_some(PlayerCommand::PlacePart { machine: entity, item })
    }

    /// What is seen from `eye` (in millimetres) in a direction of any length, and what a
    /// click would do there.
    pub fn look(&mut self, eye: [f64; 3], direction: [f64; 3]) -> Sight {
        let view = &mut self.view;
        view.hands.proposal = None;
        let Some(look) = aimed(view, eye, direction) else { return Sight::default() };
        view.hands.looking = Some((look.eye, look.way));
        let Hands { scene, grip, .. } = &view.hands;
        let proposal = grip.tool().propose(&view.content, &*view.land, scene, &look);
        let ghost = proposal.as_ref().map(|p| planned(view, p, grip.tool().moving()));
        view.hands.proposal = proposal;
        let ore = look.hit.and_then(|h| ore_at(view, &h));
        let parcel = parcel_at(view, eye, direction, look.hit.map(|h| h.distance));
        let outline = outline_at(view, eye, direction, look.hit).filter(|_| parcel.is_none() && ghost.is_none());
        let ghost = outline.and_then(|e| shown_outline(view, e)).or(ghost);
        let (would, command) = match (parcel, outline) {
            (Some(_), _) => (Use::Open, None),
            (None, Some(entity)) => (raises(view, entity), None),
            (None, None) => self.used(&look, eye, direction, ore),
        };
        let use_would = if self.view.hands.grip.choice().is_none() { would } else { Use::Nothing };
        let (gathers, lacks_tool) = gathered(&self.view, command.as_ref().filter(|_| use_would == Use::Gather));
        Sight { hit: look.hit, ore, ghost, use_would, gathers, lacks_tool }
    }

    /// One frame of building, instead of `rotate`, `raise`, `fine_grid`, `back`, `look` and
    /// `click`: the fingers do it all, and wishes are sent. `None` while a screen has the mouse.
    pub fn handle(
        &mut self,
        eye: [f64; 3],
        direction: [f64; 3],
        fingers: Option<Fingers>,
        seconds: f64,
    ) -> (Sight, Vec<Felt>) {
        let view = &mut self.view;
        view.hands.proposal = None;
        view.hands.seen = None;
        let look = aimed(view, eye, direction);
        if let Some(look) = &look {
            view.hands.looking = Some((look.eye, look.way));
        }
        let (Some(look), Some(fingers)) = (look, fingers) else {
            view.hands.grip.rest();
            (view.hands.from, view.hands.strikes) = (Use::Nothing, false);
            self.let_go();
            return Default::default();
        };
        if view.walker.crawls.is_some() {
            // A spider has no hands.
            view.hands.grip.choose(None);
        }
        let empty = view.hands.grip.choice().is_none();
        view.hands.seen = look.hit.and_then(|h| h.entity).filter(|_| empty);
        let mut grip = std::mem::take(&mut view.hands.grip);
        let turn = (look.way[0].atan2(look.way[2]) / TAU * 65536.0).round() as i32 as u16;
        let setting = |e| self.source.setting(view, e);
        // What moves now, and what is picked up in this very frame shows its lines in the next.
        let moving = grip.tool().moving().cloned();
        let nothing = BTreeSet::new();
        let gone = moving.as_ref().map_or(&nothing, |m| &m.gone);
        let free = |kind, points: &[Pos], ends| view.line_may_come(kind, points, ends, gone);
        let sight = ff_hands::Sight {
            content: &view.content,
            ground: &*view.land,
            scene: &view.hands.scene,
            look,
            turn,
            setting: &setting,
            free: &free,
        };
        let mut plan = None;
        let seconds = if seconds.is_finite() { seconds.clamp(0.0, 1.0) } else { 0.0 };
        let mut shown = grip.step(&sight, fingers, seconds, &mut |p| {
            let new = planned(view, p, moving.as_ref());
            let why = new.allowed.clone().err();
            plan = Some(new);
            why
        });
        let ore = look.hit.and_then(|h| ore_at(view, &h));
        self.view.hands.grip = grip;
        // A parcel is nothing built, so the grip doesn't know it. Nearer than what it met, it opens.
        let parcel = parcel_at(&self.view, eye, direction, look.hit.map(|h| h.distance));
        let removes = matches!(self.view.hands.grip.choice(), Some(Choice::Remove));
        let outline = outline_at(&self.view, eye, direction, look.hit);
        let outline = outline.filter(|_| parcel.is_none() && (empty || removes));
        let (would, command) = match (parcel, outline) {
            (Some(_), _) => (Use::Open, None),
            (None, Some(entity)) if empty => (raises(&self.view, entity), None),
            (None, _) => self.used(&look, eye, direction, ore),
        };
        if let Some(entity) = outline {
            shown.felt.retain(|f| !matches!(f, Felt::Uses(_)));
            if removes && fingers.pressed & key::PLACE != 0 {
                shown.commands.clear();
                // With a full bag the rest of its goods becomes a parcel.
                self.send(match Marked::new(&[entity]) {
                    Some(entities) => PlayerCommand::RemoveMany { entities },
                    None => PlayerCommand::Remove { entity },
                });
            }
        }
        if fingers.pressed & (key::USE | key::RAISE) != 0 {
            self.view.hands.from = would;
        } else if fingers.held & (key::USE | key::RAISE) == 0 {
            self.view.hands.from = Use::Nothing;
        }
        let from = self.view.hands.from;
        let held = outline.filter(|_| empty && from.raises() && (fingers.held | fingers.pressed) & key::USE != 0);
        self.view.hands.rests = if held.is_some() { self.view.hands.rests - seconds } else { 0.0 };
        if let Some(outline) = held.filter(|_| self.view.hands.rests <= 0.0) {
            let raise = PlayerCommand::Raise { outline };
            match self.view.can(&raise) {
                Ok(_) => {
                    self.send(raise);
                    self.view.hands.rests = NEXT_STEP;
                }
                Err(why) if fingers.pressed & key::USE != 0 => shown.felt.push(Felt::Refuses(Some(why))),
                Err(_) => {}
            }
        }
        if let Some(entity) = parcel.filter(|_| empty && fingers.pressed & key::USE != 0) {
            shown.felt.retain(|f| !matches!(f, Felt::Uses(_)));
            shown.felt.push(Felt::Uses(entity));
        }
        // Ore is only asked for, and goods only spent, with empty hands. Goods on a belt are only
        // taken so too: a click with something in hand is meant for that.
        let spends = |c: &PlayerCommand| {
            matches!(
                c,
                PlayerCommand::Mine { .. }
                    | PlayerCommand::Chop { .. }
                    | PlayerCommand::Repair { .. }
                    | PlayerCommand::Quench { .. }
                    | PlayerCommand::Coax { .. }
                    | PlayerCommand::Release { .. }
                    | PlayerCommand::PlacePart { .. }
                    | PlayerCommand::DigCellar { .. }
                    | PlayerCommand::Teach { .. }
            )
        };
        // The keys that raise and lower what is in the hand set the sluice of a Mill Dam looked at with none.
        let dam = look.hit.and_then(|h| h.entity).filter(|e| empty && self.view.is_dam(*e));
        for (key, up) in [(key::RAISE, true), (key::LOWER, false)] {
            let Some(dam) = dam.filter(|_| fingers.pressed & key != 0) else { continue };
            let command = self.view.sluice_step(dam, up);
            match self.view.can(&command) {
                Ok(_) => {
                    self.send(command);
                    shown.felt.push(Felt::Ticks);
                }
                Err(why) => shown.felt.push(Felt::Refuses(Some(why))),
            }
        }
        // The same key that raises winds up a clockwork apprentice.
        let stand = look.hit.and_then(|h| h.entity).filter(|e| empty && self.view.is_apprentice_stand(*e));
        if let Some(stand) = stand.filter(|_| fingers.pressed & key::RAISE != 0) {
            let command = self.view.winding(stand);
            match self.view.can(&command) {
                Ok(_) => {
                    self.send(command);
                    shown.felt.push(Felt::Ticks);
                }
                Err(why) => shown.felt.push(Felt::Refuses(Some(why))),
            }
        }
        // It changes the world for everybody, so the key at the great clock is held for a while: one for the night,
        // the one that raises for the storm.
        let turns = fingers.held & (key::USE | key::RAISE);
        if would != Use::TurnHour || from != Use::TurnHour || !empty || turns == 0 {
            self.view.hands.turning = 0.0;
        } else {
            let before = self.view.hands.turning;
            self.view.hands.turning += seconds;
            if before < TURN_SECONDS && self.view.hands.turning >= TURN_SECONDS {
                self.send(PlayerCommand::TurnHour { storm: turns & key::USE == 0 });
                shown.felt.push(Felt::Ticks);
            }
        }
        let command = command.filter(|c| empty || !(spends(c) || would == Use::Take));
        let gathers = gathered(&self.view, command.as_ref().filter(|_| would == Use::Gather));
        let full = self.grasp_on(fingers, command.as_ref().filter(|_| would == Use::Gather), seconds);
        shown.felt.extend(full.map(|why| Felt::Refuses(Some(why))));
        // A click with nothing in hand gathers like the use key: that is what everybody tries first.
        let dowses = empty && self.rod_in_hand() && self.dowses();
        let gather_click =
            empty && !dowses && matches!(would, Use::Gather | Use::PickFind) && fingers.pressed & key::PLACE != 0;
        // A click with empty hands on a horse or cart opens what it carries.
        let clicked = empty && fingers.pressed & key::PLACE != 0 && look.hit.and_then(|h| h.entity).is_none();
        let bags = clicked.then(|| bags_at(&self.view, eye, direction)).flatten();
        let begins = if fingers.pressed & key::USE != 0 { key::USE } else { key::PLACE };
        if let Some(command) = command.filter(|_| begins == key::USE || gather_click) {
            if would == Use::Gather {
                self.let_go();
                self.view.hands.grasp = Some(Grasp::new(begins, command.clone(), by_hand(&self.view, &command)));
                self.grasp_on(Fingers { held: begins, ..fingers }, Some(&command), 0.0);
            } else {
                // One press empties the chest of an expedition, as far as the bag has room.
                let more = if would == Use::Loot { self.view.loot_near() } else { vec![] };
                let all = if more.is_empty() { vec![command] } else { more };
                all.into_iter().for_each(|c| _ = self.send(c));
            }
        }
        // Where a click does nothing the hand strikes all the same, and again as long as the button is held.
        let mut does = gather_click || bags.is_some() || shown.felt.iter().any(|f| matches!(f, Felt::Uses(_)));
        // With a rod in the hand it listens to the ground.
        if dowses && !does && fingers.pressed & key::PLACE != 0 {
            does = true;
            let listen = PlayerCommand::Ground { act: GroundAct::Listen {} };
            match self.view.can(&listen) {
                Ok(_) => _ = self.send(listen),
                // One click more while it listens is no mistake.
                Err(Refusal::Busy {}) => {}
                Err(why) => shown.felt.push(Felt::Refuses(Some(why))),
            }
        }
        if fingers.pressed & key::PLACE != 0 {
            self.view.hands.strikes = !does;
        }
        self.view.hands.strikes &= empty && (fingers.held | fingers.pressed) & key::PLACE != 0;
        if self.view.hands.strikes {
            self.swing();
        }
        let use_would = if empty { would } else { Use::Nothing };
        // Something in hand that needs materials, and a look at an own chest: the key fetches them.
        let fetched = if empty { vec![] } else { self.fetches(plan.as_ref(), &look) };
        let use_would = if fetched.is_empty() { use_would } else { Use::Fetch };
        if fingers.pressed & key::USE != 0 && !fetched.is_empty() {
            fetched.into_iter().for_each(|c| _ = self.send(c));
            shown.felt.push(Felt::Ticks);
        }
        self.begin(std::mem::take(&mut shown.commands), shown.section.take(), &shown.set, shown.moves.take());
        for (key, again) in [(key::UNDO, false), (key::REDO, true)] {
            if fingers.pressed & key != 0 {
                let any = self.view.hands.work.back(again);
                shown.felt.push(Felt::Back { again, any });
            }
        }
        if empty && fingers.pressed & key::BACK != 0 && self.view.hands.work.stop() {
            shown.felt.push(Felt::Ticks);
        }
        self.work(0.0);
        if let Some(why) = self.view.hands.work.said.take() {
            shown.felt.push(Felt::Refuses(Some(why)));
        }
        // A door has no screen to open: the hand moves it.
        let mut felt = shown.felt;
        felt.retain(|f| match f {
            // The false part goes in instead of the screen opening.
            Felt::Uses(_) if empty && matches!(would, Use::Decoy | Use::Bandage | Use::Dig | Use::WindGuard) => false,
            Felt::Uses(_) if matches!(would, Use::LetGo | Use::Catch | Use::TakeApart | Use::PickUpSpider) => false,
            // Another team's things have no screen: the wish went out above.
            Felt::Uses(entity) if self.view.building.get(*entity).is_some_and(|b| b.team != self.view.team) => false,
            // Nor has a belt: its goods are taken by hand.
            Felt::Uses(entity)
                if matches!(self.view.building.get(*entity).map(|b| &b.shape), Some(Shape::Line { .. })) =>
            {
                false
            }
            Felt::Uses(entity) if !self.view.building.is_door(*entity) => true,
            Felt::Uses(entity) => match self.view.building.shut(*entity) {
                Some(shut) => {
                    self.send(PlayerCommand::SetDoor { entity: *entity, shut: !shut });
                    false
                }
                None => true,
            },
            _ => true,
        });
        felt.extend(bags.map(Felt::Uses));
        let (gathers, lacks_tool) = if use_would == Use::Gather { gathers } else { (None, None) };
        let ghost = plan.filter(|_| shown.proposal.is_some());
        let ghost = outline.filter(|_| empty).and_then(|e| shown_outline(&self.view, e)).or(ghost);
        (Sight { hit: look.hit, ore, ghost, use_would, gathers, lacks_tool }, felt)
    }

    /// What to take out of the chest looked at for what is in hand: all of a plan and of what is
    /// still to come, or enough for ten machines or 50 m of belt. As much as is there and the bag
    /// has room for.
    fn fetches(&self, plan: Option<&Planned>, look: &Look) -> Vec<PlayerCommand> {
        let view = &self.view;
        let Some(entity) = look.hit.and_then(|h| h.entity) else { return vec![] };
        let near = view.building.distance(&view.content, entity, view.walker.pos).is_some_and(|d| d <= HAND_REACH_MM);
        let chest = view.building.get(entity).filter(|b| b.team == view.team).is_some_and(|b| {
            let Shape::Block { kind: BuildKind::Machine { id }, .. } = &b.shape else { return false };
            view.content.machine(*id).is_some_and(|m| m.kind == MachineKind::Storage)
        });
        if !near || !chest {
            return vec![];
        }
        let mut needs: BTreeMap<ItemId, u32> = BTreeMap::new();
        let mut need = |all: Amounts, times: u32| {
            for (item, n) in all {
                let sum = needs.entry(item).or_default();
                *sum = sum.saturating_add(n.saturating_mul(times));
            }
        };
        match view.hands.grip.choice() {
            Some(Choice::Block(kind)) => need(view.block_price(kind).unwrap_or_default(), FETCH_PIECES),
            Some(Choice::Line(kind)) => need(view.line_price(*kind, &[Pos::default(), FETCH_LINE]), 1),
            Some(Choice::Section(section)) => {
                // Pulled into a row, the ghost holds more than one of it.
                let pulled =
                    plan.and_then(|p| if let Ghost::Section { section, .. } = &p.ghost { Some(section) } else { None });
                need(self.price_of(pulled.unwrap_or(section)), 1);
            }
            _ => return vec![],
        }
        let left = view.hands.work.left();
        need(self.price_of(&Section { parts: left.parts, runs: left.runs, ..Section::default() }), 1);
        let Some(inside) = self.machine(entity) else { return vec![] };
        let mut all = vec![];
        let mut bag = ff_players::Bag::with_slots(view.slots.clone());
        for (item, n) in needs {
            let there: u32 = inside.inside.iter().filter(|s| s.item == item).map(|s| s.amount).sum();
            let mut amount = n.saturating_sub(view.count(item)).min(there);
            // As much as fits: a full bag still takes what tops up its stacks.
            while amount > 0 {
                let mut with = bag.clone();
                if with.add(&view.content, &[Stack { item, amount }]).is_ok() {
                    bag = with;
                    all.push(PlayerCommand::Take { entity, item, amount });
                    break;
                }
                amount /= 2;
            }
        }
        all
    }

    /// What was clicked goes to the work that is still to do, so that it can be taken back.
    fn begin(
        &mut self,
        commands: Vec<PlayerCommand>,
        section: Option<Arc<Section>>,
        set: &Setting,
        moves: Option<Arc<Moving>>,
    ) {
        let mut work = std::mem::take(&mut self.view.hands.work);
        let going: Vec<EntityId> = commands
            .iter()
            .filter_map(|c| match c {
                PlayerCommand::Remove { entity } if self.view.building.get(*entity).is_some() => Some(*entity),
                _ => None,
            })
            .collect();
        let swapped = |c: &PlayerCommand| match c {
            PlayerCommand::Replace { entity, kind } => Some((*entity, *kind)),
            _ => None,
        };
        if let Some((_, kind)) = commands.first().and_then(swapped) {
            let all: Vec<EntityId> = commands.iter().filter_map(swapped).map(|(e, _)| e).collect();
            // Belts of an area can be of several kinds.
            let mut kinds: BTreeMap<TransportId, Vec<EntityId>> = BTreeMap::new();
            for entity in all {
                let built = self.view.building.get(entity).filter(|b| b.team == self.view.team);
                if let Some(Shape::Line { kind, .. }) = built.map(|b| &b.shape) {
                    kinds.entry(*kind).or_default().push(entity);
                }
            }
            work.swap(&self.view, &kinds.into_values().collect::<Vec<_>>(), kind);
        } else if let (Some(section), Some(moves)) = (&section, moves) {
            work.carry(&self.view, &self.source, section, &moves.from);
        } else if let Some(section) = section {
            work.build(&self.view, &section);
        } else if !going.is_empty() && going.len() == commands.len() {
            work.take(&self.view, &self.source, &going);
        } else if let Some(section) = section_of(&self.view, &commands, set) {
            match commands.first().and_then(|c| self.view.cut_by(c)).filter(|_| commands.len() == 1) {
                Some(belt) => work.cut(&self.view, &section, belt),
                None => work.build(&self.view, &section),
            }
        } else {
            work.sets(&self.view, &self.source, &commands);
            // Horses and hand carts, and the settings of what stands.
            commands.into_iter().for_each(|c| _ = self.send(c));
        }
        self.view.hands.work = work;
    }

    /// Goes on with what is still to do. By itself, once a frame.
    pub(crate) fn work(&mut self, seconds: f64) {
        let mut work = std::mem::take(&mut self.view.hands.work);
        let before = self.view.notes.len();
        work.go_on(&mut self.view, seconds, &mut self.source);
        self.view.notes.iter().skip(before).for_each(|note| work.hear(note));
        self.view.hands.work = work;
    }

    /// What is still to be built or taken away, to draw it.
    pub fn left(&self) -> Left {
        self.view.hands.work.left()
    }

    /// Takes the last step back, or does it again. False when there is none.
    pub fn undo(&mut self, again: bool) -> bool {
        self.view.hands.work.back(again)
    }

    /// The copy in hand as text. `None` when there is none in hand.
    pub fn blueprint(&self) -> Option<String> {
        match self.view.hands.grip.choice() {
            Some(Choice::Section(section)) => section.text(&self.view.content),
            _ => None,
        }
    }

    /// What such a text describes, without taking it in hand.
    pub fn read_blueprint(&self, text: &str) -> Result<Section, Unread> {
        Section::from_text(&self.view.content, text)
    }

    /// What a section costs to build.
    pub fn price_of(&self, section: &Section) -> Amounts {
        self.view.ask_section(section).1
    }

    /// The file the player's blueprints are kept in.
    pub fn keep_blueprints_in(&mut self, file: PathBuf) {
        self.blueprints = Some(file);
    }

    pub fn blueprint_file(&self) -> Option<&Path> {
        self.blueprints.as_deref()
    }

    /// Takes in hand what such a text describes. When it can't, the hands stay as they are.
    pub fn hold_blueprint(&mut self, text: &str) -> Result<(), Unread> {
        let section = Section::from_text(&self.view.content, text)?;
        self.hold(Some(Choice::Section(Arc::new(section))));
        Ok(())
    }

    /// Puts what is in hand already away, and takes everything else: for the number keys.
    pub fn swap(&mut self, choice: Choice) -> bool {
        let same = self.view.hands.grip.choice() == Some(&choice);
        self.hold((!same).then_some(choice))
    }

    /// What the player looks at with empty hands and no screen open, as of the last frame.
    pub fn looks_at(&self) -> Option<EntityId> {
        self.view.hands.seen
    }

    /// The defence of another team that the player looks at, what helps against it, and
    /// whether that is in the bag.
    pub fn defence_ahead(&self) -> Option<(EntityId, ItemId, bool)> {
        let view = &self.view;
        let entity = view.hands.seen?;
        let built = view.building.get(entity).filter(|b| b.team != view.team)?;
        let item = view.content.find_item(against(&view.content, &built.shape)?)?;
        Some((entity, item, view.count(item) > 0))
    }

    pub fn grip(&self) -> &Grip {
        &self.view.hands.grip
    }

    /// Moves the head on, once a frame. `motion` from 0 to 1 is how much of its movement the
    /// player wants to see, `turn` where they look.
    pub fn eyes(&mut self, seconds: f64, motion: f64, turn: u16) -> &Eyes {
        let (tick, part) = self.moment();
        // What one of the own millimetres is in the steps of `Pos`, on the way from one size to the other, too.
        let drawn = self.size_of(None).drawn(tick as f64 + f64::from(part));
        let land = f64::from(self.scale());
        let me = self.view.me();
        let ridden = me.riding.and_then(|e| self.view.vehicle(e));
        let raised = match ridden.and_then(|v| self.view.content.transport(v.kind)).map(|t| t.kind) {
            Some(TransportKind::Mount) => SADDLE_M * land, // a horse is of the land, the others are built
            Some(TransportKind::SteamWagon | TransportKind::Airship) => DECK_M,
            Some(TransportKind::Skiff) => BENCH_M,
            _ => 0.0,
        };
        let speed = [me.speed.x, me.speed.y, me.speed.z].map(|v| f64::from(v) / 1000.0);
        let (sin, cos) = (f64::from(turn) / 65536.0 * TAU).sin_cos();
        let feet = me.feet[1] / 1000.0 + raised;
        // Whoever was struck down sees the world from the ground until they stand again.
        let walker = &self.view.walker;
        let low = match walker.crawls {
            Some(_) => SPIDER_M,
            None if self.view.lies() => LIES_M,
            None if walker.input.crouch && me.riding.is_none() => CROUCH_M,
            None => 0.0,
        };
        let size = if walker.crawls.is_some() { 1.0 } else { drawn };
        let dizzy = self.view.health.dizzy();
        let step =
            Step { size, feet, speed, on_ground: me.on_ground, aside: speed[0] * cos - speed[2] * sin, low, dizzy };
        let eyes = &mut self.view.hands.eyes;
        eyes.motion = if motion.is_finite() { motion.clamp(0.0, 1.0) } else { 1.0 };
        eyes.follow(step, if seconds.is_finite() { seconds.clamp(0.0, 1.0) } else { 0.0 });
        eyes
    }

    /// Does what the last look showed. Gives the number of the first wish; those of a row
    /// follow it one by one. 0 when it only set a point or did nothing. Every click needs a look of its own.
    pub fn click(&mut self) -> u32 {
        let hands = &mut self.view.hands;
        let Some(proposal) = hands.proposal.take() else { return 0 };
        let commands = hands.grip.tool_mut().click(&proposal);
        let moves = hands.grip.tool().moving().cloned();
        if moves.is_some() {
            hands.grip.choose(None);
        }
        if let Ghost::Section { section, .. } = &proposal.ghost {
            self.begin(vec![], Some(section.clone()), &Setting::default(), moves);
        }
        let numbers: Vec<u32> = commands.into_iter().map(|c| self.send(c)).collect();
        numbers.first().copied().unwrap_or(0)
    }
}

/// Where a line of sight of the unit length `way` enters a box, if that is within `far`.
pub(crate) fn enters(low: Pos, high: Pos, eye: [f64; 3], way: [f64; 3], far: f64) -> Option<f64> {
    let (low, high) = ([low.x, low.y, low.z], [high.x, high.y, high.z]);
    // Where the line of sight enters the box, and where it has left it again.
    let (mut enters, mut leaves) = (0.0_f64, far);
    for i in 0..3 {
        let (a, b) = ((f64::from(low[i]) - eye[i]) / way[i], (f64::from(high[i]) - eye[i]) / way[i]);
        (enters, leaves) = (enters.max(a.min(b)), leaves.min(a.max(b)));
    }
    (enters <= leaves).then_some(enters)
}

fn unit(direction: [f64; 3]) -> [f64; 3] {
    let long = direction.iter().map(|d| d * d).sum::<f64>().sqrt();
    direction.map(|d| d / long)
}

/// The outline within reach that is looked at. What stands before it is meant first, and from inside a large one also
/// what stands behind it.
fn outline_at(view: &View, eye: [f64; 3], direction: [f64; 3], met: Option<Hit>) -> Option<EntityId> {
    let way = unit(direction);
    let far = met.map_or(REACH, |m| m.distance + 100.0);
    let thing = met.is_some_and(|m| m.entity.is_some() && m.distance <= HAND_REACH_MM as f64);
    let near = view.outlines.iter().filter_map(|(&entity, o)| {
        let space = ff_building::outline_space(&view.content, &o.kind, o.pos, o.turn)?;
        let at = enters(space.low, space.high, eye, way, far)?;
        let reach = space.distance(view.walker.pos) <= HAND_REACH_MM;
        (reach && !(at <= 0.0 && thing)).then_some((at, entity))
    });
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, entity)| entity)
}

/// What the use key does at an outline.
fn raises(view: &View, outline: EntityId) -> Use {
    let whole = |o: &Outline| ff_building::still_missing(&view.content, &o.kind, &o.fitted).is_empty();
    let Some(o) = view.outlines.get(&outline).filter(|o| whole(o)) else { return Use::Fit };
    if !view.is_heavy(&o.kind) {
        return Use::Hammer;
    }
    match view.heaved.filter(|(entity, _)| *entity == outline).map(|(_, help)| help) {
        None | Some(Help::Nobody {}) => Use::Heave,
        Some(Help::Beast {}) => Use::HeaveBeast,
        Some(Help::Crane {}) => Use::HeaveCrane,
        Some(Help::Mate {} | Help::CraneAndMate {}) => Use::HeaveTogether,
    }
}

/// An outline that is looked at shows what it will be, and what is still missing in it.
fn shown_outline(view: &View, outline: EntityId) -> Option<Planned> {
    let o = view.outlines.get(&outline)?;
    let cost = ff_building::still_missing(&view.content, &o.kind, &o.fitted);
    let size = ff_hands::size_of(&view.content, &o.kind)?;
    let ghost = Ghost::Block { kind: o.kind.clone(), places: vec![o.pos], turn: o.turn, size };
    let allowed = view.can(&PlayerCommand::Raise { outline }).map(|_| ());
    Some(Planned { ghost, ready: false, turns_back: false, allowed, cost, goes: vec![] })
}

/// The parcel looked at, unless what the look met (`met`, its distance) is well in front of it.
pub(crate) fn parcel_at(view: &View, eye: [f64; 3], direction: [f64; 3], met: Option<f64>) -> Option<EntityId> {
    let way = unit(direction);
    let far = met.map_or(HAND_REACH_MM as f64, |m| (m + PARCEL_MM as f64).min(HAND_REACH_MM as f64));
    let near = view.parcels.iter().filter_map(|(&entity, p)| {
        let (low, high) =
            (p.pos.plus(Pos::new(-PARCEL_MM, 0, -PARCEL_MM)), p.pos.plus(Pos::new(PARCEL_MM, 600, PARCEL_MM)));
        Some((enters(low, high, eye, way, far)?, entity))
    });
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, entity)| entity)
}

/// Where a look ends, or `None` when it is no look at all.
/// What the use key does with empty hands, and the wish it sends for that. Looking at
/// something built, the grip sees to it. A hint is only given where the server would say yes
/// to the distance, but the wish for ore goes out from farther off, to be told why not.
fn used(
    view: &View,
    source: &Source,
    look: &Look,
    eye: [f64; 3],
    direction: [f64; 3],
    ore: Option<DepositId>,
) -> (Use, Option<PlayerCommand>) {
    let near = |distance: u64| distance <= HAND_REACH_MM;
    if view.walker.crawls.is_some() {
        return (Use::LetGo, Some(PlayerCommand::SteerSpider { on: false }));
    }
    // With a key part in both arms the hands can do nothing else.
    if view.does.doing == (Doing::Carrying {}) {
        return (Use::Drop, Some(PlayerCommand::DropPart {}));
    }
    if let Some(command) = view.loot_near().into_iter().next() {
        return (Use::Loot, Some(command));
    }
    // Only extraction maps have ways out and stairs. What finds no room in the bag never keeps anybody from leaving.
    if view.land.places().iter().any(|p| {
        matches!(p.kind.as_str(), "exit" | "deep_exit" | "stairs" | "stairs_down")
            && view.land.land().on_ground(p.x, p.z).distance(view.walker.pos) <= HAND_REACH_MM
    }) {
        return (Use::Leave, Some(PlayerCommand::Exit {}));
    }
    // At the shaft of a mine the key takes the cage: down on its east half and from the land, up on its west half.
    let at = view.walker.pos;
    if let Some(shaft) = ff_api::Ground::shaft(&*view.land, at) {
        let level = ff_api::Ground::storey(&*view.land, at);
        if level > 0 || at.y.abs_diff(ff_api::Ground::height(&*view.land, at.x, at.z)) <= 4000 {
            let down = level == 0 || at.x >= shaft.x;
            if !(down && level == ff_terrain::LEVELS) {
                return (if down { Use::CageDown } else { Use::CageUp }, Some(PlayerCommand::Exit {}));
            }
        }
    }
    if let Some(&(entity, item, amount)) = view.chests_near().next() {
        return (Use::Loot, Some(PlayerCommand::Take { entity, item, amount }));
    }
    // On a cart the key gets off: what goes by is out of reach in a moment.
    if view.walker.riding.is_some_and(|r| r.seat.is_some()) {
        return (Use::GetOff, Some(PlayerCommand::Dismount {}));
    }
    // Both hands are at a mate's wound.
    if view.nursing.is_some() {
        return (Use::Nothing, None);
    }
    if let Some(found) = spider_at(view, eye, direction, look.hit.map(|h| h.distance)) {
        return found;
    }
    if let Some(mate) = wounded_at(view, eye, direction, look.hit.map(|h| h.distance)) {
        return (Use::Bandage, Some(PlayerCommand::TreatMate { mate }));
    }
    if let Some(found) = animal_at(view, eye, direction, look.hit.map(|h| h.distance)) {
        return found;
    }
    let hit = look.hit.and_then(|h| h.entity);
    // An own cart, unless something stands before it. Around one in a yard is only the yard.
    let yard = |hit| view.routes.values().flatten().any(|s| s.yard == hit);
    if let Some(entity) = cart_at(view, eye, direction, true).filter(|_| hit.is_none_or(yard)) {
        return (Use::GetOn, Some(PlayerCommand::Mount { entity }));
    }
    if let Some(entity) = hit {
        let reach = view.building.distance(&view.content, entity, view.walker.pos).is_some_and(near);
        // Only the server knows whether a raid is on, so the wish goes out and it decides.
        if let Some(built) = view.building.get(entity).filter(|b| b.team != view.team) {
            // A wall is struck looking ahead, and climbed looking up.
            if let Some(item) = hook_for(view, &built.shape).filter(|_| unit(direction)[1] >= UPWARDS) {
                let climb = PlayerCommand::BeatTool { structure: entity, item };
                return (if reach { Use::Climb } else { Use::Nothing }, Some(climb));
            }
            if let Some(item) = trick_for(view, &built.shape) {
                let beat = PlayerCommand::BeatTool { structure: entity, item };
                return (if reach { Use::Beat } else { Use::Nothing }, Some(beat));
            }
            let (would, command) = match built.shape {
                // What can never hold a key part is there to be emptied.
                Shape::Block { kind: BuildKind::Machine { id }, .. } if !takes_key_part(view, id) => {
                    (Use::Loot, PlayerCommand::RobStore { store: entity })
                }
                Shape::Block { kind: BuildKind::Machine { .. }, .. } => {
                    (Use::Steal, PlayerCommand::Steal { machine: entity })
                }
                // Once it has sounded solid, the next press is a blow.
                Shape::Block { .. } if view.could_hide(&built.shape) && !view.solid.contains(&entity) => {
                    (Use::Knock, PlayerCommand::RobStore { store: entity })
                }
                Shape::Block { kind: BuildKind::Structure { .. }, .. } => {
                    (Use::Strike, PlayerCommand::Damage { structure: entity })
                }
                _ => return (Use::Nothing, None),
            };
            return (if reach { would } else { Use::Nothing }, Some(command));
        }
        if view.building.get(entity).is_some_and(|b| matches!(b.shape, Shape::Line { .. })) {
            let riding = source.factory(view, entity).map_or(vec![], |f| f.0.belt_items(entity));
            let Some(&(item, _)) = riding.first().filter(|_| reach) else { return (Use::Nothing, None) };
            let amount = riding.iter().filter(|r| r.0 == item).count() as u32;
            return (Use::Take, Some(PlayerCommand::Take { entity, item, amount }));
        }
        let built = view.building.get(entity);
        if view.progress.raid.raided && built.is_some_and(|b| mends(view, &b.shape, entity)) {
            let repair = PlayerCommand::Repair { structure: entity };
            return (if reach { Use::Repair } else { Use::Nothing }, Some(repair));
        }
        if view.cellars.contains_key(&entity) {
            return (if reach { Use::Open } else { Use::Nothing }, None);
        }
        // Only on one's knees, or every press beside a floor would offer to dig.
        let room = view.cellars.len() < view.most("cellars_per_team");
        if view.walker.input.crouch && room && built.is_some_and(|b| view.could_hide(&b.shape)) {
            let dig = PlayerCommand::DigCellar { floor: entity };
            return (if reach { Use::Dig } else { Use::Nothing }, Some(dig));
        }
        if let Some(wind) = winds(view, entity).filter(|_| reach) {
            return (Use::WindGuard, Some(wind));
        }
        let fire = |k: &BuildKind| ff_terrain::VeinWork::of(&view.content, k) == Some(ff_terrain::VeinWork::Fire);
        if built.is_some_and(|b| matches!(&b.shape, Shape::Block { kind, .. } if fire(kind))) {
            let quench = PlayerCommand::Quench { fire: entity };
            return (if reach { Use::Quench } else { Use::Nothing }, Some(quench));
        }
        if view.is_apprentice_stand(entity) {
            let teach = view.teaching(entity);
            let would = if matches!(teach, PlayerCommand::Teach { on: true, .. }) { Use::Teach } else { Use::Learnt };
            return (if reach { would } else { Use::Nothing }, Some(teach));
        }
        let structure = built.and_then(|b| match &b.shape {
            Shape::Block { kind: BuildKind::Structure { id }, .. } => view.content.structure(*id),
            _ => None,
        });
        let opened = match structure.map(|s| s.id.as_str()) {
            Some("flood_gate") => Some(Use::Flood),
            Some("log_slide") => Some(Use::Drive),
            _ => None,
        };
        if let Some(opened) = opened {
            let release = PlayerCommand::Release { entity };
            return (if reach { opened } else { Use::Nothing }, Some(release));
        }
        let opens = view.building.get(entity).is_some_and(|b| match b.shape {
            Shape::Block { kind: BuildKind::Machine { .. }, .. } => true,
            Shape::Block { kind: BuildKind::Junction { id }, .. } => {
                view.content.transport(id).is_some_and(|t| t.kind == TransportKind::Sorter)
            }
            _ => view.building.is_door(entity),
        });
        return (if opens && reach { Use::Open } else { Use::Nothing }, None);
    }
    if view.walker.riding.is_some() {
        return (Use::GetOff, Some(PlayerCommand::Dismount {}));
    }
    if let Some(entity) = vehicle_at(view, eye, direction) {
        if let Some(hound) = view.vehicle(entity).and_then(|v| v.hound) {
            let heel = PlayerCommand::Heel { hound: entity };
            // As the server has it: a spring that is nearly down comes first.
            let would = if hound.wound_pct <= NEARLY_DOWN_PCT {
                Use::Wind
            } else if hound.order == 0 || hound.minder != view.player {
                Use::Heel
            } else {
                Use::Stay
            };
            return (if view.can(&heel).is_ok() { would } else { Use::Nothing }, Some(heel));
        }
        return (Use::GetOn, Some(PlayerCommand::Mount { entity }));
    }
    let lying = view.raid_sight.iter().flat_map(|s| &s.lying).map(|l| l.0);
    if view.part_lies.into_iter().chain(lying).any(|at| view.walker.pos.within(at, HAND_REACH_MM)) {
        return (Use::PickUp, Some(PlayerCommand::PickUpPart {}));
    }
    // Only the server knows whether a raid is on, so the wish goes out and it decides.
    if let Some(cart) = cart_at(view, eye, direction, false) {
        return (Use::Rob, Some(PlayerCommand::RobCart { cart }));
    }
    if let Some(at) = find_at(view, eye, direction, look) {
        return (Use::PickFind, Some(PlayerCommand::PickUpFind { at }));
    }
    // Last of all, so that at the clock, too, one gets off a horse and takes up what lies there.
    if view.at_great_clock(eye, direction) {
        return (if view.hour.rests { Use::HourRests } else { Use::TurnHour }, None);
    }
    if let Some(at) = tree_at(view, eye, direction, look) {
        let reach = view.walker.pos.within(at, HAND_REACH_MM);
        return (if reach { Use::Gather } else { Use::Nothing }, Some(PlayerCommand::Chop { at }));
    }
    let Some(deposit) = ore else {
        if let Some((item, amount, _)) = view.call_takes(source.moment().0) {
            return (Use::Give, Some(PlayerCommand::GiveToCall { item, amount }));
        }
        // Nothing else to use: whoever is thirsty drinks from the water at their feet.
        if view.needs.1 < 100
            && view.round.is_none()
            && ff_players::at_water(view.walker.pos, view.walker.factor(&view.land), &*view.land)
        {
            return (Use::Drink, Some(PlayerCommand::DrinkWater {}));
        }
        return (Use::Nothing, None);
    };
    let reach = view.land.deposit(deposit).is_some_and(|o| view.walker.pos.within(o.pos, GATHER_REACH_MM));
    (if reach { Use::Gather } else { Use::Nothing }, Some(PlayerCommand::Mine { deposit }))
}

/// Winding this up, when it is an own clockwork guard that isn't yet, the key is in the bag, no raid is on and the
/// player has nobody to stand guard with. As many have to agree to a raid as `needed`: one only where one plays alone.
pub(crate) fn winds(view: &View, post: EntityId) -> Option<PlayerCommand> {
    let raid = &view.progress.raid;
    if view.wound.contains(&post) || raid.raided || raid.needed > 1 {
        return None;
    }
    let shape = &view.building.get(post).filter(|b| b.team == view.team)?.shape;
    let item = view.content.find_item(against(&view.content, shape).filter(|tool| *tool == "winding_key")?)?;
    (view.count(item) > 0).then_some(PlayerCommand::PlacePart { machine: post, item })
}

fn takes_key_part(view: &View, machine: MachineId) -> bool {
    view.content.machine(machine).is_some_and(|m| m.tiers.iter().any(|t| t.key_part.is_some()))
}

/// What can be mended by hand: walls and floors. A door opens with the same key.
fn mends(view: &View, shape: &Shape, entity: EntityId) -> bool {
    matches!(shape, Shape::Block { kind: BuildKind::Structure { .. }, .. }) && !view.building.is_door(entity)
}

/// The raid tool in the bag that works against this, if it is a defence that one can see.
/// The false key part is left out on purpose: a hint on it would give it away.
fn trick_for(view: &View, shape: &Shape) -> Option<ItemId> {
    // Boots are worn past the geese, and nobody works on them.
    let tool = against(&view.content, shape).filter(|tool| *tool != "soft_boots")?;
    carried(view, tool)
}

/// The thing that helps against this defence, whether or not anybody has one.
fn against(content: &ff_content::Content, shape: &Shape) -> Option<&'static str> {
    let Shape::Block { kind, .. } = shape else { return None };
    match *kind {
        BuildKind::Structure { id } => against_structure(&content.structure(id)?.id),
        BuildKind::Machine { id } => match content.machine(id)?.id.as_str() {
            "kennel" => Some("drowsy_bait"),
            "clockwork_guard" => Some("winding_key"),
            "goose_pen" => Some("soft_boots"),
            _ => None,
        },
        _ => None,
    }
}

fn against_structure(id: &str) -> Option<&'static str> {
    Some(match id {
        "tripwire" | "snare" => "wire_cutters",
        "spike_bed" => "plank",
        "alarm_bell" => "clapper_felt",
        "mirror_tower" => "smoke_pot",
        "portcullis" => "iron_wedge",
        _ => return None,
    })
}

fn carried(view: &View, item: &str) -> Option<ItemId> {
    view.content.find_item(item).filter(|item| view.count(*item) > 0)
}

/// The upward part of a look at a wall that means its top: 20 degrees.
const UPWARDS: f64 = 0.34;
/// As the world has it: what is lower nobody climbs with a hook.
const CLIMBED_MM: i32 = 1500;

/// The grappling hook in the bag, if this is a wall to climb. Defence tools have their own trick.
fn hook_for(view: &View, shape: &Shape) -> Option<ItemId> {
    let Shape::Block { kind: BuildKind::Structure { id }, .. } = shape else { return None };
    let s = view.content.structure(*id)?;
    (against_structure(&s.id).is_none() && s.size.y >= CLIMBED_MM).then(|| carried(view, "grappling_hook")).flatten()
}

/// Below this the spring of a clockwork hound is wound first.
const NEARLY_DOWN_PCT: u8 = 25;

/// The horse or cart looked at, if its bags are close enough and may be opened.
fn bags_at(view: &View, eye: [f64; 3], direction: [f64; 3]) -> Option<EntityId> {
    let entity = vehicle_at(view, eye, direction)?;
    let v = view.vehicle(entity)?;
    let near = ff_animals::body(v.pos, view.land.scale()).distance(view.walker.pos) <= HAND_REACH_MM;
    (v.luggage.is_some() && near).then_some(entity)
}

/// The wounded mate looked at and close enough, before what the look met, if there is anything in the bag for a wound.
fn wounded_at(view: &View, eye: [f64; 3], direction: [f64; 3], met: Option<f64>) -> Option<PlayerId> {
    let hurt = |player| view.mates.iter().any(|m| m.player == player && m.well < 100);
    let reach = view.content.balance.get("treat_mate_mm").map_or(0, |mm| (*mm).max(0) as u64);
    if view.walker.riding.is_some() || !view.carries_treatment() {
        return None;
    }
    let (way, far) = (unit(direction), met.unwrap_or(REACH));
    let near = view.others.iter().filter(|o| o.team == view.team && hurt(o.player)).filter_map(|o| {
        let feet = Pos::new(o.feet[0] as i32, o.feet[1] as i32, o.feet[2] as i32);
        let body = Box3::standing(feet, MATE_MM, 0);
        let at = enters(body.low, body.high, eye, way, far)?;
        view.walker.pos.within(feet, reach).then_some((at, o.player))
    });
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, mate)| mate)
}

/// The horse or cart looked at, the nearest one within reach of the eye.
fn vehicle_at(view: &View, eye: [f64; 3], direction: [f64; 3]) -> Option<EntityId> {
    looked_at(view.land.scale(), view.vehicles.iter().map(|v| (v.entity, v.pos)), eye, direction)
}

/// A cart on its round that is looked at, within reach: one of our own, or of the others.
fn cart_at(view: &View, eye: [f64; 3], direction: [f64; 3], own: bool) -> Option<EntityId> {
    // The wagons of an expedition are nobody's to hold up or to ride on.
    let all = view.carts.iter().filter(|c| view.round.is_none() && (c.team == view.team) == own);
    // Where it is seen, a little behind its news, or where the news has it.
    let places = all.flat_map(|c| [view.cart_drawn(c).0, c.feet].map(|f| (c.entity, f)));
    looked_at(1, places.map(|(e, f)| (e, Pos::new(f[0] as i32, f[1] as i32, f[2] as i32))), eye, direction)
}

/// Whether they are on that horse, in that chest or with that player: see [`Client::signs_ahead`].
pub(crate) fn signs_ahead(view: &View) -> Option<SignedOn> {
    if view.signs.is_empty() || view.hands.grip.choice().is_some() {
        return None;
    }
    if let Some(entity) = view.hands.seen {
        let on = SignedOn::Thing { entity };
        return view.signs.iter().any(|s| s.on == on).then_some(on);
    }
    let (eye, way) = view.hands.looking?;
    let near = view.signs.iter().filter_map(|s| {
        let (on, feet) = match s.on {
            SignedOn::Thing { entity } => {
                let vehicle = view.vehicles.iter().find(|v| v.entity == entity).map(|v| v.feet);
                (s.on, vehicle.or_else(|| view.carts.iter().find(|c| c.entity == entity).map(|c| c.feet))?)
            }
            SignedOn::Bag { player } | SignedOn::Worn { player } => {
                (SignedOn::Bag { player }, view.others.iter().find(|o| o.player == player)?.feet)
            }
        };
        let [x, y, z] = feet.map(|mm| mm as i32);
        let body = ff_animals::body(Pos::new(x, y, z), view.land.scale());
        Some((enters(body.low, body.high, eye, way, SIGNS_MM)?, on))
    });
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, on)| on)
}

/// The clockwork spider that is looked at within reach, and not through something, with what the use key does to it.
fn spider_at(
    view: &View,
    eye: [f64; 3],
    direction: [f64; 3],
    met: Option<f64>,
) -> Option<(Use, Option<PlayerCommand>)> {
    let way = unit(direction);
    // The land and the floor under it end the look, too, a little behind it.
    let far = met.map_or(MOUNT_MM, |m| m + f64::from(BESIDE_MM)).min(MOUNT_MM);
    let near = view.spiders.iter().filter_map(|s| {
        let space = ff_players::spider(s.spot());
        let more = Pos::new(BESIDE_MM, BESIDE_MM, BESIDE_MM);
        let at =
            enters(space.low.plus(Pos::new(-BESIDE_MM, -BESIDE_MM, -BESIDE_MM)), space.high.plus(more), eye, way, far)?;
        view.walker.pos.within(s.spot(), HAND_REACH_MM).then_some((at, s))
    });
    let (_, s) = near.min_by(|a, b| a.0.total_cmp(&b.0))?;
    let would = match (s.team == view.team, s.moving.has(ff_protocol::Moving::LIES)) {
        (true, _) => Use::PickUpSpider,
        (false, true) => Use::TakeApart,
        (false, false) => Use::Catch,
    };
    Some((would, Some(PlayerCommand::TakeSpider { spider: s.player })))
}

/// The wild sheep or horse that is looked at within reach, for whoever has fodder with them.
fn animal_at(
    view: &View,
    eye: [f64; 3],
    direction: [f64; 3],
    met: Option<f64>,
) -> Option<(Use, Option<PlayerCommand>)> {
    let fodder = view.content.find_item("fodder")?;
    if view.hold(fodder, 1).is_err() {
        return None;
    }
    let way = unit(direction);
    let far = met.map_or(MOUNT_MM, |m| m + f64::from(BESIDE_MM)).min(MOUNT_MM);
    let near = view.animals.iter().filter(|a| !a.fleeing && view.near_animal(a)).filter_map(|a| {
        let would = match a.kind {
            ff_animals::wild::SHEEP => Use::Lead,
            ff_animals::wild::HORSE => Use::Tame,
            _ => return None,
        };
        let (wide, high) = ff_animals::wild::Wild::size(a.kind, view.land.scale());
        let feet = Pos::new(a.feet[0] as i32, a.feet[1] as i32, a.feet[2] as i32);
        let (low, high) = (feet.plus(Pos::new(-wide, 0, -wide)), feet.plus(Pos::new(wide, high, wide)));
        Some((enters(low, high, eye, way, far)?, would, a.id))
    });
    let (_, would, animal) = near.min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some((would, Some(PlayerCommand::Coax { animal })))
}

fn looked_at(
    scale: i32,
    all: impl Iterator<Item = (EntityId, Pos)>,
    eye: [f64; 3],
    direction: [f64; 3],
) -> Option<EntityId> {
    let way = unit(direction);
    let near = all.filter_map(|(entity, pos)| {
        let body = ff_animals::body(pos, scale);
        Some((enters(body.low, body.high, eye, way, MOUNT_MM)?, entity))
    });
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, entity)| entity)
}

/// Nobody points farther than this, and the steps in which the look is followed.
const POINT_MM: f64 = 400_000.0;
const STEP_MM: f64 = 500.0;

impl Client {
    /// The eye and the look of the last frame: millimetres, and a way of length 1.
    pub fn looking(&self) -> Option<([f64; 3], [f64; 3])> {
        self.view.hands.looking
    }

    /// Where the look ends: at something built, or on the land, however far. `None` at the sky.
    pub fn pointed_at(&self) -> Option<Pos> {
        let (eye, way) = self.looking()?;
        let near = self.view.hands.scene.aim(&*self.view.land, eye, way, REACH).map(|h| h.point);
        let far = || {
            let steps = (POINT_MM / STEP_MM) as u32;
            (1..=steps).map(|i| [0, 1, 2].map(|k| eye[k] + way[k] * f64::from(i) * STEP_MM)).find(|p| {
                let at = Pos::new(p[0] as i32, p[1] as i32, p[2] as i32);
                p[1] <= f64::from(ff_api::Ground::floor(&*self.view.land, at))
            })
        };
        near.or_else(far).map(|p| Pos::new(p[0] as i32, p[1] as i32, p[2] as i32))
    }
}

/// Where a look ends, or `None` when it is no look at all.
fn aimed(view: &View, eye: [f64; 3], direction: [f64; 3]) -> Option<Look> {
    let long = direction.iter().map(|d| d * d).sum::<f64>().sqrt();
    // Written so that it also refuses what is no number.
    if !(eye.iter().all(|v| v.abs() <= FARTHEST_MM) && long > 0.0 && long.is_finite()) {
        return None;
    }
    let way = direction.map(|d| d / long);
    // Whoever builds from further away points further, too.
    let far = REACH.max(view.build_reach() as f64 + 5000.0);
    Some(Look { eye, way, hit: view.hands.scene.aim(&*view.land, eye, way, far) })
}

/// What setting or laying anew many things costs, and why the first of them would be refused.
fn changed(view: &View, p: &Proposal) -> Planned {
    let mut sum: BTreeMap<ItemId, u32> = BTreeMap::new();
    let mut allowed = Err(Refusal::NoSuchThing {});
    for command in &p.commands {
        if let PlayerCommand::Replace { entity, kind } = command {
            for (item, n) in view.swap_price(*entity, *kind).map(|(due, _)| due).unwrap_or_default() {
                let all = sum.entry(item).or_default();
                *all = all.saturating_add(n);
            }
        }
        // One that can be done is enough: the far belts wait for the player.
        if allowed.is_err() {
            let answer = view.can(command).map(|_| ());
            allowed = if allowed == Err(Refusal::NoSuchThing {}) { answer } else { allowed.or(answer) };
        }
    }
    let paid = sum.iter().all(|(item, n)| view.count(*item) >= *n);
    let allowed = allowed.and(paid.then_some(()).ok_or(Refusal::NotEnoughItems {}));
    let cost = sum.into_iter().collect();
    Planned { ghost: p.ghost.clone(), ready: true, turns_back: false, allowed, cost, goes: vec![] }
}

/// Whether this can be set out without having paid for it.
fn raised(view: &View, section: &Section) -> bool {
    section.parts.iter().any(|p| view.raises(&p.kind))
}

fn planned(view: &View, p: &Proposal, moving: Option<&Arc<Moving>>) -> Planned {
    let mut plan = judged(view, p, moving);
    // What is about to be taken away shows with the lines that go along with it.
    if p.commands.iter().any(takes) {
        if let Ghost::Mark { entities, .. } = &mut plan.ghost {
            let hung: BTreeSet<EntityId> = entities.iter().flat_map(|e| view.building.removal(*e)).collect();
            let more: Vec<EntityId> = hung.into_iter().filter(|e| !entities.contains(e)).collect();
            entities.extend(more);
        }
    }
    plan
}

fn takes(command: &PlayerCommand) -> bool {
    matches!(command, PlayerCommand::Remove { .. })
}

fn judged(view: &View, p: &Proposal, moving: Option<&Arc<Moving>>) -> Planned {
    if matches!(p.ghost, Ghost::Mark { .. }) && p.commands.first().is_some_and(|c| !takes(c)) {
        return changed(view, p);
    }
    if let (Ghost::Mark { .. }, true) = (&p.ghost, p.commands.len() > 1) {
        // One that can go is enough: the far ones wait, and what isn't ours stays.
        let mut answers = p.commands.iter().map(|c| view.can(c).map(|_| ()));
        let first = answers.next().unwrap_or(Ok(()));
        let allowed = first.or_else(|why| answers.any(|a| a.is_ok()).then_some(()).ok_or(why));
        return Planned { ghost: p.ghost.clone(), ready: true, turns_back: false, allowed, cost: vec![], goes: vec![] };
    }
    if let Ghost::Section { section, .. } = &p.ghost {
        let Some(moving) = moving else {
            let (allowed, cost) = view.ask_section(section);
            return Planned { ghost: p.ghost.clone(), ready: true, turns_back: false, allowed, cost, goes: vec![] };
        };
        return moved(view, p, section, moving);
    }
    // With lines that come along, it is shown and built as one piece of factory.
    if let Some(section) = &p.joined {
        let (allowed, cost) = view.ask_section(section);
        let mut parts = Section::clone(section);
        parts.runs.clear();
        // The lines may wait for materials, what they hang on may not.
        let paid = raised(view, &parts) || view.ask_section(&parts).1.iter().all(|(item, n)| view.count(*item) >= *n);
        let allowed = allowed.and(paid.then_some(()).ok_or(Refusal::NotEnoughItems {}));
        // Lines without anything new to stand on: the one that was drawn has to be right.
        let allowed = match p.commands.first().filter(|_| section.parts.is_empty()) {
            Some(first) => view.ask(first).0.and(allowed),
            None => allowed,
        };
        let start = section.runs.first().and_then(|r| r.points.first()).map_or((Pos::default(), 0), |p| (*p, 0));
        let first = section.parts.first().map_or(start, |p| (p.pos, p.turn));
        let ghost = Ghost::Section { section: section.clone(), pos: first.0, turn: first.1 };
        let goes = blocked(view, &p.commands, &allowed);
        return Planned { ghost, ready: true, turns_back: false, allowed, cost, goes };
    }
    // Floors and walls of an area hold each other up, and the far ones are built on the way.
    let many = Some(&p.commands).filter(|c| c.len() > 1).and_then(|c| section_of(view, c, &Setting::default()));
    if let Some(section) = many {
        let (allowed, cost) = view.ask_section(&section);
        let paid = raised(view, &section) || cost.iter().all(|(item, n)| view.count(*item) >= *n);
        let allowed = allowed.and(paid.then_some(()).ok_or(Refusal::NotEnoughItems {}));
        let goes = blocked(view, &p.commands, &allowed);
        return Planned { ghost: p.ghost.clone(), ready: true, turns_back: false, allowed, cost, goes };
    }
    let mut allowed = Ok(());
    let mut cost: Amounts = vec![];
    // Of a row the first reason counts, and the price is for all of it.
    for command in &p.commands {
        let (answer, price) = match (command, &p.ghost) {
            (PlayerCommand::Remove { .. }, _) => (view.can(command).map(|_| ()), vec![]),
            (PlayerCommand::Replace { entity, kind }, _) => {
                let price = view.swap_price(*entity, *kind).map(|(due, _)| due).unwrap_or_default();
                (view.can(command).map(|_| ()), price)
            }
            (PlayerCommand::Refit { entity, kind }, _) => {
                (view.can(command).map(|_| ()), view.refit_price(*entity, *kind))
            }
            (_, Ghost::Line { kind, points, .. }) => {
                let (answer, price) = view.ask(command);
                (answer, price.unwrap_or_else(|| view.line_price(*kind, points)))
            }
            _ => {
                let (answer, price) = view.ask(command);
                (answer, price.unwrap_or_default())
            }
        };
        allowed = allowed.and(answer);
        for (item, n) in price {
            match cost.iter_mut().find(|(i, _)| *i == item) {
                Some((_, sum)) => *sum = sum.saturating_add(n),
                None => cost.push((item, n)),
            }
        }
    }
    if let (true, Ghost::Line { kind, points, .. }) = (p.commands.is_empty(), &p.ghost) {
        cost = view.line_price(*kind, points);
    }
    let goes = blocked(view, &p.commands, &allowed);
    Planned { ghost: p.ghost.clone(), ready: !p.commands.is_empty(), turns_back: p.folded, allowed, cost, goes }
}

/// What stands in the way of blocks that are refused for want of room.
fn blocked(view: &View, commands: &[PlayerCommand], allowed: &Result<(), Refusal>) -> Vec<EntityId> {
    if *allowed != Err(Refusal::Blocked {}) {
        return vec![];
    }
    // Of a row only the pieces that find no room: a junction that fits lights no belt it cuts.
    let refused = commands.iter().filter(|c| view.can(c).err() == Some(Refusal::Blocked {}));
    let all: BTreeSet<EntityId> = refused.flat_map(|c| view.in_the_way(c)).collect();
    all.into_iter().collect()
}

/// Setting down what stands elsewhere now. What it is made of comes back first, so only longer
/// lines cost anything.
fn moved(view: &View, p: &Proposal, section: &Section, moving: &Moving) -> Planned {
    let ours = |e: &EntityId| match view.building.get(*e) {
        Some(built) if built.team == view.team => Ok(()),
        Some(_) => Err(Refusal::NotYours {}),
        None => Err(Refusal::NoSuchThing {}),
    };
    let (allowed, mut cost) = view.ask_section_without(section, &moving.gone);
    for (item, n) in moving.gone.iter().filter_map(|e| view.building.cost(&view.content, *e)).flatten() {
        cost.iter_mut().filter(|(i, _)| *i == item).for_each(|(_, due)| *due = due.saturating_sub(n));
    }
    cost.retain(|(_, n)| *n > 0);
    let paid = raised(view, section) || cost.iter().all(|(item, n)| view.count(*item) >= *n);
    let allowed = moving.from.iter().try_for_each(ours).and(allowed);
    let allowed = allowed.and(paid.then_some(()).ok_or(Refusal::NotEnoughItems {}));
    let goes = moving.gone.iter().copied().collect();
    Planned { ghost: p.ghost.clone(), ready: true, turns_back: false, allowed, cost, goes }
}

/// What `command` would put into the bag.
fn gathered(view: &View, command: Option<&PlayerCommand>) -> (Option<ItemId>, Option<ItemId>) {
    command.and_then(|c| by_hand(view, c)).map_or((None, None), |by| (Some(by.item), by.lacks))
}

fn by_hand(view: &View, command: &PlayerCommand) -> Option<ByHand> {
    let in_bag = |i| view.slots.iter().flatten().filter(|s| s.item == i).map(|s| s.amount).sum::<u32>();
    Some(view.content.by_hand(stands_there(view, command)?, in_bag, &view.own_tools()))
}

fn stands_there(view: &View, command: &PlayerCommand) -> Option<ItemId> {
    match command {
        PlayerCommand::Mine { deposit } => Some(view.content.resource(view.land.deposit(*deposit)?.resource)?.item),
        PlayerCommand::Chop { at } => {
            let mut item = None;
            let here = Box3 { low: *at, high: *at };
            view.land.land().standing(&here, &mut |kind, _, _| {
                item = item.or(view.content.felled(&kind.name).map(|f| f.0));
            });
            view.land.land().growing(&here, &mut |kind, _| {
                item = item.or(view.content.felled(&kind.name).map(|f| f.0));
            });
            item
        }
        _ => None,
    }
}

/// The small find or chest of the land within reach that the look meets, or passes closely.
fn find_at(view: &View, eye: [f64; 3], direction: [f64; 3], look: &Look) -> Option<Pos> {
    let way = unit(direction);
    // Not what lies behind the tree or rock that the look meets.
    let end = look.hit.map_or(REACH, |h| h.distance) + 700.0;
    let beside = |at: Pos| {
        // Its middle is a little above the ground.
        let to = [f64::from(at.x) - eye[0], f64::from(at.y) + 200.0 - eye[1], f64::from(at.z) - eye[2]];
        let along = (0..3).map(|k| to[k] * way[k]).sum::<f64>().clamp(0.0, end);
        (0..3).map(|k| (to[k] - way[k] * along).powi(2)).sum::<f64>().sqrt()
    };
    let near = view.land.blocks().finds_near(view.walker.pos, HAND_REACH_MM as u32).map(|s| s.pos);
    near.filter(|at| view.walker.pos.within(*at, HAND_REACH_MM) && !view.empty_chests.contains(at))
        .map(|at| (beside(at), at))
        .filter(|(off, _)| *off < 700.0)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, at)| at)
}

/// Half the width and the height in mm in which a bush is aimed at; drawn by `world/unreal/undergrowth.py`.
fn bush_size(name: &str) -> (i32, i32) {
    match name {
        "hazel" => (800, 2100),
        "bramble" => (800, 700),
        _ => (600, 1300),
    }
}

/// Keeps this thing when the look meets it before `end`, and before the one that was kept.
fn meet_one(
    view: &View,
    eye: [f64; 3],
    way: [f64; 3],
    end: f64,
    (kind, foot, solid): (&ThingKind, Pos, &Box3),
    first: &mut Option<(f64, Pos)>,
) {
    if view.content.felled(&kind.name).is_none() || view.felled.contains(&(foot.x, foot.y, foot.z)) {
        return;
    }
    let (low, high) = ([solid.low.x, solid.low.y, solid.low.z], [solid.high.x, solid.high.y, solid.high.z]);
    let (mut near, mut leave) = (0.0_f64, end);
    for axis in 0..3 {
        let [a, b] = [low[axis], high[axis]].map(|side| (f64::from(side) - eye[axis]) / way[axis]);
        // A look along a side divides by nothing: min and max pass over what is no number.
        near = near.max(a.min(b));
        leave = leave.min(a.max(b));
    }
    if near <= leave && first.is_none_or(|f| near < f.0) {
        *first = Some((near, foot));
    }
}

/// The foot of the tree or bush within reach that the look meets first, before the land behind it.
fn tree_at(view: &View, eye: [f64; 3], direction: [f64; 3], look: &Look) -> Option<Pos> {
    // A little more than arm's reach, so that one a step too far is still told as a tree.
    let far = HAND_REACH_MM as i32 + 2000;
    let feet = view.walker.pos;
    let area = Box3 { low: feet.plus(Pos::new(-far, -far, -far)), high: feet.plus(Pos::new(far, far, far)) };
    let end = look.hit.map_or(REACH, |h| h.distance);
    let way = unit(direction);
    let mut first: Option<(f64, Pos)> = None;
    view.land.land().standing(&area, &mut |kind, foot, solid| {
        meet_one(view, eye, way, end, (kind, foot, solid), &mut first);
    });
    // A bush stops nobody and so has no box: it is aimed at where most of its leaves are. Its boughs hang over what
    // stands beside it, so a tree or rock that the look meets comes first.
    if first.is_none() {
        view.land.land().growing(&area, &mut |kind, foot| {
            let (half, high) = bush_size(&kind.name);
            let solid = Box3 { low: foot.plus(Pos::new(-half, 0, -half)), high: foot.plus(Pos::new(half, high, half)) };
            meet_one(view, eye, way, end, (kind, foot, &solid), &mut first);
        });
    }
    first.map(|f| f.1)
}

fn ore_at(view: &View, hit: &Hit) -> Option<DepositId> {
    if hit.entity.is_some() {
        return None;
    }
    let point = hit.point;
    let at = Pos::new(point[0] as i32, point[1] as i32, point[2] as i32);
    let near = view.land.deposits().map(|(id, ore)| (at.distance(ore.pos), id));
    near.min().filter(|(far, _)| *far <= ORE_MM).map(|(_, id)| id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// At a great event the key hands over what is asked for and no more, and only while it is on.
    #[test]
    fn the_key_offers_to_give_only_at_a_great_event_that_is_on() {
        let mut c = Client::offline(Arc::new(crate::content().unwrap()));
        let kind = c.content().calls[0].clone();
        let given = kind.amount - 1;
        let pos = c.view.walker.pos;
        let call = crate::CallSeen {
            number: 1,
            kind: 0,
            pos,
            begins: 0,
            ends: u64::MAX,
            given,
            answered: false,
            left: 0,
            fresh: 0,
        };
        let far = Pos::new(pos.x + 100_000, pos.y, pos.z);
        let has = c.view.count(kind.wants);
        assert!(has > 1);
        for (call, gives) in [
            (call, true),
            (crate::CallSeen { begins: u64::MAX - 1, ..call }, false),
            (crate::CallSeen { ends: 0, ..call }, false),
            (crate::CallSeen { answered: true, ..call }, false),
            (crate::CallSeen { given: kind.amount, ..call }, false),
            (crate::CallSeen { pos: far, ..call }, false),
        ] {
            c.view.calls = vec![call];
            let eye = [f64::from(pos.x), f64::from(pos.y) + 1700.0, f64::from(pos.z)];
            let sight = c.look(eye, [0.0, 1.0, 0.0]);
            assert_eq!(sight.use_would == Use::Give, gives, "{call:?}");
            assert_eq!(c.call_takes(), gives.then_some((kind.wants, 1, has - 1)), "{call:?}");
        }
    }
}
