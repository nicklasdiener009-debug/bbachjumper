//! The water that comes up in the halls of some expeditions: who is told of it, and who drowns.

use crate::guards::is_guard;
use crate::World;
use ff_api::{Audience, Event, PlayerId};
use ff_base::{STEPS_PER_SECOND, STEPS_PER_TICK};
use ff_terrain::FloodRules;

/// So long before the water comes everybody is told, in seconds.
const WARNING: u64 = 60;
/// How far above the feet somebody breathes.
const MOUTH_MM: i32 = 1500;
const CHEST: u8 = 1;

impl World {
    /// Once every tick. How high the water stands follows from the time, so nothing of it is saved.
    pub(crate) fn flood_rises(&mut self) {
        let Some(e) = &self.expedition else { return };
        let step = self.step.saturating_sub(e.round.began() * STEPS_PER_TICK);
        if !step.is_multiple_of(STEPS_PER_SECOND) {
            return;
        }
        let rules = FloodRules::of(&self.content);
        let floods = self.map.floods(&rules);
        for (part, flood) in (0u8..).zip(&floods) {
            for seconds in [WARNING, 0] {
                if step + seconds * STEPS_PER_SECOND == flood.from {
                    self.events.push((Audience::World {}, Event::FloodRises { part, seconds: seconds as u16 }));
                }
            }
        }
        if floods.iter().all(|f| step < f.from) {
            return;
        }
        let under = |(id, p): (PlayerId, &ff_players::Player)| {
            let mut water = floods.iter().filter(|f| f.holds(p.pos.x, p.pos.z)).filter_map(|f| f.level(step, &rules));
            let inside = !p.put_away && !is_guard(id) && e.round.pocket(id).is_some();
            (inside && water.any(|w| w > p.pos.y.saturating_add(MOUTH_MM))).then_some(id)
        };
        let under: Vec<PlayerId> = self.players.all().filter_map(under).collect();
        let pct = self.number("expedition_drown_pct", 6) as i64;
        under.into_iter().filter(|_| pct > 0).for_each(|id| self.drowns(id, pct));
    }

    /// Takes so many percent of a whole life, and the last of it, too.
    fn drowns(&mut self, who: PlayerId, pct: i64) {
        let Some((place, mut body)) = self.meet(who) else { return };
        let Some(at) = self.players.get(who).map(|p| p.pos) else { return };
        // a blow takes ten times its damage from a life of a thousand times the number
        let damage = self.fights.rules().life * pct;
        body.life = (body.life - damage * 10).max(0);
        body.alive = body.life > 0;
        if let Some((g, i)) = place {
            self.fights.groups[g].fight.fighters[i] = body;
        }
        self.fights.note(who, &body, self.step);
        // no armour wears from it, and whoever waits at the way out goes on waiting
        let nobody = PlayerId(0);
        let struck = Event::Struck { by: nobody, who, part: CHEST, damage: damage.try_into().unwrap_or(0), pos: at };
        self.events.push((Audience::Place { pos: at }, struck));
        if !body.alive {
            self.events.push((Audience::Place { pos: at }, Event::Fell { who, by: nobody }));
            self.died(who, ff_api::LOST_DROWNED);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_api::{Arrival, Command, PlayerCommand, ServerCommand, Size, TeamId, TripId};
    use ff_content::Content;
    use ff_terrain::{Blocks, Map, Pack, Place, Spot};
    use std::sync::Arc;

    /// Ada and Bob come in where it floods first, with an exit there. Ada has five planks.
    fn round() -> (World, [PlayerId; 2]) {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
        let content = Arc::new(Content::load(&folder).unwrap());
        let map = Map::test_map(&content);
        let mut pack = Pack::read(&map.to_pack()).unwrap();
        let places = [("entrance", 0, 0), ("exit", 1000, 0), ("flood_from", 1500, -1500), ("flood_to", -1500, 1500)];
        pack.places.extend(places.map(|(kind, x, z)| Place { kind: kind.into(), x, z }));
        let far = Spot { kind: "chest".into(), place: "yard".into(), tier: 1, pos: map.land().on_ground(0, 200_000) };
        pack.blocks = Blocks::new(vec![], vec![], vec![far]).unwrap();
        let map = Arc::new(Map::from_pack(&content, &pack.write()).unwrap());
        let mut w = World::new(content.clone(), map, 7).unwrap();
        let mut server = |command| w.apply(&Command::Server { command }).unwrap();
        server(ServerCommand::Started { epoch: 1 });
        server(ServerCommand::OpenRound { size: Size::Solo {} });
        let both =
            ["Ada", "Bob"].map(|name| server(ServerCommand::Join { name: name.into(), team: TeamId(0) }).unwrap());
        for (n, player) in (1..).zip(both) {
            let trip = TripId { home: 1, epoch: 1, counter: n };
            let goods = [(content.find_item("plank").unwrap(), 5)].into();
            server(ServerCommand::Admit { group: vec![Arrival { player, trip, goods }] });
        }
        (w, both)
    }

    fn run(w: &mut World, seconds: u64) {
        (0..seconds * STEPS_PER_SECOND).for_each(|_| w.advance());
    }

    /// The part of the whole life that is left, in percent.
    fn life(w: &World, who: PlayerId) -> i64 {
        w.meet(who).map_or(0, |(_, f)| f.life / (w.fights.rules().life * 10))
    }

    #[test]
    fn the_water_comes_when_told_and_drowns_who_stays() {
        let (mut w, [ada, bob]) = round();
        let told = |w: &mut World| {
            let all = w.take_events_with_audience().into_iter();
            all.filter(|(_, e)| matches!(e, Event::FloodRises { .. })).map(|(_, e)| e).collect::<Vec<_>>()
        };
        run(&mut w, 1379);
        assert_eq!(told(&mut w), []);
        run(&mut w, 2);
        assert_eq!(told(&mut w), [Event::FloodRises { part: 0, seconds: 60 }]);
        run(&mut w, 60);
        assert_eq!(told(&mut w), [Event::FloodRises { part: 0, seconds: 0 }]);
        // 2.6 m in 240 s: it is over the mouth after 138 s
        run(&mut w, 130);
        assert_eq!(life(&w, ada), 100);
        run(&mut w, 18);
        assert!((50..90).contains(&life(&w, ada)), "{}", life(&w, ada));
        let mut again = World::from_sections(w.content.clone(), w.map.clone(), &w.sections()).unwrap();
        // the way out takes ten seconds and still works
        for w in [&mut w, &mut again] {
            w.apply(&Command::Player { player: ada, command: PlayerCommand::Exit {} }).unwrap();
            run(w, 25);
            let events = w.take_events_with_audience();
            // the drowned is told why, and what stayed below; the one who got out is not
            let told: Vec<_> = events
                .iter()
                .filter_map(|(who, e)| match (who, e) {
                    (Audience::Player { player }, Event::TripLost { why, goods }) => {
                        Some((*player, *why, goods.iter().map(|(_, n)| *n).sum::<u32>()))
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(told, [(bob, ff_api::LOST_DROWNED, 5)]);
            let (home, lost): (Vec<_>, Vec<_>) = events
                .into_iter()
                .filter_map(|(who, e)| match (who, e) {
                    (Audience::Player { player }, Event::TripOver { out }) => Some((player, out)),
                    _ => None,
                })
                .partition(|(_, out)| *out);
            assert_eq!((home, lost), (vec![(ada, true)], vec![(bob, false)]));
            assert_eq!(w.imbalance(), []);
        }
        assert!(w.sections() == again.sections());
        assert_eq!(w.dropped().map(|(_, p)| p.amount).sum::<u32>(), 5);
    }
}
