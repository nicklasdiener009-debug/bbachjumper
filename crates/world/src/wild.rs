//! Game in the wild: where it lives, what scares it, and what an arrow in it brings.

use crate::beasts::attacker;
use crate::commands::{Who, HAND_REACH_MM};
use crate::{Parcel, World};
use ff_animals::way::Land;
use ff_animals::wild::{mix, Seen, Shot, Wild, WildRules, GOAT, GOOSE, HORSE, LOCALS, SHEEP, STAG};
use ff_api::{Audience, Event, Ground, PlayerId, Stack};
use ff_base::{cos, sin, Pos, STEPS_PER_SECOND};
use ff_content::{Ability, Content, Season};
use ff_terrain::{Kind, Map};

/// The game looks around this often, in steps.
const LOOK_EVERY: u64 = 6;
/// Two of three herds live around a place where teams start, not nearer than this.
const NEAR_MM: i64 = 40_000;
const FAR_MM: i64 = 160_000;
/// The others live anywhere this far around a start.
const ANYWHERE_MM: i64 = 1_800_000;
/// So far from the middle of its herd an animal has its home, each way.
const HERD_MM: i64 = 9000;
/// When one of a herd flees, those of it within this go too.
const ALARM_MM: u64 = 25_000;
/// What lives in one country only: which, where, and how many stay together. There is a herd for each building site
/// of the country, this far from its middle, so that who builds there meets them.
/// New ones come last: the animals of the others keep their numbers.
const LOCAL_HERDS: [(u8, &str, u64); 5] = [
    (GOOSE, "tar_marsh", 7),
    (GOAT, "iron_hills", 5),
    (STAG, "greatwood", 1),
    (SHEEP, "stonevale", 6),
    (HORSE, "dyers_meadow", 5),
];
const FROM_SITE_MM: (u64, u64) = (90_000, 260_000);
/// Goats stand on slopes that others keep off, and run uphill.
const GOAT_SLOPES: std::ops::Range<i32> = 200..850;
const LOOKS_UP_MM: i32 = 6000;
/// Where a blade or an arrow meets an animal, above the ground, and how hard that is felt, in percent of a life.
const BEAST_MIDDLE_MM: i32 = 600;
const BEAST_HIT_PCT: i64 = 25;
/// The part of a body that a hit on an animal is told as.
const CHEST: u8 = 1;

/// The game of a new or a loaded world. The homes follow from the seed and the land.
pub(crate) fn wild(content: &Content, map: &Map, seed: u64) -> Wild {
    let rules = WildRules::new(content);
    let starts = u64::from(map.starts().max(1));
    let homes = (0..u64::from(rules.animals)).map(|i| home(map, seed, i, starts)).collect();
    let locals = locals(map, seed);
    Wild::new(rules, seed, homes, locals)
}

/// The kind and the home of what lives in one country only.
fn locals(map: &Map, seed: u64) -> Vec<(u8, (i32, i32))> {
    let mut all = vec![];
    for (kind, country, many) in LOCAL_HERDS {
        let sites = (0..map.sites()).filter_map(|n| map.site(ff_api::SiteId(n)));
        for site in sites.filter(|s| map.country(s.x, s.z) == Some(country)) {
            let here = mix(seed ^ 0x6C0C, (site.x as u32).into(), (site.z as u32).into());
            let middle = (0..64).find_map(|n| {
                let r = mix(here, kind.into(), n);
                let far = FROM_SITE_MM.0 + (r >> 32) % (FROM_SITE_MM.1 - FROM_SITE_MM.0);
                let part = |n: i32| (far as i64 * i64::from(n) / i64::from(ff_base::UNIT)) as i32;
                let (x, z) = (site.x.saturating_add(part(sin(r as u16))), site.z.saturating_add(part(cos(r as u16))));
                (map.country(x, z) == Some(country) && lives(map, kind, x, z)).then_some((x, z))
            });
            let Some((cx, cz)) = middle else { continue };
            for one in 0..many {
                let off = |r: u64| (r % (2 * HERD_MM as u64 + 1)) as i32 - HERD_MM as i32;
                let spots = (0..16).map(|n| mix(here ^ one, 1 + u64::from(kind), n));
                let spots = spots.map(|r| (cx.saturating_add(off(r)), cz.saturating_add(off(r >> 32))));
                all.push((kind, spots.into_iter().find(|(x, z)| lives(map, kind, *x, *z)).unwrap_or((cx, cz))));
            }
        }
    }
    // ONLY TO LOOK AT IT, never for main: one herd of each kind in a ring round every starting yard.
    const RING: [(u8, u64, i32, i32); 5] =
        [(GOOSE, 7, -24, 14), (GOAT, 5, 24, 14), (STAG, 1, 0, 34), (SHEEP, 6, 22, -18), (HORSE, 5, -24, -20)];
    let mut look = vec![];
    for site in (0..map.starts()).filter_map(|n| map.site(ff_api::SiteId(n))) {
        for (kind, many, east, north) in RING {
            for one in 0..many as i32 {
                let (x, z) = (east * 1000 + (one % 3) * 3500, north * 1000 + (one / 3) * 3500);
                look.push((kind, (site.x + x, site.z + z)));
            }
        }
    }
    look.extend(all);
    let mut all = look;
    all.truncate(usize::from(LOCALS));
    all
}

