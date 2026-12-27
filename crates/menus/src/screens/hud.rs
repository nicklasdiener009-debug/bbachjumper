//! What stays in sight during play: the lesson of now, what the hands hold, and wounds.
//! Quiet on purpose: nothing shows unless it is of use at this moment.

use crate::kit::*;
use crate::look::*;
use crate::measured::{self as m, BONE, DIM, FAINT};
use crate::screens::bag;
use crate::screens::fight::{FightHud, BAR};
use crate::screens::map;
use crate::screens::news::News;
use crate::screens::raid_hud::RaidHud;
use crate::{Door, Play};
use egui::{pos2, vec2, Align, Align2, Color32, Id, Painter, Pos2, Rect, Stroke, Ui, Vec2};
use serde_json::{json, Value};
use std::f32::consts::{PI, TAU};

const MOST_STEPS: usize = 8;
/// How wide the goal at the top right is, and the pages at the top left.
const LEAF: f32 = 296.0;
/// Seconds that a season that has just turned stays at the top, and minutes before the next turn from
/// which it stands there again.
const SEASON_SHOWN: f64 = 15.0;
const SEASON_SOON: f64 = 5.0;
/// The compass: its width in points, and how far to each side of the look it reaches, in radians.
const COMPASS_WIDE: f32 = 420.0;
const COMPASS_SEES: f32 = 1.2;
/// The line of the hands: how far one place of it reaches, and how high it lies above the foot.
const SLOT: f32 = 58.8;
const HOTBAR: f32 = 68.0;
/// The worst parts of the body that are named.
const WOUNDS: usize = 3;
/// A line that says what ends a wound.
const NEED_TALL: f32 = 24.0;
/// Through which lesson of the path the keys stay on the screen.
const FIRST_LESSONS: f64 = 2.0;
/// Seconds that the leaf of an expedition stays, how many kinds it shows, and how wide each is.
const HOME_STAYS: f64 = 14.0;
const HOME_SHOWN: usize = 8;
const HOME_STEP: f32 = 60.0;
/// The engine's view when the player has set none, in degrees.
const USUAL_WIDE: f64 = 93.8;
/// So long the words about soft ground stay, and so long on dry land makes the next marsh a new one.
const TELLS_S: f64 = 7.0;
const DRY_S: f64 = 300.0;

