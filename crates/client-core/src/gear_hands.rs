//! The keys of gear, docs/plan/GEAR.md: what one press does, from what is worn, how far it is wound and what the player
//! looks at. The server says whether it is allowed; here only the wish is put together.

use crate::hands::{enters, parcel_at};
use ff_base::Pos;
use ff_hands::REACH;
use ff_protocol::ArmSeen;
use crate::{Client, View};
use ff_api::{ArmAct, EntityId, GearAct, Piece, PlayerCommand, WindAct, CARRIED_MATES};
use ff_content::{ItemId, Spring, Sprung, Worn};

/// The place of the feet in `ff_content::PLACES`.
const FEET: u8 = 5;

/// What a worn piece is, as the content counts it.
fn worn(view: &View, piece: &Piece) -> Worn {
    let mut base = ff_combat::base_names(&view.content, piece.item, piece.parts);
    if base.is_empty() {
        base.extend(view.content.item(piece.item).map(|i| format!("base_{}", i.id)));
    }
    Worn { item: piece.item, base, works: piece.works }
}

impl View {
    /// The own pieces that are on and have a spring, by their places.
    pub(crate) fn springs(&self) -> impl Iterator<Item = (&Piece, Spring)> {
        let on = self.kit.on.iter().filter_map(|(_, tag)| self.pieces.iter().find(|p| p.works.tag == *tag));
        on.filter_map(|p| Some((p, self.content.spring(&worn(self, p))?)))
    }

    /// How fast the feet make somebody walk, in percent. The same number that the world counts with.
    pub(crate) fn feet_pct(&self) -> u32 {
        let tag = self.kit.on.iter().find(|(place, _)| *place == FEET).map(|(_, tag)| *tag);
        let piece = tag.and_then(|tag| self.pieces.iter().find(|p| p.works.tag == tag));
        piece.map_or(100, |p| self.content.spring_run_pct(&worn(self, p)))
    }
}

fn wind(act: WindAct) -> PlayerCommand {
    PlayerCommand::Gear { act: GearAct::Wind { act } }
}

impl Client {
    /// The key for winding. While winding it stops; else it winds the worn spring that is furthest from full.
    pub fn wind_key(&mut self) -> u32 {
        if self.view.kit.winding.is_some() {
            return self.send(wind(WindAct::Stop {}));
        }
        let left = self.view.springs().filter(|(p, s)| p.works.charge < s.turns);
        let next = left.min_by_key(|(p, s)| u32::from(p.works.charge) * 100 / u32::from(s.turns));
        let piece = next.map(|(p, _)| p.works.tag);
        piece.map_or(0, |piece| self.send(wind(WindAct::Begin { piece })))
    }

    /// The key that lets a spring go: the gauntlet if it is wound, else the greaves. 0 when neither is.
    pub fn loose_key(&mut self) -> u32 {
        let of = |kind| self.view.springs().find(|(p, s)| s.kind == kind && p.works.charge > 0);
        let next = of(Sprung::Gauntlet).or_else(|| of(Sprung::Greaves));
        let piece = next.map(|(p, _)| p.works.tag);
        piece.map_or(0, |piece| self.send(wind(WindAct::Loose { piece })))
    }
}

/// The goods that are heads of the arm.
const HEADS: [&str; 3] = ["arm_hook", "arm_claw", "arm_drill"];
/// A mate is looked at within so much around their middle, and up to this high.
const BODY_MM: i32 = 500;
const TALL_MM: i32 = 1800;

/// What the player looks at, as far as the arm cares.
#[derive(Clone, Copy, Default)]
struct Aim {
    /// Where the look ends.
    point: Option<Pos>,
    /// Something built.
    built: Option<EntityId>,
    /// A parcel or a heap.
    parcel: Option<EntityId>,
    /// One of the own team.
    mate: Option<EntityId>,
}

fn arm(act: ArmAct) -> PlayerCommand {
    PlayerCommand::Gear { act: GearAct::Arm { act } }
}

