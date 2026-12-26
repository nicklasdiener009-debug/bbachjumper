//! A plan as a master builder's drawing: raw materials on the left, the product on the right.
//! Drag to move, wheel to zoom.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use serde_json::Value;

/// The room of one step: its dial, and three lines below it.
const CARD: Vec2 = vec2(166.0, 142.0);
/// From one step to the next, in columns and rows.
const PITCH: Vec2 = vec2(170.0, 172.0);
/// The middle of the dial inside of the room of a step.
const HUB: Vec2 = vec2(83.0, 44.0);
const RING: f32 = 33.0;
/// Where belts begin and end beside a dial.
const EDGE: f32 = 44.0;
/// How far a dial reaches with its rim.
const RIM: f32 = 42.0;
/// A belt that passes other steps runs this far below the dials of its own row, clear of the words
/// there.
const LANE: f32 = 108.0;
const CLOSEST: f32 = 1.3;
/// Smaller would make the names unreadable.
const FARTHEST: f32 = 0.5;
/// Large plans start readable, with the product in view.
const START_AT_LEAST: f32 = 0.85;

/// One step of a plan, in the words of the planner.
pub struct Step {
    pub machine: String,
    pub icon: String,
    pub title: String,
    pub line: String,
    pub foot: String,
    /// How many machines are missing, or empty.
    pub tag: String,
    pub bad: bool,
    /// How many steps before the product.
    pub rank: usize,
    /// How busy, 0 to 1.
    pub load: f32,
}

pub struct Sheet {
    at: Vec<Pos2>,
    /// The ways of the belts on the plan, with the flow and the two steps of each.
    ways: Vec<Way>,
    all: Rect,
    zoom: f32,
    shift: Vec2,
    /// The view still has to be put on the plan.
    fresh: bool,
}

struct Way {
    flow: usize,
    from: usize,
    to: usize,
    points: Vec<Pos2>,
}

impl Default for Sheet {
    fn default() -> Self {
        Self { at: vec![], ways: vec![], all: Rect::NOTHING, zoom: 1.0, shift: Vec2::ZERO, fresh: true }
    }
}

impl Sheet {
    /// `anew` puts the view on the plan; without it the view stays, for small changes.
    pub fn place(&mut self, steps: &[Step], flows: &[Value], anew: bool) {
        let spots = spots(steps, flows);
        self.at = spots.iter().map(|s| pos2(s.column as f32 * PITCH.x, s.row * PITCH.y)).collect();
        self.ways = ways(&spots, flows);
        self.all = self.at.iter().fold(Rect::NOTHING, |r, at| r.union(Rect::from_min_size(*at, CARD)));
        self.fresh |= anew;
    }

    fn fit(&mut self, room: Rect, least: f32) {
        let free = room.size() - Vec2::splat(8.0);
        self.zoom = (free.x / self.all.width()).min(free.y / self.all.height()).clamp(least, 1.0);
        self.shift = room.center() - self.all.center().to_vec2() * self.zoom - Pos2::ZERO;
    }

    fn start(&mut self, room: Rect, steps: &[Step]) {
        self.fresh = false;
        self.fit(room, START_AT_LEAST);
        if self.all.width() * self.zoom > room.width() {
            self.shift.x = room.right() - 8.0 - self.all.right() * self.zoom;
            if let Some(n) = steps.iter().position(|s| s.rank == 0) {
                self.shift.y = room.center().y - (self.at[n].y + HUB.y) * self.zoom;
            }
        }
    }

    fn to(&self, at: Pos2) -> Pos2 {
        (at.to_vec2() * self.zoom + self.shift).to_pos2()
    }

    /// Some of the drawing always stays in view.
    fn hold(&mut self, room: Rect) {
        let (from, to) = (self.to(self.all.min), self.to(self.all.max));
        self.shift.x += (room.left() + 90.0 - to.x).max(0.0) - (from.x - room.right() + 90.0).max(0.0);
        self.shift.y += (room.top() + 60.0 - to.y).max(0.0) - (from.y - room.bottom() + 60.0).max(0.0);
    }

