//! Short lists of what is near, told many times a second: each entry only says where it is from the one before it,
//! and leaves out what is zero or the same as there. Nothing is lost by it, and each message stands for itself.

use crate::{Blade, Body, Moving, SwordDoing};
use ff_api::{GearCode, PlayerId, TeamId};
use ff_base::{Bad, Pos, Reader, Wire};

/// Player numbers from here on are not players (guards). The bit is told apart, so the number stays short.
const HIGH: u32 = 1 << 31;

/// A list in which every entry is written after the one before it. Used like the `Vec` in it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Packed<T>(pub Vec<T>);

impl<T> Default for Packed<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> std::ops::Deref for Packed<T> {
    type Target = Vec<T>;
    fn deref(&self) -> &Vec<T> {
        &self.0
    }
}

impl<T> From<Vec<T>> for Packed<T> {
    fn from(list: Vec<T>) -> Self {
        Self(list)
    }
}

impl<T> FromIterator<T> for Packed<T> {
    fn from_iter<I: IntoIterator<Item = T>>(list: I) -> Self {
        Self(list.into_iter().collect())
    }
}

impl<T> IntoIterator for Packed<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a Packed<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

pub(crate) trait After: Copy {
    /// What the first entry of a list comes after.
    fn nothing() -> Self;
    fn put_after(&self, before: &Self, out: &mut Vec<u8>);
    fn get_after(before: &Self, r: &mut Reader) -> Result<Self, Bad>;
}

impl<T: After> Wire for Packed<T> {
    fn put(&self, out: &mut Vec<u8>) {
        (self.0.len() as u64).put(out);
        let mut before = T::nothing();
        for entry in &self.0 {
            entry.put_after(&before, out);
            before = *entry;
        }
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        let n = r.length()?;
        let (mut list, mut before) = (Vec::with_capacity(n.min(256)), T::nothing());
        for _ in 0..n {
            before = T::get_after(&before, r)?;
            list.push(before);
        }
        Ok(Self(list))
    }
}

/// Into pieces of at most `most` entries and `bytes` bytes.
pub(crate) fn split<T: After>(list: Vec<T>, most: usize, bytes: usize) -> Vec<Packed<T>> {
    let mut pieces: Vec<Packed<T>> = Vec::new();
    let (mut used, mut one) = (0, Vec::new());
    for entry in list {
        if let Some(piece) = pieces.last_mut().filter(|p| p.0.len() < most) {
            one.clear();
            entry.put_after(&piece.0[piece.0.len() - 1], &mut one);
            if used + one.len() <= bytes {
                used += one.len();
                piece.0.push(entry);
                continue;
            }
        }
        one.clear();
        entry.put_after(&T::nothing(), &mut one);
        used = one.len();
        pieces.push(Packed(vec![entry]));
    }
    pieces
}

fn put_place(pos: Pos, before: Pos, out: &mut Vec<u8>) {
    for (now, was) in [(pos.x, before.x), (pos.y, before.y), (pos.z, before.z)] {
        now.wrapping_sub(was).put(out);
    }
}

fn get_place(before: Pos, r: &mut Reader) -> Result<Pos, Bad> {
    let mut one = |was: i32| Ok::<_, Bad>(was.wrapping_add(i32::get(r)?));
    Ok(Pos::new(one(before.x)?, one(before.y)?, one(before.z)?))
}

/// Angles are large numbers more often than not: two bytes, always.
fn two(n: u16, out: &mut Vec<u8>) {
    out.extend_from_slice(&n.to_le_bytes());
}

fn get_two(r: &mut Reader) -> Result<u16, Bad> {
    Ok(u16::from_le_bytes(r.array()?))
}

/// The number of a player or guard, without the bit that says which.
fn get_number(high: bool, r: &mut Reader) -> Result<PlayerId, Bad> {
    let low = u32::get(r)?;
    if low >= HIGH {
        return Err(Bad::Value);
    }
    Ok(PlayerId(low | if high { HIGH } else { 0 }))
}

