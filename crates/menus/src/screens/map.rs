//! The map of the whole land: hills and water as an engraved plate, squares to call a place by,
//! what can be dug where, the team, what it built, found and marked. Drag to move, wheel to zoom,
//! click to set a mark or to take one away.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::measured;
use crate::relief::{Painter as Engraver, Part, Shape as Land};
use crate::{Door, Next};
use egui::{
    pos2, vec2, Align2, Color32, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, TextureHandle, TextureOptions, Ui,
    Vec2,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::sync::Arc;

const SIDE: f32 = 290.0;
/// Metres to a point: the closest look, and the first one.
const CLOSEST: f32 = 0.35;
const FIRST: f32 = 2.6;
/// Only this close has every ore its picture; farther away it is a quiet dot, so that the map can be read.
const PICTURES: f32 = 1.4;
/// And only this close is shown what is said to lie around a place.
const SAID: f32 = 5.2;
/// The kinds of marks, as `ff-screens` calls them.
const MARKS: [&str; 3] = ["meet", "danger", "dig"];
/// A team has no more marks than this, as `ff-api` has it.
const MOST_MARKS: usize = 20;
/// So close to a mark a click means that mark, in points.
const ON_MARK: f32 = 13.0;
/// A lettered square of the map.
const SQUARE: f32 = 1024.0;
/// Pixels along a side of the picture of the whole land, and at most of a close one.
const WHOLE: usize = 1024;
const MOST: f32 = 2000.0;
/// How far a close picture reaches beyond the window, on each side.
const SPARE: f32 = 0.2;

struct Plate {
    part: Part,
    picture: TextureHandle,
}

#[derive(Default)]
pub struct Map {
    land: Value,
    ground: Value,
    around: Value,
    finds: Value,
    shape: Option<Arc<Land>>,
    engraver: Engraver,
    whole: Option<Plate>,
    close: Option<Plate>,
    /// The middle of the view in metres, and metres to a point. 0: never opened.
    middle: Vec2,
    scale: f32,
    to_me: bool,
    /// The item to look for, or "".
    find: String,
    /// Which mark a click sets: an index of `MARKS`.
    kind: usize,
    /// What a click has asked for.
    wish: Option<Value>,
}

/// Where the middle of the window lies on the land.
#[derive(Clone, Copy)]
struct View {
    room: Rect,
    middle: Vec2,
    scale: f32,
}

impl View {
    fn at(&self, x: f32, z: f32) -> Pos2 {
        self.room.center() + vec2(x - self.middle.x, self.middle.y - z) / self.scale
    }

    fn land(&self, at: Pos2) -> Vec2 {
        let v = (at - self.room.center()) * self.scale;
        vec2(self.middle.x + v.x, self.middle.y - v.y)
    }

    fn of(&self, part: &Part) -> Rect {
        let far = vec2(part.size[0] as f32, part.size[1] as f32) * part.pixel / self.scale;
        Rect::from_min_size(self.at(part.west, part.north), far)
    }
}

fn place(v: &Value) -> Vec2 {
    vec2(num(&v["x"]) as f32, num(&v["z"]) as f32)
}

/// "C4": letters from west to east, numbers from north to south.
fn square(side: f32, at: Vec2) -> Option<String> {
    let (column, row) = ((at.x + side / 2.0) / SQUARE, (side / 2.0 - at.y) / SQUARE);
    let most = side / SQUARE;
    let on = (0.0..most).contains(&column) && (0.0..most).contains(&row);
    on.then(|| format!("{}{}", letter(column as usize), row as usize + 1))
}

fn letter(column: usize) -> char {
    char::from(b'A' + (column % 26) as u8)
}

pub(crate) fn metres(kit: &Kit, far: f32) -> String {
    if far < 995.0 {
        kit.words.with("map.metres", &[("n", &kit.words.number(f64::from((far / 10.0).round() * 10.0), 0))])
    } else {
        kit.words.with("map.kilometres", &[("n", &kit.words.number(f64::from(far) / 1000.0, 1))])
    }
}

/// The way to something, as one of eight winds.
pub(crate) fn way(kit: &Kit, to: Vec2) -> String {
    let eighth = (to.x.atan2(to.y) / TAU * 8.0).round().rem_euclid(8.0) as usize;
    kit.say(&format!("map.way.{eighth}"))
}

impl Map {
    pub fn opened(&mut self) {
        // The player may stand on other land than when it was last open.
        (self.shape, self.land) = (None, Value::Null);
        self.to_me = true;
    }

    pub fn refresh(&mut self, door: &dyn Door) {
        if self.shape.is_none() {
            self.shape = door.land();
        }
        if self.land.is_null() {
            self.land = door.ask(&json!({"ask": "land"}));
        }
        self.ground = door.ask(&json!({"ask": "ground"}));
        self.around = door.ask(&json!({"ask": "map"}));
        self.finds = door.ask(&json!({"ask": "finds"}));
    }

    fn me(&self) -> Vec2 {
        place(&self.around["me"])
    }

    /// Metres from one side of the land to the other.
    fn side(&self) -> f32 {
        (num(&self.land["side"]) as f32).max(SQUARE)
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        // The land goes to the edges of the screen; what is written on it stands on a soft dark.
        let screen = ui.ctx().content_rect();
        let edge = margin(screen);
        let side = Rect::from_min_max(
            pos2(screen.right() - edge - SIDE, screen.top() + 36.0),
            pos2(screen.right() - edge, screen.bottom() - 24.0),
        );
        let room = Rect::from_min_max(screen.min, pos2(side.left() - 24.0, screen.bottom()));
        measured::dusk(ui.painter(), screen);
        let over = self.sheet(ui, kit, room);
        let p = ui.painter().clone();
        measured::fade_across(
            &p,
            screen,
            &[(screen.left(), 0.0), (room.right() - 150.0, 0.0), (room.right(), 1.0), (screen.right(), 1.0)],
        );
        measured::fade_down(&p, room, &[(room.top(), 0.75), (room.top() + 120.0, 0.0)]);
        measured::fade_down(&p, room, &[(room.bottom() - 100.0, 0.0), (room.bottom(), 0.75)]);
        let left = screen.left() + edge;
        kit.title_at(&p, pos2(left, screen.top() + 36.0), 400.0, &kit.say("map.title"));
        let closed = measured::leave(ui, kit, pos2(left, screen.bottom() - 42.0), &kit.say("kit.close")).clicked();
        self.measure(kit, &p, &View { room, middle: self.middle, scale: self.scale });
        let mut side = side;
        let foot = cut_bottom(&mut side, 32.0);
        self.kinds(ui, kit, cut_top(&mut side, 48.0));
        if !self.ground["rod"].is_null() {
            let rod = cut_bottom(&mut side, 112.0);
            self.rod(ui, kit, rod);
        }
        self.finder(ui, kit, side);
        self.foot(ui, kit, foot, room, over);
        if closed {
            Next::Close
        } else if let Some(wish) = self.wish.take() {
            Next::Wish(wish)
        } else {
            Next::Stay
        }
    }

    /// The whole land just fits.
    fn farthest(&self, room: Rect) -> f32 {
        (self.side() / room.height()).max(CLOSEST)
    }

    /// Moves and zooms, and keeps the land in the window.
    fn look(&mut self, ui: &Ui, room: Rect) -> (View, Option<Pos2>) {
        if self.to_me && !self.around.is_null() {
            self.to_me = false;
            self.middle = self.me();
            self.scale = if self.scale == 0.0 { FIRST } else { self.scale };
        }
        let r = ui.interact(room, ui.scope_id().with("map"), Sense::click_and_drag());
        self.scale = self.scale.clamp(CLOSEST, self.farthest(room));
        if r.dragged() {
            self.middle -= vec2(r.drag_delta().x, -r.drag_delta().y) * self.scale;
        }
        let over = ui.input(|i| i.pointer.hover_pos()).filter(|at| r.contains_pointer() && room.contains(*at));
        if let Some(at) = over {
            let (turned, pinched) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            let view = View { room, middle: self.middle, scale: self.scale };
            let held = view.land(at);
            self.scale = (self.scale / ((turned / 300.0).exp() * pinched)).clamp(CLOSEST, self.farthest(room));
            // What lies under the mouse stays there.
            let now = View { scale: self.scale, ..view }.land(at);
            self.middle += held - now;
        }
        let free = (Vec2::splat(self.side()) - room.size() * self.scale).max(Vec2::ZERO) / 2.0;
        self.middle = self.middle.clamp(-free, free);
        let view = View { room, middle: self.middle, scale: self.scale };
        if let Some(at) = r.interact_pointer_pos().filter(|at| r.clicked() && room.contains(*at)) {
            self.click(&view, at);
        }
        (view, over)
    }

    /// Takes away the mark that was clicked, or sets one where nothing was.
    fn click(&mut self, view: &View, at: Pos2) {
        self.wish = Some(match self.mark_at(view, at) {
            Some(mark) => json!({"do": "unmark", "mark": mark["id"]}),
            None => {
                let on = view.land(at);
                let half = self.side() / 2.0;
                if on.abs().max_elem() > half {
                    return;
                }
                json!({"do": "set_mark", "x": on.x, "z": on.y, "kind": MARKS[self.kind]})
            }
        });
    }

    fn mark_at(&self, view: &View, at: Pos2) -> Option<&Value> {
        let far = |m: &&Value| {
            let on = place(m);
            view.at(on.x, on.y).distance(at)
        };
        let nearest = list(&self.around["marks"]).iter().min_by(|a, b| far(a).total_cmp(&far(b)));
        nearest.filter(|m| far(m) <= ON_MARK)
    }

    fn sheet(&mut self, ui: &mut Ui, kit: &Kit, room: Rect) -> Option<(Vec2, f32)> {
        let (view, over) = self.look(ui, room);
        let p = ui.painter().with_clip_rect(room.shrink(1.0));
        self.engrave(ui, &p, &view);
        self.squares(kit, &p, &view);
        self.built(&p, &view);
        let mut tip = None;
        self.heard(ui, kit, &p, &view, over, &mut tip);
        self.said(kit, &p, &view, over, &mut tip);
        self.ores(ui, kit, &p, &view, over, &mut tip);
        self.places(kit, &p, &view, over, &mut tip);
        self.clocks(kit, &p, &view, over, &mut tip);
        self.marks(kit, &p, &view, over, &mut tip);
        self.vehicles(kit, &p, &view, over, &mut tip);
        self.names(kit, &p, &view);
        self.people(ui, kit, &p, &view);
        self.finds(kit, &p, &view, over, &mut tip);
        if let (Some(at), Some((words, where_))) = (over, tip) {
            let to = where_ - self.me();
            let gaps = [("distance", &*metres(kit, to.length())), ("way", &*way(kit, to))];
            label(kit, &p, room, at, &words, &kit.words.with("map.away", &gaps));
        }
        over.map(|at| {
            let on = view.land(at);
            (on, self.shape.as_ref().map_or(0.0, |s| (s.at)(on.x, on.y).height))
        })
    }

    /// The land itself. The whole of it is always there; a close look is painted in the background.
    fn engrave(&mut self, ui: &Ui, p: &Painter, view: &View) {
        let Some(shape) = &self.shape else { return };
        if let Some((part, image)) = self.engraver.done() {
            let picture = ui.ctx().load_texture("land", image, TextureOptions::LINEAR);
            let plate = Some(Plate { part, picture });
            if self.whole.is_none() {
                self.whole = plate;
            } else {
                self.close = plate;
            }
        }
        // As many pixels as the screen has there.
        let pixel = view.scale * fine::hair(p);
        if !self.engraver.busy() {
            if self.whole.is_none() {
                let (half, pixel) = (shape.side / 2.0, shape.side / WHOLE as f32);
                self.engraver.start(shape, Part { west: -half, north: half, pixel, size: [WHOLE; 2] });
            } else {
                let fits = |c: &Plate| {
                    (0.8..1.25).contains(&(c.part.pixel / pixel)) && view.of(&c.part).contains_rect(view.room)
                };
                let still = !ui.input(|i| i.pointer.any_down());
                if still && !self.close.as_ref().is_some_and(fits) {
                    let size = view.room.size() * (1.0 + 2.0 * SPARE) / fine::hair(p);
                    let coarser = (size.max_elem() / MOST).max(1.0);
                    let north_west = view.land(view.room.min - view.room.size() * SPARE);
                    let size = [size.x / coarser, size.y / coarser].map(|n| n.ceil() as usize);
                    let part = Part { west: north_west.x, north: north_west.y, pixel: pixel * coarser, size };
                    if self.close.as_ref().is_none_or(|c| c.part != part) {
                        self.engraver.start(shape, part);
                    }
                }
            }
        }
        for plate in self.whole.iter().chain(&self.close) {
            let all = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            p.image(plate.picture.id(), view.of(&plate.part), all, Color32::WHITE);
        }
    }

    fn squares(&self, kit: &Kit, p: &Painter, view: &View) {
        let half = self.side() / 2.0;
        let corner = |v: f32| view.at(v, -v);
        let room = view.room.intersect(Rect::from_two_pos(corner(-half), corner(half)));
        for i in 0..=(self.side() / SQUARE) as usize {
            let along = i as f32 * SQUARE - half;
            let (x, y) = (view.at(along, 0.0).x, view.at(0.0, -along).y);
            p.vline(x, room.y_range(), fine::line(p, 0.22));
            p.hline(room.x_range(), y, fine::line(p, 0.22));
            // In the middle of what is seen of the square, so that it never leaves the edge.
            let mid = |from: f32, low: f32, high: f32| {
                let (a, b) = (from.max(low), (from + SQUARE / view.scale).min(high));
                (b - a > 24.0).then_some((a + b) / 2.0)
            };
            if along + SQUARE > half + 1.0 {
                continue;
            }
            let mark = |at: Pos2, words: &str| {
                p.rect_filled(Rect::from_center_size(at, vec2(18.0, 18.0)), 0.0, fine::DEEP.gamma_multiply(0.75));
                kit.write(p, at, Align2::CENTER_CENTER, words, SMALL, HEAD, Weight::Medium);
            };
            if let Some(x) = mid(x, room.left() + 20.0, room.right()) {
                mark(pos2(x, room.top() + 10.0), &letter(i).to_string());
            }
            if let Some(y) = mid(y, room.top() + 20.0, room.bottom()) {
                mark(pos2(room.left() + 10.0, y), &(i + 1).to_string());
            }
        }
    }

    fn built(&self, p: &Painter, view: &View) {
        let size = Vec2::splat((8.0 / view.scale).max(2.0));
        let mut mesh = Mesh::default();
        for b in list(&self.around["built"]) {
            let on = view.at(num(&b[0]) as f32, num(&b[1]) as f32);
            if view.room.contains(on) {
                mesh.add_colored_rect(Rect::from_center_size(on, size), HEAD.gamma_multiply(0.9));
            }
        }
        p.add(Shape::mesh(mesh));
    }

    /// Carts, trains and barges on their roads: green while they go, gold while they wait.
    fn vehicles(&self, kit: &Kit, p: &Painter, view: &View, over: Option<Pos2>, tip: &mut Option<(String, Vec2)>) {
        let all = list(&self.around["vehicles"]);
        for road in all.iter().map(|v| list(&v["way"])) {
            let points = road.iter().map(|w| view.at(num(&w[0]) as f32, num(&w[1]) as f32)).collect();
            p.add(Shape::line(points, Stroke::new(1.5, CALM.gamma_multiply(0.45))));
        }
        for v in all {
            let on = place(v);
            let at = view.at(on.x, on.y);
            if !view.room.expand(20.0).contains(at) {
                continue;
            }
            let why = text_of(&v["why"]);
            let colour = if why.is_empty() { CALM } else { GOLD };
            let (wide, high) = (6.5, 4.5);
            let body = Rect::from_center_size(at - vec2(0.0, 2.0), vec2(2.0 * wide, 2.0 * high));
            p.rect_filled(body.expand(1.5), 2.0, fine::DEEP);
            p.rect_filled(body, 1.0, colour);
            for x in [-3.5, 3.5] {
                p.circle(at + vec2(x, high - 1.0), 2.4, colour, Stroke::new(1.0, fine::DEEP));
            }
            if over.is_some_and(|m| m.distance(at) < 11.0) {
                let (cart, load) = (kit.words.name("transport", text_of(&v["kind"])), text_of(&v["load"]));
                let key = match (why, load) {
                    ("", "") => "map.vehicle.empty".to_owned(),
                    ("", _) => "map.vehicle".to_owned(),
                    _ => format!("map.vehicle.{why}"),
                };
                let load = kit.words.name("item", load);
                *tip = Some((kit.words.with(&key, &[("cart", &*cart), ("load", &*load)]), on));
            }
        }
    }

    /// The regions, as long as much of the land is seen.
    fn names(&self, kit: &Kit, p: &Painter, view: &View) {
        let seen = ((view.scale - 3.4) / 1.2).clamp(0.0, 1.0);
        if seen <= 0.0 {
            return;
        }
        for r in list(&self.land["regions"]) {
            let on = place(r);
            let at = view.at(on.x, on.y) - vec2(0.0, 26.0);
            let name = kit.words.name("region", text_of(&r["id"]));
            let dark = fine::DEEP.gamma_multiply(seen);
            for by in [vec2(1.5, 1.5), vec2(-1.5, 1.5), vec2(1.5, -1.5), vec2(-1.5, -1.5)] {
                kit.write(p, at + by, Align2::CENTER_CENTER, &name, 24.0, dark, Weight::Title);
            }
            kit.write(p, at, Align2::CENTER_CENTER, &name, 24.0, fine::NAME.gamma_multiply(seen), Weight::Title);
            let own: Vec<String> = list(&r["own"]).iter().map(|i| kit.words.name("item", text_of(i))).collect();
            let own = own.join(", ");
            let below = at + vec2(0.0, 20.0);
            kit.write(p, below + vec2(1.5, 1.5), Align2::CENTER_CENTER, &own, SMALL, dark, Weight::Bold);
            kit.write(p, below, Align2::CENTER_CENTER, &own, SMALL, fine::NAME.gamma_multiply(seen), Weight::Bold);
        }
    }

    fn ores(&self, ui: &Ui, kit: &Kit, p: &Painter, view: &View, over: Option<Pos2>, tip: &mut Option<(String, Vec2)>) {
        let all = list(&self.ground["ore"]);
        let looked_for = |o: &Value| o["item"] == self.find.as_str();
        // What is looked for lies on top.
        let (found, others): (Vec<_>, Vec<_>) = all.iter().enumerate().partition(|(_, o)| looked_for(o));
        for (i, o) in others.into_iter().chain(found) {
            let on = place(o);
            let at = view.at(on.x, on.y);
            if !view.room.expand(20.0).contains(at) {
                continue;
            }
            let (found, lode) = (looked_for(o), yes(&o["deep"]));
            let faint = !found && !self.find.is_empty();
            let item = text_of(&o["item"]);
            // Smaller, the more of the land is seen.
            let mut size = (22.0 / view.scale).clamp(3.6, 6.0);
            if found || (lode && !faint) || (view.scale < PICTURES && !faint) {
                size = if found || lode { 32.0 } else { 27.0 };
                if lode {
                    fine::glow(p, at, Vec2::splat(size * 1.15), measured::LIT.gamma_multiply(0.55));
                }
                let disc = if found { rgb(0x3A2C18) } else { fine::DEEP };
                let edge = if found || lode { Stroke::new(1.5, GOLD) } else { fine::line(p, 0.7) };
                p.circle(at, size / 2.0, disc.gamma_multiply(0.92), edge);
                let picture = Rect::from_center_size(at, Vec2::splat(size * 0.74));
                kit.draw_icon(p, &format!("item.{item}"), picture, Color32::WHITE);
                richness(p, at + vec2(0.0, size / 2.0 + 5.0), num(&o["purity"]) as u32);
                if found && view.room.contains(at) {
                    let gaps = [
                        ("item", &*kit.words.name("item", item)),
                        ("square", &*square(self.side(), on).unwrap_or_default()),
                    ];
                    let r = ui.interact(picture, ui.scope_id().with(("found", i)), Sense::hover());
                    kit.speak(&r, &kit.words.with("map.at", &gaps), true);
                }
            } else {
                let strength = if faint { 0.25 } else { 0.55 };
                p.circle(at, size / 2.0, HEAD.gamma_multiply(strength), Stroke::new(fine::hair(p), fine::DEEP));
            }
            if !faint && over.is_some_and(|m| m.distance(at) < size / 2.0 + 3.0) {
                let (name, purity) = (kit.words.name("item", item), num(&o["purity"]));
                let gaps = [("item", &*name), ("purity", &*purity.to_string())];
                let words = match (lode, purity > 0.0) {
                    (true, _) => kit.words.with("map.lode", &gaps),
                    (false, true) => kit.words.with("map.of", &gaps),
                    (false, false) => name,
                };
                *tip = Some((words, on));
            }
        }
    }

    /// What people say is dug around a place, as outlines: nobody has found it yet.
    fn said(&self, kit: &Kit, p: &Painter, view: &View, over: Option<Pos2>, tip: &mut Option<(String, Vec2)>) {
        const SIZE: f32 = 27.0;
        let mut sites: Vec<(Vec2, Vec<&str>)> = vec![];
        for s in list(&self.ground["said"]) {
            let (on, item) = (place(s), text_of(&s["item"]));
            if !self.find.is_empty() && item != self.find {
                continue;
            }
            match sites.iter_mut().find(|(at, _)| *at == on) {
                Some((_, items)) => items.push(item),
                None => sites.push((on, vec![item])),
            }
        }
        // From far off only what is looked for: the rest would lie over each other.
        let seen = if self.find.is_empty() { ((SAID - view.scale) / 0.6).clamp(0.0, 1.0) } else { 1.0 };
        if seen <= 0.0 {
            return;
        }
        for (on, items) in sites {
            let middle = view.at(on.x, on.y);
            if !view.room.expand(120.0).contains(middle) {
                continue;
            }
            let wide = items.len().min(4);
            let high = items.len().div_ceil(wide);
            let size = vec2(wide as f32, high as f32) * SIZE;
            fine::glow(p, middle, size * 0.5 + vec2(26.0, 22.0), fine::DEEP.gamma_multiply(0.75 * seen));
            for (i, item) in items.iter().enumerate() {
                let row = i / wide;
                let there = (items.len() - row * wide).min(wide);
                let x = (i % wide) as f32 - (there as f32 - 1.0) / 2.0;
                let y = row as f32 - (high as f32 - 1.0) / 2.0;
                let at = middle + vec2(x, y) * SIZE;
                let on_it = Rect::from_center_size(at, Vec2::splat(SIZE - 5.0));
                let near = over.is_some_and(|m| on_it.contains(m));
                missing(kit, p, &format!("item.{item}"), on_it, if near { 1.0 } else { 0.72 * seen });
                if near {
                    *tip = Some((kit.words.with("map.said", &[("item", &*kit.words.name("item", item))]), on));
                }
            }
        }
    }

    /// What the rods of the team said: a ring around each place where somebody listened, as wide as the rod was unsure.
    /// Where the rings of one vein cross, it lies.
    fn heard(
        &self,
        ui: &Ui,
        kit: &Kit,
        p: &Painter,
        view: &View,
        over: Option<Pos2>,
        tip: &mut Option<(String, Vec2)>,
    ) {
        let all = list(&self.ground["heard"]);
        let wanted =
            |h: &&Value| self.find.is_empty() || text_of(&h["item"]).is_empty() || h["item"] == self.find.as_str();
        let from = |h: &Value| {
            let on = place(h);
            view.at(on.x, on.y)
        };
        let span = |h: &Value| [num(&h["near"]) as f32 / view.scale, num(&h["far"]) as f32 / view.scale];
        // The one under the mouse, by its middle: all that belong to it light up.
        let near = over.and_then(|m| all.iter().filter(wanted).find(|h| from(h).distance(m) < 9.0));
        let voice = near.map_or(0.0, |h| num(&h["voice"]));
        for h in all.iter().filter(wanted) {
            let (middle, [inner, outer]) = (from(h), span(h));
            if view.room.distance_to_pos(middle) > outer {
                continue;
            }
            let quiet = num(&h["voice"]) == 0.0;
            let mine = voice > 0.0 && num(&h["voice"]) == voice;
            let strength = match (voice > 0.0, mine) {
                (true, false) => 0.35,
                (true, true) => 1.0,
                _ => 0.75,
            };
            if quiet {
                // Nothing is there as far as this.
                dashes(p, middle, outer, measured::faded(measured::BONE, 0.2 * strength));
            } else {
                let colour = if yes(&h["deep"]) { GOLD } else { measured::LIT };
                band(p, middle, [inner, outer], num(&h["quarter"]) as u8, colour.gamma_multiply(strength));
            }
            p.circle_filled(middle, 5.0, fine::DEEP.gamma_multiply(0.8));
            p.circle_filled(middle, 3.0, measured::faded(measured::LIT, if quiet { 0.4 } else { strength }));
        }
        // Where the rings of one vein cross it shines.
        let mut voices: BTreeMap<u64, Vec<Ring>> = BTreeMap::new();
        for h in all.iter().filter(wanted).filter(|h| num(&h["voice"]) > 0.0) {
            let ring = Ring { middle: from(h), span: span(h), quarter: num(&h["quarter"]) as u8 };
            voices.entry(num(&h["voice"]) as u64).or_default().push(ring);
        }
        for (one, rings) in voices.iter().filter(|(_, rings)| rings.len() > 1) {
            crossing(p, view.room, rings, if voice > 0.0 && *one != voice as u64 { 0.3 } else { 1.0 });
        }
        if let Some(h) = near {
            let ten = |v: &Value| kit.words.number((num(v) / 10.0).floor() * 10.0, 0);
            let gaps = [("n", &*ten(&h["near"])), ("of", &*ten(&h["far"]))];
            let key = match (num(&h["voice"]) == 0.0, yes(&h["deep"])) {
                (true, _) => "news.rod_quiet",
                (false, true) => "news.rod_deep",
                (false, false) => "news.rod_pulls",
            };
            *tip = Some((kit.words.with(key, &gaps), place(h)));
        }
        // While the player listens, ring after ring goes out from where they stand.
        if !self.ground["rod"]["listens"].is_null() {
            let (me, now) = (self.me(), ui.input(|i| i.time) as f32);
            let middle = view.at(me.x, me.y);
            for n in 0..3 {
                let part = (now * 0.45 + n as f32 / 3.0).fract();
                let colour = measured::faded(measured::LIT, (1.0 - part) * 0.8);
                p.circle_stroke(middle, 12.0 + part * 150.0, Stroke::new(1.5, colour));
            }
            ui.ctx().request_repaint();
        }
    }

    fn places(&self, kit: &Kit, p: &Painter, view: &View, over: Option<Pos2>, tip: &mut Option<(String, Vec2)>) {
        // What everybody knows, and what the own team has found.
        for l in list(&self.land["places"]).iter().chain(list(&self.around["found"])) {
            let (on, kind) = (place(l), text_of(&l["kind"]));
            let at = view.at(on.x, on.y);
            if !view.room.expand(20.0).contains(at) {
                continue;
            }
            // Small ones only from close by.
            let size = match kind {
                "raid_camp" if view.scale > 2.0 * PICTURES => 14.0,
                _ => 24.0,
            };
            sign(p, kind, at, size);
            if over.is_some_and(|m| m.distance(at) < size * 0.6) {
                *tip = Some((kit.say(&format!("map.place.{kind}")), on));
            }
        }
    }

    /// Over each team's home the great deliveries it has made, on a short line: the own one full,
    /// the others fainter.
    fn clocks(&self, kit: &Kit, p: &Painter, view: &View, over: Option<Pos2>, tip: &mut Option<(String, Vec2)>) {
        for c in list(&self.around["clocks"]) {
            let on = place(c);
            let at = view.at(on.x, on.y);
            if !view.room.expand(20.0).contains(at) {
                continue;
            }
            let own = c["own"] == true;
            let strength = if own { 1.0 } else { 0.6 };
            let built = num(&c["built"]).to_string();
            crate::measured::pool(kit, p, at, Vec2::splat(22.0), 0.8);
            let colour = crate::measured::faded(crate::measured::BONE, strength);
            crate::measured::words(
                p,
                at - vec2(0.0, 14.0),
                egui::Align::Center,
                &built,
                crate::measured::ITEM,
                colour,
                Weight::Title,
                true,
            );
            crate::measured::rule(p, at + vec2(-11.0, 11.0), 22.0, strength, true);
            if over.is_some_and(|m| m.distance(at) < 15.0) {
                let key = if own { "map.clock.own" } else { "map.clock.other" };
                *tip = Some((kit.words.with(key, &[("n", &*built)]), on));
            }
        }
    }

    fn marks(&self, kit: &Kit, p: &Painter, view: &View, over: Option<Pos2>, tip: &mut Option<(String, Vec2)>) {
        for m in list(&self.around["marks"]) {
            let (on, kind) = (place(m), text_of(&m["kind"]));
            let at = view.at(on.x, on.y);
            if !view.room.expand(20.0).contains(at) {
                continue;
            }
            flag(p, kind, at);
            if over.is_some_and(|mouse| self.mark_at(view, mouse) == Some(m)) {
                *tip = Some((kit.say(&format!("map.mark.{kind}.there")), on));
            }
        }
    }

    /// What a click on the land sets.
    fn kinds(&mut self, ui: &Ui, kit: &Kit, on: Rect) {
        let set = list(&self.around["marks"]).len();
        let about = kit.words.with("map.marks", &[("n", &*set.to_string()), ("most", &*MOST_MARKS.to_string())]);
        let mut x = on.left();
        for (i, kind) in MARKS.iter().enumerate() {
            let words = kit.say(&format!("map.mark.{kind}"));
            flag(ui.painter(), kind, pos2(x + 5.0, on.top() + 30.0));
            let at = pos2(x + 28.0, on.top() + 8.0);
            let r = measured::word_button(ui, kit, at, &words, measured::ITEM, i == self.kind, true);
            x = r.rect.right() + 16.0;
            if r.clicked() {
                self.kind = i;
            }
            kit.tip(r, &about);
        }
    }

    /// The very rare finds, always in sight: a gold star with a ring that says whose it is.
    fn finds(&self, kit: &Kit, p: &Painter, view: &View, over: Option<Pos2>, tip: &mut Option<(String, Vec2)>) {
        // A great fair, plague or siege: the same star in a wider ring of its own.
        for c in list(&self.finds["calls"]) {
            if num(&c["ends_s"]) <= 0.0 && num(&c["left"]) <= 0.0 {
                continue;
            }
            let on = place(c);
            let at = view.at(on.x, on.y);
            if !view.room.expand(30.0).contains(at) {
                continue;
            }
            p.circle(at, 24.0, fine::DEEP.gamma_multiply(0.9), Stroke::new(2.5, GOLD));
            p.circle_stroke(at, 29.0, Stroke::new(1.5, GOLD));
            star(p, at, 1.5);
            if over.is_some_and(|m| m.distance(at) < 29.0) {
                *tip = Some((kit.say(&format!("call.{}", text_of(&c["id"]))), on));
            }
        }
        for f in list(&self.finds["list"]) {
            let on = place(f);
            let at = view.at(on.x, on.y);
            if !view.room.expand(20.0).contains(at) {
                continue;
            }
            let held = match (text_of(&f["opened"]), text_of(&f["holder"])) {
                ("them", _) | ("", "them") => BAD,
                ("us", _) | ("", "us") => CALM,
                _ => GOLD,
            };
            p.circle(at, 17.0, fine::DEEP.gamma_multiply(0.9), Stroke::new(2.5, held));
            star(p, at, 1.0);
            if over.is_some_and(|m| m.distance(at) < 18.0) {
                *tip = Some((kit.say(&format!("find.{}", text_of(&f["id"]))), on));
            }
        }
    }

    fn people(&self, ui: &Ui, kit: &Kit, p: &Painter, view: &View) {
        for one in list(&self.around["team"]) {
            let on = place(one);
            let at = view.at(on.x, on.y);
            needle(p, at, num(&one["turn"]) as f32, CALM);
            let name = text_of(&one["name"]);
            if name.is_empty() {
                continue;
            }
            let wide = p.layout_no_wrap(name.to_owned(), Weight::Medium.font(SMALL), CALM).size().x;
            let plate = Rect::from_min_size(at + vec2(13.0, -10.0), vec2(wide + 10.0, 20.0));
            p.rect_filled(plate, 0.0, fine::DEEP.gamma_multiply(0.75));
            kit.write(p, plate.center(), Align2::CENTER_CENTER, name, SMALL, TEXT, Weight::Medium);
        }
        for one in list(&self.around["points"]) {
            let on = place(one);
            let at = view.at(on.x, on.y);
            p.circle_stroke(at, 9.0, Stroke::new(2.5, CALM));
            let words = kit.words.with("chat.point", &[("name", text_of(&one["name"]))]);
            kit.write(p, at + vec2(13.0, 0.0), Align2::LEFT_CENTER, &words, SMALL, CALM, Weight::Medium);
        }
        let me = self.me();
        let at = view.at(me.x, me.y);
        needle(p, at, num(&self.around["me"]["turn"]) as f32, GOLD);
        if view.room.contains(at) {
            let on = Rect::from_center_size(at, Vec2::splat(22.0));
            let r = ui.interact(on, ui.scope_id().with("me"), Sense::hover());
            kit.speak(&r, &kit.say("map.me"), true);
        }
    }

    /// A line of a round length, low on the right.
    fn measure(&self, kit: &Kit, p: &Painter, view: &View) {
        let most = 170.0 * view.scale;
        let ten = 10f32.powf(most.log10().floor());
        let long = [5.0, 2.0, 1.0].into_iter().map(|n| n * ten).find(|n| *n <= most).unwrap_or(ten);
        let wide = long / view.scale;
        let from = pos2(view.room.right() - wide - 90.0, view.room.bottom() - 26.0);
        let words = metres(kit, long);
        measured::line(p, from, from + vec2(wide, 0.0), 1.5, measured::BONE, true);
        for x in [0.0, wide] {
            measured::line(p, from + vec2(x, -5.0), from + vec2(x, 0.0), 1.5, measured::BONE, true);
        }
        kit.write(p, from + vec2(wide / 2.0, -12.0), Align2::CENTER_CENTER, &words, SMALL, HEAD, Weight::Medium);
    }

    fn foot(&mut self, ui: &Ui, kit: &Kit, on: Rect, room: Rect, over: Option<(Vec2, f32)>) {
        let words = over.and_then(|(at, high)| {
            let square = square(self.side(), at)?;
            let far = metres(kit, (at - self.me()).length());
            let high = kit.words.number(f64::from(high), 0);
            Some(kit.words.with("map.high", &[("square", &*square), ("high", &*high), ("distance", &*far)]))
        });
        if let Some(words) = words {
            let at = pos2(room.center().x, on.center().y);
            measured::words(ui.painter(), at, egui::Align::Center, &words, SMALL, measured::DIM, Weight::Medium, true);
        }
        let mut x = on.left();
        let mut pressed = [false; 2];
        for (key, pressed) in ["map.here", "map.whole"].iter().zip(&mut pressed) {
            let r = measured::word_button(ui, kit, pos2(x, on.top()), &kit.say(key), measured::ITEM, false, true);
            x = r.rect.right() + 26.0;
            *pressed = r.clicked();
        }
        if pressed[0] {
            self.middle = self.me();
            self.scale = self.scale.min(FIRST);
        }
        if pressed[1] {
            self.scale = self.farthest(room);
        }
    }

    /// The rod of a prospector. It listens for what is chosen above it.
    fn rod(&mut self, ui: &Ui, kit: &Kit, on: Rect) {
        let rod = &self.ground["rod"];
        let (item, seeks) = (text_of(&rod["item"]), text_of(&rod["seeks"]));
        let p = ui.painter();
        let picture = Rect::from_center_size(on.left_center() + vec2(44.0, 2.0), Vec2::splat(88.0));
        let listens = !rod["listens"].is_null();
        if item.is_empty() {
            missing(kit, p, "item.hazel_rod", picture, 0.8);
        } else {
            // It trembles as long as it listens.
            let shake = if listens { (ui.input(|i| i.time) * 47.0).sin() as f32 * 1.2 } else { 0.0 };
            kit.draw_icon(p, &format!("item.{item}"), picture.translate(vec2(shake, 0.0)), Color32::WHITE);
        }
        let hears = seeks.is_empty() || list(&rod["hears"]).iter().any(|i| i == seeks);
        let words = match (item.is_empty(), hears, seeks.is_empty()) {
            (true, ..) => kit.say("map.rod.none"),
            (_, false, _) => kit.words.with("map.rod.weak", &[("item", &*kit.words.name("item", seeks))]),
            (.., true) => kit.say("map.rod.any"),
            _ => kit.words.name("item", seeks),
        };
        let left = on.left() + 102.0;
        let colour = if hears && !item.is_empty() { measured::DIM } else { BAD };
        let can = hears && !item.is_empty() && !listens;
        let at = pos2(left, on.center().y - 22.0);
        let r = measured::word_button(ui, kit, at, &kit.say("map.rod.listen"), measured::NAME, listens, can);
        measured::fitted(p, pos2(left, at.y + 36.0), on.right() - left, &words, SMALL, colour, Weight::Medium);
        if can && r.clicked() {
            self.wish = Some(json!({"do": "listen"}));
        }
    }

    /// Everything that can be dug, with the nearest place of each. What nobody has found yet is an outline.
    fn finder(&mut self, ui: &mut Ui, kit: &Kit, on: Rect) {
        let me = self.me();
        let closest = |all: &Value, item: &str| {
            let there = list(all).iter().filter(|o| o["item"] == item).map(|o| place(o) - me);
            there.min_by(|a, b| a.length().total_cmp(&b.length()))
        };
        let mut kinds: Vec<&str> = vec![];
        for o in list(&self.ground["ore"]).iter().chain(list(&self.ground["said"])) {
            let item = text_of(&o["item"]);
            if !kinds.contains(&item) {
                kinds.push(item);
            }
        }
        // Whether it was found, and where the nearest is.
        let mut nearest: Vec<(&str, bool, Vec2)> = (kinds.into_iter())
            .filter_map(|item| {
                let found = closest(&self.ground["ore"], item);
                Some((item, found.is_some(), found.or_else(|| closest(&self.ground["said"], item))?))
            })
            .collect();
        // By name: a list in order of distance would jump about while walking.
        nearest.sort_by_cached_key(|(item, found, _)| (!found, kit.words.name("item", item)));
        let mut pressed = None;
        let mut shown = nearest.iter().find(|(item, ..)| *item == self.find);
        let mut rest = on;
        let head = cut_top(&mut rest, 56.0);
        scrolled(ui, rest, "ores", |ui| {
            const COLUMNS: usize = 5;
            let step = (ui.available_width() - 10.0) / COLUMNS as f32;
            let rows = nearest.len().div_ceil(COLUMNS) as f32;
            let all = ui.allocate_exact_size(vec2(step * COLUMNS as f32, rows * step), Sense::hover()).0;
            for (i, one) in nearest.iter().enumerate() {
                let (item, found, to) = one;
                let at = all.min + vec2((i % COLUMNS) as f32 * step, (i / COLUMNS) as f32 * step);
                let place = Rect::from_min_size(at, Vec2::splat(step)).shrink(4.0);
                let name = kit.words.name("item", item);
                let kind = if *item == self.find { Card::Chosen } else { Card::Plain };
                let r = kit.card(ui, place, ui.scope_id().with(("ore", *item)), &name, kind);
                let near = r.hovered() || r.has_focus();
                if near {
                    shown = Some(one);
                }
                let quiet = !near && !self.find.is_empty() && kind != Card::Chosen;
                let key = format!("item.{item}");
                if *found {
                    let tint = if quiet { Color32::from_white_alpha(130) } else { Color32::WHITE };
                    kit.draw_icon(ui.painter(), &key, place.shrink(2.0), tint);
                } else {
                    let strength = if quiet { 0.35 } else { 0.8 };
                    missing(kit, ui.painter(), &key, place.shrink(3.0), strength);
                }
                if r.clicked() {
                    pressed = Some(((*item).to_owned(), *to));
                }
            }
        });
        let p = ui.painter();
        let (name, where_) = match shown {
            Some((item, found, to)) => {
                let gaps = [("distance", &*metres(kit, to.length())), ("way", &*way(kit, *to))];
                let key = if *found { "map.nearest" } else { "map.about" };
                (kit.words.name("item", item), kit.words.with(key, &gaps))
            }
            None => (kit.say("map.find"), String::new()),
        };
        measured::fitted(p, head.min, head.width(), &name, measured::ITEM, measured::BONE, Weight::Title);
        let at = head.min + vec2(0.0, 24.0);
        measured::words(p, at, egui::Align::Min, &where_, SMALL, measured::DIM, Weight::Regular, false);
        let Some((item, to)) = pressed else { return };
        let again = self.find == item;
        // The rod listens for the same.
        if !self.ground["rod"].is_null() {
            self.wish = Some(json!({"do": "seek", "item": if again { "" } else { &*item }}));
        }
        if again {
            self.find.clear();
            return;
        }
        self.find = item;
        // So far out that the nearest one is seen together with the player.
        self.middle = me + to / 2.0;
        self.scale = self.scale.max(to.length() / 380.0).max(1.0);
    }
}

/// What nobody has found yet: its lines in light, and the thing itself only as a shade.
fn missing(kit: &Kit, p: &Painter, key: &str, on: Rect, strength: f32) {
    kit.draw_icon(p, key, on, Color32::from_white_alpha((62.0 * strength) as u8));
    kit.look.pieces.outline(p, key, on, 0.6 * strength);
}

/// How rich a vein is: a dot for poor, two for usual, three for rich, four and more for a lode.
fn richness(p: &Painter, at: Pos2, purity: u32) {
    let dots = match purity {
        0 => return,
        1..75 => 1,
        75..150 => 2,
        150..250 => 3,
        _ => 4 + (purity - 250) / 75,
    };
    for i in 0..dots {
        let at = at + vec2((i as f32 - (dots as f32 - 1.0) / 2.0) * 5.0, 0.0);
        p.circle(at, 1.7, measured::LIT, Stroke::new(1.0, fine::DEEP));
    }
}

/// What a rod said, on the sheet.
struct Ring {
    middle: Pos2,
    span: [f32; 2],
    quarter: u8,
}

impl Ring {
    /// How likely the vein lies here, 0 to 1.
    fn says(&self, at: Pos2) -> f32 {
        let (to, [inner, outer]) = (at - self.middle, self.span);
        let there = match self.quarter {
            1 => to.x >= 0.0 && to.y <= 0.0,
            2 => to.x <= 0.0 && to.y <= 0.0,
            3 => to.x >= 0.0 && to.y >= 0.0,
            4 => to.x <= 0.0 && to.y >= 0.0,
            _ => true,
        };
        let off = (to.length() - (inner + outer) / 2.0).abs() / ((outer - inner) / 2.0).max(1.0);
        if there && off < 1.0 {
            1.0 - off * off
        } else {
            0.0
        }
    }
}

/// The light where all these rings lie over each other.
fn crossing(p: &Painter, room: Rect, rings: &[Ring], strength: f32) {
    const CELLS: usize = 90;
    // Nothing lies outside of the smallest.
    let Some(least) = rings.iter().min_by(|a, b| a.span[1].total_cmp(&b.span[1])) else { return };
    let on = Rect::from_center_size(least.middle, Vec2::splat(2.0 * least.span[1])).intersect(room.expand(8.0));
    if !on.is_positive() {
        return;
    }
    let step = on.size() / CELLS as f32;
    let mut mesh = Mesh::default();
    let row = CELLS as u32 + 1;
    for i in 0..row * row {
        let at = on.min + vec2((i % row) as f32, (i / row) as f32) * step;
        let likely = rings.iter().map(|r| r.says(at)).product::<f32>();
        mesh.colored_vertex(at, measured::LIT.gamma_multiply(0.62 * likely * strength));
        if i % row > 0 && i >= row {
            // Most of the sheet is dark, and needs no triangles.
            let of = [i - row - 1, i - row, i - 1, i];
            if of.iter().any(|n| mesh.vertices[*n as usize].color.a() > 0) {
                mesh.add_triangle(of[0], of[1], of[2]);
                mesh.add_triangle(of[2], of[1], of[3]);
            }
        }
    }
    p.add(Shape::mesh(mesh));
}

/// A ring, or a quarter of one, brightest in its middle, where the vein most likely is.
fn band(p: &Painter, middle: Pos2, [inner, outer]: [f32; 2], quarter: u8, colour: Color32) {
    const STEPS: usize = 128;
    // From the east against the clock, as angles go here with north up.
    let (from, part) = match quarter {
        1 => (0.0, 0.25),
        2 => (0.25, 0.25),
        4 => (0.5, 0.25),
        3 => (0.75, 0.25),
        _ => (0.0, 1.0),
    };
    let steps = (STEPS as f32 * part) as usize;
    let mut mesh = Mesh::default();
    let across = [(0.0, 0.0), (0.3, 0.16), (0.5, 0.24), (0.7, 0.16), (1.0, 0.0)];
    let rows = across.len() as u32;
    let mut edges = [vec![], vec![]];
    for i in 0..=steps {
        let turn = (from + part * i as f32 / steps as f32) * TAU;
        let way = vec2(turn.cos(), -turn.sin());
        for (edge, radius) in edges.iter_mut().zip([inner, outer]) {
            edge.push(middle + way * radius);
        }
        for (part, strength) in across {
            mesh.colored_vertex(middle + way * (inner + (outer - inner) * part), colour.gamma_multiply(strength));
        }
        if i > 0 {
            let n = i as u32 * rows;
            for k in 1..rows {
                mesh.add_triangle(n - rows + k - 1, n - rows + k, n + k - 1);
                mesh.add_triangle(n + k - 1, n - rows + k, n + k);
            }
        }
    }
    p.add(Shape::mesh(mesh));
    for edge in edges {
        p.add(Shape::line(edge, Stroke::new(1.0, colour.gamma_multiply(0.38))));
    }
}

fn dashes(p: &Painter, middle: Pos2, radius: f32, colour: Color32) {
    let steps = ((radius * TAU / 14.0) as usize).clamp(24, 400);
    let at = |i: f32| middle + Vec2::angled(i / steps as f32 * TAU) * radius;
    for i in 0..steps {
        p.line_segment([at(i as f32), at(i as f32 + 0.45)], Stroke::new(1.2, colour));
    }
}

/// Words beside the mouse, inside of the map.
fn label(kit: &Kit, p: &Painter, room: Rect, at: Pos2, first: &str, second: &str) {
    let wide =
        |words: &str, size: f32, weight: Weight| p.layout_no_wrap(words.to_owned(), weight.font(size), TEXT).size().x;
    let size = vec2(wide(first, BODY, Weight::Bold).max(wide(second, SMALL, Weight::Regular)) + 24.0, 52.0);
    let mut from = at + vec2(16.0, 14.0);
    from = from.min(room.max - size - vec2(6.0, 6.0));
    let on = Rect::from_min_size(from, size);
    kit.look.plate(p, "leaf", on.expand(3.0));
    kit.write(p, on.min + vec2(12.0, 15.0), Align2::LEFT_CENTER, first, BODY, fine::NAME, Weight::Bold);
    kit.write(p, on.min + vec2(12.0, 36.0), Align2::LEFT_CENTER, second, SMALL, SOFT, Weight::Regular);
}

/// A compass needle that shows where somebody looks.
fn needle(p: &Painter, at: Pos2, turn: f32, colour: Color32) {
    let ahead = Vec2::angled(turn * TAU - TAU / 4.0);
    let side = vec2(-ahead.y, ahead.x);
    p.circle(at, 11.0, fine::DEEP.gamma_multiply(0.7), Stroke::new(1.0, colour.gamma_multiply(0.8)));
    let to = |a: f32, s: f32| at + ahead * a + side * s;
    // Two halves, because with its notch it isn't convex.
    for s in [-1.0, 1.0] {
        let shade = if s > 0.0 { colour } else { colour.lerp_to_gamma(Color32::WHITE, 0.35) };
        p.add(Shape::convex_polygon(vec![to(14.0, 0.0), to(-8.0, 7.0 * s), to(-4.0, 0.0)], shade, Stroke::NONE));
    }
}

/// A mark: a small banner on a pole, whose foot is the place. Each kind has its own shape
/// and colour.
fn flag(p: &Painter, kind: &str, at: Pos2) {
    let colour = match kind {
        "danger" => BAD,
        "dig" => CALM,
        _ => GOLD,
    };
    let to = |x: f32, y: f32| at + vec2(x, y);
    let shape = match kind {
        "danger" => vec![to(0.0, -23.0), to(16.0, -16.0), to(0.0, -9.0)],
        "dig" => vec![to(0.0, -23.0), to(13.0, -23.0), to(13.0, -10.0), to(0.0, -10.0)],
        _ => vec![to(0.0, -23.0), to(17.0, -23.0), to(11.0, -16.0), to(17.0, -9.0), to(0.0, -9.0)],
    };
    // A dark edge around all of it, so that it stands out from any ground.
    p.circle_filled(at, 4.5, fine::DEEP);
    p.line_segment([at, to(0.0, -23.0)], Stroke::new(5.0, fine::DEEP));
    p.add(Shape::closed_line(shape.clone(), Stroke::new(3.5, fine::DEEP)));
    p.circle_filled(at, 3.0, colour);
    p.line_segment([at, to(0.0, -22.0)], Stroke::new(2.0, colour));
    // With its notch the banner isn't convex: it is painted in three parts.
    let parts: &[[usize; 3]] = match shape.len() {
        5 => &[[0, 1, 2], [2, 3, 4], [0, 2, 4]],
        4 => &[[0, 1, 2], [0, 2, 3]],
        _ => &[[0, 1, 2]],
    };
    for part in parts {
        p.add(Shape::convex_polygon(part.iter().map(|&i| shape[i]).collect(), colour, Stroke::NONE));
    }
}

/// The signs of places on a dark disc.
fn sign(p: &Painter, kind: &str, at: Pos2, size: f32) {
    p.circle(at, size / 2.0, fine::DEEP.gamma_multiply(0.9), fine::line(p, 0.9));
    let to = |x: f32, y: f32| at + vec2(x, y) * size;
    let colour = match kind {
        "raid_camp" => BAD,
        "town" | "visitor_gate" => HEAD,
        // What the team found itself.
        _ => fine::NAME,
    };
    let stroke = Stroke::new((size * 0.07).max(1.0), colour);
    let ways: &[&[(f32, f32)]] = match kind {
        "stairs" | "stairs_down" => {
            &[&[(-0.3, 0.24), (-0.1, 0.24), (-0.1, 0.0), (0.1, 0.0), (0.1, -0.24), (0.3, -0.24)]]
        }
        "exit" | "deep_exit" => &[&[(-0.32, 0.0), (0.30, 0.0)], &[(0.06, -0.24), (0.3, 0.0), (0.06, 0.24)]],
        // A church between two roofs.
        "town" => &[
            &[(-0.32, 0.22), (-0.32, 0.0), (-0.2, -0.1), (-0.08, 0.0)],
            &[(-0.08, 0.22), (-0.08, -0.14), (0.0, -0.36), (0.08, -0.14), (0.08, 0.22)],
            &[(0.08, 0.0), (0.2, -0.1), (0.32, 0.0), (0.32, 0.22), (-0.32, 0.22)],
        ],
        // Two roofs.
        "village" => &[
            &[(-0.3, 0.2), (-0.3, -0.02), (-0.16, -0.18), (-0.02, -0.02), (-0.02, 0.2), (-0.3, 0.2)],
            &[(0.04, 0.2), (0.04, 0.04), (0.18, -0.1), (0.32, 0.04), (0.32, 0.2), (0.04, 0.2)],
        ],
        "visitor_gate" => {
            &[&[(-0.2, 0.26), (-0.2, -0.04), (-0.12, -0.2), (0.0, -0.3), (0.12, -0.2), (0.2, -0.04), (0.2, 0.26)]]
        }
        // A broken column beside a whole one.
        "ruin" => &[
            &[(-0.18, 0.24), (-0.18, -0.24), (-0.06, -0.24), (-0.06, 0.24)],
            &[(0.08, 0.24), (0.08, -0.02), (0.13, 0.04), (0.2, -0.08), (0.2, 0.24)],
            &[(-0.3, 0.24), (0.3, 0.24)],
        ],
        // The mouth of a cave.
        "cave" => &[
            &[(-0.3, 0.22), (-0.2, -0.1), (0.0, -0.26), (0.2, -0.1), (0.3, 0.22), (-0.3, 0.22)],
            &[(-0.1, 0.22), (-0.06, 0.04), (0.02, -0.02), (0.11, 0.08), (0.12, 0.22)],
        ],
        // A small house with a pointed arch.
        "shrine" => &[
            &[(-0.2, 0.26), (-0.2, -0.06), (0.0, -0.3), (0.2, -0.06), (0.2, 0.26), (-0.2, 0.26)],
            &[(-0.07, 0.26), (-0.07, 0.08), (0.0, -0.02), (0.07, 0.08), (0.07, 0.26)],
        ],
        // A broken wheel.
        "wreck" => &[
            &[(0.05, -0.27), (-0.19, -0.19), (-0.27, 0.0), (-0.19, 0.19), (0.0, 0.27), (0.19, 0.19), (0.27, 0.0)],
            &[(0.0, 0.0), (-0.19, -0.19)],
            &[(0.0, 0.0), (-0.19, 0.19)],
            &[(0.0, 0.0), (0.27, 0.0)],
        ],
        "watchtower" => &[
            &[(-0.14, 0.28), (-0.1, -0.1), (-0.16, -0.1), (-0.16, -0.28), (-0.05, -0.28), (-0.05, -0.2)],
            &[(-0.05, -0.2), (0.05, -0.2), (0.05, -0.28), (0.16, -0.28), (0.16, -0.1), (0.1, -0.1), (0.14, 0.28)],
            &[(-0.14, 0.28), (0.14, 0.28)],
        ],
        // A hammer.
        "old_workshop" => {
            &[&[(-0.2, -0.18), (0.14, -0.26), (0.2, -0.1), (-0.14, -0.02), (-0.2, -0.18)], &[(0.0, -0.06), (0.1, 0.28)]]
        }
        // One roof and a fence.
        "farmstead" => &[
            &[(-0.28, 0.2), (-0.28, -0.04), (-0.1, -0.22), (0.08, -0.04), (0.08, 0.2), (-0.28, 0.2)],
            &[(0.08, 0.06), (0.32, 0.06)],
            &[(0.18, -0.02), (0.18, 0.2)],
            &[(0.3, -0.02), (0.3, 0.2)],
        ],
        // Its tower and four sails.
        "windmill" => &[
            &[(-0.12, 0.28), (-0.07, -0.08), (0.07, -0.08), (0.12, 0.28), (-0.12, 0.28)],
            &[(-0.24, -0.32), (0.24, 0.16)],
            &[(0.24, -0.32), (-0.24, 0.16)],
        ],
        // Two stones with one across them.
        "stone_circle" => &[
            &[(-0.18, 0.24), (-0.18, -0.14)],
            &[(0.18, 0.24), (0.18, -0.14)],
            &[(-0.28, -0.2), (0.28, -0.2)],
            &[(0.0, 0.24), (0.0, 0.08)],
        ],
        // A smoking mound.
        "charcoal_camp" => &[
            &[(-0.28, 0.22), (-0.16, 0.0), (0.0, -0.06), (0.16, 0.0), (0.28, 0.22), (-0.28, 0.22)],
            &[(0.0, -0.12), (0.06, -0.2), (0.0, -0.26), (0.06, -0.34)],
        ],
        // A bow with its arrow.
        "hunting_lodge" => &[
            &[(-0.08, -0.3), (0.12, -0.16), (0.18, 0.0), (0.12, 0.16), (-0.08, 0.3), (-0.08, -0.3)],
            &[(-0.26, 0.0), (0.3, 0.0)],
        ],
        // Two crossed swords.
        "battlefield" => &[
            &[(-0.24, -0.26), (0.2, 0.22)],
            &[(0.24, -0.26), (-0.2, 0.22)],
            &[(0.04, 0.24), (0.22, 0.06)],
            &[(-0.04, 0.24), (-0.22, 0.06)],
        ],
        // A fish.
        "fishing_hut" => &[
            &[(-0.3, 0.0), (-0.1, -0.14), (0.12, 0.0), (-0.1, 0.14), (-0.3, 0.0)],
            &[(0.12, 0.0), (0.3, -0.14), (0.3, 0.14), (0.12, 0.0)],
        ],
        // A tent.
        _ => &[&[(0.0, -0.26), (-0.28, 0.2), (0.28, 0.2), (0.0, -0.26)], &[(0.0, -0.02), (0.0, 0.2)]],
    };
    for way in ways {
        p.add(Shape::line(way.iter().map(|(x, y)| to(*x, *y)).collect(), stroke));
    }
}

/// A gold star of four long points and four short ones.
fn star(p: &Painter, at: Pos2, size: f32) {
    let point = |k: usize| {
        let far = if k % 2 == 1 {
            3.5
        } else if k.is_multiple_of(4) {
            12.0
        } else {
            7.5
        };
        at + Vec2::angled(k as f32 * TAU / 16.0 - TAU / 4.0) * far * size
    };
    for k in (0..16).step_by(2) {
        p.add(Shape::convex_polygon(vec![at, point(k + 15), point(k), point(k + 1)], GOLD, Stroke::NONE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squares_are_called_like_on_a_chessboard() {
        assert_eq!(square(8192.0, vec2(-4000.0, 4000.0)).as_deref(), Some("A1"));
        assert_eq!(square(8192.0, vec2(4000.0, 4000.0)).as_deref(), Some("H1"));
        assert_eq!(square(8192.0, vec2(-1500.0, -4000.0)).as_deref(), Some("C8"));
        assert_eq!(square(8192.0, vec2(4100.0, 0.0)), None);
    }

    #[test]
    fn the_view_goes_there_and_back() {
        let room = Rect::from_min_size(pos2(40.0, 90.0), vec2(800.0, 500.0));
        let view = View { room, middle: vec2(300.0, -200.0), scale: 2.0 };
        assert_eq!(view.at(300.0, -200.0), room.center());
        // North is up.
        assert!(view.at(300.0, 0.0).y < room.center().y);
        assert!((view.land(view.at(120.0, 77.0)) - vec2(120.0, 77.0)).length() < 0.01);
    }
}
