//! "Really?" before the game is left or the main menu taken: over whatever screen asked, which
//! takes no click meanwhile. Whoever has others in their world is told that those are cut off.

use crate::kit::*;
use crate::look::*;
use crate::measured;
use crate::{Door, Next, Want};
use egui::{pos2, vec2, Align2, Rect, Sense, Ui};
use serde_json::json;

/// What was asked for and waits for a yes.
pub struct Asked {
    want: Want,
    in_world: bool,
    /// Others who play in our own world now.
    others: usize,
}

impl Asked {
    /// `in_world`: a world runs; before the game nobody can be cut off.
    pub fn new(want: Want, door: &dyn Door, in_world: bool) -> Self {
        let others = if in_world {
            let about = door.ask(&json!({"ask": "invite"}));
            if yes(&about["mine"]) {
                list(&about["people"]).iter().filter(|p| yes(&p["online"]) && !yes(&p["me"])).count()
            } else {
                0
            }
        } else {
            0
        };
        Self { want, in_world, others }
    }

    /// `Next::Sure` for yes, `Next::Close` for no.
    pub fn show(&self, ui: &mut Ui, kit: &Kit) -> Next {
        let home = self.want == Want::Home;
        let title = kit.say(if home { "kit.ask_home" } else { "kit.ask_leave" });
        let mut next = Next::Stay;
        egui::Modal::new(egui::Id::unique("leave"))
            .frame(egui::Frame::NONE)
            .backdrop_color(measured::shade(0.82))
            .show(ui.ctx(), |ui| {
                let (on, _) = ui.allocate_exact_size(vec2(520.0, 210.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(on, 0.0, measured::shade(0.96));
                let top = pos2(on.center().x, on.top() + 44.0);
                kit.write(p, top, Align2::CENTER_CENTER, &title, measured::PLACE, HEAD, Weight::Title);
                let line = match self.others {
                    0 if self.in_world => kit.say("kit.ask_calm"),
                    // Before the game there is nothing to lose.
                    0 => String::new(),
                    1 => kit.say("kit.ask_cut_off_one"),
                    n => kit.words.with("kit.ask_cut_off", &[("n", &n.to_string())]),
                };
                let colour = if self.others > 0 { BAD } else { TEXT };
                let mut job =
                    egui::text::LayoutJob::simple(line, Weight::Regular.font(BODY), colour, on.width() - 60.0);
                job.halign = egui::Align::Center;
                let galley = p.layout_job(job);
                p.galley(top + vec2(0.0, 34.0), galley, colour);
                let middle = pos2(on.center().x, on.bottom() - 44.0);
                let stay = Rect::from_center_size(middle - vec2(110.0, 0.0), vec2(200.0, 40.0));
                if kit.button_at(ui, stay, &kit.say("kit.stay"), Kind::Main, true).clicked() {
                    next = Next::Close;
                }
                let go = Rect::from_center_size(middle + vec2(110.0, 0.0), vec2(200.0, 40.0));
                let words = kit.say(if home { "kit.yes_home" } else { "kit.yes_leave" });
                if kit.button_at(ui, go, &words, Kind::Plain, true).clicked() {
                    next = Next::Sure(self.want.clone());
                }
            });
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    struct World(bool);

    impl Door for World {
        fn ask(&self, q: &Value) -> Value {
            assert_eq!(q["ask"], "invite");
            let one = |name, online, me| json!({"name": name, "online": online, "me": me});
            json!({"mine": self.0, "people": [one("Ada", true, true), one("Bob", true, false), one("Cid", false, false)]})
        }
        fn send(&mut self, _: &Value) -> Value {
            Value::Null
        }
    }

    #[test]
    fn only_the_host_is_told_who_is_cut_off() {
        assert_eq!(Asked::new(Want::Leave, &World(true), true).others, 1);
        assert_eq!(Asked::new(Want::Home, &World(false), true).others, 0);
        // Before the game nobody is asked about.
        assert_eq!(Asked::new(Want::Leave, &World(true), false).others, 0);
    }
}
