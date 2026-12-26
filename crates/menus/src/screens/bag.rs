//! The bag with making by hand beside it, or a chest with the bag beside it.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::{Door, Next};
use egui::{pos2, vec2, Align2, Color32, Id, Rect, Response, Sense, Ui, Vec2};
use serde_json::{json, Value};

const SIDE: f32 = 60.0;
const STEP: f32 = SIDE + 7.0;
const BAG_COLUMNS: usize = 5;
const BIG_SIDE: f32 = 74.0;
const BAG_WIDE: f32 = 454.0;
/// Beside each other when a chest is open, in both together.
const MOST_COLUMNS: usize = 16;
const FEWEST_COLUMNS: usize = 6;
const MOST_ROWS: usize = 7;
const HEAD_ROOM: f32 = 38.0;

/// What was last asked for all at once, to say when a part of it stayed behind.
#[derive(Clone, Copy, PartialEq, Eq)]
enum All {
    Taken,
    Stored,
}

/// The list of what can be made by hand, with the chosen thing beside it: in the bag, and at a station.
#[derive(Default)]
pub struct Crafting {
    recipe: String,
    /// How often the chosen thing is to be made.
    times: u64,
}

impl Crafting {
    /// Making by hand: the things by their kind in a list, and beside it the chosen one large,
    /// with all it takes.
    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, all: &[Value], mut room: Rect) -> Option<Next> {
        let p = ui.painter().clone();
        // By kind, and in each what can be made now stands first.
        let mut shown: Vec<&Value> = all.iter().collect();
        let ready: Vec<usize> = all.iter().filter(|r| num(&r["times"]) >= 1.0).map(kind_of).collect();
        shown.sort_by_key(|r| (!ready.contains(&kind_of(r)), kind_of(r), num(&r["times"]) < 1.0));
        if !shown.iter().any(|r| r["recipe"] == self.recipe.as_str()) {
            let first = shown.iter().find(|r| num(&r["times"]) >= 1.0).or(shown.first());
            self.recipe = first.map_or("", |r| text_of(&r["recipe"])).to_owned();
            self.times = 1;
        }
        let mut column = cut_left(&mut room, LIST_WIDE);
        column.min += vec2(24.0, 20.0);
        column.max.y -= 16.0;
        let head = cut_top(&mut column, 34.0);
        heading(&p, kit, head, "bag.by_hand");
        let stop = Rect::from_min_size(head.right_top() + vec2(-94.0, 3.0), vec2(92.0, 28.0));
        let stopped = kit.button_at(ui, stop, &kit.say("bag.stop"), Kind::Plain, true).clicked();
        column.min.y += 6.0;

        let mut chosen = None;
        scrolled(ui, column, "crafts", |ui| {
            if all.is_empty() {
                kit.text(ui, kit.say("bag.no_recipes"), BODY, TEXT, Weight::Regular);
                return;
            }
            ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
            let wide = ui.available_width() - 8.0;
            let mut last = None;
            for r in &shown {
                let kind = kind_of(r);
                if last.replace(kind) != Some(kind) {
                    let (on, _) = ui.allocate_exact_size(vec2(wide, 26.0), Sense::hover());
                    let words = kit.say(KINDS[kind].0).to_uppercase();
                    let at = on.left_bottom() + vec2(8.0, -4.0);
                    kit.write(ui.painter(), at, Align2::LEFT_BOTTOM, &words, 13.0, SOFT, Weight::Bold);
                }
                let id = text_of(&r["recipe"]);
                if craft_row(ui, kit, r, wide, id == self.recipe).clicked() {
                    chosen = Some(id.to_owned());
                }
            }
        });
        let of = all.iter().find(|r| r["recipe"] == self.recipe.as_str());
        let next = of.and_then(|r| {
            let on = Rect::from_min_max(room.min + vec2(2.0, 12.0), room.max - vec2(18.0, 18.0));
            craft_detail(ui, kit, r, on, &mut self.times)
        });
        if let Some(recipe) = chosen {
            self.recipe = recipe;
            self.times = 1;
        }
        if stopped {
            return Some(Next::Wish(json!({"do": "stop_crafting"})));
        }
        next
    }
}

