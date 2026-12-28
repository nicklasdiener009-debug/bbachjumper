//! What gear adds to the numbers of a fight: the part of `ff_content::Sum` that a fight knows. The server works it out
//! and tells the own client, which counts with the same. Nothing for gear without components, and then a fight is the
//! same to the last digit.

use crate::numbers::{
    armour_of, make_of, plies_of, weapon_of, CLOTHS, FITTINGS, GRIPS, HAFTS, HEADS, LINES, METALS, SHELLS, WRAPS,
};
use crate::{Parts, Plies};
use ff_base::{Bad, Reader, Wire};
use ff_content::{Content, ItemId, Stat, Stats};

/// The numbers over all that is worn, in the order of [`Tuned`].
const WHOLE: [Stat; 13] = [
    Stat::Harm,
    Stat::Pace,
    Stat::Breath,
    Stat::Regain,
    Stat::Crush,
    Stat::Cover,
    Stat::Length,
    Stat::Step,
    Stat::Inertia,
    Stat::Back,
    Stat::Draw,
    Stat::Reload,
    Stat::Knock,
];
/// And those of each of the three pieces of armour.
const PIECE: [Stat; 4] = [Stat::Cut, Stat::Blunt, Stat::Stab, Stat::Weight];
const COUNT: usize = WHOLE.len() + 3 * PIECE.len() + 1;
/// The last says how many turns are on the spring of the weapon.
const LOADED: usize = COUNT - 1;
/// No number is changed by more, in percent.
const MOST: i8 = 60;

/// In percent over the usual, `Weight` in points of speed and breath.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tuned([i8; COUNT]);

impl Default for Tuned {
    fn default() -> Self {
        Self([0; COUNT])
    }
}

impl Tuned {
    /// `armour`: the numbers of the pieces on head, body and limbs.
    pub fn new(whole: &Stats, armour: [Option<&Stats>; 3]) -> Self {
        let small = |stats: &Stats, s: Stat| stats[s as usize].clamp(-i32::from(MOST), MOST.into()) as i8;
        let mut new = Self::default();
        for (to, stat) in new.0.iter_mut().zip(WHOLE) {
            *to = small(whole, stat);
        }
        for (piece, stats) in armour.into_iter().enumerate() {
            let Some(stats) = stats else { continue };
            for (n, stat) in PIECE.into_iter().enumerate() {
                new.0[WHOLE.len() + piece * PIECE.len() + n] = small(stats, stat);
            }
        }
        new
    }

    /// The same, with so many turns on the spring of the weapon.
    pub fn with_turns(mut self, turns: u16) -> Self {
        self.0[LOADED] = turns.min(MOST as u16) as i8;
        self
    }

    /// Whether the spring of the weapon has turns left.
    pub fn loaded(&self) -> bool {
        self.0[LOADED] > 0
    }

    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }

    /// One of the numbers over all. 0 for one that no fight knows.
    pub fn get(&self, stat: Stat) -> i64 {
        WHOLE.iter().position(|s| *s == stat).map_or(0, |n| self.0[n].into())
    }

    pub fn of_piece(&self, piece: usize, stat: Stat) -> i64 {
        let n = PIECE.iter().position(|s| *s == stat).filter(|_| piece < 3);
        n.map_or(0, |n| self.0[WHOLE.len() + piece * PIECE.len() + n].into())
    }

    /// So much, with this number over all in it.
    pub(crate) fn on(&self, stat: Stat, n: i64) -> i64 {
        n * (100 + self.get(stat)) / 100
    }
}

/// Which there are, then those.
impl Wire for Tuned {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.iter().enumerate().fold(0u32, |bits, (n, v)| bits | u32::from(*v != 0) << n).put(out);
        self.0.iter().filter(|v| **v != 0).for_each(|v| v.put(out));
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        let bits = u32::get(r)?;
        if bits >> COUNT != 0 {
            return Err(Bad::Value);
        }
        let mut new = Self::default();
        for (n, v) in new.0.iter_mut().enumerate() {
            if bits >> n & 1 == 1 {
                *v = i8::get(r)?;
                if *v == 0 || !(-MOST..=MOST).contains(v) {
                    return Err(Bad::Value);
                }
            }
        }
        Ok(new)
    }
}

