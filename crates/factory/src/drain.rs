//! Before liquid would be lost with a recipe or with what is taken down, it goes into joined tanks with room: over
//! the pipes that are there, never through a pump, not higher than the pipes push by themselves, and never into a
//! tank or pipes of another liquid.

use crate::node::{balance, What};
use crate::site::{held, is_solid, ports_of, Built, Site};
use ff_api::{EntityId, PortRef};
use ff_content::{Content, Flow, ItemId, PortKind};
use std::collections::BTreeMap;

/// What the moves planned so far take up: what is still free in each tank that gets something, and of which
/// liquid each body of pipes that gets something is then.
#[derive(Default)]
pub(crate) struct Room {
    tanks: BTreeMap<u32, (ItemId, u32)>,
    bodies: BTreeMap<u32, ItemId>,
}

/// So many litres of this liquid from one thing into one tank.
pub(crate) struct Move {
    from: u32,
    to: u32,
    item: ItemId,
    litres: u32,
}

impl Site {
    /// The lowest end of a pipe of this main at this opening, in millimetres.
    fn low_end(&self, pipes: &[EntityId], spot: PortRef) -> i64 {
        let ends = pipes.iter().filter_map(|pipe| match self.built.get(pipe) {
            Some(Built::Pipe { from, to, heights, .. }) => Some([(*from, heights.0), (*to, heights.1)]),
            _ => None,
        });
        let here = ends.flatten().filter(|(port, _)| self.spot(*port) == spot);
        here.map(|(_, high)| i64::from(high)).min().unwrap_or(0)
    }

    /// Where the liquids of this node would go. What fits nowhere is left out.
    pub(crate) fn drain_moves(&self, content: &Content, from: u32, going: &[EntityId], room: &mut Room) -> Vec<Move> {
        let node = &self.nodes[from];
        let liquids = self.liquids(content, from);
        if liquids.is_empty() {
            return vec![];
        }
        let push = balance(content, "pipe_push_cm").map(|cm| i64::from(cm) * 10);
        let made: Vec<ItemId> = match &node.what {
            What::Works(w) => w.outputs.iter().filter(|p| p.liquid).map(|p| p.item).collect(),
            What::Engine(e) => e.outputs.iter().filter(|p| p.liquid).map(|p| p.item).collect(),
            _ => vec![],
        };
        let openings: Vec<(PortRef, Option<Flow>)> = match node.what.tank() {
            Some(_) => vec![(self.spot(PortRef { entity: node.entity, port: 0 }), None)],
            None => (0u8..)
                .zip(ports_of(content, node.kind))
                .filter(|(_, p)| p.kind == PortKind::Pipe)
                .map(|(port, p)| (PortRef { entity: node.entity, port }, Some(p.flow)))
                .collect(),
        };
        let mut moves = vec![];
        for (&item, &amount) in &liquids {
            let mut left = u32::try_from(amount).unwrap_or(u32::MAX);
            let side = if made.contains(&item) { Flow::Out } else { Flow::In };
            let alone = liquids.keys().filter(|i| made.contains(i) == made.contains(&item)).count() == 1;
            for &(spot, flow) in &openings {
                let Some(main) = self.main_of(spot) else { continue };
                // By what the tanks hold now, which is saved and the same in every copy.
                let body = self.body_at(spot);
                let known = body.and_then(|b| room.bodies.get(&b).copied()).or_else(|| self.in_tanks(spot));
                // Pipes whose tanks are empty only where there is no doubt which liquid they are for.
                let fits = match known {
                    Some(there) => there == item,
                    None => flow.is_none() || (flow == Some(side) && alone),
                };
                if !fits {
                    continue;
                }
                let high = self.low_end(&main.pipes, spot);
                let mut tanks: Vec<(EntityId, u32)> = main
                    .spots
                    .iter()
                    .filter(|s| !going.contains(&s.entity) && s.entity != node.entity)
                    .filter(|s| push.is_none_or(|p| self.low_end(&main.pipes, **s) <= high + p))
                    .filter_map(|s| Some((s.entity, self.node(s.entity).ok()?)))
                    .collect();
                tanks.sort_unstable();
                for (_, to) in tanks {
                    let Some(tank) = self.nodes[to].what.tank() else { continue };
                    if tank.have > 0 && tank.item != item {
                        continue;
                    }
                    let free = room.tanks.entry(to).or_insert((item, tank.litres.saturating_sub(tank.have)));
                    let litres = if free.0 == item { free.1.min(left) } else { 0 };
                    if litres > 0 {
                        free.1 -= litres;
                        left -= litres;
                        moves.push(Move { from, to, item, litres });
                        if let Some(body) = body {
                            room.bodies.insert(body, item);
                        }
                    }
                }
            }
        }
        moves
    }

    /// Litres of liquid that stand in this node. What a run under way has taken is in the works already.
    pub(crate) fn liquids(&self, content: &Content, n: u32) -> BTreeMap<ItemId, u64> {
        let mut liquids = held(&self.nodes[n], false);
        liquids.retain(|item, _| !is_solid(content, *item));
        liquids
    }

    pub(crate) fn drain(&mut self, from: u32, moves: Vec<Move>) {
        for Move { from, to, item, litres } in moves {
            take_liquid(&mut self.nodes[from].what, item, litres);
            self.nodes[from].parked.retain(|_, n| *n > 0);
            if let Some(tank) = self.nodes[to].what.tank_mut() {
                tank.item = item;
                tank.have = tank.have.saturating_add(litres);
            }
            self.poured(to, item);
        }
        self.floor.clock.call(from, self.floor.clock.now + 1);
    }

    pub(crate) fn liquid_at_risk(
        &self,
        content: &Content,
        entity: EntityId,
        going: &[EntityId],
        room: &mut Room,
    ) -> Vec<(ItemId, u32, u32)> {
        let Ok(n) = self.node(entity) else { return vec![] };
        let moves = self.drain_moves(content, n, going, room);
        let of = |(item, amount): (ItemId, u64)| {
            let drains: u32 = moves.iter().filter(|m| m.item == item).map(|m| m.litres).sum();
            (item, drains, u32::try_from(amount).unwrap_or(u32::MAX).saturating_sub(drains))
        };
        self.liquids(content, n).into_iter().map(of).collect()
    }
}

/// Out of a machine or tank, wherever in it the liquid is. Liquid never waits among the parked goods of a belt.
fn take_liquid(what: &mut What, item: ItemId, litres: u32) {
    let mut left = litres;
    let mut from = |have: &mut u32| {
        let n = left.min(*have);
        *have -= n;
        left -= n;
    };
    match what {
        What::Works(w) => {
            w.outputs.iter_mut().filter(|p| p.item == item).for_each(|p| from(&mut p.have));
            w.inputs.iter_mut().filter(|p| p.item == item).for_each(|p| from(&mut p.have));
            w.feeds_mut().filter(|f| f.item == item).for_each(|f| from(&mut f.have));
        }
        What::Engine(e) => {
            e.outputs.iter_mut().filter(|p| p.item == item).for_each(|p| from(&mut p.have));
            e.parts_mut().filter(|p| p.item == item).for_each(|p| from(&mut p.have));
        }
        What::Store(s) if s.tank.item == item => from(&mut s.tank.have),
        What::Tank(t) if t.item == item => from(&mut t.have),
        _ => {}
    }
}
