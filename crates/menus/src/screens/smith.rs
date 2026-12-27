//! Smithing by hand: the piece lies in the fire and is taken out when it glows right, five hammer blows fall on the beat,
//! and it is put together. It takes about six seconds, nothing is ever lost, and good work only makes the piece last
//! longer. The server judges the same numbers again, see `ff_combat::good_work`.

use crate::fine::glow;
use crate::kit::*;
use crate::look::*;
use egui::{pos2, vec2, Align2, Color32, Key, Painter, Pos2, Rect, Stroke, Ui, Vec2};
use serde_json::Value;

const BLOWS: usize = 5;
/// In seconds: how long the parts take to come together, and how long the piece is then looked at.
const JOINS: f64 = 0.8;
const SHOWN: f64 = 2.2;
/// Of a beat: a blow that comes sooner after the one before is none.
const SOONEST: f64 = 0.55;

/// The balance numbers of smithing.
pub(super) struct Pace {
    pub heat_steps: f64,
    pub heat: f64,
    pub heat_near: f64,
    pub beat: f64,
    pub near: f64,
    pub wide: f64,
    pub longer: f64,
}

impl Pace {
    pub fn read(numbers: &Value) -> Self {
        let of = |id: &str, else_: f64| numbers[id].as_f64().unwrap_or(else_).max(1.0);
        Self {
            heat_steps: of("smith_heat_steps", 150.0),
            heat: of("smith_heat_pct", 85.0),
            heat_near: of("smith_heat_near_pct", 8.0),
            beat: of("smith_beat_steps", 42.0) / 60.0,
            near: of("smith_beat_near_steps", 4.0),
            wide: of("smith_beat_wide_steps", 16.0),
            longer: of("smith_wear_pct", 1.0),
        }
    }

    fn of_heat(&self, heat: u8) -> f64 {
        (100.0 - (((f64::from(heat) - self.heat).abs() - self.heat_near).max(0.0) * 4.0)).max(0.0)
    }

    fn of_blow(&self, blow: u8) -> f64 {
        let off = ((f64::from(blow) - 128.0).abs() - self.near).clamp(0.0, self.wide);
        100.0 - (off * 100.0 / self.wide).floor()
    }

    /// From 0 to 100, as the server has it.
    pub fn good(&self, work: [u8; BLOWS + 1]) -> f64 {
        let blows = (work[1..].iter().map(|b| self.of_blow(*b)).sum::<f64>() / BLOWS as f64).floor();
        ((self.of_heat(work[0]) + 3.0 * blows) / 4.0).floor()
    }
}

/// What it looks like while it is worked on.
pub(super) struct Looks {
    pub name: String,
    pub picture: String,
    pub tint: Color32,
    /// The goods that are put to it at the end.
    pub parts: Vec<String>,
}

/// A piece on its way through fire and hammer.
#[derive(Default)]
pub(super) struct Smithing {
    /// What is being made, as the core counts it.
    pub what: u64,
    pub parts: u32,
    began: Option<f64>,
    /// The fire, then each blow, as the core takes them.
    work: Vec<u8>,
    /// Cloth: there is no fire, and the blows are stitches.
    sewn: bool,
    /// When the next beat falls.
    next: f64,
    last: f64,
    joined: Option<f64>,
    /// The last blow has been heard, and the water after it.
    rang: bool,
    hissed: bool,
}

