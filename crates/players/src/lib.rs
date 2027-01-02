//! Movement, bags, interaction, riding.

mod bag;
mod walk;

pub use bag::Bag;
pub use walk::{at_water, crawl, on_ladder, step as walk, swims, Afloat, Motion, CREEP_MM_S, SPRINT_MM_S, WALK_MM_S};

use ff_api::{BodySize, Box3, Ground, PlayerId, Refusal, Solids, Stack, TeamId, LONGEST_NAME};
use ff_base::{Bad, Pos, Reader, Wire, STEPS_PER_SECOND, STEPS_PER_TICK};
use ff_content::{Amounts, Content, Form, ItemId, Recipe, RecipeId};
use std::borrow::Cow;
use std::collections::{BTreeMap, VecDeque};

/// Slots in the bag of a player (starting value).
pub const BAG_SLOTS: u16 = 40;
/// Steps to gather one item by hand: a second (starting value).
const MINE_STEPS: u8 = STEPS_PER_SECOND as u8;
/// With the slowest tool it takes longer, but never this long.
const SLOWEST_STEPS: u8 = 240;
const MOST_TIMES: u16 = 100;
const MOST_QUEUED: usize = 10;
/// No run gives so many that more could be owed from it. Only for what is read.
const MOST_OWED: u16 = 1000;
/// Whoever comes down slower has only jumped.
const HARD_MM_S: u32 = 7000;
/// No recipe in the content takes longer than a day.
const LONGEST_RUN: u32 = 24 * 3600 * STEPS_PER_SECOND as u32;

/// What a player holds down. Stays until the next `Move`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Input {
    pub right: i8,
    pub forward: i8,
    pub turn: u16,
    pub jump: bool,
    pub sprint: bool,
    /// Bent low: slow, quiet and seen later. Nobody runs like that.
    pub crouch: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Player {
    pub name: String,
    pub team: TeamId,
    /// The middle between the feet.
    pub pos: Pos,
    /// Not written with the rest: the world keeps who is small.
    pub size: BodySize,
    pub input: Input,
    /// False when the connection is gone. The body stays and stands still.
    pub here: bool,
    /// Gone for so long that the body is out of the world until they come back.
    pub put_away: bool,
    pub bag: Bag,
}

/// Something finished in this step.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Done {
    Mined {
        player: PlayerId,
        item: ItemId,
        amount: u32,
    },
    /// `used` left the bag when the run began, `made` has come into it now.
    Crafted {
        player: PlayerId,
        recipe: RecipeId,
        used: Vec<Stack>,
        made: Vec<Stack>,
    },
    /// Came down on something hard from higher than a jump, this fast, in millimetres a second.
    Landed {
        player: PlayerId,
        speed: u32,
    },
}

/// The space of a body of this factor: a square of 600 of its own mm, 1800 mm high.
pub fn body(pos: Pos, factor: i32) -> Box3 {
    walk::PERSON.sized(factor).at(pos)
}

/// The space of a clockwork spider that stands there.
pub fn spider(pos: Pos) -> Box3 {
    walk::SPIDER.at(pos)
}

/// Which jobs of a queue count pieces, and what is owed, see `Players::portions`.
pub type Portions = (Vec<bool>, BTreeMap<RecipeId, u16>);

/// A player with everything only this crate needs to know.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Who {
    player: Player,
    motion: Motion,
    /// What they gather, and the steps already spent on the next one.
    mining: Option<(ItemId, u8)>,
    /// What to make by hand, how many times, and whether that counts pieces instead of runs.
    queue: VecDeque<(RecipeId, u16, bool)>,
    /// Pieces made in runs of several that have not been handed over yet.
    owed: BTreeMap<RecipeId, u16>,
    /// Steps left of the first run in the queue, once it has begun, and what has left the
    /// bag for it. Its recipe may ask for something else by now.
    /// How fast they walk and make things, in percent. It comes from their trades and their
    /// meal, and whoever holds the players sets it before each step: it is not saved.
    pace: Pace,
    working: Option<(u32, Vec<Stack>)>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Players {
    all: BTreeMap<PlayerId, Who>,
    /// Never 0: that number stands for the server.
    next: u32,
}

