//! Flasks and bombs of the team's own recipes, the vats that mix them, and the clouds they leave. Package D of
//! docs/plan/GEAR.md.
//!
//! A mix is a list of components in the order of the sockets of the pattern `flask`. What it does is what
//! `Content::sum` makes of them, as for any gear: the acts of the moments `burst` and `hit` happen to everybody in the
//! cloud, again after each rest, and three words say what kind of cloud it is: `smoky` hides, `ringing` with `hollow`
//! draws guards, `muffled` makes no sound.

use super::World;
use crate::arrows::{along, UP_MM};
use crate::commands::{Who, HAND_REACH_MM};
use crate::Piece;
use ff_api::{
    Audience, BrewAct, BrewSign, BuildKind, EntityId, Event, GearSign, Ground, Mix, PlayerId, Refusal, SiteChange,
    SiteId, TeamId, MOST_MIX, MOST_RECIPES,
};
use ff_base::{wire_struct, Pos, STEPS_PER_SECOND, TICKS_PER_SECOND};
use ff_building::Shape;
use ff_combat::{burst, maths, Fighter, Reach, Spell, FREE, GALE};
use ff_content::{Ability, Act, Amounts, Content, Does, ItemId, Stat, Sum, When, Works, Worn, MOST_SOCKETS};
use std::collections::BTreeMap;

/// The goods of an empty flask, and the pattern of a filled one.
const FLASK: &str = "flask";
const VAT: &str = "blending_vat";
/// Kinds of flask that one player carries, as of any other piece.
const MOST_KINDS: usize = crate::gear::MOST_OF_A_KIND;
/// Flasks that one player has lying in wait; a further one takes the place of the oldest.
const MOST_LAID: usize = 3;
/// Flasks that fly, lie or have burst at one time.
const MOST_CLOUDS: usize = 64;
const LONGEST_NAME: usize = 64;
/// A flask that meets nothing bursts after so many seconds.
const MOST_FLIGHT_S: u64 = 6;
/// A cloud reaches so far above and below where it burst.
const HIGH_MM: u32 = 3000;

const FLYING: u8 = 0;
const LAID: u8 = 1;
const BURST: u8 = 2;
/// Of `Cloud::kind`.
const HIDES: u8 = 1;
const CALLS: u8 = 2;

wire_struct! {
    pub struct Recipe { pub name: String, pub mix: Mix }
}

wire_struct! {
    #[derive(Default)]
    pub struct Vat {
        /// The page of the team's book that it mixes.
        pub page: Option<u8>,
        /// What it holds, and how many flasks of it.
        pub mix: Mix,
        pub made: u16,
    }
}

wire_struct! {
    /// A flask that flies or lies in wait, or the cloud it has left.
    pub struct Cloud {
        pub by: PlayerId,
        pub team: TeamId,
        pub mix: Mix,
        pub at: Pos,
        /// In millimetres a second. Only while it flies.
        pub speed: Pos,
        /// 0 flies, 1 lies in wait, 2 has burst.
        pub state: u8,
        pub until: u64,
        /// The step at which it burst, and how far the cloud reaches.
        pub born: u64,
        pub radius: u32,
        /// Bit 0: nobody sees into it. Bit 1: it draws guards.
        pub kind: u8,
        /// Whom it has met, and how much damage it has done to each.
        pub met: Vec<(PlayerId, u32)>,
    }
}

wire_struct! {
    #[derive(Default)]
    pub struct Brews {
        pub books: BTreeMap<TeamId, BTreeMap<u8, Recipe>>,
        pub vats: BTreeMap<EntityId, Vat>,
        pub clouds: Vec<Cloud>,
        /// Until when somebody can't throw or lay again.
        pub rests: BTreeMap<PlayerId, u64>,
    }
}

fn works(mix: &Mix) -> Works {
    let mut new = Works::default();
    new.parts.iter_mut().zip(&mix.parts).for_each(|(to, from)| *to = *from);
    new
}

/// The mix of a filled flask: its sockets without the empty ones at the end.
fn mix_of(piece: &Piece) -> Mix {
    let long = piece.works.parts.iter().rposition(|n| *n > 0).map_or(0, |n| n + 1);
    Mix { parts: piece.works.parts[..long].to_vec() }
}

/// What a mix comes to.
fn sum_of(content: &Content, mix: &Mix) -> Option<Sum> {
    let item = content.find_item(FLASK)?;
    Some(content.sum(&[Worn { item, base: vec![], works: works(mix) }], 0))
}

