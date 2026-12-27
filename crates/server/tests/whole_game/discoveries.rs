use super::*;
use ff_base::Rng;
use ff_content::{ClockId, UnlockId};
use ff_world::{Goal, Progress};
use std::collections::BTreeSet;

/// So many times round all clocks at most.
const ROUTES: usize = 24;
/// So many rounds are played on paper before one is walked.
const PLANS: u64 = 400;

/// What to keep at each of these clocks, or to leave all, so that most is seen that isn't covered yet.
fn best_round(c: &Content, from: &Progress, clocks: &[ClockId], covered: &BTreeSet<UnlockId>) -> Vec<Option<UnlockId>> {
    let mut best = (0, vec![None; clocks.len()]);
    for plan in 0..PLANS {
        let (mut rng, mut p) = (Rng::new(plan, "a round of the clocks"), from.clone());
        let mut picks = vec![];
        for &clock in clocks {
            let goods = c.clock(clock).unwrap().goods.iter().copied().collect();
            p.give(c, TEAM, Goal::Clock(clock), &goods).unwrap();
            let drawings = p.drawings(TEAM, clock).to_vec();
            let new = drawings.iter().find(|u| !covered.contains(u));
            // One of four times it leaves them all.
            let pick = new.or_else(|| drawings.get(rng.below(4) as usize)).copied();
            if let Some(unlock) = pick {
                p.keep_drawing(c, TEAM, clock, unlock).unwrap();
            }
            picks.push(pick);
        }
        let new = p.team(TEAM).unwrap().unlocked().difference(covered).count();
        if new > best.0 {
            best = (new, picks);
        }
    }
    best.1
}

impl Run {
    // Coverage is the union of real play from the same ending save. Only
    // assertions share the results. Each route starts with its own inventory,
    // permissions and record of which goods it can draw from bulk stock.
    pub(super) fn explore(&mut self) {
        let map = self.map.clone();
        let c = self.c.clone();
        let save = self.game.sections();
        let stock = self.made.clone();
        let mut covered = self.game.world.progress().team(TEAM).unwrap().unlocked().clone();
        let missing = |covered: &BTreeSet<_>| {
            let lacks = |u: &&ff_content::Unlock| !covered.contains(&c.find_unlock(&u.id).unwrap());
            c.unlocks.iter().filter(lacks).map(|u| u.id.clone()).collect::<Vec<_>>()
        };
        // Old workshops and wrecks favour plans: a complete search at each one, by
        // index in the generated map, until there is no plan left to find.
        let sites: Vec<_> = map.old_machines().collect();
        for i in [7, 23, 34, 16, 22, 49, 28, 44, 5, 11, 17, 39, 8, 33, 9, 54, 20, 43, 1, 2, 3, 4] {
            let known = self.game.world.progress().team(TEAM).unwrap().unlocked();
            if !missing(known).iter().any(|u| u.starts_with("plan_")) {
                break;
            }
            let p = sites[i];
            self.walk(Pos::new(p.x, map.height(p.x, p.z), p.z), 7500);
            self.step((c.balance["blueprint_search_seconds"] as u64 + 1) * ff_base::STEPS_PER_SECOND);
            assert!(self.game.world.hunt(TEAM).unwrap().searched.contains(&(p.x, p.z)));
        }
        covered.extend(self.game.world.progress().team(TEAM).unwrap().unlocked());
        // What the plans teach is made too.
        self.walk(self.yard, 500);
        self.work();
        println!("after search {}", covered.len());
        // The same circuit in either direction. A clock offers different
        // drawings depending on those already kept, so each round is planned first.
        let circuit = [
            "pilgrim",
            "wreckers",
            "shepherds",
            "echo",
            "masons",
            "red_vat",
            "bleachers",
            "harvest",
            "flax",
            "quicksilver",
            "wax",
            "pitch",
            "drowned",
            "silkworm",
            "foresters",
            "beacon",
        ];
        for route in 0..ROUTES {
            if missing(&covered).is_empty() {
                break;
            }
            self.game = Game::from_sections(c.clone(), map.clone(), save.clone()).unwrap();
            self.made = stock.clone();
            let mut order = circuit;
            let reverse = route % 2 == 1;
            if reverse {
                order.reverse();
            }
            let ids = order.map(|name| c.find_clock(&format!("{name}_clock")).unwrap());
            let picks = best_round(&c, self.game.world.progress(), &ids, &covered);
            for (name, pick) in order.into_iter().zip(picks) {
                let clock = c.find_clock(&format!("{name}_clock")).unwrap();
                let p = c.clock(clock).unwrap();
                // The direct way back crosses a cliff.
                if reverse && name == "wreckers" {
                    self.walk(Pos::new(0, 0, 1000000), 20000);
                }
                self.walk(Pos::new(p.x, map.height(p.x, p.z), p.z), 16000);
                for &(item, amount) in &p.goods {
                    self.stock(self.player, &[(item, amount)]);
                    self.act(Cmd::GiveForClock { clock, bonus: 0, item, amount });
                }
                if let Some(unlock) = pick {
                    self.act(Cmd::KeepDrawing { clock, unlock });
                }
            }
            self.walk(self.yard, 500);
            self.work();
            covered.extend(self.game.world.progress().team(TEAM).unwrap().unlocked());
            println!("after route {route}: {} {}", covered.len(), self.ran.len());
        }
        let missing = missing(&covered);
        assert!(missing.is_empty(), "{missing:?}");
        let never = c.recipes.iter().filter(|r| !self.ran.contains(&c.find_recipe(&r.id).unwrap())).map(|r| &r.id);
        assert_eq!(never.collect::<Vec<_>>(), Vec::<&String>::new());
    }
}
