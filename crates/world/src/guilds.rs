//! What each player is by calling: a guild, a second one at its side, and the master works made in any. And what
//! follows from it in the world: the craft that machines and carts carry, the hand lent to a machine, and how machines
//! are refined. See docs/plan/CALLINGS.md.

use crate::commands::{Who, HAND_REACH_MM};
use crate::World;
use ff_api::{
    Audience, Box3, BuildKind, Calling, EntityId, Event, Guild, GuildAct, PlayerCommand, PlayerId, Refusal, SiteChange,
    SiteId, Stack, Trade, Worked,
};
use ff_base::{wire_struct, Bad, Pos, Reader, Wire, STEPS_PER_SECOND};
use ff_building::Shape;
use ff_content::{Ability, Amounts, Craft, Gift, Lines, Marks, RecipeId, EXTRA_POINTS};
use ff_factory::Aid;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

wire_struct! {
    /// What a save has of guilds besides who is in which.
    #[derive(Default)]
    pub struct More {
        pub sides: BTreeMap<PlayerId, Guild>,
        pub works: BTreeMap<PlayerId, Vec<Worked>>,
        /// Whose work a cart or horse is, and the master works that it has room by.
        pub makers: BTreeMap<EntityId, (PlayerId, Marks)>,
        pub driven: BTreeMap<EntityId, (u8, u64)>,
        pub tired: BTreeMap<PlayerId, u64>,
        pub sided: BTreeSet<PlayerId>,
        pub rests: BTreeMap<(PlayerId, u8), u64>,
    }
}

#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub(crate) struct Guilds {
    callings: BTreeMap<PlayerId, Calling>,
    /// Carts and horses that a carter built: they have more room. Whose they are is not known of old ones.
    roomy: BTreeMap<EntityId, Option<(PlayerId, Marks)>>,
    /// Machines that somebody lends a hand: by how many percent they are faster, and until which step.
    driven: BTreeMap<EntityId, (u8, u64)>,
    /// Until when the hands of those who did rest.
    tired: BTreeMap<PlayerId, u64>,
    /// Until when an ability rests that a guild gives, by its number.
    rests: BTreeMap<(PlayerId, u8), u64>,
}

impl Guilds {
    pub fn is_empty(&self) -> bool {
        self.callings.is_empty() && self.roomy.is_empty()
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        let joined: BTreeMap<_, _> = self.callings.iter().filter_map(|(p, c)| Some((*p, c.main?))).collect();
        joined.put(out);
        self.roomy.keys().copied().collect::<BTreeSet<EntityId>>().put(out);
    }

    pub fn read(r: &mut Reader) -> Result<Self, Bad> {
        let joined: BTreeMap<PlayerId, Guild> = Wire::get(r)?;
        let roomy: BTreeSet<EntityId> = Wire::get(r)?;
        let calling = |main| Calling { main: Some(main), ..Calling::default() };
        Ok(Self {
            callings: joined.into_iter().map(|(p, g)| (p, calling(g))).collect(),
            roomy: roomy.into_iter().map(|e| (e, None)).collect(),
            ..Self::default()
        })
    }

    fn more(&self) -> More {
        More {
            sides: self.callings.iter().filter_map(|(p, c)| Some((*p, c.side?))).collect(),
            works: self
                .callings
                .iter()
                .filter(|(_, c)| !c.works.is_empty())
                .map(|(p, c)| (*p, c.works.clone()))
                .collect(),
            makers: self.roomy.iter().filter_map(|(e, m)| Some((*e, (*m)?))).collect(),
            driven: self.driven.clone(),
            tired: self.tired.clone(),
            sided: self.callings.iter().filter(|(_, c)| c.sided).map(|(p, _)| *p).collect(),
            rests: self.rests.clone(),
        }
    }

    /// Whether there is anything that only the newer section says.
    pub fn has_more(&self) -> bool {
        self.more() != More::default()
    }

    pub fn write_more(&self, out: &mut Vec<u8>) {
        self.more().put(out);
    }

