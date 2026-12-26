//! What stays in sight during play: the lesson of now, what the hands hold, and wounds.
//! Quiet on purpose: nothing shows unless it is of use at this moment.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::screens::fight::FightHud;
use crate::screens::map;
use crate::screens::news::News;
use crate::screens::raid_hud::RaidHud;
use crate::{Door, Play};
use egui::{pos2, vec2, Align2, Color32, Id, Painter, Pos2, Rect, Stroke, Ui, Vec2};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

const MOST_STEPS: usize = 8;
const LEAF: f32 = 308.0;
/// Seconds that a season that has just turned stays at the top, and minutes before the next turn from
/// which it stands there again.
const SEASON_SHOWN: f64 = 15.0;
const SEASON_SOON: f64 = 5.0;
/// The compass: its width in points, and how far to each side of the look it reaches, in radians.
const COMPASS_WIDE: f32 = 420.0;
const COMPASS_SEES: f32 = 1.4;
const PEG: f32 = 54.0;
/// The worst parts of the body that are named.
const WOUNDS: usize = 3;
/// A line that says what ends a wound.
const NEED_TALL: f32 = 22.0;
/// Seconds that the leaf of an expedition stays, how many kinds it shows, and how wide each is.
const HOME_STAYS: f64 = 14.0;
const HOME_SHOWN: usize = 8;
const HOME_STEP: f32 = 60.0;
/// The engine's view when the player has set none, in degrees.
const USUAL_WIDE: f64 = 93.8;

#[derive(Default)]
pub struct Hud {
    lesson: Value,
    body: Value,
    old_machine: Value,
    talk: Value,
    /// Where the eye is and looks, and what of the team is marked or pointed at.
    pub sights: Value,
    /// Who speaks right now.
    pub voices: Value,
    season: Value,
    /// When the season shown last turned, or was first seen.
    turned: f64,
    /// The clock of an expedition, or null at home.
    expedition: Value,
    raid: RaidHud,
    finds: Value,
    /// What the last expedition brought, and since when it is shown: only once no page covers it.
    pub home: Option<(Value, Option<f64>)>,
    /// The answer to the plan kept on the screen.
    plan: Value,
    /// What is looked at, or null.
    glance: Value,
    since: f64,
    /// When the door was asked last.
    looked: f64,
    pub news: News,
    pub fight: FightHud,
    /// When a task was seen done for the first time, so that its tick draws itself.
    ticked: BTreeMap<usize, f64>,
}

impl Hud {
    /// `followed` is the question of a plan that stays on the screen, or null.
    pub fn refresh(&mut self, door: &dyn Door, followed: &Value, now: f64) {
        self.looked = now;
        self.plan = if followed.is_null() { Value::Null } else { door.ask(followed) };
        let lesson = door.ask(&json!({"ask": "lesson"}));
        let new = lesson["unlock"] != self.lesson["unlock"];
        if new {
            self.since = now;
            self.ticked.clear();
        }
        for (n, task) in list(&lesson["tasks"]).iter().enumerate() {
            if yes(&task["done"]) {
                self.ticked.entry(n).or_insert(if new { now - 10.0 } else { now });
            }
        }
        self.lesson = lesson;
        self.body = door.ask(&json!({"ask": "body"}));
        self.old_machine = door.ask(&json!({"ask": "old_machine"}));
        self.talk = door.ask(&json!({"ask": "talk"}));
        let season = door.ask(&json!({"ask": "season"}));
        if season["season"] != self.season["season"] {
            self.turned = now;
        }
        self.season = season;
        self.glance = door.ask(&json!({"ask": "glance"}));
        self.expedition = door.ask(&json!({"ask": "expedition"}));
        self.raid.refresh(door, now);
        self.finds = door.ask(&json!({"ask": "finds"}));
    }