#[derive(Default)]
pub struct Bag {
    /// The chest that is open, or none for the bag alone.
    chest_id: Option<u64>,
    bag: Value,
    chest: Value,
    /// The clock and the safe pocket of an expedition, or null at home.
    trip: Value,
    /// The clockwork spider that can be set down or steered on, or null.
    spider: Value,
    item: String,
    crafting: Crafting,
    all: Option<All>,
    /// The cart rounds are shown instead of the yard's load.
    rounds: bool,
    /// The horse or cart shown was asked to go back into the bag.
    gave: bool,
    /// What is open turned out to be a parcel: once it is empty, it is gone, and the screen with it.
    parcel: bool,
    offer: super::rounds::Draft,
    /// What the villages make is shown instead of the chest, with what is searched for there.
    village: Option<String>,
    villages: Value,
    /// The order the player has put their things in, for as long as the game runs.
    order: Vec<String>,
}

impl Bag {
    /// Opens on a chest or on the bag alone; the player's own order of things stays.
    pub fn turn_to(&mut self, chest_id: Option<u64>) {
        let order = std::mem::take(&mut self.order);
        *self = Self { chest_id, order, ..Self::default() };
    }

    /// Puts the stacks as the player wants them. What is new stands at the end.
    fn arrange(&mut self) {
        let order = &self.order;
        if let Some(stacks) = self.bag["stacks"].as_array_mut() {
            stacks.sort_by_key(|s| order.iter().position(|i| s["item"] == i.as_str()).unwrap_or(usize::MAX));
        }
    }

    /// Moves a thing onto the place of another, or to the end.
    fn move_item(&mut self, item: &str, to: Option<&str>) {
        let stacks = list(&self.bag["stacks"]);
        let mut order: Vec<String> = items(stacks).into_iter().map(str::to_owned).collect();
        let Some(from) = order.iter().position(|i| i == item) else { return };
        let at = to.and_then(|to| order.iter().position(|i| i == to)).unwrap_or(order.len() - 1);
        let moved = order.remove(from);
        order.insert(at.min(order.len()), moved);
        self.order = order;
        self.arrange();
    }

