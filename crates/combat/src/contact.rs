//! Blades against blades and bodies, and one step for a pair of fighters.
use crate::feet::{carry, Around, Reach};
use crate::fighter::*;
use crate::hold::{closing, runs};
use crate::maths::*;
use crate::numbers::Rules;
use crate::strike::*;
use crate::walls::{around, between, caught, chest, Wall};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Clash,
    Hit,
    Slap,
    Block,
    /// A strike that ended at a wall. `on` is `by`.
    Wall,
}
/// `by` = whose blade, `on` = against whom. For a clash `damage` is 0 and `part` 255.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub kind: Kind,
    pub by: usize,
    pub on: usize,
    pub part: u8,
    pub pos: V3,
    pub dir: V3,
    pub speed: i64,
    pub damage: i64,
}

/// Lasting facts about who meets whom that are needed between steps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pairs {
    /// Whose blade comes first changes every step.
    pub first: usize,
    /// Two whose blades lie against each other, the smaller number first, and for how many steps more they count so.
    pub bound: BTreeMap<(usize, usize), i64>,
    /// For a client: whose strikes its guard has just met, and for how many steps more they count as the same strike.
    pub stopped: BTreeMap<usize, i64>,
}

/// Another fighter when a client predicts: moves from .0 to .1 during the step and does not give way.
pub type Ghost = (Fighter, Fighter);

/// Push model of one blade point along `n`: (how easily it gives way, share of yaw, share of pitch).
struct Lever {
    k: i64,
    jy: i64,
    jp: i64,
}
fn lever(r: &Rules, f: &Fighter, s: i64, n: V3) -> Lever {
    let at = |y, p| {
        let q = f.pose_at(r, y, p);
        q.hand.lerp(q.tip, s, 65536)
    };
    let jy = (at(f.yaw + 1000, f.pitch) - at(f.yaw - 1000, f.pitch)).mul(1, 2).along(n);
    let jp = (at(f.yaw, f.pitch + 1000) - at(f.yaw, f.pitch - 1000)).mul(1, 2).along(n);
    Lever { k: (jy * jy + jp * jp) / inertia(r, f), jy, jp }
}
fn inertia(r: &Rules, f: &Fighter) -> i64 {
    r.weapon(f).inertia
        * if f.phase == SWING {
            r.strike.swing_inertia
        } else if f.braced {
            r.strength_pct.brace_inertia
        } else {
            100
        }
        / 100
}
fn body_k(r: &Rules, n: V3) -> i64 {
    let h = hyp(n.x, n.z);
    ((h * h) >> 20) * 18_000 / Q / r.contact.body_kg + 1
}
/// Speed of a blade point, u/s.
fn blade_speed(r: &Rules, f: &Fighter, s: i64) -> V3 {
    let at = |y, p| {
        let q = f.pose_at(r, y, p);
        q.hand.lerp(q.tip, s, 65536)
    };
    let p = at(f.yaw, f.pitch);
    let q = f.pose(r);
    let a = (at(f.yaw + 1000, f.pitch) - at(f.yaw - 1000, f.pitch)).mul(f.wy, 2000);
    let b = (at(f.yaw, f.pitch + 1000) - at(f.yaw, f.pitch - 1000)).mul(f.wp, 2000);
    let t = v(p.z - f.z, 0, -(p.x - f.x)).mul(f.turning * 175 / 10_000, 1_000);
    a + b + t + q.hand_dir.mul(f.wr, Q) + v(f.vx + f.kx, 0, f.vz + f.kz)
}
/// Moves blade (and a little the body) so that its point shifts by `push` along n, given total softness k.
fn give(r: &Rules, f: &mut Fighter, l: &Lever, n: V3, amount: i64, k: i64, speed: bool) {
    // amount: u (place) or u/s (speed) that all sides together must give
    let i = inertia(r, f);
    let big = |j: i64| ((amount as i128 * j as i128 * 1000) / (k as i128 * i as i128)) as i64;
    let (dy, dp) = (big(l.jy), big(l.jp));
    let b = (amount as i128 * body_k(r, n) as i128 / k as i128) as i64;
    if speed {
        f.wy += dy;
        f.wp += dp;
        f.push(r, n.x * b / Q, n.z * b / Q)
    } else {
        f.yaw += dy;
        f.pitch += dp;
        f.x += n.x * b / Q;
        f.z += n.z * b / Q
    }
}
fn clamp_blade(r: &Rules, f: &mut Fighter) {
    let l = &r.limits;
    let (y, lo, hi) = (l.yaw * 1000 + 8000, l.pitch_low * 1000 - 8000, l.pitch_high * 1000 + 8000);
    if f.yaw.abs() > y {
        f.yaw = f.yaw.clamp(-y, y);
        f.wy = 0
    }
    if f.pitch < lo || f.pitch > hi {
        f.pitch = f.pitch.clamp(lo, hi);
        f.wp = 0
    }
}

