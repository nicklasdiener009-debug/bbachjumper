//! The rules of a strike and a guard: which part comes next, and what each one leads to.
use crate::fighter::*;
use crate::hold::{runs, stagger_now};
use crate::kick::{begin, long};
use crate::maths::*;
use crate::numbers::{Ready, Rules, Spell};
use ff_content::Stat;

fn load_pose(side: i64, stab: bool) -> [i64; 2] {
    let (s, c) = (sin(side), cos(side));
    if stab {
        [(25_000 * s) >> 20, 12_000]
    } else {
        [(88_000 * s) >> 20, 20_000 + ((if c > 0 { 78_000 } else { 58_000 } * c) >> 20)]
    }
}
fn end_pose(side: i64, stab: bool) -> [i64; 2] {
    let (s, c) = (sin(side), cos(side));
    if stab {
        [0, 10_000]
    } else {
        [(-72_000 * s) >> 20, 4_000 - ((if c > 0 { 28_000 } else { 58_000 } * c) >> 20)]
    }
}
/// The blade in guard for each part of the clock, from a table every 30 degrees.
pub fn guard_pose(r: &Rules, side: i64) -> [i64; 2] {
    let n = r.poses.len() as i64;
    let w = TURN / n;
    let s = side.rem_euclid(TURN);
    let (a, b) = (r.poses[(s / w % n) as usize], r.poses[((s / w + 1) % n) as usize]);
    let u = s % w;
    [0, 1].map(|k| (a[k] * 1000 * (w - u) + b[k] * 1000 * u) / w)
}
/// The one question of every defence. `strike` is seen from the striker, so it is mirrored for the one who guards.
pub fn covers(r: &Rules, d: &Fighter, side: i64, stab: bool) -> bool {
    let w = if stab { r.guard.width_stab } else { r.guard.width } * 1000;
    guarding(r, d) && turn(d.guard_side, -side).abs() <= w
}
/// Is a guard up at all, whatever side it is on?
pub fn guarding(r: &Rules, d: &Fighter) -> bool {
    d.alive && d.phase == FREE && d.guard >= r.guard.up && d.beat <= r.weapon(d).beat_steps && d.stamina > 0
}
/// A guard only helps against somebody in front: whoever is surrounded has to move.
/// `striker` is where that one stands.
pub fn faces(r: &Rules, d: &Fighter, striker: (i64, i64)) -> bool {
    turn(atan2(striker.0 - d.x, striker.1 - d.z), d.body).abs() <= r.guard.front * 1000
}
/// Does the guard stand between the two, as they are now?
pub fn stops(r: &Rules, d: &Fighter, striker: &Fighter) -> bool {
    !r.grabs(striker, striker.stab) && covers(r, d, striker.side, striker.stab) && faces(r, d, (striker.x, striker.z))
}
/// A strike was stopped by a guard.
pub fn blocked(r: &Rules, f: &mut Fighter, parry: bool) {
    if matches!(f.phase, DOWN | HOLD) {
        // whoever was knocked down since then has lost that strike anyway
        return;
    }
    if parry {
        f.enter(OPEN);
        f.t = r.strike.broken - r.strike.open;
    } else {
        f.enter(RECOVER);
    }
    f.spent = 1;
}
/// The blade springs back from a wall. That is a miss: it takes as long as the whole cut, and then leaves an opening.
pub fn wasted(f: &mut Fighter) {
    f.wy = -f.wy / 4;
    f.wp = -f.wp / 4;
    f.spent = -1;
}
/// The blade springs back from a guard. What follows is decided later, by the server.
pub fn catch(r: &Rules, f: &mut Fighter) {
    f.wy = -f.wy / 4;
    f.wp = -f.wp / 4;
    f.spent = 1;
    f.caught = r.net.wait_cap_steps + r.net.jitter_steps;
}
/// The guard did its work against a blow of `by`.
pub fn held(r: &Rules, f: &mut Fighter, by: &Fighter, parry: bool) {
    if parry {
        f.stamina = (f.stamina + r.guard.parry_gain * 1000).min(100_000);
        f.quick = r.guard.answer;
        if f.phase == WIND {
            f.spent = f.spent.max(-r.strike.wind_answer);
        }
    } else {
        let cost = r.guard.cost * r.weapon(by).crush_pct * r.weapon(f).cover_pct / 10;
        f.stamina = (f.stamina - cost).max(0);
        f.rest = 0;
        if f.stamina == 0 {
            f.enter(OPEN);
        }
    }
}
/// What the arms are to do in this step.
#[derive(Clone, Copy, Default)]
pub struct Plan {
    pub yaw: i64,
    pub pitch: i64,
    pub reach: i64,
    pub accel: i64,
    pub top: i64,
    pub lift: i64,
}
/// The rules of a strike and a guard for one step, and where the arms have to go.
pub fn decide(r: &Rules, f: &mut Fighter, i: &Input) -> Plan {
    if f.bare {
        // a blow may have thrown them into another phase, but there is nothing to come back from
        (f.phase, f.t, f.spent, f.caught, f.locked) = (FREE, 0, 0, 0, 0);
    }
    if !f.alive || f.bare {
        f.aim_vy = 0;
        f.aim_vp = 0;
        f.guard = 0;
        (f.low, f.lean) = (0, 0);
        f.phase = FREE;
        let weak = r.strength_pct.light;
        return Plan { yaw: f.yaw, pitch: r.limits.pitch_low * 1000, reach: 0, accel: weak, top: weak, lift: 0 };
    }
    if f.caught > 0 {
        f.caught -= 1;
        if f.caught == 0 {
            blocked(r, f, false);
        }
    } else {
        f.t = (f.t + 1).min(1_000_000);
    }
    f.locked = (f.locked - 1).max(0);
    f.steady = (f.steady - 1).max(0);
    f.quick = (f.quick - 1).max(0);
    let side = side_of(i64::from(i.yaw), i64::from(i.pitch));
    next_phase(r, f, i, side);
    duck(r, f, i);
    raise_guard(r, f, i, side);
    if f.phase != HOLD {
        f.braced = f.guard > 0;
    }
    f.power = i.buttons & POWER != 0;

    let mut plan = place(r, f, i);
    let l = &r.limits;
    plan.yaw = plan.yaw.clamp(-l.yaw * 1000, l.yaw * 1000);
    plan.pitch = plan.pitch.clamp(l.pitch_low * 1000, l.pitch_high * 1000);
    // how the wished place moves: the arms carry that along, so a sweeping hand is not braked at every step
    let most = r.weapon(f).top_speed * 2000;
    let follow = |at: &mut i64, speed: &mut i64, to: i64| {
        let now = ((to - *at) * HZ).clamp(-most, most);
        *speed += (now - *speed) / 3;
        *at = to;
    };
    follow(&mut f.aim_y, &mut f.aim_vy, plan.yaw);
    follow(&mut f.aim_p, &mut f.aim_vp, plan.pitch);
    plan
}