    pub fn refresh(&mut self, door: &dyn Door) {
        self.bag = door.ask(&json!({"ask": "bag"}));
        self.trip = door.ask(&json!({"ask": "expedition"}));
        self.spider = door.ask(&json!({"ask": "spider"}));
        self.arrange();
        if let Some(entity) = self.chest_id {
            self.chest = door.ask(&json!({"ask": "chest", "entity": entity}));
            self.parcel |= yes(&self.chest["parcel"]);
            if self.village.is_some() {
                self.villages = door.ask(&json!({"ask": "village", "entity": entity}));
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        if self.chest_id.is_none() {
            return self.show_bag(ui, kit);
        }
        if self.parcel && !yes(&self.chest["parcel"]) {
            return Next::Close;
        }
        if self.chest["machine"].is_null() && !self.parcel && !yes(&self.chest["cellar"]) {
            if self.gave {
                return Next::Close;
            }
            let w = kit.window(ui, &kit.say("bag.inside"), vec2(620.0, 220.0));
            kit.write_in(ui.painter(), w.room.min, w.room.width(), &kit.say("bag.gone"), BIG, TEXT, Weight::Medium);
            return if w.closed { Next::Close } else { Next::Stay };
        }
        if self.rounds && !self.chest["rounds"].is_null() {
            let yard = self.chest_id.unwrap_or_default();
            let (next, back) =
                super::rounds::show(ui, kit, yard, &self.chest["rounds"], &self.chest["stacks"], &mut self.offer);
            self.rounds = !back;
            return next;
        }
        if let Some(search) = self.village.as_mut().filter(|_| yes(&self.chest["village"])) {
            let chest = self.chest_id.unwrap_or_default();
            let (next, back) = super::village::show(ui, kit, chest, &self.villages, search);
            if back {
                self.village = None;
            }
            return next;
        }
        if num(&self.chest["slots"]) == 0.0 && !self.parcel {
            return self.show_tank(ui, kit);
        }
        self.show_chest(ui, kit)
    }

    // The bag alone

    fn show_bag(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        // Two plates of their own: what one carries, and what one can make of it.
        let all = super::rail::place(ui.ctx().content_rect());
        let p = ui.painter().clone();
        p.rect_filled(ui.ctx().content_rect(), 0.0, Color32::from_rgba_unmultiplied(12, 8, 5, 170));
        let close = Rect::from_min_size(all.right_top() - vec2(120.0, -4.0), vec2(120.0, 36.0));
        let closed = kit.button_at(ui, close, &kit.say("kit.close"), Kind::Plain, true).clicked();
        let mut next = if closed { Next::Close } else { Next::Stay };
        let mut room = Rect::from_min_max(all.min + vec2(0.0, 52.0), all.max);
        let left = cut_left(&mut room, BAG_WIDE);
        room.min.x += 16.0;
        fine::window(&p, left);
        fine::window(&p, room);

        let stacks = list(&self.bag["stacks"]).to_vec();
        let count = slots_of(&self.bag);
        let head = Rect::from_min_size(left.min + vec2(24.0, 20.0), vec2(left.width() - 48.0, 34.0));
        heading(&p, kit, head, "bag.title");
        let used = kit.words.with("bag.used", &[("n", &stacks.len().to_string()), ("slots", &count.to_string())]);
        kit.write(&p, head.right_center(), Align2::RIGHT_CENTER, &used, SMALL, SOFT, Weight::Medium);
        let sort = Rect::from_min_size(pos2(head.center().x - 30.0, head.top() + 3.0), vec2(70.0, 28.0));
        if kit.button_at(ui, sort, &kit.say("bag.sort"), Kind::Plain, true).clicked() {
            let mut all: Vec<String> = items(&stacks).into_iter().map(str::to_owned).collect();
            all.sort_by_key(|i| kit.words.name("item", i));
            self.order = all;
            self.arrange();
        }
        let mut grid = Rect::from_min_max(pos2(left.left() + 24.0, head.bottom() + 14.0), left.max - vec2(14.0, 18.0));
        if self.spider["waits"].is_boolean() && self.trip["pocket"].is_null() {
            let mut on = cut_bottom(&mut grid, 44.0);
            on = Rect::from_min_max(on.min + vec2(0.0, 8.0), on.max - vec2(10.0, 0.0));
            next = super::spider::button(ui, kit, &self.spider, on).unwrap_or(next);
        }
        let mut moved = None;
        scrolled(ui, grid, "bag slots", |ui| {
            let touched = grid_of(ui, kit, "bag.carry", &self.bag, BAG_COLUMNS, BIG_SIDE, Some(&self.item), true);
            if let Some((i, _)) = touched.pressed {
                self.item = text_of(&stacks[i]["item"]).to_owned();
            }
            moved = touched.moved.map(|(from, to)| {
                let item = |n: usize| stacks.get(n).map(|s| text_of(&s["item"]).to_owned());
                (item(from), item(to))
            });
        });
        if let Some((Some(item), to)) = moved {
            self.move_item(&item, to.as_deref());
        }
        if !self.trip["pocket"].is_null() {
            next = self.on_a_trip(ui, kit, room).unwrap_or(next);
        } else if let Some(recipe) = self.crafting.show(ui, kit, list(&self.bag["by_hand"]), room) {
            next = recipe;
        }
        next
    }

    // On an expedition

    /// The safe pocket, and what can be done with the chosen things: nobody makes anything by hand out there.
    fn on_a_trip(&self, ui: &mut Ui, kit: &Kit, mut room: Rect) -> Option<Next> {
        let pocket = &self.trip["pocket"];
        let wish = |what: &str, item: &str, amount: f64| {
            Some(Next::Wish(json!({"do": what, "item": item, "amount": amount as u64})))
        };
        let mut next = None;
        room = Rect::from_min_max(room.min + vec2(24.0, 20.0), room.max - vec2(24.0, 18.0));
        let grid = cut_top(&mut room, HEAD_ROOM + STEP + 6.0);
        let touched = slots(ui, kit, grid, "bag.pocket", pocket, BAG_COLUMNS, None, false);
        if let Some((i, half)) = touched.pressed {
            let stack = &pocket["stacks"][i];
            let amount = num(&stack["amount"]);
            next = wish("unpocket", text_of(&stack["item"]), if half { (amount / 2.0).ceil() } else { amount });
        }
        let about = cut_top(&mut room, 76.0);
        inside(ui, about, "pocket_about", |ui| {
            kit.text(ui, kit.say("bag.pocket.about"), BODY, TEXT, Weight::Regular);
        });
        if self.item.is_empty() {
            return next;
        }
        let have = total(list(&self.bag["stacks"]), &self.item);
        let stack = list(&self.bag["stacks"]).iter().find(|s| s["item"] == self.item.as_str());
        let one = stack.map_or(1.0, |s| num(&s["amount"]));
        let head = cut_top(&mut room, 40.0);
        inside(ui, head, "chosen", |ui| kit.heading(ui, &kit.words.name("item", &self.item)));
        let wide = (room.width() - 12.0) / 2.0;
        for (what, words) in [("pocket", "bag.pocket.in"), ("drop", "bag.drop")] {
            let mut row = cut_top(&mut room, 44.0);
            let left = Rect::from_min_size(row.min, vec2(wide, 34.0));
            row.min.x += wide + 12.0;
            let right = Rect::from_min_size(row.min, vec2(wide, 34.0));
            let amount = |n: f64| [("amount", kit.words.amount(&self.item, n))];
            for (place, n) in [(left, one), (right, have)] {
                // when the first stack is all there is, one button does
                if place == right && have <= one {
                    continue;
                }
                let gaps = amount(n);
                let words = kit.words.with(words, &[(gaps[0].0, &gaps[0].1)]);
                if kit
                    .button_at(ui, place, &words, if what == "pocket" { Kind::Main } else { Kind::Plain }, true)
                    .clicked()
                {
                    next = wish(what, &self.item, n);
                }
            }
        }
        inside(ui, room, "drop_about", |ui| {
            kit.text(ui, kit.say("bag.drop.about"), SMALL, SOFT, Weight::Regular);
        });
        next
    }

    // A chest and the bag

    fn show_chest(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        // With large letters there is room for fewer.
        let both = ((ui.ctx().content_rect().width() - 146.0) / STEP) as usize;
        let both = both.clamp(2 * FEWEST_COLUMNS, MOST_COLUMNS);
        let (columns, rows) = share_columns(slots_of(&self.chest), slots_of(&self.bag), both);
        let size = vec2(both as f32 * STEP + 126.0, HEAD_ROOM + rows as f32 * STEP + 212.0);
        // A horse or a hand cart is no chest, but opens the same way.
        let vehicle = self.chest["of"] == "transport";
        let of = if vehicle { "transport" } else { "machine" };
        let title = match self.parcel {
            true => kit.say("parcel.title"),
            _ if yes(&self.chest["cellar"]) => kit.say("cellar.title"),
            false => kit.words.name(of, text_of(&self.chest["machine"])),
        };
        let w = kit.window(ui, &title, size);
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let hint = cut_bottom(&mut room, 20.0);
        if !self.chest["rounds"].is_null() {
            let button = Rect::from_min_size(hint.left_top() - vec2(0.0, 8.0), vec2(150.0, 28.0));
            if kit
                .button_at(ui, button, &kit.say(super::rounds::title(&self.chest["rounds"])), Kind::Plain, true)
                .clicked()
            {
                self.rounds = true;
            }
        }
        if yes(&self.chest["village"]) {
            let place = Rect::from_min_size(hint.right_top() - vec2(170.0, 8.0), vec2(170.0, 28.0));
            if kit.button_at(ui, place, &kit.say("village.open"), Kind::Plain, true).clicked() {
                self.village = Some(String::new());
            }
        }
        if vehicle {
            let button = Rect::from_min_size(hint.left_top() - vec2(0.0, 8.0), vec2(150.0, 28.0));
            if kit.button_at(ui, button, &kit.say("bag.give_back"), Kind::Plain, true).clicked() {
                self.gave = true;
                next = Next::Wish(json!({"do": "give_back", "entity": self.chest_id}));
            }
        }
        let gives = &self.chest["gives"];
        let words = match (self.parcel, gives.is_null()) {
            (true, _) => kit.say("parcel.hint"),
            _ if yes(&self.chest["cellar"]) => kit.say("cellar.hint"),
            (_, true) => kit.say("bag.hint"),
            _ => {
                let (worth, each) = (num(&gives["worth"]), num(&gives["each"]).max(1.0));
                let n = |v: f64| kit.words.number(v, 0);
                let (soon, worth_, each_) = (n((worth / each).floor()), n(worth), n(each));
                let item = kit.words.name("item", text_of(&gives["item"]));
                let key = if worth < each { "bag.worth_more" } else { "bag.worth" };
                kit.words.with(key, &[("n", &soon), ("worth", &worth_), ("each", &each_), ("item", &item)])
            }
        };
        kit.write(ui.painter(), hint.center(), Align2::CENTER_CENTER, &words, SMALL, SOFT, Weight::Regular);
        let mut inside_ = cut_left(&mut room, columns as f32 * STEP + 6.0);
        room = cut_right(&mut room, (both - columns) as f32 * STEP + 6.0);

        let inside_foot = cut_bottom(&mut inside_, 36.0);
        let bag_foot = cut_bottom(&mut room, 36.0);
        for (way, title, place, answer, columns) in
            [("take", "bag.inside", inside_, &self.chest, columns), ("put", "bag.bag", room, &self.bag, both - columns)]
        {
            let touched = slots(ui, kit, place, title, answer, columns, None, false);
            // Nothing can be put into a parcel.
            if let Some((i, half)) = touched.pressed.filter(|_| !(self.parcel && way == "put")) {
                let stack = &answer["stacks"][i];
                let amount = num(&stack["amount"]);
                let amount = if half { (amount / 2.0).ceil() } else { amount };
                next = Next::Wish(
                    json!({"do": way, "entity": self.chest_id, "item": stack["item"], "amount": amount as u64}),
                );
            }
        }

        let held = list(&self.chest["stacks"]);
        let carried = list(&self.bag["stacks"]);
        let shared: Vec<&str> =
            items(carried).into_iter().filter(|item| held.iter().any(|s| s["item"] == *item)).collect();
        // What was asked for all at once and is still there had no room.
        match self.all.take() {
            Some(All::Taken) if !held.is_empty() => {
                next = Next::Say(if self.parcel { "parcel.stayed" } else { "bag.some_stayed" })
            }
            Some(All::Stored) if !shared.is_empty() => next = Next::Say("bag.some_kept"),
            _ => {}
        }
        if kit.button_at(ui, inside_foot, &kit.say("bag.take_all"), Kind::Main, !held.is_empty()).clicked() {
            self.all = Some(All::Taken);
            next = self.each("take", &items(held), held);
        }
        if !self.parcel {
            let store = kit.button_at(ui, bag_foot, &kit.say("bag.store_same"), Kind::Plain, !shared.is_empty());
            if store.clicked() {
                self.all = Some(All::Stored);
                next = self.each("put", &shared, carried);
            } else if shared.is_empty() {
                kit.tip(store, &kit.say("bag.store_same_none"));
            }
        }
        next
    }

    fn each(&self, way: &str, what: &[&str], from: &[Value]) -> Next {
        let wish =
            |item: &&str| json!({"do": way, "entity": self.chest_id, "item": item, "amount": total(from, item) as u64});
        Next::Wishes(what.iter().map(wish).collect())
    }

    fn show_tank(&self, ui: &mut Ui, kit: &Kit) -> Next {
        let title = kit.words.name("machine", text_of(&self.chest["machine"]));
        let w = kit.window(ui, &title, vec2(700.0, 300.0));
        let most = num(&self.chest["tank_l"]);
        inside(ui, w.room, "tank", |ui| {
            let stacks = list(&self.chest["stacks"]);
            if stacks.is_empty() {
                kit.text(ui, kit.say("bag.tank_empty"), BIG, TEXT, Weight::Medium);
            }
            for s in stacks {
                let (item, amount) = (text_of(&s["item"]), num(&s["amount"]));
                let (on, _) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), Sense::hover());
                let p = ui.painter();
                let picture = Rect::from_center_size(on.left_center() + vec2(40.0, 0.0), Vec2::splat(76.0));
                kit.draw_icon(p, &format!("item.{item}"), picture, Color32::WHITE);
                let left = pos2(picture.right() + 16.0, on.top() + 12.0);
                let name = kit.words.name("item", item);
                kit.write(p, left, Align2::LEFT_TOP, &name, BIG, HEAD, Weight::Bold);
                let words = kit.words.with(
                    "bag.tank_of",
                    &[("amount", &kit.words.amount(item, amount)), ("most", &kit.words.amount(item, most))],
                );
                kit.write(p, pos2(on.right(), left.y + 2.0), Align2::RIGHT_TOP, &words, BODY, TEXT, Weight::Bold);
                let bar = Rect::from_min_size(left + vec2(0.0, 34.0), vec2(on.right() - left.x, 20.0));
                kit.bar(p, bar, (amount / most.max(1.0)) as f32, CALM);
            }
            ui.add_space(8.0);
            kit.text(ui, kit.say("bag.tank_hint"), BODY, SOFT, Weight::Regular);
        });
        if w.closed {
            Next::Close
        } else {
            Next::Stay
        }
    }
}

