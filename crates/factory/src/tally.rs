//! What went through a thing in the last minutes. Only for showing: like `share.rs` it is no part
//! of the state, and a site that has been loaded starts to count anew.

/// Ticks counted together: 30 seconds.
const PART: u64 = 600;
/// The one that is under way and the ten before it: always the whole last five minutes, which is
/// long enough for slow recipes.
const PARTS: u64 = 11;
/// So long has to be counted before the numbers are whole.
pub const WHOLE: u64 = PART * (PARTS - 1);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    counts: [u16; PARTS as usize],
    /// The tick at which counting began, and the part that was counted in last.
    from: u64,
    last: u64,
}

impl Tally {
    pub fn starting(now: u64) -> Self {
        Self { from: now, last: now / PART, ..Self::default() }
    }

    pub fn add(&mut self, now: u64, amount: u32) {
        self.roll(now);
        let count = &mut self.counts[(now / PART % PARTS) as usize];
        *count = count.saturating_add(amount.min(u16::MAX.into()) as u16);
    }

    fn roll(&mut self, now: u64) {
        let part = now / PART;
        for old in (self.last + 1).max(part.saturating_sub(PARTS - 1))..=part {
            self.counts[(old % PARTS) as usize] = 0;
        }
        self.last = part;
    }

    /// The amount counted, and over how many ticks: from the start of the oldest part still held,
    /// or from when counting began if that is later.
    pub fn over(mut self, now: u64) -> (u32, u64) {
        self.roll(now);
        let begin = (now / PART).saturating_sub(PARTS - 1) * PART;
        (self.counts.iter().map(|c| u32::from(*c)).sum(), now - self.from.max(begin))
    }
}