/// One step for everybody; `input` needs one for each who moves, `ghosts` one for each but fighter 0. With ghosts only fighter 0 moves for real, the others follow them, and nothing is wounded.
pub fn step(
    r: &Rules,
    f: &mut [Fighter],
    pairs: &mut Pairs,
    input: &[Input],
    ghosts: Option<&[Ghost]>,
    place: &Around,
    out: &mut Vec<Contact>,
) {
    let live = if ghosts.is_some() { 1 } else { f.len() };
    // whose blade comes first changes every step, so no place in the list is the better one
    pairs.first = 1 - pairs.first;
    let start: Vec<_> = f.iter().map(|g| (g.x, g.z)).collect();
    let mut plans: Vec<Plan> = f
        .iter_mut()
        .zip(input)
        .take(live)
        .map(|(g, i)| {
            let plan = decide(r, g, i);
            legs(r, g, i);
            plan
        })
        .collect();
    for (g, ghost) in f.iter_mut().skip(1).zip(ghosts.into_iter().flatten()) {
        *g = ghost.0
    }
    for (i, plan) in plans.iter_mut().enumerate() {
        for a in (0..f.len()).filter(|a| foes(f, place, i, *a)) {
            meet(r, &f[i], &f[a], plan)
        }
    }
    let all = &*f;
    let mut meetings: Vec<Meeting> = (0..live)
        .flat_map(|a| {
            (a + 1..f.len()).map(move |b| Meeting { a, b, foes: foes(all, place, a, b), touching: false, clash: 0 })
        })
        .filter(|m| {
            // too far apart for anything to happen within one step
            let (a, b) = (&f[m.a], &f[m.b]);
            hyp(a.x - b.x, a.z - b.z) < NEAR && (a.floor - b.floor).abs() < NEAR
        })
        .collect();
    if pairs.first == 1 {
        meetings.reverse()
    }
    let walls: Vec<Vec<Wall>> = f.iter().map(|g| around(place.walls, g, WALLS)).collect();
    for group in groups(f.len(), &meetings) {
        let mut near: Vec<&mut Meeting> = meetings.iter_mut().filter(|m| group.contains(&m.a)).collect();
        for part in 0..PARTS {
            for &i in group.iter().filter(|i| **i < live) {
                arms(r, &mut f[i], &plans[i])
            }
            // everything of a group moves in pieces so small that no blade passes through another
            let fast = |i: usize| ghosts.filter(|_| i > 0).map_or_else(|| speed(&f[i]), |g| ghost_reach(&g[i - 1]));
            let sum = near.iter().map(|m| fast(m.a) + fast(m.b)).max().unwrap_or(0);
            let cut = (sum / (HZ * PARTS) / (25 * MM) + 1).min(12);
            for m in 0..cut {
                for &i in &group {
                    match ghosts.filter(|_| i > 0).map(|g| &g[i - 1]) {
                        Some(ghost) => f[i] = mix(&ghost.0, &ghost.1, part * cut + m + 1, PARTS * cut),
                        None => fly(r, &mut f[i], HZ * PARTS * cut),
                    }
                }
                for one in &near {
                    keep_apart(r, f, one.a, one.b, one.b < live)
                }
                for &i in group.iter().filter(|i| **i < live) {
                    stay_inside(r, &mut f[i]);
                    if let Some(at) = strikes_wall(r, &walls[i], &mut f[i]) {
                        out.push(Contact { by: i, on: i, ..at });
                    }
                }
                for one in &mut near {
                    let apart = Apart::now(r, f, &walls[one.a], &walls[one.b], one.a, one.b);
                    touch(r, f, pairs, one, ghosts, &apart, out)
                }
            }
            for one in near.iter().filter(|m| m.touching) {
                drag(r, f, one, live)
            }
        }
    }
    for (g, (x, z)) in f.iter_mut().zip(start).take(live) {
        let (dx, dz, most) = (g.x - x, g.z - z, r.mv.most_per_step * MM);
        let d = hyp(dx, dz);
        if d > most {
            g.x = x + dx * most / d;
            g.z = z + dz * most / d;
        }
        if !g.bare {
            carry(r, g, (x, z), place);
        }
    }
    for one in meetings.iter().filter(|m| m.touching) {
        if one.clash > 1500 * MM && !pairs.bound.contains_key(&(one.a, one.b)) {
            let (a, b) = (f[one.a].pose(r), f[one.b].pose(r));
            let (_, _, p, q) = closest(a.hand, a.tip, b.hand, b.tip);
            for i in [one.a, one.b].into_iter().filter(|i| *i < live) {
                let (g, c) = (&mut f[i], &r.stamina);
                let cost =
                    (one.clash * 1000 * c.clash_max / (14_000 * MM)).clamp(c.clash_min * 1000, c.clash_max * 1000);
                g.stamina = (g.stamina - cost).max(0);
                g.rest = 0
            }
            out.push(Contact {
                kind: Kind::Clash,
                by: one.a,
                on: one.b,
                part: 255,
                pos: p.lerp(q, 1, 2),
                dir: (p - q).unit(),
                speed: one.clash,
                damage: 0,
            });
        }
        pairs.bound.insert((one.a, one.b), BOUND + 1);
    }
    pairs.stopped.retain(|_, steps| {
        *steps -= 1;
        *steps > 0
    });
    pairs.bound.retain(|_, steps| {
        *steps -= 1;
        *steps > 0
    });
}

