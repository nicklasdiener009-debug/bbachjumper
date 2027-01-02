//! Public works: a place in the land that a village wants built, goods in stages. Anybody may bring some. Only what
//! still fits is taken, what was paid stays, and a finished work stays finished. Numbers: `works.json`.

use ff_base::wire_struct;
use ff_content::{Content, ItemId};
use std::collections::BTreeMap;

/// The works that ship with the game.
pub const DATA: &str = include_str!("../works.json");

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct File {
    pay_pct: u32,
    works: Vec<Entry>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: String,
    region: String,
    stages: Vec<Vec<(String, u32)>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Work {
    pub id: String,
    /// The country it stands in.
    pub region: String,
    /// What each stage takes, in the order they are built.
    pub stages: Vec<Vec<(ItemId, u32)>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Works {
    /// Percent of a piece's value that is paid for it.
    pub pay_pct: u32,
    /// The place in this list is the number that stands in commands. Only ever add at the end.
    pub list: Vec<Work>,
}

impl Works {
    /// A work that asks for something the content doesn't have is left out, so that small test content loads.
    pub fn load(content: &Content, data: &str) -> Option<Self> {
        let file: File = serde_json::from_str(data).ok()?;
        let goods = |rows: Vec<(String, u32)>| {
            rows.into_iter().map(|(name, n)| content.find_item(&name).filter(|_| n > 0).map(|item| (item, n))).collect()
        };
        let work = |e: Entry| {
            let stages = e.stages.into_iter().map(goods).collect::<Option<Vec<Vec<_>>>>()?;
            Some(Work { id: e.id, region: e.region, stages })
        };
        Some(Self { pay_pct: file.pay_pct, list: file.works.into_iter().filter_map(work).collect() })
    }
}

wire_struct! {
    /// How far one work is.
    #[derive(Default)]
    pub struct Built {
        /// Stages that are complete.
        pub stage: u8,
        /// Brought for the next one.
        pub got: BTreeMap<ItemId, u32>,
    }
}

impl Built {
    /// The goods of the stage that is being built: item, pieces in all, pieces there. Nothing when all is built.
    pub fn open<'a>(&'a self, work: &'a Work) -> impl Iterator<Item = (ItemId, u32, u32)> + 'a {
        let rows = work.stages.get(usize::from(self.stage)).map_or(&[][..], Vec::as_slice);
        rows.iter().map(|&(item, need)| (item, need, self.got.get(&item).copied().unwrap_or(0).min(need)))
    }

    /// Takes as many of these as the stage still needs and says how many that was.
    pub fn take(&mut self, work: &Work, item: ItemId, amount: u32) -> u32 {
        let missing = self.open(work).find(|row| row.0 == item).map_or(0, |(_, need, have)| need - have);
        let taken = amount.min(missing);
        if taken > 0 {
            *self.got.entry(item).or_default() += taken;
            self.settle(work);
        }
        taken
    }

    /// Goes on to the next stage when this one is complete, and drops what no stage asks for any more.
    pub fn settle(&mut self, work: &Work) {
        let stages = work.stages.len().min(usize::from(u8::MAX)) as u8;
        self.stage = self.stage.min(stages);
        while self.stage < stages && self.open(work).all(|(_, need, have)| have >= need) {
            self.stage += 1;
            self.got.clear();
        }
        let asked: Vec<ItemId> = self.open(work).map(|row| row.0).collect();
        self.got.retain(|item, _| asked.contains(item));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> Work {
        let (a, b) = (ItemId(1), ItemId(2));
        Work { id: "w".into(), region: "r".into(), stages: vec![vec![(a, 10)], vec![(a, 4), (b, 2)]] }
    }

    #[test]
    fn only_what_fits_is_taken_and_a_finished_work_stays() {
        let (w, mut built) = (work(), Built::default());
        assert_eq!(built.take(&w, ItemId(2), 5), 0);
        assert_eq!(built.take(&w, ItemId(1), 7), 7);
        assert_eq!(built.take(&w, ItemId(1), 7), 3);
        assert_eq!((built.stage, built.got.len()), (1, 0));
        assert_eq!((built.take(&w, ItemId(1), 9), built.take(&w, ItemId(2), 9)), (4, 2));
        assert_eq!(built.stage, 2);
        assert_eq!(built.take(&w, ItemId(1), 1), 0);
    }

    #[test]
    fn changed_numbers_keep_what_was_paid() {
        let (mut w, mut built) = (work(), Built::default());
        built.take(&w, ItemId(1), 8);
        w.stages[0][0].1 = 6;
        built.settle(&w);
        assert_eq!(built.stage, 1);
    }
}