/// `spent` of a bow or a staff that was let go: ready, a bow before it was full, and one held ready for long.
pub const LOOSED: i64 = 2;
pub const LOOSED_QUICK: i64 = 3;
pub const LOOSED_LONG: i64 = 4;

/// Is this a punch that was held back, on its way or just done?
fn heavy(r: &Rules, f: &Fighter) -> bool {
    f.act == 1 && matches!(f.phase, SWING | RECOVER) && r.weapon_is_fists(f)
}
/// Does a punch come from above (`0`) or from below (half a turn)?
fn from(f: &Fighter, side: i64) -> bool {
    turn(f.side, side).abs() <= 45_000
}
/// A heavy punch from above.
fn overhand(r: &Rules, f: &Fighter) -> bool {
    heavy(r, f) && from(f, 0)
}
/// How much more, in percent, a blow of the bare arm takes than a plain punch: from below into one who is down low,
/// and from above when it was held back.
fn arm_pct(r: &Rules, by: &Fighter, struck: &Fighter) -> i64 {
    if !r.weapon_is_fists(by) || by.stab {
        return 100;
    }
    let a = &r.arm;
    let mut pct = 100;
    if from(by, TURN / 2) && (struck.low > 0 || struck.is_open()) {
        pct += a.uppercut_more_pct;
    }
    if overhand(r, by) {
        pct += a.overhand_more_pct;
    }
    pct
}
/// Did a bare arm land from so close that it was the elbow? `stood` is where its owner was when it touched.
pub(crate) fn elbow(r: &Rules, stood: (i64, i64), struck: &Fighter) -> bool {
    hyp(stood.0 - struck.x, stood.1 - struck.z) <= r.arm.elbow_mm * MM
}
/// Puts somebody on the ground, unless they have only just got up. Says whether it did.
pub fn knock_down(r: &Rules, f: &mut Fighter) -> bool {
    if !f.alive || f.bare || matches!(f.phase, DOWN | HOLD) || f.steady > 0 || r.ground.lie_steps == 0 {
        return false;
    }
    f.enter(DOWN);
    (f.spent, f.down, f.taken) = (LIES, 0, 0);
    (f.guard, f.beat, f.quick, f.dodge) = (0, 0, 0, 0);
    true
}

/// Somebody who lay there gets up now.
pub(crate) fn rise(r: &Rules, f: &mut Fighter) {
    f.enter(DOWN);
    (f.spent, f.down, f.steady) = (RISES, r.ground.lie_steps, 0);
}

