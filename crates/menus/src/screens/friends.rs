//! Who may come into our own world and who was here. In the world of a friend: how to ask others in.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::screens::start::field;
use crate::{Door, Next, Want};
use egui::{pos2, vec2, Align2, Color32, Rect, Ui};
use serde_json::{json, Value};

const ROW: f32 = 46.0;
/// What a guest of a private world may be let do, as its wishes name it.
const RIGHTS: [&str; 3] = ["store", "dismantle", "trade"];

#[derive(Default)]
pub struct Friends {
    about: Value,
    /// Whom the player was asked about before they are sent out.
    sure: String,
    /// The invitation that is being written: for whom, what they may do, and whether it ends after a day.
    name: String,
    /// What the guest is not to do; a new member may do all.
    barred: [bool; 3],
    for_a_day: bool,
}

impl Friends {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.about = door.ask(&json!({"ask": "invite"}));
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("friends.title"), vec2(900.0, 600.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let foot = cut_bottom(&mut room, 38.0);
        let line = text_of(&self.about["line"]);
        let copy = Rect::from_min_size(foot.min, vec2(300.0, 38.0));
        if kit.button_at(ui, copy, &kit.say("friends.copy"), Kind::Main, !line.is_empty()).clicked() {
            next = Next::Want(Want::Copy(line.to_owned()));
        }
        if !yes(&self.about["mine"]) {
            inside(ui, room, "about", |ui| kit.text(ui, kit.say("friends.of_a_friend"), BODY, TEXT, Weight::Regular));
            return next;
        }
        let mut left = cut_left(&mut room, 400.0);
        left.max.x -= 26.0;
        // Into a private world one comes by name only.
        let private = yes(&self.about["private"]);
        scrolled(ui, left, "who", |ui| {
            if private {
                kit.text(ui, kit.say("friends.protected"), BODY, TEXT, Weight::Bold);
                ui.add_space(8.0);
                next = self.invitations(ui, kit, std::mem::replace(&mut next, Next::Stay));
                ui.add_space(12.0);
            }
            kit.heading(ui, &kit.say("friends.who"));
            let (friends, far) = (yes(&self.about["friends"]), yes(&self.about["far"]));
            if kit.check(ui, &kit.say("friends.friends"), friends).clicked() {
                next = Next::Wish(json!({"do": "let_friends_in", "friends": !friends}));
            }
            kit.text(ui, kit.say("friends.friends_about"), SMALL, SOFT, Weight::Regular);
            if !friends {
                return;
            }
            ui.add_space(8.0);
            if kit.check(ui, &kit.say("friends.far"), far).clicked() {
                next = Next::Wish(json!({"do": "let_friends_in", "far": !far}));
            }
            kit.text(ui, kit.say("friends.far_about"), SMALL, SOFT, Weight::Regular);
            let door = text_of(&self.about["door"]);
            if !door.is_empty() {
                let colour = if matches!(door, "shared" | "no") { BAD } else { TEXT };
                ui.add_space(8.0);
                kit.text(ui, kit.say(&format!("friends.door.{door}")), BODY, colour, Weight::Regular);
            }
        });
        let people = list(&self.about["people"]);
        scrolled(ui, room, "people", |ui| {
            kit.heading(ui, &kit.say("friends.people"));
            for one in people {
                if let Some(wish) = person(ui, kit, one, &mut self.sure) {
                    next = wish;
                }
                if private && !yes(&one["me"]) && !yes(&one["out"]) {
                    if let Some(wish) = rights(ui, kit, one) {
                        next = wish;
                    }
                }
            }
            if people.len() < 2 {
                kit.text(ui, kit.say("friends.nobody"), BODY, SOFT, Weight::Regular);
            }
            ui.add_space(8.0);
            kit.text(ui, kit.say("friends.send_out_about"), SMALL, SOFT, Weight::Regular);
        });
        next
    }

