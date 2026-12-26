//! Before the game: a great machine standing still, the name large at the left, a few words under it
//! with one stroke of chalk beside the chosen one, and next to them the worlds the player knows, a
//! new one, or the invitation of a friend.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::measured;
use crate::screens::link;
use crate::{Door, Next, Screen, Want};
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};
use serde_json::{json, Value};

/// The longest name that can be typed, in letters.
const LONGEST: usize = 24;
/// An invitation is about 100 letters; a whole message of a friend may come along.
const LONGEST_MESSAGE: usize = 2000;
/// Where the words and the page beside them start.
const WORDS: f32 = 72.0;
const BESIDE: f32 = 420.0;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    None,
    Worlds,
    /// What can be done with the chosen world of our own.
    Manage,
    /// The moments that the chosen world can go back to.
    Older,
    Begin,
    Join,
}

#[derive(Default)]
pub struct Start {
    about: Value,
    link: Value,
    page: Page,
    chosen: u64,
    /// The world that the player was asked about before it is forgotten.
    sure: u64,
    /// When they were asked.
    asked: f64,
    /// Asked for when the page opens: the door reads files for it.
    older: Option<Value>,
    /// The step that is chosen there.
    moment: u64,
    /// The new name of the chosen world.
    renamed: String,
    /// The player's own name, once it came from the door.
    name: Option<String>,
    world: String,
    friends: bool,
    far: bool,
    open: bool,
    invitation: String,
    /// What the invitation says, and for which text.
    read: (String, Value),
}