/// How fast a player does things, in percent of the usual.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pace {
    pub walk: u32,
    pub hand: u32,
    pub gather: u32,
}

impl Default for Pace {
    fn default() -> Self {
        Self { walk: 100, hand: 100, gather: 100 }
    }
}

/// What a player can be called. So nobody looks like somebody else by a space at the end or
/// a sign that can't be seen.
pub fn good_name(name: &str) -> bool {
    (1..=LONGEST_NAME).contains(&name.chars().count())
        && name.split(' ').all(|word| !word.is_empty())
        && !name.chars().any(|c| c.is_control() || (c.is_whitespace() && c != ' ') || is_unseen(c))
}

/// Signs without a picture of their own: fillers, joiners, and those that turn the way of
/// writing round.
fn is_unseen(c: char) -> bool {
    matches!(u32::from(c),
        0xad | 0x34f | 0x61c | 0x115f..=0x1160 | 0x17b4..=0x17b5 | 0x180b..=0x180f | 0x200b..=0x200f
        | 0x202a..=0x202e | 0x2060..=0x206f | 0x2800 | 0x3164 | 0xe000..=0xf8ff | 0xfe00..=0xfe0f | 0xfeff | 0xffa0
        | 0xfff0..=0xfffb | 0x1d173..=0x1d17a | 0xe0000..=0x10ffff)
}

/// Hands can make it, and all of it fits into a bag.
fn by_hand(content: &Content, recipe: &Recipe, skilled: bool) -> bool {
    let mut parts = recipe.inputs.iter().chain(&recipe.outputs);
    (recipe.by_hand || skilled) && parts.all(|(i, _)| content.item(*i).is_some_and(|i| i.form == Form::Solid))
}

/// What a run makes fits into the bag once its goods have left it. Without the goods it doesn't either.
fn leaves_room(content: &Content, bag: &Bag, recipe: &Recipe, piece: bool) -> bool {
    let has_all = recipe.inputs.iter().all(|(item, n)| bag.count(*item) >= *n);
    has_all && leaves_room_without(content, bag, recipe, &recipe.inputs, piece)
}

/// What one turn of a job puts into the bag: a run, or one piece of it with whatever else the run gives.
fn handed(recipe: &Recipe, piece: bool) -> Vec<Stack> {
    let mut made = stacks(&recipe.outputs);
    if let Some(first) = made.first_mut().filter(|_| piece) {
        first.amount = 1;
    }
    made
}

/// The same, when only so much of its goods comes out of the bag.
fn leaves_room_without(content: &Content, bag: &Bag, recipe: &Recipe, from_bag: &Amounts, piece: bool) -> bool {
    let mut after = bag.clone();
    after.take(from_bag).is_ok() && after.fits(content, &handed(recipe, piece))
}

fn stacks(list: &Amounts) -> Vec<Stack> {
    list.iter().map(|&(item, amount)| Stack { item, amount }).collect()
}

impl Input {
    /// Neither walks nor jumps. Looking around is fine.
    /// Neither walking nor jumping.
    pub fn still(&self) -> bool {
        self.right == 0 && self.forward == 0 && !self.jump
    }
}

impl Who {
    fn new(name: &str, team: TeamId, pos: Pos) -> Self {
        Self {
            player: Player {
                name: name.to_string(),
                team,
                pos,
                size: BodySize::default(),
                input: Input::default(),
                here: true,
                put_away: false,
                bag: Bag::new(BAG_SLOTS),
            },
            motion: Motion::default(),
            mining: None,
            queue: VecDeque::new(),
            owed: BTreeMap::new(),
            working: None,
            pace: Pace::default(),
        }
    }