#[derive(Default)]
pub struct Hud {
    lesson: Value,
    body: Value,
    old_machine: Value,
    /// Since when the feet sink into marsh, and when they last did.
    sinks: Option<f64>,
    sank: Option<f64>,
    talk: Value,
    /// The clockwork spider of the player, or null.
    spider: Value,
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
    /// Told at the same moment: it comes up when the leaf before it has gone.
    after_home: Option<Value>,
    /// The answer to the plan kept on the screen.
    plan: Value,
    /// What is looked at, or null.
    glance: Value,
    since: f64,
    /// When the door was asked last.
    looked: f64,
    pub news: News,
    pub fight: FightHud,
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
        }
        self.lesson = lesson;
        self.body = door.ask(&json!({"ask": "body"}));
        self.old_machine = door.ask(&json!({"ask": "old_machine"}));
        let soft = yes(&door.ask(&json!({"ask": "soft"})));
        if soft {
            // A dry step or two on the way is no new marsh.
            if self.sank.is_none_or(|last| now - last > DRY_S) {
                self.sinks = Some(now);
            }
            self.sank = Some(now);
        }
        self.talk = door.ask(&json!({"ask": "talk"}));
        self.spider = door.ask(&json!({"ask": "spider"}));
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
            darkens(&p, screen);
        }
        // Shade only where words stand: the foot, when something stands there.
        if play.slots.iter().any(|(_, id)| !id.is_empty()) {
            let b = screen.bottom();
            m::fade_down(&p, screen, &[(b - 230.0, 0.0), (b - 90.0, 0.7), (b, 0.86)]);
        }
        self.fight.show(&p, kit, screen, now);
        if let Some(say) = self.fight.keys_hint(now) {
            let words = keyed(kit, play, say);
            let at = pos2(screen.center().x, screen.center().y + 190.0);
            kit.write(&p, at, Align2::CENTER_CENTER, &words, SMALL, BONE, Weight::Medium);
        }
        self.compass(&p, kit, screen);
        self.signs(&p, kit, screen, wide.unwrap_or(USUAL_WIDE) as f32);
        self.news.show(&p, kit, &self.talk, self.looked, screen, now);
        self.leaf(&p, kit, play, screen, now);
        self.first_keys(&p, kit, play, screen);
        self.voices(&p, kit, screen, now);
        self.season(&p, kit, screen, now);
        self.expedition(&p, kit, screen);
        self.home(&p, kit, screen, now);
        let raid = self.raid.show(&p, kit, play, screen, now);
        self.plan(&p, kit, screen);
        super::glance::show(&p, kit, &self.glance, &play.keys, screen);
        hands(&p, kit, play, screen);
        self.fight.bars(&p, kit, screen, now);
        self.needs(&p, kit, screen);
        work(&p, kit, screen, now);
        super::spider::strip(&p, kit, &self.spider, screen, now - self.looked);
        self.wounds(&p, kit, play, screen);
        // It has the same place, and can wait.
        if !raid {
            self.old(&p, kit, screen);
            self.marsh(&p, kit, screen, now);
        }
        if !self.call(&p, kit, screen) {
            self.find(&p, kit, screen);
        }
    }

    /// Who speaks: names on the left edge, with a little sound that moves beside each.
    fn voices(&self, p: &Painter, kit: &Kit, screen: Rect, now: f64) {
        let own = match text_of(&self.voices["own"]) {
            "deaf" => Some((kit.say("chat.deaf"), BAD)),
            "yes" => Some((kit.say("chat.you_speak"), BONE)),
            _ => None,
        };
        let others = list(&self.voices["who"]).iter().map(|who| {
            let colour = if yes(&who["mate"]) { CALM } else { BONE };
            (text_of(&who["name"]).to_owned(), colour)
        });
        // what ends the wounds is told below
        let mut top = screen.center().y - self.needed().len() as f32 * NEED_TALL;
        for (n, (name, colour)) in own.into_iter().chain(others).enumerate() {
            let left = screen.left() + 56.0;
            let at = pos2(left + 26.0, top);
            let on = m::words(p, at, Align::Min, &name, SMALL, colour, Weight::Medium, true);
            for bar in 0..3 {
                let swing = (now * 9.0 + f64::from(bar) * 1.9 + n as f64).sin().abs() as f32;
                let tall = if colour == BAD { 3.0 } else { 4.0 + 10.0 * swing };
                let x = left + 2.0 + bar as f32 * 6.0;
                let y = on.center().y;
                m::line(p, pos2(x, y - tall / 2.0), pos2(x, y + tall / 2.0), 2.0, colour, true);
            }
            top += 24.0;
        }
    }

    /// A measured line at the very top: where north lies, the marks of the team by direction,
    /// and in red chalk the way to go.
    fn compass(&self, p: &Painter, kit: &Kit, screen: Rect) {
        let way = [0, 2].map(|i| num(&self.sights["way"][i]) as f32);
        if way[0] == 0.0 && way[1] == 0.0 {
            return;
        }
        let heading = way[0].atan2(way[1]);
        let middle = pos2(screen.center().x, screen.top() + 40.0);
        m::pool(kit, p, middle, vec2(330.0, 90.0), 0.72);
        let half = COMPASS_WIDE / 2.0;
        // Where a direction stands on the band, and how clearly: it fades towards the ends.
        let on = |angle: f32| {
            let turn = (angle - heading + PI).rem_euclid(TAU) - PI;
            let part = turn / COMPASS_SEES;
            (part.abs() < 1.0).then(|| (middle.x + part * half, 1.0 - part.abs().powi(3)))
        };
        // The line itself, gone at its ends.
        const PIECES: usize = 40;
        for i in 0..PIECES {
            let from = i as f32 / PIECES as f32;
            let off = ((from + 0.5 / PIECES as f32) * 2.0 - 1.0).abs();
            let clear = ((1.0 - off) / 0.4).min(1.0);
            let x = middle.x - half + COMPASS_WIDE * from;
            let next = pos2(x + COMPASS_WIDE / PIECES as f32, middle.y);
            m::line(p, pos2(x, middle.y), next, 1.0, m::faded(BONE, 0.9 * clear), false);
        }
        for step in 0..72 {
            let Some((x, clear)) = on(step as f32 * TAU / 72.0) else { continue };
            if step % 9 == 0 {
                // North, north-east and so on, as the map and the notebook name them.
                let words = kit.say(&format!("hud.compass.{}", step / 9));
                let colour = m::faded(BONE, clear);
                m::words(p, pos2(x, middle.y + 3.0), Align::Center, &words, m::ITEM, colour, Weight::Fell, true);
            } else {
                let tall = if step % 3 == 0 { 7.0 } else { 4.0 };
                let line = pos2(x, middle.y);
                m::line(p, line, line + vec2(0.0, tall), 1.0, m::faded(BONE, 0.8 * clear), true);
            }
        }
        m::line(p, middle - vec2(0.0, 8.0), middle, 1.5, BONE, true);
        let eye = [0, 2].map(|i| num(&self.sights["eye"][i]) as f32);
        for item in list(&self.sights["items"]) {
            let to = [0, 2].map(|i| num(&item["at"][i]) as f32);
            let Some((x, clear)) = on((to[0] - eye[0]).atan2(to[1] - eye[1])) else { continue };
            let colour = match text_of(&item["kind"]) {
                "danger" => BAD,
                "point" => CALM,
                _ => BONE,
            };
            let at = pos2(x, middle.y - 10.0);
            m::line(p, at, at + vec2(0.0, 8.0), 3.0, m::faded(colour, clear), true);
        }
        // Factories of others that are heard: faint arcs of sound above the band, more of them where it is louder.
        for noise in list(&self.sights["noises"]) {
            let Some((x, clear)) = on(num(&noise["way"]) as f32 * TAU / 8.0) else { continue };
            for n in 0..num(&noise["strength"]) as u8 {
                let (half, high) = (4.0 + 3.0 * f32::from(n), middle.y - 12.0 - 4.0 * f32::from(n));
                let colour = m::faded(BONE, 0.55 * clear);
                m::line(p, pos2(x - half, high), pos2(x, high - 3.0), 1.0, colour, true);
                m::line(p, pos2(x, high - 3.0), pos2(x + half, high), 1.0, colour, true);
            }
        }
        // The way to the next step of the lesson: a turn in parts of a full one from straight ahead.
        let hint = &self.lesson["hint"];
        if let (Some(turn), true) = (hint["bearing"].as_f64(), self.lesson["unlock"].is_string()) {
            let Some((x, _)) = on(heading + turn as f32 * TAU) else { return };
            m::chalk(kit, p, pos2(x, middle.y - 11.0), pos2(x, middle.y + 1.0), m::STROKE, 1.0);
            let far = kit.words.with("hint.away", &[("m", &kit.words.number(num(&hint["m"]), 0))]);
            m::words(p, pos2(x + 7.0, middle.y - 24.0), Align::Min, &far, 15.0, BONE, Weight::Bold, true);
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
                "danger" | "raid_wall" | "raid_breach" | "raid_alarm" | "raid_stolen" => BAD,
                "point" | "exit" | "up" => CALM,
                _ => BONE,
            };
            // A short upright line with hard ends, standing on the place.
            m::line(p, on - vec2(0.0, 9.0), on + vec2(0.0, 9.0), 2.0, colour, true);
            m::line(p, on + vec2(-5.0, 9.0), on + vec2(5.0, 9.0), 1.0, colour, true);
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
            let half = p.layout_no_wrap(words.clone(), Weight::Medium.font(SMALL), BONE).size().x / 2.0 + 9.0;
            let mid = pos2(on.x.clamp(screen.left() + half, screen.right() - half), on.y + 12.0);
            m::words(p, mid, Align::Center, &words, SMALL, BONE, Weight::Medium, true);
        }
    }

    /// The one thing to do now, at the top right. The rest of the lesson is in the notebook.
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
        // It slides in from the side.
        let at = pos2(screen.right() - 332.0 + (1.0 - seen) * 24.0, screen.top() + 40.0);
        m::pool(kit, &p, pos2(screen.right() - 30.0, screen.top() + 90.0), vec2(600.0, 320.0), 0.72);
        let title = w.name("unlock", unlock);
        m::fitted(&p, at, LEAF, &title, 27.0, BONE, Weight::Fell);
        let mut y = at.y + 36.0;
        // A new player is told what all of this is for, until the first lesson is over.
        if num(&l["order"]) == 1.0 {
            let goal = w.say("hud.goal");
            let on = m::wrapped(&p, pos2(at.x, y), LEAF, &goal, SMALL, BONE, Weight::Regular, true);
            y += on.height() + 12.0;
        }
        let open = list(&l["tasks"]).iter().enumerate().find(|(_, t)| !yes(&t["done"]));
        if let Some((n, task)) = open {
            let words = w.text("unlock", unlock, &format!("task_{}", n + 1));
            let on = m::wrapped(&p, pos2(at.x, y), LEAF, words, m::SENTENCE, DIM, Weight::Medium, true);
            y += on.height() + 10.0;
            let parts = list(&task["parts"])
                .iter()
                .filter(|c| num(&c["need"]) > 1.0 || num(&c["have"]) < num(&c["need"]))
                .map(|c| (text_of(&c["icon"]).to_owned(), num(&c["have"]), num(&c["need"])));
            counts(kit, &p, at.x, &mut y, parts);
            if num(&l["hint"]["task"]) as usize == n {
                step(kit, play, &p, at.x, &mut y, &l["hint"]);
            }
            y += 6.0;
        }
        // A tip only when nothing is left to do here.
        let tip = text_of(&l["tip"]);
        if open.is_none() && kit.words.knows(tip) {
            let words = keyed(kit, play, tip);
            let on = m::wrapped(&p, pos2(at.x, y), LEAF, &words, SMALL, DIM, Weight::Regular, true);
            y += on.height() + 6.0;
        }
        let next = &l["next"];
        let none = String::new();
        let key = |what: &str| play.keys.get(what).unwrap_or(&none).as_str();
        if yes(&l["done"]) && !next.is_null() {
            let line =
                w.with("hud.next", &[("name", &w.name("unlock", text_of(&next["unlock"]))), ("key", key("stage"))]);
            let on = m::wrapped(&p, pos2(at.x, y), LEAF, &line, m::SENTENCE, BONE, Weight::Bold, true);
            y += on.height() + 8.0;
            let cost = list(&next["cost"])
                .iter()
                .map(|c| (format!("item.{}", text_of(&c["item"])), num(&c["have"]), num(&c["need"])));
            counts(kit, &p, at.x, &mut y, cost);
            step(kit, play, &p, at.x, &mut y, &l["hint"]);
        }
    }

    /// The keys a new player needs, at the top left, through the first lessons.
    fn first_keys(&self, p: &Painter, kit: &Kit, play: &Play, screen: Rect) {
        let order = num(&self.lesson["order"]);
        if text_of(&self.lesson["unlock"]).is_empty() || order > FIRST_LESSONS || num(&self.expedition["ends_s"]) > 0.0
        {
            return;
        }
        let key = |what: &str| play.keys.get(what).map_or("", String::as_str);
        let walk = ["move_forward", "move_left", "move_back", "move_right"].map(key).join(" ");
        let rows = [
            (walk.as_str(), "hud.keys.walk"),
            (key("interact"), "hud.keys.use"),
            (key("bag"), "hud.keys.bag"),
            (key("build_menu"), "hud.keys.build"),
            (key("help"), "hud.keys.help"),
            (key("menu"), "hud.keys.menu"),
        ];
        let mut at = pos2(screen.left() + 56.0, screen.top() + 56.0);
        let tall = rows.len() as f32 * 28.0;
        m::pool(kit, p, at + vec2(150.0, tall / 2.0), vec2(420.0, tall + 60.0), 0.6);
        for (name, does) in rows.into_iter().filter(|(name, _)| !name.is_empty()) {
            m::words(p, at, Align::Min, name, SMALL, BONE, Weight::Bold, true);
            m::words(p, at + vec2(96.0, 0.0), Align::Min, &kit.say(does), SMALL, DIM, Weight::Medium, true);
            at.y += 28.0;
        }
    }

    /// For the first steps into a marsh: why they are slow, and what helps.
    fn marsh(&self, p: &Painter, kit: &Kit, screen: Rect, now: f64) {
        let fresh = self.sinks.is_some_and(|since| now - since < TELLS_S);
        if !fresh || !text_of(&self.old_machine["kind"]).is_empty() {
            return;
        }
        let at = pos2(screen.center().x, screen.top() + 104.0);
        m::pool(kit, p, at + vec2(0.0, 24.0), vec2(460.0, 80.0), 0.7);
        m::words(p, at, Align::Center, &kit.say("hud.marsh"), m::NAME, BONE, Weight::Fell, true);
        m::words(p, at + vec2(0.0, 32.0), Align::Center, &kit.say("hud.marsh.how"), SMALL, DIM, Weight::Medium, true);
    }

    /// Where an old machine lies close by, and how far the search of it is.
    fn old(&self, p: &Painter, kit: &Kit, screen: Rect) {
        let m_ = &self.old_machine;
        let kind = text_of(&m_["kind"]);
        if kind.is_empty() {
            return;
        }
        let w = &kit.words;
        let to = vec2(num(&m_["dx"]) as f32, num(&m_["dz"]) as f32);
        let (there, percent) = (yes(&m_["there"]), num(&m_["percent"]));
        let what = if !there {
            w.with("hud.old.near", &[("distance", &map::metres(kit, to.length())), ("way", &map::way(kit, to))])
        } else if percent < 100.0 {
            w.with("hud.old.search", &[("n", &w.number(percent, 0))])
        } else {
            w.say("hud.old.not_yet")
        };
        let middle = screen.center().x;
        let top = screen.top() + 104.0;
        m::pool(kit, p, pos2(middle, top + 36.0), vec2(460.0, 80.0), 0.7);
        let title = w.say(&format!("hud.old.{kind}"));
        m::words(p, pos2(middle, top), Align::Center, &title, m::NAME, BONE, Weight::Fell, true);
        m::words(p, pos2(middle, top + 32.0), Align::Center, &what, SMALL, DIM, Weight::Medium, true);
        if there && percent < 100.0 {
            let from = pos2(middle - 150.0, top + 62.0);
            m::rule(p, from, 300.0, 1, 6.0, 0.9, true);
            m::chalk(kit, p, from, from + vec2(3.0 * percent as f32, 0.0), m::STROKE, 1.0);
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
        let (middle, top) = (screen.center().x, screen.top() + 66.0);
        m::pool(kit, p, pos2(middle, top + 22.0), vec2(280.0, 60.0), 0.65);
        m::words(p, pos2(middle, top), Align::Center, &title, m::ITEM, BONE, Weight::Fell, true);
        m::words(p, pos2(middle, top + 25.0), Align::Center, &yields, SMALL, DIM, Weight::Regular, true);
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
            1 => Some(("hud.expedition.danger_1", BONE)),
            2 => Some(("hud.expedition.danger_2", BAD)),
            _ => Some(("hud.expedition.danger_3", BAD)),
        };
        let (middle, top) = (screen.center().x, screen.top() + 116.0);
        m::pool(kit, p, pos2(middle, top + 30.0), vec2(280.0, 72.0), 0.65);
        m::words(p, pos2(middle, top), Align::Center, &title, m::ITEM, BONE, Weight::Fell, true);
        m::words(p, pos2(middle, top + 25.0), Align::Center, &under, SMALL, DIM, Weight::Regular, true);
        if let Some((words, colour)) = danger {
            let at = pos2(middle, top + 45.0);
            m::words(p, at, Align::Center, &w.say(words), SMALL, colour, Weight::Medium, true);
        }
    }

    /// Home from an expedition, or back after being away: a leaf of its own.
    pub fn tell_home(&mut self, news: Value) {
        match &self.home {
            Some(_) => self.after_home = Some(news),
            None => self.home = Some((news, None)),
        }
    }

    /// Home from an expedition: what it was good for. Or what happened while away.
    fn home(&mut self, p: &Painter, kit: &Kit, screen: Rect, now: f64) {
        let Some((home, since)) = &mut self.home else { return };
        let age = now - *since.get_or_insert(now);
        if age > HOME_STAYS {
            self.home = self.after_home.take().map(|news| (news, None));
            return;
        }
        let w = &kit.words;
        let mut p = p.clone();
        p.multiply_opacity((age / 0.4).min((HOME_STAYS - age) / 0.8).clamp(0.0, 1.0) as f32);
        let (goods, learnt) = (list(&home["goods"]), list(&home["learnt"]));
        let shown = goods.len().min(HOME_SHOWN);
        let row = |n: usize| n as f32 * HOME_STEP;
        let (middle, top) = (screen.center().x, screen.top() + 150.0);
        m::pool(kit, &p, pos2(middle, top + 90.0), vec2(460.0, 190.0), 0.8);
        let away = home["what"] == "while_away";
        let title = match away {
            true => w.with("hud.away", &[("time", &w.number(num(&home["minutes"]), 0))]),
            false => w.say("hud.home"),
        };
        m::words(&p, pos2(middle, top), Align::Center, &title, 30.0, BONE, Weight::Fell, true);
        let mut y = top + 46.0;
        if shown > 0 {
            let left = middle - row(shown) / 2.0;
            for (i, g) in goods.iter().take(shown).enumerate() {
                let on = Rect::from_min_size(pos2(left + row(i) + 6.0, y), Vec2::splat(HOME_STEP - 12.0));
                let item = text_of(&g["item"]);
                kit.draw_icon(&p, &format!("item.{item}"), on, Color32::WHITE);
                let amount = w.amount(item, num(&g["amount"]));
                let at = pos2(left + row(i) + HOME_STEP - 4.0, y + 36.0);
                m::words(&p, at, Align::Max, &amount, SMALL, BONE, Weight::Bold, true);
            }
            y += HOME_STEP;
            m::rule(&p, pos2(left, y), row(shown), shown, -5.0, 0.8, true);
            y += 12.0;
        }
        let mut lines: Vec<(String, Color32)> = vec![];
        if goods.len() > shown {
            lines.push((w.with("hud.home.more", &[("n", &(goods.len() - shown).to_string())]), DIM));
        }
        if away {
            let lost = list(&home["lost"]).iter().take(4).map(|g| {
                let item = text_of(&g["item"]);
                format!("{} {}", w.amount(item, num(&g["amount"])), w.name("item", item))
            });
            let lost: Vec<String> = lost.collect();
            if !lost.is_empty() {
                lines.push((w.with("hud.away.lost", &[("list", &lost.join(", "))]), BONE));
            }
            for (key, n) in [("hud.away.walls", num(&home["walls"])), ("hud.away.pins", num(&home["pins"]))] {
                if n > 0.0 {
                    lines.push((w.with(key, &[("n", &w.number(n, 0))]), BONE));
                }
            }
        }
        let places = num(&home["places"]);
        if places > 0.0 {
            lines.push((w.with("hud.home.places", &[("n", &w.number(places, 0))]), BONE));
        }
        for unlock in learnt {
            lines.push((w.with("hud.home.learnt", &[("name", &w.name("unlock", text_of(unlock)))]), BONE));
        }
        for (words, colour) in lines {
            m::words(&p, pos2(middle, y), Align::Center, &words, SMALL, colour, Weight::Medium, true);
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
            (w.with("call.yours", &[("n", &w.number(num(&c["left"]), 0))]), BONE)
        } else if answered {
            (w.say("call.won"), BONE)
        } else {
            let item = w.name("item", text_of(&c["wants"]));
            let (given, amount) = (w.number(num(&c["given"]), 0), w.number(num(&c["amount"]), 0));
            (w.with("call.bring", &[("item", &item), ("given", &given), ("amount", &amount)]), BONE)
        };
        let title = w.say(&format!("call.{}", text_of(&c["id"])));
        let open = !answered && ends > 0.0;
        let bar = open.then(|| (num(&c["given"]) / num(&c["amount"]).max(1.0)) as f32);
        let mut lines = vec![(self.place(kit, c), BONE), (when, DIM), (what, colour)];
        if !answered && num(&c["fresh"]) > 0.0 {
            let (n, amount) = (w.number(num(&c["fresh"]), 0), w.number(num(&c["amount"]), 0));
            lines.push((w.with("call.fresh", &[("n", &n), ("amount", &amount)]), DIM));
        }
        if yes(&c["no_raids"]) && ends > 0.0 {
            lines.push((w.say("call.no_raids"), CALM));
        }
        self.card(p, kit, screen, &title, lines, bar.map(|b| (b, BONE)));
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

    /// Words in the upper left corner: a title, its lines and, when there is one, how far it is.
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
        let at = screen.min + vec2(56.0, 40.0);
        m::pool(kit, p, screen.min + vec2(60.0, 90.0), vec2(520.0, 260.0), 0.65);
        m::fitted(p, at, LEAF, title, 27.0, BONE, Weight::Fell);
        let mut y = at.y + 38.0;
        for (words, colour) in lines {
            let on = m::wrapped(p, pos2(at.x, y), LEAF, &words, SMALL, colour, Weight::Medium, true);
            y += on.height() + 4.0;
        }
        if let Some((part, colour)) = bar {
            let from = pos2(at.x, y + 10.0);
            m::rule(p, from, LEAF, 1, 6.0, 0.9, true);
            let to = from + vec2(LEAF * part.clamp(0.0, 1.0), 0.0);
            // Chalk is our own progress; what others have done is in their colour.
            if colour == BAD {
                m::line(p, from, to, m::STROKE, BAD, true);
            } else {
                m::chalk(kit, p, from, to, m::STROKE, 1.0);
            }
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
            (String::new(), w.with("find.yours", &[("n", &w.number(num(&f["left"]), 0))]), BONE)
        } else if falls > 0.0 {
            (w.with("find.coming", &[("time", &clock(falls))]), String::new(), BONE)
        } else {
            let when = w.with("find.lies", &[("time", &clock(num(&f["gone_s"])))]);
            match holder {
                _ if yes(&f["contested"]) => (when, w.say("find.contested"), BAD),
                "us" => (when, w.with("find.ours", &[("n", &percent)]), BONE),
                "them" => (when, w.with("find.theirs", &[("n", &percent)]), BAD),
                _ => (when, w.say("find.how"), BONE),
            }
        };
        let opening = !holder.is_empty() && text_of(&f["opened"]).is_empty();
        let bar = opening.then(|| (num(&f["percent"]) as f32 / 100.0, if holder == "us" { BONE } else { BAD }));
        let title = w.say(&format!("find.{}", text_of(&f["id"])));
        self.card(p, kit, screen, &title, vec![(place, BONE), (when, DIM), (what, colour)], bar);
    }

    /// What the plan kept on the screen still needs: each machine with how many stand of
    /// how many, on a line that the chalk fills.
    fn plan(&self, p: &Painter, kit: &Kit, screen: Rect) {
        let steps: Vec<&Value> = list(&self.plan["steps"]).iter().filter(|s| s["process"]["kind"] != "power").collect();
        if steps.is_empty() {
            return;
        }
        let w = &kit.words;
        let shown = steps.len().min(MOST_STEPS);
        let at = screen.min + vec2(56.0, 40.0);
        m::pool(kit, p, screen.min + vec2(60.0, 140.0), vec2(520.0, 340.0), 0.65);
        let title = w.name("item", text_of(&self.plan["product"]));
        m::fitted(p, at, LEAF, &title, 27.0, BONE, Weight::Fell);
        // The ones still missing come first, the deepest of them on top: they are built first.
        let mut steps = steps;
        steps.sort_by_key(|s| (num(&s["have"]) >= num(&s["count"]), -(num(&s["rank"]) as i64)));
        for (n, s) in steps.into_iter().take(shown).enumerate() {
            let (have, need) = (num(&s["have"]), num(&s["count"]));
            let y = at.y + 40.0 + 34.0 * n as f32;
            let machine = text_of(&s["process"]["machine"]);
            let icon = Rect::from_min_size(pos2(at.x, y), Vec2::splat(26.0));
            kit.draw_icon(p, &format!("machine.{machine}"), icon, Color32::WHITE);
            let colour = if have >= need { FAINT } else { BONE };
            let words = format!("{} {}", w.have_of_need(have.min(need), need), w.name("machine", machine));
            m::words(p, pos2(at.x + 34.0, y + 1.0), Align::Min, &words, SMALL, colour, Weight::Medium, true);
            let from = pos2(at.x + 34.0, y + 26.0);
            let parts = (need as usize).clamp(1, 20);
            m::rule(p, from, 160.0, parts, 4.0, 0.7, true);
            let to = from + vec2(160.0 * (have / need.max(1.0)).clamp(0.0, 1.0) as f32, 0.0);
            m::chalk(kit, p, from, to, 3.0, 1.0);
        }
    }

    /// Food and water as two upright gauges beside the line of life, where the health answer tells
    /// of them (0 to 100).
    fn needs(&self, p: &Painter, kit: &Kit, screen: Rect) {
        for (n, of) in ["food", "water"].into_iter().enumerate() {
            let Some(left) = self.body[of].as_f64() else { continue };
            let part = (left / 100.0).clamp(0.0, 1.0) as f32;
            let x = screen.left() + 56.0 + BAR + 20.0 + n as f32 * 38.0;
            let (foot, tall) = (screen.bottom() - 66.0, 42.0);
            let colour = if part < 0.2 { BAD } else { BONE };
            m::line(p, pos2(x, foot - tall), pos2(x, foot), 1.0, m::faded(BONE, 0.8), true);
            for y in [foot - tall, foot] {
                m::line(p, pos2(x - 5.0, y), pos2(x + 5.0, y), 1.0, m::faded(BONE, 0.8), true);
            }
            if part > 0.0 {
                m::line(p, pos2(x, foot - tall * part), pos2(x, foot), 5.0, colour, true);
            }
            let words = kit.say(&format!("hud.{of}"));
            m::words(p, pos2(x, foot + 5.0), Align::Center, &words, m::LEAST, colour, Weight::Medium, true);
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
        let tall = hurt.len() as f32 * 24.0 + needed.len() as f32 * NEED_TALL + 22.0;
        // Above the number of life.
        let mut at = pos2(screen.left() + 56.0, screen.bottom() - 124.0 - tall);
        m::pool(kit, p, at + vec2(100.0, tall / 2.0), vec2(250.0, tall), 0.65);
        for b in hurt {
            let name = kit.say(&format!("health.part.{}", text_of(&b["id"])));
            m::words(p, at, Align::Min, &name, SMALL, BONE, Weight::Bold, true);
            let part = share(b) as f32;
            let from = at + vec2(82.0, 14.0);
            m::rule(p, from, 84.0, 1, 5.0, 0.8, true);
            let colour = if part < 0.4 { BAD } else { BONE };
            let end = from + vec2(84.0 * part.clamp(0.0, 1.0), -1.0);
            m::line(p, from - vec2(0.0, 1.0), end, 4.0, colour, true);
            let mut x = 176.0;
            // a bone says already why its owner limps, and the head swims for all to see
            let told = |w: &&Value| !matches!(text_of(w), "limping" | "dizzy");
            for wound in list(&b["wounds"]).iter().filter(told) {
                let on = Rect::from_min_size(at + vec2(x, 0.0), Vec2::splat(20.0));
                kit.draw_icon(p, sign(text_of(wound)), on, Color32::WHITE);
                x += 22.0;
            }
            at.y += 24.0;
        }
        for (wound, item, have) in needed {
            let key = if have >= 1.0 { "hud.wound.have" } else { "hud.wound.none" };
            let gaps = [
                ("wound", kit.say(&format!("health.wound.{wound}"))),
                ("item", kit.words.name("item", item)),
                ("n", kit.words.number(have, 0)),
            ];
            let words = kit.words.with(key, &gaps.each_ref().map(|(k, v)| (*k, v.as_str())));
            let colour = if have >= 1.0 { BONE } else { BAD };
            m::words(p, at, Align::Min, &words, SMALL, colour, Weight::Medium, true);
            at.y += NEED_TALL;
        }
        let key = play.keys.get("health").map_or("", String::as_str);
        let words = kit.words.with("hud.health", &[("key", key)]);
        m::words(p, at, Align::Min, &words, SMALL, DIM, Weight::Regular, true);
    }
}

