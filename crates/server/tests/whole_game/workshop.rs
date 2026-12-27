use super::*;

#[derive(Clone, Copy)]
struct Block {
    entity: EntityId,
    id: MachineId,
    pos: Pos,
    turn: u8,
}

impl Run {
    pub(super) fn machine(&self, name: &str) -> MachineId {
        self.c.find_machine(name).unwrap()
    }

    pub(super) fn floor(&self, x: i32, z: i32, size: Pos) -> Pos {
        let b = Box3::standing(Pos::new(x, 0, z), size, 0);
        let y = [b.low.x, x, b.high.x]
            .into_iter()
            .flat_map(|x| [b.low.z, z, b.high.z].map(|z| self.map.height(x, z)))
            .max()
            .unwrap();
        Pos::new(x, y, z)
    }

    fn place(&mut self, id: MachineId, x: i32, z: i32) -> Block {
        self.oriented(id, x, z, 0)
    }

    fn oriented(&mut self, id: MachineId, x: i32, z: i32, turn: u8) -> Block {
        let c = self.c.clone();
        let m = c.machine(id).unwrap();
        self.stock(self.player, &m.build_cost);
        let pos = self.floor(x, z, m.size);
        let cmd = Cmd::Place { kind: BuildKind::Machine { id }, pos, turn: QuarterTurn::new(turn) };
        println!("placing {} at {pos:?} from {:?}", m.id, self.feet());
        self.act(cmd);
        let entity = self.raised();
        self.built.insert(id);
        Block { entity, id, pos, turn }
    }

    fn remove(&mut self, b: Block) {
        self.stock(self.player, &[]);
        let aisle = self.feet();
        let far = b.id == self.machine("cistern") && aisle.distance(b.pos) > 25000;
        let corner = Pos::new(aisle.x, aisle.y, b.pos.z + 2000);
        if far {
            self.walk(corner, 500);
            self.walk(Pos::new((b.pos.x + aisle.x) / 2, aisle.y, corner.z), 500);
        }
        self.act(Cmd::Remove { entity: b.entity });
        if far {
            self.walk(corner, 500);
            self.walk(aisle, 500);
        }
    }

    fn line(&mut self, name: &str, from: PortRef, to: PortRef) {
        let kind = self.c.find_transport(name).unwrap();
        let plan = self.game.world.building().plan_line(&self.c, &*self.map, TEAM, kind, from, to, &[]).unwrap();
        self.stock(self.player, &plan.cost);
        self.act(Cmd::PlaceLine { kind, from, to, via: vec![] });
    }

    fn liquid(&mut self, b: Block, item: ItemId, index: usize) -> Block {
        self.tank(b, item, index, Flow::In)
    }

    fn tank(&mut self, b: Block, item: ItemId, index: usize, flow: Flow) -> Block {
        let feeding = flow == Flow::In;
        let c = self.c.clone();
        let ports = &c.machine(b.id).unwrap().ports;
        let mut ins = ports.iter().enumerate().filter(|(_, p)| p.kind == PortKind::Pipe && p.flow == flow);
        let count = ins.clone().count();
        let (port, p) = ins.nth(index).unwrap();
        let tank = self.machine("cistern");
        let (out, q) = c.machine(tank).unwrap().ports.iter().enumerate().find(|(_, p)| p.flow != flow).unwrap();
        let offset = if count < 2 {
            0
        } else if index == 0 {
            -2000
        } else {
            2000
        };
        let sign = if b.turn == 0 { 1 } else { -1 };
        let x = b.pos.x + sign * (p.pos.x - q.pos.x + offset);
        let z = b.pos.z + sign * (p.pos.z - q.pos.z + if feeding { -4500 } else { 4500 });
        let aisle = self.feet();
        let far = aisle.distance(Pos::new(x, aisle.y, z)) > 25000;
        let corner = Pos::new(aisle.x, aisle.y, z + 2000);
        let side = Pos::new((aisle.x + x) / 2, aisle.y, z + 2000);
        if far {
            self.walk(corner, 500);
            self.walk(side, 500);
        }
        let tank = self.oriented(tank, x, z, b.turn);
        let machine_port = PortRef { entity: b.entity, port: port as u8 };
        let tank_port = PortRef { entity: tank.entity, port: out as u8 };
        if feeding {
            assert!(self.made.contains(&item));
            self.game.world.stock_tank(tank.entity, item);
            self.line("pipe_1", tank_port, machine_port);
        } else {
            self.line("pipe_1", machine_port, tank_port);
            self.step(120);
            let held = self.game.world.factory().view(&c, tank.entity).unwrap().inside;
            assert!(
                held.iter().any(|s| s.item == item && s.amount > 0),
                "no {} from {}: {held:?}",
                c.item(item).unwrap().id,
                c.machine(b.id).unwrap().id
            );
        }
        if far {
            self.walk(corner, 500);
            self.walk(aisle, 500);
        }
        tank
    }