/// On the ground: guard covers up, a step aside rolls away, and strike or any step gets up at once for some breath.
/// Whoever does nothing gets up a little later for nothing, so nobody can be kept down.
fn on_ground(r: &Rules, f: &mut Fighter, i: &Input) {
    let g = &r.ground;
    let (l, w) = (i64::from(i.left), i64::from(i.forward));
    let moves = hyp(l, w) > 20;
    f.down = (f.down + 1).min(10_000);
    let then = |f: &mut Fighter, what: i64, cost: i64| {
        f.stamina -= cost;
        if cost > 0 {
            f.rest = 0;
        }
        f.enter(DOWN);
        f.spent = what;
    };
    let pays = |cost: i64| f.stamina >= cost * 1000;
    match f.spent {
        // heavy armour is slow to get up in
        RISES if f.t >= g.rise_steps * 100 / r.light(f).max(1) => {
            f.enter(FREE);
            (f.spent, f.down, f.taken, f.steady) = (0, 0, 0, g.steady_steps);
        }
        RISES => {}
        ROLLS if f.t >= g.roll_steps => then(f, RISES, 0),
        ROLLS => {}
        _ if f.down >= g.lie_steps => then(f, RISES, 0),
        _ if f.down >= g.stun_steps && i.buttons & DODGE != 0 && pays(g.roll_cost) => {
            let h = hyp(l, w).max(1);
            (f.dodge_x, f.dodge_z) = if moves { (l * 100 / h, w * 100 / h) } else { (0, -100) };
            then(f, ROLLS, g.roll_cost * 1000)
        }
        _ if i.buttons & BRACE != 0 => f.spent = COVERS,
        _ if f.down >= g.stun_steps && (moves || i.buttons & POWER != 0) && pays(g.rise_cost) => {
            then(f, RISES, g.rise_cost * 1000)
        }
        _ => f.spent = LIES,
    }
}

/// So much of a blow somebody feels who is on the ground: less if they cover up, and one fall has an end.
pub(crate) fn on_the_fallen(r: &Rules, f: &Fighter, damage: i64) -> i64 {
    if !matches!(f.phase, DOWN | HOLD) {
        return damage;
    }
    let felt = if f.phase == DOWN && f.spent == COVERS { damage * r.ground.cover_pct / 100 } else { damage };
    felt.min(left_to_take(r, f))
}
/// The most that somebody can still lose now, in hundredths of a point.
pub fn left_to_take(r: &Rules, f: &Fighter) -> i64 {
    if matches!(f.phase, DOWN | HOLD) {
        (r.life * r.ground.most_pct - f.taken).max(0)
    } else {
        i64::MAX
    }
}

fn next_phase(r: &Rules, f: &mut Fighter, i: &Input, side: Option<i64>) {
    if f.phase == FREE && begin(r, f, i) {
        return;
    }
    match f.phase {
        KICK_PHASE => {
            if f.t >= long(r, f) {
                f.enter(FREE);
                f.spent = 0;
            }
            return;
        }
        DOWN => return on_ground(r, f, i),
        // that is for the server to say
        HOLD => return,
        _ => {}
    }
    let k = &r.strike;
    let (hit, guard) = (i.buttons & POWER != 0, i.buttons & BRACE != 0);
    if let Some(ready) = r.readies(f).filter(|_| f.phase != OPEN) {
        return draw_bow(r, f, i, ready);
    }
    match f.phase {
        FREE => {
            wind_up(r, f, i, side);
        }
        WIND => {
            let elsewhere = side.filter(|x| turn(*x, f.side).abs() > k.redirect * 1000);
            if guard {
                f.stamina = (f.stamina - k.cost_cancel * 1000).max(0);
                f.rest = 0;
                f.enter(FREE);
            } else if let (true, Some(side), true) =
                (hit, elsewhere, f.stamina >= r.strike_cost(f) + k.cost_redirect * 1000)
            {
                f.side = side;
                f.stamina -= k.cost_redirect * 1000;
                f.rest = 0;
                let left = -f.spent - f.t;
                f.enter(WIND);
                f.spent = -k.wind_redirect.max(left);
            } else if !hit && f.t >= -f.spent {
                // the commitment: from here on the side can't change
                let heavy = r.punch.heavy_steps > 0
                    && r.weapon_is_fists(f)
                    && !f.stab
                    && f.t >= -f.spent + r.punch.heavy_steps
                    && f.stamina >= r.strike_cost(f) + r.punch.heavy_cost * 1000;
                f.act = i64::from(heavy);
                let cost = r.strike_cost(f) + if heavy { r.punch.heavy_cost * 1000 } else { 0 };
                f.stamina = (f.stamina - cost).max(0);
                f.rest = 0;
                f.enter(SWING);
                f.spent = 0;
                f.quick = 0;
                f.at_commit = [i64::from(i.yaw), i64::from(i.pitch)];
            }
        }
        SWING => {
            if f.t > k.hang + k.cut {
                if f.spent == 0 && runs(r, f, hyp(f.vx, f.vz) / MM) {
                    // whoever runs at somebody and finds nobody stumbles on
                    stagger_now(r, f, r.hold.fail_steps);
                    return;
                }
                f.enter(RECOVER);
                // one that ended at a wall is a miss
                f.spent = f.spent.max(0);
            }
        }
        RECOVER => {
            // after an overhand the arm is slow to do anything, not only to come to rest
            let slow = if overhand(r, f) { 100 + r.arm.overhand_slow_pct } else { 100 };
            if f.t * 100 >= k.next_after * slow && wind_up(r, f, i, side) {
                return;
            }
            let long = match (f.spent, f.stab) {
                (0, _) => k.recover_miss,
                (_, true) => k.recover_stab,
                _ => k.recover,
            } * r.weapon(f).pace_pct
                / 100
                * if heavy(r, f) { r.punch.heavy_recover_pct } else { 100 }
                / 100
                * slow
                / 100
                // whoever is weighed down is slower to be ready again
                * 100
                / r.light(f).max(1);
            if guard && f.t * 100 >= k.guard_after * slow || f.t >= long {
                f.enter(FREE);
                f.spent = 0;
            }
        }
        _ => {
            if f.t >= k.broken {
                f.enter(FREE);
                f.spent = 0;
            }
        }
    }
}