/// What is being made by hand while no page is open: at the foot on the right, with the thing
/// under the hands and how far the whole wish is.
fn work(p: &Painter, kit: &Kit, screen: Rect, now: f64) {
    let Some(first) = kit.making.first() else { return };
    let long = 170.0;
    let from = pos2(screen.right() - 56.0 - long, screen.bottom() - 46.0);
    m::pool(kit, p, from + vec2(long * 0.4, -18.0), vec2(200.0, 70.0), 0.65);
    bag::struck(kit, p, from - vec2(34.0, 14.0), 40.0, first, now);
    let name = kit.words.name("recipe", &first.recipe);
    m::words(p, from - vec2(0.0, 32.0), Align::Min, &name, m::ITEM, BONE, Weight::Fell, true);
    m::rule(p, from, long, (first.times as usize).clamp(1, 20), 5.0, 0.8, true);
    let part = (first.done as f32 + bag::run_share(first, now)) / first.times.max(1) as f32;
    m::chalk(kit, p, from, from + vec2(long * part.min(1.0), 0.0), m::STROKE, 1.0);
    let words = match &first.waits {
        Some(bench) => kit.words.with("bag.making.waits", &[("machine", &kit.words.name("machine", bench))]),
        None => format!("{} / {}", first.done, first.times),
    };
    let at = pos2(from.x + long, from.y + 6.0);
    m::words(p, at, Align::Max, &words, m::LEAST, DIM, Weight::Medium, true);
}

