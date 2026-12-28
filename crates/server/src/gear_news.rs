//! What a guest is told of gear, docs/plan/GEAR.md: each message whole, and only when it differs from the last one of
//! its kind.

use ff_api::{Mix, PlayerId, TeamId, Works};
use ff_base::Pos;
use ff_protocol::{
    ArmSeen, CloudSeen, GearLook, GearNews, GearSight, PieceLook, ServerMessage, VatSeen, MOST_GEAR_SEEN,
};
use ff_world::{Kit, World};
use std::collections::BTreeMap;

/// What others see of gear is looked at so often, in ticks.
const SIGHT_EVERY_TICKS: u64 = 5;

/// How everybody's gear looks in one step. What a piece comes to takes long to work out, so it is done once for all who
/// see it.
#[derive(Default)]
pub(crate) struct Looks {
    step: u64,
    of: BTreeMap<PlayerId, Option<GearLook>>,
}

impl Looks {
    fn of(&mut self, world: &World, id: PlayerId) -> Option<GearLook> {
        if self.step != world.step() {
            self.step = world.step();
            self.of.clear();
        }
        self.of.entry(id).or_insert_with(|| look_of(world, id)).clone()
    }
}

/// The last of each kind. Nothing: as for a client that has just come.
#[derive(Default)]
pub(crate) struct Told {
    news: Vec<GearNews>,
    sights: Vec<GearSight>,
}

/// Those of `now` that aren't what was told, one for each place. One that was never told is only told when it says
/// something, which is when it isn't its `empty`.
fn changed<T: Clone + PartialEq>(told: &mut Vec<T>, now: Vec<T>, empty: Vec<T>) -> Vec<T> {
    let before = if told.is_empty() { empty } else { std::mem::take(told) };
    let new = now.iter().zip(before).filter(|(now, before)| *now != before).map(|(now, _)| now.clone()).collect();
    *told = now;
    new
}

impl Told {
    /// `sees`: whether something of this team at this place is in sight.
    pub fn look(
        &mut self,
        world: &World,
        looks: &mut Looks,
        (player, team): (PlayerId, TeamId),
        tick: u64,
        sees: impl Fn(TeamId, Pos) -> bool,
    ) -> Vec<ServerMessage> {
        let news = changed(&mut self.news, own(world, player, team), nothing());
        let mut out: Vec<_> = news.into_iter().map(|news| ServerMessage::GearNews { news }).collect();
        // a flask in the air is gone before the next look, so it is followed closely
        let flies = world.brews().clouds.iter().any(|c| c.state == 0);
        let turn = (tick + u64::from(player.0)).is_multiple_of(SIGHT_EVERY_TICKS);
        if self.sights.is_empty() || flies || turn {
            let list = match self.sights.first() {
                Some(GearSight::Looks { list }) if !turn => list.clone(),
                _ => looks_seen(world, looks, player, &sees),
            };
            let now = vec![GearSight::Looks { list }, clouds_seen(world, team, &sees)];
            let empty = vec![GearSight::Looks { list: vec![] }, GearSight::Clouds { list: vec![] }];
            let sights = changed(&mut self.sights, now, empty);
            out.extend(sights.into_iter().map(|sight| ServerMessage::GearSight { sight }));
        }
        out
    }
}

/// What a client believes before it is told anything.
fn nothing() -> Vec<GearNews> {
    vec![
        GearNews::Kit { on: vec![], now: 0, tuned: Default::default() },
        GearNews::Found { reactions: vec![] },
        GearNews::Under { list: vec![] },
        GearNews::Winding { piece: None },
        GearNews::Arm { arm: ArmSeen::default() },
        GearNews::Recipes { book: vec![], vats: vec![] },
    ]
}

fn own(world: &World, player: PlayerId, team: TeamId) -> Vec<GearNews> {
    let none = Kit::default();
    let kit = world.fights().kit(player).unwrap_or(&none);
    let brews = world.brews();
    let book = brews.books.get(&team).into_iter().flatten();
    let vats = brews.vats.iter().filter(|(id, _)| world.building().get(**id).is_some_and(|b| b.team == team));
    vec![
        GearNews::Kit {
            on: kit.on.iter().map(|(place, tag)| (*place, *tag)).collect(),
            now: kit.now,
            tuned: world.fights().gear(player).tuned,
        },
        GearNews::Found { reactions: world.found_reactions(team).to_vec() },
        GearNews::Under { list: kit.under.iter().take(32).map(|u| (u.does, u.amount, u.until)).collect() },
        GearNews::Winding { piece: kit.winds.map(|w| (w.piece, w.next)) },
        GearNews::Arm {
            arm: ArmSeen {
                head: kit.arm.head,
                hook: kit.arm.hook,
                holds: kit.arm.holds,
                drills: kit.arm.drills.map(|d| d.0),
            },
        },
        GearNews::Recipes {
            book: book.map(|(page, r)| (*page, (r.name.clone(), r.mix.clone()))).collect(),
            vats: vats.take(MOST_GEAR_SEEN).map(|(id, v)| VatSeen { vat: *id, page: v.page, made: v.made }).collect(),
        },
    ]
}

