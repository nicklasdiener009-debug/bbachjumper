//! What a player has made of themselves: two trades, a meal and a drink. See
//! `docs/decisions/depth.md`.

use crate::commands::Who;
use crate::World;
use ff_api::{PlayerId, Refusal, Trade};
use ff_base::{wire_struct, STEPS_PER_SECOND};
use ff_content::{Ability, ItemId, Knack};
use ff_players::Pace;
use std::collections::{BTreeMap, BTreeSet};

/// How close a surgeon or a mason has to stand to what they help.
const NEAR_MM: i64 = 4000;

wire_struct! {
    #[derive(Default)]
    pub struct Folk {
        /// At most two, each once.
        pub trades: Vec<Trade>,
        /// What was eaten, and the step at which it wears off.
        pub meal: Option<(ItemId, u64)>,
        pub drink: Option<(ItemId, u64)>,
    }
}

pub(crate) type AllFolk = BTreeMap<PlayerId, Folk>;

impl World {
    /// The trades, the meal and the drink of a player. `None`: they never had any.
    pub fn folk(&self, player: PlayerId) -> Option<&Folk> {
        self.folk.get(&player)
    }

    /// Steps until what was eaten or drunk wears off; 0 when it has.
    pub fn fare_left(&self, fare: Option<(ItemId, u64)>) -> u64 {
        fare.map_or(0, |(_, until)| until.saturating_sub(self.step))
    }

    /// What a player's trades, skills, guilds, meal and drink change, all together.
    pub fn knack(&self, player: PlayerId) -> Knack {
        let folk = self.folk.get(&player);
        let trades = folk.into_iter().flat_map(|f| &f.trades).filter_map(|t| self.content.trade(*t));
        let fare = folk.into_iter().flat_map(|f| [f.meal, f.drink]).filter(|f| self.fare_left(*f) > 0).flatten();
        let fare = fare.filter_map(|(item, _)| Some(&self.content.fare(item)?.knack));
        let skills = self.skills_of(player).map(|s| s.knack(|| self.grade(player, s.number)));
        let guilds = self.gifts(player).map(|g| &g.knack);
        let mut all = trades.chain(fare).chain(skills).chain(guilds).fold(Knack::default(), |all, one| all.and(one));
        all.walk_pct = all.walk_pct * self.feet_pct(player) / 100;
        all.breath_pct = all.breath_pct * self.needs_breath_pct(player) / 100;
        all
    }

    /// What is on their feet makes somebody walk faster, in percent.
    fn feet_pct(&self, player: PlayerId) -> u32 {
        let piece = self.fights.kits.on(player, 5).and_then(|tag| self.fights.tagged(player, tag));
        piece.map_or(100, |n| self.content.spring_run_pct(&self.as_worn(&self.pieces(player)[n])))
    }

    /// Everybody whose knack may differ from the usual.
    pub(crate) fn knacked(&self) -> BTreeSet<PlayerId> {
        let guilds = self.guilds.members();
        self.folk.keys().chain(self.learners.keys()).chain(self.fights.kits.of.keys()).chain(guilds).copied().collect()
    }

    /// Makes the bag as large as these trades and skills say.
    pub(crate) fn refit_bag(&mut self, who: Who, trades: &[Trade], skills: &[u8]) -> Result<(), Refusal> {
        let calling = self.calling(who.id).cloned().unwrap_or_default();
        let slots = self.bag_slots(who.id, trades, skills, &calling);
        let bag = self.bag_with(who, |bag| bag.resize(slots))?;
        self.set_bag(who, bag);
        Ok(())
    }

    pub(crate) fn choose_trades(&mut self, who: Who, chosen: [Option<Trade>; 2]) -> Result<(), Refusal> {
        let mut trades: Vec<Trade> = chosen.into_iter().flatten().collect();
        trades.sort();
        let twice = trades.windows(2).any(|w| w[0] == w[1]);
        if twice || self.folk.get(&who.id).map_or(&[][..], |f| &f.trades) == trades {
            return Err(Refusal::Invalid {});
        }
        if trades.iter().any(|t| self.content.trade(*t).is_none()) {
            return Err(Refusal::NotPossibleHere {});
        }
        if !self.stands_on_land_of(who.id, who.team) {
            return Err(Refusal::NotPossibleHere {});
        }
        let skills = self.learners.get(&who.id).map(|l| l.skills.clone()).unwrap_or_default();
        self.refit_bag(who, &trades, &skills)?;
        self.folk.entry(who.id).or_default().trades = trades;
        Ok(())
    }

    pub(crate) fn eat(&mut self, who: Who, item: ItemId) -> Result<(), Refusal> {
        let meal = !self.content.fare(item).ok_or(Refusal::NotPossibleHere {})?.drink;
        let mut bag = self.players.get(who.id).ok_or(Refusal::NotInGame {})?.bag.clone();
        bag.take(&vec![(item, 1)])?;
        self.set_bag(who, bag);
        self.count(|b| &mut b.used, &[(item, 1)]);
        self.nourish(who.id, item, 100);
        self.take_in(who.id, item, true);
        let mut eaters = vec![who.id];
        if self.able(who.id, Ability::ShareFare) {
            let Some((drink, until)) = self.fare_until(who.id, item) else { return Ok(()) };
            for mate in self.mates_near(who.team, who.pos, self.number_of(who.id, "skill_share_mm", 0)) {
                let had = self.folk.get(&mate).and_then(|f| if drink { f.drink } else { f.meal });
                // nobody loses what they chose themselves
                if had.is_none_or(|had| had.0 == item && had.1 < until || self.fare_left(Some(had)) == 0) {
                    let folk = self.folk.entry(mate).or_default();
                    *(if drink { &mut folk.drink } else { &mut folk.meal }) = Some((item, until));
                }
                if mate != who.id {
                    eaters.push(mate);
                }
            }
        }
        if meal {
            self.broth(who.id, &eaters);
        }
        Ok(())
    }

