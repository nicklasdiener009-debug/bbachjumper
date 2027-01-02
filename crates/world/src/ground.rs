//! What each team knows of the ground: which veins it has found, how rich they are, and what the rods of its
//! prospectors have said. And the lodes: rich ore deep down that no map shows. See docs/plan/GROUND.md.

use crate::commands::Who;
use crate::skills::EXPLORING;
use crate::World;
use ff_api::{Audience, DepositId, Event, Ground, GroundAct, PlayerId, Reading, Refusal, SiteId, TeamId};
use ff_base::{wire_enum, wire_struct, Pos, Rng, STEPS_PER_SECOND};
use ff_content::{Ability, ItemId, Stat};
use ff_terrain::OrePlace;
use std::collections::{BTreeMap, BTreeSet};

/// Who stands this close to a vein sees how rich it is.
const STANDS_MM: u64 = 8000;
/// Whoever listens may shift their feet so far.
const STILL_MM: u64 = 1500;
/// So many readings a team keeps on its map; the oldest goes first.
pub const MOST_READINGS: usize = 40;
/// More lodes than any world has.
const MOST_LODES: usize = 500;
/// A second reading for the same this close to an older one takes its place.
const SAME_PLACE_MM: u64 = 25_000;
/// The rod never says it finer than this to each side.
const FINEST_MM: u64 = 3000;
/// No rod reaches further, whatever helps it.
const FARTHEST_MM: u64 = 4_000_000;
/// A lode lies so far from the middle of its site.
const LODE_MM: [i32; 2] = [60_000, 420_000];
/// And so far from every vein, and from every place.
const LODE_APART_MM: u64 = 60_000;
/// And so far from the edge of the land.
const LODE_EDGE_MM: i32 = 40_000;
/// The ground over a lode is this even, over the width of a mine head.
const LODE_EVEN_MM: u32 = 900;
const LODE_HALF_MM: i32 = 5000;

wire_enum! {
    /// What a reading was about.
    pub enum Under {
        1 Vein { vein: DepositId },
        2 Lode { lode: u16 },
    }
}

wire_struct! {
    pub struct Heard {
        pub reading: Reading,
        /// `None`: nothing answered.
        pub of: Option<Under>,
    }
}

wire_struct! {
    #[derive(Default)]
    pub struct TeamGround {
        /// The veins on its map, and whether it knows how rich they are.
        pub veins: BTreeMap<DepositId, bool>,
        /// The lodes it has found, by their place in the list.
        pub lodes: BTreeSet<u16>,
        /// The oldest first.
        pub heard: Vec<Heard>,
    }
}

wire_struct! {
    #[derive(Default)]
    pub struct Grounds {
        /// All lodes of this world. They are drawn once, so that a new version of the game never moves one.
        pub lodes: Vec<OrePlace>,
        pub teams: BTreeMap<TeamId, TeamGround>,
        /// What the rod of each player looks for.
        pub seeks: BTreeMap<PlayerId, ItemId>,
        /// Who listens right now: when the rod answers, and where they stand.
        pub listens: BTreeMap<PlayerId, (u64, Pos)>,
    }
}

/// Flat distance.
pub(crate) fn apart(a: Pos, b: Pos) -> u64 {
    Pos { y: a.y, ..b }.distance(a)
}

impl World {
    pub fn team_ground(&self, team: TeamId) -> Option<&TeamGround> {
        self.grounds.teams.get(&team)
    }

    pub fn lode(&self, number: u16) -> Option<&OrePlace> {
        self.grounds.lodes.get(usize::from(number))
    }

    pub fn seeks(&self, player: PlayerId) -> Option<ItemId> {
        self.grounds.seeks.get(&player).copied()
    }

    pub(crate) fn stop_listening(&mut self, player: PlayerId) {
        self.grounds.listens.remove(&player);
    }

    /// Until which step this player listens to their rod.
    pub fn listens(&self, player: PlayerId) -> Option<u64> {
        self.grounds.listens.get(&player).map(|(until, _)| *until)
    }