/// Which filled slot the pointer is over, and which was pressed: with Shift or the right
/// button only half of it is meant.
#[derive(Default)]
struct Touched {
    near: Option<usize>,
    pressed: Option<(usize, bool)>,
    /// A stack was dragged from one place to another.
    moved: Option<(usize, usize)>,
}

/// Heading, how many slots are used, and the slots: first what is there, then the empty places.
fn slots(
    ui: &mut Ui,
    kit: &Kit,
    mut place: Rect,
    title: &str,
    answer: &Value,
    columns: usize,
    chosen: Option<&str>,
    movable: bool,
) -> Touched {
    let stacks = list(&answer["stacks"]);
    let count = slots_of(answer);
    let head = cut_top(&mut place, HEAD_ROOM - 12.0);
    inside(ui, head, title, |ui| kit.heading(ui, &kit.say(title)));
    let used = kit.words.with("bag.used", &[("n", &stacks.len().to_string()), ("slots", &count.to_string())]);
    // A parcel has no slots to run out of.
    if !yes(&answer["parcel"]) {
        let at = head.right_top() + vec2(-6.0, 5.0);
        kit.write(ui.painter(), at, Align2::RIGHT_TOP, &used, SMALL, SOFT, Weight::Medium);
    }
    let mut touched = Touched::default();
    scrolled(ui, place, &format!("{title} slots"), |ui| {
        touched = grid_of(ui, kit, title, answer, columns, SIDE, chosen, movable);
    });
    touched
}