fn has(content: &Content, sum: &Sum, word: &str) -> bool {
    content.gear.traits.iter().position(|t| t.id == word).is_some_and(|n| sum.traits[n] > 0)
}

/// A number of the flask in percent of the usual one.
fn scaled(sum: &Sum, stat: Stat, usual: u64) -> u64 {
    let more = i64::from(sum.stats[stat as usize]) + sum.each.first().map_or(0, |e| i64::from(e[stat as usize]));
    usual * (100 + more).max(10) as u64 / 100
}

impl World {
    pub fn brews(&self) -> &Brews {
        &self.brews
    }

    /// How a cloud is drawn: 0 smoke, 1 tar, 2 fire, 3 a powder burst, 4 frost, 5 the noise decoy.
    pub fn cloud_look(&self, cloud: &Cloud) -> u8 {
        let Some(sum) = sum_of(&self.content, &cloud.mix) else { return 0 };
        let is = |word| has(&self.content, &sum, word);
        match () {
            _ if is("hot") => 2,
            _ if is("cold") => 4,
            _ if is("ringing") && is("hollow") => 5,
            _ if is("smoky") => 0,
            _ if is("sticky") => 1,
            _ if is("sparking") => 3,
            _ => 0,
        }
    }

    pub(super) fn brew_act(&mut self, who: Who, act: &BrewAct) -> Result<(), Refusal> {
        match act {
            BrewAct::Write { page, name, mix } => self.write_recipe(who, *page, name, mix.as_ref()),
            BrewAct::Set { vat, page } => self.set_vat(who, *vat, *page),
            BrewAct::Fill { vat, amount } => self.fill_flasks(who, *vat, *amount),
            BrewAct::Throw { piece, yaw, pitch } => self.throw_flask(who, *piece, *yaw, *pitch),
            BrewAct::Lay { piece } => self.lay_flask(who, *piece),
        }
    }

    fn write_recipe(&mut self, who: Who, page: u8, name: &str, mix: Option<&Mix>) -> Result<(), Refusal> {
        if page >= MOST_RECIPES {
            return Err(Refusal::Invalid {});
        }
        let Some(mix) = mix else {
            let book = self.brews.books.get_mut(&who.team).ok_or(Refusal::NoSuchThing {})?;
            book.remove(&page).ok_or(Refusal::NoSuchThing {})?;
            if book.is_empty() {
                self.brews.books.remove(&who.team);
            }
            return Ok(());
        };
        if name.is_empty() || name.len() > LONGEST_NAME || name.chars().any(char::is_control) {
            return Err(Refusal::Invalid {});
        }
        let item = self.content.find_item(FLASK).ok_or(Refusal::NotPossibleHere {})?;
        if mix.parts.len() > MOST_MIX {
            return Err(Refusal::Invalid {});
        }
        self.chosen(who, item, &mix.parts)?;
        let pattern = self.content.gear.pattern(item).ok_or(Refusal::NotPossibleHere {})?;
        let filled = |takes: &str| {
            let at = pattern.sockets.iter().position(|s| s.takes == takes);
            at.is_some_and(|n| mix.parts.get(n).is_some_and(|p| *p > 0))
        };
        if !["brew", "fuse", "vessel"].into_iter().all(filled) {
            return Err(Refusal::Invalid {});
        }
        let recipe = Recipe { name: name.to_string(), mix: mix.clone() };
        self.brews.books.entry(who.team).or_default().insert(page, recipe);
        Ok(())
    }

    fn own_vat(&self, who: Who, entity: EntityId) -> Result<(), Refusal> {
        self.own(who, entity, HAND_REACH_MM)?;
        let built = self.building.get(entity).ok_or(Refusal::NoSuchThing {})?;
        let vat = self.content.find_machine(VAT).ok_or(Refusal::NotPossibleHere {})?;
        if !matches!(built.shape, Shape::Block { kind: BuildKind::Machine { id }, .. } if id == vat) {
            return Err(Refusal::NotPossibleHere {});
        }
        Ok(())
    }