/// Can the blades of these two touch each other and their bodies at all?
fn foes(f: &[Fighter], place: &Around, a: usize, b: usize) -> bool {
    let reaches = |a, b| (place.reach)(a, b) != Reach::Nothing;
    f[a].team != f[b].team && (reaches(a, b) || reaches(b, a))
}

/// A strike that meets a wall ends there. Not while it is only being raised: then the sword is held closer.
fn strikes_wall(r: &Rules, walls: &[Wall], g: &mut Fighter) -> Option<Contact> {
    if g.phase != SWING || g.spent != 0 || g.t <= r.strike.hang {
        return None;
    }
    let pos = caught(r, walls, g, r.wall.scrape)?;
    let way = blade_speed(r, g, 50_000);
    wasted(g);
    Some(Contact { kind: Kind::Wall, by: 0, on: 0, part: 255, pos, dir: way.unit(), speed: way.length(), damage: 0 })
}
/// Who can come near whom, directly or through others: each such group is worked out by itself, so nobody notices
/// anything of a fight elsewhere.
fn groups(count: usize, meetings: &[Meeting]) -> Vec<Vec<usize>> {
    let mut name: Vec<usize> = (0..count).collect();
    for m in meetings {
        let (a, b) = (name[m.a], name[m.b]);
        for n in &mut name {
            if *n == a.max(b) {
                *n = a.min(b)
            }
        }
    }
    let mut groups = vec![vec![]; count];
    for (i, n) in name.into_iter().enumerate() {
        groups[n].push(i)
    }
    groups.retain(|g| !g.is_empty());
    groups
}
/// What walls keep apart between two enemies.
struct Apart<'a> {
    walls: &'a [Wall],
    /// Whose blade reaches into or through a wall between the two: it touches nobody on the other side. The blade of the
    /// other one still does, or hiding the own blade in a wall would protect from everything.
    lost: [bool; 2],
}
impl Apart<'_> {
    fn now<'a>(r: &Rules, f: &[Fighter], ours: &'a [Wall], theirs: &[Wall], a: usize, b: usize) -> Apart<'a> {
        if !between(r, ours, &f[a], &f[b]) {
            return Apart { walls: &[], lost: [false; 2] };
        }
        let through = |walls: &[Wall], g: &Fighter| caught(r, walls, g, 0).is_some();
        Apart { walls: ours, lost: [through(ours, &f[a]), through(theirs, &f[b])] }
    }
    /// Nothing but air where the two blades are nearest to each other.
    fn blades_meet(&self, r: &Rules, f: &[Fighter; 2]) -> bool {
        self.walls.is_empty() || {
            let (x, y) = (f[0].pose(r), f[1].pose(r));
            let (_, _, p, q) = closest(x.hand, x.tip, y.hand, y.tip);
            self.clear(p, q)
        }
    }
    /// Is there room between these two places, without any wall?
    fn clear(&self, a: V3, b: V3) -> bool {
        !self.walls.iter().any(|w| w.crosses(a, b))
    }
}
/// Two enemies as they are now: guards, blades and bodies.
fn touch(
    r: &Rules,
    f: &mut [Fighter],
    pairs: &mut Pairs,
    one: &mut Meeting,
    ghosts: Option<&[Ghost]>,
    walls: &Apart,
    out: &mut Vec<Contact>,
) {
    let mut two = [f[one.a], f[one.b]];
    let apart = hyp(two[0].x - two[1].x, two[0].z - two[1].z);
    if !one.foes || !(two[0].alive && two[1].alive) || apart > 330_000 {
        return;
    }
    let ghost = ghosts.map(|g| &g[one.b - 1]);
    let bound = pairs.bound.contains_key(&(one.a, one.b));
    let mut found = vec![];
    let mut stopped = pairs.stopped.get(&one.b).copied().unwrap_or(0);
    let clash = cross(r, &mut two, pairs.first, bound, ghost, walls, &mut stopped, &mut found);
    if stopped > 0 {
        pairs.stopped.insert(one.b, stopped);
    }
    for by in [pairs.first, 1 - pairs.first].into_iter().filter(|by| !walls.lost[*by]) {
        found.extend(run_into(r, &mut two, by));
    }
    one.touching |= clash > 0;
    one.clash = one.clash.max(clash);
    let who = [one.a, one.b];
    out.extend(found.into_iter().map(|c| Contact { by: who[c.by], on: who[c.on], ..c }));
    (f[one.a], f[one.b]) = (two[0], two[1]);
}
/// Whoever grabs on the run has the other one as soon as the bodies meet, wherever the hands are.
fn run_into(r: &Rules, f: &mut [Fighter; 2], by: usize) -> Option<Contact> {
    let (g, other) = (f[by], f[1 - by]);
    if g.phase != SWING || g.spent != 0 || g.t <= r.strike.hang || !runs(r, &g, closing(&g, &other)) {
        return None;
    }
    let (x, z) = (other.x - g.x, other.z - g.z);
    let meets = hyp(x, z) < (r.mv.body_gap + CATCH) * MM && (g.floor - other.floor).abs() < TALL;
    if !meets || turn(atan2(x, z), g.body).abs() > AHEAD {
        return None;
    }
    f[by].spent = 1;
    Some(Contact {
        kind: Kind::Hit,
        by,
        on: 1 - by,
        part: 1,
        pos: v(other.x, other.feet() + 1200 * MM, other.z),
        dir: v(x, 0, z).unit(),
        speed: closing(&g, &other) * MM,
        damage: damage(r, &g, &other, 1),
    })
}
/// Arms reach so much further round somebody than the bodies are apart, in mm, and so far to each side.
const CATCH: i64 = 60;
const AHEAD: i64 = 45_000;
/// What blades that lie against each other do to the arms.
fn drag(r: &Rules, f: &mut [Fighter], one: &Meeting, live: usize) {
    let strikes = |g: &Fighter| g.phase == SWING && g.spent == 0;
    let both = strikes(&f[one.a]) && strikes(&f[one.b]);
    for i in [one.a, one.b].into_iter().filter(|i| *i < live) {
        let g = &mut f[i];
        if both {
            blocked(r, g, false)
        }
        if g.phase != SWING {
            let k = 100 - r.contact.bind_drag_pct;
            g.wy = g.wy * k / 100;
            g.wp = g.wp * k / 100
        }
    }
}
/// Two who are near each other during one step.
struct Meeting {
    a: usize,
    b: usize,
    foes: bool,
    touching: bool,
    clash: i64,
}
/// Blades that touched count as lying against each other for so many steps more.
pub(crate) const BOUND: i64 = 6;
/// For so many steps a client takes what its guard meets for the same strike.
pub(crate) const STOPPED: i64 = 30;
/// How far around somebody walls matter: arms, blade, and what they walk in a step.
const WALLS: i64 = 3500 * MM;
/// Whoever stands this much higher is above the other one, not beside.
const TALL: i64 = 1700 * MM;
/// Further apart, two fighters can't reach each other within a step.
pub(crate) const NEAR: i64 = 6000 * MM;

