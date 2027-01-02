//! The parts that every screen is made of: words, icons, cards, buttons, bars and windows, all of them in the look of
//! `measured.rs`: no boxes, big pictures, light under what is chosen and under the one button for the work.

use crate::fine;
use crate::look::*;
use crate::measured;
use crate::screens::quick::Thing;
use crate::words::Words;
use egui::{
    pos2, vec2, Align, Align2, Color32, Id, Layout, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, UiBuilder, Vec2,
};
use serde_json::Value;

/// How wide the things beside the running game stand.
pub const BESIDE: f32 = 416.0;
/// Space between things.
pub const GAP: f32 = 8.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Plain,
    /// The one thing to do on a screen.
    Main,
    /// The one of several words side by side that holds now.
    Chosen,
}

/// How a card looks, before the pointer comes near.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Card {
    Plain,
    Chosen,
    Off,
}

/// One wish to make something by hand: so many runs of a recipe, and how many are done.
pub struct Making {
    pub recipe: String,
    pub times: u64,
    pub done: u64,
    /// How long one run takes, and since when the one under work goes on.
    pub seconds: f64,
    pub since: Option<f64>,
    /// The bench it waits for, when the player has walked away from it.
    pub waits: Option<String>,
}

pub struct Kit {
    pub look: Look,
    pub words: Words,
    /// Everything on this frame that can be pressed, by its words.
    pub spoken: std::cell::RefCell<Vec<(String, Rect, bool)>>,
    /// One of them was pressed on this frame, for the click that is heard.
    pub clicked: std::cell::Cell<bool>,
    /// What the player asked to have made by hand and has not got yet, the one under work first.
    pub making: Vec<Making>,
    /// The recipe of the last run that was done, and when.
    pub made: Option<(String, f64)>,
    /// What the pointer is on and could go on a quick slot: a number key puts it there.
    pub near: std::cell::RefCell<Option<Thing>>,
    /// A controller is in use: its button is shown where a key would be.
    pub pad: bool,
    /// Others watch the screen: names, codes and addresses are not shown.
    pub hides: bool,
    /// What is written on the key that uses things.
    pub use_key: String,
    /// What is written on the key of each action.
    pub keys: std::collections::BTreeMap<String, String>,
    /// The room beside the title of the last window, for the tabs.
    pub top: std::cell::Cell<Option<Rect>>,
}

/// A number in an answer of the core.
pub fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