    /// The lodes that this team may dig, after all veins of the map.
    pub(crate) fn known_lodes(&self, team: TeamId) -> impl Iterator<Item = &OrePlace> {
        let known = self.grounds.teams.get(&team).into_iter().flat_map(|t| &t.lodes);
        known.filter_map(|n| self.grounds.lodes.get(usize::from(*n)))
    }

    /// The veins of the land, without what lies in the mines under it.
    pub(crate) fn on_the_land(&self, d: &OrePlace) -> bool {
        self.map.storey(d.pos) == 0
    }

    /// What a team knows when it begins: the veins of the site where it starts.
    pub(crate) fn begin_ground(&mut self, team: TeamId) {
        if self.grounds.teams.contains_key(&team) {
            return;
        }
        if self.grounds.lodes.is_empty() {
            self.grounds.lodes = self.draw_lodes();
        }
        let start = self.map.start(team);
        let home = self.map.site_at(start.x, start.z);
        let own = self.map.deposits().filter(|(_, d)| d.site == home && self.on_the_land(d));
        let veins = own.map(|(id, _)| (id, true)).collect();
        self.grounds.teams.insert(team, TeamGround { veins, ..TeamGround::default() });
    }

    /// For a save from before there was anything to find: every vein was on everybody's map, and stays there.
    pub(crate) fn know_all_ground(&mut self) {
        for team in self.players.all().map(|(_, p)| p.team).collect::<BTreeSet<_>>() {
            self.begin_ground(team);
            let all = self.map.deposits().filter(|(_, d)| self.on_the_land(d)).map(|(id, _)| (id, true)).collect();
            if let Some(ground) = self.grounds.teams.get_mut(&team) {
                ground.veins = all;
            }
        }
    }

    /// A few lodes around every site, on even dry ground away from everything else.
    fn draw_lodes(&self) -> Vec<OrePlace> {
        let each = self.number("lodes_per_site", 2).min(8);
        let mut lodes: Vec<OrePlace> = vec![];
        for site in (0..self.map.sites()).map(SiteId) {
            let Some(place) = self.map.site(site) else { continue };
            // What is dug anywhere in this region. Around a home only what every region has.
            let homely = self.map.site_at(place.x, place.z) == site && self.is_a_start(site);
            let mut ores: BTreeMap<_, u64> = BTreeMap::new();
            for (_, d) in self.map.deposits().filter(|(_, d)| self.on_the_land(d)) {
                let near = self.map.site(d.site).is_some_and(|s| s.region == place.region);
                let resource = self.content.resource(d.resource).filter(|r| near && (r.basic || !homely));
                if let Some(r) = resource.filter(|r| r.lode > 0) {
                    ores.insert(d.resource, r.lode.into());
                }
            }
            let all: u64 = ores.values().sum();
            if all == 0 {
                continue;
            }
            for n in 0..each {
                let mut rng = Rng::new(self.seed, &format!("lode {} {n}", site.0));
                let mut pick = rng.below(all);
                let ore = ores.iter().find(|(_, weight)| {
                    let here = pick < **weight;
                    pick = pick.saturating_sub(**weight);
                    here
                });
                let Some((resource, _)) = ore else { continue };
                let purity_pct = 300 + 50 * rng.below(3) as u16;
                let far = self.far(LODE_MM[1]);
                let spots = (0..60).map(|_| [0; 2].map(|_| rng.below(2 * far as u64 + 1) as i32 - far));
                let spot =
                    spots.map(|[x, z]| (place.x + x, place.z + z)).find(|at| self.holds_a_lode(site, *at, &lodes));
                if let Some((x, z)) = spot {
                    let pos = Pos::new(x, self.map.height(x, z), z);
                    lodes.push(OrePlace { pos, resource: *resource, purity_pct, site });
                }
            }
        }
        lodes
    }

    fn is_a_start(&self, site: SiteId) -> bool {
        (0..self.map.starts()).map(|t| self.map.start(TeamId(t))).any(|p| self.map.site_at(p.x, p.z) == site)
    }

