use super::*;

impl Run {
    fn move_for(&mut self, turn: u16, forward: i8, jump: bool, n: u64) {
        let command = Cmd::Move { right: Axis::new(0), forward: Axis::new(forward), turn, jump, sprint: true };
        self.game.carry_out(&Entry::Move { player: self.player, command }).unwrap();
        self.step(n);
    }

    // When the straight path hits a cliff or a tree, preview short runs using
    // the same collision and jumping rules as a player. Replay the way out.
    fn detour(&mut self, to: Pos) -> bool {
        // Wedged behind a tree on a slope, half a second brings nobody 2 m further: then it looks more closely.
        self.detour_by(to, 2000) || self.detour_by(to, 500)
    }

    fn detour_by(&mut self, to: Pos, grain: i32) -> bool {
        let distance = |p: Pos| p.distance(Pos::new(to.x, p.y, to.z));
        let start = distance(self.feet());
        let mut queue = std::collections::BinaryHeap::new();
        let mut seen = BTreeSet::new();
        let mut paths = vec![(self.feet(), self.game.world.players().motion(self.player).unwrap(), vec![])];
        queue.push((std::cmp::Reverse(start), 0usize));
        while let Some((_, k)) = queue.pop() {
            let (at, motion, path) = paths[k].clone();
            if distance(at) + 3000 < start || distance(at) < 1500 {
                for turn in path {
                    self.move_for(turn, 127, true, 30);
                }
                return true;
            }
            if paths.len() > 10000 {
                break;
            }
            for i in 0..8 {
                let turn = i * 8192;
                let input = ff_players::Input { forward: 127, turn, jump: true, sprint: true, right: 0, crouch: false };
                let (mut p, mut m) = (at, motion);
                for _ in 0..30 {
                    ff_players::walk(
                        1,
                        &mut p,
                        &mut m,
                        &input,
                        100,
                        &*self.map,
                        &(&*self.map, self.game.world.building()),
                    );
                }
                if !seen.insert((p.x / grain, p.z / grain)) {
                    continue;
                }
                let mut next = path.clone();
                next.push(turn);
                queue.push((std::cmp::Reverse(distance(p) + next.len() as u64 * 1800), paths.len()));
                paths.push((p, m, next));
            }
        }
        false
    }

    pub(super) fn walk(&mut self, to: Pos, near: i32) {
        assert!(self.try_walk(to, near), "stuck {:?} -> {to:?}", self.feet());
    }
    /// Straight there, and where a mountain is in the way, round it as somebody with a map would go.
    pub(super) fn try_walk(&mut self, to: Pos, near: i32) -> bool {
        if self.straight(to, near) {
            return true;
        }
        for _ in 0..3 {
            let Some(way) = self.way_over_land(to) else { return false };
            if way.into_iter().all(|p| self.straight(p, 2500)) && self.straight(to, near) {
                return true;
            }
        }
        false
    }

    /// Points a step or two apart that lead there, up only where it isn't too steep to climb.
    /// From the fold of a gully it starts at the nearest gentle ground that leads there.
    fn way_over_land(&self, to: Pos) -> Option<Vec<Pos>> {
        let (at, land) = (self.feet(), self.map.land());
        let around = (-6..=6).flat_map(|x| (-6..=6).map(move |z| (x * 2000, z * 2000)));
        let mut starts: Vec<_> = around.map(|(x, z)| land.on_ground(at.x + x, at.z + z)).collect();
        starts.retain(|p| land.slope(p.x, p.z) < 600);
        starts.sort_by_key(|p| p.distance(at));
        std::iter::once(at).chain(starts).find_map(|from| self.way_from(from, to))
    }

    fn way_from(&self, from: Pos, to: Pos) -> Option<Vec<Pos>> {
        const CELL: i32 = 2000;
        // A little less than the 45 degrees that somebody can climb. Down goes everywhere.
        const STEEP: i32 = 930;
        let land = self.map.land();
        let place = |(x, z): (i32, i32)| land.on_ground(x * CELL, z * CELL);
        let cell = |p: Pos| ((p.x + CELL / 2).div_euclid(CELL), (p.z + CELL / 2).div_euclid(CELL));
        let (start, end) = (cell(from), cell(to));
        let edge = -land.corner_mm() / CELL - 2;
        let left = |(x, z): (i32, i32)| {
            let (x, z) = (f64::from(x - end.0), f64::from(z - end.1));
            (x.hypot(z) * 100.0) as u64
        };
        let mut best = std::collections::HashMap::from([(start, (0u64, start))]);
        let mut open = std::collections::BinaryHeap::from([(std::cmp::Reverse(left(start)), start)]);
        let mut done = std::collections::HashSet::new();
        while let Some((_, at)) = open.pop() {
            if at == end {
                let mut way = vec![];
                let mut back = at;
                while back != start {
                    way.push(place(back));
                    back = best[&back].1;
                }
                way.push(from);
                way.reverse();
                return Some(way);
            }
            if !done.insert(at) {
                continue;
            }
            let gone = best[&at].0;
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let next = (at.0 + dx, at.1 + dz);
                if next.0.abs() > edge || next.1.abs() > edge || done.contains(&next) {
                    continue;
                }
                let part = |n: i32| (at.0 * CELL + dx * n * CELL / 3, at.1 * CELL + dz * n * CELL / 3);
                let steepest = (0..=3).map(|n| land.slope(part(n).0, part(n).1)).max().unwrap();
                if steepest > STEEP && place(next).y > place(at).y {
                    continue;
                }
                let long = if dx != 0 && dz != 0 { 141 } else { 100 };
                let sum = gone + long + (steepest / 10) as u64;
                if best.get(&next).is_none_or(|b| sum < b.0) {
                    best.insert(next, (sum, at));
                    open.push((std::cmp::Reverse(sum + left(next)), next));
                }
            }
        }
        None
    }

    fn straight(&mut self, to: Pos, near: i32) -> bool {
        let mut best = u64::MAX;
        for i in 0..20000 {
            let at = self.feet();
            let (x, z) = (f64::from(to.x - at.x), f64::from(to.z - at.z));
            if x.hypot(z) < f64::from(near) {
                self.move_for(0, 0, false, 6);
                return true;
            }
            if i % 5 == 0 {
                let distance = at.distance(Pos::new(to.x, at.y, to.z));
                if distance + 200 >= best {
                    if !self.detour(to) {
                        return false;
                    }
                    best = u64::MAX;
                    continue;
                }
                best = distance;
            }
            let turn = (x.atan2(z) / std::f64::consts::TAU * 65536.0).round() as i32 as u16;
            self.move_for(turn, 127, false, 6);
        }
        false
    }
}