/// The slots themselves: first what is there, then the empty places.
#[allow(clippy::too_many_arguments)]
fn grid_of(
    ui: &mut Ui,
    kit: &Kit,
    title: &str,
    answer: &Value,
    columns: usize,
    side: f32,
    chosen: Option<&str>,
    movable: bool,
) -> Touched {
    let stacks = list(&answer["stacks"]);
    let count = slots_of(answer);
    let step = side + 7.0;
    let mut touched = Touched::default();
    let rows = count.div_ceil(columns);
    let all = ui.allocate_exact_size(vec2(columns as f32 * step, rows as f32 * step), Sense::hover()).0;
    for i in 0..count {
        let at = vec2((i % columns) as f32, (i / columns) as f32) * step;
        let on = Rect::from_min_size(all.min + at + vec2(2.0, 2.0), Vec2::splat(side));
        let Some(stack) = stacks.get(i) else {
            kit.look.plate(ui.painter(), "slot_empty", on);
            continue;
        };
        let item = text_of(&stack["item"]);
        let sense = if movable { Sense::click_and_drag() } else { Sense::click() };
        let r = ui.interact(on, ui.scope_id().with(i), sense);
        if let Some(at) = r.interact_pointer_pos().filter(|_| movable && r.drag_stopped()) {
            let within = at - all.min;
            let (column, row) = ((within.x / step).floor(), (within.y / step).floor());
            if column >= 0.0 && row >= 0.0 && (column as usize) < columns {
                touched.moved = Some((i, row as usize * columns + column as usize));
            }
        }
        // What is being dragged hangs on the pointer.
        if let Some(at) = r.interact_pointer_pos().filter(|_| movable && r.dragged()) {
            let layer = egui::LayerId::new(egui::Order::Tooltip, Id::unique("dragged"));
            let held = Rect::from_center_size(at, Vec2::splat(side - 8.0));
            kit.draw_icon(&ui.ctx().layer_painter(layer), &format!("item.{item}"), held, Color32::WHITE);
        }
        let p = ui.painter();
        let hot = chosen == Some(item);
        kit.look.plate(p, if hot { "slot_hot" } else { "slot" }, on);
        if r.hovered() || r.has_focus() {
            fine::glow(p, on.center(), Vec2::splat(side * 0.5), EMBER.gamma_multiply(0.25));
            touched.near = Some(i);
        }
        kit.draw_icon(p, &format!("item.{item}"), on.shrink(side * 0.1), Color32::WHITE);
        // The marks of others on what was stolen from them.
        let marked = || list(&answer["signs"]).iter().filter(|s| s["item"] == stack["item"] && !yes(&s["worn"]));
        let small = (side * 0.3).round();
        for (n, sign) in marked().take(3).enumerate() {
            let middle = on.min + Vec2::splat(small * 0.5 + 3.0) + vec2(n as f32 * (small + 2.0), 0.0);
            super::signs::draw(p, middle, sign, small);
        }
        kit.count(p, on.right_bottom() - vec2(6.0, 3.0), &kit.words.amount(item, num(&stack["amount"])));
        let name = kit.words.name("item", item);
        let marks: Vec<String> = marked().map(|s| super::signs::words(kit, "sign.goods", s)).collect();
        kit.speak(&r, &[&[format!("{title} {name}")][..], &marks].concat().join(", "), true);
        if r.clicked() || r.secondary_clicked() {
            touched.pressed = Some((i, r.secondary_clicked() || ui.input(|i| i.modifiers.shift)));
        }
        let about = kit.words.text("item", item, "description");
        let mut tip = if about.is_empty() { name } else { format!("{name}. {about}") };
        marks.iter().for_each(|mark| tip = format!("{tip}\n{mark}"));
        kit.tip(r, &tip);
    }
    touched
}

