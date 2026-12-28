//! What people see each other do, worked out beside the world: from the commands that were
//! carried out, from events, and from what the world says is still going on. It is in no
//! log, no save and no hash, and the world never asks for it.

use ff_api::{Audience, EntityId, Event, PlayerCommand, PlayerId};
use ff_base::{STEPS_PER_SECOND, STEPS_PER_TICK};
use ff_building::Shape;
use ff_content::{ItemId, RecipeId};
use ff_protocol::{BodyNews, Doing, Worn, ONE_ACT_TICKS};
use ff_world::World;
use std::collections::{BTreeMap, BTreeSet};

struct One {
    look_up: i8,
    /// The last single act, the tick from which it no longer shows, and what is in the hand for it.
    act: Option<(Doing, Option<EntityId>, u64)>,
    held: Option<ItemId>,
    /// The tool that they used last.
    tool: Option<ItemId>,
    /// The tag of the own tool that was in their hand last.
    own: Option<u16>,
    /// The same whole movement once more: it begins anew.
    again: bool,
    /// They gather, and something must come into the bag up to this step, once a second. If
    /// not, it is full and the world has stopped it.
    gathers: Option<u64>,
    /// What their hands have to make, as it was when it last changed, and the tick by which it
    /// changes again. If not, it waits for ingredients or for room in the bag.
    crafts: Option<(Queue, u64)>,
    /// A gesture, the tick it began in, and the one from which it no longer shows.
    gesture: Option<(Doing, u64, u64)>,
    shows: BodyNews,
}

/// The recipe in work, how often it is still to be made, and how many entries there are.
type Queue = (RecipeId, u16, usize);

#[derive(Default)]
pub struct Doings {
    all: BTreeMap<PlayerId, One>,
}

/// What somebody has on them for all to see.
#[derive(Default)]
struct Outfit {
    /// Something so large that it takes both hands.
    carries: bool,
    in_hand: Option<ItemId>,
    worn: Worn,
}

/// The one place for raids and fights to fill in: stolen parts that are carried, weapons and
/// armour. Never what is only in the bag. How they chose to look is not here: it is theirs alone.
fn outfit(_world: &World, _player: PlayerId) -> Outfit {
    Outfit::default()
}

fn queue(world: &World, player: PlayerId) -> Option<Queue> {
    let mut all = world.players().crafting(player);
    all.next().map(|(recipe, times)| (recipe, times, 1 + all.count()))
}

impl Doings {
    fn one(&mut self, player: PlayerId) -> &mut One {
        let new = || One {
            look_up: 0,
            act: None,
            held: None,
            tool: None,
            own: None,
            again: false,
            gathers: None,
            crafts: None,
            gesture: None,
            shows: BodyNews::nothing(player),
        };
        self.all.entry(player).or_insert_with(new)
    }

    pub fn looks_up(&mut self, player: PlayerId, look_up: i8) {
        self.one(player).look_up = look_up;
    }

    pub fn look_up(&self, player: PlayerId) -> i8 {
        self.all.get(&player).map_or(0, |one| one.look_up)
    }

    /// The world has carried out this command of theirs in this step.
    pub fn did(&mut self, player: PlayerId, command: &PlayerCommand, step: u64) {
        let one = self.one(player);
        match command {
            // Who walks or jumps no longer gathers. Looking around is fine.
            PlayerCommand::Move { right, forward, jump, .. } => {
                if right.get() != 0 || forward.get() != 0 || *jump {
                    one.gathers = None;
                    one.gesture = one.gesture.filter(|(g, ..)| !g.stands());
                }
                return;
            }
            PlayerCommand::Creep { right, forward, .. } => {
                if right.get() != 0 || forward.get() != 0 {
                    one.gathers = None;
                }
                return;
            }
            PlayerCommand::StopCrafting {} => return,
            _ => one.gathers = None,
        }
        match Doing::of(command) {
            Some((Doing::Gathering {}, _)) => (one.act, one.gathers) = (None, Some(step + STEPS_PER_SECOND)),
            // The world says how long that takes. If the last piece was finished in this tick, the
            // queue looks as before, so the time is counted anew.
            Some((Doing::Crafting {}, _)) => (one.act, one.crafts) = (None, None),
            // The world says how long that takes, too.
            Some((Doing::Treating {}, _)) => one.act = None,
            Some((doing, at)) => {
                one.again = doing.takes() != ONE_ACT_TICKS && one.act.is_some_and(|(d, ..)| d == doing);
                one.act = Some((doing, at, step / STEPS_PER_TICK + 1 + doing.takes()));
                one.held = match command {
                    PlayerCommand::Eat { item } => Some(*item),
                    _ => None,
                };
            }
            None => {}
        }
    }