    fn mine(&mut self, content: &Content) -> Option<Stack> {
        let (item, spent) = self.mining?;
        if !self.player.input.still() {
            self.mining = None;
            return None;
        }
        let one = Stack { item, amount: 1 };
        // No stroke begins whose piece would have no place.
        if spent == 0 && !self.player.bag.fits(content, &[one]) {
            self.mining = None;
            return None;
        }
        let done = (u64::from(spent) + 1) * u64::from(self.pace.gather) >= u64::from(MINE_STEPS) * 100;
        if !done && spent + 1 < SLOWEST_STEPS {
            self.mining = Some((item, spent + 1));
            return None;
        }
        let fits = self.player.bag.add(content, &[one]).is_ok();
        self.mining = fits.then_some((item, 0));
        fits.then_some(one)
    }

    /// The bag with the goods of the run that was begun back in it. `None` when they have no room there.
    fn bag_for_another(&self, content: &Content) -> Option<Cow<'_, Bag>> {
        let Some((_, taken)) = &self.working else { return Some(Cow::Borrowed(&self.player.bag)) };
        let mut bag = self.player.bag.clone();
        bag.add(content, taken).ok()?;
        Some(Cow::Owned(bag))
    }

    /// Gives what was used and made by a run that ends in this step.
    fn craft(
        &mut self,
        content: &Content,
        pace: impl Fn(RecipeId, &Recipe) -> u32,
    ) -> Option<(RecipeId, Vec<Stack>, Vec<Stack>)> {
        // No speed at all: the work waits, as when its bench is out of reach. The first job that can go on now goes
        // first, so that none without its bench, its goods or room for what it makes holds up the others.
        let begun = self.working.is_some();
        // For another job than the one that was begun, the goods of that one come back into the bag first.
        let bag = self.bag_for_another(content);
        let goes = |(k, &(id, _, piece)): (usize, &(RecipeId, u16, bool))| {
            let Some(recipe) = content.recipe(id).filter(|r| pace(id, r) > 0) else { return false };
            if piece && self.owed.contains_key(&id) {
                return bag.as_ref().is_some_and(|bag| bag.fits(content, &handed(recipe, true)[..1]));
            }
            (k == 0 && begun) || bag.as_ref().is_some_and(|bag| leaves_room(content, bag, recipe, piece))
        };
        let next = self.queue.iter().enumerate().position(goes)?;
        self.bring_forward(content, next)?;
        let &(id, _, piece) = self.queue.front()?;
        let recipe = content.recipe(id)?;
        // A piece that is owed has been made already: it takes no goods and no time.
        if piece && self.owed.contains_key(&id) {
            let one = handed(recipe, true)[..1].to_vec();
            self.player.bag.add(content, &one).ok()?;
            match self.owed.get_mut(&id) {
                Some(left) if *left > 1 => *left -= 1,
                _ => drop(self.owed.remove(&id)),
            }
            self.done_one();
            return Some((id, vec![], one));
        }
        if self.working.is_none() {
            self.player.bag.take(&recipe.inputs).ok()?;
            self.start(recipe, pace(id, recipe));
        }
        let (steps_left, _) = self.working.as_mut()?;
        *steps_left = steps_left.saturating_sub(1);
        let made = handed(recipe, piece);
        if *steps_left > 0 || self.player.bag.add(content, &made).is_err() {
            return None;
        }
        let (_, used) = self.working.take()?;
        let left_over = recipe.outputs.first().map_or(0, |(_, n)| n.saturating_sub(1));
        if piece && left_over > 0 {
            let owed = self.owed.entry(id).or_default();
            *owed = owed.saturating_add(left_over.try_into().unwrap_or(u16::MAX));
        }
        self.done_one();
        Some((id, used, made))
    }

    /// One turn of the first job is done.
    fn done_one(&mut self) {
        let Some((_, times, _)) = self.queue.front_mut() else { return };
        *times -= 1;
        if *times == 0 {
            self.queue.pop_front();
        }
    }

    /// This job of the queue goes first now. What had left the bag for the one that was begun comes back.
    fn bring_forward(&mut self, content: &Content, place: usize) -> Option<()> {
        if place > 0 {
            if let Some((_, taken)) = &self.working {
                self.player.bag.add(content, taken).ok()?;
                self.working = None;
            }
            let job = self.queue.remove(place)?;
            self.queue.push_front(job);
        }
        Some(())
    }

    /// Begins a run, for which the goods have been taken from somewhere. `pace` is how fast this player makes it, in
    /// percent of the usual.
    fn start(&mut self, recipe: &Recipe, pace: u32) {
        let by_trade = u64::from(self.pace.hand.max(1));
        let by_guild = u64::from(pace.max(100));
        let steps = u64::from(recipe.ticks) * STEPS_PER_TICK * 100 * 100 / (by_trade * by_guild);
        let steps_left = u32::try_from(steps.max(1)).unwrap_or(u32::MAX);
        self.working = Some((steps_left, stacks(&recipe.inputs)));
    }

    fn write(&self, out: &mut Vec<u8>) {
        let Player { name, team, pos, size: _, input, here, put_away, bag } = &self.player;
        (name.clone(), *team, *pos, (*here, *put_away)).put(out);
        (input.right, input.forward, input.turn).put(out);
        // one number for both, as old saves have it for running alone
        (input.jump, if input.crouch { 2 } else { u8::from(input.sprint) }).put(out);
        bag.write(out);
        self.motion.put(out);
        self.mining.put(out);
        self.queue.iter().map(|&(r, n, _)| (r, n)).collect::<Vec<_>>().put(out);
        self.working.put(out);
    }

    fn read(content: &Content, scale: i32, r: &mut Reader) -> Result<Self, Bad> {
        let (name, team, pos, (here, put_away)) = <(String, TeamId, Pos, (bool, bool))>::get(r)?;
        let (right, forward, turn) = Wire::get(r)?;
        let (jump, gait) = <(bool, u8)>::get(r)?;
        if gait > 2 {
            return Err(Bad::Value);
        }
        let input = Input { right, forward, turn, jump, sprint: gait == 1, crouch: gait == 2 };
        let bag = Bag::read(content, r, BAG_SLOTS)?;
        let new = Self {
            player: Player { name, team, pos, size: BodySize::default(), input, here, put_away, bag },
            motion: Wire::get(r)?,
            mining: Wire::get(r)?,
            queue: Vec::<(RecipeId, u16)>::get(r)?.into_iter().map(|(r, n)| (r, n, false)).collect(),
            owed: BTreeMap::new(),
            working: Wire::get(r)?,
            pace: Pace::default(),
        };
        let mining = new.mining.is_none_or(|(i, n)| content.item(i).is_some() && n < SLOWEST_STEPS);
        let away = if here { !put_away } else { input == Input::default() && new.mining.is_none() };
        let times = |(r, n, _): &(RecipeId, u16, bool)| content.recipe(*r).is_some() && (1..=MOST_TIMES).contains(n);
        let queue = new.queue.len() <= MOST_QUEUED && new.queue.iter().all(times);
        let known = |s: &Stack| s.amount > 0 && content.item(s.item).is_some();
        let possible = |(left, taken): &(u32, Vec<Stack>)| *left <= LONGEST_RUN && taken.iter().all(known);
        let working = new.working.as_ref().is_none_or(|r| possible(r) && !new.queue.is_empty());
        let good = good_name(&new.player.name) && new.motion.possible(scale) && mining && away && queue && working;
        good.then_some(new).ok_or(Bad::Value)
    }
}

