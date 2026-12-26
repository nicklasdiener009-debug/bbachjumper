//! What happened a moment ago, in one list with what the team says, low on the left.
//! Each line has a colour at its edge: gold for good news, red for what can't wait.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::words::Words;
use egui::{pos2, vec2, Align2, Color32, Painter, Rect, Vec2};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Seconds a line stays, and what can't wait.
const STAYS: f64 = 12.0;
const BAD_STAYS: f64 = 20.0;
/// Seconds a line takes to go.
const FADES: f64 = 0.6;
const SHOWN: usize = 6;
const WIDE: f32 = 420.0;
const EDGE: f32 = 3.0;
/// The moment of something new: seconds it stays and takes to come, its width, and the most pictures.
const MOMENT: f64 = 7.0;
const COMES: f64 = 0.3;
const MOMENT_WIDE: f32 = 460.0;
const PICTURES: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Plain,
    Good,
    Bad,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub words: String,
    pub mood: Mood,
    /// The same news again takes the place of the line before.
    same: String,
    n: f64,
    at: f64,
}

/// Something new for the team, shown large for a moment, over whatever is open.
struct Moment {
    title: &'static str,
    name: String,
    /// What it opens: kind and id.
    gets: Vec<(String, String)>,
    at: f64,
}

#[derive(Default)]
pub struct News {
    lines: Vec<Line>,
    moment: Option<Moment>,
    /// The players of the team, for when one leaves.
    names: BTreeMap<u64, String>,
}

fn mood(what: &str) -> Mood {
    match what {
        "raiders"
        | "wall_attacked"
        | "part_stolen"
        | "part_lost"
        | "alarm"
        | "alarm_seen"
        | "was_false"
        | "alarm_by"
        | "spiked"
        | "fell_hard"
        | "snared"
        | "stray"
        | "wolf"
        | "boar"
        | "hounds"
        | "hound_holds"
        | "cart_robbed"
        | "trip_lost"
        | "hunted"
        | "danger_high"
        | "flood"
        | "flood_higher"
        | "drowning"
        | "wall_broken"
        | "sign_stored"
        | "sign_carried"
        | "sign_worn"
        | "sign_sold"
        | "sign_sold_away"
        | "spider_caught"
        | "spider_trapped"
        | "spider_crushed"
        | "spider_drowned"
        | "spider_hurt"
        | "spider_lost_learned" => Mood::Bad,
        "unlocked" | "stage" | "finished" | "foal" | "raid_on" | "raiding" | "part_back" | "wall_stands"
        | "trip_home" | "find_foretold" | "find_fell" | "find_ours" | "call_foretold" | "call_began" | "call_ours"
        | "vein_glows" | "vein_cracked" | "vein_heart" | "flood_full" | "flood_done" | "logs_landed" | "skill"
        | "breach" | "floor_hollow" | "guard_rises" | "sign_back" | "spider_here" | "spider_learned" => Mood::Good,
        _ if what.starts_with("ranked_") => Mood::Good,
        _ => Mood::Plain,
    }
}

impl News {
    /// Adds a line and gives it back; none for what isn't worth one.
    pub fn hear(&mut self, w: &Words, news: &Value, now: f64) -> Option<Line> {
        let what = text_of(&news["what"]);
        let mut news = news.clone();
        let player = news["player"].as_u64().unwrap_or(0);
        if what == "joined" {
            self.names.insert(player, text_of(&news["name"]).to_owned());
            if yes(&news["me"]) {
                return None;
            }
        }
        if what == "left" {
            // Whoever isn't known is of another team.
            news["name"] = json!(self.names.remove(&player)?);
        }
        if what == "skill" && !yes(&news["me"]) {
            // What strangers can do is not announced.
            news["name"] = json!(self.names.get(&player)?);
        }
        let about = ["item", "unlock", "stage", "skill", "name", "find", "call"].map(|k| text_of(&news[k])).concat()
            + text_of(&news["by"]);
        // Each alarm that rings is told, so that one can see which way they go.
        let about = if what == "alarm_by" { format!("{about}{}", news["at"]["entity"]) } else { about };
        // Goods made or taken one after another are one line that counts, and so are the voices for a raid.
        let same = if what == "left" { format!("joined{about}") } else { format!("{what}{about}{}", news["hour"]) };
        let before = self.lines.iter().position(|l| l.same == same && now - l.at < STAYS).map(|n| self.lines.remove(n));
        let mut n = num(&news["n"]);
        if matches!(what, "crafted" | "in_sack" | "sign_back" | "sign_sold" | "sign_sold_away") {
            n += before.map_or(0.0, |l| l.n);
        }
        // A new stage comes with its unlock and outranks it.
        let staged = |m: &Moment| m.title == "news.moment.stage" && now - m.at < 1.0;
        if what == "stage" {
            let name = w.name("stage", text_of(&news["stage"]));
            self.moment = Some(Moment { title: "news.moment.stage", name, gets: vec![], at: now });
        } else if what == "unlocked" && !self.moment.as_ref().is_some_and(staged) {
            let pair = |g: &Value| (text_of(&g[0]).to_owned(), text_of(&g[1]).to_owned());
            let gets = list(&news["gets"]).iter().map(pair).collect();
            let name = w.name("unlock", text_of(&news["unlock"]));
            self.moment = Some(Moment { title: "news.moment.unlocked", name, gets, at: now });
        }
        let line = Line { words: said(w, what, &news, n), mood: mood(what), same, n, at: now };
        self.lines.push(line.clone());
        // More than enough for a busy raid.
        let old = self.lines.len().saturating_sub(4 * SHOWN);
        self.lines.drain(..old);
        Some(line)
    }