/// The names of the materials and shapes that a piece is first made of, as the components of the socket `base` call
/// them: `head_steel`, `grip_long`, `shell_sky`, `line_wool`. `parts` as `Piece::parts`.
pub fn base_names(content: &Content, item: ItemId, parts: u32) -> Vec<String> {
    let name = |of: &str, list: &[&str], n: u8| list.get(usize::from(n)).map(|id| format!("{of}_{id}"));
    if weapon_of(content, item).is_some() {
        let p = Parts::from_packed(parts).unwrap_or_default();
        let fitted = p.fitting > 0;
        let all = [
            name("head", &HEADS, p.head),
            name("grip", &GRIPS, p.grip),
            name("haft", &HAFTS, p.haft),
            name("wrap", &WRAPS, p.wrap),
            name("fitting", &FITTINGS, p.fitting).filter(|_| fitted),
            name("metal", &METALS, p.metal).filter(|_| fitted),
        ];
        return all.into_iter().flatten().collect();
    }
    if let Some(tool) = content.made(item, parts) {
        return tool.base();
    }
    let Some((_, make)) = armour_of(content, item) else { return vec![] };
    let plies = Plies::from_packed(make, parts).unwrap_or_default();
    let shell = if make == 1 { name("cloth", &CLOTHS, plies.shell) } else { name("shell", &SHELLS, plies.shell) };
    shell.into_iter().chain(name("line", &LINES, plies.line)).collect()
}

/// The first parts of a piece of armour that is worn, as a fight counts it: its make and `Piece::parts`.
pub fn worn_parts(worn: u16) -> (u8, u32) {
    (make_of(worn), plies_of(worn))
}

const _: () = assert!(COUNT <= 32);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Fighter, Gear, Rules};
    use ff_content::STAT_COUNT;

    fn content() -> Content {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
        Content::load(&root).unwrap()
    }

    #[test]
    fn numbers_come_back_and_reach_the_fight() {
        let content = content();
        let rules = Rules::new(&content).unwrap();
        let mut whole = [0; STAT_COUNT];
        (whole[Stat::Harm as usize], whole[Stat::Pace as usize], whole[Stat::Crush as usize]) = (6, -10, 30);
        whole[Stat::Radius as usize] = 20; // no fight knows it
        let mut coat = [0; STAT_COUNT];
        (coat[Stat::Cut as usize], coat[Stat::Weight as usize]) = (-20, 3);
        let tuned = Tuned::new(&whole, [None, Some(&coat), None]);
        assert_eq!(Tuned::from_bytes(&tuned.to_bytes()), Ok(tuned));
        assert_eq!(Tuned::default().to_bytes(), [0]);
        assert_eq!((tuned.get(Stat::Harm), tuned.get(Stat::Radius)), (6, 0));
        assert_eq!((tuned.of_piece(1, Stat::Cut), tuned.of_piece(0, Stat::Cut)), (-20, 0));

        let mut plain = Fighter::new(&rules, 0);
        plain.gear = Gear { armour: [0, 3, 0], ..Gear::default() };
        let mut better = plain;
        better.gear.tuned = tuned;
        assert_eq!(rules.weapon(&better).pace_pct, rules.weapon(&plain).pace_pct * 90 / 100);
        assert_eq!(rules.harm_pct(&better), 106);
        assert_eq!(rules.light(&better), rules.light(&plain) - 3);
        assert!(rules.lets(&plain, &better, 1) < rules.lets(&plain, &plain, 1));
        assert_eq!(rules.lets(&plain, &better, 0), rules.lets(&plain, &plain, 0));
        // however good, no more harm than any weapon may do
        whole[Stat::Harm as usize] = 60;
        better.gear.tuned = Tuned::new(&whole, [None; 3]);
        assert_eq!(rules.harm_pct(&better), content.balance["fight_harm_most_pct"]);
    }

    #[test]
    fn first_parts_have_names_that_the_content_knows() {
        let content = content();
        let sword = content.find_item("fine_longsword").unwrap();
        let parts = Parts { head: 6, grip: 2, haft: 1, wrap: 3, fitting: 1, metal: 1 };
        let names = base_names(&content, sword, parts.packed());
        assert_eq!(
            names,
            ["head_sky", "grip_long", "haft_carved", "wrap_linen", "fitting_counterweight", "metal_lead"]
        );
        assert!(names.iter().all(|n| content.gear.component_named(n).is_some()), "{names:?}");
        let coat = content.find_item("plate_breast").unwrap();
        let names = base_names(&content, coat, Plies { shell: 5, line: 4 }.packed());
        assert_eq!(names, ["shell_sky", "line_wool"]);
        assert!(names.iter().all(|n| content.gear.component_named(n).is_some()), "{names:?}");
    }
}
