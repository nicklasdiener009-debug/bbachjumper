//! A tip of the first minutes: a line at the foot of an open page, until the player puts it away.

use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use egui::{vec2, Align2, Area, Context, Id, Order};

/// Says whether it was put away.
pub(crate) fn show(ctx: &Context, kit: &Kit, words: &str) -> bool {
    let mut away = false;
    let area = Area::new(Id::unique("tip")).order(Order::Foreground).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -34.0));
    area.show(ctx, |ui| {
        ui.horizontal(|ui| {
            kit.text(ui, words.to_owned(), m::SENTENCE, TEXT, Weight::Medium);
            let (at, got) = (ui.cursor().min + vec2(12.0, 0.0), kit.say("first.got_it"));
            away = m::word_button(ui, kit, at, &got, m::ITEM, false, true).clicked();
        });
    });
    away
}
