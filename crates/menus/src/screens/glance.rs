//! A small card beside the middle of the screen: what the thing looked at does, what a belt
//! carries, and why something stands still, back to where that begins.

use crate::kit::*;
use crate::look::*;
use egui::{pos2, vec2, Color32, Painter, Rect, Vec2};
use serde_json::Value;

const WIDE: f32 = 320.0;
/// From the middle of the screen, so that the card never covers what is looked at.
const ASIDE: Vec2 = vec2(56.0, 26.0);
/// The most lines about marks.
const SIGNS: usize = 5;

/// "Steam engine, 40 m north".
fn placed(kit: &Kit, thing: &Value) -> String {
    let name = kit.words.name(text_of(&thing["kind"]), text_of(&thing["id"]));
    if thing["m"].is_null() {
        return name;
    }
    let way = kit.say(&format!("notebook.way.{}", num(&thing["eighth"])));
    kit.words.with("glance.place", &[("name", &name), ("m", &kit.words.number(num(&thing["m"]), 0)), ("way", &way)])
}

/// The state of a thing in a few words.
fn state(kit: &Kit, thing: &Value) -> String {
    let (state, about) = (text_of(&thing["state"]), text_of(&thing["about"]));
    let any = if about.is_empty() && matches!(state, "waiting" | "blocked") { ".any" } else { "" };
    let key =
        if state == "no_exit" { "glance.state.no_exit".to_owned() } else { format!("machine.state.{state}{any}") };
    kit.words.with(&key, &[("item", &kit.words.name("item", about))])
}

/// What lies behind the last thing of the chain. Empty when its state says it all.
fn beginning(kit: &Kit, why: &Value) -> String {
    let (key, about) = (text_of(&why["beginning"]), text_of(&why["about"]));
    if key.is_empty() {
        return String::new();
    }
    let any = if about.is_empty() && matches!(key, "nobody_brings" | "nobody_takes") { ".any" } else { "" };
    let item = kit.words.name("item", about);
    let goods = kit.words.name("item", text_of(&why["goods"]));
    kit.words.with(
        &format!("glance.{key}{any}"),
        &[("item", &item), ("goods", &goods), ("other", &placed(kit, &why["other"]))],
    )
}

/// Why it stands, in one or two sentences. Empty when there is nothing more to say than its state.
pub fn because(kit: &Kit, why: &Value) -> String {
    let more = beginning(kit, why);
    if num(&why["steps"]) < 2.0 {
        return more;
    }
    let begins = kit.words.with("glance.begins", &[("root", &placed(kit, why)), ("state", &state(kit, why))]);
    if more.is_empty() {
        begins
    } else {
        format!("{begins} {more}")
    }
}

/// One line of the page of the whole factory: where something begins, and how much it holds up.
pub fn root(kit: &Kit, why: &Value) -> String {
    let mut line = kit.words.with("notebook.root", &[("root", &placed(kit, why)), ("state", &state(kit, why))]);
    let more = beginning(kit, why);
    if !more.is_empty() {
        line = format!("{line}. {}", more.trim_end_matches('.'));
    }
    let others = num(&why["others"]);
    if others >= 1.0 {
        line = kit.words.with("notebook.root_holds", &[("line", &line), ("n", &kit.words.number(others, 0))]);
    }
    line
}

/// The lines under the name, each with its colour.
fn lines(kit: &Kit, a: &Value) -> Vec<(String, Color32)> {
    // One's own first: those one looks for.
    let mut signs: Vec<&Value> = list(&a["signs"]).iter().collect();
    signs.sort_by_key(|s| !yes(&s["own"]));
    let more = signs.len().saturating_sub(SIGNS);
    let marked = signs.into_iter().take(SIGNS).map(|s| {
        let key = if yes(&s["worn"]) { "sign.worn" } else { "sign.goods" };
        (super::signs::words(kit, key, s), super::signs::colour(s))
    });
    // What others have is a closed book, but for the marks on it.
    let mut all = if yes(&a["theirs"]) { vec![] } else { own_lines(kit, a) };
    all.extend(marked);
    if more > 0 {
        all.push((kit.words.with("sign.more", &[("n", &more.to_string())]), SOFT));
    }
    all
}

