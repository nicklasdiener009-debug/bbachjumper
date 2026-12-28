//! The own flasks: which one the throw key takes. docs/plan/GEAR.md, package D.

use crate::Client;
use ff_api::{BrewAct, GearAct, Piece, PlayerCommand};

impl Client {
    /// The filled flasks that the player carries.
    pub fn flasks(&self) -> impl Iterator<Item = &Piece> + '_ {
        let flask = self.view.content.find_item("flask");
        self.view.pieces.iter().filter(move |p| Some(p.item) == flask)
    }

    /// The one that is thrown next: the chosen one, or the first if that one is used up.
    pub fn flask(&self) -> Option<&Piece> {
        let chosen = self.view.kit.flask;
        self.flasks().find(|p| p.works.tag == chosen).or_else(|| self.flasks().next())
    }

    /// Takes the one after the chosen one.
    pub fn next_flask(&mut self) {
        let now = self.flask().map(|p| p.works.tag);
        let after = self.flasks().skip_while(|p| Some(p.works.tag) != now).nth(1);
        self.view.kit.flask = after.or_else(|| self.flasks().next()).map_or(0, |p| p.works.tag);
    }

    /// Throws it where the player looks, or lays it at their feet.
    pub(crate) fn flask_command(&self, lay: bool) -> Option<PlayerCommand> {
        let piece = self.flask()?.works.tag;
        let pitch = i32::from(self.view.look_up) * i32::from(ff_protocol::LOOK_UP_DEGREES) * 1000;
        let act = if lay { BrewAct::Lay { piece } } else { BrewAct::Throw { piece, yaw: 0, pitch } };
        Some(PlayerCommand::Gear { act: GearAct::Brew { act } })
    }
}

impl Client {
    /// The pages of the team's recipe book.
    pub fn recipes(&self) -> &[(u8, (String, ff_api::Mix))] {
        &self.view.kit.book
    }

    /// What the server told of this Blending Vat.
    pub fn vat(&self, entity: ff_api::EntityId) -> Option<&ff_protocol::VatSeen> {
        self.view.kit.vats.iter().find(|v| v.vat == entity)
    }

    /// Takes the flask with this tag for the throw key.
    pub fn pick_flask(&mut self, tag: u16) {
        self.view.kit.flask = tag;
    }
}

/// As `ff-world` has it.
const BENCH_REACH_MM: u64 = 5000;

impl Client {
    /// Whether something that is made by hand at a bench can be made where the player stands. The server's rule:
    /// a bench of the own team within a few steps.
    pub fn bench_near(&self, recipe: &str) -> bool {
        let content = &self.view.content;
        let bench = content.find_recipe(recipe).and_then(|r| content.recipe(r)).and_then(|r| r.hand_at);
        let Some(bench) = bench else { return true };
        if content.balance.get("craft_at_bench").is_none_or(|v| *v == 0) {
            return true;
        }
        let half = content.machine(bench).map_or(0, |m| u64::from(m.size.x.max(m.size.z).unsigned_abs()) / 2);
        let here = self.view.walker.pos;
        self.building().of_team(self.view.team, ff_building::Kind::Machine(bench)).any(|e| {
            matches!(self.building().get(e).map(|b| &b.shape),
                Some(ff_building::Shape::Block { pos, .. }) if pos.distance(here) <= half + BENCH_REACH_MM)
        })
    }

    pub fn is_vat(&self, here: ff_api::EntityId) -> bool {
        let vat = self.view.content.find_machine("blending_vat");
        matches!(self.building().get(here).map(|b| &b.shape),
            Some(ff_building::Shape::Block { kind: ff_api::BuildKind::Machine { id }, .. }) if Some(*id) == vat)
    }
}

impl Client {
    /// Flasks in the air, lying and burst, as far as the server told.
    pub fn clouds(&self) -> &[ff_protocol::CloudSeen] {
        &self.view.kit.clouds
    }
}