    fn holds_a_lode(&self, site: SiteId, (x, z): (i32, i32), others: &[OrePlace]) -> bool {
        let Some(place) = self.map.site(site) else { return false };
        let pos = Pos::new(x, self.map.height(x, z), z);
        let off = apart(Pos::new(place.x, pos.y, place.z), pos);
        let edge = self.map.land().edge() - self.far(LODE_EDGE_MM);
        if x.abs().max(z.abs()) > edge {
            return false;
        }
        if off < self.far(LODE_MM[0]) as u64 || off > self.far(LODE_MM[1]) as u64 || self.map.site_at(x, z) != site {
            return false;
        }
        let corners = [(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)];
        let even = corners.iter().all(|(a, b)| {
            let (x, z) = (x + a * self.far(LODE_HALF_MM), z + b * self.far(LODE_HALF_MM));
            let y = self.map.height(x, z);
            y.abs_diff(pos.y) <= self.far(LODE_EVEN_MM) && self.map.land().water(x, z).is_none_or(|w| w < y)
        });
        even && self.map.deposits().all(|(_, d)| apart(d.pos, pos) >= self.far(LODE_APART_MM))
            && others.iter().all(|d| apart(d.pos, pos) >= self.far(LODE_APART_MM))
            && self.map.places().iter().all(|p| apart(Pos::new(p.x, pos.y, p.z), pos) >= self.far(LODE_APART_MM))
    }

    pub(crate) fn ground_act(&mut self, who: Who, act: &GroundAct) -> Result<(), Refusal> {
        if self.round().is_some() || !self.able(who.id, Ability::Dowse) {
            return Err(Refusal::NotPossibleHere {});
        }
        match *act {
            GroundAct::Seek { ore: None } => {
                self.grounds.seeks.remove(&who.id);
            }
            GroundAct::Seek { ore: Some(item) } => {
                if !self.content.resources.iter().any(|r| r.item == item) {
                    return Err(Refusal::Invalid {});
                }
                self.grounds.seeks.insert(who.id, item);
            }
            GroundAct::Listen {} => {
                let rod = self.rod(who.id).ok_or(Refusal::NotEnoughItems {})?;
                if self.seeks(who.id).is_some_and(|ore| rod.reach(ore, self.content.rod_for(ore)).is_none()) {
                    return Err(Refusal::NotUnlocked {});
                }
                if self.map.storey(who.pos) != 0 {
                    return Err(Refusal::NotPossibleHere {});
                }
                if self.fights.is_armed(who.id) || self.animals.carries(who.id) || self.listens(who.id).is_some() {
                    return Err(Refusal::Busy {});
                }
                let steps = self.number("dowse_seconds", 3).min(60) * STEPS_PER_SECOND;
                let until = self.step + steps * u64::from(rod.time_pct.clamp(10, 1000)) / 100;
                self.grounds.listens.insert(who.id, (until, who.pos));
                if let Some(n) = rod.own {
                    self.take_up(who.id, n);
                }
            }
        }
        Ok(())
    }

    /// Once a step: rods answer. Once a second: what somebody has come close to.
    pub(crate) fn tick_ground(&mut self) {
        if self.round().is_some() {
            return;
        }
        let step = self.step;
        if !self.grounds.listens.is_empty() {
            let due: Vec<_> = self.grounds.listens.iter().map(|(id, (until, pos))| (*id, *until, *pos)).collect();
            for (id, until, from) in due {
                let stands =
                    self.players.get(id).filter(|p| p.here && !p.put_away && p.pos.within(from, self.far(STILL_MM)));
                let Some((team, pos)) = stands.map(|p| (p.team, p.pos)) else {
                    self.grounds.listens.remove(&id);
                    continue;
                };
                if until <= step {
                    self.grounds.listens.remove(&id);
                    self.hear(Who { id, team, pos });
                }
            }
        }
        if step.is_multiple_of(STEPS_PER_SECOND) {
            self.find_veins();
        }
    }