impl Start {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.about = door.ask(&json!({"ask": "start"}));
        self.link = door.ask(&json!({"ask": "link"}));
        if self.name.is_none() {
            self.name = Some(text_of(&self.about["name"]).to_owned());
        }
        if self.page != Page::Older {
            self.older = None;
        } else if self.older.is_none() {
            self.older = Some(door.ask(&json!({"ask": "older", "world": self.chosen})));
        }
        if self.read.0 != self.invitation {
            let read = door.ask(&json!({"ask": "invitation", "text": self.invitation}));
            self.read = (self.invitation.clone(), read);
        }
        let worlds = list(&self.about["worlds"]);
        if !worlds.iter().any(|w| w["id"] == self.chosen) {
            self.sure = 0;
            self.chosen = worlds.first().and_then(|w| w["id"].as_u64()).unwrap_or(0);
        }
    }

    /// Text from the clipboard. False: this screen has no use for it.
    pub fn paste(&mut self, text: &str) -> bool {
        let ours = self.page == Page::Join;
        if ours {
            self.invitation = text.trim().chars().take(LONGEST_MESSAGE).collect();
        }
        ours
    }

    /// Escape goes back to the words alone.
    pub fn back(&mut self) {
        self.page = Page::None;
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let screen = ui.ctx().content_rect();
        let busy = matches!(text_of(&self.link["state"]), "connecting" | "ended");
        backdrop(ui, kit, screen, busy || self.page != Page::None);
        let mut next = self.words(ui, kit, screen, !busy);
        let left = screen.left() + BESIDE.min(screen.width() * 0.36);
        let right = (screen.right() - 48.0).min(left + 620.0);
        let place = Rect::from_min_max(pos2(left, screen.top() + 66.0), pos2(right, screen.bottom() - 40.0));
        if busy {
            let high = if self.link["state"] == "connecting" {
                400.0
            } else if yes(&self.link["mend"]) {
                380.0
            } else {
                330.0
            };
            let tall = Rect::from_center_size(place.center(), vec2(place.width(), high));
            return link::page(ui, kit, tall, &self.link, false).unwrap_or(next);
        }
        if self.page == Page::None {
            return next;
        }
        let tall = match self.page {
            Page::Worlds => 196.0 + 72.0 * list(&self.about["worlds"]).len() as f32,
            Page::Manage => 440.0,
            Page::Older => 240.0 + 54.0 * list(self.older.as_ref().unwrap_or(&Value::Null)).len().max(1) as f32,
            Page::Begin => 516.0,
            _ => 482.0,
        };
        // From the height of the title down.
        let place = Rect::from_min_size(place.min, vec2(place.width(), tall.min(place.height())));
        let room = place.shrink2(vec2(34.0, 26.0));
        let acted = match self.page {
            Page::None => Next::Stay,
            Page::Worlds => self.worlds(ui, kit, room),
            Page::Manage => self.manage(ui, kit, room),
            Page::Older => self.older(ui, kit, room),
            Page::Begin => self.begin(ui, kit, room),
            Page::Join => self.join(ui, kit, room),
        };
        if acted != Next::Stay {
            next = acted;
        }
        next
    }

    /// The name and the choices at the left.
    fn words(&mut self, ui: &mut Ui, kit: &Kit, screen: Rect, on: bool) -> Next {
        let p = ui.painter().clone();
        let left = screen.left() + WORDS;
        let last = list(&self.about["worlds"]).iter().find(|w| w["days"].is_number() && w["deleted"].is_null());
        let mut items: Vec<(&str, Option<Page>)> = vec![
            ("worlds", Some(Page::Worlds)),
            ("begin", Some(Page::Begin)),
            ("join", Some(Page::Join)),
            ("settings", None),
            ("leave", None),
        ];
        if last.is_some() {
            items.insert(0, ("play_on", None));
        }
        let title = pos2(left, screen.top() + 88.0);
        let wide = BESIDE.min(screen.width() * 0.36) - WORDS - 24.0;
        measured::fitted(&p, title, wide, &kit.say("start.title"), measured::THING, measured::BONE, Weight::Fell);
        // Those two are reached from the worlds.
        let shown = if matches!(self.page, Page::Manage | Page::Older) { Page::Worlds } else { self.page };
        let mut next = Next::Stay;
        let mut y = screen.top() + 236.0;
        let mut aim = None;
        let mut near_one = None;
        for (i, (id, page)) in items.iter().enumerate() {
            let words = kit.say(&format!("start.{id}"));
            let long =
                p.layout_no_wrap(words.clone(), Weight::Fell.font(measured::NAME), Color32::PLACEHOLDER).size().x;
            let place = Rect::from_min_size(pos2(left - 8.0, y - 6.0), vec2(long.max(150.0) + 20.0, 44.0));
            let sense = if on { Sense::click() } else { Sense::hover() };
            let r = ui.interact(place, ui.scope_id().with(*id), sense);
            kit.speak(&r, &words, on);
            let near = on && (r.hovered() || r.has_focus());
            if on && r.clicked() {
                match (page, *id) {
                    (Some(page), _) => {
                        self.page = *page;
                        self.sure = 0;
                    }
                    (_, "settings") => next = Next::Open(Screen::Settings),
                    (_, "leave") => next = Next::Want(Want::Leave),
                    _ => next = Next::Wish(json!({"do": "play_world", "world": last.map(|w| &w["id"])})),
                }
            }
            let here = page.is_some_and(|page| page == shown);
            if here || i == 0 && aim.is_none() {
                aim = Some((y, place.height()));
            }
            if near {
                near_one = Some((y, place.height()));
            }
            let colour = match (on, here || near) {
                (false, _) => measured::OFF,
                (_, true) => measured::BONE,
                _ => measured::DIM,
            };
            measured::words(&p, pos2(left, y), egui::Align::Min, &words, measured::NAME, colour, Weight::Fell, false);
            if *id == "play_on" {
                if let Some(w) = last {
                    let below = pos2(left, y + 30.0);
                    let name = name_of(kit, w);
                    kit.write_in(&p, below, 260.0, &name, SMALL, SOFT, Weight::Regular);
                    y += 22.0;
                }
            }
            y += 46.0;
        }
        let foot = pos2(left, screen.bottom() - 28.0);
        kit.write(&p, foot, Align2::LEFT_BOTTOM, &kit.version(), SMALL, measured::FAINT, Weight::Regular);
        // One stroke of chalk, beside what the player looks at.
        if let Some((y, _)) = near_one.or(aim).filter(|_| on) {
            let y = ui.ctx().animate_value_with_time(ui.scope_id().with("stroke"), y, 0.12);
            let x = left - 20.0;
            measured::chalk(kit, &p, pos2(x, y + 1.0), pos2(x, y + 29.0), 5.0, 1.0);
        }
        next
    }

    fn worlds(&mut self, ui: &mut Ui, kit: &Kit, mut room: Rect) -> Next {
        head(ui, kit, &mut room, "start.worlds");
        let worlds = list(&self.about["worlds"]).to_vec();
        if worlds.is_empty() {
            inside(ui, room, "none", |ui| kit.text(ui, kit.say("start.no_worlds"), BODY, SOFT, Weight::Regular));
            return Next::Stay;
        }
        let foot = cut_bottom(&mut room, 40.0);
        room.max.y -= 12.0;
        let mut next = Next::Stay;
        scrolled(ui, room, "worlds", |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            for w in &worlds {
                let id = w["id"].as_u64().unwrap_or(0);
                let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 62.0), Sense::hover());
                let name = name_of(kit, w);
                let kind = if id == self.chosen { Card::Chosen } else { Card::Plain };
                let r = kit.card(ui, on, ui.scope_id().with(id), &name, kind);
                if r.clicked() {
                    self.chosen = id;
                    self.sure = 0;
                }
                let left = w["deleted"].as_u64();
                if r.double_clicked() && left.is_none() {
                    next = Next::Wish(json!({"do": "play_world", "world": id}));
                }
                let p = ui.painter();
                let wide = on.width() - 190.0;
                kit.write_in(p, on.min + vec2(18.0, 8.0), wide, &name, 19.0, HEAD, Weight::Bold);
                let place = match left {
                    Some(1) => kit.say("start.deleted_last"),
                    Some(n) => kit.words.with("start.deleted", &[("n", &n.to_string())]),
                    None if yes(&w["mine"]) => kit.say("start.here"),
                    None => kit.words.with("start.there", &[("host", text_of(&w["host"]))]),
                };
                kit.write_in(p, on.min + vec2(18.0, 33.0), wide, &place, SMALL, SOFT, Weight::Regular);
                let side = on.right_center() - vec2(18.0, 0.0);
                kit.write(p, side, Align2::RIGHT_CENTER, &when(kit, &w["days"]), SMALL, TEXT, Weight::Regular);
            }
        });
        let Some(w) = worlds.iter().find(|w| w["id"] == self.chosen) else { return next };
        let play = Rect::from_min_max(pos2(foot.right() - 170.0, foot.top()), foot.max);
        if w["deleted"].is_number() {
            if kit.button_at(ui, play, &kit.say("start.restore"), Kind::Main, true).clicked() {
                self.sure = 0;
                return Next::Wish(json!({"do": "restore_world", "world": self.chosen}));
            }
            let place = Rect::from_min_size(foot.min, vec2(200.0, foot.height()));
            if self.twice(ui, kit, place, "start.for_good", Kind::Plain, true) {
                return Next::Wish(json!({"do": "delete_world", "world": self.chosen, "for_good": true}));
            }
            return next;
        }
        if kit.button_at(ui, play, &kit.say("start.play"), Kind::Main, true).clicked() {
            next = Next::Wish(json!({"do": "play_world", "world": self.chosen}));
        }
        if yes(&w["mine"]) {
            let more = Rect::from_min_max(pos2(play.left() - 142.0, foot.top()), pos2(play.left() - 12.0, foot.max.y));
            if kit.button_at(ui, more, &kit.say("start.manage"), Kind::Plain, true).clicked() {
                (self.page, self.sure) = (Page::Manage, 0);
                self.renamed = text_of(&w["name"]).to_owned();
            }
            let place = Rect::from_min_max(foot.min + vec2(0.0, 6.0), pos2(more.left() - 12.0, foot.max.y));
            let friends = yes(&w["friends"]);
            if inside(ui, place, "friends", |ui| kit.check(ui, &kit.say("start.friends"), friends)).clicked() {
                next = Next::Wish(json!({"do": "let_friends_in", "world": self.chosen, "friends": !friends}));
            }
        } else {
            let place = Rect::from_min_size(foot.min, vec2(150.0, foot.height()));
            if self.twice(ui, kit, place, "start.forget", Kind::Plain, true) {
                next = Next::Wish(json!({"do": "forget_world", "world": self.chosen}));
            }
        }
        next
    }

    /// A button that asks once more, with the words of `key` and `key_sure`. True at the second press,
    /// unless it was a double click.
    fn twice(&mut self, ui: &mut Ui, kit: &Kit, place: Rect, key: &str, kind: Kind, on: bool) -> bool {
        let sure = self.sure == self.chosen;
        let words = if sure { kit.say(&format!("{key}_sure")) } else { kit.say(key) };
        let now = ui.input(|i| i.time);
        if !kit.button_at(ui, place, &words, kind, on).clicked() || (sure && now < self.asked + 0.6) {
            return false;
        }
        (self.sure, self.asked) = if sure { (0, 0.0) } else { (self.chosen, now) };
        sure
    }

    fn manage(&mut self, ui: &mut Ui, kit: &Kit, mut room: Rect) -> Next {
        head(ui, kit, &mut room, "start.manage_world");
        let foot = cut_bottom(&mut room, 40.0);
        let leave = Rect::from_min_size(foot.min, vec2(150.0, foot.height()));
        if kit.button_at(ui, leave, &kit.say("start.back"), Kind::Plain, true).clicked() {
            (self.page, self.sure) = (Page::Worlds, 0);
        }
        let Some(w) = list(&self.about["worlds"]).iter().find(|w| w["id"] == self.chosen) else { return Next::Stay };
        let name = text_of(&w["name"]).to_owned();
        let mut next = Next::Stay;
        // Each thing with its button at the right.
        let row = |room: &mut Rect, high: f32| {
            let mut line = cut_top(room, high);
            let button = cut_right(&mut line, 170.0);
            line.max.x -= 18.0;
            (line, Rect::from_min_size(button.min, vec2(button.width(), 40.0)))
        };
        label(ui, kit, &mut room, "start.world_name");
        let (line, button) = row(&mut room, 40.0);
        let entered = field(ui, kit, line, &mut self.renamed, "start.world_name_hint", LONGEST);
        let new = !self.renamed.trim().is_empty() && self.renamed.trim() != name;
        if kit.button_at(ui, button, &kit.say("start.rename"), Kind::Plain, new).clicked() || (entered && new) {
            next = Next::Wish(json!({"do": "rename_world", "world": self.chosen, "name": self.renamed}));
        }
        room.min.y += 24.0;
        let (line, button) = row(&mut room, 72.0);
        inside(ui, line, "older", |ui| kit.text(ui, kit.say("start.older_offer"), BODY, SOFT, Weight::Regular));
        if kit.button_at(ui, button, &kit.say("start.older"), Kind::Plain, true).clicked() {
            (self.page, self.moment, self.sure, self.older) = (Page::Older, 0, 0, None);
            return Next::Ask;
        }
        room.min.y += 10.0;
        let (line, button) = row(&mut room, 72.0);
        inside(ui, line, "delete", |ui| kit.text(ui, kit.say("start.delete_about"), BODY, SOFT, Weight::Regular));
        if self.twice(ui, kit, button, "start.delete", Kind::Plain, true) {
            self.page = Page::Worlds;
            next = Next::Wish(json!({"do": "delete_world", "world": self.chosen}));
        }
        next
    }

    fn older(&mut self, ui: &mut Ui, kit: &Kit, mut room: Rect) -> Next {
        head(ui, kit, &mut room, "start.older");
        let Some(older) = self.older.clone() else { return Next::Ask };
        let foot = cut_bottom(&mut room, 40.0);
        let leave = Rect::from_min_size(foot.min, vec2(150.0, foot.height()));
        if kit.button_at(ui, leave, &kit.say("start.keep"), Kind::Plain, true).clicked() {
            (self.page, self.sure) = (Page::Manage, 0);
        }
        let about = if list(&older).is_empty() { "start.no_older" } else { "start.older_about" };
        let place = cut_top(&mut room, 48.0);
        inside(ui, place, "about", |ui| kit.text(ui, kit.say(about), BODY, SOFT, Weight::Regular));
        scrolled(ui, room, "older", |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for m in list(&older) {
                let step = m["step"].as_u64().unwrap_or(0);
                let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 46.0), Sense::hover());
                let minutes = m["minutes"].as_u64().unwrap_or(0);
                let (h, left) = ((minutes / 60).to_string(), (minutes % 60).to_string());
                let ago = match minutes {
                    0..60 => kit.words.with("start.ago_minutes", &[("m", &left)]),
                    _ => kit.words.with("start.ago_hours", &[("h", &h), ("m", &left)]),
                };
                let kind = if step == self.moment { Card::Chosen } else { Card::Plain };
                if kit.card(ui, on, ui.scope_id().with(step), &ago, kind).clicked() {
                    (self.moment, self.sure) = (step, 0);
                }
                let p = ui.painter();
                let at = on.left_center() + vec2(18.0, 0.0);
                kit.write(p, at, Align2::LEFT_CENTER, &ago, BODY, HEAD, Weight::Bold);
                let day = match m["days"].as_u64() {
                    Some(0) | None => kit.say("start.written_today"),
                    Some(1) => kit.say("start.written_yesterday"),
                    Some(n) => kit.words.with("start.written_days", &[("n", &n.to_string())]),
                };
                let side = on.right_center() - vec2(18.0, 0.0);
                kit.write(p, side, Align2::RIGHT_CENTER, &day, SMALL, TEXT, Weight::Regular);
            }
        });
        let chosen = list(&older).iter().any(|m| m["step"] == self.moment);
        let go = Rect::from_min_max(pos2(foot.right() - 200.0, foot.top()), foot.max);
        if self.twice(ui, kit, go, "start.go_back", Kind::Main, chosen) {
            self.page = Page::Worlds;
            return Next::Wish(json!({"do": "play_world", "world": self.chosen, "back_to": self.moment}));
        }
        Next::Stay
    }

    fn begin(&mut self, ui: &mut Ui, kit: &Kit, mut room: Rect) -> Next {
        head(ui, kit, &mut room, "start.begin");
        let button = foot(&mut room);
        self.own_name(ui, kit, &mut room);
        label(ui, kit, &mut room, "start.world_name");
        let place = cut_top(&mut room, 38.0);
        let entered = field(ui, kit, place, &mut self.world, "start.world_name_hint", LONGEST);
        room.min.y += 14.0;
        let tick = cut_top(&mut room, 30.0);
        if inside(ui, tick, "friends", |ui| kit.check(ui, &kit.say("start.friends"), self.friends)).clicked() {
            self.friends = !self.friends;
        }
        room.min.y += 4.0;
        let tick = cut_top(&mut room, 30.0);
        if self.friends && inside(ui, tick, "far", |ui| kit.check(ui, &kit.say("start.far"), self.far)).clicked() {
            self.far = !self.far;
        }
        room.min.y += 4.0;
        let tick = cut_top(&mut room, 30.0);
        if self.friends && inside(ui, tick, "open", |ui| kit.check(ui, &kit.say("start.open"), self.open)).clicked() {
            self.open = !self.open;
        }
        room.min.y += 14.0;
        // Beside the button there is room for all of it.
        let place = Rect::from_min_max(room.min, pos2(button.left() - 18.0, button.bottom()));
        inside(ui, place, "about", |ui| kit.text(ui, kit.say("start.begin_about"), BODY, SOFT, Weight::Regular));
        if kit.button_at(ui, button, &kit.say("start.begin_now"), Kind::Main, true).clicked() || entered {
            return self
                .go(json!({"do": "start_world", "name": self.world, "friends": self.friends, "far": self.far, "open": self.open}));
        }
        Next::Stay
    }

    fn join(&mut self, ui: &mut Ui, kit: &Kit, mut room: Rect) -> Next {
        head(ui, kit, &mut room, "start.join");
        let button = foot(&mut room);
        self.own_name(ui, kit, &mut room);
        label(ui, kit, &mut room, "start.invitation");
        let mut place = cut_top(&mut room, 38.0);
        let paste = cut_right(&mut place, 110.0);
        place.max.x -= 12.0;
        let entered = field(ui, kit, place, &mut self.invitation, "start.invitation_hint", LONGEST_MESSAGE);
        let mut next = Next::Stay;
        if kit.button_at(ui, paste, &kit.say("start.paste"), Kind::Plain, true).clicked() {
            next = Next::Want(Want::Paste);
        }
        room.min.y += 12.0;
        let line = cut_top(&mut room, 28.0);
        let known = self.read.0 == self.invitation;
        let good = known && yes(&self.read.1["ok"]);
        if !known {
            next = Next::Ask;
        } else if !self.invitation.is_empty() {
            let p = ui.painter();
            let sign = line.left_center() + vec2(11.0, 0.0);
            let words = match (good, yes(&self.read.1["known"]), yes(&self.read.1["team"])) {
                (false, ..) => "start.not_whole",
                (_, true, _) => "start.known",
                (_, _, true) => "start.into_team",
                _ => "start.own_team",
            };
            if good {
                fine::tick(p, sign, 16.0);
            } else {
                fine::seal(p, sign, 18.0);
            }
            let at = line.left_center() + vec2(30.0, 0.0);
            let colour = if good { TEXT } else { BAD };
            kit.write(p, at, Align2::LEFT_CENTER, &kit.say(words), BODY, colour, Weight::Regular);
        }
        room.min.y += 8.0;
        inside(ui, room, "about", |ui| kit.text(ui, kit.say("start.join_about"), BODY, SOFT, Weight::Regular));
        if kit.button_at(ui, button, &kit.say("start.join_now"), Kind::Main, good).clicked() || (entered && good) {
            return self.go(json!({"do": "join_world", "invitation": self.invitation}));
        }
        next
    }

    fn own_name(&mut self, ui: &mut Ui, kit: &Kit, room: &mut Rect) {
        label(ui, kit, room, "start.your_name");
        let place = cut_top(room, 38.0);
        let name = self.name.get_or_insert_default();
        field(ui, kit, place, name, "start.your_name_hint", LONGEST);
        room.min.y += 14.0;
    }

    /// The name goes first, because nobody comes in without one. If it is missing the second is
    /// refused, which says so.
    fn go(&self, wish: Value) -> Next {
        Next::Wishes(vec![json!({"do": "rename_player", "name": self.name}), wish])
    }
}