/// Head and chest go down while nothing else is under way, and to a side with a step there that is not taken.
fn duck(r: &Rules, f: &mut Fighter, i: &Input) {
    let d = &r.duck;
    let down = d.steps > 0 && i.buttons & DUCK != 0 && f.phase == FREE && f.stamina > 0;
    f.low = if down { (f.low + 1).min(d.steps) } else { (f.low - 1).max(0) };
    // the same side as a step would go to
    let to = if down && leans(i) { i64::from(i.left.signum()) * d.lean_mm } else { 0 };
    f.lean = toward(f.lean, to, (d.lean_mm / d.steps.max(1)).max(1));
}
/// A step to a side that keeps the feet where they are.
fn leans(i: &Input) -> bool {
    i.left.unsigned_abs() > 50 && i.forward.unsigned_abs() <= 20
}

/// A bow is drawn as long as strike is held and looses when it is let go; a staff's spell is called the same way. Let
/// go too early, or guard, and it goes down again. How long it was held is kept in `spent`, from `LOOSED` on. Holding
/// it ready takes breath, and without enough for the shot it goes down.
fn draw_bow(r: &Rules, f: &mut Fighter, i: &Input, ready: Ready) {
    let (hit, down) = (i.buttons & POWER != 0, i.buttons & BRACE != 0);
    let cost = ready.cost * 1000;
    match f.phase {
        FREE if hit && !down && f.stamina >= cost => {
            f.stab = true;
            f.enter(WIND);
            f.spent = -ready.make;
        }
        WIND if down || !hit && f.t < ready.quick => {
            f.enter(FREE);
            f.spent = 0;
        }
        WIND if !hit => {
            let held = f.t - ready.make;
            f.stamina = (f.stamina - cost).max(0);
            f.rest = 0;
            f.enter(RECOVER);
            f.spent = match held {
                ..0 => LOOSED_QUICK,
                _ if held >= ready.long => LOOSED_LONG,
                _ => LOOSED,
            };
        }
        WIND if f.t > ready.make => {
            f.stamina = (f.stamina - ready.tire * 1000 / HZ).max(0);
            // what is left must pay for the shot
            if f.stamina < cost {
                f.enter(FREE);
                f.spent = 0;
            }
        }
        // only after a shot is a new arrow to be nocked
        RECOVER if f.t >= reload(r, f, ready) => {
            f.enter(FREE);
            f.spent = 0;
        }
        _ => {}
    }
}
fn reload(r: &Rules, f: &Fighter, ready: Ready) -> i64 {
    match f.spent {
        LOOSED_QUICK => ready.quick_reload,
        LOOSED.. => ready.reload,
        _ => r.strike.recover,
    }
}