fn lives(map: &Map, kind: u8, x: i32, z: i32) -> bool {
    let ground = map.inside(x, z).then(|| map.land().ground(x, z));
    may_go(map, kind, x, z)
        && match kind {
            GOOSE => ground == Some(Kind::Marsh),
            GOAT => GOAT_SLOPES.contains(&map.land().slope(x, z)),
            SHEEP | HORSE => ground.is_some_and(|g| likes(2, g)),
            _ => ground == Some(Kind::Forest),
        }
}

/// Land that an animal of this kind goes to.
fn may_go(map: &Map, kind: u8, x: i32, z: i32) -> bool {
    match kind {
        GOAT => map.inside(x, z) && map.land().water(x, z).is_none() && map.land().slope(x, z) < GOAT_SLOPES.end,
        _ => fit(map, x, z),
    }
}

/// Whether these two run together.
fn together(a: &Seen, b: &Seen) -> bool {
    if a.id < LOCALS && b.id < LOCALS {
        return herd(a.id.into()) == herd(b.id.into());
    }
    a.kind == b.kind && a.kind != STAG
}

/// Which herd an animal belongs to. The kinds go round in fives (`ff_animals::wild`), so of fifteen
/// in a row the six deer are a herd, the three boar a family, and the hares three pairs.
fn herd(i: u64) -> (u64, u64) {
    match i % 5 {
        0 | 1 => (i / 15, 0),
        2 => (i / 15, 1),
        _ => (i / 15, 2 + i % 15 / 5),
    }
}

/// Around which start a herd lives, and whether near it. Shifted from one fifteen to the next, so that every start has
/// every kind.
fn around(herd: (u64, u64), starts: u64) -> (u64, bool) {
    ((herd.0 + herd.1) % starts, herd.0 % 3 != 2)
}

/// Beside the others of its herd, on dry, gentle ground of the kind it likes.
fn home(map: &Map, seed: u64, i: u64, starts: u64) -> (i32, i32) {
    let herd = herd(i);
    let kind = herd.1.min(2);
    let (cx, cz) = middle(map, seed, herd, kind, starts);
    let at = |c: i32, r: u64| (i64::from(c) + (r % (2 * HERD_MM as u64 + 1)) as i64 - HERD_MM) as i32;
    let spots = (0..16u64).map(|n| mix(seed ^ 0xB3A5, i + 1, n)).map(|r| (at(cx, r), at(cz, r >> 32)));
    spots.into_iter().find(|(x, z)| fit(map, *x, *z)).unwrap_or((cx, cz))
}