/// The picture over the whole screen, dark at the left for the words, and darker all over
/// when a page stands on it.
fn backdrop(ui: &Ui, kit: &Kit, screen: Rect, page: bool) {
    let p = ui.painter();
    let texture = kit.look.backdrop(ui.ctx());
    let size = texture.resolution_vec2();
    let scale = (screen.width() / size.x).max(screen.height() / size.y);
    let part = screen.size() / (size * scale);
    let uv = Rect::from_center_size(pos2(0.5, 0.5), part);
    p.image(texture.id(), screen, uv, Color32::WHITE);
    let (l, r) = (screen.left(), screen.right());
    measured::fade_across(p, screen, &[(l, 0.9), (l + 260.0, 0.72), (l + 640.0, 0.0), (r, 0.0)]);
    if page {
        measured::fade_across(p, screen, &[(l, 0.35), (l + 360.0, 0.72), (l + 1000.0, 0.72), (r, 0.3)]);
    }
}

fn head(ui: &Ui, kit: &Kit, room: &mut Rect, words: &str) {
    let on = cut_top(room, 34.0);
    let p = ui.painter();
    kit.write(p, on.left_center(), Align2::LEFT_CENTER, &kit.say(words), measured::PLACE, HEAD, Weight::Fell);
    measured::rule(p, pos2(on.left(), on.bottom() + 8.0), on.width(), 1, -4.0, 0.45, false);
    room.min.y += 26.0;
}

