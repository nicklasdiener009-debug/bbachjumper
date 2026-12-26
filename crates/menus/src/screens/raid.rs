//! Signing up for the raid hour, and how the last one went.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::{Door, Next, Screen};
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Stroke, Ui, Vec2};
use serde_json::{json, Value};

/// The hour that is or comes.
#[derive(Default)]
pub struct Raid {
    raid: Value,
}

impl Raid {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.raid = door.ask(&json!({"ask": "raid"}));
    }

    pub fn show(&self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("raid.title"), vec2(960.0, 600.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let r = &self.raid;
        let phase = text_of(&r["phase"]);
        let mut room = w.room;
        let foot = cut_bottom(&mut room, 44.0);
        if yes(&r["report"]) {
            let on = Rect::from_min_size(foot.min, vec2(200.0, 38.0));
            if kit.button_at(ui, on, &kit.say("raid.report"), Kind::Plain, true).clicked() {
                next = Next::Open(Screen::RaidReport);
            }
        }
        let top = cut_top(&mut room, 84.0);
        self.clock(ui, kit, phase, top);
        if phase.is_empty() {
            // What an hour is, before the first one is set.
            inside(ui, room, "how", |ui| {
                kit.heading(ui, &kit.say("raid.how"));
                for key in ["raid.how_1", "raid.how_4", "raid.how_5", "raid.when"] {
                    kit.text(ui, kit.say(key), BODY, TEXT, Weight::Regular);
                }
            });
            return next;
        }

        let left = cut_left(&mut room, 470.0);
        let me = list(&r["members"]).iter().find(|m| yes(&m["me"]));
        inside(ui, left, "team", |ui| {
            kit.heading(ui, &kit.say("raid.team"));
            for m in list(&r["members"]) {
                member(ui, kit, m, phase);
            }
        });
        scrolled(ui, room, "how", |ui| {
            kit.heading(ui, &kit.say("raid.how"));
            let ahead = ((num(&r["starts_s"]) - num(&r["closes_s"])) / 60.0).round();
            for n in 1..=8 {
                let words = kit.words.with(&format!("raid.how_{n}"), &[("n", &kit.words.number(ahead, 0))]);
                kit.text(ui, words, BODY, TEXT, Weight::Regular);
            }
            if num(&r["agree_need"]) <= 1.0 {
                kit.text(ui, kit.say("raid.how_alone"), BODY, TEXT, Weight::Regular);
            }
            let days = num(&r["bonus_days"]);
            if days > 0.0 {
                ui.add_space(6.0);
                kit.text(ui, bonus(kit, r), BODY, HEAD, Weight::Medium);
            }
        });

        let refused = text_of(&r["refused"]);
        if phase == "running" && num(&r["abroad"]) > 0.0 {
            let button = Rect::from_min_size(foot.right_top() - vec2(220.0, 0.0), vec2(220.0, 38.0));
            if kit.button_at(ui, button, &kit.say("raid.go_over"), Kind::Main, true).clicked() {
                next = Next::Wish(json!({"do": "raid_cross"}));
            }
        }
        if phase != "open" {
            return next;
        }
        if !refused.is_empty() {
            let words = kit.say(&format!("raid.refused.{refused}"));
            kit.write(ui.painter(), foot.right_center(), Align2::RIGHT_CENTER, &words, BODY, BAD, Weight::Medium);
            return next;
        }
        let agrees = me.is_some_and(|m| yes(&m["agrees"]));
        let button = Rect::from_min_size(foot.right_top() - vec2(180.0, 0.0), vec2(180.0, 38.0));
        let (words, kind) = if agrees { ("raid.disagree", Kind::Plain) } else { ("raid.agree", Kind::Main) };
        let can = me.is_some() && num(&r["closes_s"]) > 0.0;
        if kit.button_at(ui, button, &kit.say(words), kind, can).clicked() {
            next = Next::Wish(json!({"do": "raid_agree", "yes": !agrees}));
        }
        let have = list(&r["members"]).iter().filter(|m| yes(&m["agrees"])).count();
        let need = num(&r["agree_need"]);
        let words = if have as f64 >= need {
            kit.say("raid.enough")
        } else {
            kit.words.with("raid.count", &[("have", &have.to_string()), ("need", &num(&r["agree_need"]).to_string())])
        };
        let at = button.left_center() - vec2(16.0, 0.0);
        kit.write(ui.painter(), at, Align2::RIGHT_CENTER, &words, BODY, TEXT, Weight::Medium);
        next
    }

    fn clock(&self, ui: &Ui, kit: &Kit, phase: &str, on: Rect) {
        let r = &self.raid;
        let p = ui.painter();
        let on = Rect::from_min_max(on.min, on.max - vec2(0.0, 14.0));
        kit.look.plate(p, "sunk", on);
        let time = |key: &str, of: &str| kit.words.with(key, &[("time", &clock(kit, num(&r[of])))]);
        let closes = num(&r["closes_s"]) > 0.0;
        let (big, small) = match phase {
            "running" => (time("raid.ends", "ends_s"), kit.say("raid.running")),
            _ if !text_of(&r["paused"]).is_empty() => {
                let name = kit.say(&format!("call.{}", text_of(&r["paused"])));
                (time("raid.starts", "starts_s"), kit.words.with("raid.paused", &[("name", &name)]))
            }
            "signed" => (time("raid.starts", "starts_s"), kit.say("raid.signed")),
            "open" if closes => (time("raid.starts", "starts_s"), time("raid.closes", "closes_s")),
            "open" => (time("raid.starts", "starts_s"), kit.say("raid.closed")),
            "nobody" => (time("raid.starts", "starts_s"), kit.say("raid.nobody")),
            _ => (kit.say("raid.none"), String::new()),
        };
        // One turn is an hour, as on a clock.
        let left = num(&r[if phase == "running" { "ends_s" } else { "starts_s" }]) / 3600.0;
        // Without an hour that is coming there is nothing to measure.
        let mut from = 18.0;
        if num(&r["starts_s"]) > 0.0 || phase == "running" {
            fine::dial(p, on.left_center() + vec2(38.0, -8.0), 22.0, 3.5, left as f32, GOLD);
            from = 78.0;
        }
        kit.write(p, on.left_center() + vec2(from, 0.0), Align2::LEFT_CENTER, &big, BIG, HEAD, Weight::Bold);
        let signed = matches!(phase, "signed" | "running");
        let at = on.right_center() - vec2(18.0, 0.0);
        let wide = kit.write(p, at, Align2::RIGHT_CENTER, &small, BODY, TEXT, Weight::Medium);
        if signed {
            let tick = Rect::from_center_size(at - vec2(wide + 18.0, 0.0), Vec2::splat(20.0));
            kit.draw_icon(p, "ui.tick", tick, Color32::WHITE);
        }
    }
}