    /// The large plate high in the middle. `key` leads to the path's page.
    pub fn show_moment(&self, p: &Painter, kit: &Kit, key: Option<&str>, screen: Rect, now: f64) {
        let Some(m) = self.moment.as_ref().filter(|m| now - m.at < MOMENT) else { return };
        let age = now - m.at;
        let seen = (age / COMES).min((MOMENT - age) / FADES).clamp(0.0, 1.0) as f32;
        let mut p = p.clone();
        p.multiply_opacity(seen);
        let gets = &m.gets[..m.gets.len().min(PICTURES)];
        let tall = 104.0 + if gets.is_empty() { 0.0 } else { 56.0 } + if key.is_some() { 24.0 } else { 0.0 };
        // It settles from a little above.
        let top = screen.top() + screen.height() * 0.13 - (1.0 - seen) * 12.0;
        let on = Rect::from_min_size(pos2(screen.center().x - MOMENT_WIDE / 2.0, top), vec2(MOMENT_WIDE, tall));
        fine::panel(&p, on);
        let mid = on.center().x;
        let title = kit.say(m.title);
        kit.write(&p, pos2(mid, on.top() + 24.0), Align2::CENTER_CENTER, &title, BODY, GOLD, Weight::Bold);
        kit.write(&p, pos2(mid, on.top() + 58.0), Align2::CENTER_CENTER, &m.name, 34.0, HEAD, Weight::Title);
        fine::rod(&p, pos2(on.left() + 40.0, on.top() + 86.0), on.width() - 80.0);
        let mut y = on.top() + 98.0;
        if !gets.is_empty() {
            let mut x = mid - (gets.len() as f32 * 52.0 - 8.0) / 2.0;
            for (kind, id) in gets {
                let icon = if kind == "recipe" {
                    format!("item.{}", kit.words.product_of(id))
                } else {
                    format!("{kind}.{id}")
                };
                kit.draw_icon(&p, &icon, Rect::from_min_size(pos2(x, y), Vec2::splat(44.0)), Color32::WHITE);
                x += 52.0;
            }
            y += 56.0;
        }
        if let Some(key) = key {
            let words = kit.words.with("news.moment.see", &[("key", key)]);
            kit.write(&p, pos2(mid, y + 10.0), Align2::CENTER_CENTER, &words, SMALL, SOFT, Weight::Regular);
        }
    }

    /// `talk` is what the team said, each with its `age`; `looked` is when that was asked.
    pub fn show(&self, p: &Painter, talk: &Value, looked: f64, screen: Rect, now: f64) {
        let news = self.lines.iter().rev().map(|l| {
            let (colour, stays) = match l.mood {
                Mood::Plain => (SOFT, STAYS),
                Mood::Good => (GOLD, STAYS),
                Mood::Bad => (BAD, BAD_STAYS),
            };
            (now - l.at, l.words.clone(), colour, stays)
        });
        let said = list(&talk["lines"]).iter().map(|l| {
            let words = format!("{}: {}", text_of(&l["name"]), text_of(&l["text"]));
            (num(&l["age"]) + now - looked, words, CALM, STAYS)
        });
        let mut all: Vec<(f64, String, Color32, f64)> = news.chain(said).filter(|l| l.0 < l.3).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut foot = screen.bottom() - 150.0;
        for (age, words, colour, stays) in all.into_iter().take(SHOWN) {
            let mut p = p.clone();
            p.multiply_opacity(((stays - age) / FADES).clamp(0.0, 1.0) as f32);
            let galley = p.layout(words, Weight::Medium.font(SMALL), TEXT, WIDE);
            let size = galley.size() + vec2(18.0 + EDGE, 8.0);
            let on = Rect::from_min_size(pos2(screen.left() + 16.0, foot - size.y), size);
            p.rect_filled(on, 0.0, fine::DEEP.gamma_multiply(0.8));
            p.rect_filled(Rect::from_min_size(on.min, vec2(EDGE, size.y)), 0.0, colour);
            p.galley(on.min + vec2(9.0 + EDGE, 4.0), galley, TEXT);
            foot = on.top() - 5.0;
        }
    }
}

