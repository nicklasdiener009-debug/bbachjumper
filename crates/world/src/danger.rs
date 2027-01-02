//! Danger on an expedition rises with what a group has found there. The guards see further, and sooner or later some
//! come after whoever carries most: those nearby who still stand, and those who were struck down, wound up again. Near
//! the end of the round nobody is safe with anything.

use crate::guards::{flat, Guard, Mind, Minds};
use crate::World;
use ff_api::{Event, Ground, PlayerId};
use ff_base::{wire_struct, Pos, STEPS_PER_SECOND, STEPS_PER_TICK};
use std::collections::{BTreeMap, BTreeSet};

/// The highest level. 0 is a group that has found next to nothing.
pub const MOST_DANGER: u8 = 3;
/// Nobody is sent from nearer than this to anybody inside, nor from further.
const NEAR_MM: u64 = 35_000;
const FAR_MM: u64 = 140_000;
/// From when they are told of the danger to when the first hunters come.
const WARNING: u64 = 20 * STEPS_PER_SECOND;
/// So long hunters stay after somebody.
const HUNT: u64 = 90 * STEPS_PER_SECOND;
/// However high the heap, the plain goods of the crates count as this many chests at most: that draws hunters,
/// but never the worst of the danger.
const PLAIN_MOST_CHESTS: u64 = 4;
/// No more than this are after one group.
const MOST_HUNTERS: usize = 4;
/// So many guards look who leaves at one place, and so near to each other two places are the same.
const MOST_TO_EXIT: usize = 2;
const SAME_EXIT_MM: u64 = 15_000;

wire_struct! {
    /// The danger that one group is in.
    #[derive(Copy, Default)]
    pub struct Danger {
        pub level: u8,
        /// The step at which hunters come next.
        pub next: u64,
    }
}

wire_struct! {
    /// What the guards of a round have in mind, and the danger of each group.
    #[derive(Default)]
    pub struct Alarm {
        pub minds: Minds,
        pub groups: BTreeMap<u32, Danger>,
        /// The guards that have fallen once and left what they had.
        pub paid: BTreeSet<PlayerId>,
        /// What a chest of this round was worth on average when it began.
        pub chest: u64,
    }
}

impl World {
    /// What finds are worth to the guards, measured against a `chest`: of the `plain` goods that lie in the crates
    /// only so much counts, everything else fully.
    fn worth(
        &self,
        goods: &BTreeMap<ff_content::ItemId, u32>,
        plain: &BTreeSet<ff_content::ItemId>,
        chest: u64,
    ) -> u64 {
        let mut sum = (0, 0);
        for (item, n) in goods {
            let value = u64::from(self.content.item(*item).map_or(0, |i| i.value)) * u64::from(*n);
            if plain.contains(item) {
                sum.0 += value;
            } else {
                sum.1 += value;
            }
        }
        sum.0.min(PLAIN_MOST_CHESTS.saturating_mul(chest)) + sum.1
    }

    /// The danger that a player's group is in, 0 outside of rounds.
    pub fn danger(&self, player: PlayerId) -> u8 {
        let Some(e) = &self.expedition else { return 0 };
        e.round.group(player).and_then(|group| e.alarm.groups.get(&group)).map_or(0, |d| d.level)
    }

