//! What somebody gathers with, worked out from what is nearest: the server only says that they gather.

use crate::Client;
use ff_api::{Box3, GATHER_REACH_MM};
use ff_base::Pos;
use ff_content::{ItemId, ToolKind};
use ff_protocol::Doing;

/// In the order of the sounds of `PlayerCommand.Mine`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gathers {
    Pick,
    Axe,
    Spade,
    Sickle,
    Shears,
    Bucket,
}

fn tool_for(resource: &str) -> Gathers {
    match resource {
        _ if resource.ends_with("_grove") => Gathers::Axe,
        "clay_vein" | "sand_vein" => Gathers::Spade,
        _ if resource.ends_with("_field") => Gathers::Sickle,
        _ if resource.ends_with("_pasture") => Gathers::Shears,
        "water_spring" | "rock_oil_seep" => Gathers::Bucket,
        _ => Gathers::Pick,
    }
}

fn whole([x, y, z]: [f64; 3]) -> Pos {
    Pos::new(x as i32, y as i32, z as i32)
}

impl Client {
    /// What it sounds like: bare hands don't sound like an axe or a pickaxe.
    pub fn heard_gathering(&self, feet: [f64; 3], in_hand: Option<ItemId>) -> Gathers {
        match self.gathers_with(feet) {
            Gathers::Axe if in_hand.is_none() => Gathers::Sickle,
            Gathers::Pick if in_hand.is_none() => Gathers::Spade,
            with => with,
        }
    }

    /// For somebody who stands here, in mm: by the nearest deposit within reach, or else the nearest tree or rock.
    pub fn gathers_with(&self, feet: [f64; 3]) -> Gathers {
        let at = whole(feet);
        let flat = |p: &Pos| Pos::new(p.x, at.y, p.z).distance(at);
        let level = ff_api::Ground::storey(&**self.land(), at);
        let here = |p: Pos| ff_api::Ground::storey(&**self.land(), p) == level;
        let nearest = self.land().deposits().filter(|(_, ore)| here(ore.pos)).min_by_key(|(_, ore)| flat(&ore.pos));
        let within = nearest.filter(|(_, ore)| flat(&ore.pos) <= GATHER_REACH_MM);
        let is = within.and_then(|(_, ore)| self.content().resources.get(usize::from(ore.resource.0)));
        is.map(|r| tool_for(&r.id)).or_else(|| self.tool_for_standing(at)).unwrap_or(Gathers::Axe)
    }

    /// The tool for the tree or rock nearest to this place, within arm's reach.
    pub fn tool_for_standing(&self, at: Pos) -> Option<Gathers> {
        let far = |d: i32| Pos::new(at.x + d, at.y + d, at.z + d);
        let mut nearest: Option<(u64, Gathers)> = None;
        self.land().land().standing(&Box3 { low: far(-3000), high: far(3000) }, &mut |kind, foot, _| {
            let away = foot.distance(at);
            let gives = self.content().felled(&kind.name).map(|(item, _)| item);
            if let Some(item) = gives.filter(|_| nearest.is_none_or(|(n, _)| away < n)) {
                // What is only ever felled comes from no grove or vein, and is wood.
                let from = self.content().resources.iter().find(|r| r.item == item);
                nearest = Some((away, from.map_or(Gathers::Axe, |r| tool_for(&r.id))));
            }
        });
        nearest.map(|(_, tool)| tool)
    }

    /// The number of the header for what somebody does. Felling and breaking rock with a tool have their own.
    pub(crate) fn doing_shown(&self, doing: Doing, in_hand: Option<ItemId>) -> u32 {
        let tool = in_hand.and_then(|i| self.content().item(i)).and_then(|i| i.tool);
        match (doing, tool.map(|t| t.kind)) {
            (Doing::Gathering {}, Some(ToolKind::Axe)) => 9,
            (Doing::Gathering {}, Some(ToolKind::Pick)) => 10,
            _ => doing.number().into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_gathered_has_its_tool() {
        let of = ["iron_ore_vein", "oak_log_grove", "sand_vein", "flax_field", "wool_pasture", "water_spring"];
        assert_eq!(of.map(|r| tool_for(r) as usize), [0, 1, 2, 3, 4, 5]);
    }
}