    /// Whether this is a drink, and until when it would work in this player.
    fn fare_until(&self, player: PlayerId, item: ItemId) -> Option<(bool, u64)> {
        let drink = self.content.fare(item)?.drink;
        let lasts =
            self.number("fare_minutes", 30) * 60 * STEPS_PER_SECOND * u64::from(self.knack(player).fare_pct) / 100;
        Some((drink, self.step + lasts))
    }

    /// What a meal or drink changes about somebody from now on. Unless they chose it: only where there is none.
    pub(crate) fn take_in(&mut self, player: PlayerId, item: ItemId, chosen: bool) {
        let Some((drink, until)) = self.fare_until(player, item) else { return };
        let had = self.folk.get(&player).and_then(|f| if drink { f.drink } else { f.meal });
        if chosen || self.fare_left(had) == 0 {
            let folk = self.folk.entry(player).or_default();
            *(if drink { &mut folk.drink } else { &mut folk.meal }) = Some((item, until));
        }
    }

    /// Before the players move: everybody who has a trade or has eaten walks and works at
    /// their own pace, and who has a bad leg limps and doesn't run.
    pub(crate) fn set_paces(&mut self) {
        // everybody, since whoever takes a tool off has to be slow again
        let all: Vec<PlayerId> = self.players.all().map(|(id, _)| id).collect();
        all.into_iter().for_each(|p| self.set_pace_of(p));
    }

    pub(crate) fn set_pace_of(&mut self, player: PlayerId) {
        let (k, gait) = (self.knack(player), self.gait(player));
        let walk = k.walk_pct * gait.pct / 100 * self.gear_pace_pct(player) / 100 * self.claw_walk_pct(player) / 100;
        let by_tool = self.players.gathering(player).map_or(100, |item| self.by_hand(player, item).pace_pct);
        let gather = self.tool_pace(player, k.gather_pct * by_tool / 100);
        self.players.set_pace(player, Pace { walk, hand: k.hand_pct, gather });
        // a horse runs on its own legs
        if !gait.runs && !self.animals.carries(player) {
            self.players.stop_running(player);
        }
    }

    /// The players here who tend others faster than usual, by how much.
    fn helpers(&self) -> Vec<(PlayerId, &ff_players::Player, u32)> {
        (self.knacked().into_iter())
            .filter_map(|id| Some((id, self.players.get(id).filter(|p| p.here)?, self.knack(id).tend_pct)))
            .filter(|(.., tend)| *tend > 100)
            .collect()
    }

    /// How fast the wounds of a resting player close, in percent: their own meal, and a
    /// surgeon of the team who stands close by.
    pub(crate) fn heal_pcts(&self) -> BTreeMap<PlayerId, u32> {
        if self.folk.is_empty() && self.learners.is_empty() && self.guilds.members().next().is_none() {
            return BTreeMap::new();
        }
        let helpers = self.helpers();
        let all = self.players.all();
        all.map(|(id, p)| (id, self.knack(id).heal_pct * helped(&helpers, id, p) / 100)).collect()
    }

    /// How fast a treatment of this player goes, in percent, with a surgeon of the team close by.
    pub(crate) fn tended_pct(&self, player: PlayerId) -> u32 {
        self.players.get(player).map_or(100, |p| helped(&self.helpers(), player, p))
    }

    /// What the walls of a team bear more because one of these stands by.
    pub(crate) fn wall_pct(&self, guards: &[PlayerId]) -> u32 {
        guards.iter().map(|p| self.knack(*p).wall_pct).max().unwrap_or(100).max(100)
    }

    /// What the content no longer knows as that meal or drink has worn off.
    pub(crate) fn forget_old_fare(&mut self) {
        let content = std::sync::Arc::clone(&self.content);
        let content = &content;
        let known = |drink| move |one: &(ItemId, u64)| content.fare(one.0).is_some_and(|f| f.drink == drink);
        let (meal, drink) = (known(false), known(true));
        for folk in self.folk.values_mut() {
            folk.meal = folk.meal.filter(&meal);
            folk.drink = folk.drink.filter(&drink);
        }
    }

    /// Only what a player can have got to is read from a save.
    pub(crate) fn folk_fits(&self) -> bool {
        self.folk.iter().all(|(player, f)| {
            let trades = f.trades.len() <= 2
                && f.trades.windows(2).all(|w| w[0] < w[1])
                && f.trades.iter().all(|t| self.content.trade(*t).is_some());
            self.players.get(*player).is_some() && trades
        })
    }
}

fn helped(helpers: &[(PlayerId, &ff_players::Player, u32)], id: PlayerId, p: &ff_players::Player) -> u32 {
    let near = |(helper, h, _): &&(PlayerId, &ff_players::Player, u32)| {
        *helper != id && h.team == p.team && within(h.pos, p.pos, NEAR_MM)
    };
    helpers.iter().filter(near).map(|(.., tend)| *tend).max().unwrap_or(100)
}

pub(crate) fn within(a: ff_base::Pos, b: ff_base::Pos, far: i64) -> bool {
    let d = |a: i32, b: i32| i64::from(a) - i64::from(b);
    let (x, y, z) = (d(a.x, b.x), d(a.y, b.y), d(a.z, b.z));
    x.abs() <= far && y.abs() <= far && z.abs() <= far && x * x + y * y + z * z <= far * far
}