    fn find_veins(&mut self) {
        let here = self.players.all().filter(|(_, p)| p.here && !p.put_away);
        let bodies: Vec<_> = here.map(|(id, p)| Who { id, team: p.team, pos: p.pos }).collect();
        for who in bodies {
            self.begin_ground(who.team);
            if self.map.storey(who.pos) != 0 {
                continue;
            }
            let (pct, assays) = (u64::from(self.knack(who.id).find_pct), self.able(who.id, Ability::Assay));
            let close: Vec<_> = (self.map.deposits())
                .filter_map(|(id, d)| {
                    let (far, seen) = (apart(who.pos, d.pos), self.content.resource(d.resource)?.seen_m);
                    let near = far <= self.far(u64::from(seen)) * 10 * pct && self.on_the_land(d);
                    near.then_some((id, assays || far <= self.far(STANDS_MM)))
                })
                .collect();
            for (vein, rich) in close {
                self.learn_vein(who, vein, rich, false);
            }
        }
    }

    pub(crate) fn learn_vein(&mut self, who: Who, vein: DepositId, rich: bool, by_rod: bool) {
        let Some(item) = self.map.deposit(vein).and_then(|d| Some(self.content.resource(d.resource)?.item)) else {
            return;
        };
        let known = self.grounds.teams.get(&who.team).and_then(|t| t.veins.get(&vein).copied());
        if known.is_some_and(|known| known || !rich) {
            return;
        }
        let same = |v: &DepositId| {
            let resource = self.map.deposit(*v).and_then(|d| self.content.resource(d.resource));
            resource.is_some_and(|r| r.item == item)
        };
        let first = self.grounds.teams.get(&who.team).is_none_or(|t| !t.veins.keys().any(same));
        let Some(ground) = self.grounds.teams.get_mut(&who.team) else { return };
        ground.veins.insert(vein, rich);
        if known.is_some() {
            return;
        }
        ground.heard.retain(|h| h.of != Some(Under::Vein { vein }));
        self.practise(who.id, EXPLORING, "skill_for_vein");
        let news = Event::VeinFound { player: who.id, ore: item, first, by_rod, lode: false };
        self.events.push((Audience::Team { team: who.team }, news));
    }

    fn learn_lode(&mut self, who: Who, lode: u16) {
        let ore = self.lode(lode).and_then(|d| Some(self.content.resource(d.resource)?.item));
        let (Some(ore), Some(ground)) = (ore, self.grounds.teams.get_mut(&who.team)) else { return };
        if !ground.lodes.insert(lode) {
            return;
        }
        ground.heard.retain(|h| h.of != Some(Under::Lode { lode }));
        self.practise(who.id, EXPLORING, "skill_for_lode");
        let news = Event::VeinFound { player: who.id, ore, first: true, by_rod: true, lode: true };
        self.events.push((Audience::Team { team: who.team }, news));
    }