    /// Draws the plan. Says when another step is chosen, or none.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        kit: &Kit,
        room: Rect,
        steps: &[Step],
        flows: &[Value],
        chosen: Option<usize>,
        fit: bool,
    ) -> Option<Option<usize>> {
        if self.at.len() != steps.len() || steps.is_empty() {
            return None;
        }
        if self.fresh {
            self.start(room, steps);
        }
        if fit {
            self.fit(room, FARTHEST);
        }
        let r = ui.interact(room, ui.scope_id().with("sheet"), Sense::click_and_drag());
        if r.dragged() {
            self.shift += r.drag_delta();
        }
        if let Some(at) = r.hover_pos() {
            let (turned, pinched) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            let zoom = (self.zoom * (turned / 420.0).exp() * pinched).clamp(FARTHEST, CLOSEST);
            self.shift = at.to_vec2() - (at.to_vec2() - self.shift) * zoom / self.zoom;
            self.zoom = zoom;
        }
        self.hold(room);

        kit.look.plate(ui.painter(), "sunk", room);
        let p = ui.painter().with_clip_rect(room.shrink(1.0));
        fine::dots(&p, room, self.shift, 20.0 * self.zoom);
        let boxes: Vec<Rect> = self.at.iter().map(|at| Rect::from_min_size(self.to(*at), CARD * self.zoom)).collect();
        let over = r.hover_pos().and_then(|at| boxes.iter().position(|b| b.contains(at)));
        let focus = over.or(chosen);
        let time = ui.input(|i| i.time);
        // What belongs to the step in question lies on top.
        let mut tags = vec![];
        for lit in [false, true] {
            for way in &self.ways {
                let on = focus.is_some_and(|f| way.from == f || way.to == f);
                if on == lit {
                    let flow = &flows[way.flow];
                    self.belt(kit, &p, way, flow, on, focus.is_some() && !on, time);
                    if on && way.from == main_maker(flow) {
                        let taken = list(&flow["to"]).iter().find(|b| num(&b["step"]) as usize == way.to);
                        tags.push((way, flow, taken.map_or(0.0, |b| num(&b["per_min"]))));
                    }
                }
            }
        }
        // Where no label may lie: on dials, on words and on each other.
        let mut full: Vec<Rect> = vec![];
        for (i, step) in steps.iter().enumerate() {
            if boxes[i].intersects(room) {
                full.push(Rect::from_center_size(boxes[i].min + HUB * self.zoom, Vec2::splat(2.0 * RIM * self.zoom)));
                self.step(kit, &p, boxes[i], step, chosen == Some(i), over == Some(i), &mut full);
                let part = ui.interact(boxes[i].intersect(room), ui.scope_id().with(("step", i)), Sense::hover());
                kit.speak(&part, &step.title, true);
            }
        }
        for (way, flow, per_min) in tags {
            self.tag(kit, &p, room, &mut full, way, flow, per_min);
        }
        r.clicked().then_some(over)
    }

    /// A belt has two brass edges and goods on it; what is liquid runs in a full pipe.
    #[allow(clippy::too_many_arguments)]
    fn belt(&self, kit: &Kit, p: &Painter, way: &Way, flow: &Value, on: bool, dim: bool, time: f64) {
        let z = self.zoom;
        let straight: Vec<Pos2> = way.points.iter().map(|at| self.to(*at)).collect();
        let points = fine::rounded(&straight, 10.0 * z);
        let solid = kit.words.solid(text_of(&flow["item"]));
        let seen = |c: Color32| if dim { c.gamma_multiply(0.25) } else { c };
        let edge = seen(if on {
            GOLD
        } else if solid {
            crate::look::SOFT
        } else {
            CALM.gamma_multiply(0.8)
        });
        let draw = |wide: f32, colour: Color32| {
            p.add(Shape::line(points.clone(), Stroke::new(wide * z, colour)));
        };
        // The dark border puts one belt clearly under the other where they cross.
        draw(9.0, rgb(0x0F0E0C));
        draw(4.0, edge);
        if solid {
            draw(2.6, rgb(0x2A2219));
            let light = seen(if on { fine::OPEN } else { rgb(0xD9B982) });
            fine::stitches(p, &points, 7.5 * z, 1.6 * z, 1.2 * z, (time * 6.0) as f32 * z, light);
        }
        let tip = points[points.len() - 1] + vec2(6.5 * z, 0.0);
        let back = tip - vec2(7.5 * z, 0.0);
        let side = vec2(0.0, 4.5 * z);
        p.add(Shape::convex_polygon(vec![tip, back - side, back + side], edge, Stroke::NONE));
    }

    /// How much runs on a belt, or how many belts it takes: on the middle of its longest free
    /// stretch, or nowhere if it would cover something. The numbers stand beside the plan too.
    #[allow(clippy::too_many_arguments)]
    fn tag(&self, kit: &Kit, p: &Painter, room: Rect, full: &mut Vec<Rect>, way: &Way, flow: &Value, per_min: f64) {
        let lanes = num(&flow["lanes"]);
        let words = if lanes > 1.0 {
            let belt = kit.words.name("transport", text_of(&flow["carrier"]));
            kit.words.with("planner.belts", &[("n", &kit.words.number(lanes, 1)), ("belt", &belt)])
        } else {
            kit.words.per_min(text_of(&flow["item"]), per_min)
        };
        let galley = p.layout_no_wrap(words, Weight::Bold.font(SMALL), TEXT);
        let size = galley.size() + vec2(12.0, 3.0);
        let free = |at: Pos2| {
            let on = Rect::from_center_size(at, size);
            room.contains_rect(on) && !full.iter().any(|f| f.intersects(on))
        };
        let mut best: (usize, Option<Pos2>) = (0, None);
        for piece in way.points.windows(2) {
            let (from, to) = (self.to(piece[0]), self.to(piece[1]));
            let steps = (from.distance(to) / 4.0).ceil().max(1.0) as usize;
            let mut run = 0;
            for i in 0..=steps {
                run = if free(from.lerp(to, i as f32 / steps as f32)) { run + 1 } else { 0 };
                if run > best.0 {
                    let middle = i as f32 - (run - 1) as f32 / 2.0;
                    best = (run, Some(from.lerp(to, middle / steps as f32)));
                }
            }
        }
        let Some(at) = best.1 else { return };
        let on = Rect::from_center_size(at, size);
        full.push(on);
        p.rect(on, 0.0, fine::DEEP, Stroke::new(1.0, GOLD), egui::StrokeKind::Inside);
        p.galley(on.min + vec2(6.0, 2.5), galley, TEXT);
    }

    /// Adds the places of its words to `full`.
    #[allow(clippy::too_many_arguments)]
    fn step(&self, kit: &Kit, p: &Painter, on: Rect, s: &Step, chosen: bool, near: bool, full: &mut Vec<Rect>) {
        let z = self.zoom;
        let hub = on.min + HUB * z;
        if chosen || near {
            let light = rgb(0x6D5A3D).gamma_multiply(if chosen { 0.8 } else { 0.45 });
            fine::glow(p, hub, Vec2::splat(66.0 * z), light);
        }
        fine::dial(p, hub, RING * z, 4.0 * z, s.load, if s.bad { fine::WAX } else { GOLD });
        if chosen {
            p.circle_stroke(hub, (RING + 11.0) * z, Stroke::new(1.5, GOLD));
        }
        let house = Rect::from_center_size(hub, Vec2::splat(48.0 * z));
        kit.draw_icon(p, &format!("machine.{}", s.machine), house, Color32::WHITE);
        if s.icon != format!("machine.{}", s.machine) {
            // What it makes lies in front of the building.
            let small = Rect::from_min_size(hub + vec2(13.0, 10.0) * z, Vec2::splat(32.0 * z));
            fine::glow(p, small.center(), Vec2::splat(18.0 * z), rgb(0x0F0E0C));
            kit.draw_icon(p, &s.icon, small, Color32::WHITE);
        }
        let mut line = |y: f32, words: &str, size: f32, colour: Color32, weight: Weight| {
            let mut job = egui::text::LayoutJob::simple_singleline(words.to_owned(), weight.font(size * z), colour);
            job.wrap = egui::text::TextWrapping::truncate_at_width(on.width());
            let galley = p.layout_job(job);
            let at = pos2(hub.x - galley.size().x / 2.0, on.top() + y * z);
            // Dark behind the letters, where a belt passes.
            let back = Rect::from_min_size(at, galley.size()).shrink2(vec2(-2.0, 2.0) * z);
            full.push(back);
            p.rect_filled(back, 3.0 * z, rgb(0x0F0E0C).gamma_multiply(0.8));
            p.galley(at, galley, colour);
        };
        line(88.0, &s.title, 16.0, fine::NAME, Weight::Bold);
        line(105.5, &s.line, SMALL, TEXT, Weight::Regular);
        line(122.5, &s.foot, SMALL, if s.bad { BAD } else { SOFT }, Weight::Regular);
        if !s.tag.is_empty() {
            let at = hub - vec2(29.0, 29.0) * z;
            fine::seal(p, at, 15.0 * z);
            let words = p.layout_no_wrap(s.tag.clone(), Weight::Bold.font(SMALL * z), BAD);
            let at = at - vec2(11.0 * z + words.size().x, words.size().y / 2.0);
            p.galley(at, words, BAD);
        }
    }
}