fn heading(p: &egui::Painter, kit: &Kit, on: Rect, words: &str) {
    fine::gear(p, on.left_center() + vec2(11.0, 0.0), 11.0, HEAD, fine::PLATE);
    let at = on.left_center() + vec2(32.0, 0.0);
    kit.write(p, at, Align2::LEFT_CENTER, &kit.say(words), 29.0, HEAD, Weight::Title);
}

/// The kinds of things made by hand, with the categories of the content that each holds.
const KINDS: [(&str, &[&str]); 4] = [
    ("bag.kind.material", &["metal", "material", "textile", "ore", "raw", "liquid"]),
    ("bag.kind.part", &["part", "frame", "mechanism"]),
    ("bag.kind.food", &["crop", "food", "drink", "treatment", "medicine"]),
    ("bag.kind.gear", &["tool", "weapon", "armour", "ammunition"]),
];
const LIST_WIDE: f32 = 316.0;

/// A category that is in none of the lists counts as a part.
fn kind_of(r: &Value) -> usize {
    let category = text_of(&r["category"]);
    KINDS.iter().position(|(_, of)| of.contains(&category)).unwrap_or(1)
}

/// One thing to make: its picture, its name and how often it can be made now. What can't is dim.
fn craft_row(ui: &mut Ui, kit: &Kit, r: &Value, wide: f32, chosen: bool) -> Response {
    let (on, _) = ui.allocate_exact_size(vec2(wide, 42.0), Sense::hover());
    let id = text_of(&r["recipe"]);
    let name = kit.words.name("recipe", id);
    let row = ui.interact(on, ui.scope_id().with(id), Sense::click());
    let p = ui.painter();
    if chosen {
        kit.look.plate(p, "card_hot", on.expand(3.0));
    } else if row.hovered() || row.has_focus() {
        kit.look.plate(p, "card_over", on.expand(3.0));
    }
    let times = num(&r["times"]);
    let ready = times >= 1.0;
    let picture = Rect::from_center_size(on.left_center() + vec2(26.0, 0.0), Vec2::splat(36.0));
    let tint = if ready { Color32::WHITE } else { Color32::from_white_alpha(90) };
    kit.draw_icon(p, &format!("item.{}", text_of(&r["outputs"][0]["item"])), picture, tint);
    let colour = if ready { TEXT } else { SOFT };
    let x = picture.right() + 12.0;
    kit.write_in(p, pos2(x, on.center().y - 11.0), on.right() - x - 44.0, &name, BODY, colour, Weight::Medium);
    if ready {
        let n = kit.words.number(times, 0);
        kit.write(p, on.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, &n, SMALL, GOOD, Weight::Bold);
    }
    kit.speak(&row, &name, true);
    row
}

