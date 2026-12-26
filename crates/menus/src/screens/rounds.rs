//! The rounds of horse carts, rail carts and barges, as seen from one of their yards.

use super::round_plan::{goods, wait, Plan};
use crate::kit::*;
use crate::look::*;
use crate::Next;
use egui::{vec2, Ui};
use serde_json::{json, Value};

/// How many of one thing an offer can ask or give.
const LOTS: [u32; 6] = [1, 5, 10, 20, 50, 100];

/// The offer being put together at this yard.
#[derive(Default)]
pub struct Draft {
    give: String,
    want: String,
    /// Which of `LOTS`, for giving and for wanting.
    lots: [usize; 2],
    /// The round being planned, if one is.
    plan: Option<Plan>,
}

/// Where a vehicle is on its round and what it has with it, with a way to get it back.
fn on_the_round(ui: &mut Ui, kit: &Kit, one: &Value) -> Option<Next> {
    let name = kit.words.name("transport", text_of(&one["kind"]));
    let stop = (num(&one["stop"]) as u64 + 1).to_string();
    let left = num(&one["left_s"]).ceil();
    let time = if left < 100.0 {
        kit.words.with("rounds.in_seconds", &[("n", &left.to_string())])
    } else {
        kit.words.with("rounds.in_minutes", &[("n", &(left / 60.0).ceil().to_string())])
    };
    let key = match (text_of(&one["why"]), left > 0.0) {
        ("", true) => "rounds.cart.drives".to_owned(),
        ("", false) => "rounds.cart.stands".to_owned(),
        (why, _) => format!("rounds.cart.{why}"),
    };
    let waits = !text_of(&one["why"]).is_empty();
    let load: Vec<String> = list(&one["load"])
        .iter()
        .map(|s| {
            let item = text_of(&s["item"]);
            format!("{} {}", kit.words.amount(item, num(&s["amount"])), kit.words.name("item", item))
        })
        .collect();
    let load = match load.is_empty() {
        true => kit.say("rounds.cart.empty"),
        false => kit.words.with("rounds.cart.load", &[("load", &load.join(&kit.say("machine.comma")))]),
    };
    let mut next = None;
    ui.horizontal(|ui| {
        if yes(&one["near"]) {
            let label = kit.say("rounds.take_back");
            if kit.button(ui, &label, Kind::Plain, true, vec2(130.0, 30.0)).clicked() {
                next = Some(Next::Wish(json!({"do": "give_back", "entity": one["cart"]})));
            }
        }
        ui.vertical(|ui| {
            let words = kit.words.with(&key, &[("cart", &name), ("n", &stop), ("time", &time)]);
            kit.line(ui, words, BODY, if waits { GOLD } else { TEXT }, Weight::Regular);
            kit.line(ui, load, SMALL, SOFT, Weight::Regular);
        });
    });
    next
}

