//! The keys of gear, docs/plan/GEAR.md: what they wish for follows from what is worn and how far it is wound.

use crate::{Client, View};
use ff_api::{GearAct, Piece, PlayerCommand, WindAct};
use ff_content::{Spring, Sprung, Worn};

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