    /// `wide` is how wide the player sees, in degrees.
    pub fn show(&mut self, ui: &Ui, kit: &Kit, play: &Play, now: f64, wide: Option<f64>) {
        let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Background, Id::unique("hud")));
        let screen = ui.ctx().content_rect();
        if self.dizzy() {
            swims(&p, screen, now);
        }
        self.fight.show(&p, kit, screen, now);
        self.compass(&p, kit, screen);
        self.signs(&p, kit, screen, wide.unwrap_or(USUAL_WIDE) as f32);
        let foot = self.needed().len() as f32 * NEED_TALL;
        self.news.show(&p, &self.talk, self.looked, screen, foot, now);
        self.leaf(&p, kit, play, screen, now);
        self.voices(&p, kit, screen, now);
        self.season(&p, kit, screen, now);
        self.expedition(&p, kit, screen);
        self.home(&p, kit, screen, now);
        let raid = self.raid.show(&p, kit, play, screen, now);
        self.plan(&p, kit, screen);
        super::glance::show(&p, kit, &self.glance, screen);
        hands(&p, kit, play, screen, |foot| self.fight.bars(&p, screen, foot, now));
        self.wounds(&p, kit, play, screen);
        // It has the same place, and can wait.
        if !raid {
            self.old(&p, kit, screen);
        }
        if !self.call(&p, kit, screen) {
            self.find(&p, kit, screen);
        }
    }

    /// Who speaks: names on the right edge, with a little sound that moves beside each.
    fn voices(&self, p: &Painter, kit: &Kit, screen: Rect, now: f64) {
        let own = match text_of(&self.voices["own"]) {
            "deaf" => Some((kit.say("chat.deaf"), BAD)),
            "yes" => Some((kit.say("chat.you_speak"), GOLD)),
            _ => None,
        };
        let others = list(&self.voices["who"]).iter().map(|who| {
            let colour = if yes(&who["mate"]) { CALM } else { TEXT };
            (text_of(&who["name"]).to_owned(), colour)
        });
        let mut top = screen.center().y + 0.12 * screen.height();
        for (n, (name, colour)) in own.into_iter().chain(others).enumerate() {
            let galley = p.layout_no_wrap(name, Weight::Medium.font(SMALL), TEXT);
            let size = vec2(galley.size().x + 44.0, 26.0);
            let on = Rect::from_min_size(pos2(screen.right() - 16.0 - size.x, top), size);
            p.rect_filled(on, 0.0, fine::DEEP.gamma_multiply(0.8));
            for bar in 0..3 {
                let swing = (now * 9.0 + f64::from(bar) * 1.9 + n as f64).sin().abs() as f32;
                let tall = if colour == BAD { 3.0 } else { 4.0 + 11.0 * swing };
                let at = pos2(on.left() + 12.0 + bar as f32 * 6.0, on.center().y);
                p.rect_filled(Rect::from_center_size(at, vec2(3.0, tall)), 0.0, colour);
            }
            p.galley(pos2(on.left() + 34.0, on.center().y - galley.size().y / 2.0), galley, TEXT);
            top = on.bottom() + 5.0;
        }
    }

    /// A narrow band at the very top: where north lies, and the marks of the team by direction.
    fn compass(&self, p: &Painter, kit: &Kit, screen: Rect) {
        let way = [0, 2].map(|i| num(&self.sights["way"][i]) as f32);
        if way[0] == 0.0 && way[1] == 0.0 {
            return;
        }
        let heading = way[0].atan2(way[1]);
        let middle = pos2(screen.center().x, screen.top() + 20.0);
        // Where a direction stands on the band, and how clearly: it fades towards the ends.
        let on = |angle: f32| {
            let turn = (angle - heading + PI).rem_euclid(TAU) - PI;
            let part = turn / COMPASS_SEES;
            (part.abs() < 1.0).then(|| (middle.x + part * COMPASS_WIDE / 2.0, 1.0 - part.abs().powi(3)))
        };
        p.line_segment(
            [middle - vec2(COMPASS_WIDE / 2.0, -10.0), middle + vec2(COMPASS_WIDE / 2.0, 10.0)],
            Stroke::new(1.0, HEAD.gamma_multiply(0.25)),
        );
        for step in 0..24 {
            let Some((x, clear)) = on(step as f32 * TAU / 24.0) else { continue };
            if step % 3 == 0 {
                // North, north-east and so on, as the map and the notebook name them.
                let words = kit.say(&format!("hud.compass.{}", step / 3));
                let (size, colour) = if step % 6 == 0 { (BODY, HEAD) } else { (SMALL, SOFT) };
                let at = pos2(x, middle.y);
                for by in [vec2(1.0, 1.0), vec2(-1.0, 1.0)] {
                    kit.write(
                        p,
                        at + by,
                        Align2::CENTER_CENTER,
                        &words,
                        size,
                        COAL.gamma_multiply(clear),
                        Weight::Bold,
                    );
                }
                kit.write(p, at, Align2::CENTER_CENTER, &words, size, colour.gamma_multiply(clear), Weight::Bold);
            } else {
                let line = [pos2(x, middle.y + 4.0), pos2(x, middle.y + 10.0)];
                p.line_segment(line, Stroke::new(1.0, HEAD.gamma_multiply(0.45 * clear)));
            }
        }
        let eye = [0, 2].map(|i| num(&self.sights["eye"][i]) as f32);
        for item in list(&self.sights["items"]) {
            let to = [0, 2].map(|i| num(&item["at"][i]) as f32);
            let Some((x, clear)) = on((to[0] - eye[0]).atan2(to[1] - eye[1])) else { continue };
            let colour = match text_of(&item["kind"]) {
                "danger" => BAD,
                "point" => CALM,
                _ => GOLD,
            };
            let at = pos2(x, middle.y + 15.0);
            let diamond = [vec2(0.0, -4.0), vec2(4.0, 0.0), vec2(0.0, 4.0), vec2(-4.0, 0.0)].map(|v| at + v);
            p.add(egui::Shape::convex_polygon(diamond.to_vec(), colour.gamma_multiply(clear), Stroke::NONE));
        }
    }

    /// Marks and places pointed at, where they are in the world. What is out of the picture
    /// waits at its edge.
    fn signs(&self, p: &Painter, kit: &Kit, screen: Rect, wide: f32) {
        let spot = |v: &Value| [0, 1, 2].map(|i| num(&v[i]) as f32);
        let (eye, way) = (spot(&self.sights["eye"]), spot(&self.sights["way"]));
        // East, up and north. Right of the look is north turned a quarter to the east.
        let flat = way[0].hypot(way[2]).max(1e-6);
        let right = [way[2] / flat, 0.0, -way[0] / flat];
        let up = [-way[0] * way[1] / flat, flat, -way[2] * way[1] / flat];
        let along = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let focus = screen.width() / 2.0 / (wide.clamp(40.0, 140.0).to_radians() / 2.0).tan();
        let room = screen.shrink(46.0);
        for item in list(&self.sights["items"]) {
            let at = spot(&item["at"]);
            let to = [at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]];
            let (x, y, ahead) = (along(to, right), along(to, up), along(to, way));
            let mut on = screen.center() + vec2(x, -y) * focus / ahead.max(0.1);
            let kind = text_of(&item["kind"]);
            let rare = matches!(kind, "find" | "call");
            if ahead <= 0.1 || !room.contains(on) {
                // These stay for an hour and more, and the card says which way they are.
                if rare {
                    continue;
                }
                let out = vec2(if x == 0.0 && y == 0.0 { 1.0 } else { x }, -y).normalized();
                let reach = (room.width() / 2.0 / out.x.abs()).min(room.height() / 2.0 / out.y.abs());
                on = room.center() + out * reach;
            }
            let colour = match kind {
                "danger" | "raid_wall" | "raid_alarm" | "raid_stolen" => BAD,
                "point" | "exit" | "up" => CALM,
                _ => GOLD,
            };
            let diamond = [vec2(0.0, -9.0), vec2(8.0, 0.0), vec2(0.0, 9.0), vec2(-8.0, 0.0)].map(|v| on + v);
            p.add(egui::Shape::convex_polygon(diamond.to_vec(), colour, Stroke::new(1.5, fine::DEEP)));
            let name = if kind == "point" {
                kit.words.with("chat.point", &[("name", text_of(&item["name"]))])
            } else if rare {
                kit.say(&format!("{kind}.{}", text_of(&item["id"])))
            } else {
                kit.say(&format!("map.mark.{kind}"))
            };
            let far = along(to, to).sqrt();
            let metres = kit.words.with("map.metres", &[("n", &kit.words.number(f64::from(far), 0))]);
            let words = format!("{name} · {metres}");
            let size = p.layout_no_wrap(words.clone(), Weight::Medium.font(SMALL), TEXT).size();
            let half = size.x / 2.0 + 9.0;
            let mid = pos2(on.x.clamp(screen.left() + half, screen.right() - half), on.y + 21.0);
            let plate = Rect::from_center_size(mid, size + vec2(10.0, 3.0));
            p.rect_filled(plate, 0.0, fine::DEEP.gamma_multiply(0.75));
            kit.write(p, mid, Align2::CENTER_CENTER, &words, SMALL, TEXT, Weight::Medium);
        }
    }

    /// A leaf from the notebook with the one thing to do now. The rest of the lesson is in the notebook.
    fn leaf(&self, p: &Painter, kit: &Kit, play: &Play, screen: Rect, now: f64) {
        let l = &self.lesson;
        let unlock = text_of(&l["unlock"]);
        // Its tasks wait at home: on an expedition they would only point the wrong way.
        if unlock.is_empty() || num(&self.expedition["ends_s"]) > 0.0 {
            return;
        }
        let w = &kit.words;
        let seen = ((now - self.since) / 0.6).clamp(0.0, 1.0) as f32;
        let mut p = p.clone();
        p.multiply_opacity(seen);
        let left = screen.right() - 16.0 - LEAF;
        let inner = LEAF - 32.0;
        let mut lines: Vec<Line> = vec![];
        let mut y = 12.0;
        let title = w.name("unlock", unlock);
        y += 30.0;
        let mut marks = vec![];
        let open = list(&l["tasks"]).iter().enumerate().find(|(_, t)| !yes(&t["done"]));
        if let Some((n, task)) = open {
            let done = false;
            marks.push((y, self.ticked.get(&n).copied()));
            put(
                &p,
                &mut lines,
                &mut y,
                inner,
                28.0,
                w.text("unlock", unlock, &format!("task_{}", n + 1)),
                BODY,
                if done { SOFT } else { TEXT },
                Weight::Regular,
            );
            let parts: Vec<&Value> = list(&task["parts"])
                .iter()
                .filter(|p| num(&p["need"]) > 1.0 || num(&p["have"]) < num(&p["need"]))
                .collect();
            if !done && !parts.is_empty() {
                y += 2.0;
                counts(
                    kit,
                    &p,
                    &mut lines,
                    &mut y,
                    28.0,
                    inner,
                    parts.iter().map(|c| (text_of(&c["icon"]).to_owned(), num(&c["have"]), num(&c["need"]))),
                );
            }
            if !done && num(&l["hint"]["task"]) as usize == n {
                step(kit, play, &p, &mut lines, &mut y, 28.0, inner, &l["hint"]);
            }
            y += 6.0;
        }
        // A tip only when nothing is left to do here.
        let tip = text_of(&l["tip"]);
        if open.is_none() && kit.words.knows(tip) {
            let words = keyed(kit, play, tip);
            put(&p, &mut lines, &mut y, inner, 0.0, &words, SMALL, SOFT, Weight::Regular);
            y += 6.0;
        }
        let next = &l["next"];
        let none = String::new();
        let key = |what: &str| play.keys.get(what).unwrap_or(&none).as_str();
        if yes(&l["done"]) && !next.is_null() {
            let line =
                w.with("hud.next", &[("name", &w.name("unlock", text_of(&next["unlock"]))), ("key", key("stage"))]);
            let galley = p.layout(line, Weight::Bold.font(BODY), HEAD, inner);
            let tall = galley.size().y;
            lines.push(Line::Words(vec2(0.0, y), galley, HEAD));
            y += tall + 2.0;
            let cost = list(&next["cost"])
                .iter()
                .map(|c| (format!("item.{}", text_of(&c["item"])), num(&c["have"]), num(&c["need"])));
            counts(kit, &p, &mut lines, &mut y, 0.0, inner, cost);
            step(kit, play, &p, &mut lines, &mut y, 0.0, inner, &l["hint"]);
            y += 4.0;
        }
        y += 4.0;

        // It slides in from the side.
        let from = pos2(left + (1.0 - seen) * 24.0, screen.top() + 16.0);
        kit.look.plate(&p, "leaf", Rect::from_min_size(from, vec2(LEAF, y)).expand(4.0));
        let at = from + vec2(16.0, 0.0);
        kit.write_in(&p, at + vec2(0.0, 11.0), inner, &title, BIG, HEAD, Weight::Title);
        for l in lines {
            match l {
                Line::Words(by, galley, colour) => p.galley(at + by, galley, colour),
                Line::Icon(by, key) => {
                    kit.draw_icon(&p, &key, Rect::from_min_size(at + by, Vec2::splat(23.0)), Color32::WHITE)
                }
                Line::Arrow(by, turn) => arrow(&p, at + by, turn),
            }
        }
        for (y, done) in marks {
            tick(kit, &p, at + vec2(1.0, y + 2.0), done.map_or(0.0, |at| ((now - at) / 0.5) as f32));
        }
    }

    /// Where an old machine lies close by, and how far the search of it is.
    fn old(&self, p: &Painter, kit: &Kit, screen: Rect) {
        let m = &self.old_machine;
        let kind = text_of(&m["kind"]);
        if kind.is_empty() {
            return;
        }
        let w = &kit.words;
        let to = vec2(num(&m["dx"]) as f32, num(&m["dz"]) as f32);
        let (there, percent) = (yes(&m["there"]), num(&m["percent"]));
        let what = if !there {
            w.with("hud.old.near", &[("distance", &map::metres(kit, to.length())), ("way", &map::way(kit, to))])
        } else if percent < 100.0 {
            w.with("hud.old.search", &[("n", &w.number(percent, 0))])
        } else {
            w.say("hud.old.not_yet")
        };
        let searching = there && percent < 100.0;
        let tall = if searching { 90.0 } else { 70.0 };
        let wide = 2.0 * LEAF;
        let on = Rect::from_min_size(pos2(screen.center().x - wide / 2.0, screen.top() + 108.0), vec2(wide, tall));
        kit.look.plate(p, "leaf", on.expand(4.0));
        let at = on.min + vec2(16.0, 0.0);
        let title = w.say(&format!("hud.old.{kind}"));
        kit.write_in(p, at + vec2(0.0, 8.0), wide - 32.0, &title, BIG, HEAD, Weight::Title);
        kit.write_in(p, at + vec2(0.0, 40.0), wide - 32.0, &what, SMALL, TEXT, Weight::Medium);
        if searching {
            let bar = Rect::from_min_size(at + vec2(0.0, 66.0), vec2(wide - 32.0, 13.0));
            kit.bar(p, bar, percent as f32 / 100.0, GOLD);
        }
    }

    /// The season and what it does, at the top. Known in advance, so that factories are
    /// planned around it.
    fn season(&self, p: &Painter, kit: &Kit, screen: Rect, now: f64) {
        let s = &self.season;
        let id = text_of(&s["season"]);
        if id.is_empty() {
            return;
        }
        // Only when it matters: for a moment when it is new to the eye, and shortly before it turns.
        if num(&s["left_min"]) > SEASON_SOON && now - self.turned > SEASON_SHOWN {
            return;
        }
        let w = &kit.words;
        let left = w.number(num(&s["left_min"]), 0);
        let title = w.with("hud.season", &[("season", &w.say(&format!("season.{id}"))), ("n", &left)]);
        let pct = |key: &str| format!("{} %", w.number(num(&s[key]), 0));
        let yields =
            w.with("hud.season.yields", &[("field", &pct("field")), ("water", &pct("water")), ("wind", &pct("wind"))]);
        let place = Rect::from_min_size(pos2(screen.center().x - 150.0, screen.top() + 46.0), vec2(300.0, 50.0));
        kit.look.plate(p, "leaf", place.expand(4.0));
        let middle = place.center().x;
        kit.write(p, pos2(middle, place.top() + 16.0), Align2::CENTER_CENTER, &title, BODY, HEAD, Weight::Bold);
        kit.write(p, pos2(middle, place.top() + 36.0), Align2::CENTER_CENTER, &yields, SMALL, SOFT, Weight::Regular);
    }

    /// On an expedition: how long is left, and when one can get out.
    fn expedition(&self, p: &Painter, kit: &Kit, screen: Rect) {
        let e = &self.expedition;
        let ends = num(&e["ends_s"]);
        if ends <= 0.0 {
            return;
        }
        let w = &kit.words;
        let clock = |seconds: f64| {
            let whole = seconds as u64;
            w.with("raid.minutes", &[("m", &(whole / 60).to_string()), ("s", &format!("{:02}", whole % 60))])
        };
        let title = w.with("hud.expedition", &[("time", &clock(ends))]);
        let (leaves, exits) = (&e["leaves_s"], num(&e["exits_s"]));
        let under = match () {
            () if !leaves.is_null() => w.with("hud.expedition.leaving", &[("n", &w.number(num(leaves), 0))]),
            () if exits > 0.0 => w.with("hud.expedition.closed", &[("time", &clock(exits))]),
            () => w.say("hud.expedition.open"),
        };
        let danger = match num(&e["danger"]) as u8 {
            0 => None,
            1 => Some(("hud.expedition.danger_1", TEXT)),
            2 => Some(("hud.expedition.danger_2", BAD)),
            _ => Some(("hud.expedition.danger_3", BAD)),
        };
        let tall = if danger.is_some() { 72.0 } else { 50.0 };
        let place = Rect::from_min_size(pos2(screen.center().x - 150.0, screen.top() + 104.0), vec2(300.0, tall));
        kit.look.plate(p, "leaf", place.expand(4.0));
        let middle = place.center().x;
        if let Some((words, colour)) = danger {
            let at = pos2(middle, place.top() + 57.0);
            kit.write(p, at, Align2::CENTER_CENTER, &w.say(words), SMALL, colour, Weight::Medium);
        }
        kit.write(p, pos2(middle, place.top() + 16.0), Align2::CENTER_CENTER, &title, BODY, HEAD, Weight::Bold);
        kit.write(p, pos2(middle, place.top() + 36.0), Align2::CENTER_CENTER, &under, SMALL, SOFT, Weight::Regular);
    }

    /// Home from an expedition: what it was good for.
    fn home(&mut self, p: &Painter, kit: &Kit, screen: Rect, now: f64) {
        let Some((home, since)) = &mut self.home else { return };
        let age = now - *since.get_or_insert(now);
        if age > HOME_STAYS {
            self.home = None;
            return;
        }
        let w = &kit.words;
        let mut p = p.clone();
        p.multiply_opacity((age / 0.4).min((HOME_STAYS - age) / 0.8).clamp(0.0, 1.0) as f32);
        let (goods, learnt) = (list(&home["goods"]), list(&home["learnt"]));
        let shown = goods.len().min(HOME_SHOWN);
        let row = |n: usize| n as f32 * HOME_STEP;
        let wide = row(shown).max(340.0) + 36.0;
        let under =
            (learnt.len() + usize::from(goods.len() > shown) + usize::from(num(&home["places"]) > 0.0)) as f32 * 22.0;
        let tall = 46.0 + if shown > 0 { HOME_STEP } else { 0.0 } + under + 10.0;
        let place = Rect::from_min_size(pos2(screen.center().x - wide / 2.0, screen.top() + 150.0), vec2(wide, tall));
        kit.look.plate(&p, "leaf", place.expand(4.0));
        let middle = place.center().x;
        kit.write(
            &p,
            pos2(middle, place.top() + 22.0),
            Align2::CENTER_CENTER,
            &w.say("hud.home"),
            BIG,
            HEAD,
            Weight::Bold,
        );
        let mut y = place.top() + 44.0;
        for (i, g) in goods.iter().take(shown).enumerate() {
            let x = middle - row(shown) / 2.0 + row(i) + 3.0;
            let on = Rect::from_min_size(pos2(x, y), Vec2::splat(HOME_STEP - 6.0));
            let item = text_of(&g["item"]);
            kit.look.plate(&p, "slot", on);
            kit.draw_icon(&p, &format!("item.{item}"), on.shrink(6.0), Color32::WHITE);
            kit.count(&p, on.right_bottom() - vec2(5.0, 2.0), &w.amount(item, num(&g["amount"])));
        }
        if shown > 0 {
            y += HOME_STEP;
        }
        let mut lines: Vec<(String, Color32)> = vec![];
        if goods.len() > shown {
            lines.push((w.with("hud.home.more", &[("n", &(goods.len() - shown).to_string())]), SOFT));
        }
        let places = num(&home["places"]);
        if places > 0.0 {
            lines.push((w.with("hud.home.places", &[("n", &w.number(places, 0))]), GOLD));
        }
        for unlock in learnt {
            lines.push((w.with("hud.home.learnt", &[("name", &w.name("unlock", text_of(unlock)))]), GOLD));
        }
        for (words, colour) in lines {
            kit.write(&p, pos2(middle, y + 11.0), Align2::CENTER_CENTER, &words, SMALL, colour, Weight::Medium);
            y += 22.0;
        }
    }

    /// Where the great fair, plague or siege is, and what is asked. It takes the place of the
    /// find while there is one to take part in. Says whether it drew.
    fn call(&self, p: &Painter, kit: &Kit, screen: Rect) -> bool {
        let all = list(&self.finds["calls"]);
        let on = all.iter().find(|c| num(&c["ends_s"]) > 0.0);
        let waits = || all.iter().find(|c| num(&c["left"]) > 0.0);
        let Some(c) = on.or_else(waits) else { return false };
        let w = &kit.words;
        let (falls, ends) = (num(&c["begins_s"]), num(&c["ends_s"]));
        let when = if falls > 0.0 {
            w.with("call.coming", &[("time", &clock(falls))])
        } else if ends > 0.0 {
            w.with("call.ends", &[("time", &clock(ends))])
        } else {
            String::new()
        };
        let answered = c["answered"].as_bool().unwrap_or(false);
        let (what, colour) = if num(&c["left"]) > 0.0 && (answered || ends <= 0.0) {
            (w.with("call.yours", &[("n", &w.number(num(&c["left"]), 0))]), GOLD)
        } else if answered {
            (w.say("call.won"), GOLD)
        } else {
            let item = w.name("item", text_of(&c["wants"]));
            let (given, amount) = (w.number(num(&c["given"]), 0), w.number(num(&c["amount"]), 0));
            (w.with("call.bring", &[("item", &item), ("given", &given), ("amount", &amount)]), TEXT)
        };
        let title = w.say(&format!("call.{}", text_of(&c["id"])));
        let open = !answered && ends > 0.0;
        let bar = open.then(|| (num(&c["given"]) / num(&c["amount"]).max(1.0)) as f32);
        let mut lines = vec![(self.place(kit, c), TEXT), (when, SOFT), (what, colour)];
        if !answered && num(&c["fresh"]) > 0.0 {
            let (n, amount) = (w.number(num(&c["fresh"]), 0), w.number(num(&c["amount"]), 0));
            lines.push((w.with("call.fresh", &[("n", &n), ("amount", &amount)]), SOFT));
        }
        if yes(&c["no_raids"]) && ends > 0.0 {
            lines.push((w.say("call.no_raids"), CALM));
        }
        self.card(p, kit, screen, &title, lines, bar.map(|b| (b, GOLD)));
        true
    }

    /// How far and which way something with `x` and `z` is from the player.
    fn place(&self, kit: &Kit, at: &Value) -> String {
        let to = vec2(
            (num(&at["x"]) - num(&self.finds["me"]["x"])) as f32,
            (num(&at["z"]) - num(&self.finds["me"]["z"])) as f32,
        );
        kit.words.with("find.place", &[("distance", &map::metres(kit, to.length())), ("way", &map::way(kit, to))])
    }

    /// A leaf in the upper left corner: a title, its lines and, when there is one, a bar.
    fn card(
        &self,
        p: &Painter,
        kit: &Kit,
        screen: Rect,
        title: &str,
        lines: Vec<(String, Color32)>,
        bar: Option<(f32, Color32)>,
    ) {
        let lines: Vec<_> = lines.into_iter().filter(|(words, _)| !words.is_empty()).collect();
        let tall = 46.0 + lines.len() as f32 * 24.0 + if bar.is_some() { 20.0 } else { 0.0 };
        let on = Rect::from_min_size(pos2(screen.left() + 16.0, screen.top() + 16.0), vec2(LEAF, tall));
        kit.look.plate(p, "leaf", on.expand(4.0));
        let at = on.min + vec2(16.0, 0.0);
        kit.write_in(p, at + vec2(0.0, 8.0), LEAF - 32.0, title, 27.0, HEAD, Weight::Title);
        let mut y = 52.0;
        for (words, colour) in lines {
            kit.write(p, at + vec2(0.0, y), Align2::LEFT_CENTER, &words, SMALL, colour, Weight::Medium);
            y += 24.0;
        }
        if let Some((part, colour)) = bar {
            let rect = Rect::from_min_size(at + vec2(0.0, y - 8.0), vec2(LEAF - 32.0, 13.0));
            kit.bar(p, rect, part, colour);
        }
    }

    /// Where the very rare find is, and what to do about it. Nothing while there is none.
    fn find(&self, p: &Painter, kit: &Kit, screen: Rect) {
        let all = list(&self.finds["list"]);
        // One that everybody may still get matters most; then one with something of ours in it.
        let open = all.iter().find(|f| text_of(&f["opened"]).is_empty());
        let ours = || all.iter().find(|f| text_of(&f["opened"]) == "us" && num(&f["left"]) > 0.0);
        let Some(f) = open.or_else(ours) else { return };
        let w = &kit.words;
        let place = self.place(kit, f);
        let percent = w.number(num(&f["percent"]), 0);
        let (holder, falls) = (text_of(&f["holder"]), num(&f["falls_s"]));
        let (when, what, colour) = if text_of(&f["opened"]) == "us" {
            (String::new(), w.with("find.yours", &[("n", &w.number(num(&f["left"]), 0))]), GOLD)
        } else if falls > 0.0 {
            (w.with("find.coming", &[("time", &clock(falls))]), String::new(), TEXT)
        } else {
            let when = w.with("find.lies", &[("time", &clock(num(&f["gone_s"])))]);
            match holder {
                _ if yes(&f["contested"]) => (when, w.say("find.contested"), BAD),
                "us" => (when, w.with("find.ours", &[("n", &percent)]), GOLD),
                "them" => (when, w.with("find.theirs", &[("n", &percent)]), BAD),
                _ => (when, w.say("find.how"), TEXT),
            }
        };
        let opening = !holder.is_empty() && text_of(&f["opened"]).is_empty();
        let bar = opening.then(|| (num(&f["percent"]) as f32 / 100.0, if holder == "us" { GOLD } else { BAD }));
        let title = w.say(&format!("find.{}", text_of(&f["id"])));
        self.card(p, kit, screen, &title, vec![(place, TEXT), (when, SOFT), (what, colour)], bar);
    }

    /// What the plan kept on the screen still needs: each machine with how many stand of
    /// how many, gold when they are all there.
    fn plan(&self, p: &Painter, kit: &Kit, screen: Rect) {
        let steps: Vec<&Value> = list(&self.plan["steps"]).iter().filter(|s| s["process"]["kind"] != "power").collect();
        if steps.is_empty() {
            return;
        }
        let w = &kit.words;
        let shown = steps.len().min(MOST_STEPS);
        let at = screen.min + vec2(16.0, 16.0);
        let tall = 44.0 + 26.0 * shown as f32;
        kit.look.plate(p, "leaf", Rect::from_min_size(at, vec2(LEAF, tall)).expand(4.0));
        let title = w.name("item", text_of(&self.plan["product"]));
        kit.write_in(p, at + vec2(16.0, 8.0), LEAF - 32.0, &title, BIG, HEAD, Weight::Title);
        // The ones still missing come first, the deepest of them on top: they are built first.
        let mut steps = steps;
        steps.sort_by_key(|s| (num(&s["have"]) >= num(&s["count"]), -(num(&s["rank"]) as i64)));
        for (n, s) in steps.into_iter().take(shown).enumerate() {
            let (have, need) = (num(&s["have"]), num(&s["count"]));
            let y = 40.0 + 26.0 * n as f32;
            let machine = text_of(&s["process"]["machine"]);
            let icon = Rect::from_min_size(at + vec2(14.0, y), Vec2::splat(23.0));
            kit.draw_icon(p, &format!("machine.{machine}"), icon, Color32::WHITE);
            let colour = if have >= need { GOLD } else { TEXT };
            let words = format!("{} {}", w.have_of_need(have.min(need), need), w.name("machine", machine));
            kit.write_in(p, at + vec2(44.0, y + 3.0), LEAF - 60.0, &words, SMALL, colour, Weight::Medium);
        }
    }

    fn dizzy(&self) -> bool {
        list(&self.body["parts"]).iter().any(|b| list(&b["wounds"]).iter().any(|w| w == "dizzy"))
    }

    /// Each kind of wound that waits for something, the worst first, with what ends it and how many of that are carried.
    fn needed(&self) -> Vec<(&str, &str, f64)> {
        let parts = list(&self.body["parts"]);
        let ends = |wound: &'static str| {
            let of = parts.iter().filter(move |b| list(&b["wounds"]).iter().any(|w| w == wound));
            let can = of.flat_map(|b| list(&b["treatments"])).filter(|t| list(&t["cures"]).iter().any(|w| w == wound));
            // of those that are carried any will do, and of the others the first
            let best = can.reduce(|a, b| if num(&a["have"]) < 1.0 && num(&b["have"]) >= 1.0 { b } else { a })?;
            Some((wound, text_of(&best["item"]), num(&best["have"])))
        };
        ["heavy_bleeding", "bleeding", "broken"].into_iter().filter_map(ends).collect()
    }

    /// Says where it hurts, and only when it does.
    fn wounds(&self, p: &Painter, kit: &Kit, play: &Play, screen: Rect) {
        let share = |b: &Value| num(&b["health"]) / num(&b["most"]).max(1.0);
        let mut hurt: Vec<&Value> =
            list(&self.body["parts"]).iter().filter(|b| share(b) < 1.0 || !list(&b["wounds"]).is_empty()).collect();
        if hurt.is_empty() {
            return;
        }
        let open = |b: &Value| {
            let has = |w: &Value| matches!(text_of(w), "heavy_bleeding" | "bleeding" | "broken");
            list(&b["wounds"]).iter().any(has)
        };
        hurt.sort_by(|a, b| open(b).cmp(&open(a)).then(share(a).total_cmp(&share(b))));
        hurt.truncate(WOUNDS);
        let needed = self.needed();
        let tall = hurt.len() as f32 * 26.0 + needed.len() as f32 * NEED_TALL + 40.0;
        let place = Rect::from_min_size(pos2(screen.left() + 16.0, screen.bottom() - 16.0 - tall), vec2(252.0, tall));
        kit.look.plate(p, "leaf", place.expand(4.0));
        let mut at = place.min + vec2(14.0, 8.0);
        for b in hurt {
            kit.write(
                p,
                at + vec2(0.0, 12.0),
                Align2::LEFT_CENTER,
                &kit.say(&format!("health.part.{}", text_of(&b["id"]))),
                SMALL,
                TEXT,
                Weight::Bold,
            );
            let part = share(b) as f32;
            let bar = Rect::from_min_size(at + vec2(78.0, 6.0), vec2(84.0, 13.0));
            kit.bar(p, bar, part, if part < 0.4 { BAD } else { fine::BRASS });
            let mut x = 168.0;
            // a bone says already why its owner limps, and the head swims for all to see
            let told = |w: &&Value| !matches!(text_of(w), "limping" | "dizzy");
            for wound in list(&b["wounds"]).iter().filter(told) {
                kit.draw_icon(
                    p,
                    sign(text_of(wound)),
                    Rect::from_min_size(at + vec2(x, 1.0), Vec2::splat(22.0)),
                    Color32::WHITE,
                );
                x += 24.0;
            }
            at.y += 26.0;
        }
        for (wound, item, have) in needed {
            let key = if have >= 1.0 { "hud.wound.have" } else { "hud.wound.none" };
            let gaps = [
                ("wound", kit.say(&format!("health.wound.{wound}"))),
                ("item", kit.words.name("item", item)),
                ("n", kit.words.number(have, 0)),
            ];
            let words = kit.words.with(key, &gaps.each_ref().map(|(k, v)| (*k, v.as_str())));
            let colour = if have >= 1.0 { TEXT } else { BAD };
            kit.write_in(p, at + vec2(0.0, 2.0), place.width() - 24.0, &words, SMALL, colour, Weight::Medium);
            at.y += NEED_TALL;
        }
        let key = play.keys.get("health").map_or("", String::as_str);
        kit.write(
            p,
            at + vec2(0.0, 12.0),
            Align2::LEFT_CENTER,
            &kit.words.with("hud.health", &[("key", key)]),
            SMALL,
            SOFT,
            Weight::Regular,
        );
    }
}