/// The maker that gives most of a flow: only its line carries the number.
fn main_maker(flow: &Value) -> usize {
    let best = list(&flow["from"]).iter().max_by(|a, b| num(&a["per_min"]).total_cmp(&num(&b["per_min"])));
    best.map_or(0, |a| num(&a["step"]) as usize)
}

/// Where a step stands, in columns and rows.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    column: usize,
    row: f32,
}

/// Every pair of steps that a flow joins, with the flow.
fn pairs(flows: &[Value], steps: usize) -> Vec<(usize, usize, usize)> {
    let mut out = vec![];
    for (n, flow) in flows.iter().enumerate() {
        for a in list(&flow["from"]) {
            for b in list(&flow["to"]) {
                let (a, b) = (num(&a["step"]) as usize, num(&b["step"]) as usize);
                if a < steps && b < steps && a != b {
                    out.push((n, a, b));
                }
            }
        }
    }
    out
}

/// Most steps in a column that still fit on the sheet at full size.
const TALL: usize = 3;

/// A step stands as early as it can, so that the plan fills the sheet. Only a raw material that is
/// needed late stands right before that, or in the first column with room.
fn columns(steps: &[Step], pairs: &[(usize, usize, usize)]) -> Vec<usize> {
    // What goes back to an earlier step doesn't count, or it would never end.
    let on: Vec<(usize, usize)> =
        pairs.iter().map(|(_, a, b)| (*a, *b)).filter(|(a, b)| steps[*a].rank > steps[*b].rank).collect();
    let mut column = vec![0; steps.len()];
    for _ in 0..steps.len() {
        for (a, b) in &on {
            column[*b] = column[*b].max(column[*a] + 1);
        }
    }
    let raw = |n: usize| !on.iter().any(|(_, b)| *b == n);
    let mut many = vec![0; steps.len() + 1];
    (0..steps.len()).filter(|n| !raw(*n)).for_each(|n| many[column[n]] += 1);
    // Those without a choice first.
    let mut raws: Vec<(usize, usize)> = (0..steps.len())
        .filter(|n| raw(*n))
        .map(|n| (on.iter().filter(|(a, _)| *a == n).map(|(_, b)| column[*b]).min().unwrap_or(1).max(1) - 1, n))
        .collect();
    raws.sort();
    for (late, n) in raws {
        let room = |c: &usize| many[*c] < TALL;
        column[n] = Some(late).filter(room).or((0..late).find(room)).unwrap_or(late);
        many[column[n]] += 1;
    }
    column
}