/// What the chest holds, what can be asked for, and the buttons to put up or withdraw the offer.
fn offer_here(ui: &mut Ui, kit: &Kit, yard: u64, rounds: &Value, stacks: &Value, draft: &mut Draft) -> Option<Next> {
    let item = |id: &str| kit.words.name("item", id);
    let line = |terms: &Value| {
        kit.words.with(
            "rounds.offer_terms",
            &[
                ("want_n", &kit.words.number(num(&terms["want_n"]), 0)),
                ("want", &item(text_of(&terms["want"]))),
                ("give_n", &kit.words.number(num(&terms["give_n"]), 0)),
                ("give", &item(text_of(&terms["give"]))),
            ],
        )
    };
    let mine = &rounds["offer"];
    if !mine.is_null() {
        kit.text(ui, line(mine), BODY, TEXT, Weight::Regular);
        let label = kit.say("rounds.withdraw");
        let button = kit.button(ui, &label, Kind::Plain, true, vec2(220.0, 34.0));
        return button.clicked().then(|| Next::Wish(json!({"do": "withdraw", "entity": yard})));
    }
    let pick = |ui: &mut Ui, title: &str, chosen: &mut String, lot: &mut usize, all: Vec<&str>| {
        kit.text(ui, kit.say(title), BODY, SOFT, Weight::Regular);
        ui.horizontal_wrapped(|ui| {
            for id in all {
                let kind = if chosen == id { Kind::Chosen } else { Kind::Plain };
                if kit.button(ui, &item(id), kind, true, vec2(170.0, 30.0)).clicked() {
                    *chosen = id.to_string();
                }
            }
        });
        ui.horizontal(|ui| {
            for (n, size) in LOTS.iter().enumerate() {
                let kind = if *lot == n { Kind::Chosen } else { Kind::Plain };
                if kit.button(ui, &size.to_string(), kind, true, vec2(56.0, 30.0)).clicked() {
                    *lot = n;
                }
            }
        });
    };
    let held = list(stacks).iter().map(|s| text_of(&s["item"])).collect();
    let wants = list(&rounds["wants"]).iter().map(text_of).collect();
    pick(ui, "rounds.give", &mut draft.give, &mut draft.lots[0], held);
    pick(ui, "rounds.want", &mut draft.want, &mut draft.lots[1], wants);
    let ready = !draft.give.is_empty() && !draft.want.is_empty() && draft.give != draft.want;
    let button = kit.button(ui, &kit.say("rounds.offer"), Kind::Main, ready, vec2(220.0, 34.0));
    button.clicked().then(|| {
        Next::Wish(json!({"do": "offer", "entity": yard,
            "give": draft.give, "give_n": LOTS[draft.lots[0]], "want": draft.want, "want_n": LOTS[draft.lots[1]]}))
    })
}

/// What the rounds of this yard are called.
pub fn title(rounds: &Value) -> &'static str {
    match text_of(&rounds["way"]) {
        "rail" => "rounds.title.rail",
        "water" => "rounds.title.water",
        _ => "rounds.title",
    }
}