/// A blow on the head: the edges of the sight go dark, the middle stays clear enough to fight on. Nothing moves here:
/// the view itself sways, unless the player has turned that off.
fn darkens(p: &Painter, screen: Rect) {
    const ROUND: u32 = 40;
    let mut mesh = egui::Mesh::default();
    let rings = [(0.35, 0), (0.75, 110), (1.6, 215)];
    for n in 0..ROUND {
        let (sin, cos) = (n as f32 / ROUND as f32 * TAU).sin_cos();
        for (far, dark) in rings {
            let at = screen.center() + vec2(cos * screen.width(), sin * screen.height()) * 0.5 * far;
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

/// Words with the keys that they name.
fn keyed(kit: &Kit, play: &Play, say: &str) -> String {
    let gaps: Vec<(String, &str)> = play.keys.iter().map(|(k, v)| (format!("k_{k}"), v.as_str())).collect();
    let gaps: Vec<(&str, &str)> = gaps.iter().map(|(a, b)| (a.as_str(), *b)).collect();
    spaced(kit.words.with(say, &gaps))
}

/// A controller has one stick where the keyboard has four keys: what stands empty leaves no holes.
fn spaced(words: String) -> String {
    words.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// The very next step, with the keys that belong to it.
fn step(kit: &Kit, play: &Play, p: &Painter, x: f32, y: &mut f32, hint: &Value) {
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
    let mut words = spaced(w.with(say, &gaps));
    if !text_of(&hint["for"]).is_empty() {
        words = w.with("hint.for", &[("for", &w.name("machine", text_of(&hint["for"]))), ("hint", &words)]);
    }
    // Why a tool is being made: what cannot be had without it.
    if !text_of(&hint["for_item"]).is_empty() {
        words = w.with("hint.for", &[("for", &w.name("item", text_of(&hint["for_item"]))), ("hint", &words)]);
    }
    *y += 3.0;
    let on = m::wrapped(p, pos2(x, *y), LEAF, &words, SMALL, BONE, Weight::Medium, true);
    *y += on.height();
    // The way there: an arrow that turns with the player, and how far it is.
    if hint["bearing"].is_number() {
        *y += 2.0;
        arrow(p, pos2(x, *y), num(&hint["bearing"]) as f32);
        let far = w.with("hint.away", &[("m", &w.number(num(&hint["m"]), 0))]);
        m::words(p, pos2(x + 27.0, *y + 2.0), Align::Min, &far, SMALL, BONE, Weight::Bold, true);
        *y += 25.0;
    }
}

/// An arrow in a square at `at`; up is straight ahead, `turn` in parts of a full turn, clockwise.
fn arrow(p: &Painter, at: Pos2, turn: f32) {
    let middle = at + Vec2::splat(11.5);
    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
    let spin = |x: f32, y: f32| middle + vec2(x * cos - y * sin, x * sin + y * cos);
    let points = [spin(0.0, -10.0), spin(7.0, 8.0), spin(0.0, 4.0), spin(-7.0, 8.0)];
    // Two halves: the tail is notched.
    for half in [[points[0], points[1], points[2]], [points[0], points[2], points[3]]] {
        p.add(egui::Shape::convex_polygon(half.to_vec(), BONE, Stroke::NONE));
    }
}

/// What is needed, one line for each: its picture, a line with a tick for each piece, the
/// chalk as far as one has them, and "3 of 10".
fn counts(kit: &Kit, p: &Painter, x: f32, y: &mut f32, of: impl Iterator<Item = (String, f64, f64)>) {
    const LONG: f32 = 200.0;
    for (icon, have, need) in of {
        // A thing without a picture of its own gets none: the sign of its kind looked like a stray.
        let pictured = kit.icon_key(&icon) == icon;
        // Then its name says what the line counts: a bare line told a new player nothing.
        if let (false, Some(item)) = (pictured, icon.strip_prefix("item.")) {
            let words = format!("{}  {}", kit.words.name("item", item), kit.words.have_of_need(have, need));
            m::words(p, pos2(x, *y + 4.0), Align::Min, &words, SMALL, BONE, Weight::Bold, true);
            *y += 28.0;
            continue;
        }
        if pictured {
            kit.draw_icon(p, &icon, Rect::from_min_size(pos2(x, *y), Vec2::splat(24.0)), Color32::WHITE);
        }
        let from = pos2(x + if pictured { 32.0 } else { 0.0 }, *y + 17.0);
        // Too many to count by eye: then only the ends.
        let parts = if need > 20.0 { 1 } else { (need as usize).max(1) };
        m::rule(p, from, LONG, parts, 5.0, 0.9, true);
        let part = (have / need.max(1.0)).clamp(0.0, 1.0) as f32;
        m::chalk(kit, p, from, from + vec2(LONG * part, 0.0), m::STROKE, 1.0);
        if need > 1.0 {
            let words = kit.words.have_of_need(have, need);
            let at = pos2(from.x + LONG + 12.0, *y + 6.0);
            m::words(p, at, Align::Min, &words, SMALL, BONE, Weight::Bold, true);
        }
        *y += 30.0;
    }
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

/// The line of what a number key takes in hand, one place for each, the held one in chalk with
/// its name above; then one line of help.
fn hands(p: &Painter, kit: &Kit, play: &Play, screen: Rect) {
    let empty = play.slots.iter().all(|(_, id)| id.is_empty());
    let n = play.slots.len();
    let long = n as f32 * SLOT;
    let from = pos2(screen.center().x - long / 2.0, screen.bottom() - HOTBAR);
    let mut foot = screen.bottom() - 22.0;
    if !empty {
        m::rule(p, from, long, n, -6.0, 0.8, true);
        foot = from.y - 74.0;
    }
    for (i, (kind, id)) in play.slots.iter().enumerate().filter(|_| !empty) {
        let x = from.x + i as f32 * SLOT;
        let held = !kind.is_empty() && play.held.0 == *kind && play.held.1 == *id;
        if !id.is_empty() {
            let side = if held { 62.0 } else { 52.0 };
            let lift = if held { 5.0 } else { 3.0 };
            let on = Rect::from_min_size(pos2(x + (SLOT - side) / 2.0, from.y - side - lift), Vec2::splat(side));
            m::lit(kit, p, &icon_of(kind, id), on, 40);
        }
        let number = ((i + 1) % 10).to_string();
        let colour = if held { BONE } else { FAINT };
        let at = pos2(x + SLOT / 2.0, from.y + 8.0);
        m::words(p, at, Align::Center, &number, m::LEAST, colour, Weight::Medium, true);
        if held {
            m::chalk(kit, p, pos2(x + 1.0, from.y), pos2(x + SLOT - 1.0, from.y), m::STROKE, 1.0);
            if !id.is_empty() {
                let what = match kind.as_str() {
                    "structure" => "structure",
                    "line" | "junction" | "vehicle" | "transport" => "transport",
                    _ => "machine",
                };
                let name = kit.words.name(what, id);
                m::pool(kit, p, pos2(x + SLOT / 2.0, from.y - 88.0), vec2(150.0, 36.0), 0.6);
                let at = pos2(x + 2.0, from.y - 100.0);
                m::words(p, at, Align::Min, &name, 22.0, BONE, Weight::Fell, true);
            }
        }
    }
    if !play.hint.is_empty() {
        let colour = if play.hint_is_bad { BAD } else { BONE };
        let galley = p.layout(play.hint.clone(), Weight::Medium.font(m::SENTENCE), colour, 900.0);
        let size = galley.size();
        let middle = screen.center().x;
        let top = foot - size.y - 30.0;
        m::pool(kit, p, pos2(middle, top + size.y / 2.0), vec2(size.x * 0.75 + 60.0, size.y + 24.0), 0.75);
        let at = pos2(middle - size.x / 2.0, top);
        m::wrapped(p, at, size.x + 1.0, &play.hint, m::SENTENCE, colour, Weight::Medium, true);
        foot = top - 8.0;
    }
    if play.taking > 0.0 {
        let from = pos2(screen.center().x - 95.0, foot - 8.0);
        m::rule(p, from, 190.0, 1, 6.0, 0.9, true);
        m::chalk(kit, p, from, from + vec2(190.0 * play.taking.min(1.0), 0.0), m::STROKE, 1.0);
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