/// Starts a strike, if the player wants one and can. During the wind-up `spent` holds minus its length.
fn wind_up(r: &Rules, f: &mut Fighter, i: &Input, side: Option<i64>) -> bool {
    let k = &r.strike;
    if i.buttons & POWER == 0 || i.buttons & BRACE != 0 || f.locked > 0 || f.stamina < r.strike_cost(f) {
        return false;
    }
    let chained = f.phase == RECOVER;
    if chained {
        // the next strike comes from where the last one ended, unless the hand is somewhere near it
        let end = end_pose(f.side, f.stab);
        let from = side_of(end[0], end[1]).or(side_of(f.aim_y, f.aim_p)).unwrap_or(-f.side);
        f.side = side.filter(|x| turn(*x, from).abs() < 100_000).unwrap_or(from);
    } else if let Some(x) = side.or(side_of(f.aim_y, f.aim_p)) {
        f.side = x;
    }
    f.stab = i.reach > 0;
    let quick = f.quick > 0;
    f.enter(WIND);
    let pace = r.weapon(f).pace_pct;
    f.spent = -match (quick, chained) {
        (true, _) => k.wind_answer,
        (_, true) => k.wind_next * pace / 100,
        _ => k.wind * pace / 100,
    };
    true
}

/// A guard that was down for a moment starts where the hand is; before that it turns there from its last place.
/// Pressing strike while the guard is up beats the coming blade away: a parry if the blow lands within `beat` steps.
/// Too early, and the guard is out of place for `beat_miss` steps, also when it is let go and raised again.
fn raise_guard(r: &Rules, f: &mut Fighter, i: &Input, side: Option<i64>) {
    let g = &r.guard;
    let hit = i.buttons & POWER != 0;
    if f.beat > r.weapon(f).beat_steps + g.beat_miss || f.beat < 0 {
        f.beat = -i64::from(hit);
    } else if f.beat > 0 {
        f.beat += 1;
    }
    if f.phase == FREE && i.buttons & BRACE != 0 && r.readies(f).is_none() {
        if f.guard == 0 {
            f.guard_side = side.unwrap_or(f.guard_side);
        }
        if f.guard <= 0 {
            f.guard = 0;
            f.beat = if hit && f.beat == 0 { -1 } else { f.beat };
        }
        f.guard = (f.guard + 1).min(1_000_000);
        if f.beat == 0 && hit && f.guard >= g.up {
            f.beat = 1;
            f.stamina = (f.stamina - g.beat_cost * 1000).max(0);
            f.rest = 0;
        }
        if let Some(x) = side {
            let most = g.turn_per_step * 1000;
            f.guard_side = turn(f.guard_side + turn(x, f.guard_side).clamp(-most, most), 0);
        }
    } else if f.guard > 0 {
        f.guard = -g.again;
    } else if f.guard < 0 {
        f.guard += 1;
    }
}

/// Where the blade and the hands go in this part of the strike.
fn place(r: &Rules, f: &Fighter, i: &Input) -> Plan {
    let (k, arms) = (&r.strike, &r.arms);
    let (weak, strong) = (r.strength_pct.light, r.strength_pct.power);
    let wish = [i64::from(i.yaw), i64::from(i.pitch)];
    let (load, end) = (load_pose(f.side, f.stab), end_pose(f.side, f.stab));
    let plan = |to: [i64; 2], reach: i64, strength: i64, lift: i64| Plan {
        yaw: to[0],
        pitch: to[1],
        reach,
        accel: strength,
        top: strength,
        lift,
    };
    // the hands go up for a strike from above and down for one from below
    let height = |up: i64, down: i64, side: i64| {
        let c = cos(side);
        (if c > 0 { up } else { down } * MM * c) >> 20
    };
    let lift = if f.stab { 0 } else { height(arms.lift, arms.sink, f.side) };
    match f.phase {
        WIND if r.readies(f).is_some() => plan(wish, arms.pull_back, strong, 0),
        WIND => {
            let speed = [0, 1].map(|x| (end[x] - load[x]) / 90);
            let reach = if f.stab { arms.pull_back } else { arms.pull_back / 2 };
            plan(f.path(load, speed, -f.spent), reach, strong, lift)
        }
        SWING if f.caught > 0 || f.spent < 0 => plan([f.aim_y, f.aim_p], 0, weak, f.lift),
        SWING => {
            let adjust = [0, 1].map(|x| (wish[x] - f.at_commit[x]).clamp(-k.adjust * 1000, k.adjust * 1000));
            let deep = [0, 1].map(|x| load[x] - (end[x] - load[x]) / 14);
            let cut = f.t - k.hang;
            let to = if cut <= 0 {
                f.path(deep, [0, 0], k.hang)
            } else {
                let u = (cut << 12) / k.cut;
                let e = (((u * u) >> 12) * (2 * 4096 - u)) >> 12;
                [0, 1].map(|x| deep[x] + (((end[x] - deep[x]) * e) >> 12) + adjust[x] * cut / k.cut)
            };
            let reach = match f.stab {
                true if cut > k.cut / 3 => arms.thrust,
                true => arms.pull_back,
                false if cut > 0 => arms.cut,
                false => 0,
            };
            let lift = lift * (k.cut - cut).clamp(0, k.cut) / k.cut;
            Plan { accel: k.swing_accel, top: k.swing_top, ..plan(to, reach, strong, lift) }
        }
        RECOVER => {
            let long = if f.spent == 0 { k.recover_miss } else { k.recover } * r.weapon(f).pace_pct / 100;
            plan(f.path(wish, [0, 0], long), at_ease(r, i), strong, 0)
        }
        OPEN | DOWN | HOLD | KICK_PHASE => {
            let slumped = f.path([f.from[0] / 2, -25_000], [0, 0], 14);
            plan(slumped, arms.pull_back / 2, weak, -arms.sink * 2 * MM)
        }
        _ if f.guard > 0 => {
            let lift = height(r.guard.lift, r.guard.sink, f.guard_side);
            let pose = guard_pose(r, f.guard_side);
            if f.beat > r.weapon(f).beat_steps {
                // swept past the blade it was meant for
                return plan([pose[0] * 7 / 4, pose[1] * 2 / 3], arms.cut, strong, lift);
            }
            plan(pose, if f.beat > 0 { arms.cut } else { at_ease(r, i) }, strong, lift)
        }
        _ => plan(if f.t < 8 { f.path(wish, [0, 0], 8) } else { wish }, at_ease(r, i), weak, 0),
    }
}