pub fn text_of(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

pub fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

pub fn yes(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}

/// The rest of `r` after a strip on one side was cut off, with the usual space in between.
pub fn cut_left(r: &mut Rect, width: f32) -> Rect {
    let strip = Rect::from_min_max(r.min, pos2(r.left() + width, r.bottom()));
    r.min.x += width + 14.0;
    strip
}

pub fn cut_right(r: &mut Rect, width: f32) -> Rect {
    let strip = Rect::from_min_max(pos2(r.right() - width, r.top()), r.max);
    r.max.x -= width + 14.0;
    strip
}

pub fn cut_top(r: &mut Rect, height: f32) -> Rect {
    let strip = Rect::from_min_max(r.min, pos2(r.right(), r.top() + height));
    r.min.y += height + 12.0;
    strip
}

pub fn cut_bottom(r: &mut Rect, height: f32) -> Rect {
    let strip = Rect::from_min_max(pos2(r.left(), r.bottom() - height), r.max);
    r.max.y -= height + 12.0;
    strip
}

/// Puts things into a part of the screen, from top to bottom.
pub fn inside<R>(ui: &mut Ui, on: Rect, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let builder = UiBuilder::new().id_salt(name).max_rect(on).layout(Layout::top_down(Align::Min));
    ui.scope_builder(builder, add).inner
}

/// The same with a bar at the side when there is more than fits.
pub fn scrolled<R>(ui: &mut Ui, on: Rect, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    inside(ui, on, name, |ui| {
        egui::ScrollArea::vertical().id_salt(name).auto_shrink([false, false]).show(ui, add).inner
    })
}

impl Kit {
    pub fn say(&self, key: &str) -> String {
        self.words.say(key)
    }

    // Words

    /// "Version 0.1.0": the number that players name when something is wrong.
    pub fn version(&self) -> String {
        self.words.with("kit.version", &[("n", env!("CARGO_PKG_VERSION"))])
    }

    /// Words that wrap at the edge.
    pub fn text(&self, ui: &mut Ui, words: impl Into<String>, size: f32, colour: Color32, weight: Weight) -> Response {
        ui.add(egui::Label::new(rich(words, size, colour, weight)).wrap().selectable(false))
    }

    /// What tells who plays or where: dots while others watch.
    pub fn secret(&self, words: &str) -> String {
        if self.hides && !words.is_empty() {
            "\u{2022}".repeat(6)
        } else {
            words.to_owned()
        }
    }

    /// One line that ends in dots when there is no room.
    pub fn line(&self, ui: &mut Ui, words: impl Into<String>, size: f32, colour: Color32, weight: Weight) -> Response {
        ui.add(egui::Label::new(rich(words, size, colour, weight)).truncate().selectable(false))
    }

    /// Painted at a place, without a part in the layout. Returns its width.
    pub fn write(
        &self,
        p: &Painter,
        at: Pos2,
        side: Align2,
        words: &str,
        size: f32,
        colour: Color32,
        weight: Weight,
    ) -> f32 {
        p.text(at, side, words, weight.font(size), colour).width()
    }

    /// One line painted at a place and cut off at `width`.
    pub fn write_in(&self, p: &Painter, at: Pos2, width: f32, words: &str, size: f32, colour: Color32, weight: Weight) {
        let mut job = egui::text::LayoutJob::simple_singleline(words.to_owned(), weight.font(size), colour);
        job.wrap = egui::text::TextWrapping::truncate_at_width(width);
        let galley = p.layout_job(job);
        p.galley(at, galley, colour);
    }

    pub fn heading(&self, ui: &mut Ui, words: &str) {
        ui.spacing_mut().item_spacing.y = 0.0;
        self.text(ui, words, measured::ITEM, HEAD, Weight::Title);
        ui.allocate_exact_size(vec2(ui.available_width(), 7.0), Sense::hover());
        ui.spacing_mut().item_spacing.y = GAP;
    }

    // Icons

    /// The icon of an item without a picture of its own is that of its kind.
    pub fn icon_key(&self, key: &str) -> String {
        if self.look.has_icon(key) || self.look.has_model(key) {
            return key.to_owned();
        }
        let kind = key.strip_prefix("item.").map(|item| match self.words.category(item) {
            // meals and drinks have no picture of their own yet: a sheaf says where they come from
            "food" => "category.crop".to_owned(),
            other => format!("category.{other}"),
        });
        kind.filter(|k| self.look.has_icon(k)).unwrap_or_else(|| "ui.hammer".to_owned())
    }

    pub fn draw_icon(&self, p: &Painter, key: &str, on: Rect, tint: Color32) {
        self.look.icon(p, &self.icon_key(key), on, tint);
    }

    pub fn icon(&self, ui: &mut Ui, key: &str, size: f32) -> Response {
        let (place, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        self.draw_icon(ui.painter(), key, place, Color32::WHITE);
        response
    }

    /// An item in a tile, with how much of it there is in the corner.
    pub fn slot(&self, ui: &mut Ui, item: &str, amount: Option<f64>, size: f32, name: &str) -> Response {
        let (place, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
        let p = ui.painter();
        self.look.plate(p, name, place);
        self.draw_icon(p, &format!("item.{item}"), place.shrink(size * 0.13), Color32::WHITE);
        if let Some(n) = amount.filter(|n| *n > 0.0) {
            self.count(p, place.right_bottom() - vec2(5.0, 2.0), &self.words.amount(item, n));
        }
        response
    }

    /// A small number that stays readable on a picture.
    pub fn count(&self, p: &Painter, corner: Pos2, words: &str) {
        for by in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0), vec2(1.0, 1.5)] {
            self.write(p, corner + by, Align2::RIGHT_BOTTOM, words, SMALL, COAL, Weight::Bold);
        }
        self.write(p, corner, Align2::RIGHT_BOTTOM, words, SMALL, TEXT, Weight::Bold);
    }

    // Things to press

    pub fn button(&self, ui: &mut Ui, words: &str, kind: Kind, on: bool, size: Vec2) -> Response {
        let (place, response) = ui.allocate_exact_size(size, if on { Sense::click() } else { Sense::hover() });
        self.paint_button(ui, place, &response, words, kind, on);
        self.speak(&response, words, on);
        response
    }

    pub fn button_at(&self, ui: &Ui, place: Rect, words: &str, kind: Kind, on: bool) -> Response {
        let sense = if on { Sense::click() } else { Sense::hover() };
        let response = ui.interact(place, ui.scope_id().with(words), sense);
        self.paint_button(ui, place, &response, words, kind, on);
        self.speak(&response, words, on);
        response
    }

    fn paint_button(&self, ui: &Ui, place: Rect, response: &Response, words: &str, kind: Kind, on: bool) {
        let near = on && (response.hovered() || response.has_focus());
        let down = on && response.is_pointer_button_down_on();
        let p = ui.painter();
        let colour = match (on, kind) {
            (false, _) => measured::OFF,
            (true, Kind::Main | Kind::Chosen) => measured::BONE,
            (true, Kind::Plain) if near => measured::BONE,
            (true, Kind::Plain) => measured::DIM,
        };
        if kind == Kind::Main {
            measured::rising(p, place, on, near, down);
        } else if down {
            p.rect_filled(place, 0.0, measured::shade(0.5));
        }
        let weight = if kind == Kind::Main { Weight::Bold } else { Weight::Medium };
        let mut size = BODY;
        let long = p.layout_no_wrap(words.to_owned(), weight.font(size), colour).size().x;
        if long > place.width() - 6.0 {
            size = (size * (place.width() - 6.0) / long).floor().max(measured::LEAST - 2.0);
        }
        let middle = place.center() + vec2(0.0, if down { 1.0 } else { 0.0 });
        let wide = self.write(p, middle, Align2::CENTER_CENTER, words, size, colour, weight);
        // Words that can be pressed stand on a line of their own length.
        let y = (middle.y + size * 0.75).min(place.bottom() - 1.0);
        let (from, to) = (pos2(middle.x - wide / 2.0, y), pos2(middle.x + wide / 2.0, y));
        match kind {
            Kind::Main => {}
            Kind::Chosen => measured::lit_line(p, from, to, measured::STROKE, 1.0),
            Kind::Plain => {
                let strength = match (on, near) {
                    (false, _) => 0.12,
                    (true, false) => 0.4,
                    (true, true) => 0.95,
                };
                measured::line(p, from, to, 1.0, measured::faded(measured::BONE, strength), false);
            }
        }
    }

    /// A small square with a line of light in it when it is on.
    pub fn check(&self, ui: &mut Ui, words: &str, on: bool) -> Response {
        let (place, r) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 28.0), Sense::click());
        let near = r.hovered() || r.has_focus();
        let p = ui.painter();
        let box_ = Rect::from_center_size(place.left_center() + vec2(10.0, 0.0), Vec2::splat(16.0));
        let edge = Stroke::new(1.0, measured::faded(measured::BONE, if near { 1.0 } else { 0.6 }));
        p.rect_stroke(box_, 3.0, edge, egui::StrokeKind::Inside);
        if on {
            let (a, b, c) = (box_.left_center() + vec2(2.0, 0.0), box_.center_bottom(), box_.right_top());
            measured::lit_line(p, a, b - vec2(1.0, 3.0), measured::STROKE, 1.0);
            measured::lit_line(p, b - vec2(1.0, 3.0), c + vec2(1.0, -1.0), measured::STROKE, 1.0);
        }
        let colour = if near { measured::BONE } else { measured::DIM };
        self.write(p, place.left_center() + vec2(30.0, 0.0), Align2::LEFT_CENTER, words, BODY, colour, Weight::Regular);
        self.speak(&r, words, true);
        r
    }

    /// Something in a list or a grid that can be pressed: a fine line under it, and light when it
    /// is the chosen one. Draw on it afterwards.
    pub fn card(&self, ui: &Ui, place: Rect, id: Id, words: &str, kind: Card) -> Response {
        let response = ui.interact(place, id, if kind == Card::Off { Sense::hover() } else { Sense::click() });
        let near = response.hovered() || response.has_focus();
        let name = match kind {
            Card::Chosen => "card_hot",
            Card::Off => "card_off",
            Card::Plain if near => "card_over",
            Card::Plain => "card",
        };
        self.look.plate(ui.painter(), name, place.expand(3.0));
        self.speak(&response, words, kind != Card::Off);
        response
    }

    /// Something in a column that can be pressed, without even a line under it: light stands beside
    /// the chosen one, a fine line beside the one the pointer is on.
    pub fn entry(&self, ui: &Ui, place: Rect, id: Id, words: &str, kind: Card) -> Response {
        let response = ui.interact(place, id, if kind == Card::Off { Sense::hover() } else { Sense::click() });
        let near = response.hovered() || response.has_focus();
        let (from, to) = (place.left_top() + vec2(0.0, 4.0), place.left_bottom() - vec2(0.0, 4.0));
        if kind == Card::Chosen {
            measured::lit_line(ui.painter(), from, to, measured::STROKE, 1.0);
        } else if near && kind != Card::Off {
            measured::line(ui.painter(), from, to, 1.0, measured::BONE, false);
        }
        self.speak(&response, words, kind != Card::Off);
        response
    }

    /// What a screen reader says, and what tests look for.
    pub fn speak(&self, response: &Response, words: &str, on: bool) {
        self.spoken.borrow_mut().push((words.to_owned(), response.rect, on));
        self.clicked.set(self.clicked.get() || on && response.clicked());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, words));
    }

    pub fn tip(&self, response: Response, words: &str) -> Response {
        response.on_hover_ui(|ui| {
            ui.set_max_width(320.0);
            self.text(ui, words, SMALL, TEXT, Weight::Regular);
        })
    }

    // Showing how much

    /// How much of something: a fine line with hard ends, and light as far as it is full.
    pub fn bar(&self, p: &Painter, place: Rect, part: f32, colour: Color32) {
        let y = place.center().y;
        let (from, to) = (pos2(place.left(), y), pos2(place.right(), y));
        measured::rule(p, from, place.width(), 0.5, false);
        let at = from.lerp(to, part.clamp(0.0, 1.0));
        // Good and calm have their own quiet colour; everything else that fills is light.
        if colour == GOOD || colour == CALM || colour == SOFT {
            measured::line(p, from, at, measured::STROKE, colour, false);
        } else {
            measured::lit_line(p, from, at, measured::STROKE, 1.0);
        }
    }

    /// One line of a price: a tick or a cross, and "12 of 30".
    pub fn price_line(&self, ui: &mut Ui, cost: &Value) {
        let (item, need, have) = (text_of(&cost["item"]), num(&cost["need"]), num(&cost["have"]));
        let enough = have >= need;
        let (place, response) = ui.allocate_exact_size(vec2(ui.available_width(), 27.0), Sense::hover());
        let p = ui.painter();
        let at = |x: f32, size: f32| Rect::from_center_size(pos2(x, place.center().y), Vec2::splat(size));
        self.draw_icon(p, &format!("item.{item}"), at(place.left() + 13.0, 26.0), Color32::WHITE);
        self.sign(p, enough, pos2(place.right() - 9.0, place.center().y), 15.0);
        let numbers = self.words.have_of_need(have, need);
        let colour = if enough { TEXT } else { BAD };
        let wide = self.write(
            p,
            pos2(place.right() - 24.0, place.center().y),
            Align2::RIGHT_CENTER,
            &numbers,
            BODY,
            colour,
            Weight::Bold,
        );
        let name = self.words.name("item", item);
        self.write_in(
            p,
            pos2(place.left() + 34.0, place.top() + 3.0),
            place.width() - wide - 66.0,
            &name,
            BODY,
            TEXT,
            Weight::Regular,
        );
        self.tip(response, &name);
    }

    /// Enough or not enough, beside the number that says the same.
    fn sign(&self, p: &Painter, enough: bool, at: Pos2, size: f32) {
        if enough {
            fine::tick(p, at, size);
        } else {
            fine::seal(p, at, size);
        }
    }

    /// A price as pictures with numbers in one row.
    pub fn price_row(&self, p: &Painter, mut at: Pos2, cost: &[Value]) {
        for c in cost {
            let enough = num(&c["have"]) >= num(&c["need"]);
            self.draw_icon(
                p,
                &format!("item.{}", text_of(&c["item"])),
                Rect::from_min_size(at - vec2(1.0, 1.0), Vec2::splat(24.0)),
                Color32::WHITE,
            );
            at.x += 25.0;
            let n = self.words.number(num(&c["need"]), 0);
            at.x += self.write(
                p,
                at + vec2(0.0, 11.0),
                Align2::LEFT_CENTER,
                &n,
                SMALL,
                if enough { TEXT } else { BAD },
                Weight::Bold,
            );
            if !enough {
                self.sign(p, false, at + vec2(9.0, 11.0), 13.0);
                at.x += 16.0;
            }
            at.x += 9.0;
        }
    }

    // Windows

    /// A page on the bench in shadow: its place named at the left, and the way out at the foot.
    /// Returns the room for the content, at the left margin and no wider than `size` asks, and
    /// whether the player wants to close it. `top` is the room beside the title.
    pub fn window(&self, ui: &mut Ui, title: &str, size: Vec2) -> Window {
        let screen = ui.ctx().content_rect();
        let p = ui.painter();
        measured::dusk(p, screen);
        let margin = margin(screen);
        let (left, right) = (screen.left() + margin, screen.right() - margin);
        let named = self.title_at(p, pos2(left, screen.top() + 36.0), (right - left) * 0.5, title);
        let wide = (size.x - 76.0).min(right - left);
        let high = (size.y - 92.0).min(screen.height() - 162.0);
        let room = Rect::from_min_size(pos2(left, screen.top() + 104.0), vec2(wide, high));
        let closed = measured::leave(ui, self, pos2(left, screen.bottom() - 42.0), &self.say("kit.close")).clicked();
        let top = Rect::from_min_max(pos2(named.right() + 48.0, named.top() + 8.0), pos2(right, named.top() + 42.0));
        self.top.set(Some(top));
        Window { room, top, closed, on: screen }
    }

    /// The bag, the crafting and what is like them: dark at the left, where the things lie, and the running game in sight
    /// at the right, where the chosen one hangs. `room` is for the things, `on` for the chosen one.
    pub fn beside(&self, ui: &mut Ui, title: &str) -> Window {
        let screen = ui.ctx().content_rect();
        let left = screen.left() + 60.0;
        let edge = left + BESIDE.min(screen.width() * 0.45);
        let far = (edge + 330.0).min(screen.right());
        let stops = [(screen.left(), 0.95), (edge - 60.0, 0.8), (far, 0.16), (screen.right(), 0.1)];
        measured::fade_across(ui.painter(), screen, &stops);
        let named = self.title_at(ui.painter(), pos2(left, screen.top() + 36.0), edge - left, title);
        let closed = measured::leave(ui, self, pos2(left, screen.bottom() - 42.0), &self.say("kit.close")).clicked();
        let top = Rect::from_min_max(named.right_top() + vec2(30.0, 11.0), pos2(edge + 120.0, named.top() + 40.0));
        let room = Rect::from_min_max(pos2(left, screen.top() + 104.0), pos2(edge, screen.bottom() - 58.0));
        Window { room, top, closed, on: Rect::from_min_max(pos2(edge + 40.0, screen.top()), screen.max) }
    }

    /// What a screen is called, large at its head.
    pub fn title_at(&self, p: &Painter, at: Pos2, wide: f32, title: &str) -> Rect {
        measured::fitted(p, at, wide, title, 38.0, measured::BONE, Weight::Title)
    }

    /// A window over the running game, no larger than `size`: a dark at the left that ends softly in the world, its name on
    /// top and the way out beside it. The game stays in sight at the right, and the quick slots under it.
    pub fn over(&self, ui: &mut Ui, title: &str, size: Vec2) -> Window {
        let screen = ui.ctx().content_rect();
        let left = screen.left() + 60.0;
        let wide = (size.x - 52.0).min(screen.width() - 120.0);
        let p = ui.painter();
        // No edge anywhere: the dark ends softly in the world to the right.
        let end = (left + wide + 330.0).min(screen.right());
        let whole = Rect::from_min_max(screen.min, pos2(end, screen.bottom()));
        measured::fade_across(p, whole, &[(whole.left(), 0.95), (left + wide - 60.0, 0.84), (end, 0.0)]);
        let named = self.title_at(p, pos2(left, screen.top() + 36.0), wide * 0.6, title);
        let closed = measured::leave(ui, self, pos2(left, screen.bottom() - 42.0), &self.say("kit.close")).clicked();
        let top = Rect::from_min_max(named.right_top() + vec2(30.0, 8.0), pos2(left + wide, named.top() + 40.0));
        let high = (size.y - 80.0).min(screen.height() - 162.0);
        let room = Rect::from_min_size(pos2(left, screen.top() + 104.0), vec2(wide, high));
        Window { room, top, closed, on: Rect::from_min_max(screen.min, room.max + vec2(20.0, 0.0)) }
    }

    /// Words side by side with light under the open one. Says which was pressed.
    pub fn tabs(&self, ui: &Ui, top: Rect, names: &[String], open: Option<usize>) -> Option<usize> {
        let mut x = top.left();
        let mut pressed = None;
        for (i, name) in names.iter().enumerate() {
            let at = pos2(x, top.top() + 4.0);
            let r = measured::word_button(ui, self, at, name, measured::ITEM, open == Some(i), true);
            if r.clicked() {
                pressed = Some(i);
            }
            x = r.rect.right() + 20.0;
        }
        pressed
    }

    /// A part of the page for things that belong together: room, and no box. Returns it.
    pub fn hollow(&self, _: &Painter, place: Rect) -> Rect {
        place.shrink2(vec2(14.0, 11.0))
    }

    /// Where alone something comes out right: "in Stonevale", "above 200 m"; nothing for what works everywhere.
    pub fn only_at(&self, recipe: &Value) -> Option<String> {
        let region = recipe["region"]
            .as_str()
            .map(|r| self.words.with("machine.only_in", &[("region", &self.words.name("region", r))]));
        let high = recipe["from_m"]
            .as_f64()
            .map(|m| self.words.with("machine.only_above", &[("m", &self.words.number(m, 0))]));
        region.or(high)
    }

    pub fn arrow(&self, p: &Painter, middle: Pos2, size: f32) {
        let tip = middle + vec2(size / 2.0, 0.0);
        let stroke = Stroke::new(1.5, measured::BONE);
        p.line_segment([middle - vec2(size / 2.0, 0.0), tip], stroke);
        for y in [-1.0, 1.0] {
            p.line_segment([tip, tip + vec2(-size * 0.34, y * size * 0.28)], stroke);
        }
    }
}

/// The outer margin of a page; less where the letters are large and the room small.
pub fn margin(screen: Rect) -> f32 {
    if screen.width() < 1200.0 {
        40.0
    } else {
        measured::MARGIN
    }
}

pub struct Window {
    pub room: Rect,
    pub top: Rect,
    pub closed: bool,
    /// All that it covers.
    pub on: Rect,
}

fn rich(words: impl Into<String>, size: f32, colour: Color32, weight: Weight) -> egui::RichText {
    egui::RichText::new(words).font(weight.font(size)).color(colour)
}