    /// The caller has read the older section into this before.
    pub fn read_more(&mut self, r: &mut Reader) -> Result<(), Bad> {
        let more = More::get(r)?;
        for player in more.sided {
            self.callings.get_mut(&player).ok_or(Bad::Value)?.sided = true;
        }
        for (player, side) in more.sides {
            self.callings.get_mut(&player).ok_or(Bad::Value)?.side = Some(side);
        }
        for (player, works) in more.works {
            self.callings.get_mut(&player).ok_or(Bad::Value)?.works = works;
        }
        for (entity, maker) in more.makers {
            *self.roomy.get_mut(&entity).ok_or(Bad::Value)? = Some(maker);
        }
        (self.driven, self.tired, self.rests) = (more.driven, more.tired, more.rests);
        Ok(())
    }

    pub fn members(&self) -> impl Iterator<Item = &PlayerId> {
        self.callings.keys()
    }

    /// A cart or horse that is no more.
    pub fn forget_vehicle(&mut self, id: EntityId) {
        self.roomy.remove(&id);
    }

    /// By how many percent a machine is faster because somebody lends it a hand.
    pub fn drive(&self, entity: EntityId) -> u64 {
        self.driven.get(&entity).map_or(0, |(pct, _)| u64::from(*pct))
    }

    /// The machines that somebody lends a hand or did until now, whose time is over at this step.
    pub fn slacken(&mut self, step: u64) -> Vec<EntityId> {
        self.tired.retain(|_, until| *until > step);
        self.rests.retain(|_, until| *until > step);
        let over: Vec<EntityId> = self.driven.iter().filter(|(_, d)| d.1 <= step).map(|(e, _)| *e).collect();
        self.driven.retain(|_, d| d.1 > step);
        over
    }
}

impl World {
    /// The guilds of a player and what they have made there. `None`: they never joined one.
    pub fn calling(&self, player: PlayerId) -> Option<&Calling> {
        self.guilds.callings.get(&player)
    }

    /// The main guild of a player.
    pub fn guild_of(&self, player: PlayerId) -> Option<Guild> {
        self.calling(player)?.main
    }

    /// Whether an ability that a guild gives rests.
    pub(crate) fn guild_rests(&self, player: PlayerId, ability: Ability) -> bool {
        self.guilds.rests.get(&(player, ability as u8)).is_some_and(|until| *until > self.step)
    }

    pub(crate) fn guild_rest(&mut self, player: PlayerId, ability: Ability, until: u64) {
        self.guilds.rests.insert((player, ability as u8), until);
    }

    /// Until which step the hands of a player rest who lent them to a machine.
    pub fn hands_rest_until(&self, player: PlayerId) -> u64 {
        self.guilds.tired.get(&player).copied().unwrap_or(0)
    }

    /// The rank to which the guild at the side counts.
    fn side_rank(&self) -> u8 {
        self.number("guild_side_rank", 3).min(5) as u8
    }