/// What the arm key asks for with this head.
fn wish(head: &str, seen: &ArmSeen, aim: Aim) -> Option<PlayerCommand> {
    let act = match head {
        "arm_hook" if seen.hook.is_some() => ArmAct::LetGo {},
        "arm_hook" => ArmAct::Hook { at: aim.point? },
        "arm_claw" if seen.holds.is_some() => ArmAct::LetGo {},
        "arm_claw" => ArmAct::Claw { entity: aim.parcel.or(aim.mate).or(aim.built)? },
        "arm_drill" if seen.drills.is_some() => ArmAct::LetGo {},
        "arm_drill" => ArmAct::Drill { entity: aim.built? },
        _ => return None,
    };
    Some(arm(act))
}

/// The mate that the look meets first.
fn mate_at(view: &View, eye: [f64; 3], way: [f64; 3]) -> Option<EntityId> {
    let mates = view.others.iter().filter(|o| o.team == view.team);
    let met = mates.filter_map(|o| {
        let feet = Pos::new(o.feet[0] as i32, o.feet[1] as i32, o.feet[2] as i32);
        let (low, high) = (Pos::new(-BODY_MM, 0, -BODY_MM), Pos::new(BODY_MM, TALL_MM, BODY_MM));
        let far = enters(feet.plus(low), feet.plus(high), eye, way, REACH)?;
        Some((far, EntityId(CARRIED_MATES + o.player.0)))
    });
    met.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, mate)| mate)
}

impl Client {
    fn aim(&self) -> Aim {
        let Some((eye, way)) = self.looking() else { return Aim::default() };
        let view = &self.view;
        let hit = view.hands.scene.aim(&*view.land, eye, way, REACH);
        Aim {
            point: self.pointed_at(),
            built: hit.and_then(|h| h.entity),
            parcel: parcel_at(view, eye, way, hit.map(|h| h.distance)),
            mate: mate_at(view, eye, way),
        }
    }

    /// The key of the tool arm: hook, take up or drill what is looked at, or let go. Gives the number of the wish, 0
    /// when there is nothing to ask for.
    pub fn arm_key(&mut self) -> u32 {
        let head = self.view.kit.arm.head.and_then(|h| self.view.content.item(h));
        let command = head.and_then(|h| wish(&h.id, &self.view.kit.arm, self.aim()));
        command.map_or(0, |c| self.send(c))
    }

    /// The key that changes the head: the next one that is in the bag, or was on last, and after all of them none.
    pub fn arm_next_head(&mut self) -> u32 {
        let content = &self.view.content;
        let on = self.view.kit.arm.head;
        let heads: Vec<ItemId> = HEADS.iter().filter_map(|n| content.find_item(n)).collect();
        let after = on.and_then(|h| heads.iter().position(|x| *x == h)).map_or(0, |n| n + 1);
        let there = |h: &&ItemId| self.view.count(**h) > 0 || self.view.kit.arm_before == Some(**h);
        let next = heads[after.min(heads.len())..].iter().find(there).copied();
        if next.is_none() && on.is_none() {
            return 0;
        }
        self.send(arm(ArmAct::Head { head: next }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_asks_for_what_the_head_can_do() {
        let (point, built, parcel) = (Pos::new(1, 2, 3), EntityId(4), EntityId(5));
        let aim = Aim { point: Some(point), built: Some(built), parcel: Some(parcel), mate: None };
        let idle = ArmSeen::default();
        assert_eq!(wish("arm_hook", &idle, aim), Some(arm(ArmAct::Hook { at: point })));
        assert_eq!(wish("arm_claw", &idle, aim), Some(arm(ArmAct::Claw { entity: parcel })));
        assert_eq!(wish("arm_drill", &idle, aim), Some(arm(ArmAct::Drill { entity: built })));
        let busy = ArmSeen { hook: Some(point), holds: Some(parcel), drills: Some(built), ..idle };
        for head in HEADS {
            assert_eq!(wish(head, &busy, aim), Some(arm(ArmAct::LetGo {})), "{head}");
            assert_eq!(wish(head, &idle, Aim::default()), None, "{head} at the sky");
        }
    }
}