    fn set_vat(&mut self, who: Who, entity: EntityId, page: Option<u8>) -> Result<(), Refusal> {
        self.own_vat(who, entity)?;
        let mut vat = self.brews.vats.get(&entity).cloned().unwrap_or_default();
        if let Some(page) = page {
            let recipe = self.brews.books.get(&who.team).and_then(|b| b.get(&page)).ok_or(Refusal::NoSuchThing {})?;
            // nothing is poured away: what it holds has to be filled off first
            if vat.made > 0 && vat.mix != recipe.mix {
                return Err(Refusal::Busy {});
            }
            vat.mix = recipe.mix.clone();
        }
        vat.page = page;
        if vat.page.is_none() && vat.made == 0 {
            self.brews.vats.remove(&entity);
        } else {
            self.brews.vats.insert(entity, vat);
        }
        Ok(())
    }

    fn fill_flasks(&mut self, who: Who, entity: EntityId, amount: u16) -> Result<(), Refusal> {
        self.own_vat(who, entity)?;
        let vat = self.brews.vats.get(&entity).ok_or(Refusal::NoSuchThing {})?;
        if amount == 0 || amount > vat.made {
            return Err(Refusal::Invalid {});
        }
        let mut all = self.pieces(who.id).to_vec();
        self.add_flasks(&mut all, who.team, &vat.mix, amount)?;
        self.fights.pieces.insert(who.id, all);
        self.tag_pieces(who.id);
        if let Some(vat) = self.brews.vats.get_mut(&entity) {
            vat.made -= amount;
            if vat.made == 0 && vat.page.is_none() {
                self.brews.vats.remove(&entity);
            }
        }
        Ok(())
    }

    /// So many flasks of this mix on top of `all` that somebody owns, if they can carry them.
    fn add_flasks(&self, all: &mut Vec<Piece>, team: TeamId, mix: &Mix, amount: u16) -> Result<(), Refusal> {
        let item = self.content.find_item(FLASK).ok_or(Refusal::NotPossibleHere {})?;
        let mix = works(mix);
        let most = self.number("brew_flask_most", 12).min(500) as u16;
        let same = all.iter().position(|p| p.item == item && p.works.parts == mix.parts);
        let held = same.map_or(0, |n| all[n].left);
        let kinds = all.iter().filter(|p| p.item == item).count();
        if held.saturating_add(amount) > most || (same.is_none() && kinds >= MOST_KINDS) {
            return Err(Refusal::NoRoom {});
        }
        match same {
            Some(n) => all[n].left += amount,
            None => all.push(Piece { item, maker: team, left: amount, parts: 0, works: mix }),
        }
        Ok(())
    }

    /// The pieces of this player with the filled flasks of every vat that is taken down. Like all else that is inside,
    /// all of them have to find room. `None`: there are none.
    pub(crate) fn flasks_back(
        &self,
        who: Who,
        gone: impl Iterator<Item = EntityId>,
    ) -> Result<Option<Vec<Piece>>, Refusal> {
        let mut all = None;
        for vat in gone.filter_map(|e| self.brews.vats.get(&e)).filter(|v| v.made > 0) {
            let all = all.get_or_insert_with(|| self.pieces(who.id).to_vec());
            self.add_flasks(all, who.team, &vat.mix, vat.made)?;
        }
        Ok(all)
    }

    /// Hands over what `flasks_back` has found room for.
    pub(crate) fn take_flasks_back(&mut self, who: Who, pieces: Option<Vec<Piece>>) {
        if let Some(pieces) = pieces {
            self.fights.pieces.insert(who.id, pieces);
            self.tag_pieces(who.id);
        }
    }

    /// Where among the pieces of this player the flask with this tag is, if they are free to use it now.
    fn ready_flask(&self, who: Who, tag: u16) -> Result<usize, Refusal> {
        let n = self.fights.tagged(who.id, tag).ok_or(Refusal::NoSuchThing {})?;
        if Some(self.pieces(who.id)[n].item) != self.content.find_item(FLASK) {
            return Err(Refusal::Invalid {});
        }
        let free = self.fights.fighter(who.id).is_none_or(|f| f.alive && (f.bare || f.phase == FREE));
        let rests = self.brews.rests.get(&who.id).is_some_and(|until| *until > self.step);
        if self.fights.has_fallen(who.id) || self.animals.carries(who.id) || !free || rests {
            return Err(Refusal::Busy {});
        }
        if self.brews.clouds.len() >= MOST_CLOUDS {
            return Err(Refusal::NoRoom {});
        }
        Ok(n)
    }