impl Players {
    pub fn new() -> Self {
        Self { all: BTreeMap::new(), next: 1 }
    }

    /// Only players who are here can do something.
    fn here(&mut self, player: PlayerId) -> Result<&mut Who, Refusal> {
        self.all.get_mut(&player).filter(|w| w.player.here).ok_or(Refusal::NotInGame {})
    }

    /// A new player, or the same one again when the name is known in this team.
    /// Refused while a player of that name is here, or when the team has `most` members.
    pub fn set_size(&mut self, id: PlayerId, size: BodySize) {
        if let Some(who) = self.all.get_mut(&id) {
            who.player.size = size;
        }
    }

    pub fn join(&mut self, name: &str, team: TeamId, start: Pos, most: usize) -> Result<PlayerId, Refusal> {
        if !good_name(name) {
            return Err(Refusal::Invalid {});
        }
        let mut members = 0;
        for (id, who) in self.all.iter_mut().filter(|(_, w)| w.player.team == team) {
            if who.player.name == name {
                if who.player.here {
                    return Err(Refusal::Busy {});
                }
                (who.player.here, who.player.put_away) = (true, false);
                return Ok(*id);
            }
            members += 1;
        }
        if members >= most {
            return Err(Refusal::NoRoom {});
        }
        let id = PlayerId(self.next);
        self.next = self.next.checked_add(1).ok_or(Refusal::NoRoom {})?;
        self.all.insert(id, Who::new(name, team, start));
        Ok(id)
    }

