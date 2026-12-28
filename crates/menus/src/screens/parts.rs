//! Fitting components into a piece, docs/plan/GEAR.md. On the left its sockets and the own pieces of its kind, in the
//! middle what fits the open one, on the right what would come of it all beside what is on now. Choosing costs nothing;
//! only making pays.

use super::smith::{Looks, Pace, Smithing, Step};
use crate::kit::*;
use crate::look::*;
use crate::{Door, Next, Want};
use egui::{pos2, vec2, Align2, Color32, Rect, Ui};
use serde_json::{json, Value};

pub(super) struct Fitting {
    item: String,
    base: u32,
    /// Cloth is stitched, not forged.
    sewn: bool,
    /// What is on the anvil, taken along from the workshop.
    looks: (String, String, Color32),
    /// A number for each socket of the pattern, 0 for none.
    parts: [u16; 10],
    /// The own piece that is looked at, 0: a new one.
    piece: u64,
    open: usize,
    /// What the core said last.
    told: Value,
    smith: Option<(Smithing, Looks)>,
    changed: bool,
}

impl Fitting {
    pub fn new(item: String, base: u32, sewn: bool, name: String, picture: String, tint: Color32) -> Self {
        let looks = (name, picture, tint);
        let (parts, told) = ([0; 10], Value::Null);
        Self { item, base, sewn, looks, parts, piece: 0, open: 0, told, smith: None, changed: true }
    }

    /// Of a tool that is put together from parts: what is set into one that somebody owns, or into a new one.
    pub fn of(item: String, base: u32, piece: u64, name: String, picture: String) -> Self {
        Self { piece, ..Self::new(item, base, false, name, picture, Color32::WHITE) }
    }

    pub fn refresh(&mut self, door: &dyn Door) {
        let ask =
            json!({"ask": "parts", "item": self.item, "base": self.base, "parts": self.parts, "piece": self.piece});
        self.told = door.ask(&ask);
        self.changed = false;
    }

    /// The core has to be asked again.
    pub fn changed(&self) -> bool {
        self.changed
    }

    /// The sockets that differ from those of the own piece that is looked at.
    fn differing(&self) -> Vec<usize> {
        let piece = list(&self.told["own"]).iter().find(|p| p["tag"] == self.piece);
        let Some(piece) = piece else { return vec![] };
        (0..self.parts.len()).filter(|n| piece["parts"][n].as_u64() != Some(self.parts[*n].into())).collect()
    }

