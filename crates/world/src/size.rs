//! The two sizes of a player: a Millcap Bite makes small, `Grow` makes full size again.
//! docs/plan/INTERFACES.md, "Two scales".

use ff_api::{BodySize, Ground, PlayerId, Refusal, Solids};
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_content::{ItemId, TransportKind};
use ff_players::body;

use crate::commands::Who;
use crate::state::Foundations;
use crate::World;

/// The food that shrinks.
const BITE: &str = "millcap_bite";
/// How far around one looks for room to grow, in rings of half a body's width.
const RINGS: i32 = 16;

impl World {
    pub(crate) fn is_bite(&self, item: ItemId) -> bool {
        self.content.find_item(BITE) == Some(item)
    }

    pub(crate) fn is_small(&self, player: PlayerId) -> bool {
        self.players.get(player).is_some_and(|p| p.size == BodySize::Small)
    }

    /// Small where that matters: at a scale of 1 both sizes are the same body.
    pub(crate) fn is_tiny(&self, player: PlayerId) -> bool {
        self.scale() > 1 && self.is_small(player)
    }

    /// Nobody changes size in the air, in a saddle, with something heavy in their hands, or in a fight. In the air a
    /// jump would carry the small body many times as far, and growing would take the harm out of a fall.
    fn may_change_size(&self, id: PlayerId) -> Result<(), Refusal> {
        if self.players.motion(id).is_some_and(|m| m.up != 0 || m.y != 0) {
            return Err(Refusal::NotPossibleHere {});
        }
        if self.animals.aboard().any(|(player, ..)| player == id) {
            return Err(Refusal::NotWhileRiding {});
        }
        if let Some(mount) = self.animals.held_by(id).and_then(|e| self.animals.get(e)) {
            let hand_cart = self.content.transport(mount.kind).is_some_and(|t| t.kind == TransportKind::HandCart);
            return Err(if hand_cart { Refusal::NotWhileHauling {} } else { Refusal::NotWhileRiding {} });
        }
        if self.hours.raids.carries(id).is_some() || self.claw_holds(id) {
            return Err(Refusal::NotWhileHauling {});
        }
        let calm = self.number("size_calm_s", 10) * STEPS_PER_SECOND;
        if self.fights.has_fallen(id) || self.fights.hurt(id).is_some_and(|h| h.since + calm > self.step) {
            return Err(Refusal::NotWhileFighting {});
        }
        Ok(())
    }

    /// One Millcap Bite leaves the bag, and the body is small: the same bag, health, wounds, hunger and speed of a fall.
    pub(crate) fn eat_bite(&mut self, who: Who, item: ItemId) -> Result<(), Refusal> {
        if self.is_small(who.id) {
            return Err(Refusal::AlreadySmall {});
        }
        self.may_change_size(who.id)?;
        let bag = self.bag_with(who, |bag| bag.take(&vec![(item, 1)]))?;
        self.set_bag(who, bag);
        self.count(|b| &mut b.used, &[(item, 1)]);
        self.resize(who.id, BodySize::Small);
        Ok(())
    }

    /// Back to full size, free, where a full body fits. Nobody is pushed into or through anything.
    pub(crate) fn grow(&mut self, who: Who) -> Result<(), Refusal> {
        if !self.is_small(who.id) {
            return Err(Refusal::NotPossibleHere {});
        }
        self.may_change_size(who.id)?;
        if !self.room_to_grow(who.pos) {
            return Err(Refusal::NoRoomToGrow { clear: self.clear_place(who.pos) });
        }
        self.resize(who.id, BodySize::Tall);
        Ok(())
    }

    /// What the hands did with the reach of the other size stops.
    fn resize(&mut self, id: PlayerId, size: BodySize) {
        self.players.set_size(id, size);
        self.players.stop_mining(id);
        self.chops(id, None);
        self.let_cranks_of(id);
    }

    /// Whether a full-size body with its feet there is clear of the land and of everything built.
    fn room_to_grow(&self, feet: Pos) -> bool {
        let full = body(feet, self.scale());
        let mut free = true;
        let cleared = self.woods.cleared(&self.map);
        (&(&cleared, &self.building), &Foundations(&self.map)).solids(&full, &mut |b| free &= !b.overlaps(&full));
        // The land itself may rise under a wider body by no more than a step.
        let step = 400 * self.scale();
        let corners = [(full.low.x, full.low.z), (full.low.x, full.high.z), (full.high.x, full.low.z)];
        let mut corners = corners.into_iter().chain([(full.high.x, full.high.z), (feet.x, feet.z)]);
        free && corners.all(|(x, z)| self.map.floor(Pos { x, y: feet.y, z }) <= feet.y.saturating_add(step))
    }

    /// The nearest place around with room, on ground about as high.
    fn clear_place(&self, from: Pos) -> Option<Pos> {
        let apart = 300 * self.scale();
        let around = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)];
        let mut places = (1..=RINGS).flat_map(|ring| around.map(|(x, z)| (x * ring * apart, z * ring * apart)));
        places.find_map(|(x, z)| {
            let mut at = from.plus(Pos::new(x, 0, z));
            at.y = self.map.floor(at);
            let level = (i64::from(at.y) - i64::from(from.y)).abs() <= i64::from(2000 * self.scale());
            (level && self.room_to_grow(at)).then_some(at)
        })
    }
}