    fn crafts(&self, player: PlayerId) -> impl Iterator<Item = Craft> + '_ {
        let side_rank = self.side_rank();
        self.calling(player).into_iter().flat_map(move |c| c.crafts(side_rank))
    }

    /// What the guilds of a player and their master works give, all of it.
    pub(crate) fn gifts(&self, player: PlayerId) -> impl Iterator<Item = &Gift> {
        self.calling(player).into_iter().flat_map(|c| self.gifts_of(c))
    }

    fn gifts_of<'a>(&'a self, calling: &'a Calling) -> impl Iterator<Item = &'a Gift> {
        let of = |c: Craft| self.content.guild(c.guild).map(|g| g.gifts(c.marks));
        calling.crafts(self.side_rank()).filter_map(of).flatten()
    }

    /// Whether these hands can make it without a bench: everybody can, or a skill or a master work has taught them.
    pub(crate) fn handy(&self, player: PlayerId, recipe: RecipeId) -> bool {
        self.skills_make(player, recipe) || self.gifts(player).any(|g| g.by_hand.contains(&recipe))
    }

    /// How fast this player makes that by hand, in percent of the usual speed.
    pub(crate) fn hand_speed(&self, player: PlayerId, item: ff_content::ItemId) -> u32 {
        let rules = self.crafts(player).filter_map(|c| self.content.guild(c.guild));
        rules.filter(|g| g.hand.binary_search(&item).is_ok()).map(|g| g.hand_speed_pct).max().unwrap_or(100)
    }

    /// The gap between goods on a belt that this player lays.
    pub(crate) fn belt_gap(&self, player: PlayerId, gap: u32) -> u32 {
        let of = |c: Craft| Some(self.content.guild(c.guild)?.belt_gap(c.marks, gap));
        self.crafts(player).filter_map(of).min().unwrap_or(gap)
    }

    /// 1 for the first stage.
    fn stage_of(&self, who: Who) -> u32 {
        let stage = self.progress.team(who.team).and_then(|t| self.content.stage(t.stage()));
        stage.map_or(1, |s| s.order)
    }

    /// Everything that changes a calling goes through here. The price comes out of the bag, which then has the room that
    /// the new calling gives, and nothing is left half done in hands that can't make it any more.
    fn change_calling(&mut self, who: Who, new: Calling, price: &ff_content::Amounts) -> Result<(), Refusal> {
        let taught = |r: RecipeId| {
            self.content.recipe(r).is_some_and(|r| r.by_hand)
                || self.skills_make(who.id, r)
                || self.gifts_of(&new).any(|g| g.by_hand.contains(&r))
        };
        if self.players.crafting(who.id).any(|(recipe, _)| !taught(recipe)) {
            return Err(Refusal::Busy {});
        }
        let trades = self.folk(who.id).map_or(&[][..], |f| &f.trades);
        let skills = self.learner(who.id).map_or(&[][..], |l| &l.skills);
        let slots = self.bag_slots(who.id, trades, skills, &new);
        let bag = self.bag_with(who, |bag| {
            bag.take(price)?;
            bag.resize(slots)
        })?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.delivered, price);
        self.guilds.callings.insert(who.id, new);
        Ok(())
    }

    /// The first guild is free, and so is every change while the team is in its first stage. Later the price of the new
    /// one comes out of the bag. What was made in the old one stays theirs. Whoever takes the guild at their side has
    /// the old one there from now on.
    pub(crate) fn choose_guild(&mut self, who: Who, guild: Guild) -> Result<(), Refusal> {
        let content = Arc::clone(&self.content);
        let rules = content.guild(guild).ok_or(Refusal::NotPossibleHere {})?;
        let stage = self.stage_of(who);
        if u64::from(stage) < self.number("guild_from_stage", 1) {
            return Err(Refusal::NotUnlocked {});
        }
        let mut new = self.calling(who.id).cloned().unwrap_or_default();
        let before = new.main.replace(guild);
        if before == Some(guild) {
            return Err(Refusal::Invalid {});
        }
        if new.side == Some(guild) {
            new.side = before;
        }
        let price = if before.is_some() && stage > 1 { rules.change_cost.clone() } else { vec![] };
        self.change_calling(who, new, &price)?;
        self.spread(who, guild);
        self.events.push((Audience::Team { team: who.team }, Event::GuildChosen { player: who.id, guild }));
        Ok(())
    }

    pub(crate) fn guild_act(&mut self, who: Who, act: &GuildAct) -> Result<(), Refusal> {
        match *act {
            GuildAct::Side { guild } => self.choose_side(who, guild),
            GuildAct::Work { guild, rank, pick } => self.make_work(who, guild, rank, pick),
            GuildAct::LendHand { machine } => self.lend_hand(who, machine),
        }
    }

    /// A player alone in their team has one from the start, so that nothing is closed to them.
    fn choose_side(&mut self, who: Who, guild: Option<Guild>) -> Result<(), Refusal> {
        let content = Arc::clone(&self.content);
        let mut new = self.calling(who.id).cloned().ok_or(Refusal::NotPossibleHere {})?;
        if new.side == guild || guild.is_some() && guild == new.main {
            return Err(Refusal::Invalid {});
        }
        let stage = self.stage_of(who);
        let alone = self.players.all().filter(|(_, p)| p.team == who.team).count() == 1;
        if guild.is_some() && !alone && u64::from(stage) < self.number("guild_side_from_stage", 3) {
            return Err(Refusal::NotUnlocked {});
        }
        let mut price = vec![];
        if let Some(guild) = guild {
            let rules = content.guild(guild).ok_or(Refusal::NotPossibleHere {})?;
            // Whoever lets one go and takes another has changed over too.
            if stage > 1 && new.sided {
                price = rules.change_cost.clone();
            }
            new.sided = true;
        }
        new.side = guild;
        self.change_calling(who, new, &price)?;
        if let Some(guild) = guild {
            self.spread(who, guild);
        }
        self.events.push((Audience::Team { team: who.team }, Event::SideChosen { player: who.id, guild }));
        Ok(())
    }

    /// At home, as everything that a player makes of themselves.
    fn make_work(&mut self, who: Who, guild: Guild, rank: u8, pick: u8) -> Result<(), Refusal> {
        let content = Arc::clone(&self.content);
        let work = content.guild(guild).and_then(|g| g.work(rank, pick)).ok_or(Refusal::NoSuchThing {})?;
        let mut new = self.calling(who.id).cloned().ok_or(Refusal::NotPossibleHere {})?;
        let most = match () {
            () if new.main == Some(guild) => u8::MAX,
            () if new.side == Some(guild) => self.side_rank(),
            () => return Err(Refusal::NotPossibleHere {}),
        };
        if rank > most || self.stage_of(who) < u32::from(rank) {
            return Err(Refusal::NotUnlocked {});
        }
        if !self.stands_on_land_of(who.id, who.team) || new.marks(guild).rank() + 1 < rank {
            return Err(Refusal::NotPossibleHere {});
        }
        let made = new.worked(guild).is_some_and(|w| w.has(rank, pick));
        if new.marks(guild).pick(rank) == Some(pick) || !new.use_work(guild, rank, pick) {
            return Err(Refusal::Invalid {});
        }
        let price = if made { vec![] } else { work.price.clone() };
        self.change_calling(who, new, &price)?;
        self.spread(who, guild);
        let news = Event::WorkMade { player: who.id, guild, rank, pick, new: !made };
        self.events.push((Audience::Team { team: who.team }, news));
        Ok(())
    }

    /// What this player has in use in that guild now holds for all that they have built or tuned as a member.
    fn spread(&mut self, who: Who, guild: Guild) {
        let Some(craft) = self.crafts(who.id).find(|c| c.guild == guild).filter(|c| c.marks.rank() > 0) else { return };
        let sites: Vec<SiteId> = self.sites_of(who.team).collect();
        for site in sites {
            let change = SiteChange::Learnt { maker: who.id, craft };
            // Refused where every machine of theirs has it already.
            if self.factory.has_craft_of(site, who.id, guild)
                && self.factory.check(&self.content, site, &change).is_ok()
            {
                self.change(site, change);
            }
        }
        if guild == (Guild::Carters {}) {
            let theirs = |m: &Option<(PlayerId, Marks)>| m.filter(|m| m.0 == who.id);
            let all: Vec<_> = self.guilds.roomy.iter().filter_map(|(e, m)| Some((*e, theirs(m)?.1))).collect();
            for (id, had) in all {
                self.guilds.roomy.insert(id, Some((who.id, craft.marks.over(had))));
                self.widen(id);
            }
        }
    }

    /// After a command that was carried out: a machine that a player has built or tuned takes on their craft, if it is one
    /// of its machines. Otherwise it keeps what it carries, and so it does when that is better work, by whomever.
    pub(crate) fn mark_craft(&mut self, player: PlayerId, command: &PlayerCommand, built: EntityId) {
        let entity = match *command {
            PlayerCommand::Place { kind: BuildKind::Machine { .. }, .. } => built,
            // Whoever strikes the last blow has built it.
            PlayerCommand::Raise { outline } => outline,
            PlayerCommand::SetRecipe { entity, .. }
            | PlayerCommand::SetRecipeSpilling { entity, .. }
            | PlayerCommand::SetSpeed { entity, .. }
            | PlayerCommand::Upgrade { entity } => entity,
            PlayerCommand::PlacePart { machine, .. }
            | PlayerCommand::SetPart { machine, .. }
            | PlayerCommand::Refine { machine, .. } => machine,
            _ => return,
        };
        let Some(id) = self.machine_kind(entity) else { return };
        let Some(site) = self.building.get(entity).map(|b| b.site) else { return };
        let ours = |c: &Craft| self.content.guild(c.guild).is_some_and(|g| g.has_machine(id));
        let Some(mut craft) = self.crafts(player).find(ours) else { return };
        if let Some((had, maker)) = self.factory.craft(entity) {
            let every = self.content.guild(craft.guild).is_some_and(|g| g.every_machine);
            if (maker, had.guild) == (Some(player), craft.guild) {
                craft.marks = craft.marks.over(had.marks);
            } else if had.marks.rank() > craft.marks.rank() || every && had.guild != craft.guild {
                return;
            }
            if (had, maker) == (craft, Some(player)) {
                return;
            }
        }
        self.change(site, SiteChange::Craft { entity, craft: Some(craft), maker: Some(player) });
    }

    /// A cart or horse that has just been built: a carter's has more room.
    pub(crate) fn mark_vehicle(&mut self, player: PlayerId, id: EntityId) {
        let Some(craft) = self.crafts(player).find(|c| c.guild == Guild::Carters {}) else { return };
        self.guilds.roomy.insert(id, Some((player, craft.marks)));
        self.widen(id);
    }

    /// Gives a carter's vehicle its room, by today's numbers.
    fn widen(&mut self, id: EntityId) -> bool {
        let Some(rules) = self.content.guild(Guild::Carters {}) else { return false };
        let marks = self.guilds.roomy.get(&id).copied().flatten().map_or(Marks::default(), |m| m.1);
        let slots = |kind| rules.room(marks, self.content.transport(kind).map_or(0, |t| t.slots));
        if let Some(kind) = self.animals.get(id).map(|m| m.kind) {
            self.animals.widen(id, slots(kind));
        } else if let Some(kind) = self.carts.get(id).map(|c| c.kind) {
            self.carts.widen(id, slots(kind));
        } else {
            return false;
        }
        true
    }

    /// Whether somebody could lend this machine a hand: it works, and it is of one of their crafts.
    fn is_theirs_to_drive(&self, player: PlayerId, machine: EntityId) -> bool {
        let Some(id) = self.machine_kind(machine).filter(|_| self.factory.aid(machine).is_some()) else { return false };
        let farm = self.content.machine(id).is_some_and(|m| m.farm);
        self.crafts(player).any(|c| self.content.guild(c.guild).is_some_and(|g| g.has_machine(id)))
            || self.able(player, Ability::AnyCraft)
            || farm && self.able(player, Ability::FarmHand)
    }

    /// The nearest machine within reach that this player can lend a hand and that nobody does.
    pub(crate) fn machine_at_hand(&self, who: Who) -> Option<EntityId> {
        let far = self.arm(who.id, HAND_REACH_MM) as i32;
        let area = Box3 { low: who.pos.plus(Pos::new(-far, -far, -far)), high: who.pos.plus(Pos::new(far, far, far)) };
        let near = self.building.blocks_near(&area).filter_map(|e| {
            let ours = self.building.get(e).is_some_and(|b| b.team == who.team) && !self.guilds.driven.contains_key(&e);
            let far = self
                .building
                .distance(&self.content, e, who.pos)
                .filter(|far| *far <= self.arm(who.id, HAND_REACH_MM))?;
            (ours && self.is_theirs_to_drive(who.id, e)).then_some((far, e))
        });
        near.min().map(|(_, e)| e)
    }

    /// Beside a machine of the own craft: it works faster for a while, and then the hands rest.
    pub(crate) fn lend_hand(&mut self, who: Who, machine: EntityId) -> Result<(), Refusal> {
        let site = self.own(who, machine, HAND_REACH_MM)?;
        if !self.is_theirs_to_drive(who.id, machine) {
            return Err(Refusal::NotPossibleHere {});
        }
        if self.hands_rest_until(who.id) > self.step || self.guilds.driven.contains_key(&machine) {
            return Err(Refusal::Busy {});
        }
        let knack = self.knack(who.id);
        let percent = self.number("lend_hand_pct", 25) * u64::from(knack.drive_pct) / 100;
        let percent = percent.clamp(1, Aid::MOST.into()) as u8;
        let seconds = (self.number("lend_hand_seconds", 60) * u64::from(knack.stay_pct) / 100).clamp(1, 3600);
        let mut helped = vec![machine];
        if let Some(space) = self.building.solid(machine).filter(|_| self.able(who.id, Ability::WideDrive)) {
            let far = self.number("lend_hand_wide_mm", 8000).min(50_000) as i32;
            let area = Box3 {
                low: space.low.plus(Pos::new(-far, -far, -far)),
                high: space.high.plus(Pos::new(far, far, far)),
            };
            helped.extend(self.building.blocks_near(&area).filter(|e| {
                let same = self.building.get(*e).is_some_and(|b| (b.team, b.site) == (who.team, site));
                let free = *e != machine && !self.guilds.driven.contains_key(e);
                same && free && self.is_theirs_to_drive(who.id, *e)
            }));
        }
        let until = self.step + seconds * STEPS_PER_SECOND;
        for entity in helped {
            self.guilds.driven.insert(entity, (percent, until));
            self.look_again_at(entity);
            let Some(pos) = self.place_of(entity) else { continue };
            let news = Event::HandLent { by: who.id, entity, percent, seconds: seconds as u16 };
            self.events.push((Audience::Place { pos }, news));
        }
        let rest = self.number("lend_hand_rest_s", 90).min(3600);
        self.guilds.tired.insert(who.id, until + rest * STEPS_PER_SECOND);
        Ok(())
    }

    pub(crate) fn place_of(&self, entity: EntityId) -> Option<Pos> {
        match self.building.get(entity)?.shape {
            Shape::Block { pos, .. } => Some(pos),
            _ => None,
        }
    }

    /// Sets how far a machine is refined, in all lines at once. Steps more take goods, steps less give nothing back.
    pub(crate) fn refine(&mut self, who: Who, machine: EntityId, lines: Lines) -> Result<(), Refusal> {
        let site = self.own(who, machine, HAND_REACH_MM)?;
        let id = self.machine_kind(machine).ok_or(Refusal::NotPossibleHere {})?;
        let change = SiteChange::Refine { entity: machine, lines };
        self.factory.check(&self.content, site, &change)?;
        let tier = self.factory.view(&self.content, machine).map_or(0, |v| v.tier);
        let extra = if self.able(who.id, Ability::ExtraPoint) { EXTRA_POINTS } else { 0 };
        let had = self.factory.lines(machine);
        // Whoever has less room may still take steps out of what better hands have done.
        if lines.points() > (self.content.refine_points(id, tier) + extra).max(had.points().saturating_sub(1)) {
            return Err(Refusal::NotUnlocked {});
        }
        let price = self.content.refine_cost(id, tier, had, lines, self.knack(who.id).refine_pct);
        // What the steps taken out were worth comes back in part. Nobody knows in which tier they were put in, so they count
        // as those of the first: goods of a later age never come out of a machine that was refined with earlier ones.
        let back = if self.able(who.id, Ability::Salvage) {
            let pct = self.number_of(who.id, "skill_salvage_pct", 0).min(100);
            let worth = self.content.refine_cost(id, 0, lines, had, 100);
            worth
                .into_iter()
                .map(|(item, n)| (item, (u64::from(n) * pct / 100) as u32))
                .filter(|(_, n)| *n > 0)
                .collect()
        } else {
            Amounts::new()
        };
        let stacks: Vec<Stack> = back.iter().map(|(item, amount)| Stack { item: *item, amount: *amount }).collect();
        let bag = self.bag_with(who, |bag| {
            bag.take(&price)?;
            bag.add(&self.content, &stacks)
        })?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.spent, &price);
        self.count(|b| &mut b.refunded, &back);
        self.got(who, &stacks);
        self.change(site, change);
        Ok(())
    }

    /// How many places the bag has with these trades, skills and guilds.
    pub(crate) fn bag_slots(&self, player: PlayerId, trades: &[Trade], skills: &[u8], calling: &Calling) -> u16 {
        let trades = trades.iter().filter_map(|t| self.content.trade(*t));
        let skills = skills.iter().filter_map(|n| Some(self.content.skill(*n)?.knack(|| self.grade(player, *n))));
        let all = trades.chain(skills).chain(self.gifts_of(calling).map(|g| &g.knack));
        let pct = all.fold(100, |all, k| all * k.bag_pct / 100);
        (u32::from(ff_players::BAG_SLOTS) * pct / 100) as u16
    }

    /// After loading: everybody with a calling is a player, their calling is one that can be, every roomy vehicle stands,
    /// and nobody lends more than there is to lend.
    pub(crate) fn guilds_fit(&mut self) -> bool {
        let latest = self.step + 2 * 3600 * STEPS_PER_SECOND;
        let g = &self.guilds;
        let known = g.callings.iter().all(|(p, c)| {
            let works = c.works.iter().all(|w| self.content.guild(w.guild).is_some());
            self.players.get(*p).is_some() && c.is_possible() && works
        });
        let driven = g.driven.values().all(|(pct, until)| *pct <= Aid::MOST && *until <= latest);
        let tired = g.tired.iter().all(|(p, until)| self.players.get(*p).is_some() && *until <= latest);
        let made = g.roomy.values().flatten().all(|(p, _)| self.players.get(*p).is_some());
        let roomy: Vec<EntityId> = g.roomy.keys().copied().collect();
        known && driven && tired && made && roomy.into_iter().all(|id| self.widen(id))
    }
}