    /// Once a second, for every group.
    pub(crate) fn danger_grows(&mut self) {
        if !self.step.is_multiple_of(STEPS_PER_SECOND) {
            return;
        }
        let Some(e) = &self.expedition else { return };
        if e.alarm.chest == 0 {
            return;
        }
        // richer rounds hold richer things: what counts is how many of its chests they fill
        let chest = self.round_chest_worth(e.alarm.chest);
        let plain: BTreeSet<_> = e.loot.crates().flat_map(|(.., c)| &c.goods).map(|(item, _)| *item).collect();
        // by group: what all of them have found, so that sharing out a heap changes nothing, and who has most of it
        let mut groups: BTreeMap<u32, (BTreeMap<ff_content::ItemId, u32>, u64, Vec<PlayerId>)> = BTreeMap::new();
        for id in e.round.inside_players() {
            let Some(group) = e.round.group(id) else { continue };
            let goods = e.round.found(id, &self.carried());
            // uncapped: whoever carries most is who they come after
            let found = self.worth(&goods, &BTreeSet::new(), chest);
            let all = groups.entry(group).or_default();
            // the first in the list is who has most
            if all.2.is_empty() || found > all.1 {
                all.1 = found;
                all.2.insert(0, id);
            } else {
                all.2.push(id);
            }
            for (item, n) in goods {
                let sum = all.0.entry(item).or_default();
                *sum = sum.saturating_add(n);
            }
        }
        let left = (e.round.ends().saturating_mul(STEPS_PER_TICK)).saturating_sub(self.step);
        let late = left < self.number("expedition_danger_late_seconds", 480) * STEPS_PER_SECOND;
        let from =
            [("expedition_danger_1_chests", 2), ("expedition_danger_2_chests", 4), ("expedition_danger_3_chests", 7)]
                .map(|(id, else_)| self.number(id, else_));
        let pause = |level: u8| {
            let every = self.number("expedition_danger_hunt_seconds", 150) * STEPS_PER_SECOND;
            if level >= MOST_DANGER {
                every * 2 / 3
            } else {
                every
            }
        };
        let old = e.alarm.groups.clone();
        let mut new = BTreeMap::new();
        let (mut told, mut hunts) = (vec![], vec![]);
        for (group, (goods, _, who)) in groups {
            let was = old.get(&group).copied().unwrap_or_default();
            let found = self.worth(&goods, &plain, chest);
            let mut level = from.iter().filter(|least| found >= **least * chest && found > 0).count() as u8;
            if late && level > 0 {
                level = (level + 1).min(MOST_DANGER);
            }
            let mut now = Danger { level, next: was.next };
            if level < 2 {
                // a short dip doesn't hold hunters off
                now.next = if was.next > self.step { was.next } else { 0 };
            } else if now.next == 0 {
                now.next = self.step + WARNING;
            } else if self.step >= now.next {
                now.next = self.step + pause(level);
                hunts.push((who[0], usize::from(level), who.clone()));
            }
            if level > was.level {
                told.push((who, Event::Danger { level, hunted: false }));
            }
            new.insert(group, now);
        }
        self.expedition.as_mut().expect("a round").alarm.groups = new;
        for (who, event) in told {
            who.into_iter().for_each(|id| self.tell(id, event.clone()));
        }
        for (most, hunters, who) in hunts {
            if self.send_hunters(most, hunters) {
                let level = self.danger(most);
                who.into_iter().for_each(|id| self.tell(id, Event::Danger { level, hunted: true }));
            }
        }
    }

    /// Sends some guards after a player. Says whether any go.
    fn send_hunters(&mut self, after: PlayerId, most: usize) -> bool {
        let Some(at) = self.players.get(after).map(|p| p.pos) else { return false };
        let Some(e) = &self.expedition else { return false };
        let same = |id: PlayerId| id == after || e.round.same_group(id, after);
        let hunting = e.alarm.minds.values().filter(|m| m.hunts.is_some_and(same)).count();
        let all: Vec<Pos> = e.round.inside_players().filter_map(|id| self.players.get(id)).map(|p| p.pos).collect();
        // where a guard would come from: where it stands, or its spot when it is down
        let mut from: Vec<(u64, PlayerId, Pos)> = self
            .guard_places()
            .filter_map(|(id, spot)| match e.guards.get(&id) {
                Some(g) => (g.after.is_none() && e.alarm.minds.get(&id).is_none_or(|m| m.hunts.is_none()))
                    .then_some((id, g.pos)),
                None => {
                    // from beyond that nobody makes out how one gets up
                    let unseen = |p: &Pos| {
                        let away = flat(*p, spot.pos);
                        away >= NEAR_MM && (away > 2 * NEAR_MM || !self.sees(*p, spot.pos))
                    };
                    all.iter().all(unseen).then_some((id, spot.pos))
                }
            })
            .map(|(id, pos)| (flat(pos, at), id, pos))
            .filter(|(away, ..)| *away <= FAR_MM)
            .collect();
        from.sort_unstable_by_key(|(away, id, _)| (*away, *id));
        from.truncate(most.min(MOST_HUNTERS.saturating_sub(hunting)));
        let some = !from.is_empty();
        for (_, id, pos) in from {
            let until = self.step + HUNT;
            let e = self.expedition.as_mut().expect("a round");
            let down = !e.guards.contains_key(&id);
            if down {
                e.guards.insert(id, Guard { pos, turn: 0, home: pos, after: None });
            }
            let mind = Mind { lead: Some(at), until, loose: until, hunts: Some(after), ..Mind::default() };
            e.alarm.minds.insert(id, mind);
            if down {
                self.arm_guard(id);
            }
        }
        some
    }