/// The middle of a herd. If the land offers no good place, a start: somebody will chase it away.
fn middle(map: &Map, seed: u64, herd: (u64, u64), kind: u64, starts: u64) -> (i32, i32) {
    let (start, near) = around(herd, starts);
    let centre = map.start(ff_api::TeamId(start as u16));
    let reach = if near { FAR_MM } else { ANYWHERE_MM };
    let mut plain = None;
    for n in 0..64u64 {
        let r = mix(seed ^ 0x57A6, herd.0 * 5 + herd.1 + 1, n);
        let span = 2 * reach as u64 + 1;
        let (dx, dz) = (((r % span) as i64) - reach, (((r >> 32) % span) as i64) - reach);
        if dx.abs() < NEAR_MM && dz.abs() < NEAR_MM {
            continue;
        }
        let (x, z) = ((i64::from(centre.x) + dx) as i32, (i64::from(centre.z) + dz) as i32);
        if fit(map, x, z) {
            if likes(kind, map.land().ground(x, z)) {
                return (x, z);
            }
            plain = plain.or(Some((x, z)));
        }
    }
    plain.unwrap_or((centre.x, centre.z))
}

/// Deer graze in the open, boar keep to the wood, hares to meadow and heath.
fn likes(kind: u64, ground: Kind) -> bool {
    match kind {
        0 => matches!(ground, Kind::Grass | Kind::Flowers | Kind::Forest),
        1 => matches!(ground, Kind::Forest | Kind::Marsh),
        _ => matches!(ground, Kind::Grass | Kind::Flowers | Kind::Heath),
    }
}

/// So many percent of it, a half rounded up.
fn more(n: u32, pct: u32) -> u32 {
    ((u64::from(n) * u64::from(pct) + 50) / 100) as u32
}

/// Where a goat runs from: as much from down the slope as from whoever scares it.
fn below(map: &Map, goat: &Seen, from: (i32, i32)) -> (i32, i32) {
    let h = |x: i32, z: i32| map.height(goat.x.saturating_add(x), goat.z.saturating_add(z));
    let up = (h(LOOKS_UP_MM, 0) - h(-LOOKS_UP_MM, 0), h(0, LOOKS_UP_MM) - h(0, -LOOKS_UP_MM));
    let away = (goat.x.saturating_sub(from.0), goat.z.saturating_sub(from.1));
    let whole = |v: (i32, i32)| Pos::new(0, 0, 0).distance(Pos::new(v.0, 0, v.1)).max(1) as i64;
    let part = |a: i32, u: i32| {
        (i64::from(a) * 10_000 / whole(away) + i64::from(u) * 10_000 / whole(up).max(i64::from(LOOKS_UP_MM) / 4)) as i32
    };
    (goat.x.saturating_sub(part(away.0, up.0)), goat.z.saturating_sub(part(away.1, up.1)))
}

/// Land an animal walks on.
fn fit(map: &Map, x: i32, z: i32) -> bool {
    map.inside(x, z) && map.land().water(x, z).is_none() && map.land().slope(x, z) < 600
}

impl World {
    pub fn wild(&self) -> &Wild {
        &self.wild
    }