    /// The second value: back to the workshop.
    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, mut room: Rect, numbers: &Value) -> (Next, bool) {
        if let Some((smithing, looks)) = &mut self.smith {
            let next = match smithing.show(ui, kit, room, &Pace::read(numbers), looks) {
                Step::Goes => Next::Stay,
                Step::Sounds(sound) => Next::Want(Want::Sound(sound)),
                Step::Made(work) => Next::Wishes(vec![
                    json!({"do": "parts_make", "item": self.item, "base": self.base, "parts": self.parts, "work": work}),
                ]),
                Step::Over => {
                    (self.smith, self.changed) = (None, true);
                    Next::Stay
                }
                Step::Left => {
                    self.smith = None;
                    Next::Stay
                }
            };
            return (next, false);
        }
        let whole = room.width();
        let left = cut_left(&mut room, whole * 0.23);
        let right = cut_right(&mut room, whole * 0.3);
        room.max.x -= 14.0;
        self.sockets(ui, kit, left);
        self.choices(ui, kit, room);
        self.outcome(ui, kit, right)
    }

    fn part_name(&self, kit: &Kit, socket: &Value, number: u16) -> String {
        let part = list(&socket["choices"]).iter().find(|c| c["number"] == number);
        part.map_or_else(|| kit.say("gear.parts.empty"), |c| kit.words.name("component", text_of(&c["name"])))
    }

    fn sockets(&mut self, ui: &mut Ui, kit: &Kit, mut room: Rect) {
        let own = list(&self.told["own"]).to_vec();
        let mine = (own.len().min(3) as f32) * 34.0;
        let foot = cut_bottom(&mut room, mine + 28.0);
        let sockets = list(&self.told["sockets"]).to_vec();
        self.open = self.open.min(sockets.len().saturating_sub(1));
        let tall = ((room.height() + 6.0) / sockets.len().max(1) as f32 - 6.0).min(52.0);
        for (i, socket) in sockets.iter().enumerate() {
            let on = Rect::from_min_size(room.min + vec2(0.0, i as f32 * (tall + 6.0)), vec2(room.width(), tall));
            let at = num(&socket["at"]) as usize;
            let name = kit.say(&format!("gear.socket.{}", text_of(&socket["id"])));
            let kind = if self.open == i { Card::Chosen } else { Card::Plain };
            if kit.card(ui, on, ui.scope_id().with(("socket", i)), &name, kind).clicked() {
                self.open = i;
            }
            let p = ui.painter();
            let inner = on.shrink2(vec2(10.0, 4.0));
            kit.write_in(p, inner.min, inner.width(), &name, SMALL, SOFT, Weight::Medium);
            let locked = !text_of(&socket["locked"]).is_empty();
            let words =
                if locked { kit.say("gear.parts.locked_skill") } else { self.part_name(kit, socket, self.parts[at]) };
            let ink = if locked || self.parts[at] == 0 { SOFT } else { TEXT };
            let foot = pos2(inner.left(), inner.bottom() - 19.0);
            kit.write_in(p, foot, inner.width(), &words, BODY, ink, Weight::Bold);
        }
        let mut foot = foot;
        let head = cut_top(&mut foot, 18.0);
        let p = ui.painter().clone();
        let words = kit.say(if own.is_empty() { "gear.parts.none_own" } else { "gear.parts.own" });
        kit.write_in(&p, head.min, head.width(), &words, SMALL, SOFT, Weight::Medium);
        foot.min.y -= 8.0;
        scrolled(ui, foot, "own pieces", |ui| {
            for piece in &own {
                let (on, _) = ui.allocate_exact_size(vec2(foot.width() - 8.0, 30.0), egui::Sense::hover());
                let tag = piece["tag"].as_u64().unwrap_or(0);
                let fitted = list(&piece["parts"]).iter().filter(|n| num(n) > 0.0).count();
                let key = if piece["on"] == true { "gear.parts.piece_on" } else { "gear.parts.piece" };
                let gaps = [("n", &*fitted.to_string()), ("left", &*num(&piece["left"]).to_string())];
                let words = kit.words.with(key, &gaps);
                let kind = if self.piece == tag { Card::Chosen } else { Card::Plain };
                if kit.card(ui, on, ui.scope_id().with(("piece", tag)), &words, kind).clicked() {
                    // a second press lets go of it: back to making a new one
                    self.piece = if self.piece == tag { 0 } else { tag };
                    let parts = if self.piece == 0 { &Value::Null } else { &piece["parts"] };
                    self.parts = std::array::from_fn(|n| parts[n].as_u64().unwrap_or(0) as u16);
                    self.changed = true;
                }
                kit.write_in(
                    ui.painter(),
                    on.min + vec2(8.0, 6.0),
                    on.width() - 16.0,
                    &words,
                    SMALL,
                    TEXT,
                    Weight::Bold,
                );
            }
        });
    }

    fn choices(&mut self, ui: &mut Ui, kit: &Kit, room: Rect) {
        let sockets = list(&self.told["sockets"]);
        let Some(socket) = sockets.get(self.open).cloned() else { return };
        let at = num(&socket["at"]) as usize;
        let shut = !text_of(&socket["locked"]).is_empty();
        let mut pressed = None;
        scrolled(ui, room, "components", |ui| {
            let wide = room.width() - 12.0;
            let empty = json!({"number": 0});
            for part in std::iter::once(&empty).chain(list(&socket["choices"])) {
                let number = num(&part["number"]) as u16;
                let locked = text_of(&part["locked"]);
                let lines = lines(kit, part);
                let tall = 30.0
                    + lines
                        .iter()
                        .map(|(words, ink)| {
                            ui.painter().layout(words.clone(), Weight::Medium.font(SMALL), *ink, wide - 20.0).size().y
                        })
                        .sum::<f32>();
                let (on, _) = ui.allocate_exact_size(vec2(wide, tall), egui::Sense::hover());
                if !ui.is_rect_visible(on) {
                    continue;
                }
                let name = self.part_name(kit, &socket, number);
                let off = shut || !locked.is_empty();
                let kind = match () {
                    () if off => Card::Off,
                    () if self.parts[at] == number => Card::Chosen,
                    () => Card::Plain,
                };
                if kit.card(ui, on, ui.scope_id().with(("part", at, number)), &name, kind).clicked() {
                    pressed = Some(number);
                }
                let p = ui.painter();
                let ink = if off { SOFT } else { TEXT };
                kit.write_in(p, on.min + vec2(10.0, 5.0), wide - 20.0, &name, BODY, ink, Weight::Bold);
                if !locked.is_empty() {
                    let words = kit.say(&format!("gear.parts.locked_{locked}"));
                    kit.write(
                        p,
                        on.right_top() + vec2(-10.0, 7.0),
                        Align2::RIGHT_TOP,
                        &words,
                        SMALL,
                        SOFT,
                        Weight::Medium,
                    );
                }
                let mut y = on.top() + 26.0;
                for (words, ink) in lines {
                    let galley = p.layout(words, Weight::Medium.font(SMALL), ink, wide - 20.0);
                    let tall = galley.size().y;
                    p.galley(pos2(on.left() + 10.0, y), galley, ink);
                    y += tall;
                }
            }
        });
        if let Some(number) = pressed {
            self.parts[at] = number;
            self.changed = true;
        }
    }

    fn outcome(&mut self, ui: &mut Ui, kit: &Kit, place: Rect) -> (Next, bool) {
        let mut room = kit.hollow(ui.painter(), place);
        let out = self.told["out"].clone();
        let foot = cut_bottom(&mut room, 38.0);
        let cost = list(&self.told["cost"]);
        let short = self.told["short"] == true;
        // where something is missing, only that is named
        let all = cost
            .iter()
            .filter(|c| !short || num(&c["have"]) < num(&c["need"]))
            .map(|c| format!("{} {}", num(&c["need"]), kit.words.name("item", text_of(&c["item"]))));
        let all = all.collect::<Vec<_>>().join(", ");
        let p = ui.painter().clone();
        let words = if all.is_empty() {
            String::new()
        } else {
            kit.words.with(if short { "gear.make.short" } else { "gear.make.all" }, &[("cost", &all)])
        };
        let ink = if short { BAD } else { SOFT };
        let words = p.layout(words, Weight::Medium.font(SMALL), ink, room.width());
        let line = cut_bottom(&mut room, words.size().y);
        p.galley(line.min, words, ink);
        // the own piece that is looked at can be put on or off
        let own = list(&self.told["own"]).iter().find(|p| p["tag"] == self.piece).cloned();
        let mut next = Next::Stay;
        if let Some(piece) = &own {
            let line = cut_bottom(&mut room, 34.0);
            let on = piece["on"] == true;
            let words = kit.say(if on { "gear.parts.take_off" } else { "gear.parts.put_on" });
            if kit.button_at(ui, line, &words, Kind::Plain, true).clicked() {
                next = Next::Wishes(vec![json!({"do": "parts_wear", "piece": self.piece, "on": !on})]);
            }
        }
        let (back, main) = (foot.with_max_x(foot.left() + foot.width() * 0.34), foot);
        let back_pressed = kit.button_at(ui, back, &kit.say("gear.make.back"), Kind::Plain, true).clicked();
        let main = main.with_min_x(back.right() + 8.0);
        if own.is_some() {
            let differing = self.differing();
            let can = self.told["recast"] == true && differing.len() == 1 && !short;
            if kit.button_at(ui, main, &kit.say("gear.parts.recast"), Kind::Main, can).clicked() {
                let at = differing[0];
                let wish = json!({"do": "parts_swap", "piece": self.piece, "socket": at, "part": self.parts[at]});
                next = Next::Wishes(vec![wish]);
                self.changed = true;
            }
        } else if kit.button_at(ui, main, &kit.say("gear.make.now"), Kind::Main, !short && !out.is_null()).clicked() {
            let parts = cost.iter().map(|c| text_of(&c["item"]).to_owned()).collect();
            let (name, picture, tint) = self.looks.clone();
            let smithing = Smithing::new(0, self.base, self.sewn);
            self.smith = Some((smithing, Looks { name, picture, tint, parts }));
        }
        room.max.y -= 8.0;
        scrolled(ui, room, "outcome", |ui| told(ui, kit, &out, room.width() - 12.0));
        (next, back_pressed)
    }
}