    /// One flask fewer, and a short rest before the next.
    fn spend_flask(&mut self, id: PlayerId, n: usize) {
        if let Some(all) = self.fights.pieces.get_mut(&id) {
            all[n].left = all[n].left.saturating_sub(1);
            if all[n].left == 0 {
                all.remove(n);
            }
            if all.is_empty() {
                self.fights.pieces.remove(&id);
            }
        }
        let rest = self.number_of(id, "brew_throw_rest_ms", 1500) * STEPS_PER_SECOND / 1000;
        self.brews.rests.insert(id, self.step + rest);
    }

    fn new_cloud(&self, who: Who, piece: &Piece, at: Pos) -> Cloud {
        Cloud {
            by: who.id,
            team: who.team,
            mix: mix_of(piece),
            at,
            speed: Pos::default(),
            state: FLYING,
            until: 0,
            born: 0,
            radius: 0,
            kind: 0,
            met: vec![],
        }
    }

    fn throw_flask(&mut self, who: Who, tag: u16, yaw: i32, pitch: i32) -> Result<(), Refusal> {
        let n = self.ready_flask(who, tag)?;
        let piece = self.pieces(who.id)[n];
        let body = self.body_of(who.id).ok_or(Refusal::NotInGame {})?;
        let (_, fighter) = self.meet(who.id).ok_or(Refusal::NotInGame {})?;
        let sum = sum_of(&self.content, &mix_of(&piece)).ok_or(Refusal::NotPossibleHere {})?;
        let speed = scaled(&sum, Stat::Throw, self.own_length(who.id, "brew_throw_mm_s", 13_000)) as i64;
        let shoulder = body.pos.plus(Pos::new(0, self.arm(who.id, UP_MM), 0));
        let mut cloud = self.new_cloud(who, &piece, shoulder);
        cloud.speed = self.sent(&fighter, yaw.into(), pitch.into(), speed);
        cloud.until = self.step + MOST_FLIGHT_S * STEPS_PER_SECOND;
        self.spend_flask(who.id, n);
        self.brews.clouds.push(cloud);
        self.gear_sign(None, who.id, GearSign::Brew { sign: BrewSign::Thrown { to: shoulder } });
        self.happens(who.id, When::Throw, None, 0);
        Ok(())
    }

    fn lay_flask(&mut self, who: Who, tag: u16) -> Result<(), Refusal> {
        if !self.able(who.id, Ability::LongFuse) {
            return Err(Refusal::NotUnlocked {});
        }
        let n = self.ready_flask(who, tag)?;
        let piece = self.pieces(who.id)[n];
        let at = self.body_of(who.id).ok_or(Refusal::NotInGame {})?.pos;
        let mut cloud = self.new_cloud(who, &piece, at);
        cloud.state = LAID;
        cloud.until = self.step + self.number("brew_lie_s", 600).min(3600) * STEPS_PER_SECOND;
        self.spend_flask(who.id, n);
        let own = |c: &Cloud| c.state == LAID && c.by == who.id;
        if self.brews.clouds.iter().filter(|c| own(c)).count() >= MOST_LAID {
            if let Some(oldest) = self.brews.clouds.iter().position(own) {
                self.brews.clouds.remove(oldest);
            }
        }
        self.brews.clouds.push(cloud);
        Ok(())
    }

    /// Every step, after the fights: flasks fly, wait and burst, and clouds act.
    pub(super) fn brew_step(&mut self) {
        let step = self.step;
        self.brews.rests.retain(|_, until| *until > step);
        for mut cloud in std::mem::take(&mut self.brews.clouds) {
            // nothing of somebody who is no longer in this world goes on
            if self.body_of(cloud.by).is_none() {
                continue;
            }
            let goes_on = match cloud.state {
                FLYING => {
                    self.flask_flies(&mut cloud);
                    true
                }
                LAID => self.flask_waits(&mut cloud),
                _ => {
                    let goes_on = step < cloud.until;
                    if goes_on {
                        self.cloud_acts(&mut cloud);
                    }
                    goes_on
                }
            };
            if goes_on {
                self.brews.clouds.push(cloud);
            }
        }
    }

