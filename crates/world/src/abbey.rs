//! Reaching for a chest or a heap: walls and spots belong to the pack.
use crate::{
    commands::{Who, HAND_REACH_MM},
    World,
};
use ff_api::{Box3, PlayerId, Refusal, Solids};
use ff_base::Pos;
use ff_building::{Kind, Shape};
use ff_content::RecipeId;
use ff_terrain::Spot;

/// From where one stands to a bench's side.
const BENCH_REACH_MM: u64 = 5000;

impl World {
    pub fn guard_spots(&self) -> impl Iterator<Item = &Spot> {
        self.map.blocks().spots.iter().filter(|s| self.expedition.is_some() && s.kind == "guard")
    }

    /// Can a hand get from where somebody stands to a thing there?
    pub(crate) fn reaches(&self, player: PlayerId, pos: Pos, at: Pos) -> Result<(), Refusal> {
        if at.distance(pos) > self.arm(player, HAND_REACH_MM) {
            return Err(Refusal::TooFar {});
        }
        // Keep the whole reach clear of walls, including those between adjacent rooms.
        let reach = Box3 {
            low: Pos::new(pos.x.min(at.x), pos.y.min(at.y) + 1, pos.z.min(at.z)),
            high: Pos::new(
                pos.x.max(at.x) + 1,
                pos.y.max(at.y) + ff_players::body(pos, self.factor(player)).high.y - pos.y,
                pos.z.max(at.z) + 1,
            ),
        };
        let mut blocked = false;
        self.cleared().solids(&reach, &mut |b| blocked |= reach.overlaps(b));
        if blocked {
            return Err(Refusal::Blocked {});
        }
        Ok(())
    }

    /// Some things are made by hand only near their bench: one of the player's own team, within a few steps.
    pub(crate) fn at_its_bench(&self, who: &Who, recipe: RecipeId) -> Result<(), Refusal> {
        let Some(bench) = self.content.recipe(recipe).and_then(|r| r.hand_at) else { return Ok(()) };
        // A full-size hand can't use a small bench.
        // Whoever is not as large as the land: a small player, and the clockwork apprentice.
        if self.factor(who.id) > 1 {
            return Err(Refusal::OnlySmall {});
        }
        if self.content.balance.get("craft_at_bench").is_none_or(|v| *v == 0) {
            return Ok(());
        }
        let half = self.content.machine(bench).map_or(0, |m| u64::from(m.size.x.max(m.size.z).unsigned_abs()) / 2);
        let near = self.building.of_team(who.team, Kind::Machine(bench)).any(|e| {
            matches!(self.building.get(e).map(|b| &b.shape),
                Some(Shape::Block { pos, .. }) if pos.distance(who.pos) <= half + self.arm(who.id, BENCH_REACH_MM))
        });
        if near {
            Ok(())
        } else {
            Err(Refusal::TooFar {})
        }
    }
}