/// How far any point of a fighter can get in a second at the speed they have now.
fn speed(g: &Fighter) -> i64 {
    (g.wy.abs().max(g.turning.abs()) + g.wp.abs()) / 1000 * 1745 * 15 / 10
        + g.wr.abs()
        + g.vx.abs()
        + g.vz.abs()
        + g.kx.abs()
        + g.kz.abs()
}
fn ghost_reach(g: &Ghost) -> i64 {
    ((g.1.yaw - g.0.yaw).abs() + (g.1.pitch - g.0.pitch).abs() + turn(g.1.body, g.0.body).abs()) * 60 / 1000 * 2600
        + (g.1.x - g.0.x).abs() * 60
}
/// Moves on for 1/d second.
fn fly(r: &Rules, g: &mut Fighter, d: i64) {
    g.x += (g.vx + g.kx) / d;
    g.z += (g.vz + g.kz) / d;
    g.body = turn(g.body + g.turning / d, 0);
    g.yaw += g.wy / d;
    g.pitch += g.wp / d;
    g.reach += g.wr / d;
    let (lo, hi) = (r.arms.pull_back * MM, r.arms.thrust * MM);
    if g.reach < lo || g.reach > hi {
        g.reach = g.reach.clamp(lo, hi);
        g.wr = 0
    }
}
/// Blades and bodies of two enemies, as they are now. Gives the closing speed if the blades touch, or else 0.
fn cross(
    r: &Rules,
    f: &mut [Fighter; 2],
    first: usize,
    bound: bool,
    ghost: Option<&Ghost>,
    walls: &Apart,
    stopped: &mut i64,
    out: &mut Vec<Contact>,
) -> i64 {
    let mut clash = 0;
    guards(r, f, ghost, walls, stopped, out);
    for round in 0..8 {
        let armed = !f[0].bare && !f[1].bare;
        let c = if armed && walls.lost == [false; 2] && walls.blades_meet(r, f) {
            blades(r, f, round == 0 && !bound, ghost)
        } else {
            0
        };
        clash = clash.max(c);
        let mut any = c > 0;
        for by in [first, 1 - first].into_iter().filter(|by| !walls.lost[*by] && !f[*by].bare).collect::<Vec<_>>() {
            any |= bodies(r, f, by, ghost, out)
        }
        if !any {
            break;
        }
    }
    clash
}
/// Room between a blade and the nearest part of a body.
fn gap(r: &Rules, a: &Fighter, b: &Fighter) -> i64 {
    let (p, o) = (a.pose(r), b.pose(r));
    (0..7)
        .map(|i| {
            let (s, e, rad) = b.part_with(&o, i, b.tall(r));
            let (_, _, x, y) = closest(p.hand, p.tip, s, e);
            (x - y).length() - rad * MM
        })
        .min()
        .unwrap()
}