fn member(ui: &mut Ui, kit: &Kit, m: &Value, phase: &str) {
    let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 26.0, 44.0), Sense::hover());
    let p = ui.painter();
    kit.look.plate(p, if yes(&m["online"]) { "card" } else { "card_off" }, on.expand(3.0));
    let icon = Rect::from_center_size(on.left_center() + vec2(24.0, 0.0), Vec2::splat(26.0));
    let there = yes(&m["online"]);
    kit.draw_icon(p, "ui.player", icon, if there { Color32::WHITE } else { Color32::from_white_alpha(110) });
    let (words, colour) = match () {
        () if yes(&m["agrees"]) && phase == "open" => ("raid.agrees", HEAD),
        () if !there => ("raid.offline", SOFT),
        () if yes(&m["abroad"]) => ("raid.abroad", CALM),
        () if phase == "open" => ("raid.not_yet", SOFT),
        () => ("", SOFT),
    };
    let side = on.right_center() - vec2(14.0, 0.0);
    let words = if words.is_empty() { String::new() } else { kit.say(words) };
    let wide = kit.write(p, side, Align2::RIGHT_CENTER, &words, BODY, colour, Weight::Medium);
    if words == kit.say("raid.agrees") {
        let tick = Rect::from_center_size(side - vec2(wide + 16.0, 0.0), Vec2::splat(18.0));
        kit.draw_icon(p, "ui.tick", tick, Color32::WHITE);
    }
    let name = on.left_center() + vec2(48.0, -10.0);
    let weight = if yes(&m["me"]) { Weight::Bold } else { Weight::Medium };
    // The game knows no names yet.
    let known = text_of(&m["name"]);
    let shown = match () {
        () if !known.is_empty() => known.to_owned(),
        () if yes(&m["me"]) => kit.say("raid.you"),
        () => kit.say("raid.teammate"),
    };
    kit.write_in(p, name, on.width() - wide - 90.0, &shown, BODY, TEXT, weight);
}

fn bonus(kit: &Kit, of: &Value) -> String {
    let n = |key: &str| kit.words.number(num(&of[key]), 1);
    kit.words.with("raid.bonus", &[("n", &n("bonus_pct")), ("d", &n("bonus_days"))])
}

/// Minutes and seconds.
fn clock(kit: &Kit, seconds: f64) -> String {
    let whole = seconds.max(0.0).ceil() as u64;
    kit.words.with("raid.minutes", &[("m", &(whole / 60).to_string()), ("s", &format!("{:02}", whole % 60))])
}

/// How the last hour went.
#[derive(Default)]
pub struct Report {
    report: Value,
}