    /// What they just took lay on the ground: `thing` comes up in the hand.
    pub fn stooped(&mut self, player: PlayerId, thing: Option<ItemId>) {
        let one = self.one(player);
        one.held = thing;
        if let Some((doing @ Doing::Handling {}, _, until)) = &mut one.act {
            (*doing, *until) = (Doing::Stooping {}, *until + Doing::Stooping {}.takes() - ONE_ACT_TICKS);
        }
    }

    /// `None`: they stop what they show.
    pub fn gestures(&mut self, player: PlayerId, gesture: Option<Doing>, step: u64) {
        let tick = step / STEPS_PER_TICK + 1;
        self.one(player).gesture = gesture.map(|g| (g, tick, g.lasts().map_or(u64::MAX, |ticks| tick + ticks)));
    }

    /// They chose the tool that waits in the hand. What is no tool, or not in the bag, changes nothing.
    pub fn holds(&mut self, world: &World, player: PlayerId, tool: ItemId) {
        if world.tool_at_hand(player, Some(tool)) == Some(tool) {
            self.one(player).tool = Some(tool);
        }
    }

    /// They strike at nothing, no more often than a hand can. Hands that are at something else go on with that, but what
    /// is crafted waits for a blow.
    pub fn swings(&mut self, world: &World, player: PlayerId, step: u64) {
        let (one, swing) = (self.one(player), Doing::Swinging {});
        let tick = step / STEPS_PER_TICK + 1;
        // Blows that follow each other may come a little closer together on a line that isn't even.
        let done = one.act.is_none_or(|(doing, _, until)| doing == swing && until <= tick + 4);
        let up = world.steers(player).is_none() && !world.fights().has_fallen(player);
        if done && up && one.gathers.is_none() && world.tending(player).is_none() {
            one.again = one.act.is_some();
            one.act = Some((swing, None, tick + swing.takes()));
            one.tool = world.tool_at_hand(player, one.tool);
            one.held = one.tool;
        }
    }

    /// What happened in the step that ended with `step`.
    pub fn heard(&mut self, events: &[(Audience, Event)], step: u64) {
        for (to, event) in events {
            match (to, event) {
                (_, Event::Placed { entity, by, .. }) => {
                    if let Some((Doing::Building {}, at, _)) = &mut self.one(*by).act {
                        *at = Some(*entity);
                    }
                }
                // off a Trencher Table: eaten or drunk like out of the own bag
                (Audience::Player { player }, Event::Served { item }) => {
                    let one = self.one(*player);
                    let until = step / STEPS_PER_TICK + 1 + Doing::Eating {}.takes();
                    (one.act, one.held) = (Some((Doing::Eating {}, None, until)), Some(*item));
                }
                (Audience::Player { player }, Event::GotItems { .. }) => {
                    if let Some(until) = &mut self.one(*player).gathers {
                        *until = step + STEPS_PER_SECOND;
                    }
                }
                _ => {}
            }
        }
    }

    /// The connection is over: the body only stands there.
    pub fn left(&mut self, player: PlayerId) {
        let one = self.one(player);
        (one.look_up, one.act, one.gathers, one.crafts, one.gesture) = (0, None, None, None, None);
    }