    /// The body stays and stands still. What was being made waits for the return.
    pub fn leave(&mut self, player: PlayerId) -> Result<(), Refusal> {
        let who = self.here(player)?;
        who.player.here = false;
        who.player.input = Input::default();
        who.mining = None;
        Ok(())
    }

    /// Takes the body of somebody who has left out of the world. Nothing happens to it
    /// there, and what they were making waits.
    /// Drops somebody who was only here for a visit. Their number is never given out again.
    pub fn forget(&mut self, player: PlayerId) {
        self.all.remove(&player);
    }

    pub fn put_away(&mut self, player: PlayerId) {
        if let Some(who) = self.all.get_mut(&player).filter(|w| !w.player.here) {
            who.player.put_away = true;
        }
    }

    /// Puts a standing body somewhere else.
    pub fn put(&mut self, player: PlayerId, pos: Pos) {
        if let Some(who) = self.all.get_mut(&player) {
            (who.player.pos, who.motion) = (pos, Motion::default());
        }
    }

    pub fn get(&self, player: PlayerId) -> Option<&Player> {
        self.all.get(&player).map(|w| &w.player)
    }

    pub fn all(&self) -> impl Iterator<Item = (PlayerId, &Player)> {
        self.all.iter().map(|(id, w)| (*id, &w.player))
    }

    /// What a client needs beside `pos` to walk on exactly as `step` does. See `walk`.
    pub fn motion(&self, player: PlayerId) -> Option<Motion> {
        self.all.get(&player).map(|w| w.motion)
    }

    pub fn bag_mut(&mut self, player: PlayerId) -> Option<&mut Bag> {
        self.all.get_mut(&player).map(|w| &mut w.player.bag)
    }

    pub fn set_pace(&mut self, player: PlayerId, pace: Pace) {
        if let Some(who) = self.all.get_mut(&player) {
            who.pace = pace;
        }
    }

    /// A leap, as loosed sprint greaves give, on land of this scale. False when they are in the air already.
    pub fn leap(&mut self, player: PlayerId, mm_per_s: i32, scale: i32) -> bool {
        let one = self.all.get_mut(&player);
        one.is_some_and(|who| who.motion.leap(mm_per_s, who.player.size.factor(scale)))
    }

    /// They walk on as they did, but don't run.
    pub fn stop_running(&mut self, player: PlayerId) {
        if let Some(who) = self.all.get_mut(&player) {
            who.player.input.sprint = false;
        }
    }

    pub fn set_input(&mut self, player: PlayerId, input: Input) -> Result<(), Refusal> {
        self.here(player)?.player.input = input;
        Ok(())
    }

