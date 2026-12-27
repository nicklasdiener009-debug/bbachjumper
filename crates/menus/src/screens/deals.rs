//! Trading face to face with a player of another team: both lots side by side on their lines,
//! the bag below.

use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::screens::ground;
use crate::{Door, Next};
use egui::{pos2, vec2, Align, Rect, Ui};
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
        let w = kit.window(ui, &kit.say("deals.title"), vec2(1212.0, 720.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let partners = list(&self.about["partners"]);
        // Somebody who has laid something out for the player comes first.
        let chosen = (partners.iter().find(|p| Some(p["with"].as_u64().unwrap_or(0)) == self.with))
            .or_else(|| partners.iter().find(|p| !p["theirs"].is_null()))
            .or_else(|| partners.first());
        let mut room = w.room;
        let Some(d) = chosen else {
            let steps = [kit.say("deals.nobody"), kit.say("deals.how.2"), kit.say("deals.how.3")];
            let what = kit.say("deals.none");
            ground::nothing_yet(kit, ui.painter(), w.room, "machine.market_hall", &what, &steps);
            return next;
        };
        let with = d["with"].as_u64().unwrap_or(0);
        let name = text_of(&d["name"]).to_owned();
        let foot = cut_bottom(&mut room, 44.0);
        // Words to choose between only where there is a choice.
        if partners.len() > 1 {
            let top = cut_top(&mut room, 30.0);
            let mut x = top.left();
            for p in partners {
                let other = p["with"].as_u64().unwrap_or(0);
                let at = pos2(x, top.top());
                let r = m::word_button(ui, kit, at, text_of(&p["name"]), m::ITEM, other == with, true);
                if r.clicked() {
                    self.with = Some(other);
                }
                x = r.rect.right() + 24.0;
            }
        }

        let (agreed, they) = (yes(&d["agreed"]), yes(&d["they_agreed"]));
        let mine: Vec<(String, f64)> = lot(&d["mine"]);
        let theirs: Vec<(String, f64)> = lot(&d["theirs"]);
        let mut change: Option<Vec<(String, f64)>> = None;
        let lots = cut_top(&mut room, 154.0);
        let half = (lots.width() - 56.0) / 2.0;
        let left = Rect::from_min_size(lots.min, vec2(half, lots.height()));
        let right = Rect::from_min_size(lots.min + vec2(half + 56.0, 0.0), vec2(half, lots.height()));
        let under = head(ui, kit, left, &kit.say("deals.give"), agreed);
        scrolled(ui, under, "give", |ui| {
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
                kit.text(ui, kit.say("deals.nothing"), m::SENTENCE, m::FAINT, Weight::Regular);
            }
        });
        let under = head(ui, kit, right, &kit.words.with("deals.gets", &[("name", &name)]), they);
        scrolled(ui, under, "get", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (item, n) in &theirs {
                    let response = kit.slot(ui, item, Some(*n), SLOT, "slot");
                    kit.tip(response, &kit.words.name("item", item));
                }
            });
            if theirs.is_empty() {
                kit.text(ui, kit.say("deals.nothing"), m::SENTENCE, m::FAINT, Weight::Regular);
            }
        });

        let says = cut_top(&mut room, 44.0);
        let words = match (agreed, they) {
            (true, _) => kit.words.with("deals.agreed", &[("name", &name)]),
            (_, true) => kit.words.with("deals.they_agreed", &[("name", &name)]),
            _ => kit.say("deals.rule"),
        };
        m::fitted(ui.painter(), says.min + vec2(0.0, 4.0), says.width(), &words, m::SENTENCE, m::BONE, Weight::Medium);

        let bag = cut_top(&mut room, 42.0);
        let p = ui.painter();
        m::words(p, bag.min, Align::Min, &kit.say("deals.bag"), m::ITEM, m::BONE, Weight::Fell, false);
        let y = bag.top() + 30.0;
        m::rule(p, pos2(bag.left(), y), bag.width(), 1, 5.0, 0.55, false);
        let words = kit.say(if self.ten { "deals.by_ten" } else { "deals.by_one" });
        let font = Weight::Medium.font(m::SENTENCE);
        let wide = p.layout_no_wrap(words.clone(), font, m::BONE).size().x;
        let at = pos2(bag.right() - wide, bag.top() + 3.0);
        if m::word_button(ui, kit, at, &words, m::SENTENCE, false, true).clicked() {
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

        let buttons = vec2(240.0, 40.0);
        let agree = Rect::from_min_size(foot.right_bottom() - buttons, buttons);
        let can = !d["theirs"].is_null() && !agreed && !(mine.is_empty() && theirs.is_empty());
        if m::main_button(ui, kit, agree, &kit.say("deals.agree"), can).clicked() {
            let seen = d["their_number"].as_u64().unwrap_or(0);
            next = Next::Wish(json!({"do": "deal_agree", "with": with, "seen": seen}));
        }
        let open = !d["mine"].is_null() || !d["theirs"].is_null();
        let at = pos2(foot.left(), agree.top() + 9.0);
        if m::word_button(ui, kit, at, &kit.say("deals.end"), m::ITEM, false, open).clicked() {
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

/// The name of one side on its line, chalked once that side has agreed. Returns the room under it.
fn head(ui: &Ui, kit: &Kit, mut place: Rect, name: &str, agreed: bool) -> Rect {
    let top = cut_top(&mut place, 42.0);
    let p = ui.painter();
    m::fitted(p, top.min, top.width(), name, m::ITEM, m::BONE, Weight::Fell);
    let y = top.top() + 30.0;
    m::rule(p, pos2(top.left(), y), top.width(), 1, 5.0, 0.55, false);
    if agreed {
        m::chalk(kit, p, pos2(top.left(), y), pos2(top.right(), y), m::STROKE, 1.0);
    }
    place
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