    /// A new invitation for one name, and those that wait to be used.
    fn invitations(&mut self, ui: &mut Ui, kit: &Kit, mut next: Next) -> Next {
        kit.heading(ui, &kit.say("friends.invite"));
        let (place, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 34.0), egui::Sense::hover());
        let entered = field(ui, kit, place, &mut self.name, "friends.their_name", 32);
        for (n, key) in RIGHTS.iter().enumerate() {
            if kit.check(ui, &kit.say(&format!("friends.may.{key}")), !self.barred[n]).clicked() {
                self.barred[n] = !self.barred[n];
            }
        }
        if kit.check(ui, &kit.say("friends.for_a_day"), self.for_a_day).clicked() {
            self.for_a_day = !self.for_a_day;
        }
        let (place, _) = ui.allocate_exact_size(vec2(220.0, 38.0), egui::Sense::hover());
        let name = self.name.trim().to_owned();
        let words = kit.say("friends.make_invitation");
        if kit.button_at(ui, place, &words, Kind::Plain, !name.is_empty()).clicked() || entered && !name.is_empty() {
            let mut wish = json!({"do": "invite", "name": name});
            for (key, barred) in RIGHTS.iter().zip(self.barred) {
                wish[*key] = json!(!barred);
            }
            if self.for_a_day {
                wish["hours"] = json!(24);
            }
            next = Next::Wish(wish);
            self.name.clear();
        }
        for one in list(&self.about["invited"]) {
            let name = text_of(&one["name"]);
            ui.add_space(8.0);
            let shown = match one["hours_left"].as_f64() {
                Some(h) => {
                    let hours = kit.words.number(h.ceil(), 0);
                    kit.words.with("friends.waits_hours", &[("name", &kit.secret(name)), ("n", &hours)])
                }
                None => kit.secret(name),
            };
            kit.text(ui, shown, BODY, TEXT, Weight::Medium);
            let (place, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 34.0), egui::Sense::hover());
            let half = (place.width() - 8.0) / 2.0;
            let line = text_of(&one["line"]);
            let left = Rect::from_min_size(place.min, vec2(half, 32.0));
            let right = left.translate(vec2(half + 8.0, 0.0));
            let (copy, revoke) = (kit.say("friends.copy_theirs"), kit.say("friends.revoke"));
            ui.push_id(name, |ui| {
                if kit.button_at(ui, left, &copy, Kind::Plain, !line.is_empty()).clicked() {
                    next = Next::Want(Want::Copy(line.to_owned()));
                }
                if kit.button_at(ui, right, &revoke, Kind::Plain, true).clicked() {
                    next = Next::Wish(json!({"do": "revoke", "name": name}));
                }
            });
        }
        next
    }
}

/// What one who has been here may do, each to switch.
fn rights(ui: &mut Ui, kit: &Kit, one: &Value) -> Option<Next> {
    let name = text_of(&one["name"]);
    let mut wish = None;
    ui.push_id((name, "rights"), |ui| {
        for key in RIGHTS {
            if kit.check(ui, &kit.say(&format!("friends.may.{key}")), yes(&one[key])).clicked() {
                let mut all = json!({"do": "set_rights", "name": name});
                for other in RIGHTS {
                    all[other] = json!(yes(&one[other]) != (other == key));
                }
                wish = Some(Next::Wish(all));
            }
        }
    });
    wish
}

fn person(ui: &mut Ui, kit: &Kit, one: &Value, sure: &mut String) -> Option<Next> {
    let name = text_of(&one["name"]);
    let (place, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, ROW), egui::Sense::hover());
    let p = ui.painter();
    let online = yes(&one["online"]);
    p.circle_filled(place.left_center() + vec2(9.0, 0.0), 5.0, if online { GOLD } else { Color32::from_gray(70) });
    let wide = place.width() - 200.0;
    kit.write_in(p, place.min + vec2(24.0, 3.0), wide, &kit.secret(name), 18.0, fine::NAME, Weight::Bold);
    let word = match (yes(&one["me"]), online) {
        (true, _) => "friends.me",
        _ if yes(&one["out"]) => "friends.out",
        (_, true) => "friends.online",
        _ => "friends.away",
    };
    let team = kit.words.with("friends.team", &[("n", &format!("{}", num(&one["team"]) + 1.0))]);
    let words = format!("{}, {team}", kit.say(word));
    kit.write(p, place.min + vec2(24.0, 34.0), Align2::LEFT_CENTER, &words, SMALL, SOFT, Weight::Regular);
    if yes(&one["me"]) {
        return None;
    }
    let on = Rect::from_min_max(pos2(place.right() - 160.0, place.top() + 6.0), place.max - vec2(0.0, 6.0));
    if yes(&one["out"]) {
        let (line, words) = (text_of(&one["line"]), kit.say("friends.back"));
        let button = ui.push_id(name, |ui| kit.button_at(ui, on, &words, Kind::Plain, !line.is_empty()));
        return button.inner.clicked().then(|| Next::Want(Want::Copy(line.to_owned())));
    }
    let asked = sure == name;
    let words = kit.say(if asked { "friends.send_out_sure" } else { "friends.send_out" });
    // Everybody has a button of the same words.
    let clicked = ui.push_id(name, |ui| kit.button_at(ui, on, &words, Kind::Plain, true).clicked()).inner;
    if !clicked {
        return None;
    }
    *sure = if asked { String::new() } else { name.to_owned() };
    asked.then(|| Next::Wish(json!({"do": "send_out", "name": name})))
}
