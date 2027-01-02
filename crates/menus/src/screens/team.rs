//! The team: who is here, what they wear and how far off they are, the maker's mark, and how a friend gets in.

use super::map;
use super::signs::{crest, crests};
use crate::kit::*;
use crate::look::*;
use crate::{Door, Next, Want};
use egui::{pos2, vec2, Align2, Color32, Painter, Rect, Ui, Vec2};
use serde_json::{json, Value};

/// The most players of one team.
const PLACES: usize = 4;

#[derive(Default)]
pub struct Team {
    about: Value,
    /// The line that lets a friend in. Empty when they may not come.
    line: String,
}

impl Team {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.about = door.ask(&json!({"ask": "team"}));
        self.line = text_of(&door.ask(&json!({"ask": "invite"}))["line"]).to_owned();
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("team.title"), vec2(1140.0, 676.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let mut foot = cut_bottom(&mut room, 144.0);
        foot.min.y += 14.0;
        let members = list(&self.about["members"]);
        let count = members.len().max(PLACES);
        let wide = (room.width() - 12.0 * (count as f32 - 1.0)) / count as f32;
        let p = ui.painter().clone();
        for n in 0..count {
            let on = Rect::from_min_size(room.min + vec2(n as f32 * (wide + 12.0), 0.0), vec2(wide, room.height()));
            match members.get(n) {
                Some(m) => member(&p, kit, on, m),
                None => {
                    kit.look.plate(&p, "card_off", on.expand(3.0));
                    let middle = Rect::from_center_size(on.center() - vec2(0.0, 40.0), Vec2::splat(54.0));
                    kit.look.icon(&p, "ui.player", middle, Color32::from_white_alpha(50));
                    let words = p.layout(kit.say("team.nobody"), Weight::Regular.font(SMALL), SOFT, wide - 40.0);
                    p.galley(pos2(on.center().x - words.size().x / 2.0, middle.bottom() + 14.0), words, SOFT);
                }
            }
        }
        let code = text_of(&self.about["join_code"]);
        if !code.is_empty() {
            let place = cut_right(&mut foot, room.width() * 0.4);
            foot.max.x -= 12.0;
            if self.invite(ui, kit, place, code) {
                next = Next::Want(Want::Copy(self.line.clone()));
            }
        }
        if let Some(mark) = self.marks(ui, kit, foot) {
            next = Next::Wish(json!({"do": "mark", "mark": mark}));
        }
        next
    }

    /// The letters that let others into the team, in two halves, as they are read out. True: copy the whole line.
    fn invite(&self, ui: &Ui, kit: &Kit, place: Rect, code: &str) -> bool {
        let half = code.char_indices().nth(code.chars().count() / 2).map_or(0, |(at, _)| at);
        let mut room = kit.hollow(ui.painter(), place);
        let p = ui.painter();
        kit.write(p, room.min, Align2::LEFT_TOP, &kit.say("team.code"), BODY, HEAD, Weight::Bold);
        let words = kit.secret(&format!("{} {}", &code[..half], &code[half..]));
        kit.write(p, room.right_top() - vec2(0.0, 6.0), Align2::RIGHT_TOP, &words, 28.0, TEXT, Weight::Bold);
        let foot = cut_bottom(&mut room, 38.0);
        if self.line.is_empty() {
            let about = pos2(room.left(), room.top() + 34.0);
            kit.write_in(p, about, room.width(), &kit.say("team.closed"), SMALL, SOFT, Weight::Regular);
        }
        !self.line.is_empty() && kit.button_at(ui, foot, &kit.say("team.copy"), Kind::Main, true).clicked()
    }

    /// The maker's marks, of which the team's stands on all it makes. The one that was pressed.
    fn marks(&self, ui: &Ui, kit: &Kit, place: Rect) -> Option<u64> {
        let own = num(&self.about["mark"]) as u64;
        if own == 0 {
            return None;
        }
        let taken = list(&self.about["marks_taken"]);
        let room = kit.hollow(ui.painter(), place);
        kit.write(ui.painter(), room.min, Align2::LEFT_TOP, &kit.say("team.mark"), BODY, HEAD, Weight::Bold);
        let mut pressed = None;
        let all = crests();
        let across = all.len().div_ceil(2).max(1);
        let step = vec2((room.width() + 10.0) / across as f32, (room.height() - 20.0) / 2.0);
        for (i, (mark, rows)) in all.iter().enumerate() {
            let at = room.min + vec2((i % across) as f32 * step.x, 28.0 + (i / across) as f32 * step.y);
            let on = Rect::from_min_size(at, step - vec2(10.0, 8.0));
            let kind = match mark {
                m if *m == own => Card::Chosen,
                m if taken.iter().any(|t| num(t) as u64 == *m) => Card::Off,
                _ => Card::Plain,
            };
            let name = kit.words.with("team.mark_is", &[("n", &mark.to_string())]);
            let card = kit.card(ui, on, ui.scope_id().with(("mark", mark)), &name, kind);
            if card.clicked() && *mark != own {
                pressed = Some(*mark);
            }
            let colour = if kind == Card::Off { SOFT.gamma_multiply(0.45) } else { HEAD };
            crest(ui.painter(), on.center(), rows, 5.0, colour);
        }
        pressed
    }
}

fn member(p: &Painter, kit: &Kit, on: Rect, m: &Value) {
    kit.look.plate(p, "card", on.expand(3.0));
    let mut room = on.shrink2(vec2(12.0, 10.0));
    let head = cut_top(&mut room, 30.0);
    let me = yes(&m["me"]);
    let you = kit.say("team.you");
    let name = if me { &you } else { text_of(&m["name"]) };
    kit.write_in(p, head.min, head.width(), name, BIG, if me { GOLD } else { HEAD }, Weight::Bold);
    let foot = cut_bottom(&mut room, 66.0);
    let seen = yes(&m["seen"]);
    let figure = kit.look.figure.place(room);
    crate::fine::glow(p, figure.center(), figure.size() * 0.6, GOLD.gamma_multiply(if seen { 0.14 } else { 0.05 }));
    let worn = std::array::from_fn(|i| num(&m["worn"][i]) as u64);
    let look = std::array::from_fn(|i| num(&m["look"][i]) as u8);
    kit.look.figure.paint(p, figure, look, worn, if seen { 1.0 } else { 0.28 });
    // Where they are, their guild, and their trades.
    let to = vec2(num(&m["to"][0]) as f32, num(&m["to"][1]) as f32);
    let place = match (me, to.length() < 15.0) {
        (true, _) => kit.say("team.here"),
        (_, true) => kit.say("team.beside"),
        _ => kit.words.with("team.away", &[("distance", &map::metres(kit, to.length())), ("way", &map::way(kit, to))]),
    };
    let guilds = [&m["guild"], &m["side_guild"]].map(text_of).into_iter().filter(|id| !id.is_empty());
    let guild = guilds.map(|id| kit.words.name("guild", id)).collect::<Vec<_>>().join(", ");
    let trades: Vec<&str> = list(&m["trades"]).iter().map(text_of).collect();
    let trades = trades.join(", ");
    for (i, (words, ink)) in
        [(place, TEXT), (guild, SOFT), (trades, SOFT)].iter().filter(|(w, _)| !w.is_empty()).enumerate()
    {
        let at = foot.min + vec2(0.0, 4.0 + i as f32 * 20.0);
        kit.write_in(p, at, foot.width(), words, SMALL, *ink, Weight::Medium);
    }
}