    /// The rod answers: how far off the nearest unknown vein is of what it looks for, as finely as the player hears it.
    fn hear(&mut self, who: Who) {
        self.begin_ground(who.team);
        let Some(rod) = self.rod(who.id).filter(|_| self.able(who.id, Ability::Dowse)) else { return };
        let ore = self.seeks(who.id);
        let hears = |ore: ItemId, deeper: u8| rod.reach(ore, self.content.rod_for(ore) + deeper);
        // Another rod or another ore since they began to listen.
        if ore.is_some_and(|ore| hears(ore, 0).is_none()) {
            return;
        }
        let knack = self.knack(who.id);
        // An own rod in the hand has what is fitted to it and what it got used to.
        let gear = self.fights.sum(who.id).filter(|_| rod.own.is_some());
        let gear = (100 + gear.map_or(0, |s| i64::from(s.stats[Stat::Gather as usize]))).max(10) as u64;
        let reach = self.length("dowse_reach_mm", 250_000).min(self.far(FARTHEST_MM)) * gear / 100;
        let reach_of = |rod_pct: u32| {
            (reach * u64::from(rod_pct) / 100 * u64::from(knack.reach_pct) / 100)
                .clamp(self.far(1000), self.far(FARTHEST_MM))
        };
        let Some(ground) = self.grounds.teams.get(&who.team) else { return };
        // What lies deep wants a rod one level better.
        let sought = |d: &OrePlace, deeper: u8| {
            let item = self.content.resource(d.resource)?.item;
            let far = apart(who.pos, d.pos);
            let reach = hears(item, deeper).filter(|_| ore.is_none_or(|o| item == o)).map(reach_of);
            reach.is_some_and(|reach| far <= reach).then_some(far)
        };
        let veins = self.map.deposits().filter(|(id, _)| !ground.veins.contains_key(id));
        let veins = veins.filter_map(|(vein, d)| Some((sought(d, 0)?, 0, Under::Vein { vein }, d.pos)));
        let veins = veins.filter(|(.., pos)| self.map.storey(*pos) == 0);
        let deep = self.able(who.id, Ability::DeepEar);
        let lodes = (0u16..).zip(&self.grounds.lodes).filter(|(n, _)| deep && !ground.lodes.contains(n));
        let lodes = lodes.filter_map(|(lode, d)| Some((sought(d, 1)?, 1, Under::Lode { lode }, d.pos)));
        let nearest = veins.chain(lodes).min_by_key(|(far, kind, under, _)| {
            let number = match under {
                Under::Vein { vein } => vein.0,
                Under::Lode { lode } => *lode,
            };
            (*far, *kind, number)
        });
        let (x, z) = (who.pos.x, who.pos.z);
        let quiet = |ore: Option<ItemId>| {
            let far_mm = reach_of(ore.and_then(|o| hears(o, 0)).unwrap_or(rod.reach_pct)) as u32;
            Reading { ore, x, z, near_mm: 0, far_mm, quarter: 0, deep: false }
        };
        let Some((far, kind, of, at)) = nearest else {
            // A rod that hears only some of them has said nothing about the others.
            let of: Vec<_> =
                if ore.is_none() && rod.only { rod.calls.iter().copied().map(Some).collect() } else { vec![ore] };
            let of: Vec<_> = of.into_iter().filter(|o| o.is_none_or(|o| hears(o, 0).is_some())).map(quiet).collect();
            of.into_iter().for_each(|reading| self.note(who, Heard { reading, of: None }));
            return self.rod_did(who.id, rod.own);
        };
        // About the same place always gives the same answer, so nobody gets a finer one by asking again.
        let [across, along] = [x, z].map(|at| at.div_euclid(self.far(SAME_PLACE_MM) as i32));
        let mut rng = Rng::new(self.seed, &format!("rod {of:?} {across} {along}"));
        let blur = self.number("dowse_blur_pct", 22).min(100) * u64::from(rod.ring_pct) / 100;
        let blurred = |far: u64| far * blur / u64::from(knack.sharp_pct).max(1);
        // The ring is as wide as its own middle says and not as the true distance, which nobody can work out from it.
        let middle = far - blurred(far) / 2 + rng.below(blurred(far) + 1);
        let half = blurred(middle).max(self.far(FINEST_MM));
        let low = middle.saturating_sub(half).max(1);
        let quarter =
            if self.able(who.id, Ability::Bearing) { 1 + u8::from(at.x < x) + 2 * u8::from(at.z < z) } else { 0 };
        let (near_mm, far_mm) = (low as u32, (low + 2 * half) as u32);
        let reading = Reading { near_mm, far_mm, quarter, deep: kind == 1, ..quiet(ore) };
        self.note(who, Heard { reading, of: Some(of.clone()) });
        self.rod_did(who.id, rod.own);
        if far > self.far(STANDS_MM) * 2 && !self.is_pinned(who.team, &of) {
            return;
        }
        match of {
            Under::Vein { vein } => self.learn_vein(who, vein, self.able(who.id, Ability::Assay), true),
            Under::Lode { lode } => self.learn_lode(who, lode),
        }
    }

    /// An own rod has given an answer.
    fn rod_did(&mut self, player: PlayerId, own: Option<usize>) {
        if let Some(n) = own {
            self.tool_did(player, n, "tool_readings_per_wear");
        }
    }