    fn put(&mut self, b: Block, item: ItemId, amount: u32) {
        self.stock(self.player, &[(item, amount)]);
        self.act(Cmd::Put { entity: b.entity, item, amount });
    }

    fn shaft(&self, b: Block, dir: i32) -> PortRef {
        let ports = &self.c.machine(b.id).unwrap().ports;
        let port = ports
            .iter()
            .position(|p| p.kind == PortKind::Shaft && p.out.quarter_turns(b.turn).x.signum() == dir)
            .unwrap();
        PortRef { entity: b.entity, port: port as u8 }
    }

    // Stand in the aisle between the driven machine to the west and its engine.
    fn power(&mut self, b: Block, engine: &str) -> Vec<Block> {
        let c = self.c.clone();
        let id = self.machine(engine);
        let m = c.machine(id).unwrap();
        let load = c.machine(b.id).unwrap();
        let x = b.pos.x + load.size.x / 2 + 8000 + m.size.x / 2;
        let gen = self.place(id, x, b.pos.z);
        let mut blocks = vec![gen];

        let drive = ["shaft_3", "shaft_2", "shaft_1"]
            .into_iter()
            .find(|s| {
                let t = c.find_transport(s).unwrap();
                self.game.world.progress().team(TEAM).unwrap().may_build_transport(t)
                    && self.available(&c.transport(t).unwrap().build_cost)
            })
            .unwrap();
        self.line(drive, self.shaft(gen, -1), self.shaft(b, 1));
        for &(item, _) in &m.needs {
            blocks.push(self.liquid(gen, item, 0));
        }
        if let Some(f) = m.fuels.first() {
            let i = c.item(f.item).unwrap();
            if i.form == Form::Liquid {
                blocks.push(self.liquid(gen, f.item, 0));
            } else {
                self.put(gen, f.item, i.stack);
            }
        }
        blocks
    }

    // A portal is rated above even one great engine. Add an oil engine
    // facing the other way across its second shaft.
    fn auxiliary(&mut self, b: Block) {
        let c = self.c.clone();
        let id = self.machine("oil_engine");
        let oil = c.machine(id).unwrap();
        let corner = self.yard.plus(Pos::new(0, 0, -7000));
        self.walk(corner, 500);
        let x = b.pos.x - c.machine(b.id).unwrap().size.x / 2 - 4000;
        self.walk(Pos::new(x, 0, corner.z), 500);
        let gen = self.oriented(id, x - 4000 - oil.size.x / 2, b.pos.z, 2);
        self.line("shaft_2", self.shaft(gen, 1), self.shaft(b, -1));
        let tank = self.liquid(gen, oil.fuels[0].item, 0);
        self.step(180);
        let power = self.game.world.factory().power(b.entity).unwrap();
        assert!(power.supply >= u64::from(c.machine(b.id).unwrap().power_w));
        self.remove(tank);
        self.remove(gen);
        self.walk(corner, 500);
        self.walk(self.yard, 500);
    }