/// How far out a player holds the hands while not striking.
fn at_ease(r: &Rules, i: &Input) -> i64 {
    match i.reach {
        1 => r.arms.thrust / 2,
        -1 => r.arms.pull_back,
        _ => 0,
    }
}

pub fn legs(r: &Rules, f: &mut Fighter, i: &Input) {
    let m = &r.mv;
    if f.bare {
        // whoever moves them has already said how fast; see `Field::follow`
        (f.kx, f.kz, f.turning) = (0, 0, 0);
        f.rest = (f.rest + 1).min(1_000_000);
        if f.rest > r.stamina.back_after_steps {
            f.stamina = (f.stamina
                + r.stamina.back_per_s * r.light(f) * 10 / HZ * (100 + f.breath_more + f.gear.tuned.get(Stat::Regain))
                    / 100)
                .min(100_000)
        }
        return;
    }
    f.kx = f.kx * m.knock_keep_pct / 100;
    f.kz = f.kz * m.knock_keep_pct / 100;
    if !f.alive {
        f.vx = 0;
        f.vz = 0;
        f.turning = 0;
        return;
    }
    let (s, c) = (sin(f.body), cos(f.body));
    let (mut l, mut w) = (i.left as i64, i.forward as i64);
    let h = hyp(l, w);
    if h > 100 {
        l = l * 100 / h;
        w = w * 100 / h
    }
    let still = f.phase != WIND && !matches!(f.phase, SWING | DOWN | HOLD | KICK_PHASE);
    if i.buttons & DODGE != 0 && still && f.dodge == 0 && f.stamina >= r.stamina.dodge * 1000 {
        let (dl, dw) = if h < 20 { (0, -100) } else { (l * 100 / h.min(100), w * 100 / h.min(100)) };
        f.dodge = m.dodge_steps;
        f.dodge_x = dl;
        f.dodge_z = dw;
        f.stamina -= r.stamina.dodge * 1000;
        f.rest = 0;
    }
    let leg = f.leg(r) * r.light(f) / 100 * r.weapon(f).step_pct / 100
        * match f.phase {
            // whoever calls a spell all but stands
            WIND if r.spell(f).is_some() => 30,
            WIND => 80,
            // a grab with a run behind it
            SWING if r.hold.most_steps > 0 && r.grabs(f, f.stab) && w > 80 => 110,
            SWING => 75,
            OPEN => 40,
            DOWN => 0,
            KICK_PHASE => 30,
            _ => {
                if f.guard > 0 {
                    70
                } else {
                    100
                }
            }
        }
        / 100;
    // low, they creep; leaning, the feet stay
    if i.buttons & DUCK != 0 && f.low > 0 {
        if leans(i) {
            l = 0;
        }
        (l, w) = (l * r.duck.step_pct / 100, w * r.duck.step_pct / 100);
    }
    let rolls = f.phase == DOWN && f.spent == ROLLS;
    let leg = if rolls { 100 } else { leg };
    let (sl, sf, acc) = if rolls {
        (f.dodge_x * r.ground.roll_mm_s, f.dodge_z * r.ground.roll_mm_s, m.accel * 4)
    } else if f.dodge > 0 {
        f.dodge -= 1;
        if f.dodge == 0 {
            // armour lengthens the wait for the next one
            f.dodge = -m.dodge_rest_steps * 100 / r.light(f).max(1)
        }
        (f.dodge_x * m.dodge_speed, f.dodge_z * m.dodge_speed, m.accel * 4)
    } else {
        if f.dodge < 0 {
            f.dodge += 1
        }
        (l * m.side, w * if w > 0 { m.forward } else { m.back }, m.accel * r.light(f) / 100)
    };
    let (sl, sf) = (sl * MM / 100 * leg / 100, sf * MM / 100 * leg / 100);
    let (tx, tz) = ((sl * c + sf * s) >> 20, (-sl * s + sf * c) >> 20);
    let (dx, dz) = (tx - f.vx, tz - f.vz);
    let (d, cap) = (hyp(dx, dz), acc * MM / HZ);
    // two who have hold of each other are moved together, see `hold`
    let joined = f.phase == HOLD;
    if joined {
    } else if d <= cap {
        f.vx = tx;
        f.vz = tz
    } else {
        f.vx += dx * cap / d;
        f.vz += dz * cap / d
    }
    let top = r.limits.turn_per_s * 1000;
    let want = if f.phase == DOWN { 0 } else { (turn(i.face as i64, f.body) * 9).clamp(-top, top) };
    if !joined {
        f.turning = toward(f.turning, want, top / 8);
    }
    // stamina
    if f.low > 0 {
        f.stamina = (f.stamina - r.duck.tire_per_s * 1000 / HZ).max(0);
        f.rest = 0;
    }
    // breath comes back only while neither striking nor guarding
    if f.phase == WIND || f.phase == SWING {
        f.rest = 0
    } else if f.guard > 0 {
        f.rest = f.rest.min(r.stamina.back_after_steps - 12)
    }
    f.rest = (f.rest + 1).min(1_000_000);
    if f.rest > r.stamina.back_after_steps && f.guard <= 0 {
        f.stamina = (f.stamina
            + r.stamina.back_per_s * r.light(f) * 10 / HZ * (100 + f.breath_more + f.gear.tuned.get(Stat::Regain))
                / 100)
            .min(100_000)
    }
}
pub fn toward(a: i64, b: i64, by: i64) -> i64 {
    a + (b - a).clamp(-by, by)
}
/// What an arrow of `by` takes from this part. It goes in like a thrust.
pub fn arrow_damage(r: &Rules, by: &Fighter, struck: &Fighter, part: usize) -> i64 {
    damage(r, &Fighter { stab: true, ..*by }, struck, part)
}
/// What the spell of `by`'s staff takes from this part, in hundredths of a point.
pub fn spell_damage(r: &Rules, by: &Fighter, struck: &Fighter, part: usize) -> i64 {
    damage(r, &Fighter { stab: false, ..*by }, struck, part)
}
/// Server only: a spell bursts by somebody. It breaks what they have begun as any blow does, pushes them away from its
/// middle (`away`) and staggers them. A strike that is committed goes on. Returns true if this killed.
pub fn burst(r: &Rules, struck: &mut Fighter, spell: &Spell, damage: i64, away: V3) -> bool {
    let died = wound(r, struck, 1, damage, away);
    if died || !struck.alive || struck.bare {
        return died;
    }
    let h = hyp(away.x, away.z).max(1);
    let push = spell.push_mm_s * MM;
    struck.push(r, away.x * push / h, away.z * push / h);
    stagger(r, struck, spell.chill_steps);
    false
}
/// Server only: a loosed gauntlet. It wounds, pushes, and whatever guard was up is gone. Returns true if this killed.
pub fn punch(r: &Rules, struck: &mut Fighter, damage: i64, away: V3, push_mm_s: i64, steps: i64) -> bool {
    let died = wound(r, struck, 1, damage, away);
    if died || !struck.alive || struck.bare {
        return died;
    }
    let h = hyp(away.x, away.z).max(1);
    struck.push(r, away.x * push_mm_s * MM / h, away.z * push_mm_s * MM / h);
    stagger(r, struck, steps);
    false
}
/// Server only: loosed sprint greaves throw whoever wears them forwards.
pub fn lunge(r: &Rules, f: &mut Fighter, mm_s: i64) {
    let d = dir(f.body, 0);
    f.push(r, (d.x * mm_s * MM) >> 20, (d.z * mm_s * MM) >> 20);
}
/// Opens somebody for so many steps. Never a shortcut: a longer stagger or the rest of a reload stays as it is, and a
/// strike that is committed goes on.
pub(crate) fn stagger(r: &Rules, f: &mut Fighter, steps: i64) {
    let left = match f.phase {
        OPEN => r.strike.broken - f.t,
        RECOVER if f.spent >= LOOSED => r.readies(f).map_or(0, |ready| reload(r, f, ready) - f.t),
        _ => 0,
    };
    if steps > left && !matches!(f.phase, SWING | DOWN | HOLD) && f.steady == 0 {
        f.enter(OPEN);
        f.spent = 0;
        f.t = (r.strike.broken - steps).max(-100);
    }
}
/// Has this one stood or guarded long enough to be thrown? Whoever strikes, reels or has just come round is not.
pub fn can_be_thrown(r: &Rules, f: &Fighter) -> bool {
    f.alive && !f.bare && f.phase == FREE && f.steady == 0 && f.t >= r.grab.footing_steps
}
/// Server only: what the weapon of `by` does beyond the wound, after a blow that landed. `throws` is given
/// for a grab, and says whether the one it met could be thrown. `way` is where the blow went.
pub fn landed(r: &Rules, by: &mut Fighter, struck: &mut Fighter, throws: Option<bool>, way: V3) {
    let w = r.weapon(by);
    // a grab leads to nothing quick, or one after the other would leave no time to answer
    if w.flow_steps > 0 && throws.is_none() {
        by.quick = by.quick.max(w.flow_steps);
        // on a slow connection the next one has begun before this is known
        if by.phase == WIND {
            by.spent = by.spent.max(-r.strike.wind_answer);
        }
    }
    if !struck.alive || struck.bare {
        return;
    }
    if throws == Some(true) {
        let (h, push) = (hyp(way.x, way.z).max(1), r.grab.push_mm_s * MM);
        struck.push(r, way.x * push / h, way.z * push / h);
        // who is out of breath can't keep their feet
        if struck.stamina >= r.ground.below_pct * 1000 || !knock_down(r, struck) {
            stagger(r, struck, r.grab.throw_steps);
        }
    } else if struck.phase == RECOVER && struck.t < 0 {
        // they were just thrown out of what they did
        struck.t = (struck.t - w.shake_steps).max(-100);
    }
}
/// Whoever stands this far round from where the body faces stands behind it.
const BEHIND: i64 = 115_000;
/// What a blow of `by` on this part takes, in hundredths of a point.
pub fn damage(r: &Rules, by: &Fighter, struck: &Fighter, part: usize) -> i64 {
    let k = &r.strike;
    let open = if struck.is_open() { k.open_pct } else { 100 };
    let stab = if by.stab { k.stab_pct } else { 100 };
    let plain = r.weapon(by).full_damage * r.part_pct[part] / 100 * open / 100 * stab * r.lets(by, struck, part) / 100;
    let mut more = r.harm_pct(by);
    if heavy(r, by) {
        more = more * r.punch.heavy_harm_pct / 100;
    }
    if r.grabs(by, by.stab) {
        more = more * r.grab.harm_pct / 100;
    }
    more = more * arm_pct(r, by, struck) / 100;
    let back = r.weapon(by).back_pct;
    if back != 100 && turn(atan2(by.x - struck.x, by.z - struck.z), struck.body).abs() > BEHIND {
        more = more * back / 100;
    }
    // never turns a blow into one that takes more than 45 percent of a life
    on_the_fallen(r, struck, (plain * more / 100).min(plain.max(r.life * 45)))
}
/// What is left of the life of one who is spared: the last point.
const SPARED: i64 = 1000;
/// Server only: takes life, wears down the part that was hit, pushes the body. Returns true if this killed.
/// Death comes only from the whole life running out, so no single place on the body is deadly by itself.
pub fn wound(r: &Rules, f: &mut Fighter, part: usize, damage: i64, d: V3) -> bool {
    if !f.alive {
        return false;
    }
    // a blow of somebody else ends a hold; `hold` puts this back after one of its own
    f.with = 0;
    if matches!(f.phase, DOWN | HOLD) {
        f.taken = (f.taken + damage).min(1_000_000);
    }
    f.health[part] = (f.health[part] - damage).max(0);
    f.life = (f.life - damage * 10).max(0);
    if f.life == 0 && f.spare {
        (f.life, f.spare) = (SPARED, false);
    }
    let k = r.mv.knock_mm_s * MM * damage / (r.weapons[0].full_damage * 100)
        * (100 + f.knock_more + f.gear.tuned.get(Stat::Knock)).max(0)
        / 100;
    let h = hyp(d.x, d.z).max(1);
    f.push(r, d.x * k / h, d.z * k / h);
    f.rest = 0;
    // a blow breaks off a wind-up, but never a strike that is already committed: that would reward the faster connection
    if matches!(f.phase, WIND | FREE | KICK_PHASE) {
        f.enter(RECOVER);
        // a flinch is not the end of the blow before
        (f.spent, f.act) = (1, 0);
        f.t = r.strike.next_after.min(r.strike.guard_after) - r.strike.flinch
    }
    if f.life == 0 {
        f.alive = false;
        return true;
    }
    false
}