    /// Starts gathering by hand: 1 item a second (starting value) until the player walks
    /// or does something else. The world has checked the reach. `Busy` while walking.
    /// Asking again for the same item doesn't start the second anew.
    pub fn mine(&mut self, player: PlayerId, item: ItemId) -> Result<(), Refusal> {
        let who = self.here(player)?;
        if !who.player.input.still() {
            return Err(Refusal::Busy {});
        }
        if who.mining.is_none_or(|(now, _)| now != item) {
            who.mining = Some((item, 0));
        }
        Ok(())
    }

    /// Who gathers by hand, and what.
    pub fn miners(&self) -> impl Iterator<Item = (PlayerId, ItemId)> + '_ {
        self.all.iter().filter_map(|(id, who)| Some((*id, who.mining?.0)))
    }

    /// For the world, when the player does something else with their hands.
    /// What a player gathers by hand at the moment.
    pub fn gathering(&self, player: PlayerId) -> Option<ItemId> {
        Some(self.all.get(&player)?.mining?.0)
    }

    pub fn stop_mining(&mut self, player: PlayerId) {
        if let Some(who) = self.all.get_mut(&player) {
            who.mining = None;
        }
    }

    /// Queues a recipe to make by hand. Inputs leave the bag when each one starts, and only if there is room for what it
    /// makes; outputs come in when it ends, and wait if the bag has filled up meanwhile. `NoRoom` when the first run
    /// could begin now but for the room. Ends gathering, which may start again while the queue goes on.
    /// `skilled`: these hands can make it although others need a machine for it.
    pub fn craft(
        &mut self,
        content: &Content,
        player: PlayerId,
        recipe: RecipeId,
        times: u16,
        skilled: bool,
    ) -> Result<(), Refusal> {
        self.order(content, player, recipe, times, false, skilled)
    }

    /// The same, where `times` counts single pieces of what the recipe makes.
    pub fn craft_pieces(
        &mut self,
        content: &Content,
        player: PlayerId,
        recipe: RecipeId,
        times: u16,
        skilled: bool,
    ) -> Result<(), Refusal> {
        self.order(content, player, recipe, times, true, skilled)
    }

    fn order(
        &mut self,
        content: &Content,
        player: PlayerId,
        recipe: RecipeId,
        times: u16,
        piece: bool,
        skilled: bool,
    ) -> Result<(), Refusal> {
        let who = self.here(player)?;
        if !(1..=MOST_TIMES).contains(&times) {
            return Err(Refusal::Invalid {});
        }
        let made = content.recipe(recipe).ok_or(Refusal::NoSuchThing {})?;
        if !by_hand(content, made, skilled) {
            return Err(Refusal::NotPossibleHere {});
        }
        // One press after the other on the same thing stays one job.
        let more =
            who.queue.back().filter(|&&(r, n, p)| piece && p && r == recipe && n + times <= MOST_TIMES).is_some();
        if who.queue.len() >= MOST_QUEUED && !more {
            return Err(Refusal::Busy {});
        }
        let bag = &who.player.bag;
        let has_all = made.inputs.iter().all(|(item, n)| bag.count(*item) >= *n);
        // Goods that are locked don't count as missing room: the job waits, as for goods that aren't here.
        let locked = made.inputs.iter().any(|(item, _)| bag.is_locked(*item));
        let owed = piece && who.owed.contains_key(&recipe);
        let no_room = match owed {
            true => !bag.fits(content, &handed(made, true)[..1]),
            false => has_all && !locked && !leaves_room(content, bag, made, piece),
        };
        if who.queue.is_empty() && no_room {
            return Err(Refusal::NoRoom {});
        }
        match who.queue.back_mut() {
            Some((_, n, _)) if more => *n += times,
            _ => who.queue.push_back((recipe, times, piece)),
        }
        who.mining = None;
        Ok(())
    }

    /// The jobs that could begin now if somebody brought what the bag lacks for them, in order: the place in the queue
    /// and what is lacking. Nothing behind a job that can go on by itself; whether there is one. `pace` as for `step`.
    pub fn lacks(
        &self,
        content: &Content,
        player: PlayerId,
        pace: &dyn Fn(RecipeId) -> u32,
    ) -> (Vec<(usize, Amounts)>, bool) {
        let mut all = vec![];
        let Some(who) = self.all.get(&player).filter(|w| w.player.here) else { return (all, false) };
        for (place, &(id, _, piece)) in who.queue.iter().enumerate() {
            let Some(recipe) = content.recipe(id).filter(|_| pace(id) > 0) else { continue };
            let bag = &who.player.bag;
            // Nothing has to be brought for a piece that is owed.
            if piece && who.owed.contains_key(&id) {
                match bag.fits(content, &handed(recipe, true)[..1]) {
                    true => return (all, true),
                    false => continue,
                }
            }
            if (place == 0 && who.working.is_some()) || leaves_room(content, bag, recipe, piece) {
                return (all, true);
            }
            let (from_bag, lacking) = bag.share(&recipe.inputs);
            if !lacking.is_empty() && leaves_room_without(content, bag, recipe, &from_bag, piece) {
                all.push((place, lacking));
            }
        }
        (all, false)
    }

    /// Begins a job that `lacks` has just named, with what the bag lacks brought from elsewhere. False, and nothing has
    /// changed, when what was begun before has no way back into the bag.
    pub fn begin(&mut self, content: &Content, player: PlayerId, place: usize, pace: &dyn Fn(RecipeId) -> u32) -> bool {
        let Some(who) = self.all.get_mut(&player) else { return false };
        let Some(&(id, _, piece)) = who.queue.get(place) else { return false };
        let Some(recipe) = content.recipe(id) else { return false };
        let mut new = who.clone();
        let (from_bag, _) = new.player.bag.share(&recipe.inputs);
        // The goods of the job that waits come back last, so they can't be what this one was short of.
        let taken = new.player.bag.take(&from_bag);
        if taken.is_err()
            || new.bring_forward(content, place).is_none()
            || !new.player.bag.fits(content, &handed(recipe, piece))
        {
            return false;
        }
        new.start(recipe, pace(id));
        *who = new;
        true
    }

    /// What a player still has to make, the current recipe first.
    pub fn crafting(&self, player: PlayerId) -> impl Iterator<Item = (RecipeId, u16)> + '_ {
        self.all.get(&player).into_iter().flat_map(|w| w.queue.iter().map(|&(r, n, _)| (r, n)))
    }

    /// Empties the queue. A run that has begun is still finished.
    pub fn stop_crafting(&mut self, player: PlayerId) {
        if let Some(who) = self.all.get_mut(&player) {
            who.queue.truncate(usize::from(who.working.is_some()));
            who.queue.iter_mut().for_each(|(_, times, _)| *times = 1);
        }
    }

    /// Pieces that are made and waiting for a player's next presses, by recipe.
    pub fn owed(&self, player: PlayerId) -> impl Iterator<Item = (RecipeId, u16)> + '_ {
        self.all.get(&player).into_iter().flat_map(|w| w.owed.iter().map(|(r, n)| (*r, *n)))
    }

    /// Which jobs in a player's queue count pieces, and what is owed to them: what `write` leaves out. None for who
    /// has neither.
    pub fn portions(&self) -> BTreeMap<PlayerId, Portions> {
        let of = |w: &Who| {
            let pieces: Vec<bool> = w.queue.iter().map(|&(_, _, piece)| piece).collect();
            (pieces.contains(&true) || !w.owed.is_empty()).then(|| (pieces, w.owed.clone()))
        };
        self.all.iter().filter_map(|(id, w)| of(w).map(|p| (*id, p))).collect()
    }

    /// Gives back what `portions` said, after reading. False when it doesn't fit these players.
    pub fn set_portions(&mut self, content: &Content, portions: BTreeMap<PlayerId, Portions>) -> bool {
        portions.into_iter().all(|(id, (pieces, owed))| {
            let Some(who) = self.all.get_mut(&id) else { return false };
            let known = owed.iter().all(|(r, n)| content.recipe(*r).is_some() && (1..MOST_OWED).contains(n));
            if !known || pieces.len() != who.queue.len() {
                return false;
            }
            who.queue.iter_mut().zip(pieces).for_each(|(job, piece)| job.2 = piece);
            who.owed = owed;
            true
        })
    }

    /// Inputs of all runs in progress: they are in no bag, but still in the world.
    /// One entry per item, in rising order.
    pub fn items_in_work(&self) -> Vec<Stack> {
        let mut sum: BTreeMap<ItemId, u32> = BTreeMap::new();
        for s in self.all.values().filter_map(|w| w.working.as_ref()).flat_map(|(_, taken)| taken) {
            let all = sum.entry(s.item).or_default();
            *all = all.saturating_add(s.amount);
        }
        sum.into_iter().map(|(item, amount)| Stack { item, amount }).collect()
    }

    /// Puts a player somewhere, standing still. The caller has checked that the place is free.
    pub fn carry_to(&mut self, player: PlayerId, pos: Pos) {
        if let Some(who) = self.all.get_mut(&player) {
            (who.player.pos, who.motion) = (pos, Motion::default());
        }
    }

    /// One step (1/60 s): walking, falling, jumping, gathering, crafting. Whoever is in
    /// `carried` doesn't walk: something else takes them to the place it says.
    pub fn step(
        &mut self,
        content: &Content,
        carried: &BTreeMap<PlayerId, Pos>,
        ground: &dyn Ground,
        solids: &dyn Solids,
        pace: &dyn Fn(PlayerId, RecipeId, &Recipe) -> u32,
    ) -> Vec<Done> {
        carried.iter().for_each(|(player, pos)| self.carry_to(*player, *pos));
        let mut done = Vec::new();
        for (&player, who) in self.all.iter_mut().filter(|(_, w)| !w.player.put_away) {
            if !carried.contains_key(&player) {
                let (pace, input) = (who.pace.walk, &who.player.input);
                let factor = who.player.size.factor(ground.scale());
                let speed = walk::step(factor, &mut who.player.pos, &mut who.motion, input, pace, ground, solids);
                if speed > HARD_MM_S {
                    done.push(Done::Landed { player, speed });
                }
            }
            if !who.player.here {
                continue;
            }
            let mined = who.mine(content);
            done.extend(mined.map(|Stack { item, amount }| Done::Mined { player, item, amount }));
            done.extend(who.craft(content, |id, r| pace(player, id, r)).map(|(recipe, used, made)| Done::Crafted {
                player,
                recipe,
                used,
                made,
            }));
        }
        done
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        self.next.put(out);
        (self.all.len() as u64).put(out);
        for (id, who) in &self.all {
            id.put(out);
            who.write(out);
        }
    }

    /// Bytes may come from a damaged file: they are checked and never cause a panic.
    pub fn read(content: &Content, scale: i32, r: &mut Reader) -> Result<Self, Bad> {
        let mut new = Self { all: BTreeMap::new(), next: u32::get(r)? };
        if new.next == 0 {
            return Err(Bad::Value);
        }
        let mut teams: BTreeMap<TeamId, Vec<String>> = BTreeMap::new();
        for _ in 0..r.length()? {
            let id = PlayerId::get(r)?;
            if id.0 == 0 || id.0 >= new.next || new.all.last_key_value().is_some_and(|(last, _)| *last >= id) {
                return Err(Bad::Value);
            }
            let who = Who::read(content, scale, r)?;
            let team = teams.entry(who.player.team).or_default();
            if team.contains(&who.player.name) {
                return Err(Bad::Value);
            }
            team.push(who.player.name.clone());
            new.all.insert(id, who);
        }
        Ok(new)
    }
}

impl Default for Players {
    fn default() -> Self {
        Self::new()
    }
}