/// Rows: each step near the middle of its neighbours, and on whole rows wherever a belt has to
/// find its way between steps.
fn spots(steps: &[Step], flows: &[Value]) -> Vec<Spot> {
    let pairs = pairs(flows, steps.len());
    let column = columns(steps, &pairs);
    let last = column.iter().max().copied().unwrap_or(0);
    let mut order: Vec<Vec<usize>> = vec![vec![]; last + 1];
    (0..steps.len()).for_each(|n| order[column[n]].push(n));
    let tall = order.iter().map(Vec::len).max().unwrap_or(1);
    let mut near: Vec<Vec<usize>> = vec![vec![]; steps.len()];
    let mut whole = vec![false; last + 1];
    for (_, a, b) in &pairs {
        near[*a].push(*b);
        near[*b].push(*a);
        let (from, to) = (column[*a].min(column[*b]), column[*a].max(column[*b]));
        if to - from != 1 || column[*b] < column[*a] {
            whole[from..to].iter_mut().for_each(|w| *w = true);
        }
    }
    let mut row = vec![0.0f32; steps.len()];
    for list in &order {
        let free = (tall - list.len()) as f32 / 2.0;
        list.iter().enumerate().for_each(|(i, n)| row[*n] = i as f32 + free);
    }
    // First only the order, then with less and less freedom.
    for turn in 0..16 {
        let ahead = turn % 2 == 0;
        for i in 0..=last {
            let c = if ahead { i } else { last - i };
            let pull = |n: usize| match near[n].len() {
                0 => row[n],
                many => near[n].iter().map(|m| row[*m]).sum::<f32>() / many as f32,
            };
            let mut pulled: Vec<(f32, usize)> = order[c].iter().map(|n| (pull(*n), *n)).collect();
            pulled.sort_by(|a, b| a.0.total_cmp(&b.0));
            let many = pulled.len();
            // From the top: not closer than a row, and with room for those that follow.
            let mut free = 0.0f32;
            for (i, (want, n)) in pulled.iter().enumerate() {
                let lowest = (tall - (many - i)) as f32;
                let want = if whole[c] { want.round() } else { (want * 4.0).round() / 4.0 };
                row[*n] = want.max(free).min(lowest);
                free = row[*n] + 1.0;
            }
            order[c] = pulled.into_iter().map(|(_, n)| n).collect();
        }
    }
    (0..steps.len()).map(|n| Spot { column: column[n], row: row[n] }).collect()
}