    /// The nearest level and empty ground on a site where a recipe that ripens in one country only, or only high up,
    /// comes out right: where `workshop` finds its yard.
    pub(super) fn ripening_place(&mut self, id: MachineId, recipe: RecipeId) -> Pos {
        let (c, map) = (self.c.clone(), self.map.clone());
        let r = c.recipe(recipe).unwrap();
        let half = c.machine(id).unwrap().size.x / 2;
        let mut spots = vec![];
        for site in (0..map.sites()).filter_map(|s| map.site(ff_api::SiteId(s))) {
            let far = i32::from(site.radius_m) / 16;
            for (dx, dz) in (-far..=far).flat_map(|x| (-far..=far).map(move |z| (x * 16_000, z * 16_000))) {
                let at = map.land().on_ground(site.x + dx, site.z + dz);
                // The machine stands beside the yard: near a border that can be another country.
                let country = |x| map.country(x, at.z);
                let right = r.region.is_none_or(|n| {
                    let id = Some(&*c.regions[usize::from(n)].id);
                    country(at.x) == id && country(at.x - 4000 - half) == id
                }) && r.from_mm.is_none_or(|from| at.y >= from + 1000);
                if right && dx.abs().max(dz.abs()) < i32::from(site.radius_m) * 700 {
                    spots.push(at);
                }
            }
        }
        spots.sort_by_key(|p| p.distance(self.yard));
        let level = |p: &Pos| {
            let wide = half + 4000;
            let middle = p.plus(Pos::new(-4000 - half, 0, 0));
            let mut free = true;
            let low = middle.plus(Pos::new(-wide, -5000, -wide));
            map.land()
                .standing(&Box3 { low, high: middle.plus(Pos::new(wide, 9000, wide)) }, &mut |_, _, _| free = false);
            free && (-2..=2)
                .flat_map(|x| (-2..=2).map(move |z| (x * wide / 2, z * wide / 2)))
                .all(|(x, z)| map.height(middle.x + x, middle.z + z).abs_diff(p.y) < 1000)
                && map.deposits().all(|(_, d)| d.pos.distance(middle) > 20_000)
        };
        let near = spots.into_iter().filter(level).take(30).find(|p| self.try_walk(*p, 500));
        near.unwrap_or_else(|| panic!("no place for {} from {:?}", r.id, self.feet()))
    }

