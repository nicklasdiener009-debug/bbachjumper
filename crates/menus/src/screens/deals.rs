//! Trading face to face with a player of another team: both lots side by side, the bag below.

use crate::kit::*;
use crate::look::*;
use crate::{Door, Next};
use egui::{vec2, Rect, Ui, Vec2};
use serde_json::{json, Value};

#[derive(Default)]
pub struct Deals {
    about: Value,
    /// Whom the page shows, when there is more than one.
    with: Option<u64>,
    ten: bool,
}

/// So large is one good.
const SLOT: f32 = 56.0;

impl Deals {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.about = door.ask(&json!({"ask": "deals"}));
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("deals.title"), vec2(760.0, 620.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let partners = list(&self.about["partners"]);
        // Somebody who has laid something out for the player comes first.
        let chosen = (partners.iter().find(|p| Some(p["with"].as_u64().unwrap_or(0)) == self.with))
            .or_else(|| partners.iter().find(|p| !p["theirs"].is_null()))
            .or_else(|| partners.first());
        let mut room = w.room;
        let Some(d) = chosen else {
            inside(ui, room, "nobody", |ui| kit.text(ui, kit.say("deals.nobody"), BODY, SOFT, Weight::Regular));
            return next;
        };
        let with = d["with"].as_u64().unwrap_or(0);
        let name = text_of(&d["name"]).to_owned();
        let top = cut_top(&mut room, 40.0);
        let foot = cut_bottom(&mut room, 44.0);
        let mut at = top.min;
        for p in partners {
            let other = p["with"].as_u64().unwrap_or(0);
            let place = Rect::from_min_size(at, vec2(150.0, 32.0));
            let kind = if other == with { Kind::Chosen } else { Kind::Plain };
            if kit.button_at(ui, place, text_of(&p["name"]), kind, true).clicked() {
                self.with = Some(other);
            }
            at.x += 158.0;
        }

        let mine: Vec<(String, f64)> = lot(&d["mine"]);
        let theirs: Vec<(String, f64)> = lot(&d["theirs"]);
        let mut change: Option<Vec<(String, f64)>> = None;
        let lots = cut_top(&mut room, 190.0);
        let half = lots.width() / 2.0 - 6.0;
        let left = Rect::from_min_size(lots.min, vec2(half, lots.height()));
        let right = Rect::from_min_size(lots.min + vec2(half + 12.0, 0.0), vec2(half, lots.height()));
        inside(ui, left, "give", |ui| {
            kit.heading(ui, &kit.say("deals.give"));
            ui.horizontal_wrapped(|ui| {
                for (item, n) in &mine {
                    let response = kit.slot(ui, item, Some(*n), SLOT, "slot");
                    let words = kit.words.with("deals.take_back", &[("item", &kit.words.name("item", item))]);
                    kit.speak(&response, &words, true);
                    if response.clicked() {
                        change = Some(with_amount(&mine, item, n - self.step()));
                    }
                }
            });
            if mine.is_empty() {
                kit.text(ui, kit.say("deals.nothing"), BODY, SOFT, Weight::Regular);
            }
        });
        inside(ui, right, "get", |ui| {
            kit.heading(ui, &kit.words.with("deals.gets", &[("name", &name)]));
            ui.horizontal_wrapped(|ui| {
                for (item, n) in &theirs {
                    let response = kit.slot(ui, item, Some(*n), SLOT, "slot");
                    kit.tip(response, &kit.words.name("item", item));
                }
            });
            if theirs.is_empty() {
                kit.text(ui, kit.say("deals.nothing"), BODY, SOFT, Weight::Regular);
            }
        });

        let (agreed, they) = (yes(&d["agreed"]), yes(&d["they_agreed"]));
        let says = cut_bottom(&mut room, 28.0);
        let words = match (agreed, they) {
            (true, _) => kit.words.with("deals.agreed", &[("name", &name)]),
            (_, true) => kit.words.with("deals.they_agreed", &[("name", &name)]),
            _ => kit.say("deals.rule"),
        };
        inside(ui, says, "says", |ui| kit.line(ui, words, BODY, TEXT, Weight::Medium));

        let steps = cut_top(&mut room, 34.0);
        let bag_words = Rect::from_min_size(steps.min, vec2(200.0, 30.0));
        inside(ui, bag_words, "bag_words", |ui| kit.heading(ui, &kit.say("deals.bag")));
        let by = Rect::from_min_size(steps.right_top() - vec2(220.0, 0.0), vec2(220.0, 30.0));
        let words = kit.say(if self.ten { "deals.by_ten" } else { "deals.by_one" });
        if kit.button_at(ui, by, &words, Kind::Plain, true).clicked() {
            self.ten = !self.ten;
        }
        let step = self.step();
        scrolled(ui, room, "bag", |ui| {
            ui.horizontal_wrapped(|ui| {
                for s in list(&self.about["bag"]) {
                    let (item, have) = (text_of(&s["item"]), num(&s["amount"]));
                    let laid = mine.iter().find(|m| m.0 == item).map_or(0.0, |m| m.1);
                    let response = kit.slot(ui, item, Some(have - laid), SLOT, "slot");
                    let words = kit.words.with("deals.add", &[("item", &kit.words.name("item", item))]);
                    kit.speak(&response, &words, laid < have);
                    if response.clicked() && laid < have {
                        change = Some(with_amount(&mine, item, (laid + step).min(have)));
                    }
                }
            });
        });

        let buttons = Vec2::new(200.0, 38.0);
        let right = Rect::from_min_size(foot.right_top() - vec2(buttons.x, 0.0), buttons);
        let can = !d["theirs"].is_null() && !agreed && !(mine.is_empty() && theirs.is_empty());
        if kit.button_at(ui, right, &kit.say("deals.agree"), Kind::Main, can).clicked() {
            let seen = d["their_number"].as_u64().unwrap_or(0);
            next = Next::Wish(json!({"do": "deal_agree", "with": with, "seen": seen}));
        }
        let open = !d["mine"].is_null() || !d["theirs"].is_null();
        let off = Rect::from_min_size(foot.min, buttons);
        if kit.button_at(ui, off, &kit.say("deals.end"), Kind::Plain, open).clicked() {
            next = Next::Wish(json!({"do": "deal_end", "with": with}));
        }
        if let Some(goods) = change {
            let goods: Vec<Value> = goods.iter().map(|(i, n)| json!({"item": i, "amount": *n as u64})).collect();
            next = Next::Wish(json!({"do": "deal_offer", "with": with, "goods": goods}));
        }
        next
    }

    fn step(&self) -> f64 {
        if self.ten {
            10.0
        } else {
            1.0
        }
    }
}

fn lot(of: &Value) -> Vec<(String, f64)> {
    list(of).iter().map(|s| (text_of(&s["item"]).to_owned(), num(&s["amount"]))).collect()
}

/// The lot with so much of this good; none of it below 1.
fn with_amount(lot: &[(String, f64)], item: &str, amount: f64) -> Vec<(String, f64)> {
    let mut new = lot.to_vec();
    match new.iter_mut().find(|l| l.0 == item) {
        Some(line) => line.1 = amount,
        None => new.push((item.to_owned(), amount)),
    }
    new.retain(|l| l.1 >= 1.0);
    new
}
