//! The one screen for everything that is made by hand: its own key, the bag and every bench lead
//! here. What is forged or mixed has its own screen, which is linked from the foot.

use super::bag::Crafting;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{Door, Next, Screen};
use egui::{pos2, vec2, Ui};
use serde_json::{json, Value};

#[derive(Default)]
pub struct Craft {
    pub crafting: Crafting,
    bag: Value,
    trip: Value,
}

impl Craft {
    pub fn opened(&mut self) {
        self.crafting.whole();
    }

    pub fn refresh(&mut self, door: &dyn Door) {
        self.bag = door.ask(&json!({"ask": "bag"}));
        self.trip = door.ask(&json!({"ask": "expedition"}));
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let screen = ui.ctx().content_rect();
        let title = kit.say("craft.title");
        let left = screen.left() + m::MARGIN;
        let foot = screen.bottom() - 65.0;
        let trip = !self.trip["pocket"].is_null();
        let (next, close) = if trip {
            // Out there nobody makes anything by hand.
            let p = ui.painter().clone();
            m::bench(kit, &p, screen);
            m::fitted(&p, pos2(left, screen.top() + 44.0), 400.0, &title, m::PLACE, m::BONE, Weight::Fell);
            let words = kit.say("craft.not_out_there");
            m::wrapped(&p, pos2(left, screen.top() + 108.0), 400.0, &words, m::SENTENCE, m::DIM, Weight::Medium, false);
            (None, m::leave(ui, kit, pos2(left, foot - 1.0), &kit.say("kit.close")).clicked())
        } else {
            let done = self.crafting.show(ui, kit, &title, None, list(&self.bag["by_hand"]));
            (done.next, done.close)
        };
        let mut next = next.unwrap_or(if close { Next::Close } else { Next::Stay });
        let mut x = left + 130.0;
        for (words, to) in [("bag.back", Screen::Bag), ("craft.arms", Screen::Gear)] {
            let r = m::word_button(ui, kit, pos2(x, foot), &kit.say(words), m::SENTENCE, false, true);
            if r.clicked() {
                next = Next::Open(to);
            }
            x = r.rect.right() + vec2(24.0, 0.0).x;
        }
        next
    }
}
