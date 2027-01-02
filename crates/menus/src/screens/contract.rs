//! The trade contract of this bell: what is wanted, by when, and what it pays. Beside it the public works, which take
//! goods in stages.

use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::screens::ground;
use crate::{Door, Next};
use egui::{vec2, Align2, Color32, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Contract {
    about: Value,
    works: Value,
    /// The public works are looked at, not the order.
    public: bool,
}

impl Contract {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.about = door.ask(&json!({"ask": "contract"}));
        self.works = door.ask(&json!({"ask": "works"}));
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("contract.title"), vec2(720.0, 600.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        if !list(&self.works["works"]).is_empty() {
            let head = cut_top(&mut room, 34.0);
            let mut at = head.min;
            for (public, key) in [(false, "contract.order"), (true, "contract.works")] {
                let r = m::word_button(ui, kit, at, &kit.say(key), m::ITEM, self.public == public, true);
                if r.clicked() {
                    self.public = public;
                }
                at.x = r.rect.right() + 20.0;
            }
            if self.public {
                scrolled(ui, room, "works", |ui| {
                    next = self.public_works(ui, kit, std::mem::replace(&mut next, Next::Stay))
                });
                return next;
            }
        }
        let c = &self.about;
        let item = text_of(&c["item"]);
        if item.is_empty() {
            let steps = [1, 2, 3].map(|n| kit.say(&format!("contract.how.{n}")));
            let what = kit.say("contract.none");
            ground::nothing_yet(kit, ui.painter(), room, "machine.market_hall", &what, &steps);
            return next;
        }
        let foot = cut_bottom(&mut room, 44.0);
        let top = cut_top(&mut room, 72.0);
        let p = ui.painter();
        let picture = Rect::from_center_size(top.left_center() + vec2(32.0, 0.0), Vec2::splat(56.0));
        kit.draw_icon(p, &format!("item.{item}"), picture, Color32::WHITE);
        let wanted = kit.words.amount(item, num(&c["need"]));
        let title = format!("{wanted} {}", kit.words.name("item", item));
        kit.write(p, picture.right_center() + vec2(16.0, 0.0), Align2::LEFT_CENTER, &title, BIG, HEAD, Weight::Bold);

        let accepted = yes(&c["accepted"]);
        let (delivered, need, first) = (num(&c["delivered"]), num(&c["need"]), num(&c["first"]));
        let second = yes(&c["second"]);
        let due = if second { need } else { first };
        let number = |n: f64| kit.words.number(n, 0);
        let name = |key: &str| kit.words.name("item", text_of(&c[key]));
        let has = |key: &str| !text_of(&c[key]).is_empty();
        inside(ui, room, "facts", |ui| {
            let mut line = |words: String, colour| {
                kit.text(ui, words, BODY, colour, Weight::Medium);
            };
            let pays = kit.words.with("contract.pays", &[("n", &number(num(&c["coins"])))]);
            line(pays, HEAD);
            let reward = if yes(&c["drawing"]) { "contract.drawing" } else { "contract.part" };
            line(kit.say(reward), TEXT);
            line(kit.words.with("contract.delivered", &[("have", &number(delivered)), ("all", &number(need))]), TEXT);
            if has("follows") {
                line(kit.words.with("contract.follows", &[("item", &name("follows"))]), SOFT);
            }
            let by = if second { "contract.by_end" } else { "contract.by_half" };
            line(kit.words.with(by, &[("n", &number(due)), ("time", &time(kit, num(&c["half_s"])))]), TEXT);
            if accepted {
                line(kit.words.with("contract.ready", &[("n", &number(num(&c["ready"])))]), TEXT);
                line(kit.words.with("contract.have", &[("n", &number(num(&c["have"])))]), TEXT);
                if !yes(&c["at_market"]) {
                    line(kit.say("contract.at_market"), SOFT);
                }
            } else if num(&c["accept_s"]) > 0.0 {
                line(kit.words.with("contract.take_by", &[("time", &time(kit, num(&c["accept_s"])))]), TEXT);
                line(kit.say("contract.rule"), SOFT);
            } else {
                line(kit.say("contract.passed"), SOFT);
            }
            if has("export") {
                let n = number(num(&c["export_amount"]));
                line(kit.words.with("contract.export", &[("n", &n), ("item", &name("export"))]), TEXT);
            }
            if has("import") {
                let (have, all) = (number(num(&c["imported"])), number(num(&c["import_amount"])));
                line(
                    kit.words.with("contract.import", &[("item", &name("import")), ("have", &have), ("all", &all)]),
                    TEXT,
                );
            }
            if has("then") {
                line(kit.words.with("contract.then", &[("item", &name("then"))]), SOFT);
            }
            if num(&c["honours"]) > 0.0 {
                line(kit.words.with("contract.honours", &[("n", &number(num(&c["honours"])))]), SOFT);
            }
        });

        let button = Rect::from_min_size(foot.right_top() - vec2(200.0, 0.0), vec2(200.0, 38.0));
        let at_market = yes(&c["at_market"]);
        if accepted {
            let n = (due - delivered).min(num(&c["ready"])).min(num(&c["have"])).max(0.0);
            let words = kit.words.with("contract.deliver", &[("n", &number(n))]);
            if kit.button_at(ui, button, &words, Kind::Main, at_market && n >= 1.0).clicked() {
                next = Next::Wish(json!({"do": "contract_deliver"}));
            }
        } else {
            let can = at_market && num(&c["accept_s"]) > 0.0;
            if kit.button_at(ui, button, &kit.say("contract.accept"), Kind::Main, can).clicked() {
                next = Next::Wish(json!({"do": "contract_accept"}));
            }
            if !at_market {
                let at = button.left_center() - vec2(16.0, 0.0);
                let words = kit.say("contract.at_market");
                kit.write(ui.painter(), at, Align2::RIGHT_CENTER, &words, BODY, SOFT, Weight::Medium);
            }
        }
        next
    }

    /// Each work with what its next stage still takes, and a button that gives what one carries of it.
    fn public_works(&self, ui: &mut Ui, kit: &Kit, mut next: Next) -> Next {
        let mut carried = BTreeMap::new();
        for s in list(&self.works["bag"]) {
            *carried.entry(text_of(&s["item"])).or_insert(0.0) += num(&s["amount"]);
        }
        let number = |n: f64| kit.words.number(n, 0);
        kit.text(ui, kit.say("contract.works_how"), BODY, SOFT, Weight::Regular);
        for work in list(&self.works["works"]) {
            let id = num(&work["work"]);
            let (stage, stages) = (num(&work["stage"]), num(&work["stages"]));
            let name = kit.say(&format!("contract.work.{id}"));
            ui.add_space(10.0);
            kit.heading(ui, &name);
            if stage >= stages {
                kit.text(ui, kit.say("contract.finished"), BODY, TEXT, Weight::Medium);
                continue;
            }
            let gaps = [("n", number(stage + 1.0)), ("all", number(stages))];
            let gaps = gaps.each_ref().map(|(k, v)| (*k, v.as_str()));
            kit.text(ui, kit.words.with("contract.stage", &gaps), BODY, SOFT, Weight::Regular);
            for good in list(&work["goods"]) {
                let item = text_of(&good["item"]);
                let (need, have) = (num(&good["need"]), num(&good["have"]));
                let (on, r) = ui.allocate_exact_size(vec2(ui.available_width() - 14.0, 40.0), Sense::hover());
                let p = ui.painter();
                let picture = Rect::from_center_size(on.left_center() + vec2(18.0, 0.0), Vec2::splat(32.0));
                kit.draw_icon(p, &format!("item.{item}"), picture, Color32::WHITE);
                let gaps = [
                    ("item", kit.words.name("item", item)),
                    ("have", number(have)),
                    ("need", number(need)),
                    ("pay", kit.words.number(num(&good["pay"]), 0)),
                ];
                let gaps = gaps.each_ref().map(|(k, v)| (*k, v.as_str()));
                let words = kit.words.with("contract.good", &gaps);
                kit.write_in(p, on.min + vec2(44.0, 11.0), on.width() - 200.0, &words, BODY, TEXT, Weight::Medium);
                kit.speak(&r, &words, true);
                let give = carried.get(item).copied().unwrap_or(0.0).min(need - have).max(0.0);
                if need > have {
                    let label = kit.words.with("contract.give", &[("n", &number(give))]);
                    let place = Rect::from_min_size(on.right_top() + vec2(-140.0, 4.0), vec2(140.0, 32.0));
                    let button = ui
                        .push_id((id as u64, item), |ui| kit.button_at(ui, place, &label, Kind::Plain, give >= 1.0))
                        .inner;
                    kit.speak(&button, &format!("{label} {}", kit.words.name("item", item)), give >= 1.0);
                    if button.clicked() {
                        next = Next::Wish(json!({"do": "work_give", "work": id as u64, "item": item, "amount": give}));
                    }
                }
            }
        }
        next
    }
}

/// Minutes and seconds.
fn time(kit: &Kit, seconds: f64) -> String {
    let whole = seconds.max(0.0).ceil() as u64;
    kit.words.with("contract.minutes", &[("m", &(whole / 60).to_string()), ("s", &format!("{:02}", whole % 60))])
}