    // Use a fresh machine so leftover outputs cannot fake a success.
    pub(super) fn workshop(&mut self, id: MachineId, recipe: Option<RecipeId>) {
        let c = self.c.clone();
        let m = c.machine(id).unwrap();
        let r = recipe.map(|i| c.recipe(i).unwrap());
        println!("{} {}", m.id, r.map_or("", |r| &r.id));
        self.walk(self.yard, 500);
        let b = self.place(id, self.yard.x - 4000 - m.size.x / 2, self.yard.z);
        let entity = b.entity;
        let mut blocks = vec![b];
        let watts = r.and_then(|r| r.power_w).unwrap_or(m.power_w);
        if watts > 0 || m.stores_kj > 0 {
            let engine = ["horse_mill", "coal_engine", "oil_engine", "great_engine"]
                .into_iter()
                .find(|name| c.machine(self.machine(name)).unwrap().generates_w >= watts)
                .unwrap_or("great_engine");
            blocks.extend(self.power(b, engine));
        }
        if let Some(r) = r {
            self.act(Cmd::SetRecipe { entity, recipe });
            let mut pipe = 0;
            for &(item, n) in &r.inputs {
                if c.item(item).unwrap().form == Form::Solid {
                    self.put(b, item, n);
                } else {
                    blocks.push(self.liquid(b, item, pipe));
                    pipe += 1;
                }
            }
            let output = r.outputs[0].0;
            let made = |game: &Game| game.world.factory().flows().get(&output).map_or(0, |f| f.made);
            let before = made(&self.game);
            // A clamp burns by itself and has no engine.
            let engine = blocks.get(1).filter(|_| watts > 0 || m.stores_kj > 0).copied();
            let clinker = c.find_item("clinker").unwrap();
            for _ in 0..r.ticks * 2 + 200 {
                self.step(ff_base::STEPS_PER_TICK);
                if let Some(engine) = engine.filter(|_| self.game.world.tick().is_multiple_of(100)) {
                    let motor = c.machine(engine.id).unwrap();
                    let fuel = motor.fuels[0].item;
                    let v = self.game.world.factory().view(&c, engine.entity).unwrap();
                    let stock = |item| v.inside.iter().filter(|s| s.item == item).map(|s| s.amount).sum::<u32>();
                    if stock(clinker) > 0 {
                        self.stock(self.player, &[]);
                        self.act(Cmd::Take { entity: engine.entity, item: clinker, amount: stock(clinker) });
                        self.made.insert(clinker);
                    }
                    if c.item(fuel).unwrap().form == Form::Solid && stock(fuel) < 10 {
                        self.put(engine, fuel, 50);
                    }
                    if let Some(&(item, _)) = motor.needs.first() {
                        let tank = blocks[2];
                        if self.game.world.factory().view(&c, tank.entity).unwrap().inside.is_empty() {
                            self.remove(tank);
                            blocks[2] = self.liquid(engine, item, 0);
                        }
                    }
                }
                if self.game.world.tick().is_multiple_of(10) && made(&self.game) > before {
                    break;
                }
            }
            let view = self.game.world.factory().view(&c, entity).unwrap();
            assert!(made(&self.game) > before, "{}: {:?} {:?}", r.id, view.state, view.inside);
            for &(item, n) in &r.outputs {
                assert!(
                    view.inside.iter().any(|s| s.item == item && s.amount >= n),
                    "{}: {:?} {:?} {:?}",
                    r.id,
                    view.state,
                    view.inside,
                    view.power_pct
                );
                self.made.insert(item);
                if c.item(item).unwrap().form == Form::Solid {
                    self.stock(self.player, &[]);
                    self.act(Cmd::Take { entity, item, amount: n });
                }
            }
            let liquids = r.outputs.iter().filter(|(i, _)| c.item(*i).unwrap().form == Form::Liquid);
            for (index, &(item, _)) in liquids.enumerate() {
                blocks.push(self.tank(b, item, index, Flow::Out));
            }
            self.ran.insert(recipe.unwrap());
        } else if watts > 0 || m.stores_kj > 0 {
            self.step(180);
            let supply = self.game.world.factory().power(entity).unwrap().supply;
            assert!(supply > 0, "{}", m.id);
            if supply < u64::from(watts) {
                self.auxiliary(b);
            }
            let v = self.game.world.factory().view(&c, entity).unwrap();
            assert_eq!(v.power_pct, 100, "{}", m.id);
            assert!(self.game.world.factory().powered(entity), "{}", m.id);
        }
        for block in blocks.into_iter().rev() {
            self.remove(block);
        }
    }
}

impl Run {
    pub(super) fn dig(&mut self, id: MachineId) {
        let c = self.c.clone();
        let m = c.machine(id).unwrap();
        let resource = *m
            .extracts
            .iter()
            .min_by_key(|&&r| {
                self.map
                    .surface_deposits()
                    .filter(|(_, d)| d.resource == r)
                    .map(|(_, d)| d.pos.distance(self.yard))
                    .min()
            })
            .unwrap();
        self.extract(id, resource);
    }