/// What a component gives and takes, line by line.
fn lines(kit: &Kit, part: &Value) -> Vec<(String, Color32)> {
    let mut lines = vec![];
    let traits = traits(kit, &part["traits"]);
    if !traits.is_empty() {
        lines.push((traits, SOFT));
    }
    let numbers = |good: bool| {
        let all = list(&part["stats"]).iter().filter(|s| (s["good"] == true) == good);
        all.map(|s| percent(kit, text_of(&s["stat"]), num(&s["n"]))).collect::<Vec<_>>()
    };
    let mut good = numbers(true);
    let mut bad = numbers(false);
    for act in list(&part["acts"]) {
        if act["good"] == true { &mut good } else { &mut bad }.push(deed(kit, act));
    }
    for when in list(&part["whiles"]) {
        let words = percent(kit, text_of(&when["stat"]), num(&when["n"]));
        let so = kit.say(&format!("gear.while.{}", text_of(&when["while"])));
        if when["good"] == true { &mut good } else { &mut bad }.push(format!("{so}: {words}"));
    }
    for (words, ink) in [(good, GOOD), (bad, BAD)] {
        if !words.is_empty() {
            lines.push((words.join(", "), ink));
        }
    }
    let cost = list(&part["cost"]).iter();
    let cost = cost.map(|c| format!("{} {}", num(&c["need"]), kit.words.name("item", text_of(&c["item"]))));
    let cost = cost.collect::<Vec<_>>().join(", ");
    if !cost.is_empty() {
        lines.push((cost, SOFT));
    }
    lines
}

