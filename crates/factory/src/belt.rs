use crate::clock::NEVER;
use crate::tally::Tally;
use ff_content::ItemId;
use std::collections::VecDeque;

/// Ticks from one end of a belt to the other.
pub const LONGEST_TRAVEL: u32 = 100_000;
/// Ticks fit in 48 bits (446,000 years), so an item and its tick share 64 bits.
pub const LAST_TICK: u64 = (1 << 47) - 1;

/// An item and the tick at which it got on.
#[derive(Clone, Copy)]
struct Rider(u64);

impl Rider {
    fn new(item: ItemId, on: u64) -> Self {
        Self(on << 16 | u64::from(item.0))
    }
    fn item(self) -> ItemId {
        ItemId(self.0 as u16)
    }
    fn on(self) -> u64 {
        self.0 >> 16
    }
}

/// Doesn't move its items. It remembers when each got on and when the last one left;
/// from that follows where every item is. `travel` and `gap` are ticks,
/// 1 <= gap <= travel.
#[derive(Clone, Default)]
pub struct Belt {
    pub travel: u32,
    pub gap: u32,
    /// The nodes at both ends.
    pub from: u32,
    pub to: u32,
    /// The start is blocked for good until an item leaves; then wake `from`.
    pub waiting: bool,
    /// Items put on it by its start, and taken off by its end. For showing.
    pub sent: Tally,
    pub got: Tally,
    /// Tick at which the last item left; 0 if none has.
    left: u64,
    riders: VecDeque<Rider>,
}

impl Belt {
    pub fn new(travel: u32, gap: u32, from: u32, to: u32) -> Self {
        Self { travel, gap, from, to, ..Self::default() }
    }

    pub fn first(&self) -> Option<ItemId> {
        self.riders.front().map(|r| r.item())
    }

    /// Tick at which the first item can be taken; `NEVER` when there is none.
    pub fn ready(&self) -> u64 {
        let moved_up = if self.left == 0 { 0 } else { self.left + u64::from(self.gap) };
        self.riders.front().map_or(NEVER, |r| (r.on() + u64::from(self.travel)).max(moved_up))
    }

    /// Tick at which an item can be put on; `NEVER` when another has to leave first.
    pub fn free(&self) -> u64 {
        let (n, gap, travel) = (self.riders.len() as u64, u64::from(self.gap), u64::from(self.travel));
        match self.riders.back() {
            None => 0,
            Some(_) if n * gap > travel => NEVER,
            Some(r) => {
                let queue = if self.left == 0 { 0 } else { (self.left + (n + 1) * gap).saturating_sub(travel) };
                (r.on() + gap).max(queue)
            }
        }
    }

    pub fn push(&mut self, item: ItemId, now: u64) {
        self.riders.push_back(Rider::new(item, now));
    }

    pub fn pop(&mut self, now: u64) -> Option<ItemId> {
        let rider = self.riders.pop_front()?;
        self.left = now;
        Some(rider.item())
    }

    /// Would what is on it now fit on a belt of these numbers?
    pub fn fits(&self, travel: u32, gap: u32) -> bool {
        (self.riders.len() as u64).saturating_sub(1) * u64::from(gap) <= u64::from(travel)
    }

    /// Makes it faster or slower. Every item stays at its place in metres, pushed up to the one
    /// before it where rounding makes that too close. Only when `fits`.
    pub fn retime(&mut self, travel: u32, gap: u32, now: u64) {
        let old = u64::from(self.travel);
        let at: Vec<(ItemId, u64)> =
            self.items(now).map(|(i, p)| (i, u64::from(p) * u64::from(travel) / old)).collect();
        (self.travel, self.gap, self.left, self.waiting) = (travel, gap, 0, false);
        self.riders.clear();
        let mut most = u64::from(travel);
        for (n, &(item, p)) in at.iter().enumerate() {
            // Room for those behind.
            let least = (at.len() - 1 - n) as u64 * u64::from(gap);
            // Nothing has travelled for longer than the world is old.
            let p = p.max(least).min(most).min(now);
            self.riders.push_back(Rider::new(item, now - p));
            most = p.saturating_sub(u64::from(gap));
        }
    }

    /// The goods of this belt for two that take its place, the second one first: goods
    /// within `second` ticks of the end go on it.
    pub fn halved(&self, second: u32, now: u64) -> [Vec<(ItemId, u32)>; 2] {
        let cut = self.travel.saturating_sub(second);
        let (ahead, behind): (Vec<_>, Vec<_>) = self.items(now).partition(|(_, p)| *p >= cut);
        [ahead.into_iter().map(|(i, p)| (i, p - cut)).collect(), behind]
    }

    /// Takes over goods of a longer belt, first the foremost, each as far along as it says.
    /// Gives back those for which there is no room.
    pub fn take_over(&mut self, goods: impl IntoIterator<Item = (ItemId, u32)>, now: u64) -> Vec<ItemId> {
        let (gap, mut most, mut out) = (u64::from(self.gap), Some(u64::from(self.travel)), vec![]);
        for (item, travelled) in goods {
            match most {
                Some(room) => {
                    let p = u64::from(travelled).min(room).min(now);
                    self.riders.push_back(Rider::new(item, now - p));
                    most = p.checked_sub(gap);
                }
                None => out.push(item),
            }
        }
        out
    }

    /// A player takes goods off, those nearest the end first. All others stay where they are
    /// and move on from there.
    pub fn take(&mut self, item: ItemId, amount: u32, now: u64) {
        let mut left = amount;
        let mut at: Vec<(ItemId, u32)> = self.items(now).collect();
        at.retain(|r| {
            let goes = r.0 == item && left > 0;
            left -= u32::from(goes);
            !goes
        });
        (self.left, self.waiting) = (0, false);
        self.riders.clear();
        at.into_iter().for_each(|(item, p)| self.push(item, now - u64::from(p)));
    }

    /// Items with the ticks they have travelled, from the end to the start.
    pub fn items(&self, now: u64) -> impl Iterator<Item = (ItemId, u32)> + '_ {
        self.riders.iter().enumerate().map(move |(i, r)| (r.item(), self.travelled(i as u64, *r, now)))
    }

    fn travelled(&self, i: u64, rider: Rider, now: u64) -> u32 {
        let (gap, travel) = (u64::from(self.gap), u64::from(self.travel));
        let mut p = (now - rider.on()).min(travel - i * gap);
        if self.left != 0 {
            p = p.min((travel + now - self.left).saturating_sub((i + 1) * gap));
        }
        p as u32
    }

    /// Will there be room at the start in so many ticks, if the last item can go on? Unlike
    /// `free`, this is the same before and after an item is taken off in this tick.
    pub fn free_within(&self, ticks: u32, now: u64) -> bool {
        let last = self.riders.len().saturating_sub(1) as u64;
        self.riders.back().is_none_or(|r| self.travelled(last, *r, now) + ticks >= self.gap)
    }

    /// Puts an item behind all others at a place it has already travelled to. The places
    /// alone fix everything that follows: an item that was held up is as good as one
    /// that got on later. False when that place can't be.
    pub fn restore(&mut self, item: ItemId, travelled: u32, now: u64) -> bool {
        let ok = u64::from(travelled) <= now;
        if ok {
            self.push(item, now - u64::from(travelled));
        }
        ok
    }
}