/// What came of a moment at the anvil.
pub(super) enum Step {
    Goes,
    Sounds(&'static str),
    /// The last blow: this is the work.
    Made([u8; BLOWS + 1]),
    Over,
    Left,
}

/// The colour of hot metal, from none to white.
fn hot(heat: f32) -> Color32 {
    const STEPS: [(f32, [f32; 3]); 6] = [
        (0.0, [40.0, 20.0, 18.0]),
        (0.35, [130.0, 24.0, 12.0]),
        (0.6, [225.0, 70.0, 18.0]),
        (0.85, [255.0, 160.0, 45.0]),
        (1.0, [255.0, 232.0, 150.0]),
        (1.3, [255.0, 255.0, 245.0]),
    ];
    let n = STEPS.iter().rposition(|(at, _)| heat >= *at).unwrap_or(0).min(STEPS.len() - 2);
    let ((a, from), (b, to)) = (STEPS[n], STEPS[n + 1]);
    let part = ((heat - a) / (b - a)).clamp(0.0, 1.0);
    let [r, g, b] = std::array::from_fn(|i| (from[i] + (to[i] - from[i]) * part) as u8);
    Color32::from_rgb(r, g, b)
}

/// Always the same number between 0 and 1 for the same two.
fn chance(a: u32, b: u32) -> f32 {
    let mut n = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B);
    n ^= n >> 15;
    n = n.wrapping_mul(0xC2B2_AE35);
    (n >> 8) as f32 / (1 << 24) as f32
}

fn mixed(a: Color32, b: Color32, part: f32) -> Color32 {
    let one = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * part.clamp(0.0, 1.0)) as u8;
    Color32::from_rgb(one(a.r(), b.r()), one(a.g(), b.g()), one(a.b(), b.b()))
}

/// Light that is added to what lies under it.
fn light_of(colour: Color32) -> Color32 {
    Color32::from_rgba_premultiplied(colour.r(), colour.g(), colour.b(), 0)
}

impl Smithing {
    pub fn new(what: u64, parts: u32, sewn: bool) -> Self {
        Self { what, parts, sewn, ..Self::default() }
    }