/// A blow on the head: the edges of the sight go dark and swim, the middle stays clear enough to fight on.
fn swims(p: &Painter, screen: Rect, now: f64) {
    const ROUND: u32 = 40;
    let sway = vec2((now * 1.9).sin() as f32, (now * 1.3).cos() as f32) * 0.04 * screen.height();
    let mut mesh = egui::Mesh::default();
    let rings = [(0.35, 0), (0.75, 110), (1.6, 215)];
    for n in 0..ROUND {
        let (sin, cos) = (n as f32 / ROUND as f32 * TAU).sin_cos();
        for (far, dark) in rings {
            let at = screen.center() + sway + vec2(cos * screen.width(), sin * screen.height()) * 0.5 * far;
            mesh.colored_vertex(at, Color32::from_black_alpha(dark));
        }
        for ring in 0..2 {
            let (a, b) = (n * 3 + ring, (n + 1) % ROUND * 3 + ring);
            mesh.add_triangle(a, a + 1, b);
            mesh.add_triangle(b, a + 1, b + 1);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

enum Line {
    Words(Vec2, std::sync::Arc<egui::Galley>, Color32),
    Icon(Vec2, String),
    Arrow(Vec2, f32),
}

/// Words that wrap, `x` in from the left.
#[allow(clippy::too_many_arguments)]
fn put(
    p: &Painter,
    lines: &mut Vec<Line>,
    y: &mut f32,
    width: f32,
    x: f32,
    words: &str,
    size: f32,
    colour: Color32,
    weight: Weight,
) {
    let galley = p.layout(words.to_owned(), weight.font(size), colour, width - x);
    let tall = galley.size().y;
    lines.push(Line::Words(vec2(x, *y), galley, colour));
    *y += tall;
}

/// Words with the keys that they name.
fn keyed(kit: &Kit, play: &Play, say: &str) -> String {
    let gaps: Vec<(String, &str)> = play.keys.iter().map(|(k, v)| (format!("k_{k}"), v.as_str())).collect();
    let gaps: Vec<(&str, &str)> = gaps.iter().map(|(a, b)| (a.as_str(), *b)).collect();
    kit.words.with(say, &gaps)
}

/// The very next step, with the keys that belong to it.
#[allow(clippy::too_many_arguments)]
fn step(kit: &Kit, play: &Play, p: &Painter, lines: &mut Vec<Line>, y: &mut f32, x: f32, inner: f32, hint: &Value) {
    let (w, say) = (&kit.words, text_of(&hint["say"]));
    if say.is_empty() {
        return;
    }
    let mut gaps: Vec<(String, String)> = play.keys.iter().map(|(k, v)| (format!("k_{k}"), v.clone())).collect();
    for (gap, kind) in [
        ("item", "item"),
        ("recipe", "recipe"),
        ("machine", "machine"),
        ("to", "machine"),
        ("tool", "transport"),
        ("resource", "resource"),
    ] {
        gaps.push((gap.to_owned(), w.name(kind, text_of(&hint[gap]))));
    }
    gaps.push(("n".to_owned(), w.number(num(&hint["n"]), 0)));
    let gaps: Vec<(&str, &str)> = gaps.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let mut words = w.with(say, &gaps);
    if !text_of(&hint["for"]).is_empty() {
        words = w.with("hint.for", &[("for", &w.name("machine", text_of(&hint["for"]))), ("hint", &words)]);
    }
    *y += 3.0;
    put(p, lines, y, inner, x, &words, SMALL, HEAD, Weight::Medium);
    // The way there: an arrow that turns with the player, and how far it is.
    if hint["bearing"].is_number() {
        *y += 2.0;
        lines.push(Line::Arrow(vec2(x, *y), num(&hint["bearing"]) as f32));
        let far = w.with("hint.away", &[("m", &w.number(num(&hint["m"]), 0))]);
        let galley = p.layout_no_wrap(far, Weight::Bold.font(SMALL), HEAD);
        lines.push(Line::Words(vec2(x + 27.0, *y + 3.5), galley, HEAD));
        *y += 25.0;
    }
}

/// An arrow in a square at `at`; up is straight ahead, `turn` in parts of a full turn, clockwise.
fn arrow(p: &Painter, at: Pos2, turn: f32) {
    let middle = at + Vec2::splat(11.5);
    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
    let spin = |x: f32, y: f32| middle + vec2(x * cos - y * sin, x * sin + y * cos);
    let points = [spin(0.0, -11.0), spin(8.0, 9.0), spin(0.0, 5.0), spin(-8.0, 9.0)];
    // Two halves: the tail is notched.
    for half in [[points[0], points[1], points[2]], [points[0], points[2], points[3]]] {
        p.add(egui::Shape::convex_polygon(half.to_vec(), GOLD, Stroke::NONE));
    }
}

/// Pictures with "3 of 10", as many in a row as fit.
#[allow(clippy::too_many_arguments)]
fn counts(
    kit: &Kit,
    p: &Painter,
    lines: &mut Vec<Line>,
    y: &mut f32,
    left: f32,
    right: f32,
    of: impl Iterator<Item = (String, f64, f64)>,
) {
    let mut x = left;
    for (icon, have, need) in of {
        let colour = if have >= need { GOLD } else { TEXT };
        let words = if need > 1.0 { kit.words.have_of_need(have, need) } else { String::new() };
        let galley = p.layout_no_wrap(words, Weight::Bold.font(SMALL), colour);
        let wide = 27.0 + galley.size().x;
        if x > left && x + wide > right {
            x = left;
            *y += 26.0;
        }
        lines.push(Line::Icon(vec2(x, *y), icon));
        lines.push(Line::Words(vec2(x + 27.0, *y + 3.5), galley, colour));
        x += wide + 13.0;
    }
    *y += 25.0;
}

/// The sign of a wound; the words are in health.json.
pub fn sign(wound: &str) -> &'static str {
    match wound {
        "bleeding" | "heavy_bleeding" => "ui.bleed",
        "broken" | "splinted" => "ui.break",
        "ruined" => "ui.cross",
        _ => "ui.pain",
    }
}

/// A box with a tick that a brush paints.
fn tick(kit: &Kit, p: &Painter, at: Pos2, done: f32) {
    kit.look.plate(p, "sunk", Rect::from_min_size(at, Vec2::splat(18.0)).expand(1.5));
    let done = done.clamp(0.0, 1.0);
    if done <= 0.0 {
        return;
    }
    let pen = [at + vec2(3.0, 9.0), at + vec2(8.0, 15.0), at + vec2(18.0, 1.0)];
    let stroke = Stroke::new(2.5, GOLD);
    let first = pen[0].lerp(pen[1], (done * 3.0).min(1.0));
    let mut line = vec![pen[0], first];
    if done > 0.33 {
        line.push(pen[1].lerp(pen[2], (done - 0.33) / 0.67));
    }
    p.add(egui::Shape::line(line, stroke));
}

/// The row of things a number key takes in hand, and one line of help above it.
fn hands(p: &Painter, kit: &Kit, play: &Play, screen: Rect, between: impl FnOnce(f32) -> f32) {
    let empty = play.slots.iter().all(|(_, id)| id.is_empty());
    let n = play.slots.len() as f32;
    let wide = n * (PEG + 6.0) - 6.0;
    let row =
        Rect::from_center_size(pos2(screen.center().x, screen.bottom() - 14.0 - PEG / 2.0), vec2(wide.max(0.0), PEG));
    let mut foot = row.top() - 12.0;
    if empty {
        foot = screen.bottom() - 22.0;
    }
    // Life and breath come right above the row.
    foot = between(foot);
    for (i, (kind, id)) in play.slots.iter().enumerate().filter(|_| !empty) {
        let on = Rect::from_min_size(row.min + vec2(i as f32 * (PEG + 6.0), 0.0), Vec2::splat(PEG));
        let held = !kind.is_empty() && play.held.0 == *kind && play.held.1 == *id;
        let mut p = p.clone();
        p.multiply_opacity(if id.is_empty() { 0.45 } else { 1.0 });
        let p = &p;
        kit.look.plate(p, if held { "slot_hot" } else { "leaf" }, on.expand(if held { 5.0 } else { 3.0 }));
        if !id.is_empty() {
            kit.draw_icon(p, &icon_of(kind, id), on.shrink(5.0), Color32::WHITE);
        }
        let number = ((i + 1) % 10).to_string();
        for by in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.0)] {
            kit.write(p, on.min + vec2(6.0, 2.0) + by, Align2::LEFT_TOP, &number, SMALL, COAL, Weight::Bold);
        }
        kit.write(
            p,
            on.min + vec2(6.0, 2.0),
            Align2::LEFT_TOP,
            &number,
            SMALL,
            if held { TEXT } else { SOFT },
            Weight::Bold,
        );
    }
    if !play.hint.is_empty() {
        let galley = p.layout(play.hint.clone(), Weight::Medium.font(BODY), TEXT, 900.0);
        let size = galley.size() + vec2(34.0, 14.0);
        let on = Rect::from_min_size(pos2(screen.center().x - size.x / 2.0, foot - size.y), size);
        kit.look.plate(p, if play.hint_is_bad { "ribbon_bad" } else { "leaf" }, on.expand(3.0));
        p.galley(on.min + vec2(17.0, 8.5), galley, TEXT);
        foot = on.top() - 10.0;
    }
    if play.taking > 0.0 {
        let on = Rect::from_center_size(pos2(screen.center().x, foot - 8.0), vec2(190.0, 15.0));
        kit.bar(p, on, play.taking, GOLD);
    }
}