    /// The game that may be within `reach` of one of the places, where it is at a step.
    pub fn game_near<'a>(&'a self, step: u64, places: &'a [(i32, i32)], reach: u64) -> Vec<Seen> {
        let solids = (&self.woods.cleared(&self.map), &self.building);
        let game = self.wild.near(Land { ground: &*self.map, solids: &solids }, step, places, reach);
        // A boar that is angry is where its anger has it.
        let calm = game.filter(|a| self.beasts.get(a.id).is_none() && !self.flocks.has(a.id));
        let close = |b: &Seen| {
            let at = Pos::new(b.x, 0, b.z);
            places.iter().any(|p| at.within(Pos::new(p.0, 0, p.1), reach))
        };
        let beasts = self.beasts.all().filter_map(|(id, _)| self.beast_seen(id, step)).filter(close);
        let hounds = self.hounds.all().filter_map(|(id, _)| self.hound_seen(id, step)).filter(close);
        let led = self.flocks.ids().filter_map(|id| self.led_seen(id, step)).filter(close);
        calm.chain(beasts).chain(hounds).chain(led).collect()
    }

    /// One animal at a step, unless it is gone for now.
    pub fn game(&self, id: u16, step: u64) -> Option<Seen> {
        if self.beasts.get(id).is_some() {
            return self.beast_seen(id, step);
        }
        if let Some(other) = self.hound_seen(id, step).or_else(|| self.led_seen(id, step)) {
            return Some(other);
        }
        let solids = (&self.woods.cleared(&self.map), &self.building);
        self.wild.look(Land { ground: &*self.map, solids: &solids }, id, step)
    }

    /// Who comes too near sends the game running.
    pub(crate) fn tick_wild(&mut self) {
        if !self.step.is_multiple_of(LOOK_EVERY) {
            return;
        }
        if self.step.is_multiple_of(STEPS_PER_SECOND) {
            self.wild.tidy(self.step);
        }
        let rules = self.wild.rules();
        let (still, walk, run) = (rules.wary_still_mm, rules.wary_walk_mm, rules.wary_run_mm);
        let riders: Vec<PlayerId> = self.animals.carried().collect();
        let people: Vec<(Pos, u64, bool)> = self
            .bodies()
            .map(|(id, p)| {
                let moves = p.here && (p.input.right != 0 || p.input.forward != 0);
                // Somebody with a bow or a blade in the hand creeps.
                let wary = match () {
                    () if riders.contains(&id) => run,
                    () if self.fights.is_armed(id) => still.midpoint(walk),
                    () if p.input.crouch => still,
                    () if moves && p.input.sprint => run,
                    () if moves => walk,
                    () => still,
                };
                let soft = self.able(id, Ability::SoftStep);
                let wary = if soft { wary * self.number("skill_soft_pct", 100).min(100) / 100 } else { wary };
                (p.pos, wary, !riders.contains(&id) && self.is_gentle(id))
            })
            .collect();
        if people.is_empty() {
            return;
        }
        let step = self.step;
        let places: Vec<(i32, i32)> = people.iter().map(|(p, ..)| (p.x, p.z)).collect();
        let dark = ff_weather::night(self.tick()) as u64;
        let wary_pct = |kind: u8| {
            let pct = self.wild.rules().kinds[usize::from(kind)].map_or(100, |k| k.wary_pct);
            let pct = if kind >= GOOSE { pct.min(4) } else { pct }; // ONLY TO LOOK AT IT
                                                                    // Birds sleep at night, and notice only who is among them.
            if kind == GOOSE && dark > 500 {
                pct / 4
            } else {
                pct
            }
        };
        let widest = LOCAL_HERDS.iter().map(|(kind, ..)| wary_pct(*kind)).max().unwrap_or(0).max(100);
        let farthest = people.iter().map(|(_, wary, _)| *wary * widest / 100).max().unwrap_or(0);
        let calm: Vec<Seen> = self
            .game_near(step, &places, farthest + ALARM_MM)
            .into_iter()
            .filter(|a| self.is_game(a) && !a.fleeing && !(a.kind == STAG && self.is_rut()))
            .collect();
        let mut scared: Vec<(u16, (i32, i32))> = calm
            .iter()
            .filter_map(|a| {
                let near = |(p, wary, gentle): &&(Pos, u64, bool)| {
                    // Sheep and horses know what fodder is.
                    if *gentle && matches!(a.kind, SHEEP | HORSE) {
                        return false;
                    }
                    Pos::new(p.x, 0, p.z).within(Pos::new(a.x, 0, a.z), *wary * wary_pct(a.kind) / 100)
                };
                people.iter().find(near).map(|(p, ..)| (a.id, (p.x, p.z)))
            })
            .collect();
        // One that runs takes those of its herd with it that see it.
        let first: Vec<(Seen, (i32, i32))> =
            scared.iter().filter_map(|(id, from)| Some((*calm.iter().find(|a| a.id == *id)?, *from))).collect();
        for a in calm.iter().filter(|a| first.iter().all(|(f, _)| f.id != a.id)) {
            let sees = |f: &Seen| together(f, a) && Pos::new(f.x, 0, f.z).within(Pos::new(a.x, 0, a.z), ALARM_MM);
            scared.extend(first.iter().find(|(f, _)| sees(f)).map(|(_, from)| (a.id, *from)));
        }
        // Geese that rise call, and give away whoever startled them. One call for all that rise together.
        let mut calls: Vec<Pos> = vec![];
        for (goose, _) in first.iter().filter(|(a, _)| a.kind == GOOSE) {
            let pos = Pos::new(goose.x, self.map.height(goose.x, goose.z), goose.z);
            if calls.iter().all(|c| !c.within(pos, ALARM_MM)) {
                calls.push(pos);
            }
        }
        for pos in calls {
            let nobody = PlayerId(0);
            self.events.push((Audience::Place { pos }, Event::Noticed { by: attacker(GOOSE), who: nobody, pos }));
        }
        let solids = (&self.woods.cleared(&self.map), &self.building);
        let land = Land { ground: &*self.map, solids: &solids };
        for (id, from) in scared {
            let map = &self.map;
            let kind = self.wild.kind(id);
            let from = match calm.iter().find(|a| a.id == id && kind == GOAT) {
                Some(goat) => below(map, goat, from),
                None => from,
            };
            self.wild.scare(land, id, step, from, |x, z| may_go(map, kind, x, z));
        }
    }

    /// Whether this is game that lives its own life just now.
    fn is_game(&self, a: &Seen) -> bool {
        self.wild.rules().kinds[usize::from(a.kind)].is_some()
            && self.beasts.get(a.id).is_none()
            && !self.flocks.has(a.id)
    }

    /// In autumn, at dawn and at dusk, a stag of the great wood gives way to nobody.
    pub(crate) fn is_rut(&self) -> bool {
        self.content.season(self.tick()) == Season::Autumn && (1..1000).contains(&ff_weather::night(self.tick()))
    }

    fn tracking(&self, player: PlayerId) -> bool {
        let Some(drink) = self.folk(player).and_then(|f| f.drink) else { return false };
        self.fare_left(Some(drink)) > 0 && self.content.find_item("trail_tea") == Some(drink.0)
    }

    /// The last set of prints near the hunter. Sample the previous interval so
    /// that a fleeing animal leaves a trail without giving away its next position.
    pub fn tracks(&self, player: PlayerId) -> Option<(&'static str, Pos)> {
        if self.round().is_some() || !(self.tracking(player) || self.able(player, Ability::Tracks)) {
            return None;
        }
        let interval = self.number("track_interval_seconds", 0);
        let second = self.step / STEPS_PER_SECOND;
        if interval == 0 || !(second + u64::from(player.0)).is_multiple_of(interval) {
            return None;
        }
        let at = self.players.get(player)?.pos;
        let here = Pos::new(at.x, 0, at.z);
        let range = self.number("track_range_mm", 0);
        let when = self.step.saturating_sub(interval * STEPS_PER_SECOND);
        let foot = |a: &Seen| Pos::new(a.x, 0, a.z);
        let sign = self
            .game_near(when, &[(at.x, at.z)], range)
            .into_iter()
            .filter(|a| self.is_game(a))
            .filter(|a| foot(a).within(here, range) && self.game(a.id, self.step).is_some())
            .min_by_key(|a| (foot(a).distance2(here), a.id))?;
        let kind = ff_animals::wild::KINDS[usize::from(sign.kind)];
        Some((kind, Pos::new(sign.x, self.map.height(sign.x, sign.z), sign.z)))
    }

    /// The same word as for a blow on a person, so that screen and ears answer the one who struck.
    pub(crate) fn tell_beast_hit(&mut self, seen: Seen, by: PlayerId) {
        let pos = Pos::new(seen.x, self.map.height(seen.x, seen.z) + BEAST_MIDDLE_MM, seen.z);
        let damage = u32::try_from(self.fights.rules.life * BEAST_HIT_PCT).unwrap_or(0);
        let who = attacker(seen.kind);
        self.events.push((Audience::Place { pos }, Event::Struck { by, who, part: CHEST, damage, pos }));
    }

    /// An arrow of `by` is in an animal.
    pub(crate) fn hit_game(&mut self, id: u16, by: PlayerId) {
        let Some(player) = self.players.get(by) else { return };
        let who = Who { id: by, team: player.team, pos: player.pos };
        let step = self.step;
        if self.hound_struck(id, by) {
            return;
        }
        self.led_no_more(id);
        // Where it stood, before the hit sends it off or takes it away.
        let seen = self.beast_seen(id, step);
        if self.arrow_in_beast(id, by) {
            if let Some(seen) = seen {
                self.tell_beast_hit(seen, by);
            }
            return;
        }
        let solids = (&self.woods.cleared(&self.map), &self.building);
        let land = Land { ground: &*self.map, solids: &solids };
        let seen = seen.or_else(|| self.wild.look(land, id, step));
        let hit = self.wild.hit(land, id, step);
        if let (Some(seen), true) = (seen, hit.is_some()) {
            self.tell_beast_hit(seen, by);
        }
        match hit {
            None => {}
            // A boar may turn on the archer; all other game runs.
            Some(Shot::Hit) => {
                if !self.boar_shot(id, by) {
                    let solids = (&self.woods.cleared(&self.map), &self.building);
                    let land = Land { ground: &*self.map, solids: &solids };
                    let map = &self.map;
                    let kind = self.wild.kind(id);
                    self.wild.scare(land, id, step, (who.pos.x, who.pos.z), |x, z| may_go(map, kind, x, z));
                }
            }
            Some(Shot::Killed { meat, hide }) => {
                self.beasts.remove(id);
                let meat = if self.tracking(by) {
                    (u64::from(meat) * self.number("track_meat_pct", 100) / 100).min(u64::from(u32::MAX)) as u32
                } else {
                    meat
                };
                let pct = self.knack(by).game_pct;
                let (meat, hide) = (more(meat, pct), more(hide, pct));
                self.practise(by, crate::skills::FARMING, "skill_for_hunting");
                let found = |name, amount| Some(Stack { item: self.content.find_item(name)?, amount });
                let got: Vec<Stack> = [found("raw_meat", meat), found("hide", hide)]
                    .into_iter()
                    .flatten()
                    .filter(|s| s.amount > 0)
                    .collect();
                self.bring_home(who, got);
            }
        }
    }

    /// What a hunter gets goes into the bag; what has no room there waits at their feet.
    pub(crate) fn bring_home(&mut self, who: Who, got: Vec<Stack>) {
        let mut kept = vec![];
        let mut left = vec![];
        for stack in got {
            match self.bag_with(who, |bag| bag.add(&self.content, &[stack])) {
                Ok(bag) => {
                    self.set_bag(who, bag);
                    kept.push(stack);
                }
                Err(_) => left.push(stack),
            }
        }
        let mut waits = vec![];
        if !left.is_empty() {
            // One heap for one spot, or a full bag would soon use up the team's parcels.
            let near = self.parcels.iter().find(|(_, p)| p.team == who.team && p.pos.within(who.pos, HAND_REACH_MM));
            let heap = match near.map(|(id, _)| *id) {
                Some(id) => Some(id),
                // With no room for one more parcel either, the rest stays in the wild.
                None => self.room_for_parcel(who.team).ok().map(|(id, next)| {
                    self.next_entity = next;
                    self.parcels.insert(id, Parcel { team: who.team, pos: who.pos, items: Default::default() });
                    id
                }),
            };
            if let Some(parcel) = heap.and_then(|id| self.parcels.get_mut(&id)) {
                for s in left {
                    *parcel.items.entry(s.item).or_default() += s.amount;
                    waits.push(s);
                }
            }
        }
        for s in &kept {
            self.tell(who.id, Event::GotItems { item: s.item, amount: s.amount });
        }
        for s in kept.iter().chain(&waits) {
            self.count(|b| &mut b.gathered, &[(s.item, s.amount)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_team_of_the_big_map_has_every_kind_near_its_start() {
        for start in 0..5 {
            for kind in 0..3 {
                let mine = |i: &u64| herd(*i).1.min(2) == kind && around(herd(*i), 5) == (start, true);
                assert!((0..150).any(|i| mine(&i)), "none of kind {kind} at start {start}");
            }
        }
    }
}