    fn flask_flies(&mut self, cloud: &mut Cloud) {
        if cloud.speed != Pos::default() {
            let steps = STEPS_PER_SECOND as i32;
            cloud.speed.y -= self.arm(cloud.by, self.fights.rules.bow.drop_mm_s2 as i32) / steps;
            let s = cloud.speed;
            let to = cloud.at.plus(Pos::new(s.x / steps, s.y / steps, s.z / steps));
            let met = match self.first_met(cloud.by, cloud.at, to).0 {
                // a hand's breadth short of it, so that what bursts is not inside the wall
                Some(part) => Some(along(cloud.at, to, (part - (1 << 17)).max(0))),
                None => (to.y <= self.map.height(to.x, to.z)).then_some(to),
            };
            match met {
                Some(at) => {
                    let sum = sum_of(&self.content, &cloud.mix);
                    let fuse = self.number("brew_fuse_ms", 600) * STEPS_PER_SECOND / 1000;
                    cloud.until = self.step + sum.map_or(fuse, |s| scaled(&s, Stat::Fuse, fuse));
                    (cloud.at, cloud.speed) = (at, Pos::default());
                }
                None => cloud.at = to,
            }
        }
        if self.step >= cloud.until {
            self.flask_bursts(cloud);
        }
    }

    /// A laid flask: false once it has lain its time. Whoever crouches gets past it.
    fn flask_waits(&mut self, cloud: &mut Cloud) -> bool {
        if self.step >= cloud.until {
            return false;
        }
        if !self.step.is_multiple_of(6) {
            return true;
        }
        let far = self.own_length(cloud.by, "brew_trip_mm", 1500);
        let trips = self.targets(cloud.by).into_iter().any(|(who, pos)| {
            pos.within(cloud.at, far)
                && self.takes_life(cloud.by, who)
                && !self.players.get(who).is_some_and(|p| p.input.crouch)
        });
        if trips {
            self.flask_bursts(cloud);
        }
        true
    }

    fn flask_bursts(&mut self, cloud: &mut Cloud) {
        let Some(sum) = sum_of(&self.content, &cloud.mix) else {
            cloud.until = self.step;
            cloud.state = BURST;
            return;
        };
        let lasting = self.number("brew_lasting_s", 8).min(600) * STEPS_PER_SECOND;
        cloud.state = BURST;
        cloud.speed = Pos::default();
        cloud.born = self.step;
        cloud.until = self.step + scaled(&sum, Stat::Lasting, lasting);
        cloud.radius =
            scaled(&sum, Stat::Radius, self.own_length(cloud.by, "brew_radius_mm", 3000)).min(self.far(20_000)) as u32;
        let is = |word| has(&self.content, &sum, word);
        cloud.kind = u8::from(is("smoky")) * HIDES + u8::from(is("ringing") && is("hollow")) * CALLS;
        if !is("muffled") {
            let heard = scaled(&sum, Stat::Loud, self.length("brew_heard_mm", 12_000));
            self.alert(cloud.at, cloud.at, heard, 2, false);
        }
        let base = cloud.mix.parts.first().copied().unwrap_or(0);
        let sign = BrewSign::Burst { base, radius_cm: (cloud.radius / 10) as u16 };
        let event = Event::Gear { by: cloud.by, pos: cloud.at, sign: GearSign::Brew { sign } };
        self.events.push((Audience::Place { pos: cloud.at }, event));
        self.happens(cloud.by, When::Burst, None, 0);
        self.cloud_acts(cloud);
    }

    fn cloud_acts(&mut self, cloud: &mut Cloud) {
        let age = self.step - cloud.born;
        if cloud.kind & CALLS != 0 && age.is_multiple_of(STEPS_PER_SECOND) {
            let far = self.length("brew_decoy_mm", 20_000);
            let most = self.number("brew_decoy_guards", 4) as usize;
            self.alert(cloud.at, cloud.at, far, most, false);
        }
        // each act comes again after its rest, so most steps have nothing to do
        if !age.is_multiple_of(STEPS_PER_SECOND) {
            return;
        }
        let Some(sum) = sum_of(&self.content, &cloud.mix) else { return };
        let due: Vec<Act> = sum
            .acts
            .iter()
            .map(|(_, a)| *a)
            .filter(|a| matches!(a.when, When::Burst | When::Hit))
            .filter(|a| (age / STEPS_PER_SECOND).is_multiple_of(u64::from(a.rest_s.max(1))))
            .collect();
        if due.is_empty() {
            return;
        }
        let power = scaled(&sum, Stat::Power, 100) as i64;
        let mut inside = self.targets(cloud.by);
        inside.extend(self.body_of(cloud.by).map(|b| (cloud.by, b.pos)));
        let sure = self.able(cloud.by, Ability::SureBrew);
        for (who, pos) in inside {
            let spared = sure && self.players.get(who).is_some_and(|p| p.team == cloud.team);
            if !spared
                && self.is_in(cloud, pos)
                && !self.walled(cloud.at.plus(Pos::new(0, self.far(1000), 0)), self.chest_of(who, pos))
            {
                self.cloud_meets(cloud, (who, pos), &due, power);
            }
        }
    }