/// "Hard 2, Brittle 1"
fn traits(kit: &Kit, all: &Value) -> String {
    let one = |t: &Value| format!("{} {}", kit.say(&format!("gear.trait.{}", text_of(&t[0]))), num(&t[1]));
    list(all).iter().map(one).collect::<Vec<_>>().join(", ")
}

fn percent(kit: &Kit, stat: &str, n: f64) -> String {
    let sign = if n > 0.0 { "+" } else { "" };
    format!("{} {sign}{n}%", kit.say(&format!("gear.stat.{stat}")))
}

fn deed(kit: &Kit, act: &Value) -> String {
    let (n, s) = (num(&act["amount"]).to_string(), num(&act["seconds"]).to_string());
    let does = kit.words.with(&format!("gear.does.{}", text_of(&act["does"])), &[("n", &n), ("s", &s)]);
    let when = kit.say(&format!("gear.when.{}", text_of(&act["when"])));
    match num(&act["rest"]) as u64 {
        0 => format!("{when}: {does}"),
        rest => kit.words.with("gear.parts.rests", &[("what", &format!("{when}: {does}")), ("s", &rest.to_string())]),
    }
}

/// What would come of it: traits, what they set off, and every number beside what it is now.
fn told(ui: &mut Ui, kit: &Kit, out: &Value, wide: f32) {
    let line = |ui: &mut Ui, words: String, size: f32, ink: Color32, weight: Weight| {
        let galley = ui.painter().layout(words, weight.font(size), ink, wide);
        let (on, _) = ui.allocate_exact_size(vec2(wide, galley.size().y), egui::Sense::hover());
        kit.speak(
            &ui.interact(on, ui.scope_id().with(("told", on.top() as i32)), egui::Sense::hover()),
            galley.text(),
            false,
        );
        ui.painter().galley(on.min, galley, ink);
    };
    let head = |ui: &mut Ui, key: &str| line(ui, kit.say(key), 16.0, HEAD, Weight::Bold);
    head(ui, "gear.parts.traits");
    let all = traits(kit, &out["traits"]);
    let none = kit.say("gear.parts.nothing");
    line(ui, if all.is_empty() { none.clone() } else { all }, BODY, TEXT, Weight::Medium);
    let lacks = list(&out["lacks"]).iter().map(|t| kit.say(&format!("gear.trait.{}", text_of(t))));
    let lacks = lacks.collect::<Vec<_>>().join(", ");
    if !lacks.is_empty() {
        line(ui, kit.words.with("gear.parts.lacks", &[("traits", &lacks)]), SMALL, CALM, Weight::Medium);
    }
    head(ui, "gear.parts.reactions");
    for r in list(&out["reactions"]) {
        let id = text_of(&r["name"]);
        let (mut name, about) = if id.is_empty() {
            (kit.say("gear.parts.unknown"), String::new())
        } else {
            (kit.words.name("reaction", id), kit.words.text("reaction", id, "description").to_owned())
        };
        if r["worn"] == true {
            name = kit.words.with("gear.parts.set", &[("name", &name)]);
        }
        line(ui, name, BODY, if id.is_empty() { CALM } else { GOLD }, Weight::Bold);
        if !about.is_empty() {
            line(ui, about, SMALL, SOFT, Weight::Regular);
        }
    }
    if list(&out["reactions"]).is_empty() {
        line(ui, none, BODY, SOFT, Weight::Medium);
    }
    head(ui, "gear.parts.numbers");
    for act in list(&out["acts"]) {
        line(ui, deed(kit, act), SMALL, if act["good"] == true { GOOD } else { BAD }, Weight::Medium);
    }
    for s in list(&out["stats"]) {
        let n = num(&s["n"]);
        let mut words = percent(kit, text_of(&s["stat"]), n);
        let was = num(&s["was"]);
        if was != n {
            let better = num(&s["better"]) > 0.0;
            let key = if better { "gear.parts.better" } else { "gear.parts.worse" };
            let was = format!("{}{was}%", if was > 0.0 { "+" } else { "" });
            words = kit.words.with(key, &[("what", &words), ("was", &was)]);
        }
        let ink = match () {
            () if n == 0.0 => SOFT,
            () if s["good"] == true => GOOD,
            () => BAD,
        };
        line(ui, words, SMALL, ink, Weight::Medium);
    }
}
