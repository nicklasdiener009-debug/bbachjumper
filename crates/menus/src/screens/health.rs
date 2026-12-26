//! The body of the player: seven parts, their wounds, and what carried treatments do for them.

use crate::kit::*;
use crate::look::*;
use crate::{Door, Next};
use egui::{pos2, vec2, Align2, Color32, Id, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use serde_json::{json, Value};

const CARD: Vec2 = vec2(172.0, 72.0);
/// The figure is given on a sheet this large and scaled to its room.
const PAPER: Vec2 = vec2(200.0, 428.0);
/// Each part from top to bottom: how high, and where it begins and ends from side to side. The
/// person looks at you, so their right arm is on the left; left limbs are the mirror of these.
const HEAD_SHAPE: &[[f32; 3]] = &[
    [7.0, 98.0, 102.0],
    [10.0, 90.0, 110.0],
    [18.0, 83.0, 117.0],
    [30.0, 80.0, 120.0],
    [42.0, 81.0, 119.0],
    [52.0, 86.0, 114.0],
    [59.0, 92.0, 108.0],
    [62.0, 96.0, 104.0],
];
const CHEST: &[[f32; 3]] = &[
    [64.0, 91.0, 109.0],
    [73.0, 90.0, 110.0],
    [80.0, 78.0, 122.0],
    [87.0, 67.0, 133.0],
    [100.0, 64.0, 136.0],
    [124.0, 67.0, 133.0],
    [150.0, 71.0, 129.0],
];
const STOMACH: &[[f32; 3]] =
    &[[153.0, 71.0, 129.0], [168.0, 72.0, 128.0], [188.0, 69.0, 131.0], [210.0, 65.0, 135.0], [224.0, 65.0, 135.0]];
const ARM: &[[f32; 3]] = &[
    [88.0, 55.0, 62.0],
    [94.0, 48.0, 61.0],
    [106.0, 43.5, 61.0],
    [134.0, 41.0, 60.0],
    [158.0, 37.0, 53.0],
    [172.0, 34.0, 51.0],
    [200.0, 30.0, 42.0],
    [208.0, 29.0, 41.0],
    [218.0, 25.0, 42.0],
    [230.0, 25.0, 40.0],
    [242.0, 29.0, 37.0],
];
const LEG: &[[f32; 3]] = &[
    [227.0, 65.0, 98.0],
    [250.0, 65.0, 97.0],
    [280.0, 68.0, 95.0],
    [308.0, 72.0, 92.0],
    [320.0, 72.0, 92.0],
    [342.0, 69.0, 93.0],
    [368.0, 73.0, 91.0],
    [394.0, 77.0, 89.0],
    [404.0, 75.0, 90.0],
    [414.0, 66.0, 91.0],
    [420.0, 64.0, 91.0],
];

struct Place {
    id: &'static str,
    shape: &'static [[f32; 3]],
    /// The left arm and leg are drawn as the mirror of the right ones.
    mirrored: bool,
    /// Where the line from the card ends.
    dot: Pos2,
    /// The card stands on the right side of the figure.
    right: bool,
    /// How high the middle of the card stands, as a part of the room.
    high: f32,
}

const PLACES: &[Place] = &[
    Place { id: "head", shape: HEAD_SHAPE, mirrored: false, dot: pos2(86.0, 34.0), right: false, high: 0.10 },
    Place { id: "right_arm", shape: ARM, mirrored: false, dot: pos2(47.0, 146.0), right: false, high: 0.42 },
    Place { id: "right_leg", shape: LEG, mirrored: false, dot: pos2(76.0, 300.0), right: false, high: 0.78 },
    Place { id: "chest", shape: CHEST, mirrored: false, dot: pos2(124.0, 108.0), right: true, high: 0.10 },
    Place { id: "left_arm", shape: ARM, mirrored: true, dot: pos2(153.0, 146.0), right: true, high: 0.36 },
    Place { id: "stomach", shape: STOMACH, mirrored: false, dot: pos2(126.0, 198.0), right: true, high: 0.62 },
    Place { id: "left_leg", shape: LEG, mirrored: true, dot: pos2(124.0, 300.0), right: true, high: 0.88 },
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Condition {
    Well,
    Hurt,
    Bad,
    Gone,
}

#[derive(Default)]
pub struct Health {
    parts: Value,
    /// Of the whole body, when the game knows it.
    life: Value,
    /// The treatment that is going on.
    treating: Value,
    chosen: String,
}

impl Health {
    pub fn refresh(&mut self, door: &dyn Door) {
        let mut body = door.ask(&json!({"ask": "body"}));
        self.parts = body["parts"].take();
        self.life = body["life"].take();
        self.treating = body["treating"].take();
        if self.part(&self.chosen).is_none() {
            self.chosen = self.worst();
        }
    }

    fn part(&self, id: &str) -> Option<&Value> {
        list(&self.parts).iter().find(|p| p["id"] == id)
    }

    /// The worst part that something can be done for; when nothing helps anywhere, the worst of all.
    fn worst(&self) -> String {
        let all = list(&self.parts);
        let helped = |p: &&Value| !list(&p["treatments"]).is_empty();
        let any = all.iter().any(|p| helped(&p));
        // Of two parts with the same health the one with more wounds.
        let state = |p: &Value| share(p) - list(&p["wounds"]).len() as f32 * 0.001;
        let worst = all.iter().filter(|p| !any || helped(p)).min_by(|a, b| state(a).total_cmp(&state(b)));
        worst.map_or("", |p| text_of(&p["id"])).to_owned()
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("health.title"), vec2(1140.0, 676.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let top = cut_top(&mut room, 72.0);
        self.summary(ui.painter(), kit, top);
        let wide = room.width();
        let side = cut_right(&mut room, 500.0_f32.min(wide * 0.43));
        self.body(ui, kit, room);
        if let Some(part) = self.part(&self.chosen) {
            if let Some(item) = detail(ui, kit, part, side, self.treating.is_null()) {
                next = Next::Wish(json!({"do": "treat", "part": self.chosen, "item": item}));
            }
        }
        next
    }

    fn summary(&self, p: &Painter, kit: &Kit, on: Rect) {
        let parts = list(&self.parts);
        let bleeding: Vec<String> = parts
            .iter()
            .filter(|p| list(&p["wounds"]).iter().any(|w| sign(text_of(w)) == "ui.bleed"))
            .map(|p| kit.say(&format!("health.part.{}", text_of(&p["id"]))))
            .collect();
        let life = self.life.as_f64().unwrap_or(100.0);
        let hurt = life < 100.0 || parts.iter().any(|p| condition(p) != Condition::Well);
        let (icon, key) = if !self.treating.is_null() {
            ("ui.clock", "health.treating")
        } else if !bleeding.is_empty() {
            ("ui.bleed", "health.you_bleed")
        } else if hurt {
            ("ui.pain", "health.you_hurt")
        } else {
            ("ui.tick", "health.all_well")
        };
        kit.look.plate(p, "sunk", on);
        let lamp = on.left_center() + vec2(42.0, 0.0);
        kit.draw_icon(p, icon, Rect::from_center_size(lamp, Vec2::splat(42.0)), Color32::WHITE);
        let more = kit.words.with(
            &format!("{key}.more"),
            &[
                ("parts", &bleeding.join(&kit.say("health.and"))),
                ("life", &kit.words.number(life, 0)),
                ("item", &kit.words.name("item", text_of(&self.treating["item"]))),
                ("n", &kit.words.number(num(&self.treating["left_s"]).ceil(), 0)),
            ],
        );
        kit.write(p, on.min + vec2(82.0, 10.0), Align2::LEFT_TOP, &kit.say(key), 25.0, TEXT, Weight::Bold);
        let below = on.min + vec2(82.0, 41.0);
        kit.write_in(p, below, on.width() - 640.0, &more, BODY, SOFT, Weight::Regular);
    }

    fn body(&mut self, ui: &mut Ui, kit: &Kit, room: Rect) {
        let grow = ((room.width() - 2.0 * CARD.x - 20.0) / PAPER.x).min(room.height() / PAPER.y);
        let to = |p: Pos2| room.center() + (p - (PAPER / 2.0).to_pos2()) * grow;
        let p = ui.painter().clone();

        // The figure can be pressed as well as the cards.
        let figure = Rect::from_center_size(room.center(), PAPER * grow);
        let touch = ui.interact(figure, Id::unique("figure"), Sense::click());
        let under = touch.hover_pos().and_then(|at| {
            let on = ((at - room.center()) / grow + PAPER / 2.0).to_pos2();
            PLACES.iter().find(|place| holds(place, on)).map(|place| place.id)
        });
        let mut chosen = under.filter(|_| touch.clicked());

        for place in PLACES {
            let Some(part) = self.part(place.id) else { continue };
            let hot = place.id == self.chosen;
            draw_part(&p, place, &to, colour(part), hot, under == Some(place.id));
        }
        for place in PLACES {
            let Some(part) = self.part(place.id) else { continue };
            let hot = place.id == self.chosen;
            let x = if place.right { room.right() - CARD.x / 2.0 - 5.0 } else { room.left() + CARD.x / 2.0 + 5.0 };
            let y = (room.top() + place.high * room.height())
                .clamp(room.top() + CARD.y / 2.0 + 4.0, room.bottom() - CARD.y / 2.0 - 4.0);
            let on = Rect::from_center_size(pos2(x, y), CARD);
            let edge = if place.right { on.left_center() } else { on.right_center() };
            let bend = edge + vec2(if place.right { -13.0 } else { 13.0 }, 0.0);
            let dot = to(place.dot);
            let line = Stroke::new(if hot { 1.8 } else { 1.0 }, if hot { GOLD } else { SOFT.gamma_multiply(0.7) });
            p.line_segment([edge, bend], line);
            p.line_segment([bend, dot], line);
            p.circle(dot, 3.2, COAL, Stroke::new(1.4, line.color));
            if card(ui, kit, part, place.id, on, hot) {
                chosen = Some(place.id);
            }
        }
        if let Some(id) = chosen {
            self.chosen = id.to_owned();
        }
    }
}

fn share(part: &Value) -> f32 {
    (num(&part["health"]) / num(&part["most"]).max(1.0)).clamp(0.0, 1.0) as f32
}

fn condition(part: &Value) -> Condition {
    match share(part) {
        s if s <= 0.0 => Condition::Gone,
        s if s < 0.4 => Condition::Bad,
        s if s < 1.0 || !list(&part["wounds"]).is_empty() => Condition::Hurt,
        _ => Condition::Well,
    }
}

fn colour(part: &Value) -> Color32 {
    match condition(part) {
        Condition::Well => crate::look::SOFT,
        Condition::Hurt => GOLD,
        Condition::Bad => BAD,
        Condition::Gone => rgb(0x7A6C60),
    }
}

fn condition_words(kit: &Kit, part: &Value) -> String {
    kit.say(match condition(part) {
        Condition::Well => "health.condition.well",
        Condition::Hurt => "health.condition.hurt",
        Condition::Bad => "health.condition.bad",
        Condition::Gone => "health.condition.gone",
    })
}

/// The picture of a wound; its words are in `text/health.json`.
fn sign(wound: &str) -> &'static str {
    match wound {
        "bleeding" | "heavy_bleeding" => "ui.bleed",
        "broken" => "ui.break",
        "splinted" => "item.splint",
        "ruined" => "ui.cross",
        _ => "ui.pain",
    }
}

fn wound_words(kit: &Kit, wound: &str, what: &str) -> String {
    let key = format!("health.wound.{wound}{what}");
    if kit.words.knows(&key) {
        kit.say(&key)
    } else if what.is_empty() {
        wound.replace('_', " ")
    } else {
        String::new()
    }
}

/// The two sides of a part at a height, evened out between the given ones.
fn sides(place: &Place, y: f32) -> Option<[f32; 2]> {
    let s = place.shape;
    let i = s.windows(2).position(|w| y >= w[0][0] && y <= w[1][0])?;
    let t = (y - s[i][0]) / (s[i + 1][0] - s[i][0]);
    let at = |k: usize| {
        let (a, b) = (s[i][k], s[i + 1][k]);
        let slope = |j: usize| match (j.checked_sub(1).and_then(|h| s.get(h)), s.get(j + 1)) {
            (Some(before), Some(after)) => (after[k] - before[k]) / (after[0] - before[0]),
            _ => (b - a) / (s[i + 1][0] - s[i][0]),
        };
        let long = s[i + 1][0] - s[i][0];
        let (t2, t3) = (t * t, t * t * t);
        a * (2.0 * t3 - 3.0 * t2 + 1.0)
            + slope(i) * long * (t3 - 2.0 * t2 + t)
            + b * (3.0 * t2 - 2.0 * t3)
            + slope(i + 1) * long * (t3 - t2)
    };
    let (left, right) = (at(1), at(2));
    Some(if place.mirrored { [PAPER.x - right, PAPER.x - left] } else { [left, right] })
}

fn holds(place: &Place, at: Pos2) -> bool {
    sides(place, at.y).is_some_and(|[left, right]| at.x >= left - 2.0 && at.x <= right + 2.0)
}

fn draw_part(p: &Painter, place: &Place, to: &impl Fn(Pos2) -> Pos2, colour: Color32, hot: bool, near: bool) {
    let (top, bottom) = (place.shape[0][0], place.shape[place.shape.len() - 1][0]);
    let rows = ((bottom - top) / 2.0).ceil() as usize;
    let mut mesh = Mesh::default();
    let (mut left, mut right) = (vec![], vec![]);
    // Across: dark edges and a lighter middle, a little off to the side of the light.
    let tones = [(0.0, 0.30), (0.38, 0.62), (1.0, 0.24)];
    let full = if near { 1.2 } else { 1.0 };
    for i in 0..=rows {
        let y = top + (bottom - top) * i as f32 / rows as f32;
        let Some([a, b]) = sides(place, y) else { continue };
        for (part, tone) in tones {
            let c = colour.to_array().map(|c| (f32::from(c) * tone * full * 0.8).min(255.0) as u8);
            mesh.colored_vertex(to(pos2(a + (b - a) * part, y)), Color32::from_rgb(c[0], c[1], c[2]));
        }
        left.push(to(pos2(a, y)));
        right.push(to(pos2(b, y)));
        if i > 0 {
            let n = i as u32 * 3;
            for k in 0..2 {
                mesh.add_triangle(n - 3 + k, n - 2 + k, n + k);
                mesh.add_triangle(n - 2 + k, n + 1 + k, n + k);
            }
        }
    }
    right.reverse();
    left.extend(right);
    p.add(Shape::mesh(mesh));
    if hot {
        p.add(Shape::closed_line(left.clone(), Stroke::new(6.0, GOLD.gamma_multiply(0.3))));
    }
    let line = if hot { Stroke::new(2.0, GOLD) } else { Stroke::new(1.3, colour.gamma_multiply(0.9)) };
    p.add(Shape::closed_line(left, line));
}

fn count(kit: &Kit, part: &Value) -> String {
    kit.words.have_of_need(num(&part["health"]), num(&part["most"]))
}

/// The card of a part beside the figure. True when it was pressed.
fn card(ui: &Ui, kit: &Kit, part: &Value, id: &str, on: Rect, hot: bool) -> bool {
    let name = kit.say(&format!("health.part.{id}"));
    let r = kit.card(ui, on, ui.scope_id().with(id), &name, if hot { Card::Chosen } else { Card::Plain });
    let p = ui.painter();
    let room = on.shrink2(vec2(11.0, 7.0));
    kit.write(p, room.min, Align2::LEFT_TOP, &name, BODY, TEXT, Weight::Bold);
    for (i, w) in list(&part["wounds"]).iter().enumerate() {
        let at = pos2(room.right() - 10.0 - i as f32 * 23.0, room.top() + 11.0);
        kit.draw_icon(p, sign(text_of(w)), Rect::from_center_size(at, Vec2::splat(21.0)), Color32::WHITE);
    }
    let bar = Rect::from_min_size(room.min + vec2(0.0, 25.0), vec2(room.width(), 10.0));
    kit.bar(p, bar, share(part), if colour(part) == BAD { BAD } else { crate::look::SOFT });
    let y = room.bottom() + 1.0;
    let words = condition_words(kit, part);
    kit.write(p, pos2(room.left(), y), Align2::LEFT_BOTTOM, &words, SMALL, SOFT, Weight::Regular);
    kit.write(p, pos2(room.right(), y), Align2::RIGHT_BOTTOM, &count(kit, part), SMALL, TEXT, Weight::Medium);
    r.clicked()
}

/// The chosen part: how it is and what helps. Gives the treatment that is to be used.
fn detail(ui: &mut Ui, kit: &Kit, part: &Value, place: Rect, free: bool) -> Option<String> {
    let mut room = kit.hollow(ui.painter(), place);
    let head = cut_top(&mut room, 76.0);
    let p = ui.painter().clone();
    let id = text_of(&part["id"]);
    let name = kit.say(&format!("health.part.{id}"));
    kit.write(&p, head.min, Align2::LEFT_TOP, &name, 27.0, HEAD, Weight::Title);
    let points = kit.words.with("health.points", &[("count", &count(kit, part))]);
    kit.write(&p, head.right_top() + vec2(0.0, 9.0), Align2::RIGHT_TOP, &points, BODY, TEXT, Weight::Bold);
    let bar = Rect::from_min_size(head.min + vec2(0.0, 37.0), vec2(head.width(), 14.0));
    kit.bar(&p, bar, share(part), if colour(part) == BAD { BAD } else { crate::look::SOFT });
    let worn = match text_of(&part["armour"]) {
        "" => kit.say("health.no_armour"),
        armour => kit.words.with("health.armour", &[("name", &kit.words.name("item", armour))]),
    };
    kit.write(&p, head.left_bottom() + vec2(0.0, 1.0), Align2::LEFT_BOTTOM, &worn, BODY, SOFT, Weight::Regular);

    let mut used = None;
    // Each part starts at its own top.
    scrolled(ui, room, &format!("part {id}"), |ui| {
        kit.heading(ui, &kit.say("health.wounds"));
        let wounds = list(&part["wounds"]);
        let well = condition(part) == Condition::Well;
        for w in wounds {
            let w = text_of(w);
            picture_beside(ui, kit, sign(w), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                kit.text(ui, wound_words(kit, w, ""), BODY, TEXT, Weight::Bold);
                kit.text(ui, wound_words(kit, w, ".does"), BODY, SOFT, Weight::Regular);
            });
        }
        if wounds.is_empty() {
            let (icon, key) = if well { ("ui.tick", "health.no_wounds") } else { ("ui.pain", "health.only_sore") };
            picture_beside(ui, kit, icon, |ui| {
                ui.add_space(8.0);
                kit.text(ui, kit.say(key), BODY, TEXT, Weight::Regular);
            });
        }
        ui.add_space(6.0);
        kit.heading(ui, &kit.say("health.treatments"));
        let mut all: Vec<&Value> = list(&part["treatments"]).iter().collect();
        // Carried ones first, and among them those that end a wound.
        all.sort_by_key(|t| (num(&t["have"]) <= 0.0, list(&t["cures"]).is_empty()));
        for t in &all {
            if treatment(ui, kit, t, free) {
                used = Some(text_of(&t["item"]).to_owned());
            }
        }
        if all.is_empty() {
            let key = if well { "health.nothing_needed" } else { "health.nothing_helps" };
            kit.text(ui, kit.say(key), BODY, SOFT, Weight::Regular);
        }
    });
    used
}

fn picture_beside(ui: &mut Ui, kit: &Kit, icon: &str, words: impl FnOnce(&mut Ui)) {
    ui.horizontal_top(|ui| {
        kit.icon(ui, icon, 38.0);
        ui.add_space(4.0);
        ui.vertical(words);
    });
}

fn treatment(ui: &mut Ui, kit: &Kit, t: &Value, free: bool) -> bool {
    let (item, have) = (text_of(&t["item"]), num(&t["have"]));
    let mut does: Vec<String> = vec![];
    let wounds = |list_: &Value, key: &str| -> Vec<String> {
        let line = |w: &Value| kit.words.with(key, &[("wound", &wound_words(kit, text_of(w), ".inside"))]);
        list(list_).iter().map(line).collect()
    };
    does.extend(wounds(&t["cures"], "health.cures"));
    if num(&t["heals"]) > 0.0 {
        does.push(kit.words.with("health.heals", &[("n", &kit.words.number(num(&t["heals"]), 0))]));
    }
    if num(&t["life"]) > 0.0 {
        does.push(kit.words.with("health.life", &[("n", &kit.words.number(num(&t["life"]), 0))]));
    }
    does.extend(wounds(&t["leaves"], "health.leaves"));

    let wide = ui.available_width() - 6.0;
    let words = does.join(&kit.say("health.space"));
    let galley = ui.painter().layout(words, Weight::Regular.font(BODY), TEXT, wide - 158.0);
    let (all, r) = ui.allocate_exact_size(vec2(wide, galley.size().y + 62.0), Sense::hover());
    let on = all.shrink(4.0);
    let p = ui.painter().clone();
    kit.look.plate(&p, if have > 0.0 { "card" } else { "card_off" }, on.expand(3.0));
    let faded = if have > 0.0 { Color32::WHITE } else { Color32::from_white_alpha(120) };
    let picture = Rect::from_center_size(on.left_center() + vec2(34.0, 0.0), Vec2::splat(46.0));
    kit.draw_icon(&p, &format!("item.{item}"), picture, faded);
    let x = on.left() + 66.0;
    kit.write(&p, pos2(x, on.top() + 7.0), Align2::LEFT_TOP, &kit.words.name("item", item), BODY, HEAD, Weight::Bold);
    let below = on.top() + 28.0 + galley.size().y;
    p.galley(pos2(x, on.top() + 27.0), galley, TEXT);
    let seconds = kit.words.with("health.takes", &[("n", &kit.words.number(num(&t["seconds"]), 1))]);
    let carried = if have > 0.0 {
        kit.words.with("health.carried", &[("n", &kit.words.number(have, 0))])
    } else {
        kit.say("health.carried_none")
    };
    let mut at = pos2(x, below + 10.0);
    for (icon, words) in [("ui.clock", seconds), ("ui.bag", carried)] {
        kit.draw_icon(&p, icon, Rect::from_center_size(at + vec2(8.0, 0.0), Vec2::splat(17.0)), Color32::WHITE);
        at.x += 21.0;
        at.x += kit.write(&p, at, Align2::LEFT_CENTER, &words, SMALL, SOFT, Weight::Regular) + 16.0;
    }
    let use_ = Rect::from_center_size(on.right_center() - vec2(48.0, 0.0), vec2(74.0, 34.0));
    let about = kit.words.text("item", item, "description");
    if !about.is_empty() {
        kit.tip(r, about);
    }
    ui.push_id(item, |ui| kit.button_at(ui, use_, &kit.say("health.use"), Kind::Plain, free && have >= 1.0).clicked())
        .inner
}