/// The team, unless it is the one before.
fn get_team(same: bool, before: TeamId, r: &mut Reader) -> Result<TeamId, Bad> {
    if same {
        return Ok(before);
    }
    let team = TeamId::get(r)?;
    if team == before {
        return Err(Bad::Value);
    }
    Ok(team)
}

/// What is left out when it is zero must not be written as zero.
fn unless<T: Default + PartialEq>(none: bool, value: impl FnOnce() -> Result<T, Bad>) -> Result<T, Bad> {
    if none {
        return Ok(T::default());
    }
    let value = value()?;
    if value == T::default() {
        return Err(Bad::Value);
    }
    Ok(value)
}

impl After for Body {
    fn nothing() -> Self {
        let pos = Pos::new(0, 0, 0);
        Self { player: PlayerId(0), team: TeamId(0), pos, turn: 0, moving: Moving::STANDS, look_up: 0 }
    }
    fn put_after(&self, before: &Self, out: &mut Vec<u8>) {
        let high = self.player.0 >= HIGH;
        let (same, level) = (self.team == before.team, self.look_up == 0);
        out.push(u8::from(high) | u8::from(same) << 1 | u8::from(level) << 2 | self.moving.0 << 3);
        (self.player.0 & !HIGH).put(out);
        if !same {
            self.team.put(out);
        }
        put_place(self.pos, before.pos, out);
        two(self.turn, out);
        if !level {
            self.look_up.put(out);
        }
    }
    fn get_after(before: &Self, r: &mut Reader) -> Result<Self, Bad> {
        let flags = r.byte()?;
        Ok(Self {
            moving: Moving(flags >> 3),
            player: get_number(flags & 1 != 0, r)?,
            team: get_team(flags & 2 != 0, before.team, r)?,
            pos: get_place(before.pos, r)?,
            turn: get_two(r)?,
            look_up: unless(flags & 4 != 0, || i8::get(r))?,
        })
    }
}

impl After for Blade {
    fn nothing() -> Self {
        let pos = Pos::new(0, 0, 0);
        Self {
            player: PlayerId(0),
            team: TeamId(0),
            pos,
            turn: 0,
            going: (0, 0),
            yaw: 0,
            pitch: 0,
            yaw_speed: 0,
            pitch_speed: 0,
            reach: 0,
            lift: 0,
            doing: SwordDoing::Nothing {},
            since: 0,
            side: 0,
            gear: GearCode::default(),
        }
    }
    fn put_after(&self, before: &Self, out: &mut Vec<u8>) {
        let high = self.player.0 >= HIGH;
        let same = self.team == before.team;
        let still = self.going == (0, 0);
        let steady = (self.yaw_speed, self.pitch_speed) == (0, 0);
        let close = (self.reach, self.lift) == (0, 0);
        let worn = self.gear == before.gear;
        let flags = [high, same, still, steady, close, worn];
        out.push(flags.iter().rev().fold(0, |all, f| all << 1 | u8::from(*f)));
        (self.player.0 & !HIGH).put(out);
        if !same {
            self.team.put(out);
        }
        put_place(self.pos, before.pos, out);
        two(self.turn, out);
        if !still {
            self.going.0.put(out);
            self.going.1.put(out);
        }
        two(self.yaw as u16, out);
        two(self.pitch as u16, out);
        if !steady {
            self.yaw_speed.put(out);
            self.pitch_speed.put(out);
        }
        if !close {
            self.reach.put(out);
            self.lift.put(out);
        }
        self.doing.put(out);
        self.since.put(out);
        self.side.put(out);
        if !worn {
            self.gear.put(out);
        }
    }
    fn get_after(before: &Self, r: &mut Reader) -> Result<Self, Bad> {
        let flags = r.byte()?;
        if flags >= 64 {
            return Err(Bad::Value);
        }
        let pair = |r: &mut Reader| Ok::<_, Bad>((i16::get(r)?, i16::get(r)?));
        let player = get_number(flags & 1 != 0, r)?;
        let team = get_team(flags & 2 != 0, before.team, r)?;
        let pos = get_place(before.pos, r)?;
        let turn = get_two(r)?;
        let going = unless(flags & 4 != 0, || pair(r))?;
        let yaw = get_two(r)? as i16;
        let pitch = get_two(r)? as i16;
        let (yaw_speed, pitch_speed) = unless(flags & 8 != 0, || pair(r))?;
        let (reach, lift) = unless(flags & 16 != 0, || pair(r))?;
        let (doing, since, side) = (SwordDoing::get(r)?, u16::get(r)?, i16::get(r)?);
        let gear = if flags & 32 != 0 {
            before.gear
        } else {
            let gear = GearCode::get(r)?;
            if gear == before.gear {
                return Err(Bad::Value);
            }
            gear
        };
        Ok(Self {
            player,
            team,
            pos,
            turn,
            going,
            yaw,
            pitch,
            yaw_speed,
            pitch_speed,
            reach,
            lift,
            doing,
            since,
            side,
            gear,
        })
    }
}

