//! How loud a machine is at work, how far that is heard, and what muffling it costs. The server, the mirrors of the
//! players and the screens all work it out from these. Sums of noise are in hundredths of loudness.

use crate::{Amounts, Content, MachineId};

impl Content {
    fn noise_number(&self, id: &str, else_: i64) -> u64 {
        self.balance.get(id).copied().unwrap_or(else_).max(0) as u64
    }

    /// How loud one machine of this kind is while it works, in hundredths.
    pub fn noise_of(&self, id: MachineId, muffled: bool) -> u64 {
        let loud = self.machine(id).map_or(0, |m| u64::from(m.loudness));
        loud * if muffled { self.noise_number("muffle_noise_pct", 100).min(100) } else { 100 }
    }

    /// What a muffled machine does of its speed, and a muffled engine of its force, in percent.
    pub fn muffled_speed_pct(&self) -> u32 {
        self.noise_number("muffle_speed_pct", 100).clamp(1, 100) as u32
    }

    /// So many metres off a noise of this many hundredths is heard: it grows with the square root.
    pub fn heard_metres(&self, hundredths: u64) -> u32 {
        let each = self.noise_number("noise_carries_metres", 0).min(1000);
        let far = (u128::from(each * each) * u128::from(hundredths) / 100).isqrt();
        far.min(self.noise_number("noise_most_metres", 0).into()) as u32
    }

    /// What it takes to muffle a machine of this kind, and what comes back when the muffling is taken off.
    pub fn muffle_cost(&self, id: MachineId) -> Amounts {
        let loud = self.machine(id).map_or(0, |m| u64::from(m.loudness));
        let goods = [("wool_cloth", "muffle_wool_per_loudness"), ("axle_grease", "muffle_grease_per_loudness")];
        let each = goods.into_iter().filter(|_| loud > 0).filter_map(|(item, per)| {
            let amount = loud.div_ceil(self.noise_number(per, 10).max(1)).min(u32::MAX.into()) as u32;
            Some((self.find_item(item)?, amount))
        });
        each.collect()
    }
}