    fn word(&self) -> &'static str {
        match (self.sewn, self.work.is_empty()) {
            (true, _) => "smith.stitch",
            (_, true) => "smith.take_out",
            _ => "smith.strike",
        }
    }

    fn heat(&self, pace: &Pace, now: f64) -> f64 {
        let began = self.began.unwrap_or(now);
        if self.sewn {
            return 0.0;
        }
        match self.work.first() {
            None => ((now - began) * 6000.0 / pace.heat_steps).min(170.0),
            // it cools under the hammer, but stays workable
            Some(heat) => f64::from(*heat) * (1.0 - 0.1 * (self.work.len() - 1) as f64),
        }
    }

    fn sound(&self) -> &'static str {
        if self.sewn {
            "armour_cloth"
        } else {
            "tool_hammer"
        }
    }

    pub fn show(&mut self, ui: &Ui, kit: &Kit, room: Rect, pace: &Pace, looks: &Looks) -> Step {
        let now = ui.input(|i| i.time);
        if self.began.is_none() && self.sewn {
            self.work.push(pace.heat as u8);
            self.next = now + 2.0 * pace.beat;
        }
        self.began.get_or_insert(now);
        ui.ctx().request_repaint();
        let mut room = room;
        let foot = cut_bottom(&mut room, 44.0);
        let mut step = Step::Goes;
        if self.joined.is_none() {
            let back = Rect::from_min_size(foot.min + vec2(0.0, 4.0), vec2(150.0, 38.0));
            if kit.button_at(ui, back, &kit.say("smith.leave"), Kind::Plain, true).clicked() {
                return Step::Left;
            }
        }
        // the whole anvil is the button, and so is the space bar
        let on_it = |at: Option<Pos2>| at.is_some_and(|at| room.contains(at));
        let pressed = ui.input(|i| {
            let key = |e: &egui::Event| {
                matches!(e, egui::Event::Key { key: Key::Space | Key::Enter, pressed: true, repeat: false, .. })
            };
            i.events.iter().any(key) || i.pointer.primary_pressed() && on_it(i.pointer.interact_pos())
        });
        kit.speak(&ui.interact(room, ui.scope_id().with("anvil"), egui::Sense::hover()), &kit.say(self.word()), true);
        match (self.work.len(), self.joined) {
            (_, Some(joined)) => {
                if !self.rang {
                    self.rang = true;
                    step = Step::Sounds(self.sound());
                } else if !self.hissed && !self.sewn && now - joined > JOINS {
                    self.hissed = true;
                    step = Step::Sounds("steam");
                }
                if now - joined > SHOWN || pressed && now - joined > JOINS + 0.3 {
                    return Step::Over;
                }
            }
            (0, _) if pressed => {
                self.work.push(self.heat(pace, now) as u8);
                self.next = now + 1.5 * pace.beat;
                step = Step::Sounds("clunk");
            }
            (0, _) => {}
            _ => {
                // nobody strikes: the next beat comes, and nothing is lost
                while now > self.next + 0.45 * pace.beat {
                    self.next += pace.beat;
                }
                if pressed && now > self.next - (1.0 - SOONEST) * pace.beat {
                    let off = ((now - self.next) * 60.0).round();
                    self.work.push((128.0 + off).clamp(0.0, 255.0) as u8);
                    // whoever keeps the beat finds the next one where it belongs
                    self.next = if off.abs() <= pace.wide { self.next } else { now } + pace.beat;
                    self.last = now;
                    step = Step::Sounds(self.sound());
                    if let Ok(work) = <[u8; BLOWS + 1]>::try_from(self.work.as_slice()) {
                        self.joined = Some(now);
                        step = Step::Made(work);
                    }
                }
            }
        }
        self.paint(ui.painter(), kit, room, pace, looks, now);
        step
    }

    fn paint(&self, p: &Painter, kit: &Kit, room: Rect, pace: &Pace, looks: &Looks, now: f64) {
        let p = &p.with_clip_rect(room);
        let heat = self.heat(pace, now) as f32 / 100.0;
        let since = (now - self.last) as f32;
        let struck = self.work.len() > 1;
        let kick = if struck && since < 0.18 { (1.0 - since / 0.18) * 7.0 } else { 0.0 };
        let middle = room.center() + vec2(0.0, 6.0 + kick);
        let joined = self.joined.map(|at| (now - at) as f32);
        // it is quenched when it is whole
        let glows = joined.map_or(1.0, |t| (1.0 - (t - JOINS as f32) / 0.5).clamp(0.0, 1.0));
        let light = heat.min(1.2) * glows;
        glow(p, middle, vec2(420.0, 300.0), light_of(hot(heat)).gamma_multiply(0.05 + 0.25 * light));
        if self.work.is_empty() {
            self.flames(p, middle + vec2(0.0, 110.0), now as f32);
        }
        let on = Rect::from_center_size(middle, Vec2::splat(210.0));
        glow(p, middle, vec2(150.0, 150.0), light_of(hot(heat)).gamma_multiply(0.45 * light));
        kit.draw_icon(p, &looks.picture, on, mixed(looks.tint, hot(heat), (light * 0.7).min(0.8)));
        // the picture laid over itself as light, so that dark wood and steel glow too
        for _ in 0..3 {
            let shine = light_of(hot(heat)).gamma_multiply((light * light).min(1.0));
            kit.draw_icon(p, &looks.picture, on, shine);
        }
        let top = pos2(room.center().x, room.top() + 18.0);
        let under = pos2(room.center().x, room.bottom() - 22.0);
        if let Some(t) = joined {
            self.join(p, kit, middle, looks, t);
            if t > JOINS as f32 {
                let good = <[u8; BLOWS + 1]>::try_from(self.work.as_slice()).map_or(0.0, |work| pace.good(work));
                let word = match good as u32 {
                    90.. => "masterly",
                    70..=89 => "fine",
                    40..=69 => "sound",
                    _ => "rough",
                };
                kit.write(p, top, Align2::CENTER_TOP, &looks.name, TITLE, HEAD, Weight::Title);
                let more = kit.words.number((good * pace.longer / 100.0).floor(), 0);
                let told = kit.say(&format!("smith.{word}"));
                let ink = if good >= 70.0 { GOLD } else { TEXT };
                kit.write(p, under - vec2(0.0, 24.0), Align2::CENTER_BOTTOM, &told, BIG, ink, Weight::Bold);
                let longer = kit.words.with("smith.longer", &[("n", &more)]);
                kit.write(p, under, Align2::CENTER_BOTTOM, &longer, BODY, SOFT, Weight::Medium);
            }
            return;
        }
        kit.write(p, top, Align2::CENTER_TOP, &kit.say(self.word()), BIG, HEAD, Weight::Bold);
        kit.write(p, under, Align2::CENTER_BOTTOM, &kit.say("smith.keys"), SMALL, SOFT, Weight::Medium);
        if !self.sewn {
            self.gauge(p, room, pace, heat);
        }
        if self.work.is_empty() {
            return;
        }
        // The ring closes on the piece: on the beat it lies on the still one.
        let left = ((self.next - now) / pace.beat) as f32;
        let near = (self.next - now).abs() * 60.0 <= pace.near;
        let still = 124.0;
        p.circle_stroke(middle, still, Stroke::new(3.0, if near { GOOD } else { HEAD.gamma_multiply(0.7) }));
        if (-0.45..=1.0).contains(&left) {
            let faint = 1.0 - left.abs().min(1.0) * 0.6;
            p.circle_stroke(middle, still + left * 80.0, Stroke::new(5.0, GOLD.gamma_multiply(faint)));
        }
        for n in 0..BLOWS {
            let at = pos2(room.left() + 72.0, room.center().y + (n as f32 - 2.0) * 40.0);
            p.circle(at, 11.0, COAL, Stroke::new(1.5, SOFT));
            if let Some(blow) = self.work.get(n + 1) {
                p.circle_filled(at, 8.5, ink_of(pace.of_blow(*blow)));
            }
        }
        if struck {
            if !self.sewn {
                self.sparks(p, middle, since, pace);
            }
            if since < 0.6 {
                let blow = self.work[self.work.len() - 1];
                let word = match (pace.of_blow(blow) as u32, blow < 128) {
                    (100.., _) => "perfect",
                    (50.., _) => "good",
                    (_, true) => "early",
                    _ => "late",
                };
                let at = middle - vec2(0.0, 150.0 + 40.0 * since);
                let ink = ink_of(pace.of_blow(blow)).gamma_multiply(1.0 - since / 0.6);
                kit.write(p, at, Align2::CENTER_BOTTOM, &kit.say(&format!("smith.{word}")), BIG, ink, Weight::Bold);
            }
        }
    }

    /// How hot it is, beside where it has to be.
    fn gauge(&self, p: &Painter, room: Rect, pace: &Pace, heat: f32) {
        let on = Rect::from_min_max(
            pos2(room.right() - 86.0, room.top() + 60.0),
            pos2(room.right() - 58.0, room.bottom() - 60.0),
        );
        const TOP: f32 = 1.3;
        let at = |heat: f32| on.bottom() - on.height() * (heat / TOP).clamp(0.0, 1.0);
        for n in 0..40 {
            let (a, b) = (n as f32 / 40.0 * TOP, (n + 1) as f32 / 40.0 * TOP);
            let bar = Rect::from_min_max(pos2(on.left(), at(b)), pos2(on.right(), at(a) + 0.5));
            p.rect_filled(bar, 0.0, hot(a).gamma_multiply(if a <= heat { 1.0 } else { 0.35 }));
        }
        let (low, high) = ((pace.heat - pace.heat_near) as f32 / 100.0, (pace.heat + pace.heat_near) as f32 / 100.0);
        let best = Rect::from_min_max(pos2(on.left() - 6.0, at(high)), pos2(on.right() + 6.0, at(low)));
        p.rect_stroke(best, 3.0, Stroke::new(3.0, GOOD), egui::StrokeKind::Outside);
        let y = at(heat);
        let tip = [pos2(on.left() - 10.0, y), pos2(on.left() - 24.0, y - 8.0), pos2(on.left() - 24.0, y + 8.0)];
        p.add(egui::Shape::convex_polygon(tip.to_vec(), TEXT, Stroke::NONE));
    }

    fn flames(&self, p: &Painter, foot: Pos2, now: f32) {
        for n in 0..90u32 {
            let lives = 0.7 + 0.6 * chance(n, 1);
            let turn = now / lives + chance(n, 2);
            let (age, round) = (turn.fract(), turn as u32);
            let side = (chance(n, round) - 0.5) * 300.0 * (1.0 - 0.6 * age);
            let sway = (now * 5.0 + n as f32).sin() * 8.0 * age;
            let at = foot + vec2(side + sway, -age * (110.0 + 120.0 * chance(round, n)));
            let size = 34.0 * (1.0 - age) + 3.0;
            glow(p, at, vec2(size, size * 1.7), light_of(hot(1.0 - age * 0.6)).gamma_multiply(0.42 * (1.0 - age)));
        }
    }

    /// The better the blow, the more fly.
    fn sparks(&self, p: &Painter, from: Pos2, since: f32, pace: &Pace) {
        const LIVES: f32 = 0.5;
        if since > LIVES {
            return;
        }
        let round = self.work.len() as u32;
        let good = self.work.last().map_or(0.0, |b| pace.of_blow(*b)) as u32;
        glow(p, from, Vec2::splat(190.0), HEAD.gamma_multiply(0.6 * (1.0 - since / 0.15).max(0.0)));
        for n in 0..14 + good * 40 / 100 {
            let way = Vec2::angled(-std::f32::consts::PI * (0.02 + 0.96 * chance(n, round)));
            let fast = 220.0 + 520.0 * chance(round, n);
            let at = |t: f32| from + way * fast * t * (1.0 - 0.6 * t) + vec2(0.0, 520.0 * t * t);
            let ink = hot(1.2 - since * 1.2).gamma_multiply(1.0 - since / LIVES);
            p.line_segment([at((since - 0.035).max(0.0)), at(since)], Stroke::new(2.2, ink));
        }
    }

    /// The other parts come from both sides, and it is whole with a flash.
    fn join(&self, p: &Painter, kit: &Kit, middle: Pos2, looks: &Looks, t: f32) {
        let part = (t / JOINS as f32).min(1.0);
        let still = 1.0 - part * part * part;
        for (n, item) in looks.parts.iter().enumerate().filter(|_| part < 1.0) {
            let side = if n % 2 == 0 { -1.0 } else { 1.0 };
            let at = middle + vec2(side * 330.0 * still, (n / 2) as f32 * 60.0 * still);
            let on = Rect::from_center_size(at, Vec2::splat(40.0 + 50.0 * still));
            kit.draw_icon(p, &format!("item.{item}"), on, Color32::WHITE);
        }
        let after = t - JOINS as f32;
        if (0.0..0.35).contains(&after) {
            glow(p, middle, Vec2::splat(260.0), HEAD.gamma_multiply(0.8 * (1.0 - after / 0.35)));
        }
        if after > 0.0 && !self.sewn {
            for n in 0..18u32 {
                let age = after / (0.8 + 0.8 * chance(n, 5));
                if age < 1.0 {
                    let at = middle + vec2((chance(n, 6) - 0.5) * 220.0, 30.0 - 170.0 * age);
                    let size = 24.0 + 50.0 * age;
                    glow(p, at, Vec2::splat(size), TEXT.gamma_multiply(0.16 * (1.0 - age)));
                }
            }
        }
    }
}

fn ink_of(good: f64) -> Color32 {
    match good as u32 {
        100.. => GOLD,
        50.. => GOOD,
        _ => BAD,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same as `good_work_is_judged` of `ff-combat`: what the smith is told is what the server counts.
    #[test]
    fn the_smith_is_told_what_the_server_counts() {
        let pace = Pace::read(&serde_json::json!({}));
        let all = [
            ([85, 128, 128, 128, 128, 128], 100),
            ([0, 0, 255, 0, 255, 0], 0),
            ([70, 128, 134, 120, 128, 140], 79),
            ([120, 118, 138, 128, 128, 128], 63),
            ([85, 0, 0, 0, 0, 0], 25),
        ];
        for (work, good) in all {
            assert_eq!(pace.good(work) as u32, good, "{work:?}");
        }
    }
}
