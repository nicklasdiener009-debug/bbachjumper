//! The page that says what will be there while there is nothing yet.

use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use egui::{pos2, Align, Painter, Rect};

/// A page on which nothing stands yet: the thing it is about, what will appear here, and the steps
/// to get it, one tick each on a measured line. Returns the room under the steps.
pub fn nothing_yet(kit: &Kit, p: &Painter, room: Rect, picture: &str, what: &str, steps: &[String]) -> Rect {
    let screen = p.ctx().content_rect();
    let left = room.left();
    let side = (screen.width() * 0.3).min(380.0);
    let middle = pos2(left + side / 2.0 + 16.0, screen.center().y - 6.0);
    // A line drawing lies smaller.
    let large = kit.look.model_bounds(p.ctx(), picture).is_some();
    m::thing(kit, p, middle, if large { side } else { side * 0.55 }, picture, 1.0);
    let x = left + side + 110.0;
    let wide = (screen.right() - margin(screen) - x).min(500.0);
    let top = screen.top() + 170.0;
    let head = m::wrapped(p, pos2(x, top), wide, what, m::NAME, m::BONE, Weight::Fell, false);
    let mut y = head.bottom() + 34.0;
    let mut ticks = vec![];
    for (n, step) in steps.iter().enumerate() {
        ticks.push(y + 11.0);
        let number = (n + 1).to_string();
        m::words(p, pos2(x + 24.0, y), Align::Min, &number, m::ITEM, m::FAINT, Weight::Fell, false);
        let said =
            m::wrapped(p, pos2(x + 52.0, y + 1.0), wide - 52.0, step, m::SENTENCE, m::DIM, Weight::Regular, false);
        y = said.bottom().max(y + 24.0) + 22.0;
    }
    if let (Some(&first), Some(&last)) = (ticks.first(), ticks.last()) {
        let rail = x + 0.5;
        let ink = m::faded(m::BONE, 0.55);
        m::line(p, pos2(rail, first), pos2(rail, last), 1.0, ink, false);
        for y in ticks {
            m::line(p, pos2(rail, y), pos2(rail + 10.0, y), 1.0, ink, false);
        }
        m::chalk(kit, p, pos2(rail, first - 9.0), pos2(rail, first + 9.0), m::STROKE, 1.0);
    }
    Rect::from_min_max(pos2(x, y + 6.0), pos2(x + wide, room.bottom()))
}