/// A guard in the right place goes to meet the coming blade, as a trained arm would. It decides nothing, it only makes the blades really cross.
fn meet(r: &Rules, d: &Fighter, a: &Fighter, plan: &mut Plan) {
    if a.phase != SWING || a.spent != 0 || a.t <= r.strike.hang || !stops(r, d, a) {
        return;
    }
    let (x, y) = (a.pose(r), d.pose(r));
    if (x.hand - y.hand).length() > 260_000 {
        return;
    }
    let to = x.hand.lerp(x.tip, 7, 10) - y.hand;
    let yaw = turn(atan2(to.x, to.z), d.body);
    let pitch = atan2(to.y, hyp(to.x, to.z));
    let most = r.guard.seek * 1000;
    plan.yaw += (yaw - plan.yaw).clamp(-most, most);
    plan.pitch += (pitch - plan.pitch).clamp(-most, most);
    plan.accel = r.strike.swing_accel;
    plan.top = r.strike.swing_top;
}
fn arms(r: &Rules, f: &mut Fighter, i: &Plan) {
    let s = &r.strength_pct;
    let w = r.weapon(f);
    let (yaw, pitch, reach) = (i.yaw, i.pitch, i.reach);
    let fit = if f.phase == SWING { 100 } else { (s.tired + (100 - s.tired) * f.stamina / 100_000) * f.arm(r) / 100 };
    let k = i.accel * fit / 100;
    let c = cos(f.pitch).abs().max(Q * 35 / 100);
    let (ey, ep) = (((yaw - f.yaw) * c) >> 20, pitch - f.pitch);
    let e = hyp(ey, ep);
    let (a, top) = (w.accel * 1000 * k / 100, w.top_speed * 1000 * i.top / 100 * fit / 100);
    // fastest speed from which the blade can still stop at the target; gentle at the very end
    let want = ((2 * a / 1000 * e / 1000) as u64).isqrt() as i64 * 1000;
    let want = want.min(e * 14).min(top);
    let (mut wy, mut wp) = if e == 0 { (0, 0) } else { (ey * want / e, ep * want / e) };
    if f.alive {
        wy += ((f.aim_vy * c) >> 20) * s.follow / 100;
        wp += f.aim_vp * s.follow / 100;
        let h = hyp(wy, wp);
        if h > top {
            wy = wy * top / h;
            wp = wp * top / h
        }
    }
    let vy = (f.wy * c) >> 20;
    let (dy, dp) = (wy - vy, wp - f.wp);
    let (d, cap) = (hyp(dy, dp), a / (HZ * PARTS));
    let (dy, dp) = if d <= cap { (dy, dp) } else { (dy * cap / d, dp * cap / d) };
    f.wy += dy * Q / c;
    f.wp += dp;
    let ar = &r.arms;
    let goal = reach * MM;
    let er = goal - f.reach;
    let ra = ar.reach_accel * MM * k / 100;
    let want = (((2 * ra) as u128 * er.unsigned_abs() as u128).isqrt() as i64)
        .min(er.abs() * 18)
        .min(ar.reach_speed * MM * k / 100)
        * er.signum();
    f.wr = toward(f.wr, want, ra / (HZ * PARTS));
    f.lift +=
        ((i.lift - f.lift) / 18).clamp(-r.arms.lift_speed * MM / (HZ * PARTS), r.arms.lift_speed * MM / (HZ * PARTS));
    clamp_blade(r, f);
}
fn keep_apart(r: &Rules, f: &mut [Fighter], a: usize, b: usize, both: bool) {
    let (dx, dz) = (f[a].x - f[b].x, f[a].z - f[b].z);
    let d = hyp(dx, dz);
    let g = r.mv.body_gap * MM;
    let beside = (f[a].floor - f[b].floor).abs() < TALL;
    // two who have hold of each other are kept in place by that
    // A client knows of the others only what they are in it, not with whom: it goes by that.
    let halves = f[a].phase == HOLD && f[b].phase == HOLD && f[a].spent ^ 1 == f[b].spent;
    let joined = halves && (f[a].with == b as i64 + 1 && f[b].with == a as i64 + 1 || f[a].with == 0 || f[b].with == 0);
    if !joined && d < g && beside && f[a].alive && f[b].alive {
        let (nx, nz) = if d == 0 { (0, -Q) } else { (dx * Q / d, dz * Q / d) };
        let p = (g - d) / if both { 2 } else { 1 } + 1;
        f[a].x += nx * p / Q;
        f[a].z += nz * p / Q;
        if both {
            f[b].x -= nx * p / Q;
            f[b].z -= nz * p / Q
        }
    }
}
fn stay_inside(r: &Rules, a: &mut Fighter) {
    let d = hyp(a.x, a.z);
    let l = r.mv.arena_radius * MM;
    if d > l {
        a.x = a.x * l / d;
        a.z = a.z * l / d
    }
}
/// Speed of the other side's blade point when it is a ghost.
fn ghost_speed(r: &Rules, g: &Ghost, s: i64) -> V3 {
    let (a, b) = (g.0.pose(r), g.1.pose(r));
    (b.hand.lerp(b.tip, s, 65536) - a.hand.lerp(a.tip, s, 65536)).mul(HZ, 1)
}

