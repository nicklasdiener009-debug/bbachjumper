//! What happened a moment ago, in one list with what the team says, low on the right.
//! What can't wait is said in red.

use super::stage::DELIVERY;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::words::Words;
use egui::{pos2, vec2, Align, Color32, Painter, Rect, Vec2};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Seconds a line stays, and what can't wait.
const STAYS: f64 = 12.0;
const BAD_STAYS: f64 = 20.0;
/// Seconds a line takes to go.
const FADES: f64 = 0.6;
const SHOWN: usize = 6;
const WIDE: f32 = 420.0;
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
    /// The goods it is about, or empty.
    item: String,
    /// How many of what was made by hand are in the bag now.
    total: Option<f64>,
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
    /// Said under it, in place of the key that leads to the path.
    foot: Option<String>,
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
        | "weaver_gave_up"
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
        | "wolf_snarls"
        | "boar"
        | "grass_fire"
        | "hour_night"
        | "hour_storm"
        | "stag"
        | "hounds"
        | "hound_holds"
        | "hound_growls"
        | "cart_robbed"
        | "trip_lost"
        | "hunted"
        | "danger_high"
        | "flood"
        | "flood_higher"
        | "drowning"
        | "wall_broken"
        | "dam_forced"
        | "dam_broken"
        | "dam_drier"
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
        | "spider_lost_learned"
        | "apprentice_lost"
        | "apprentice_down"
        | "hungry"
        | "thirsty"
        | "starving"
        | "parched" => Mood::Bad,
        "unlocked" | "stage" | "finished" | "foal" | "raid_on" | "raiding" | "part_back" | "wall_stands"
        | "trip_home" | "find_foretold" | "find_fell" | "find_ours" | "call_foretold" | "call_began" | "call_ours"
        | "vein_glows" | "vein_cracked" | "vein_heart" | "flood_full" | "flood_done" | "logs_landed" | "skill"
        | "skill_grew" | "work_made" | "lode_found" | "rod_deep" | "breach" | "floor_hollow" | "guard_rises"
        | "sign_back" | "spider_here" | "spider_learned" | "contest_ours" | "dam_opened" | "dam_breached"
        | "apprentice_learned" | "treat_mate_done" | "treated_by_done" | "flock_follows" | "horse_tamed" => Mood::Good,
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
        if matches!(what, "skill" | "work_made") && !yes(&news["me"]) {
            // What strangers can do is not announced.
            news["name"] = json!(self.names.get(&player)?);
        }
        let about =
            ["item", "unlock", "stage", "skill", "work", "name", "find", "call"].map(|k| text_of(&news[k])).concat()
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
            self.moment = Some(Moment { title: "news.moment.stage", name, gets: vec![], foot: None, at: now });
        } else if what == "unlocked" && !self.moment.as_ref().is_some_and(staged) {
            let pair = |g: &Value| (text_of(&g[0]).to_owned(), text_of(&g[1]).to_owned());
            let gets = list(&news["gets"]).iter().map(pair).collect();
            let name = w.name("unlock", text_of(&news["unlock"]));
            self.moment = Some(Moment { title: "news.moment.unlocked", name, gets, foot: None, at: now });
        }
        let work = text_of(&news["work"]).to_owned();
        if what == "work_made" {
            // It looks like the thing that stands for it.
            news["item"] = json!(w.text("work", &work, "like"));
            if yes(&news["me"]) {
                let gets = vec![("item".to_owned(), text_of(&news["item"]).to_owned())];
                let name = w.name("work", &work);
                self.moment = Some(Moment { title: "news.moment.work", name, gets, foot: None, at: now });
            }
        }
        if what == "lode_found" {
            let (name, gets) = (w.name("item", text_of(&news["item"])), text_of(&news["item"]).to_owned());
            let gets = vec![("item".into(), gets)];
            self.moment = Some(Moment { title: "news.moment.lode", name, gets, foot: None, at: now });
        }
        let item = text_of(&news["item"]).to_owned();
        let line = Line { words: said(w, what, &news, n), mood: mood(what), item, total: None, same, n, at: now };
        self.lines.push(line.clone());
        // More than enough for a busy raid.
        let old = self.lines.len().saturating_sub(4 * SHOWN);
        self.lines.drain(..old);
        Some(line)
    }

    /// Looks how many there are now of what was made by hand.
    pub fn count(&mut self, door: &dyn crate::Door, now: f64) {
        let made = |l: &&mut Line| l.same.starts_with("crafted") && now - l.at < STAYS;
        let mut lines = self.lines.iter_mut().filter(made).peekable();
        if lines.peek().is_none() {
            return;
        }
        let bag = door.ask(&json!({"ask": "bag"}));
        for l in lines {
            let here = list(&bag["stacks"]).iter().filter(|s| s["item"] == l.item.as_str());
            l.total = Some(here.map(|s| num(&s["amount"])).sum());
        }
    }

    /// A tall player tried what only small hands can do: the bite that helps, or what it is made of and where that grows.
    pub fn only_small(&mut self, kit: &Kit, bite: &Value, now: f64) {
        let thing = |item: &Value| ("item".to_owned(), text_of(item).to_owned());
        let has = num(&bite["have"]) > 0.0;
        let gets = if has { vec![thing(&bite["item"])] } else { list(&bite["from"]).iter().map(thing).collect() };
        let title = "news.moment.only_small";
        // Tried again while it stands there, it stays and doesn't come anew.
        let stands = self.moment.as_ref().is_some_and(|m| m.title == title && now - m.at < MOMENT - FADES);
        self.moment = Some(Moment {
            title,
            name: kit.words.with("news.moment.bite", &[("item", &kit.words.name("item", text_of(&bite["item"])))]),
            gets,
            foot: Some(kit.say(if has { "news.moment.bite_bag" } else { "news.moment.bite_where" })),
            at: if stands { now - COMES } else { now },
        });
    }

    /// Something new, large and high in the middle. `key` leads to the path's page.
    pub fn show_moment(&self, p: &Painter, kit: &Kit, key: Option<&str>, screen: Rect, now: f64) {
        let Some(m_) = self.moment.as_ref().filter(|m_| now - m_.at < MOMENT) else { return };
        let age = now - m_.at;
        let seen = (age / COMES).min((MOMENT - age) / FADES).clamp(0.0, 1.0) as f32;
        let mut p = p.clone();
        p.multiply_opacity(seen);
        let gets = &m_.gets[..m_.gets.len().min(PICTURES)];
        // It settles from a little above.
        let top = screen.top() + screen.height() * 0.13 - (1.0 - seen) * 12.0;
        let mid = screen.center().x;
        m::pool(kit, &p, pos2(mid, top + 90.0), vec2(520.0, 190.0), 0.85);
        let title = kit.say(m_.title);
        m::words(&p, pos2(mid, top + 12.0), Align::Center, &title, m::SENTENCE, m::DIM, Weight::Bold, true);
        m::words(&p, pos2(mid, top + 38.0), Align::Center, &m_.name, m::PLACE, m::BONE, Weight::Title, true);
        m::rule(&p, pos2(mid - MOMENT_WIDE / 2.0 + 40.0, top + 86.0), MOMENT_WIDE - 80.0, 0.9, true);
        let mut y = top + 98.0;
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
        let see = || key.map(|key| kit.words.with("news.moment.see", &[("key", key)]));
        if let Some(words) = m_.foot.clone().or_else(see) {
            m::words(&p, pos2(mid, y), Align::Center, &words, SMALL, m::DIM, Weight::Regular, true);
        }
    }

    /// Low on the right: what happened, newest at the foot, with the picture of the goods it is
    /// about. `talk` is what the team said, each with its `age`; `looked` is when that was asked.
    pub fn show(&self, p: &Painter, kit: &Kit, talk: &Value, looked: f64, screen: Rect, now: f64) {
        let news = self.lines.iter().rev().map(|l| {
            let (colour, stays) = match l.mood {
                Mood::Plain => (m::DIM, STAYS),
                Mood::Good => (m::BONE, STAYS),
                Mood::Bad => (BAD, BAD_STAYS),
            };
            let words = match l.total {
                Some(n) => {
                    let n = kit.words.with("craft.in_bag", &[("n", &kit.words.number(n, 0))]);
                    format!("{}  ·  {n}", l.words)
                }
                None => l.words.clone(),
            };
            (now - l.at, words, colour, stays, l.item.clone())
        });
        let said = list(&talk["lines"]).iter().map(|l| {
            let words = format!("{}: {}", text_of(&l["name"]), text_of(&l["text"]));
            (num(&l["age"]) + now - looked, words, CALM, STAYS, String::new())
        });
        let mut all: Vec<(f64, String, Color32, f64, String)> = news.chain(said).filter(|l| l.0 < l.3).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let right = screen.right() - 56.0;
        // Above the line of the hands and two lines of help, which may reach this far.
        let mut foot = screen.bottom() - 210.0;
        for (n, (age, words, colour, stays, item)) in all.into_iter().take(SHOWN).enumerate() {
            let mut p = p.clone();
            p.multiply_opacity(((stays - age) / FADES).clamp(0.0, 1.0) as f32);
            let (size, weight) = if n == 0 { (m::ITEM, Weight::Title) } else { (SMALL, Weight::Medium) };
            let galley = p.layout(words.clone(), weight.font(size), colour, WIDE);
            let long = galley.size();
            let picture = if item.is_empty() {
                0.0
            } else if n == 0 {
                46.0
            } else {
                26.0
            };
            let tall = long.y.max(picture) + 6.0;
            let middle = foot - tall / 2.0;
            m::pool(kit, &p, pos2(right - long.x / 2.0, middle), vec2(long.x * 0.7 + 70.0, tall), 0.6);
            let at = pos2(right - long.x, middle - long.y / 2.0);
            m::wrapped(&p, at, long.x + 1.0, &words, size, colour, weight, true);
            if picture > 0.0 {
                let on = Rect::from_center_size(pos2(at.x - 8.0 - picture / 2.0, middle), Vec2::splat(picture));
                kit.draw_icon(&p, &format!("item.{item}"), on, Color32::WHITE);
            }
            foot -= tall + 2.0;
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
    if what == "work_made" {
        name = text_of(&news["name"]).to_owned();
        let key = if name.is_empty() { "news.work_made" } else { "news.work_made_by" };
        return w.with(key, &[("name", &name), ("work", &w.name("work", text_of(&news["work"])))]);
    }
    let hour = format!("{:02}:00", num(&news["hour"]) as u64);
    if what == "skill_grew" {
        let skill = w.name("skill", text_of(&news["skill"]));
        return w.with("news.skill_grew", &[("name", &skill), ("n", &w.number(n, 0))]);
    }
    if what == "aim" {
        let aim = text_of(&news["aim"]);
        let goal = match aim.strip_prefix(DELIVERY) {
            Some(stage) => w.with("stage.gate", &[("stage", &w.name("stage", stage))]),
            None => w.name("unlock", aim),
        };
        return w.with("news.aim", &[("name", &name), ("goal", &goal)]);
    }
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