/// The ways of all belts: straight runs, up and down only halfway between two columns.
fn ways(spots: &[Spot], flows: &[Value]) -> Vec<Way> {
    let pairs = pairs(flows, spots.len());
    let hub = |n: usize| pos2(spots[n].column as f32 * PITCH.x, spots[n].row * PITCH.y) + HUB;
    // A belt along the dials of row `y` between two columns meets no step.
    let clear = |from: usize, to: usize, y: f32| {
        !spots.iter().any(|s| s.column > from && s.column < to && s.row > y - 0.95 && s.row < y + 0.35)
    };
    // Belts into one step arrive beside each other, in the order of where they come from.
    let arrive = |n: usize, to: usize| {
        let mut all: Vec<usize> = (0..pairs.len()).filter(|i| pairs[*i].2 == to).collect();
        all.sort_by(|a, b| hub(pairs[*a].1).y.total_cmp(&hub(pairs[*b].1).y));
        let place = all.iter().position(|i| *i == n).unwrap_or(0) as f32;
        let step = (52.0 / all.len() as f32).min(13.0);
        (place - (all.len() as f32 - 1.0) / 2.0) * step
    };
    // Several belts in the gap under a row lie beside each other.
    let mut lanes: Vec<(i32, usize, f32)> = vec![];
    let mut out = vec![];
    for (i, (flow, a, b)) in pairs.iter().enumerate() {
        let (from, to) = (hub(*a), hub(*b));
        let (s, t) = (spots[*a], spots[*b]);
        let end = pos2(to.x - EDGE - 6.0, to.y + arrive(i, *b));
        let start = pos2(from.x + EDGE, from.y);
        let turn = to.x - PITCH.x / 2.0;
        let ahead = t.column > s.column;
        let points = if ahead && s.row == t.row && clear(s.column, t.column, s.row) {
            vec![pos2(start.x, end.y), end]
        } else if ahead && clear(s.column, t.column, s.row) {
            vec![start, pos2(turn, start.y), pos2(turn, end.y), end]
        } else if ahead && clear(s.column, t.column, t.row) {
            // Changes its row at once, where the row it goes to is free.
            let first = from.x + PITCH.x / 2.0;
            vec![start, pos2(first, start.y), pos2(first, end.y), end]
        } else {
            let gap = (s.row * 4.0).round() as i32;
            let known = lanes.iter().find(|l| l.0 == gap && l.1 == *flow).map(|l| l.2);
            let lane = known.unwrap_or_else(|| {
                let n = lanes.iter().filter(|l| l.0 == gap).count();
                let by = [0.0, 9.0, 18.0][n % 3];
                lanes.push((gap, *flow, by));
                by
            });
            let first = from.x + PITCH.x / 2.0;
            let (y, low) = (from.y + 12.0, from.y + LANE + lane);
            vec![pos2(start.x, y), pos2(first, y), pos2(first, low), pos2(turn, low), pos2(turn, end.y), end]
        };
        out.push(Way { flow: *flow, from: *a, to: *b, points });
    }
    out
}