fn own_lines(kit: &Kit, a: &Value) -> Vec<(String, Color32)> {
    let w = &kit.words;
    let belt = &a["belt"];
    if !belt.is_null() {
        let most = w.number(num(&belt["most"]), 0);
        let goods: Vec<String> = list(&belt["goods"]).iter().map(|g| w.name("item", text_of(&g["item"]))).collect();
        let flow = if belt["backed_up"] == true {
            (w.say("glance.belt_full"), BAD)
        } else if goods.is_empty() {
            (w.with("glance.belt_empty", &[("most", &most)]), SOFT)
        } else {
            (w.with("glance.belt", &[("n", &w.number(num(&belt["per_min"]), 0)), ("most", &most)]), TEXT)
        };
        let named = Some((goods.join(", "), TEXT)).filter(|g| !g.0.is_empty());
        return named.into_iter().chain([flow]).collect();
    }
    if let Some(holds) = a["holds"].as_array() {
        if holds.is_empty() {
            return vec![(w.say("glance.store_empty"), SOFT)];
        }
        return holds
            .iter()
            .map(|h| (format!("{} × {}", w.number(num(&h["amount"]), 0), w.name("item", text_of(&h["item"]))), TEXT))
            .collect();
    }
    let mut all = vec![];
    if a["kind"] == "machine" {
        if a["why"].is_null() {
            // A field or vein is no recipe and has no product here.
            let work = text_of(&a["work"]);
            let made = w.product_of(work);
            if made != work {
                all.push((w.with("glance.makes", &[("item", &w.name("item", made))]), TEXT));
            }
        }
        all.push((state(kit, a), if a["why"].is_null() { TEXT } else { BAD }));
    } else if !a["why"].is_null() {
        all.push((state(kit, a), BAD));
    }
    let because = because(kit, &a["why"]);
    if !because.is_empty() {
        all.push((because, TEXT));
    }
    if let Some(n) = a["worked_pct"].as_f64() {
        all.push((w.with("glance.worked", &[("n", &w.number(n, 0))]), SOFT));
    }
    all
}

pub fn show(p: &Painter, kit: &Kit, a: &Value, screen: Rect) {
    if text_of(&a["id"]).is_empty() {
        return;
    }
    let lines: Vec<_> = lines(kit, a)
        .into_iter()
        .map(|(words, colour)| (p.layout(words, Weight::Regular.font(SMALL + 1.0), colour, WIDE - 28.0), colour))
        .collect();
    let tall = 42.0 + lines.iter().map(|l| l.0.size().y + 4.0).sum::<f32>();
    let on = Rect::from_min_size(screen.center() + ASIDE, vec2(WIDE, tall));
    kit.look.plate(p, "leaf", on.expand(4.0));
    let (kind, id) = (text_of(&a["kind"]), text_of(&a["id"]));
    let icon = Rect::from_min_size(on.min + vec2(12.0, 8.0), Vec2::splat(24.0));
    let name = if kind == "person" {
        super::signs::draw(p, icon.center(), &a["signs"][0], 24.0);
        kit.say("glance.person")
    } else {
        kit.draw_icon(p, &super::hud::icon_of(kind, id), icon, Color32::WHITE);
        kit.words.name(kind, id)
    };
    kit.write_in(p, pos2(on.left() + 44.0, on.top() + 9.0), WIDE - 58.0, &name, BODY, HEAD, Weight::Bold);
    let mut y = on.top() + 38.0;
    for (galley, colour) in lines {
        let long = galley.size().y;
        p.galley(pos2(on.left() + 14.0, y), galley, colour);
        y += long + 4.0;
    }
}
