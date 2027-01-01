//! All text on the screens. Our own lines are in `text/`, one file per screen; names and
//! descriptions of products and machines come from the core. No line is written in code.

use serde_json::Value;
use std::collections::BTreeMap;

const OURS: &[&str] = &[
    include_str!("../text/bag.json"),
    include_str!("../text/blueprints.json"),
    include_str!("../text/build_menu.json"),
    include_str!("../text/chat.json"),
    include_str!("../text/pad.json"),
    include_str!("../text/gestures.json"),
    include_str!("../text/character.json"),
    include_str!("../text/clocks.json"),
    include_str!("../text/fallen.json"),
    include_str!("../text/friends.json"),
    include_str!("../text/glance.json"),
    include_str!("../text/overview.json"),
    include_str!("../text/contract.json"),
    include_str!("../text/deals.json"),
    include_str!("../text/guild.json"),
    include_str!("../text/gear.json"),
    include_str!("../text/hands.json"),
    include_str!("../text/health.json"),
    include_str!("../text/skills.json"),
    include_str!("../text/tools.json"),
    include_str!("../text/trades.json"),
    include_str!("../text/hud.json"),
    include_str!("../text/kit.json"),
    include_str!("../text/link.json"),
    include_str!("../text/machine.json"),
    include_str!("../text/map.json"),
    include_str!("../text/news.json"),
    include_str!("../text/planner.json"),
    include_str!("../text/raid.json"),
    include_str!("../text/rail.json"),
    include_str!("../text/settings.json"),
    include_str!("../text/stage.json"),
    include_str!("../text/team.json"),
    include_str!("../text/start.json"),
    include_str!("../text/village.json"),
    include_str!("../text/vat.json"),
];

pub struct Words {
    ours: BTreeMap<String, String>,
    catalogue: Value,
}

impl Words {
    /// `catalogue` is the answer to the question of that name.
    pub fn new(catalogue: Value) -> Self {
        let mut ours = BTreeMap::new();
        for file in OURS {
            let lines: BTreeMap<String, String> = serde_json::from_str(file).expect("text/ holds lines only");
            ours.extend(lines);
        }
        Self { ours, catalogue }
    }

    /// The stages in order, the first product of each recipe and more, as the core gave it.
    pub fn catalogue(&self) -> &Value {
        &self.catalogue
    }

    pub fn say(&self, key: &str) -> String {
        self.ours.get(key).cloned().unwrap_or_else(|| key.to_owned())
    }

    /// Gaps in a line are filled by name: `with("machine.tier", &[("n", "2")])`.
    pub fn with(&self, key: &str, gaps: &[(&str, &str)]) -> String {
        let mut line = self.say(key);
        for (gap, words) in gaps {
            line = line.replace(&format!("{{{gap}}}"), words);
        }
        line
    }

    pub fn knows(&self, key: &str) -> bool {
        self.ours.contains_key(key)
    }

    /// The name of a "item", "machine", "recipe", "transport", "structure", "resource", "region",
    /// "stage" or "unlock".
    pub fn name(&self, kind: &str, id: &str) -> String {
        match self.text(kind, id, "name") {
            "" => id.replace('_', " "),
            name => name.to_owned(),
        }
    }

    /// Any other text of the content; empty when there is none.
    pub fn text(&self, kind: &str, id: &str, what: &str) -> &str {
        self.catalogue["texts"][format!("{kind}.{id}.{what}").as_str()].as_str().unwrap_or("")
    }

    /// The first product of a recipe, for its picture.
    pub fn product_of<'a>(&'a self, recipe: &'a str) -> &'a str {
        self.catalogue["makes"][recipe].as_str().unwrap_or(recipe)
    }

    pub fn solid(&self, item: &str) -> bool {
        self.catalogue["items"][item]["form"].as_str().is_none_or(|f| f == "solid")
    }

    pub fn category(&self, item: &str) -> &str {
        self.catalogue["items"][item]["category"].as_str().unwrap_or("part")
    }

    /// 1240 -> "1,240". Up to `places` decimals, and only when they say something.
    pub fn number(&self, n: f64, places: usize) -> String {
        let shown = format!("{:.places$}", n.abs());
        let shown = if shown.contains('.') { shown.trim_end_matches('0').trim_end_matches('.') } else { &shown };
        if shown == "0" && n > 0.0 {
            return self.with("number.less_than", &[("n", &format!("{:.places$}", 0.1f64.powi(places as i32)))]);
        }
        let (whole, rest) = shown.split_once('.').unwrap_or((shown, ""));
        let mut out = String::new();
        if n < 0.0 && shown != "0" {
            out.push('-');
        }
        for (i, c) in whole.chars().enumerate() {
            if i > 0 && (whole.len() - i) % 3 == 0 {
                out += &self.say("number.thousands");
            }
            out.push(c);
        }
        if !rest.is_empty() {
            out += &self.say("number.point");
            out += rest;
        }
        out
    }

    /// "45 / min", or "300 l / min" for liquids.
    pub fn per_min(&self, item: &str, n: f64) -> String {
        let key = if self.solid(item) { "number.per_min" } else { "number.litres_per_min" };
        self.with(key, &[("n", &self.number(n, 1))])
    }

    pub fn amount(&self, item: &str, n: f64) -> String {
        let n = self.number(n, 1);
        if self.solid(item) {
            n
        } else {
            self.with("number.litres", &[("n", &n)])
        }
    }

    pub fn force(&self, kw: f64) -> String {
        self.with("number.force", &[("n", &self.number(kw, usize::from(kw < 10.0)))])
    }

    pub fn have_of_need(&self, have: f64, need: f64) -> String {
        self.with("kit.have_of_need", &[("have", &self.number(have, 0)), ("need", &self.number(need, 0))])
    }
}

#[cfg(test)]
mod tests {
    use super::Words;
    use serde_json::json;

    #[test]
    fn numbers_read_like_words() {
        let w = Words::new(json!({}));
        let n = |x: f64, places: usize| w.number(x, places);
        assert_eq!(n(1240.0, 1), "1,240");
        assert_eq!(n(1_234_567.0, 0), "1,234,567");
        assert_eq!(n(7.5, 1), "7.5");
        assert_eq!(n(7.04, 1), "7");
        assert_eq!(n(0.04, 1), "<0.1");
        assert_eq!(n(0.0, 1), "0");
        assert_eq!(n(-12.25, 1), "-12.2");
        assert_eq!(n(100.0, 0), "100");
    }
}