fn looks_seen(world: &World, looks: &mut Looks, me: PlayerId, sees: impl Fn(TeamId, Pos) -> bool) -> Vec<GearLook> {
    let near = world.bodies().filter(|(id, p)| *id == me || sees(p.team, p.pos));
    near.filter_map(|(id, _)| looks.of(world, id)).take(MOST_GEAR_SEEN).collect()
}

fn clouds_seen(world: &World, team: TeamId, sees: impl Fn(TeamId, Pos) -> bool) -> GearSight {
    let base = |mix: &Mix| mix.parts.first().copied().unwrap_or(0);
    let clouds = world.brews().clouds.iter();
    let clouds = clouds.filter(|c| (c.state != 1 || c.team == team) && sees(c.team, c.at));
    let seen = clouds.take(MOST_GEAR_SEEN).map(|c| CloudSeen {
        team: c.team,
        base: base(&c.mix),
        at: c.at,
        speed: c.speed,
        state: c.state,
        until: c.until,
        radius_mm: c.radius,
        look: world.cloud_look(c),
    });
    GearSight::Clouds { list: seen.collect() }
}

/// `None` for gear that looks as it always has.
fn look_of(world: &World, id: PlayerId) -> Option<GearLook> {
    let rules = &world.content().gear;
    let pieces: Vec<PieceLook> = world
        .wears(id)
        .into_iter()
        .map(|(place, piece)| {
            let sockets = rules.pattern(piece.item).map_or(&[][..], |p| &p.sockets);
            let Works { parts, lost, .. } = piece.works;
            let part = |name: &str| sockets.iter().position(|s| s.takes == name).map_or(0, |n| parts[n]);
            PieceLook {
                place: place as u8,
                item: piece.item,
                lost,
                whole: world.wholeness(piece),
                shape: part("shape"),
                parts: if world.content().made(piece.item, 0).is_some() { piece.parts } else { 0 },
            }
        })
        .collect();
    let kit = world.fights().kit(id);
    let arm = kit.and_then(|k| k.arm.head);
    let (arm_does, arm_at, arm_goods) = world.arm_shown(id);
    let special = |p: &PieceLook| p.place > 3 || p.lost > 0 || p.whole < 3 || p.shape != 0;
    (arm.is_some() || pieces.iter().any(special)).then_some(GearLook {
        player: id,
        pieces,
        arm,
        arm_does,
        arm_at,
        arm_goods,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_api::{Command, ServerCommand};
    use std::sync::Arc;

    /// However many see somebody, how their gear looks is worked out once in a step.
    #[test]
    fn a_look_is_worked_out_once_for_all_who_see_it() {
        let c = Arc::new(ff_client_core::content().unwrap());
        let mut w = World::new(c.clone(), Arc::new(ff_terrain::Map::test_map(&c)), 1).unwrap();
        w.apply(&Command::Server { command: ServerCommand::Started { epoch: 1 } }).unwrap();
        let mut join = |name: &str| {
            let command = ServerCommand::Join { name: name.into(), team: TeamId(0) };
            w.apply(&Command::Server { command }).unwrap().unwrap()
        };
        let (ada, bo) = (join("Ada"), join("Bo"));
        let mut looks = Looks::default();
        let told = |w: &World, looks: &mut Looks, who| Told::default().look(w, looks, (who, TeamId(0)), 1, |_, _| true);
        assert!(told(&w, &mut looks, ada).is_empty(), "nobody wears anything special");
        assert_eq!(looks.of.len(), 2);
        // what one has worked out is what the other is told
        let look = GearLook {
            player: ada,
            pieces: vec![],
            arm: c.find_item("arm_hook"),
            arm_does: 0,
            arm_at: Pos::default(),
            arm_goods: None,
        };
        looks.of.insert(ada, Some(look.clone()));
        let sight = GearSight::Looks { list: vec![look] };
        assert_eq!(told(&w, &mut looks, bo), [ServerMessage::GearSight { sight }]);
        // and in the next step it is looked at anew
        w.advance();
        assert!(told(&w, &mut looks, bo).is_empty());
    }
}
