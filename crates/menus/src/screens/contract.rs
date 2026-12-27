//! The trade contract of this bell: what is wanted, by when, and what it pays.

use crate::kit::*;
use crate::look::*;
use crate::screens::ground;
use crate::{Door, Next};
use egui::{vec2, Align2, Color32, Rect, Ui, Vec2};
use serde_json::{json, Value};

#[derive(Default)]
pub struct Contract {
    about: Value,
}

impl Contract {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.about = door.ask(&json!({"ask": "contract"}));
    }

    pub fn show(&self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("contract.title"), vec2(720.0, 600.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let c = &self.about;
        let item = text_of(&c["item"]);
        if item.is_empty() {
            let steps = [1, 2, 3].map(|n| kit.say(&format!("contract.how.{n}")));
            let what = kit.say("contract.none");
            ground::nothing_yet(kit, ui.painter(), w.room, "machine.market_hall", &what, &steps);
            return next;
        }
        let mut room = w.room;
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
}

/// Minutes and seconds.
fn time(kit: &Kit, seconds: f64) -> String {
    let whole = seconds.max(0.0).ceil() as u64;
    kit.words.with("contract.minutes", &[("m", &(whole / 60).to_string()), ("s", &format!("{:02}", whole % 60))])
}