    /// Whether this can be the alarm of the round that the world holds.
    pub(crate) fn alarm_fits(&self, alarm: &Alarm) -> bool {
        let Some(e) = &self.expedition else { return false };
        let latest = self.step.saturating_add(3600 * STEPS_PER_SECOND);
        alarm.minds.iter().all(|(id, m)| {
            e.guards.contains_key(id) && crate::guards::sound(m, self.step, |p: Pos| self.map.inside(p.x, p.z))
        }) && alarm
            .groups
            .iter()
            .all(|(group, d)| *group < e.round.groups() && d.level <= MOST_DANGER && d.next <= latest)
            && alarm.chest <= 1 << 40
    }

    /// A place where somebody may leave is heard from afar.
    pub(crate) fn exit_heard(&mut self, at: Pos) {
        let far = self.number("expedition_exit_heard_mm", 45_000);
        // Whoever breaks off and begins again, or begins beside a mate, calls nobody else: two come to one place.
        let coming = self.expedition.iter().flat_map(|e| e.alarm.minds.values());
        let coming =
            coming.filter(|m| m.until > self.step && m.lead.is_some_and(|to| flat(to, at) <= self.far(SAME_EXIT_MM)));
        let more = MOST_TO_EXIT.saturating_sub(coming.count());
        self.alert(at, at, far, more, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guards::Kind;
    use ff_api::{Arrival, Command, ServerCommand, Size, TeamId, TripId};
    use ff_content::Content;
    use ff_terrain::{Blocks, Map, Pack, Place, Spot};
    use std::path::Path;
    use std::sync::Arc;

    /// A captain leaves a chest's worth, but only the first time it falls: hunters that are wound up again bring nothing.
    #[test]
    fn a_captain_pays_once() {
        let content = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
        let content = Arc::new(content);
        let map = Map::test_map(&content);
        let from = map.start(TeamId(1));
        let mut pack = Pack::read(&map.to_pack()).unwrap();
        pack.places.push(Place { kind: "entrance".into(), x: from.x, z: from.z });
        let spot = |kind: &str, z: i32| Spot {
            kind: kind.into(),
            place: "church".into(),
            tier: 4,
            pos: map.land().on_ground(from.x, from.z + z),
        };
        pack.blocks = Blocks::new(vec![], vec![], vec![spot("guard", 80_000), spot("chest", 5000)]).unwrap();
        let map = Arc::new(Map::from_pack(&content, &pack.write()).unwrap());
        let mut w = World::new(content.clone(), map.clone(), 7).unwrap();
        let server = |w: &mut World, command| w.apply(&Command::Server { command }).unwrap();
        server(&mut w, ServerCommand::Started { epoch: 1 });
        server(&mut w, ServerCommand::OpenRound { size: Size::Solo {} });
        let player = server(&mut w, ServerCommand::Join { name: "Ada".into(), team: TeamId(0) }).unwrap();
        let trip = TripId { home: 1, epoch: 1, counter: 1 };
        server(&mut w, ServerCommand::Admit { group: vec![Arrival { player, trip, goods: Default::default() }] });

        let captain = w.guards().next().unwrap().0;
        assert_eq!(w.guard_kind(captain), Kind::Captain);
        for _ in 0..2 {
            w.died(captain);
            assert_eq!((w.guards().count(), w.dropped().count()), (0, 1));
            assert!(w.imbalance().is_empty());
            let again = World::from_sections(content.clone(), map.clone(), &w.sections()).unwrap();
            assert_eq!(again.sections(), w.sections());
            assert!(w.send_hunters(player, 1));
            assert_eq!(w.guard_kind(captain), Kind::Captain);
        }
    }

    /// A great heap of plain goods never brings the worst danger, also when two share it; what is rare counts fully.
    #[test]
    fn a_heap_of_plain_goods_is_no_vault_prize() {
        let content = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
        let content = Arc::new(content);
        let map = Map::test_map(&content);
        let from = map.start(TeamId(1));
        let mut pack = Pack::read(&map.to_pack()).unwrap();
        pack.places.push(Place { kind: "entrance".into(), x: from.x, z: from.z });
        let spot = Spot { kind: "chest".into(), place: "church".into(), tier: 4, pos: from };
        pack.blocks = Blocks::new(vec![], vec![], vec![spot]).unwrap();
        let map = Arc::new(Map::from_pack(&content, &pack.write()).unwrap());
        let mut w = World::new(content.clone(), map, 7).unwrap();
        let server = |w: &mut World, command| w.apply(&Command::Server { command }).unwrap();
        server(&mut w, ServerCommand::Started { epoch: 1 });
        server(&mut w, ServerCommand::OpenRound { size: Size::Duo {} });
        let group: Vec<Arrival> = ["Ada", "Bo"]
            .iter()
            .enumerate()
            .map(|(n, name)| {
                let join = ServerCommand::Join { name: (*name).into(), team: TeamId(0) };
                let player = server(&mut w, join).unwrap();
                let trip = TripId { home: 1, epoch: 1, counter: n as u32 + 1 };
                Arrival { player, trip, goods: Default::default() }
            })
            .collect();
        let players: Vec<PlayerId> = group.iter().map(|a| a.player).collect();
        server(&mut w, ServerCommand::Admit { group });
        let loot = content.expedition_loot().unwrap();
        let plain = loot.crates().flat_map(|(.., c)| &c.goods).next().unwrap().0;
        for id in &players {
            let bag = w.players.bag_mut(*id).unwrap();
            *bag = ff_players::Bag::with_slots(vec![None; 200]);
            let stack = content.item(plain).unwrap().stack;
            let heap = ff_api::Stack { item: plain, amount: stack * 150 };
            bag.add(&content, &[heap]).unwrap();
        }
        w.step = 0;
        w.danger_grows();
        assert_eq!(w.danger(players[0]), 2);
        let goods: BTreeSet<_> = loot.crates().flat_map(|(.., c)| &c.goods).map(|(item, _)| *item).collect();
        let items = (0u16..).map(ff_content::ItemId).zip(&content.items);
        let (rare, best) = items.filter(|(id, _)| !goods.contains(id)).max_by_key(|(_, i)| i.value).unwrap();
        let bag = w.players.bag_mut(players[1]).unwrap();
        bag.add(&content, &[ff_api::Stack { item: rare, amount: best.stack * 20 }]).unwrap();
        w.danger_grows();
        assert_eq!(w.danger(players[0]), MOST_DANGER);
    }

    /// Times that no round can lead to are refused, or adding to them would stop the server.
    #[test]
    fn a_forged_alarm_is_refused() {
        let content = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
        let content = Arc::new(content);
        let map = Map::test_map(&content);
        let mut pack = Pack::read(&map.to_pack()).unwrap();
        let guard = Spot { kind: "guard".into(), place: "yard".into(), tier: 1, pos: map.start(TeamId(1)) };
        pack.blocks = Blocks::new(vec![], vec![], vec![guard]).unwrap();
        let map = Arc::new(Map::from_pack(&content, &pack.write()).unwrap());
        let mut w = World::new(content.clone(), map.clone(), 7).unwrap();
        for command in [ServerCommand::Started { epoch: 1 }, ServerCommand::OpenRound { size: Size::Solo {} }] {
            w.apply(&Command::Server { command }).unwrap();
        }
        let guard = w.guards().next().unwrap().0;
        for bad in [
            Mind { planned: u64::MAX, ..Mind::default() },
            Mind { until: u64::MAX, ..Mind::default() },
            Mind { back: u64::MAX, ..Mind::default() },
            Mind { loose: u64::MAX, ..Mind::default() },
        ] {
            w.expedition.as_mut().unwrap().alarm.minds.insert(guard, bad);
            assert!(World::from_sections(content.clone(), map.clone(), &w.sections()).is_err());
        }
        w.expedition.as_mut().unwrap().alarm.minds.insert(guard, Mind::default());
        assert!(World::from_sections(content.clone(), map.clone(), &w.sections()).is_ok());
    }
}