/// `yard` is the one the player stands at, `stacks` what is in it. Returns the wish, and whether
/// to go back to the chest.
pub fn show(ui: &mut Ui, kit: &Kit, yard: u64, rounds: &Value, stacks: &Value, draft: &mut Draft) -> (Next, bool) {
    let w = kit.window(ui, &kit.say(title(rounds)), vec2(940.0, 600.0));
    let mut next = if w.closed { Next::Close } else { Next::Stay };
    let mut room = w.room;
    let head = cut_top(&mut room, 40.0);
    let back = egui::Rect::from_min_size(head.min, vec2(96.0, 34.0));
    let left = kit.button_at(ui, back, &kit.say("machine.back"), Kind::Plain, true).clicked();
    // Which way a yard lies and how far: nothing else tells two of them apart.
    let place = |y: &Value| {
        if yes(&y["here"]) {
            return kit.say("rounds.here");
        }
        let toward = kit.say(&format!("rounds.toward.{}", text_of(&y["toward"])));
        let meters = kit.words.number(num(&y["meters"]), 0);
        match y["team"].as_u64() {
            Some(team) => kit
                .words
                .with("rounds.their_yard", &[("team", &team.to_string()), ("meters", &meters), ("toward", &toward)]),
            None => kit.words.with("rounds.yard", &[("meters", &meters), ("toward", &toward)]),
        }
    };
    if let Some(plan) = &mut draft.plan {
        let (wish, done) = scrolled(ui, room, "round_plan", |ui| plan.show(ui, kit, rounds, &place));
        if done || left {
            draft.plan = None;
        }
        return (wish.unwrap_or(next), false);
    }
    scrolled(ui, room, "rounds", |ui| {
        let routes = list(&rounds["routes"]);
        if routes.is_empty() {
            kit.text(ui, kit.say("rounds.none"), BODY, SOFT, Weight::Regular);
        }
        for (n, route) in routes.iter().enumerate() {
            let number = (n + 1).to_string();
            let carts = kit.words.number(num(&route["carts"]), 0);
            kit.heading(ui, &kit.words.with("rounds.round", &[("n", &number), ("carts", &carts)]));
            for (i, stop) in list(&route["stops"]).iter().enumerate() {
                let (i, at) = ((i + 1).to_string(), place(stop));
                let words = if stop["team"].is_null() {
                    let what = kit.say(if yes(&stop["load"]) { "rounds.load" } else { "rounds.unload" });
                    let gaps = [
                        ("n", &*i),
                        ("what", &*what),
                        ("yard", &*at),
                        ("goods", &*goods(kit, stop)),
                        ("wait", &*wait(kit, stop)),
                    ];
                    kit.words.with("rounds.line", &gaps)
                } else {
                    kit.words.with("rounds.trades", &[("n", &i), ("yard", &at)])
                };
                kit.text(ui, words, BODY, TEXT, Weight::Regular);
            }
            for (i, one) in list(&route["on"]).iter().enumerate() {
                if let Some(wish) = ui.push_id((n, "on", i), |ui| on_the_round(ui, kit, one)).inner {
                    next = wish;
                }
            }
            ui.push_id(n, |ui| {
                ui.horizontal(|ui| {
                    for kind in list(&rounds["kinds"]).iter().map(text_of) {
                        let name = kit.words.name("transport", kind);
                        let label = kit.words.with("rounds.add", &[("cart", &name)]);
                        let button = kit.button(ui, &label, Kind::Main, true, vec2(220.0, 34.0));
                        kit.speak(&button, &format!("{number}: {label}"), true);
                        if button.clicked() {
                            next = Next::Wish(json!({"do": "add_cart", "route": route["route"], "kind": kind}));
                        }
                    }
                    let label = kit.say("rounds.change");
                    let button = kit.button(ui, &label, Kind::Plain, true, vec2(120.0, 34.0));
                    kit.speak(&button, &format!("{number}: {label}"), true);
                    if button.clicked() {
                        draft.plan = Some(Plan::of(route));
                    }
                    // While carts drive it, it can't end.
                    let free = num(&route["carts"]) == 0.0;
                    let label = kit.say("rounds.end");
                    let button = kit.button(ui, &label, Kind::Plain, free, vec2(150.0, 34.0));
                    kit.speak(&button, &format!("{number}: {label}"), free);
                    if button.clicked() {
                        next = Next::Wish(json!({"do": "end_round", "route": route["route"]}));
                    }
                });
            });
            ui.add_space(8.0);
        }
        kit.heading(ui, &kit.say("rounds.new"));
        let yards = list(&rounds["yards"]);
        if yards.is_empty() {
            kit.text(ui, kit.say("rounds.no_yard"), BODY, SOFT, Weight::Regular);
        }
        for other in yards {
            let label = kit.words.with("rounds.to", &[("yard", &place(other))]);
            if kit.button(ui, &label, Kind::Plain, true, vec2(420.0, 34.0)).clicked() {
                next = Next::Wish(json!({"do": "new_round", "entity": yard, "to": other["yard"]}));
            }
        }
        if !yards.is_empty() && kit.button(ui, &kit.say("rounds.plan"), Kind::Plain, true, vec2(420.0, 34.0)).clicked()
        {
            draft.plan = Some(Plan::new(yard));
        }
        kit.heading(ui, &kit.say("rounds.trade"));
        if list(&rounds["offers"]).is_empty() {
            kit.text(ui, kit.say("rounds.no_offers"), BODY, SOFT, Weight::Regular);
        }
        for (n, offer) in list(&rounds["offers"]).iter().enumerate() {
            let terms = &offer["terms"];
            let item = |key: &str| kit.words.name("item", text_of(&terms[key]));
            let amount = |key: &str| kit.words.number(num(&terms[key]), 0);
            let words = kit.words.with(
                "rounds.their_offer",
                &[
                    ("yard", &place(offer)),
                    ("want_n", &amount("want_n")),
                    ("want", &item("want")),
                    ("give_n", &amount("give_n")),
                    ("give", &item("give")),
                ],
            );
            kit.text(ui, words, BODY, TEXT, Weight::Regular);
            let label = kit.say("rounds.trade_there");
            let button = kit.button(ui, &label, Kind::Plain, true, vec2(220.0, 34.0));
            kit.speak(&button, &format!("{}: {label}", n + 1), true);
            if button.clicked() {
                next = Next::Wish(json!({"do": "trade_round", "entity": yard, "to": offer["yard"]}));
            }
        }
        kit.heading(ui, &kit.say("rounds.yours"));
        if let Some(wish) = offer_here(ui, kit, yard, rounds, stacks, draft) {
            next = wish;
        }
    });
    (next, left)
}