/// The icon of something from the build menu.
pub fn icon_of(kind: &str, id: &str) -> String {
    match kind {
        "structure" => format!("structure.{id}"),
        "line" | "junction" | "vehicle" | "transport" => format!("transport.{id}"),
        _ => format!("machine.{id}"),
    }
}

/// Seconds as minutes and seconds.
fn clock(s: f64) -> String {
    let s = s.ceil().max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::Hud;
    use serde_json::{json, Map, Value};

    #[test]
    fn each_open_wound_names_what_ends_it() {
        let cure = |item, have, of: &str| json!({"item": item, "have": have, "cures": [of]});
        let chest = [cure("boiled_bandage", 0, "bleeding"), cure("linen_bandage", 2, "bleeding")];
        let leg = [cure("poppy_brew", 1, "limping"), cure("splint", 0, "broken")];
        let parts = json!([
            {"id": "head", "wounds": ["dizzy"], "treatments": []},
            {"id": "chest", "wounds": ["bleeding"], "treatments": chest},
            {"id": "left_leg", "wounds": ["broken", "limping"], "treatments": leg},
        ]);
        let hud = Hud { body: json!({"parts": parts}), ..Hud::default() };
        assert_eq!(hud.needed(), [("bleeding", "linen_bandage", 2.0), ("broken", "splint", 0.0)]);
        assert!(hud.dizzy() && !Hud::default().dizzy());
    }

    /// Every gap in a hint is one that `step` fills, and every key is one the settings know.
    #[test]
    fn hints_have_no_gaps_left() {
        let read = |file: &str| serde_json::from_str::<Map<String, Value>>(file).unwrap();
        let (hud, settings) =
            (read(include_str!("../../text/hud.json")), read(include_str!("../../text/settings.json")));
        let hints: Vec<_> = hud.iter().filter(|(k, _)| k.starts_with("hint.") || k.starts_with("tip.")).collect();
        assert!(hints.len() > 10);
        for (name, words) in hints {
            // The distance beside the arrow is filled where the arrow is drawn, not by `step`.
            if name == "hint.away" {
                assert_eq!(words, "{m} m");
                continue;
            }
            for gap in words.as_str().unwrap().split('{').skip(1).map(|g| g.split('}').next().unwrap()) {
                let known = match gap.strip_prefix("k_") {
                    Some(key) => settings.contains_key(&format!("settings.key.{key}")),
                    None => ["n", "item", "recipe", "machine", "to", "tool", "resource", "for", "hint"].contains(&gap),
                };
                assert!(known, "{name}: {gap}");
            }
        }
    }
}