    fn chest_of(&self, who: PlayerId, pos: Pos) -> Pos {
        pos.plus(Pos::new(0, self.arm(who, 1200), 0))
    }

    fn is_in(&self, cloud: &Cloud, pos: Pos) -> bool {
        pos.y.abs_diff(cloud.at.y) <= self.far(HIGH_MM)
            && Pos::new(pos.x, 0, pos.z).within(Pos::new(cloud.at.x, 0, cloud.at.z), cloud.radius.into())
    }

    /// What the due acts of a cloud do to somebody in it. Harm goes only where a blade of the thrower would take
    /// life, and one flask never takes more than `brew_most_harm_pct` of a whole life.
    fn cloud_meets(&mut self, cloud: &mut Cloud, (who, pos): (PlayerId, Pos), due: &[Act], power: i64) {
        let Some((place, mut struck)) = self.meet(who) else { return };
        let life = self.fights.rules.life;
        let full = life * self.number("brew_harm_pct", 25) as i64;
        let (mut harm, mut push, mut stagger, mut lasting) = (0i64, 0i64, 0i64, vec![]);
        // what helps goes to everybody in it; what hinders only to who has a part in the fight, and to the thrower
        let hinders = who == cloud.by || self.reach(cloud.by, who) != Reach::Nothing;
        let longer = |seconds: u32| (seconds * self.knack(cloud.by).brew_pct / 100).clamp(1, 600);
        for a in due {
            let amount = i64::from(a.amount) * power / 100;
            let bad = matches!(
                a.does,
                Does::Burn | Does::Push | Does::Stagger | Does::Drain | Does::Tire | Does::Chill | Does::Mark
            );
            if bad && !hinders {
                continue;
            }
            match a.does {
                Does::Burn => harm += full * amount / 100,
                Does::Push => push = push.max(amount * 10),
                Does::Stagger => stagger = stagger.max(amount.min(100)),
                Does::Drain | Does::Tire => struck.stamina = (struck.stamina - amount * 1000).max(0),
                Does::Breath | Does::Rally => struck.stamina = (struck.stamina + amount * 1000).min(100_000),
                Does::Chill | Does::Haste | Does::Guard | Does::Hush | Does::Mark | Does::Light | Does::Swing => {
                    lasting.push((a.does, amount.max(0) as u32, longer(a.seconds.min(600))));
                }
                // these are about a blow, a spring or a piece: a cloud has none of them
                Does::Edge | Does::Wind | Does::Unwind | Does::Shed | Does::Mend | Does::Fray => {}
            }
        }
        let done = cloud.met.iter().find(|(id, _)| *id == who).map(|(_, n)| i64::from(*n));
        let most = life * self.number("brew_most_harm_pct", 25) as i64;
        let damage = if self.takes_life(cloud.by, who) { harm.min(most - done.unwrap_or(0)).max(0) } else { 0 };
        if done.is_none() {
            cloud.met.push((who, 0));
            if who != cloud.by {
                self.practise(cloud.by, crate::skills::TINKERING, "skill_for_flask");
            }
        }
        if let Some(met) = cloud.met.iter_mut().find(|(id, _)| *id == who) {
            met.1 = met.1.saturating_add(damage as u32);
        }
        let mut caster = Fighter::new(&self.fights.rules, 0);
        caster.gear.weapon = GALE;
        // a cloud pushes and staggers as a spell does
        let spell = self.fights.rules.spell(&caster).map(|s| Spell { push_mm_s: push, chill_steps: stagger, ..*s });
        if let Some(spell) = spell.filter(|_| damage > 0 || push > 0 || stagger > 0) {
            // the world counts to the right, a fight to the left
            let away = maths::v(i64::from(cloud.at.x) - i64::from(pos.x), 0, i64::from(pos.z) - i64::from(cloud.at.z));
            let died = burst(&self.fights.rules, &mut struck, &spell, damage, away);
            self.blow_done((cloud.by, who, self.chest_of(who, pos)), (place, struck), (1, damage, died), None);
        } else if let Some((g, i)) = place {
            self.fights.groups[g].fight.fighters[i] = struck;
        }
        // guards and beasts carry nothing
        if self.players.get(who).is_none() || lasting.is_empty() {
            return;
        }
        for (does, amount, seconds) in lasting {
            // a mark is of the thrower's team and is only laid on others
            if does == Does::Mark {
                let theirs = self.players.get(who).is_some_and(|p| p.team != cloud.team);
                if theirs && self.lay_on(who, does, cloud.team.0.into(), seconds) {
                    self.show_marked(who, cloud.team);
                }
            } else {
                self.lay_on(who, does, amount, seconds);
            }
        }
    }

