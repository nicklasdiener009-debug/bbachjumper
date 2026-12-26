//! What a guest is told of gear, docs/plan/GEAR.md: each message whole, and only when it differs from the last one of
//! its kind.

use ff_api::{Mix, PlayerId, TeamId, Works};
use ff_base::Pos;
use ff_protocol::{
    ArmSeen, CloudSeen, GearLook, GearNews, GearSight, PieceLook, ServerMessage, VatSeen, MOST_DRESSED, MOST_GEAR_SEEN,
};
use ff_world::{Kit, World};

/// What others see of gear is looked at so often, in ticks.
const SIGHT_EVERY_TICKS: u64 = 5;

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
        (player, team): (PlayerId, TeamId),
        tick: u64,
        sees: impl Fn(TeamId, Pos) -> bool,
    ) -> Vec<ServerMessage> {
        let news = changed(&mut self.news, own(world, player, team), nothing());
        let mut out: Vec<_> = news.into_iter().map(|news| ServerMessage::GearNews { news }).collect();
        // a flask in the air is gone before the next look, so it is followed closely
        let flies = world.brews().clouds.iter().any(|c| c.state == 0);
        if self.sights.is_empty() || flies || (tick + u64::from(player.0)).is_multiple_of(SIGHT_EVERY_TICKS) {
            let empty = seen(world, player, team, |_, _| false, false);
            let sights = changed(&mut self.sights, seen(world, player, team, sees, true), empty);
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

/// Without `all`, what is so everywhere: nothing.
fn seen(world: &World, me: PlayerId, team: TeamId, sees: impl Fn(TeamId, Pos) -> bool, all: bool) -> Vec<GearSight> {
    let looks = world.bodies().filter(|(id, p)| *id == me || sees(p.team, p.pos));
    let looks = looks.filter(|_| all).filter_map(|(id, _)| look_of(world, id));
    let dressed = world.cloths().dressed.iter().filter(|id| {
        let built = world.building().get(**id);
        built.is_some_and(|b| matches!(&b.shape, ff_building::Shape::Block { pos, .. } if sees(b.team, *pos)))
    });
    let base = |mix: &Mix| mix.parts.first().copied().unwrap_or(0);
    let clouds = world.brews().clouds.iter();
    let clouds = clouds.filter(|c| (c.state != 1 || c.team == team) && sees(c.team, c.at));
    vec![
        GearSight::Looks { list: looks.take(MOST_GEAR_SEEN).collect() },
        GearSight::Cloths {
            of: world.cloths().of.iter().filter(|_| all).map(|(t, c)| (*t, *c)).take(64).collect(),
            dressed: dressed.copied().take(MOST_DRESSED).collect(),
        },
        GearSight::Clouds {
            list: clouds
                .take(MOST_GEAR_SEEN)
                .map(|c| CloudSeen {
                    team: c.team,
                    base: base(&c.mix),
                    at: c.at,
                    speed: c.speed,
                    state: c.state,
                    until: c.until,
                    radius_mm: c.radius,
                })
                .collect(),
        },
    ]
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
                cloth: part("cloth"),
                dye: part("dye"),
            }
        })
        .collect();
    let kit = world.fights().kit(id);
    let arm = kit.and_then(|k| k.arm.head);
    // only the hook says by itself where it is; the rest is for `kit/arm.rs` to tell
    let hook = kit.and_then(|k| k.arm.hook);
    let special = |p: &PieceLook| p.place > 3 || p.lost > 0 || p.whole < 3 || (p.shape, p.cloth, p.dye) != (0, 0, 0);
    (arm.is_some() || pieces.iter().any(special)).then(|| GearLook {
        player: id,
        pieces,
        arm,
        arm_does: if hook.is_some() { 2 } else { 0 },
        arm_at: hook.unwrap_or_default(),
        arm_goods: None,
    })
}