/// Bytes of which most are zero: in eights, one byte says which are not, and only those follow.
pub(crate) fn squeeze(bytes: &[u8], out: &mut Vec<u8>) {
    (bytes.len() as u64).put(out);
    for eight in bytes.chunks(8) {
        out.push((0..eight.len()).fold(0, |m, i| m | u8::from(eight[i] != 0) << i));
        out.extend(eight.iter().filter(|b| **b != 0));
    }
}

pub(crate) fn unsqueeze(r: &mut Reader, most: usize) -> Result<Vec<u8>, Bad> {
    let n = u64::get(r)?;
    if n > most as u64 {
        return Err(Bad::Value);
    }
    let mut bytes = vec![0; n as usize];
    for eight in bytes.chunks_mut(8) {
        let which = r.byte()?;
        if u32::from(which) >> eight.len() != 0 {
            return Err(Bad::Value);
        }
        for (i, b) in eight.iter_mut().enumerate() {
            if which >> i & 1 != 0 {
                *b = r.byte()?;
                if *b == 0 {
                    return Err(Bad::Value);
                }
            }
        }
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever stands before an entry, it comes back as it was, and never in two ways.
    #[test]
    fn packed_lists_come_back() {
        let body = |player, team, x, turn, look_up| Body {
            player: PlayerId(player),
            team: TeamId(team),
            pos: Pos::new(x, x.wrapping_neg(), x / 3),
            turn,
            moving: Moving::WALKS.and(Moving::LIES),
            look_up,
        };
        let list = Packed(vec![
            body(3, 0, 5, 40_000, 0),
            body(HIGH + 7, 40_000, i32::MIN, 1, -3),
            body(HIGH - 1, 40_000, i32::MAX, 0, 0),
        ]);
        let bytes = list.to_bytes();
        assert_eq!(Packed::<Body>::from_bytes(&bytes), Ok(list.clone()));
        let pieces = split(list.0.clone(), 2, 1000);
        assert_eq!(pieces.iter().map(|p| p.len()).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(pieces.into_iter().flatten().collect::<Vec<_>>(), list.0);
        // a team that is the one before must not be written again
        assert_eq!(Packed::<Body>::from_bytes(&[1, 4, 0, 0, 0, 0, 0, 0, 0]), Err(Bad::Value));
    }

    #[test]
    fn squeezed_bytes_come_back() {
        for len in [0, 1, 7, 8, 9, 100] {
            let bytes: Vec<u8> = (0..len).map(|i| if i % 3 == 0 { i as u8 } else { 0 }).collect();
            let mut out = vec![];
            squeeze(&bytes, &mut out);
            let mut r = Reader::new(&out);
            assert_eq!(unsqueeze(&mut r, 100), Ok(bytes));
            assert_eq!(r.end(), Ok(()));
        }
        // a byte that is called there and is zero, one beyond the end, and more than there may be
        for bad in [&[1, 1, 0][..], &[1, 2, 5], &[101]] {
            assert_eq!(unsqueeze(&mut Reader::new(bad), 100), Err(Bad::Value));
        }
    }
}
