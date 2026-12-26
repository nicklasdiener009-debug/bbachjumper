//! The guilds side by side: what each gives, who of the team is in it, and joining or changing.

use crate::kit::*;
use crate::look::*;
use crate::{Door, Next};
use egui::{pos2, vec2, Align2, Color32, Rect, Ui, Vec2};
use serde_json::{json, Value};

#[derive(Default)]
pub struct Guild {
    about: Value,
    /// The guild whose change waits for a second click.
    asked: String,
}

impl Guild {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.about = door.ask(&json!({"ask": "guild"}));
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("guild.title"), vec2(1240.0, 690.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let top = cut_top(&mut room, 26.0);
        let words = if yes(&self.about["open"]) {
            kit.say("guild.about")
        } else {
            kit.words.with("guild.locked", &[("n", &num(&self.about["from"]).to_string())])
        };
        kit.write_in(ui.painter(), top.min, top.width(), &words, BODY, TEXT, Weight::Medium);

        let mine = text_of(&self.about["mine"]).to_owned();
        let guilds = list(&self.about["guilds"]).to_vec();
        let foot = cut_bottom(&mut room, 70.0);
        self.price(ui, kit, guilds.first(), &mine, foot);

        let gap = 10.0;
        let wide = (room.width() - gap * (guilds.len().max(1) - 1) as f32) / guilds.len().max(1) as f32;
        for (i, guild) in guilds.iter().enumerate() {
            let at = room.min + vec2(i as f32 * (wide + gap), 0.0);
            let on = Rect::from_min_size(at, vec2(wide, room.height()));
            if let Some(wish) = self.card(ui, kit, guild, &mine, on) {
                next = Next::Wish(wish);
            }
        }
        next
    }

    /// What changing costs, or that the first one costs nothing.
    fn price(&self, ui: &mut Ui, kit: &Kit, any: Option<&Value>, mine: &str, foot: Rect) {
        if mine.is_empty() {
            let at = foot.left_center();
            kit.write(ui.painter(), at, Align2::LEFT_CENTER, &kit.say("guild.free_first"), BODY, SOFT, Weight::Regular);
            return;
        }
        let Some(cost) = any.map(|g| list(&g["cost"])) else { return };
        kit.write(ui.painter(), foot.min, Align2::LEFT_TOP, &kit.say("guild.price"), BODY, HEAD, Weight::Bold);
        let wide = foot.width() / cost.len().max(1) as f32;
        for (i, one) in cost.iter().enumerate() {
            let at = foot.min + vec2(i as f32 * wide, 30.0);
            let on = Rect::from_min_size(at, vec2(wide - 24.0, 30.0));
            inside(ui, on, &format!("guild price {i}"), |ui| kit.price_line(ui, one));
        }
    }

    /// One guild. What the player asks for, if anything.
    fn card(&mut self, ui: &mut Ui, kit: &Kit, guild: &Value, mine: &str, on: Rect) -> Option<Value> {
        let id = text_of(&guild["id"]).to_owned();
        let own = id == mine;
        let p = ui.painter().clone();
        if own {
            kit.look.plate(&p, "card", on);
        }
        let mut room = on.shrink(12.0);

        let head = cut_top(&mut room, 52.0);
        let name = kit.words.name("guild", &id);
        kit.write_in(&p, head.min, head.width(), &name, 27.0, if own { GOLD } else { HEAD }, Weight::Title);
        let mates = num(&guild["mates"]);
        if mates > 0.0 {
            let words = kit.words.with("guild.mates", &[("n", &mates.to_string())]);
            kit.write_in(&p, head.min + vec2(0.0, 32.0), head.width(), &words, SMALL, SOFT, Weight::Regular);
        }

        let foot = cut_bottom(&mut room, 38.0);
        scrolled(ui, room, &format!("guild {id}"), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            kit.text(ui, text_of(&guild["description"]).to_owned(), BODY, TEXT, Weight::Medium);
            // Said as what there is more of, so that every number is a gain.
            let gain = |key: &str| num(&guild[key]) - 100.0;
            let every = |key: &str| num(&guild[key]);
            let facts = [
                ("guild.speed", gain("speed_pct")),
                ("guild.force", gain("force_pct")),
                ("guild.free", every("free_run_every")),
                ("guild.extra", every("extra_run_every")),
                ("guild.carry", gain("carry_pct")),
                (
                    "guild.belts",
                    if every("belt_gap_pct") > 0.0 { 10_000.0 / every("belt_gap_pct") - 100.0 } else { 0.0 },
                ),
            ];
            for (key, n) in facts {
                if n > 0.0 {
                    let words = kit.words.with(key, &[("n", &kit.words.number(n, 0))]);
                    kit.text(ui, words, SMALL, GOLD, Weight::Medium);
                }
            }
            let machines = list(&guild["machines"]);
            if !machines.is_empty() {
                ui.add_space(4.0);
                kit.text(ui, kit.say("guild.machines"), SMALL, HEAD, Weight::Bold);
                // Pictures rather than a list of names; each says its name when pointed at.
                pictures(ui, kit, "machine", machines);
            }
            let hand = list(&guild["hand"]);
            if !hand.is_empty() {
                ui.add_space(4.0);
                let n = kit.words.number(gain("hand_speed_pct"), 0);
                kit.text(ui, kit.words.with("guild.hand", &[("n", &n)]), SMALL, HEAD, Weight::Bold);
                pictures(ui, kit, "item", hand);
            }
        });

        if own {
            let at = pos2(foot.center().x, foot.center().y);
            kit.write(ui.painter(), at, Align2::CENTER_CENTER, &kit.say("guild.mine"), BIG, GOLD, Weight::Bold);
            return None;
        }
        let first = mine.is_empty();
        let waits = self.asked == id;
        let key = match (first, waits) {
            (true, _) => "guild.join",
            (false, false) => "guild.change",
            (false, true) => "guild.confirm",
        };
        let can = yes(&self.about["open"]) && (first || yes(&guild["can_pay"]));
        let kind = Kind::Plain;
        let words = kit.say(key);
        let clicked = ui.push_id(&id, |ui| kit.button_at(ui, foot, &words, kind, can).clicked()).inner;
        if !clicked {
            return None;
        }
        if !first && !waits {
            self.asked = id;
            return None;
        }
        self.asked.clear();
        Some(json!({"do": "choose_guild", "guild": id}))
    }
}

fn pictures(ui: &mut Ui, kit: &Kit, kind: &str, ids: &[Value]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        for id in ids {
            let id = text_of(id);
            let (place, response) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::hover());
            kit.draw_icon(ui.painter(), &format!("{kind}.{id}"), place, Color32::WHITE);
            kit.tip(response, &kit.words.name(kind, id));
        }
    });
}