    /// Whether smoke hides somebody there: that of a flask or that of a grass fire.
    pub(crate) fn in_smoke(&self, pos: Pos) -> bool {
        self.in_fire_smoke(pos)
            || self.brews.clouds.iter().any(|c| c.state == BURST && c.kind & HIDES != 0 && self.is_in(c, pos))
    }

    /// After the factories: every vat that has what it needs makes one more flask. As with keepsakes, the sites take
    /// turns, each half a second away from the tick in which the players compare their copy.
    pub(crate) fn tick_vats(&mut self) {
        if self.brews.vats.is_empty() {
            return;
        }
        let (tick, content) = (self.tick(), std::sync::Arc::clone(&self.content));
        let every = self.number("brew_vat_every_s", 10).max(1) * TICKS_PER_SECOND;
        let holds = self.number("brew_vat_holds", 24).min(500) as u16;
        let turn = |site: SiteId| (tick + u64::from(site.0)) % every == TICKS_PER_SECOND / 2;
        let building = &self.building;
        self.brews.vats.retain(|entity, _| building.get(*entity).is_some());
        let due: Vec<(EntityId, SiteId)> = self
            .brews
            .vats
            .iter()
            .filter(|(_, vat)| vat.page.is_some() && vat.made < holds)
            .filter_map(|(entity, _)| Some((*entity, self.building.get(*entity)?.site)))
            .filter(|(_, site)| turn(*site))
            .collect();
        for (entity, site) in due {
            let team = self.building.get(entity).map(|b| b.team);
            let Some(mut vat) = self.brews.vats.get(&entity).cloned() else { continue };
            // a page that was written anew counts once the vat has run dry
            if vat.made == 0 {
                let book = team.and_then(|t| self.brews.books.get(&t));
                match vat.page.and_then(|p| book?.get(&p)) {
                    Some(recipe) => vat.mix = recipe.mix.clone(),
                    None => {
                        self.brews.vats.remove(&entity);
                        continue;
                    }
                }
            }
            let Some(cost) = vat_cost(&content, &vat.mix) else { continue };
            let Some(view) = self.factory.view(&content, entity) else { continue };
            let held = |item: ItemId| view.inside.iter().filter(|s| s.item == item).map(|s| s.amount).sum::<u32>();
            if cost.iter().all(|(item, n)| held(*item) >= *n) {
                for (item, amount) in &cost {
                    self.change(site, SiteChange::Take { entity, item: *item, amount: *amount });
                }
                self.count(|b| &mut b.used, &cost);
                vat.made += 1;
            }
            self.brews.vats.insert(entity, vat);
        }
    }

    /// A save holds only what this world can have.
    pub(crate) fn brews_fit(&self) -> bool {
        self.brews != Brews::default()
            && self.brews.clouds.len() <= MOST_CLOUDS
            && self.brews.clouds.iter().all(|c| {
                c.state <= BURST && c.kind <= HIDES + CALLS && c.mix.parts.len() <= MOST_SOCKETS && c.born <= self.step
            })
            && self.brews.books.values().all(|b| !b.is_empty() && b.keys().all(|page| *page < MOST_RECIPES))
    }
}

/// What one flask of this mix takes from a vat: the empty flask and what its components cost.
fn vat_cost(content: &Content, mix: &Mix) -> Option<Amounts> {
    let mut cost: Amounts = vec![(content.find_item(FLASK)?, 1)];
    for number in mix.parts.iter().filter(|n| **n > 0) {
        for (item, n) in &content.gear.component(*number)?.cost {
            match cost.iter_mut().find(|(i, _)| i == item) {
                Some((_, all)) => *all += n,
                None => cost.push((*item, *n)),
            }
        }
    }
    Some(cost)
}