/// The place of the one button at the bottom.
fn foot(room: &mut Rect) -> Rect {
    let on = cut_bottom(room, 40.0);
    room.max.y -= 8.0;
    Rect::from_min_max(pos2(on.right() - 190.0, on.top()), on.max)
}

fn label(ui: &Ui, kit: &Kit, room: &mut Rect, words: &str) {
    let on = cut_top(room, 24.0);
    kit.write(ui.painter(), on.left_top(), Align2::LEFT_TOP, &kit.say(words), SMALL, SOFT, Weight::Regular);
}

/// One line to write in. True when the player ends it with Enter.
pub(crate) fn field(ui: &mut Ui, kit: &Kit, place: Rect, text: &mut String, hint: &str, most: usize) -> bool {
    let words = kit.say(hint);
    if text.is_empty() {
        let at = place.left_center() + vec2(12.0, 0.0);
        kit.write(ui.painter(), at, Align2::LEFT_CENTER, &words, BODY, SOFT.gamma_multiply(0.7), Weight::Regular);
    }
    let edit = egui::TextEdit::singleline(text)
        .id_salt(hint)
        .char_limit(most)
        .font(Weight::Regular.font(BODY))
        .text_color(TEXT)
        .frame(egui::Frame::NONE)
        .align(Align2::LEFT_CENTER);
    let r = ui.put(place.shrink2(vec2(11.0, 4.0)), edit);
    kit.spoken.borrow_mut().push((words, place, true));
    let strength = if r.has_focus() { 1.0 } else { 0.45 };
    let colour = crate::measured::faded(TEXT, strength);
    crate::measured::line(ui.painter(), place.left_bottom(), place.right_bottom(), 1.0, colour, false);
    r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

fn name_of(kit: &Kit, world: &Value) -> String {
    match text_of(&world["name"]) {
        "" => kit.say("start.friends_world"),
        name => name.to_owned(),
    }
}

fn when(kit: &Kit, days: &Value) -> String {
    match days.as_u64() {
        None => kit.say("start.new"),
        Some(0) => kit.say("start.today"),
        Some(1) => kit.say("start.yesterday"),
        Some(n) => kit.words.with("start.days", &[("n", &n.to_string())]),
    }
}