fn craft_detail(ui: &mut Ui, kit: &Kit, r: &Value, on: Rect, times: &mut u64) -> Option<Next> {
    let p = ui.painter().clone();
    fine::hero(&p, on);
    let mut room = on.shrink2(vec2(20.0, 14.0));
    let outputs = list(&r["outputs"]);
    let first = text_of(&outputs.first().unwrap_or(&Value::Null)["item"]);
    let picture = Rect::from_center_size(pos2(room.center().x, room.top() + 90.0), Vec2::splat(168.0));
    kit.draw_icon(&p, &format!("item.{first}"), picture, Color32::WHITE);
    room.min.y = picture.bottom() + 2.0;
    let name = kit.words.name("recipe", text_of(&r["recipe"]));
    let at = pos2(room.center().x, room.top() + 18.0);
    kit.write(&p, at, Align2::CENTER_CENTER, &name, 33.0, HEAD, Weight::Title);
    let mut gives: Vec<String> = outputs
        .iter()
        .map(|o| {
            let key = if yes(&o["by_product"]) { "bag.also" } else { "bag.gives" };
            let name = kit.words.name("item", text_of(&o["item"]));
            kit.words.with(key, &[("n", &kit.words.number(num(&o["amount"]), 0)), ("name", &name)])
        })
        .collect();
    gives.push(kit.words.with("bag.seconds", &[("n", &kit.words.number(num(&r["seconds"]), 1))]));
    let at = pos2(room.center().x, room.top() + 46.0);
    kit.write(&p, at, Align2::CENTER_CENTER, &gives.join("  ·  "), SMALL, SOFT, Weight::Regular);
    room.min.y += 66.0;

    let foot = cut_bottom(&mut room, 54.0);
    let inputs = list(&r["inputs"]);
    let tall = (room.height() / inputs.len().max(1) as f32).min(58.0);
    for (n, i) in inputs.iter().enumerate() {
        let row = Rect::from_min_size(room.min + vec2(0.0, n as f32 * tall), vec2(room.width(), tall - 6.0));
        kit.look.plate(&p, "card", row);
        let item = text_of(&i["item"]);
        let (have, need) = (num(&i["have"]), num(&i["need"]));
        let side = (row.height() - 6.0).min(42.0);
        let picture = Rect::from_center_size(row.left_center() + vec2(30.0, 0.0), Vec2::splat(side));
        kit.draw_icon(&p, &format!("item.{item}"), picture, Color32::WHITE);
        let name = kit.words.name("item", item);
        let x = row.left() + 62.0;
        kit.write_in(&p, pos2(x, row.center().y - 11.0), row.right() - x - 110.0, &name, BODY, TEXT, Weight::Medium);
        let count = kit.words.have_of_need(have, need * *times as f64);
        let colour = if have >= need * *times as f64 { GOOD } else { BAD };
        let at = row.right_center() - vec2(14.0, 0.0);
        kit.write(&p, at, Align2::RIGHT_CENTER, &count, BODY, colour, Weight::Bold);
    }

    // How often, and the one button that does it.
    let most = num(&r["times"]).max(0.0) as u64;
    *times = (*times).clamp(1, most.max(1));
    let small = |x: f32, wide: f32| Rect::from_min_size(foot.min + vec2(x, 9.0), vec2(wide, 36.0));
    if kit.button_at(ui, small(0.0, 36.0), "−", Kind::Plain, *times > 1).clicked() {
        *times -= 1;
    }
    let n = kit.words.number(*times as f64, 0);
    kit.write(&p, foot.left_center() + vec2(62.0, 0.0), Align2::CENTER_CENTER, &n, BIG, TEXT, Weight::Bold);
    if kit.button_at(ui, small(88.0, 36.0), "+", Kind::Plain, *times < most).clicked() {
        *times += 1;
    }
    if kit.button_at(ui, small(130.0, 58.0), &kit.say("bag.max"), Kind::Plain, *times < most).clicked() {
        *times = most;
    }
    let words = if *times == 1 {
        kit.say("bag.make_one")
    } else {
        kit.words.with("bag.make_times", &[("n", &kit.words.number(*times as f64, 0))])
    };
    let go = Rect::from_min_max(foot.min + vec2(202.0, 2.0), foot.max - vec2(0.0, 2.0));
    kit.button_at(ui, go, &words, Kind::Main, most >= *times)
        .clicked()
        .then(|| Next::Wish(json!({"do": "craft_by_hand", "recipe": r["recipe"], "times": *times})))
}

/// Gives the fuller side more columns, so that both end up about as high. The columns of the
/// chest, and how many rows are in sight.
fn share_columns(chest: usize, bag: usize, both: usize) -> (usize, usize) {
    let rows = |c: usize| chest.div_ceil(c).max(bag.div_ceil(both - c));
    let best = (FEWEST_COLUMNS..=both - FEWEST_COLUMNS).min_by_key(|c| rows(*c)).unwrap_or(both / 2);
    (best, rows(best).clamp(3, MOST_ROWS))
}

fn slots_of(answer: &Value) -> usize {
    (num(&answer["slots"]) as usize).max(list(&answer["stacks"]).len())
}

fn total(stacks: &[Value], item: &str) -> f64 {
    stacks.iter().filter(|s| s["item"] == item).map(|s| num(&s["amount"])).sum()
}

/// Every item once, in their order.
fn items(stacks: &[Value]) -> Vec<&str> {
    let mut found = vec![];
    for s in stacks {
        let item = text_of(&s["item"]);
        if !found.contains(&item) {
            found.push(item);
        }
    }
    found
}