impl Report {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.report = door.ask(&json!({"ask": "raid_report"}));
    }

    pub fn show(&self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("raid.report"), vec2(960.0, 600.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let r = &self.report;
        let mut room = w.room;
        let foot = cut_bottom(&mut room, 44.0);
        let back = Rect::from_min_size(foot.min, vec2(200.0, 38.0));
        if kit.button_at(ui, back, &kit.say("raid.back"), Kind::Plain, true).clicked() {
            next = Next::Open(Screen::Raid);
        }
        if num(&r["bonus_days"]) > 0.0 {
            let words = bonus(kit, r);
            kit.write(ui.painter(), foot.right_center(), Align2::RIGHT_CENTER, &words, BODY, HEAD, Weight::Medium);
        }
        let mut left = cut_left(&mut room, 446.0);
        ui.painter().vline(left.right(), room.y_range(), Stroke::new(1.0, SOFT.gamma_multiply(0.3)));
        left.max.x -= 20.0;
        room.min.x += 20.0;
        scrolled(ui, left, "lost", |ui| {
            team(ui, kit, "raid.by", text_of(&r["raided_by"]), yes(&r["by_far"]));
            kit.heading(ui, &kit.say("raid.lost"));
            loot(ui, kit, &r["lost"], "raid.lost_none");
            took(ui, kit, list(&r["takers"]));
            ui.add_space(6.0);
            let words = match num(&r["walls_broken"]) {
                0.0 => kit.say("raid.walls_none"),
                1.0 => kit.say("raid.walls_one"),
                n => kit.words.with("raid.walls", &[("n", &kit.words.number(n, 0))]),
            };
            kit.text(ui, words, BODY, SOFT, Weight::Regular);
        });
        scrolled(ui, room, "won", |ui| {
            team(ui, kit, "raid.at", text_of(&r["raided"]), yes(&r["at_far"]));
            kit.heading(ui, &kit.say("raid.won"));
            loot(ui, kit, &r["won"], "raid.won_none");
            if !list(&r["dropped"]).is_empty() {
                ui.add_space(8.0);
                kit.heading(ui, &kit.say("raid.dropped"));
                loot(ui, kit, &r["dropped"], "");
            }
            let words = match num(&r["walls_there"]) {
                0.0 => return,
                1.0 => kit.say("raid.walls_there_one"),
                n => kit.words.with("raid.walls_there", &[("n", &kit.words.number(n, 0))]),
            };
            ui.add_space(6.0);
            kit.text(ui, words, BODY, SOFT, Weight::Regular);
        });
        next
    }
}

fn team(ui: &mut Ui, kit: &Kit, key: &str, name: &str, far: bool) {
    let words = match name {
        "" if far => kit.say(&format!("{key}_far")),
        "" => kit.say(&format!("{key}_nobody")),
        name => kit.words.with(&format!("{key}_team"), &[("team", name)]),
    };
    kit.text(ui, words, BODY, TEXT, Weight::Medium);
    ui.add_space(4.0);
}

/// A line for each raider: their name, and all that they brought home.
fn took(ui: &mut Ui, kit: &Kit, takers: &[Value]) {
    if takers.is_empty() {
        return;
    }
    ui.add_space(8.0);
    kit.heading(ui, &kit.say("raid.took"));
    for t in takers {
        let one = |l: &Value| {
            let item = text_of(&l["item"]);
            format!("{} {}", kit.words.amount(item, num(&l["amount"])), kit.words.name("item", item))
        };
        let goods: Vec<String> = list(&t["goods"]).iter().map(one).collect();
        let words = kit.words.with("raid.took_by", &[("name", text_of(&t["name"])), ("goods", &goods.join(", "))]);
        kit.text(ui, words, BODY, TEXT, Weight::Regular);
    }
}

fn loot(ui: &mut Ui, kit: &Kit, all: &Value, none: &str) {
    if list(all).is_empty() {
        kit.text(ui, kit.say(none), BODY, SOFT, Weight::Regular);
    }
    for l in list(all) {
        let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 54.0), Sense::hover());
        let p = ui.painter();
        kit.look.plate(p, "card", on.expand(3.0));
        let item = text_of(&l["item"]);
        let picture = Rect::from_center_size(on.left_center() + vec2(29.0, 0.0), Vec2::splat(42.0));
        kit.draw_icon(p, &format!("item.{item}"), picture, Color32::WHITE);
        let amount = kit.words.amount(item, num(&l["amount"]));
        let side = on.right_center() - vec2(14.0, 0.0);
        let wide = kit.write(p, side, Align2::RIGHT_CENTER, &amount, BIG, HEAD, Weight::Bold);
        let x = picture.right() + 12.0;
        let room = side.x - wide - x - 8.0;
        kit.write_in(p, pos2(x, on.top() + 7.0), room, &kit.words.name("item", item), BODY, TEXT, Weight::Bold);
        let machine = text_of(&l["machine"]);
        let how = if machine.is_empty() {
            kit.say(&format!("raid.by.{}", text_of(&l["how"])))
        } else {
            let name = kit.words.name("machine", machine);
            kit.words.with("raid.from", &[("machine", &name), ("tier", &num(&l["tier"]).to_string())])
        };
        kit.write_in(p, pos2(x, on.top() + 28.0), room, &how, SMALL, SOFT, Weight::Regular);
    }
}