    pub(super) fn extract(&mut self, id: MachineId, resource: ff_content::ResourceId) {
        let c = self.c.clone();
        let m = c.machine(id).unwrap();
        let item = c.resource(resource).unwrap().item;
        let engine = if m.power_w <= c.machine(self.machine("horse_mill")).unwrap().generates_w {
            "horse_mill"
        } else {
            "windmill"
        };
        let gen = self.machine(engine);
        let mut deposits: Vec<_> = self
            .map
            .surface_deposits()
            .filter(|(_, d)| d.resource == resource && self.game.world.owner(d.site).is_none_or(|t| t == TEAM))
            .map(|(_, d)| d.pos)
            .collect();
        deposits.sort_by_key(|p| p.distance(self.feet()));
        // If a cliff defeats the walker, return to the last save and
        // walk to another deposit. Only keep a fully traversed path.
        let save = self.game.sections();
        let at = deposits
            .into_iter()
            .find(|&at| {
                let x = at.x + m.size.x / 2 + 4000;
                let mill_x = x + 4000 + c.machine(gen).unwrap().size.x / 2;
                for (id, middle) in [(id, at.x), (gen, mill_x)] {
                    let p = self.floor(middle, at.z, c.machine(id).unwrap().size);
                    if self.map.site_at(middle, at.z) != self.map.site_at(at.x, at.z)
                        || self
                            .game
                            .world
                            .building()
                            .may_stand(&c, &*self.map, &[], &BuildKind::Machine { id }, p, 0, false)
                            .is_err()
                    {
                        return false;
                    }
                }
                if self.try_walk(Pos::new(x, at.y, at.z), 500) {
                    return true;
                }
                self.game = Game::from_sections(c.clone(), self.map.clone(), save.clone()).unwrap();
                false
            })
            .unwrap();
        println!("{} at {at:?}", m.id);

        let b = self.place(id, at.x, at.z);
        let blocks = self.power(b, engine);
        self.step(600);
        let v = self.game.world.factory().view(&c, b.entity).unwrap();
        assert!(v.inside.iter().any(|s| s.item == item && s.amount > 0), "{}: {:?} {:?}", m.id, v.state, v.inside);
        if c.item(item).unwrap().form == Form::Liquid {
            let tank = self.tank(b, item, 0, Flow::Out);
            self.remove(tank);
        }
        self.made.insert(item);
        for block in blocks.into_iter().rev() {
            self.remove(block);
        }
        self.remove(b);
    }

    pub(super) fn wheel(&mut self, id: MachineId) {
        let c = self.c.clone();
        let m = c.machine(id).unwrap();
        let mut best = None;
        for dx in (-1500..=1500).step_by(4) {
            for dz in (-1500..=1500).step_by(4) {
                let x = self.yard.x + dx * 1000;
                let z = self.yard.z + dz * 1000;
                if self.map.land().water(x, z).is_none() {
                    continue;
                }
                let pos = self.floor(x, z, m.size);
                if best.is_some_and(|p: Pos| p.distance(self.yard) <= pos.distance(self.yard)) {
                    continue;
                }
                if self.map.turns_a_wheel(&Box3::standing(pos, m.size, 0))
                    && self
                        .game
                        .world
                        .building()
                        .may_stand(&self.c, &*self.map, &[], &BuildKind::Machine { id }, pos, 0, false)
                        .is_ok()
                {
                    best = Some(pos);
                }
            }
        }
        let p = best.unwrap();
        self.walk(p.plus(Pos::new(-6000, 0, 0)), 700);
        let b = self.place(id, p.x, p.z);
        let bench = self.machine("shaping_bench");
        let at = self.place(bench, p.x - m.size.x / 2 - 8000 - self.c.machine(bench).unwrap().size.x / 2, p.z);
        self.line("shaft_1", self.shaft(b, -1), self.shaft(at, 1));
        self.saw(at);
        self.remove(at);
        self.remove(b);
    }

    // Some engines become available a stage before a recipe needs that much power.
    pub(super) fn drive_bench(&mut self, engine: &str) {
        self.walk(self.yard, 500);
        let bench = self.machine("shaping_bench");
        let at = self.place(bench, self.yard.x - 4000 - self.c.machine(bench).unwrap().size.x / 2, self.yard.z);
        let blocks = self.power(at, engine);
        self.saw(at);
        for b in blocks.into_iter().rev() {
            self.remove(b);
        }
        self.remove(at);
    }

    fn saw(&mut self, at: Block) {
        let recipe = self.c.find_recipe("plank").unwrap();
        let r = self.c.recipe(recipe).unwrap().clone();
        self.act(Cmd::SetRecipe { entity: at.entity, recipe: Some(recipe) });
        for (i, n) in r.inputs {
            self.put(at, i, n);
        }
        self.step(600);
        assert!(self
            .game
            .world
            .factory()
            .view(&self.c, at.entity)
            .unwrap()
            .inside
            .iter()
            .any(|s| s.item == r.outputs[0].0));
    }
}