/// A guard in the right place stops the strike, whatever the exact angle of the blades. The strike ends where it would
/// have reached the guard, before it can touch the body.
fn guards(
    r: &Rules,
    f: &mut [Fighter; 2],
    ghost: Option<&Ghost>,
    walls: &Apart,
    stopped: &mut i64,
    out: &mut Vec<Contact>,
) {
    // two strikes at the same time from sides that meet: the blades crash together and nobody is hurt
    let ready = |a: &Fighter| a.phase == SWING && a.spent == 0 && a.t > r.strike.hang;
    let nearest = |f: &[Fighter; 2]| {
        let (x, y) = (f[0].pose(r), f[1].pose(r));
        let (_, _, p, q) = closest(x.hand, x.tip, y.hand, y.tip);
        (p, q)
    };
    // the blade itself has to be on the other one's side of any wall, not only near it
    let reaches = |a: &Fighter, b: &Fighter| {
        let (x, chest) = (a.pose(r), chest(r, b));
        let (_, _, near, _) = closest(x.hand, x.tip, chest, chest + v(0, 1, 0));
        walls.clear(near, chest)
    };
    if ready(&f[0])
        && ready(&f[1])
        && !f.iter().any(|a| r.grabs(a, a.stab))
        && (f[0].t - f[1].t).abs() <= r.strike.together
        && turn(f[0].side, -f[1].side).abs() <= r.guard.width * 1000
        && faces(r, &f[0], (f[1].x, f[1].z))
        && faces(r, &f[1], (f[0].x, f[0].z))
        && (gap(r, &f[0], &f[1]).min(gap(r, &f[1], &f[0])) < 2 * r.guard.reach * MM)
        && walls.lost == [false; 2]
        && reaches(&f[0], &f[1])
        && reaches(&f[1], &f[0])
    {
        let (p, q) = nearest(f);
        let way = blade_speed(r, &f[0], 50_000);
        out.push(Contact {
            kind: Kind::Clash,
            by: 0,
            on: 1,
            part: 255,
            pos: p.lerp(q, 1, 2),
            dir: way.unit(),
            speed: way.length(),
            damage: 0,
        });
        blocked(r, &mut f[0], false);
        if ghost.is_none() {
            blocked(r, &mut f[1], false)
        } else {
            f[1].spent = 1
        }
        return;
    }
    for by in 0..2 {
        let d = 1 - by;
        let a = &f[by];
        if a.phase != SWING || a.spent != 0 || a.t <= r.strike.hang || !stops(r, &f[d], a) || walls.lost[by] {
            continue;
        }
        let (x, y) = (a.pose(r), f[d].pose(r));
        let (_, _, p, q) = closest(x.hand, x.tip, y.hand, y.tip);
        if (p - q).length() > (r.contact.blade_gap + 15) * MM && gap(r, a, &f[d]) > r.guard.reach * MM {
            continue;
        }
        if !reaches(a, &f[d]) {
            continue;
        }
        // a client keeps seeing the same strike until the server's answer comes: it counts once
        if ghost.is_some() && by == 1 {
            if *stopped > 0 {
                f[by].spent = 1;
                continue;
            }
            *stopped = STOPPED + 1;
        }
        let a = &f[by];
        let way = blade_speed(r, a, 50_000);
        out.push(Contact {
            kind: Kind::Block,
            by,
            on: d,
            part: 255,
            pos: p.lerp(q, 1, 2),
            dir: way.unit(),
            speed: way.length(),
            damage: 0,
        });
        if ghost.is_none() || by == 0 {
            catch(r, &mut f[by])
        } else {
            f[by].spent = 1
        }
    }
}
/// For a client that hears that the strike of `by` has met something, though it touched nothing here: what it met of `own`,
/// if it is near enough to have been that one. Their places differ by a little, so a hand's width of air counts.
pub fn reached(r: &Rules, own: &Fighter, by: &Fighter) -> Option<Contact> {
    const AIR: i64 = 30_000;
    let (blade, theirs) = (by.pose(r), own.pose(r));
    let (part, far, q) = (0..7)
        .map(|i| {
            let (from, to, wide) = own.part_with(&theirs, i, own.tall(r));
            let (_, _, p, q) = closest(blade.hand, blade.tip, from, to);
            (i, (p - q).length() - wide * MM, q)
        })
        .min_by_key(|near| near.1)?;
    let guard = stops(r, own, by);
    let near = far < if guard { r.guard.reach * MM + AIR } else { AIR };
    let way = v(own.x - by.x, 0, own.z - by.z).unit();
    let (kind, part) = if guard { (Kind::Block, 255) } else { (Kind::Hit, part as u8) };
    (own.team != by.team && own.alive && near).then_some(Contact {
        kind,
        by: 1,
        on: 0,
        part,
        pos: q,
        dir: way,
        speed: 0,
        damage: 0,
    })
}
/// Blade against blade. Returns the closing speed (at least 1) if they touch.
/// `fresh`: they did not touch just before, so they may spring apart.
fn blades(r: &Rules, f: &mut [Fighter; 2], fresh: bool, ghost: Option<&Ghost>) -> i64 {
    let (a, b) = (f[0].pose(r), f[1].pose(r));
    let (s, t, p, q) = closest(a.hand, a.tip, b.hand, b.tip);
    let gap = r.contact.blade_gap * MM;
    let d = (p - q).length();
    if d >= gap {
        return 0;
    }
    let n = if d < MM { v(f[0].x - f[1].x, 0, f[0].z - f[1].z).unit() } else { (p - q).unit() };
    let (la, lb) = (lever(r, &f[0], s, n), lever(r, &f[1], t, n));
    let ka = la.k + body_k(r, n);
    let kb = if ghost.is_some() { 0 } else { lb.k + body_k(r, n) };
    let k = ka + kb;
    let vb = match ghost {
        Some(g) => ghost_speed(r, g, t),
        None => blade_speed(r, &f[1], t),
    };
    let near = -(blade_speed(r, &f[0], s) - vb).along(n);
    if near > 0 {
        let bounce = if fresh && near > 1500 * MM && f[0].phase != SWING && f[1].phase != SWING {
            r.contact.bounce_pct
        } else {
            0
        };
        let j = near * (100 + bounce) / 100;
        give(r, &mut f[0], &la, n, j, k, true);
        if ghost.is_none() {
            give(r, &mut f[1], &lb, n, -j, k, true)
        }
    }
    let deep = gap - d + 20;
    give(r, &mut f[0], &la, n, deep, k, false);
    if ghost.is_none() {
        give(r, &mut f[1], &lb, n, -deep, k, false)
    }
    clamp_blade(r, &mut f[0]);
    if ghost.is_none() {
        clamp_blade(r, &mut f[1])
    }
    near.max(1)
}
/// Blade of `by` against the body of the other.
fn bodies(r: &Rules, f: &mut [Fighter; 2], by: usize, ghost: Option<&Ghost>, out: &mut Vec<Contact>) -> bool {
    let other = 1 - by;
    let mut any = false;
    // closest part first, so the arm in front of the chest is hit and not the chest
    if hyp(f[0].x - f[1].x, f[0].z - f[1].z) > 230_000 {
        return false;
    }
    let p0 = f[by].pose(r);
    let theirs = f[other].pose(r);
    let mid = v(f[other].x, f[other].feet() + 120_000, f[other].z);
    if {
        let (_, _, x, y) = closest(p0.hand, p0.tip, mid, mid + v(0, 1, 0));
        hyp(x.x - y.x, x.z - y.z)
    } > 75_000
    {
        return false;
    }
    let mut pose = p0;
    for i in 0..7 {
        let (s0, e0, rad) = f[other].part_with(&theirs, i, f[other].tall(r));
        let (s, _, p, q) = closest(pose.hand, pose.tip, s0, e0);
        let rad = (rad - r.contact.bite) * MM;
        let d = (p - q).length();
        if d >= rad {
            continue;
        }
        any = true;
        let n = if d < MM { v(f[by].x - f[other].x, 0, f[by].z - f[other].z).unit() } else { (p - q).unit() };
        let moving = match ghost {
            Some(ghost) if by == 1 => ghost_speed(r, ghost, s),
            _ => blade_speed(r, &f[by], s),
        };
        let body = v(f[other].vx + f[other].kx, 0, f[other].vz + f[other].kz);
        let near = -(moving - body).along(n);
        let own = moving - v(f[by].vx, 0, f[by].vz);
        let speed = near.max(own.length() / 2);
        let (k, g) = (&r.strike, &f[by]);
        // a strike that touches the body counts, also when the blade lay there already; anything else is only a push
        let real = g.phase == SWING && g.spent == 0 && g.t > k.hang + k.live && !stops(r, &f[other], g);
        if real || near > 300 * MM && speed > 1200 * MM && g.phase != SWING && g.t % 20 == 0 {
            let damage = if real { damage(r, g, &f[other], i) } else { 0 };
            out.push(Contact {
                kind: if real { Kind::Hit } else { Kind::Slap },
                by,
                on: other,
                part: i as u8,
                pos: q + n.mul(rad, Q),
                dir: own.unit(),
                speed,
                damage,
            });
            if real {
                f[by].spent = 1;
                if by == 0 || ghost.is_none() {
                    let k = r.contact.bite_keep_pct;
                    f[by].wy = f[by].wy * k / 100;
                    f[by].wp = f[by].wp * k / 100
                }
            }
        }
        let l = lever(r, &f[by], s, n);
        let give_by = ghost.is_none() || by == 0;
        let give_other = ghost.is_none();
        let ka = l.k + body_k(r, n);
        let kb = body_k(r, n);
        let k = if give_by { ka } else { 0 } + if give_other { kb } else { 0 };
        if k == 0 {
            continue;
        }
        let near = -(if by == 1 && ghost.is_some() { moving } else { blade_speed(r, &f[by], s) } - body).along(n);
        if near > 0 && give_by {
            give(r, &mut f[by], &l, n, near, k, true)
        }
        if give_by {
            give(r, &mut f[by], &l, n, rad - d + 20, k, false);
            clamp_blade(r, &mut f[by])
        }
        pose = f[by].pose(r);
        if give_other {
            let b = (rad - d + 20) * kb / k;
            f[other].x -= n.x * b / Q;
            f[other].z -= n.z * b / Q
        }
    }
    any
}
