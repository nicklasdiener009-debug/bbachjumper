//! The stopped guild clocks: what each needs to run again, and the drawing a team keeps of
//! the one it has mended.

use crate::kit::*;
use crate::look::*;
use crate::screens::ground;
use crate::{Door, Next};
use egui::{vec2, Align2, Rect, Sense, Ui};
use serde_json::{json, Value};

#[derive(Default)]
pub struct Clocks {
    clocks: Value,
    chosen: String,
}

impl Clocks {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.clocks = door.ask(&json!({"ask": "clocks"}));
        if self.one().is_none() {
            self.chosen = text_of(&self.clocks["clocks"][0]["id"]).to_owned();
        }
    }

    fn one(&self) -> Option<&Value> {
        list(&self.clocks["clocks"]).iter().find(|c| c["id"] == self.chosen.as_str())
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("clocks.title"), vec2(1040.0, 640.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let foot = cut_bottom(&mut room, 44.0);
        if list(&self.clocks["clocks"]).is_empty() {
            let steps = [1, 2, 3].map(|n| kit.say(&format!("clocks.how.{n}")));
            let p = ui.painter();
            ground::nothing_yet(kit, p, room, "structure.street_clock", &kit.say("clocks.none"), &steps);
            return next;
        }
        let left = cut_left(&mut room, 420.0);
        room.min.x += 20.0;
        let mut chosen = None;
        scrolled(ui, left, "clocks", |ui| {
            for c in list(&self.clocks["clocks"]) {
                let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 14.0, 46.0), Sense::hover());
                let id = text_of(&c["id"]);
                let name = text_of(&c["name"]);
                let kind = if id == self.chosen { Card::Chosen } else { Card::Plain };
                if kit.card(ui, on, ui.scope_id().with(id), name, kind).clicked() {
                    chosen = Some(id.to_owned());
                }
                let p = ui.painter();
                let x = on.left() + 12.0;
                kit.write_in(p, egui::pos2(x, on.top() + 5.0), on.width() - 24.0, name, BODY, TEXT, Weight::Bold);
                let mut about = vec![kit.words.name("region", text_of(&c["region"])), away(kit, c)];
                if yes(&c["mended"]) {
                    about.push(kit.say("clocks.runs"));
                }
                let about = about.join(" · ");
                kit.write_in(
                    p,
                    egui::pos2(x, on.top() + 26.0),
                    on.width() - 24.0,
                    &about,
                    SMALL,
                    SOFT,
                    Weight::Regular,
                );
            }
        });
        if let Some(id) = chosen {
            self.chosen = id;
        }
        let Some(c) = self.one() else { return next };
        let here = yes(&c["here"]);
        let missing = list(&c["missing"]);
        if !missing.is_empty() {
            let can = here && missing.iter().any(|m| num(&m["have"]) >= 1.0);
            let on = Rect::from_min_size(foot.right_top() - vec2(220.0, 0.0), vec2(220.0, 38.0));
            if kit.button_at(ui, on, &kit.say("clocks.bring"), Kind::Main, can).clicked() {
                next = Next::Wish(json!({"do": "clock_bring", "clock": c["id"]}));
            }
        }
        if !here {
            let at = egui::pos2(foot.left(), foot.top() + 19.0);
            kit.write(ui.painter(), at, Align2::LEFT_CENTER, &kit.say("clocks.go"), BODY, SOFT, Weight::Regular);
        }
        scrolled(ui, room, "clock", |ui| {
            kit.heading(ui, text_of(&c["name"]));
            if !missing.is_empty() {
                kit.text(ui, kit.say("clocks.needs"), BODY, TEXT, Weight::Regular);
                for m in missing {
                    kit.price_line(ui, m);
                }
            }
            let drawings = list(&c["drawings"]);
            if !drawings.is_empty() {
                kit.text(ui, kit.say("clocks.choose"), BODY, HEAD, Weight::Medium);
                for d in drawings {
                    let unlock = text_of(&d["unlock"]);
                    kit.heading(ui, &kit.words.name("unlock", unlock));
                    for r in list(&d["recipes"]) {
                        kit.text(ui, kit.words.name("recipe", text_of(r)), BODY, TEXT, Weight::Regular);
                    }
                    let words = kit.words.with("clocks.keep", &[("name", &kit.words.name("unlock", unlock))]);
                    let wide = vec2(ui.available_width() - 14.0, 34.0);
                    let kept = ui.push_id(unlock, |ui| kit.button(ui, &words, Kind::Main, here, wide).clicked()).inner;
                    if kept {
                        next = Next::Wish(json!({"do": "keep_drawing", "clock": c["id"], "unlock": unlock}));
                    }
                }
            } else if yes(&c["mended"]) && missing.is_empty() {
                kit.text(ui, kit.say("clocks.done"), BODY, TEXT, Weight::Regular);
            }
            if yes(&c["mended"]) {
                if let Some(n) = bonuses(ui, kit, c) {
                    next = Next::Wish(json!({"do": "clock_bonus", "clock": c["id"], "bonus": n}));
                }
            }
        });
        next
    }
}

/// What a running clock helps with. Gives the number of the bonus that is chosen now.
fn bonuses(ui: &mut Ui, kit: &Kit, c: &Value) -> Option<usize> {
    let (now, here, price) = (num(&c["bonus"]) as usize, yes(&c["here"]), list(&c["other_bonus"]));
    let number = |key: &str| kit.words.number(num(&c[key]), 0);
    ui.add_space(8.0);
    kit.heading(ui, &kit.say("clocks.bonus"));
    let about = kit.words.with("clocks.bonus.near", &[("n", &number("reach_m"))]);
    kit.text(ui, about, BODY, TEXT, Weight::Regular);
    let pays = now == 0 || price.iter().any(|m| num(&m["have"]) >= 1.0);
    let mut chosen = None;
    for (n, key) in (1..).zip(["deep_strike", "light_hour", "road_hour", "long_watch"]) {
        let does = kit.words.with(&format!("clocks.bonus.{key}"), &[("n", &number("strength_pct"))]);
        let wide = vec2(ui.available_width() - 14.0, 34.0);
        let kind = if n == now { Kind::Chosen } else { Kind::Plain };
        if ui.push_id(key, |ui| kit.button(ui, &does, kind, here && pays && n != now, wide).clicked()).inner {
            chosen = Some(n);
        }
    }
    if now == 0 {
        kit.text(ui, kit.say("clocks.bonus.free"), BODY, SOFT, Weight::Regular);
    } else {
        kit.text(ui, kit.say("clocks.bonus.costs"), BODY, SOFT, Weight::Regular);
        for m in price {
            kit.price_line(ui, m);
        }
    }
    chosen
}

fn away(kit: &Kit, c: &Value) -> String {
    if yes(&c["here"]) {
        return kit.say("clocks.here");
    }
    kit.words.with("clocks.away", &[("n", &kit.words.number(num(&c["away_m"]), 0))])
}
