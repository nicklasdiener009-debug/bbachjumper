use super::*;

/// So many times round all clocks at most.
const ROUTES: usize = 40;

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
        // Old workshops and wrecks favour plans. Visit by index in the
        // generated map, and stay for a complete search at each one.
        let sites: Vec<_> = map.old_machines().collect();
        for i in [7, 23, 34, 16, 22, 49, 28, 44, 5, 11, 17, 39, 8, 33, 9, 54, 20, 43] {
            let p = sites[i];
            self.walk(Pos::new(p.x, map.height(p.x, p.z), p.z), 7500);
            self.step((c.balance["blueprint_search_seconds"] as u64 + 1) * ff_base::STEPS_PER_SECOND);
            assert!(self.game.world.hunt(TEAM).unwrap().searched.contains(&(p.x, p.z)));
        }
        covered.extend(self.game.world.progress().team(TEAM).unwrap().unlocked());
        println!("after search {}", covered.len());
        // The same circuit in either direction. A clock offers different
        // drawings depending on those already kept. Whoever sees one that no
        // route has kept takes it; the other choices differ from route to route.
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
        let missing = |covered: &std::collections::BTreeSet<_>| {
            let lacks = |u: &&ff_content::Unlock| !covered.contains(&c.find_unlock(&u.id).unwrap());
            c.unlocks.iter().filter(lacks).map(|u| u.id.clone()).collect::<Vec<_>>()
        };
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
            for (n, name) in order.into_iter().enumerate() {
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
                let drawings = self.game.world.progress().drawings(TEAM, clock);
                let new = drawings.iter().find(|u| !covered.contains(u));
                // One of four times it leaves them all.
                let Some(&unlock) = new.or_else(|| drawings.get((route * 7 + route / 4 + n * 3) % 4)) else { continue };
                self.act(Cmd::KeepDrawing { clock, unlock });
                covered.insert(unlock);
            }
            self.walk(self.yard, 500);
            self.work();
            covered.extend(self.game.world.progress().team(TEAM).unwrap().unlocked());
            println!("after route {route}: {} {}", covered.len(), self.ran.len());
        }
        let missing = missing(&covered);
        assert!(missing.is_empty(), "{missing:?}");
        assert_eq!(self.ran.len(), c.recipes.len());
    }
}