/// The line itself, with where it is when that is known: "A wall is under attack, 40 m north".
fn said(w: &Words, what: &str, news: &Value, n: f64) -> String {
    let mut name = text_of(&news["name"]).to_owned();
    for kind in ["item", "unlock", "stage"] {
        let id = text_of(&news[kind]);
        if !id.is_empty() {
            name = w.name(kind, id);
        }
    }
    for kind in ["find", "call"] {
        let id = text_of(&news[kind]);
        if !id.is_empty() {
            name = w.say(&format!("{kind}.{id}"));
        }
    }
    if name.is_empty() && !text_of(&news["at"]["id"]).is_empty() {
        name = w.name(text_of(&news["at"]["kind"]), text_of(&news["at"]["id"]));
    }
    let hour = format!("{:02}:00", num(&news["hour"]) as u64);
    if what == "skill" {
        let skill = w.name("skill", text_of(&news["skill"]));
        return if name.is_empty() { format!("{skill}!") } else { format!("{name}: {skill}!") };
    }
    let gaps = [
        ("name", &*name),
        ("n", &w.number(n, 0)),
        ("of", &w.number(num(&news["of"]), 0)),
        ("hour", &hour),
        ("by", text_of(&news["by"])),
    ];
    let words = w.with(&format!("news.{what}"), &gaps);
    let at = &news["at"];
    if at["m"].is_null() {
        return words;
    }
    let way = w.say(&format!("notebook.way.{}", num(&at["eighth"])));
    w.with("glance.place", &[("name", &words), ("m", &w.number(num(&at["m"]), 0)), ("way", &way)])
}

#[cfg(test)]
mod tests {
    use super::{Mood, News};
    use crate::words::Words;
    use serde_json::json;

    #[test]
    fn the_same_news_is_one_line_and_strangers_leave_unseen() {
        let w = Words::new(json!({"texts": {"item.peg.name": "Peg"}}));
        let mut news = News::default();
        let peg = json!({"what": "crafted", "item": "peg", "n": 4});
        assert_eq!(news.hear(&w, &peg, 1.0).unwrap().words, "Made 4 × Peg");
        assert_eq!(news.hear(&w, &peg, 2.0).unwrap().words, "Made 8 × Peg");
        assert_eq!(news.lines.len(), 1);
        assert_eq!(news.hear(&w, &peg, 60.0).unwrap().words, "Made 4 × Peg", "that was long ago");

        let wall = json!({"what": "wall_attacked", "at": {"m": 40.2, "eighth": 0}});
        let line = news.hear(&w, &wall, 61.0).unwrap();
        assert_eq!((line.words.as_str(), line.mood), ("A wall is under attack, 40 m north", Mood::Bad));

        let snare = |entity, m| json!({"what": "alarm_by", "at": {"kind": "structure", "id": "snare", "entity": entity, "m": m, "eighth": 2}});
        let w = Words::new(json!({"texts": {"structure.snare.name": "Snare"}}));
        assert_eq!(news.hear(&w, &snare(1, 12.0), 61.0).unwrap().words, "Alarm! Snare, 12 m east");
        let before = news.lines.len();
        news.hear(&w, &snare(2, 30.0), 61.5);
        assert_eq!(news.lines.len(), before + 1, "another one rings too");
        let star = json!({"what": "find_fell", "find": "fallen_star", "at": {"m": 145.0, "eighth": 1}});
        assert_eq!(news.hear(&w, &star, 61.6).unwrap().words, "It is down: The Fallen Star, 145 m north-east");

        let joined = |player, me| json!({"what": "joined", "player": player, "name": "Ash", "me": me});
        assert!(news.hear(&w, &joined(1, true), 62.0).is_none(), "oneself");
        assert_eq!(news.hear(&w, &joined(2, false), 62.0).unwrap().words, "Ash joined");
        assert_eq!(news.hear(&w, &json!({"what": "left", "player": 2}), 63.0).unwrap().words, "Ash left");
        assert!(news.hear(&w, &json!({"what": "left", "player": 9}), 63.0).is_none(), "of another team");
    }
}