    /// Once at the end of each tick, before anybody is told.
    pub fn tick(&mut self, world: &World) {
        let (step, tick) = (world.step(), world.step() / STEPS_PER_TICK);
        self.all.retain(|player, _| world.players().get(*player).is_some_and(|p| !p.put_away));
        let miners: BTreeSet<PlayerId> = world.players().miners().map(|(player, _)| player).collect();
        for (player, body) in world.bodies() {
            let one = self.one(player);
            // With a slow tool more than a second passes between two pieces.
            if miners.contains(&player) {
                one.gathers = one.gathers.map(|until| until.max(step + STEPS_PER_TICK));
            }
            // Hands at a cellar would tell whoever stands by which floor has one, and hands at the own
            // guard post which guard was wound up.
            let own_secret = |at: Option<EntityId>| {
                at.and_then(|e| world.building().get(e)).is_some_and(|b| {
                    let guard = matches!(&b.shape, Shape::Block { kind, .. } if world.is_watch_post(kind));
                    let floor = ff_building::may_hide_cellar(world.content(), &**world.map(), &b.shape);
                    b.team == body.team && (guard || floor)
                })
            };
            one.act = one.act.filter(|(_, at, until)| tick < *until && !own_secret(*at));
            one.gathers = one.gathers.filter(|until| step <= *until);
            one.gesture = one.gesture.filter(|(_, _, until)| tick < *until);
            let queue = queue(world, player).filter(|_| body.here);
            if one.crafts.map(|(old, _)| old) != queue {
                let ticks = |q: &Queue| world.content().recipe(q.0).map_or(0, |r| r.ticks.into());
                one.crafts = queue.map(|q| (q, tick + ticks(&q)));
            }
            // whatever own tool comes into the hand waits there from now on
            let own = world.held_tool(player);
            if own.map(|p| p.works.tag) != one.own {
                one.own = own.map(|p| p.works.tag);
                one.tool = own.map(|p| p.item).or(one.tool);
            }
            let outfit = outfit(world, player);
            let mut in_hand = outfit.in_hand;
            let (doing, at) = if !body.here {
                (Doing::Idle {}, None)
            } else if let Some((doing, at, _)) = one.act {
                if matches!(doing, Doing::Swinging {} | Doing::Stooping {}) {
                    in_hand = one.held;
                    (doing, at)
                } else if doing != (Doing::Eating {}) {
                    (doing, at)
                } else {
                    in_hand = one.held;
                    let drinks = one.held.and_then(|item| world.content().fare(item)).is_some_and(|f| f.drink);
                    (if drinks { Doing::Drinking {} } else { doing }, at)
                }
            } else if let Some(wound) = world.tending(player) {
                in_hand = Some(wound.item);
                (Doing::Treating {}, None)
            } else if outfit.carries {
                (Doing::Carrying {}, None)
            } else if world.listens(player).is_some() {
                in_hand = world.rod(player).map(|r| r.item);
                (Doing::Listening {}, None)
            } else if one.gathers.is_some() {
                in_hand = world.tool_used(player);
                one.tool = in_hand.or(one.tool);
                (Doing::Gathering {}, None)
            } else if one.crafts.is_some_and(|(_, until)| tick <= until) {
                // What it becomes is between the hands.
                let made = one.crafts.and_then(|((recipe, ..), _)| world.content().recipe(recipe));
                in_hand = made.and_then(|r| r.outputs.first()).map(|(item, _)| *item);
                (Doing::Crafting {}, None)
            } else if let Some((gesture, ..)) = one.gesture {
                (gesture, None)
            } else {
                (Doing::Idle {}, None)
            };
            // The same gesture once more begins anew. One that hands interrupted ends with them.
            let begins = one.gesture.map_or(0, |(_, since, _)| since.min(tick));
            let again = std::mem::take(&mut one.again) && one.act.is_some();
            let since = match one.shows.doing == doing && !again {
                true if one.gesture.is_some_and(|(g, ..)| g == doing) => begins,
                true => one.shows.since,
                false => tick,
            };
            if !matches!(doing, Doing::Idle {}) && one.gesture.is_some_and(|(g, ..)| g != doing) {
                one.gesture = None;
            }
            one.shows = BodyNews { player, doing, since, at, in_hand, worn: outfit.worn, look: world.look(player) };
        }
    }

    pub fn of(&self, player: PlayerId) -> BodyNews {
        self.all.get(&player).map_or(BodyNews::nothing(player), |one| one.shows)
    }

    /// All that somebody is at now.
    pub fn things(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.all.values().filter_map(|one| one.shows.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_api::{Command, ServerCommand, TeamId};
    use std::sync::Arc;

    /// The next piece is ordered in the very tick in which the last one is finished: the queue
    /// looks as before, but the hands go on.
    #[test]
    fn the_next_piece_in_the_same_tick() {
        let mut c = ff_client_core::content().unwrap();
        let nail = c.find_item("nail").unwrap();
        let mut long = c.recipes[0].clone();
        (long.id, long.ticks, long.inputs) = ("~~long".into(), 40, vec![]);
        (long.outputs, long.by_hand) = (vec![(nail, 1)], true);
        let recipe = RecipeId(c.recipes.len() as u16);
        c.recipes.push(long);
        for u in &mut c.unlocks {
            (u.how, u.recipes) = (ff_content::How::Start, vec![recipe]);
        }
        let c = Arc::new(c);
        let map = Arc::new(ff_terrain::Map::test_map(&c));
        let mut world = World::new(c, map, 1).unwrap();
        let join = ServerCommand::Join { name: "Ada".into(), team: TeamId(0) };
        let player = world.apply(&Command::Server { command: join }).unwrap().unwrap();
        let mut doings = Doings::default();
        let command = PlayerCommand::CraftByHand { recipe, times: 1 };
        for step in 0..=240 {
            // The first one is finished in step 120, the last of its tick.
            if [0, 119, 239].contains(&step) {
                world.apply(&Command::Player { player, command: command.clone() }).unwrap();
                doings.did(player, &command, world.step());
            }
            world.advance();
            doings.heard(&world.take_events_with_audience(), world.step());
            if world.step().is_multiple_of(STEPS_PER_TICK) {
                doings.tick(&world);
                assert_eq!(doings.of(player).doing, Doing::Crafting {}, "step {}", world.step());
            }
        }
    }
}
