//! The chat of the own team: the last lines and one to write. It stays open for the next
//! line; Enter on an empty one closes it, and so does Escape.

use crate::kit::*;
use crate::look::*;
use crate::{Door, Next};
use egui::{pos2, vec2, Align2, Rect, Ui};
use serde_json::{json, Value};

/// Lines that are shown, and letters in one.
const SHOWN: usize = 12;
const LONGEST: usize = 120;
const WIDE: f32 = 520.0;
const ROW: f32 = 24.0;

#[derive(Default)]
pub struct Chat {
    lines: Value,
    text: String,
}

impl Chat {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.lines = door.ask(&json!({"ask": "talk"}));
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let screen = ui.ctx().content_rect();
        let lines = list(&self.lines["lines"]);
        let lines = &lines[lines.len().saturating_sub(SHOWN)..];
        let tall = 96.0 + ROW * lines.len().max(1) as f32;
        let place = Rect::from_min_size(pos2(16.0, screen.bottom() - 140.0 - tall), vec2(WIDE, tall));
        let p = ui.painter();
        kit.look.plate(p, "leaf", place.expand(4.0));
        let at = place.min + vec2(16.0, 10.0);
        kit.write(p, at, Align2::LEFT_TOP, &kit.say("chat.title"), BIG, HEAD, Weight::Title);
        if lines.is_empty() {
            kit.write(p, at + vec2(0.0, 34.0), Align2::LEFT_TOP, &kit.say("chat.quiet"), SMALL, SOFT, Weight::Regular);
        }
        for (n, line) in lines.iter().enumerate() {
            let y = 34.0 + ROW * n as f32;
            let words = format!("{}: {}", text_of(&line["name"]), text_of(&line["text"]));
            kit.write_in(p, at + vec2(0.0, y), WIDE - 32.0, &words, SMALL, TEXT, Weight::Regular);
        }
        let row = Rect::from_min_max(pos2(place.left() + 12.0, place.bottom() - 46.0), place.max - vec2(12.0, 10.0));
        kit.look.plate(ui.painter(), "field", row);
        let edit = egui::TextEdit::singleline(&mut self.text)
            .id_salt("chat.line")
            .hint_text(egui::RichText::new(kit.say("chat.hint")).color(SOFT))
            .char_limit(LONGEST)
            .font(Weight::Regular.font(BODY))
            .text_color(TEXT)
            .frame(egui::Frame::NONE)
            .align(Align2::LEFT_CENTER);
        let field = ui.put(row.shrink2(vec2(11.0, 4.0)), edit);
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        field.request_focus();
        if !entered {
            return Next::Stay;
        }
        let text = self.text.trim().to_owned();
        self.text.clear();
        if text.is_empty() {
            Next::Close
        } else {
            Next::Wish(json!({"do": "say", "text": text}))
        }
    }
}