    fn note(&mut self, who: Who, new: Heard) {
        let same_place = self.far(SAME_PLACE_MM);
        let Some(ground) = self.grounds.teams.get_mut(&who.team) else { return };
        let r = new.reading;
        let at = Pos::new(r.x, 0, r.z);
        // An older one for the same from about here is of no more use.
        ground.heard.retain(|h| {
            let old = h.reading;
            let same = h.of == new.of && (old.ore == r.ore || h.of.is_some());
            !same || apart(Pos::new(old.x, 0, old.z), at) > same_place
        });
        if ground.heard.len() >= MOST_READINGS {
            ground.heard.remove(0);
        }
        ground.heard.push(new);
        self.events.push((Audience::Team { team: who.team }, Event::Listened { player: who.id, reading: r }));
    }

    /// Whether the rings of a team cross in one place: three fine ones from places that don't lie in a line, or two
    /// whose quarter of the sky is known too.
    fn is_pinned(&self, team: TeamId, of: &Under) -> bool {
        let Some(ground) = self.grounds.teams.get(&team) else { return false };
        let fine = 2 * self.length("dowse_pin_mm", 45_000) as u32;
        let about = ground.heard.iter().filter(|h| h.of.as_ref() == Some(of)).map(|h| h.reading);
        let good: Vec<Reading> = about.filter(|r| r.far_mm - r.near_mm <= fine).collect();
        let least = self.length("dowse_apart_mm", 80_000);
        let off = |a: &Reading, b: &Reading| Pos::new(a.x, 0, a.z).distance(Pos::new(b.x, 0, b.z));
        let pairs = |a: usize, b: usize| off(&good[a], &good[b]) >= least;
        for a in 0..good.len() {
            for b in a + 1..good.len() {
                if !pairs(a, b) {
                    continue;
                }
                if good[a].quarter > 0 && good[b].quarter > 0 {
                    return true;
                }
                if (b + 1..good.len()).any(|c| pairs(a, c) && pairs(b, c) && wide(&good[a], &good[b], &good[c])) {
                    return true;
                }
            }
        }
        false
    }

    /// For a save: everything it names exists.
    pub(crate) fn ground_fits(&mut self) -> bool {
        let (map, content) = (&self.map, &self.content);
        let edge = map.land().edge();
        let on = |x: i32, z: i32| (-edge..=edge).contains(&x) && (-edge..=edge).contains(&z);
        let grounds = &mut self.grounds;
        // Another map may have fewer veins.
        for ground in grounds.teams.values_mut() {
            ground.veins.retain(|v, _| map.deposit(*v).is_some());
            ground.heard.retain(|h| !matches!(h.of, Some(Under::Vein { vein }) if map.deposit(vein).is_none()));
        }
        let lodes = grounds.lodes.len();
        if lodes > MOST_LODES {
            return false;
        }
        let lode = |n: u16| usize::from(n) < lodes;
        grounds.lodes.iter().all(|d| {
            on(d.pos.x, d.pos.z) && content.resource(d.resource).is_some() && (1..=1000).contains(&d.purity_pct)
        }) && grounds.teams.values().all(|t| {
            t.lodes.iter().all(|n| lode(*n))
                && t.heard.len() <= MOST_READINGS
                && t.heard.iter().all(|h| {
                    let named = !matches!(h.of, Some(Under::Lode { lode: n }) if !lode(n));
                    named && h.reading.is_possible() && on(h.reading.x, h.reading.z)
                })
        }) && grounds.seeks.values().all(|i| content.item(*i).is_some())
    }
}

/// Whether three places span a triangle that is no mere line.
fn wide(a: &Reading, b: &Reading, c: &Reading) -> bool {
    let less = |a: i32, b: i32| i128::from(a) - i128::from(b);
    let (ab, ac) = ((less(b.x, a.x), less(b.z, a.z)), (less(c.x, a.x), less(c.z, a.z)));
    let bc = (less(c.x, b.x), less(c.z, b.z));
    let long = [ab, ac, bc].iter().map(|v| v.0 * v.0 + v.1 * v.1).max().unwrap_or(0);
    (ab.0 * ac.1 - ab.1 * ac.0).abs() * 4 >= long
}
