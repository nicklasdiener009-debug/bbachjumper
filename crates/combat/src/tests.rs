use crate::contact::{step, Contact, Kind, Pairs};
use crate::fight::Blow;
use crate::maths::*;
use crate::strike::{can_be_thrown, damage, knock_down, landed, wound};
use crate::*;
use ff_base::{Bad, Pos, Reader, Rng, Wire};
use ff_content::Content;
use std::path::Path;

fn rules() -> Rules {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
    Rules::new(&Content::load(&folder).unwrap()).unwrap()
}

fn between(rng: &mut Rng, low: i64, high: i64) -> i64 {
    low + rng.below((high - low + 1) as u64) as i64
}

/// A hand that tears the blade around and presses anything.
fn wild(rng: &mut Rng, old: Input) -> Input {
    if rng.below(14) != 0 {
        return old;
    }
    Input {
        yaw: between(rng, -110_000, 110_000) as i32,
        pitch: between(rng, -70_000, 110_000) as i32,
        reach: between(rng, -1, 1) as i8,
        buttons: if rng.below(4) == 0 { rng.below(8) as u8 } else { POWER },
        left: between(rng, -100, 100) as i8,
        forward: between(rng, -20, 100) as i8,
        ..old
    }
}

fn facing(f: &[Fighter], i: usize) -> i32 {
    atan2(f[1 - i].x - f[i].x, f[1 - i].z - f[i].z) as i32
}

/// Where the hand points for a place on the clock.
fn hand(side: i64) -> (i32, i32) {
    (((70_000 * sin(side)) >> 20) as i32, (30_000 + ((70_000 * cos(side)) >> 20)) as i32)
}

struct Struck {
    /// Steps from the commitment to the contact.
    after: i64,
    contact: Contact,
    fighters: [Fighter; 2],
}

/// The first one strikes once from `side`, the other guards at a place on the clock from a step on.
fn strike(side: i64, mm: i64, stab: bool, guard: Option<(i64, i64)>, then: impl Fn(&mut Input)) -> Option<Struck> {
    let r = rules();
    let mut f = [Fighter::new(&r, 0), Fighter::new(&r, 1)];
    (f[0].z, f[1].z) = (-mm * MM / 2, mm * MM / 2);
    let mut pair = Pairs::default();
    let mut commit = None;
    for n in 0..150 {
        let (yaw, pitch) = hand(side);
        let buttons = if (30..34).contains(&n) { POWER } else { 0 };
        let mut a = Input { yaw, pitch, reach: i8::from(stab), buttons, ..Input::default() };
        let mut b = Input { yaw: 10_000, pitch: 55_000, face: 180_000, ..Input::default() };
        if let Some((place, raise)) = guard {
            (b.yaw, b.pitch) = hand(place);
            b.buttons = if n >= raise { BRACE } else { 0 };
        }
        if commit.is_some() {
            then(&mut a);
        }
        let mut out = vec![];
        step(&r, &mut f, &mut pair, &[a, b], None, &Around::level(&[]), &mut out);
        if commit.is_none() && f[0].phase == SWING {
            commit = Some(n);
        }
        if let Some(c) = out.into_iter().find(|c| c.by == 0 && matches!(c.kind, Kind::Hit | Kind::Block)) {
            return Some(Struck { after: n - commit?, contact: c, fighters: f });
        }
    }
    None
}

#[test]
fn angles() {
    for (angle, wanted) in [(0, 0), (30_000, Q / 2), (90_000, Q), (180_000, 0), (270_000, -Q), (-30_000, -Q / 2)] {
        assert!((sin(angle) - wanted).abs() < 20, "{angle}: {}", sin(angle));
    }
    for a in (-179_000..179_000).step_by(1931) {
        assert!(turn(atan2(sin(a), cos(a)), a).abs() <= 2, "{a}");
        assert!((hyp(sin(a), cos(a)) - Q).abs() < 40, "{a}");
    }
}

#[test]
fn a_strike_can_be_read_in_time() {
    let mut landed = 0;
    for side in (-150..=150).step_by(15) {
        for mm in [1000, 1150, 1300] {
            for stab in [false, true] {
                if let Some(s) = strike(side * 1000, mm, stab, None, |_| ()) {
                    landed += 1;
                    assert!(s.contact.kind == Kind::Hit && s.after >= 27, "side {side} at {mm}: {} steps", s.after);
                }
            }
        }
    }
    assert!(landed > 100, "{landed}");
}

#[test]
fn a_right_guard_always_holds_and_a_wrong_one_does_not() {
    let (mut held, mut open) = (0, 0);
    for side in (-150..=150).step_by(15) {
        for off in [-36, -25, 0, 25, 36, 90, 180] {
            for stab in [false, true] {
                // a thrust needs the guard a little nearer; sides are rounded, so stay a degree inside
                let near = i64::abs(off) <= if stab { 34 } else { 36 };
                let place = turn(-side * 1000 + off * 1000, 0);
                for raise in [0, 55] {
                    let Some(s) = strike(side * 1000, 1150, stab, Some((place, raise)), |_| ()) else { continue };
                    if near {
                        assert!(s.contact.kind == Kind::Block, "side {side}, guard {off} beside it, thrust {stab}");
                        held += 1;
                    } else if off >= 90 {
                        assert!(s.contact.kind == Kind::Hit, "side {side}, guard {off} beside it, thrust {stab}");
                        open += 1;
                    }
                }
            }
        }
    }
    assert!(held > 250 && open > 100, "{held} {open}");
}

/// Whatever the hand does afterwards: the same side, nearly the same moment.
#[test]
fn a_committed_strike_cannot_change() {
    for side in [-120_000, -60_000, 0, 45_000, 90_000, 150_000] {
        let calm = strike(side, 1150, false, None, |_| ()).unwrap();
        for (yaw, pitch, buttons) in [(-100_000, -60_000, 0), (100_000, 100_000, POWER), (-100_000, 100_000, BRACE)] {
            let change = |i: &mut Input| (i.yaw, i.pitch, i.buttons) = (yaw, pitch, buttons);
            let guarded = strike(side, 1150, false, Some((turn(-side, 0), 0)), change).unwrap();
            assert!(guarded.contact.kind == Kind::Block && guarded.fighters[0].side == calm.fighters[0].side);
            if let Some(s) = strike(side, 1150, false, None, change) {
                assert!((s.after - calm.after).abs() <= 4 && s.fighters[0].side == calm.fighters[0].side, "{side}");
            }
        }
    }
}

#[test]
fn nobody_dies_from_one_blow() {
    let r = rules();
    for part in 0..7 {
        for (open, least) in [(100, 4), (r.strike.open_pct, 3)] {
            let mut f = Fighter::new(&r, 0);
            let damage = r.weapons[0].full_damage * r.part_pct[part] / 100 * open;
            let mut blows = 0;
            while f.alive {
                wound(&r, &mut f, part, damage, v(Q, 0, 0));
                blows += 1;
            }
            assert!((least..=7).contains(&blows), "{part}: {blows}");
        }
    }
}

#[test]
fn a_swinging_hand_alone_wounds_nobody() {
    let r = rules();
    let mut touches = 0;
    for seed in 0..30 {
        let mut rng = Rng::new(seed, "swinging");
        let mut duel = Fight::duel(&r);
        let mut input = [Input::default(); 2];
        for _ in 0..1500 {
            for (k, i) in input.iter_mut().enumerate() {
                *i = Input { face: facing(&duel.fighters, k), seen: u32::MAX, ..wild(&mut rng, *i) };
                i.buttons &= !POWER;
            }
            touches += duel.step(&r, &Around::level(&[]), &input).len();
        }
        assert_eq!(duel.fighters.iter().map(|f| f.life).collect::<Vec<_>>(), [r.life * 1000; 2]);
    }
    assert!(touches > 100, "{touches}");
}

/// A guard needs a moment to come up, and it can't jump to another side by letting go in between.
#[test]
fn tapping_the_guard_gains_nothing() {
    let r = rules();
    let guard = |place: i64, buttons: u8| {
        let (yaw, pitch) = hand(place);
        Input { yaw, pitch, buttons, ..Input::default() }
    };
    let away = Input { face: 180_000, ..Input::default() };
    for on in 1..4 {
        let mut f = [Fighter::new(&r, 0), Fighter::new(&r, 1)];
        let mut pair = Pairs::default();
        for n in 0..120 {
            let buttons = if n % (on + 1) < on { BRACE } else { 0 };
            step(&r, &mut f, &mut pair, &[guard(0, buttons), away], None, &Around::level(&[]), &mut vec![]);
            assert!(on >= r.guard.up || !covers(&r, &f[0], 0, false), "up after {on} steps");
        }
    }
    // from the left to the right: held, or let go for one step
    let time = |between: u8| {
        let mut f = [Fighter::new(&r, 0), Fighter::new(&r, 1)];
        let mut pair = Pairs::default();
        for n in 0..200 {
            let place = if n < 40 { 90_000 } else { -90_000 };
            let buttons = if n == 40 { between } else { BRACE };
            step(&r, &mut f, &mut pair, &[guard(place, buttons), away], None, &Around::level(&[]), &mut vec![]);
            if n >= 40 && covers(&r, &f[0], 90_000, false) {
                return n;
            }
        }
        200
    };
    let held = time(BRACE);
    assert!(held < 100 && time(0) >= held, "{held} {}", time(0));
    assert!(time(POWER) >= held, "{held}, and {} with a feint in between", time(POWER));
}

/// Strike pressed with the guard up, just before the blow lands, is a parry. Too early leaves the guard open.
#[test]
fn a_beat_in_time_parries_and_too_early_opens() {
    let r = rules();
    let fight = |before: Option<u32>, late: u32| {
        meeting(&r, 1150, [0, late], |n, landing| {
            let pressed = before.is_some_and(|b| (landing - b..landing - b + 3).contains(&n));
            BRACE | if pressed { POWER } else { 0 }
        })
    };
    for late in [0, 6, 14] {
        assert_eq!(fight(None, late).1, Some(What::Block));
        for before in 1..r.guard.beat as u32 - 1 {
            assert_eq!(fight(Some(before), late).1, Some(What::Parry), "{before} steps before, {late} late");
        }
        for before in [r.guard.beat as u32 + 3, r.guard.beat as u32 + 10] {
            assert_eq!(fight(Some(before), late).1, Some(What::Wound), "{before} steps before, {late} late");
        }
    }
    let (duel, _) = fight(Some(2), 0);
    assert!(duel.fighters[1].stamina > duel.fighters[0].stamina);
}

/// The first one strikes from above, the other holds a guard there and presses what `buttons` says: it gets the step
/// and the step in which the blow lands on that player's own screen. Ends with the first result.
fn meeting(r: &Rules, mm: i64, late: [u32; 2], buttons: impl Fn(u32, u32) -> u8) -> (Fight, Option<What>) {
    let mut duel = Fight::duel(r);
    (duel.fighters[0].z, duel.fighters[1].z) = (-mm * MM / 2, mm * MM / 2);
    // when the blades meet is the same every time, so a first run tells it
    let landing = strike(0, mm, false, Some((0, 0)), |_| ()).unwrap().after as u32 + COMMIT + late[1];
    let (yaw, pitch) = hand(0);
    for n in 0..160u32 {
        let power = if (30..34).contains(&n) { POWER } else { 0 };
        let seen = late.map(|late| (n + 1).saturating_sub(late));
        let a = Input { yaw, pitch, buttons: power, seen: seen[0], ..Input::default() };
        // without a guard the sword hangs aside, as in `strike`
        let wish = buttons(n, landing);
        let (yaw, pitch) = if wish & BRACE != 0 { (yaw, pitch) } else { (10_000, 55_000) };
        let b = Input { yaw, pitch, buttons: wish, face: 180_000, seen: seen[1], ..Input::default() };
        let result = |e: &Event| matches!(e.what, What::Wound | What::Block | What::Parry | What::Missed);
        if let Some(e) = duel.step(r, &Around::level(&[]), &[a, b]).into_iter().find(result) {
            return (duel, Some(e.what));
        }
    }
    (duel, None)
}

/// The step in which the strike of `strike` and `meeting` is committed.
const COMMIT: u32 = 45;

/// On which side of the second blade the first one lies, if both really cross.
fn side(r: &Rules, f: &[Fighter]) -> Option<bool> {
    let (a, b) = (f[0].pose(r), f[1].pose(r));
    let (s, t, p, q) = closest(a.hand, a.tip, b.hand, b.tip);
    let inside = 2000..63_000;
    if !inside.contains(&s) || !inside.contains(&t) {
        return None;
    }
    let (x, y) = ((a.tip - a.hand).unit(), (b.tip - b.hand).unit());
    let n = v((x.y * y.z - x.z * y.y) >> 20, (x.z * y.x - x.x * y.z) >> 20, (x.x * y.y - x.y * y.x) >> 20);
    (n.length() >= Q / 6).then(|| (p - q).dot(n) > 0)
}

#[test]
fn blades_and_bodies_are_solid() {
    let mut r = rules();
    // far wilder than the game allows
    r.weapons[0].accel *= 3;
    r.weapons[0].top_speed = 1200;
    let (mut in_body, mut in_blade, mut clashes, mut hits) = (0, 0, 0, 0);
    for seed in 0..60 {
        let mut rng = Rng::new(seed, "solid");
        let mut f = [Fighter::new(&r, 0), Fighter::new(&r, 1)];
        let (mut pair, mut input, mut last) = (Pairs::default(), [Input::default(); 2], None);
        for n in 0..1800 {
            for (k, i) in input.iter_mut().enumerate() {
                *i = Input { face: facing(&f, k), ..wild(&mut rng, *i) };
                f[k].stamina = 100_000;
            }
            let mut out = vec![];
            step(&r, &mut f, &mut pair, &input, None, &Around::level(&[]), &mut out);
            clashes += out.iter().filter(|c| c.kind == Kind::Clash).count();
            hits += out.iter().filter(|c| c.kind == Kind::Hit).count();
            let pose = [f[0].pose(&r), f[1].pose(&r)];
            let (_, _, x, y) = closest(pose[0].hand, pose[0].tip, pose[1].hand, pose[1].tip);
            let gap = (x - y).length();
            in_blade = in_blade.max(r.contact.blade_gap * MM - gap);
            // changing side without coming apart first would be passing through
            if gap < 60 * MM {
                let now = side(&r, &f);
                assert!(last.is_none() || now.is_none() || last == now, "fight {seed} step {n}: blades passed through");
                last = now;
            } else {
                last = None;
            }
            for by in 0..2 {
                for part in 0..7 {
                    let (from, to, radius) = f[1 - by].part(&r, part);
                    let (_, _, x, y) = closest(pose[by].hand, pose[by].tip, from, to);
                    in_body = in_body.max((radius - r.contact.bite) * MM - (x - y).length());
                }
            }
        }
    }
    assert!(clashes > 250 && hits > 250, "{clashes} {hits}");
    assert!(in_blade < 25 * MM && in_body < 45 * MM, "{in_blade} {in_body}");
}

/// The bounds hold for any input, and the numbers never run away.
#[test]
fn any_input_is_harmless() {
    let r = rules();
    for seed in 0..12 {
        let mut rng = Rng::new(seed, "hostile");
        let mut duel = Fight::duel(&r);
        for _ in 0..2000 {
            let before = duel.fighters.clone();
            let input = [0, 1].map(|_| {
                let mut any = || rng.next_u64();
                Input {
                    seen: any() as u32,
                    yaw: any() as i32,
                    pitch: any() as i32,
                    face: any() as i32,
                    reach: any() as i8,
                    buttons: any() as u8,
                    left: any() as i8,
                    forward: any() as i8,
                }
            });
            duel.step(&r, &Around::level(&[]), &input);
            for (a, b) in before.iter().zip(&duel.fighters) {
                assert!(hyp(b.x - a.x, b.z - a.z) <= r.mv.most_per_step * MM + 2);
                // the arms' limits, and what a blade can turn further in a quarter of a step
                assert!(b.yaw.abs() <= 123_000 && (-83_000..=123_000).contains(&b.pitch), "{} {}", b.yaw, b.pitch);
                assert!(turn(b.body, a.body).abs() <= 4_100);
                assert!(
                    (0..=100_000).contains(&b.stamina) && b.life <= a.life && (FREE..=KICK_PHASE).contains(&b.phase)
                );
                assert!(b.lift.abs() <= 300 * MM && b.reach.abs() <= 300 * MM);
            }
        }
    }
}

/// Two hands that strike and guard by a plan drawn from `seed`; each sees the other `late` steps late.
fn exchange(seed: u64, late: [u32; 2]) -> (Fight, Vec<Event>) {
    let r = rules();
    let mut rng = Rng::new(seed, "exchange");
    let mut duel = Fight::duel(&r);
    let mut plan = [(0, 0, false); 2];
    let mut events = vec![];
    for n in 0..60 * 40 {
        let mut input = [Input::default(); 2];
        for (k, i) in input.iter_mut().enumerate() {
            if n >= plan[k].0 {
                plan[k] = (n + between(&mut rng, 25, 60), between(&mut rng, -150, 150) * 1000, rng.below(3) == 0);
            }
            let (until, place, guards) = plan[k];
            (i.yaw, i.pitch) = hand(place);
            i.buttons = if guards {
                BRACE
            } else if until - n > 22 {
                POWER
            } else {
                0
            };
            let f = &duel.fighters;
            i.face = facing(f, k);
            i.forward = if hyp(f[0].x - f[1].x, f[0].z - f[1].z) > 1200 * MM { 80 } else { 0 };
            i.seen = (duel.step + 1).saturating_sub(late[k]);
        }
        events.extend(duel.step(&r, &Around::level(&[]), &input));
    }
    (duel, events)
}

#[test]
fn same_start_same_fight() {
    let (a, seen) = exchange(3, [2, 9]);
    let (b, again) = exchange(3, [2, 9]);
    assert!(a.fighters == b.fighters && seen == again);
    assert!(exchange(4, [2, 9]).1 != seen);
    // The same on every computer. A changed rule or number changes this line, and nothing else may.
    let sum = seen.iter().fold(0u64, |sum, e| {
        [e.what as i64, i64::from(e.step), e.place.x, e.place.y, e.place.z, e.damage]
            .iter()
            .fold(sum, |sum, n| sum.wrapping_mul(1_000_003).wrapping_add(*n as u64))
    });
    assert_eq!((seen.len(), sum), (16, 9_849_863_693_955_704_996));
}

/// A guard counts when it is up on the defender's own screen, also when the server heard of it late.
#[test]
fn a_late_guard_counts() {
    let r = rules();
    let cap = r.net.wait_cap_steps as u32;
    for late in 0..cap {
        let up =
            |before: u32| meeting(&r, 1150, [0, late], |n, landing| if n + before >= landing { BRACE } else { 0 }).1;
        assert_eq!(up(8), Some(What::Block), "{late} steps late");
        let body = strike(0, 1150, false, None, |_| ()).unwrap().after as u32 + COMMIT + late;
        let too_late = meeting(&r, 1150, [0, late], |n, _| if n > body { BRACE } else { 0 }).1;
        assert_eq!(too_late, Some(What::Wound), "{late} steps late: raised when it had landed");
    }
    let never = meeting(&r, 1150, [0, cap + 20], |n, landing| if n + 8 >= landing { BRACE } else { 0 }).1;
    assert_ne!(never, Some(What::Block), "nobody waits for ever");
}

/// Claiming to have seen less than usual, to parry a blow that has landed already.
#[test]
fn a_frozen_screen_gains_little() {
    let r = rules();
    for freeze in 1..30 {
        let mut duel = Fight::duel(&r);
        (duel.fighters[0].z, duel.fighters[1].z) = (-575 * MM, 575 * MM);
        let (yaw, pitch) = hand(0);
        let contact = strike(0, 1150, false, None, |_| ()).unwrap().after as u32 + COMMIT;
        let after = contact + r.net.jitter_steps as u32 + 1;
        let mut found = None;
        for n in 0..160 {
            let buttons = if (30..34).contains(&n) { POWER } else { 0 };
            let a = Input { yaw, pitch, buttons, seen: n + 1, ..Input::default() };
            let frozen = (contact..contact + freeze + 10).contains(&n);
            let seen = if frozen { contact } else { n + 1 };
            let b = Input { yaw: 10_000, pitch: 55_000, face: 180_000, seen, ..Input::default() };
            let b = if n >= after { Input { yaw, pitch, buttons: BRACE, ..b } } else { b };
            found = found.or(duel
                .step(&r, &Around::level(&[]), &[a, b])
                .into_iter()
                .map(|e| e.what)
                .find(|w| *w != What::Clash));
        }
        assert_eq!(found, Some(What::Wound), "frozen for {freeze}");
    }
}

/// Walking back after the blow has landed is too late, for a slow connection too. Only who has the faster one gets a
/// share of the extra time to step out, because the slower one has that time by itself. Later is too late for them too.
#[test]
fn nobody_walks_away_from_a_blow_that_landed() {
    let r = rules();
    let share = (14 * r.net.share_pct / 100) as u32;
    let cases = [
        ([0, 0], 0, What::Wound),
        ([14, 14], 0, What::Wound),
        ([0, 14], 0, What::Wound),
        ([14, 0], 0, What::Missed),
        ([14, 0], share, What::Wound),
    ];
    for (late, after, wanted) in cases {
        let mut duel = Fight::duel(&r);
        (duel.fighters[0].z, duel.fighters[1].z) = (-500 * MM, 500 * MM);
        let (yaw, pitch) = hand(0);
        let landing = strike(0, 1000, false, None, |_| ()).unwrap().after as u32 + COMMIT + late[1];
        let mut found = None;
        for n in 0..160u32 {
            let buttons = if (30..34).contains(&n) { POWER } else { 0 };
            let seen = late.map(|late| (n + 1).saturating_sub(late));
            let a = Input { yaw, pitch, buttons, seen: seen[0], ..Input::default() };
            let gone = n > landing + after;
            let (forward, buttons) = if gone { (-100, DODGE) } else { (0, 0) };
            let still = Input { yaw: 10_000, pitch: 55_000, face: 180_000, ..Input::default() };
            let b = Input { forward, buttons, seen: seen[1], ..still };
            found = found.or(duel
                .step(&r, &Around::level(&[]), &[a, b])
                .into_iter()
                .map(|e| e.what)
                .find(|w| *w != What::Clash));
        }
        assert_eq!(found, Some(wanted), "{late:?}, {after} steps after it landed");
    }
}

/// What a blow leads to starts for both at the same step, whichever of the two has the slow connection.
#[test]
fn both_wait_equally() {
    let r = rules();
    let mut found = vec![];
    for late in [[0, 0], [0, 10], [10, 0], [10, 10]] {
        let mut duel = Fight::duel(&r);
        (duel.fighters[0].z, duel.fighters[1].z) = (-575 * MM, 575 * MM);
        duel.fighters.iter_mut().for_each(|f| f.stamina = 11_000);
        let (yaw, pitch) = hand(0);
        let (mut back, mut spent) = (None, None);
        for n in 0..140u32 {
            let buttons = if (30..34).contains(&n) { POWER } else { 0 };
            let seen = late.map(|late| (n + 1).saturating_sub(late));
            let a = Input { yaw, pitch, buttons, seen: seen[0], ..Input::default() };
            let b = Input { yaw, pitch, buttons: BRACE, face: 180_000, seen: seen[1], ..Input::default() };
            duel.step(&r, &Around::level(&[]), &[a, b]);
            back = back.or((duel.fighters[0].phase == RECOVER).then_some(n));
            spent = spent.or((duel.fighters[1].phase == OPEN).then_some(n));
        }
        assert!(back.is_some() && back == spent, "{late:?}: {back:?} {spent:?}");
        found.push(back.unwrap());
    }
    assert_eq!([found[1], found[2], found[3]], [found[0] + 10; 3], "the longer of the two delays");
}

/// Two deadly blows that land in the same step kill both, whatever the connections.
#[test]
fn both_can_fall() {
    let r = rules();
    for late in [[0, 0], [0, 12], [12, 0]] {
        let mut duel = Fight::duel(&r);
        (duel.fighters[0].z, duel.fighters[1].z) = (-500 * MM, 500 * MM);
        duel.fighters.iter_mut().for_each(|f| f.life = 1000);
        // both from above left as each sees it: the blades pass each other
        let (yaw, pitch) = hand(60_000);
        for n in 0..160u32 {
            let buttons = if (30..34).contains(&n) { POWER } else { 0 };
            let input = [0, 1].map(|k| {
                let seen = (n + 1).saturating_sub(late[k]);
                Input { yaw, pitch, buttons, face: 180_000 * k as i32, seen, ..Input::default() }
            });
            duel.step(&r, &Around::level(&[]), &input);
        }
        assert_eq!(duel.fighters.iter().map(|f| f.alive).collect::<Vec<_>>(), [false; 2], "{late:?}");
    }
}

/// A blade that is pressed against a body all the time moves nobody faster than the limit.
#[test]
fn nobody_can_be_thrown() {
    let r = rules();
    for seed in 0..60 {
        let mut rng = Rng::new(seed, "pushing");
        let mut duel = Fight::duel(&r);
        let poses = [0, 1].map(|_| wild(&mut rng, Input::default()));
        let every = between(&mut rng, 2, 40) as u32;
        let hold = [0, 1].map(|_| Input {
            yaw: between(&mut rng, -110_000, 110_000) as i32,
            pitch: between(&mut rng, -70_000, 110_000) as i32,
            buttons: rng.below(8) as u8,
            ..poses[0]
        });
        for n in 0..900u32 {
            let before = duel.fighters.clone();
            let i = hold[(n / every % 2) as usize];
            let a = Input { face: facing(&before, 0), forward: 100, seen: n + 1, ..i };
            let b = Input { face: facing(&before, 1), yaw: 30_000, seen: n + 1, ..Input::default() };
            duel.step(&r, &Around::level(&[]), &[a, b]);
            for (a, b) in before.iter().zip(&duel.fighters) {
                assert!(hyp(b.x - a.x, b.z - a.z) <= r.mv.most_per_step * MM + 2);
                assert!(hyp(b.kx, b.kz) <= r.mv.knock_top * MM + 2);
            }
        }
    }
}

#[test]
fn a_fighter_survives_the_wire() {
    let (duel, _) = exchange(5, [3, 3]);
    for f in duel.fighters.clone() {
        let bytes = f.to_bytes();
        assert_eq!(Fighter::from_bytes(&bytes), Ok(f));
        for n in 0..bytes.len() {
            assert!(Fighter::from_bytes(&bytes[..n]).is_err());
        }
    }
    let broken = Fighter { x: i64::MAX, ..duel.fighters[0] };
    assert_eq!(Fighter::from_bytes(&broken.to_bytes()), Err(Bad::Value));
    let broken = Fighter { phase: 9, ..duel.fighters[0] };
    assert_eq!(Fighter::from_bytes(&broken.to_bytes()), Err(Bad::Value));
}

/// What a client may claim to have seen: the truth, or a lie that never changes.
const CLAIMS: [fn(u32) -> u32; 5] = [|n| n, |_| 0, |n| if n < 4 { n } else { n - 4 }, |n| n.saturating_sub(2), |_| 1];

/// No lie about the own screen makes a guard count that was raised after the blow had landed.
#[test]
fn no_claim_guards_after_the_blow() {
    let r = rules();
    let contact = strike(0, 1150, false, None, |_| ()).unwrap().after as u32 + COMMIT;
    for (k, claim) in CLAIMS.iter().enumerate() {
        for after in 1..26 {
            let mut duel = Fight::duel(&r);
            (duel.fighters[0].z, duel.fighters[1].z) = (-575 * MM, 575 * MM);
            let mut found = None;
            for n in 0..160u32 {
                let (yaw, pitch) = hand(0);
                let buttons = if (30..34).contains(&n) { POWER } else { 0 };
                let a = Input { yaw, pitch, buttons, seen: n + 1, ..Input::default() };
                let b = Input { yaw: 10_000, pitch: 55_000, face: 180_000, seen: claim(n + 1), ..Input::default() };
                let b = if n >= contact + after { Input { yaw, pitch, buttons: BRACE, ..b } } else { b };
                found = found.or(duel
                    .step(&r, &Around::level(&[]), &[a, b])
                    .into_iter()
                    .map(|e| e.what)
                    .find(|w| *w != What::Clash));
            }
            assert_eq!(found, Some(What::Wound), "claim {k}, guard {after} steps after");
        }
    }
}

/// Who fell first strikes nobody down afterwards, whatever they claim to have seen.
#[test]
fn the_dead_strike_nobody() {
    let r = rules();
    for (k, claim) in CLAIMS.iter().enumerate() {
        for later in 1..26 {
            let mut duel = Fight::duel(&r);
            (duel.fighters[0].z, duel.fighters[1].z) = (-500 * MM, 500 * MM);
            duel.fighters.iter_mut().for_each(|f| f.life = 1000);
            let (yaw, pitch) = hand(60_000);
            for n in 0..200u32 {
                let press = |from: u32| if (from..from + 4).contains(&n) { POWER } else { 0 };
                let a = Input { yaw, pitch, buttons: press(30), seen: n + 1, ..Input::default() };
                let b = Input { buttons: press(30 + later), face: 180_000, seen: claim(n + 1), ..a };
                duel.step(&r, &Around::level(&[]), &[a, b]);
            }
            assert_eq!(
                duel.fighters.iter().map(|f| f.alive).collect::<Vec<_>>(),
                [true, false],
                "claim {k}, {later} steps later"
            );
        }
    }
}

/// A blow that a guard stopped ends as a block or as a wound, also when the guard is lowered at once.
#[test]
fn a_stopped_blow_never_vanishes() {
    let r = rules();
    for side in (-150..=150).step_by(15) {
        for mm in [1000, 1100, 1200] {
            for (slow, late) in [(0u32, 0u32), (6, 0), (15, 0), (0, 2), (0, 6), (0, 15)] {
                let mut duel = Fight::duel(&r);
                (duel.fighters[0].z, duel.fighters[1].z) = (-mm * MM / 2, mm * MM / 2);
                let (mut found, mut lower) = (None, false);
                for n in 0..170u32 {
                    let (yaw, pitch) = hand(side * 1000);
                    let buttons = if (30..34).contains(&n) { POWER } else { 0 };
                    let a = Input { yaw, pitch, buttons, seen: (n + 1).saturating_sub(slow), ..Input::default() };
                    let (yaw, pitch) = hand(-side * 1000);
                    let buttons = if lower { 0 } else { BRACE };
                    let seen = (n + 1).saturating_sub(late);
                    let b = Input { yaw, pitch, buttons, face: 180_000, seen, ..Input::default() };
                    let events = duel.step(&r, &Around::level(&[]), &[a, b]);
                    lower |= duel.fighters[0].caught > 0;
                    found = found.or(events.into_iter().map(|e| e.what).find(|w| *w != What::Clash));
                }
                let wanted = if late == 0 { What::Block } else { What::Wound };
                assert_eq!(found, Some(wanted), "side {side} at {mm}, {slow} and {late} late");
            }
        }
    }
}

/// Own steps back count as the defender saw them: a slow connection doesn't take them away.
#[test]
fn a_step_back_in_time_is_a_miss() {
    let r = rules();
    let contact = strike(0, 1150, false, None, |_| ()).unwrap().after as u32 + COMMIT;
    for late in [0u32, 14] {
        let mut duel = Fight::duel(&r);
        (duel.fighters[0].z, duel.fighters[1].z) = (-575 * MM, 575 * MM);
        let (yaw, pitch) = hand(0);
        let mut found = None;
        for n in 0..160u32 {
            let buttons = if (30..34).contains(&n) { POWER } else { 0 };
            let a = Input { yaw, pitch, buttons, seen: n + 1, ..Input::default() };
            let (forward, buttons) = if n + 14 > contact + late { (-100, DODGE) } else { (0, 0) };
            let seen = (n + 1).saturating_sub(late);
            let b = Input { yaw: 10_000, pitch: 55_000, face: 180_000, forward, buttons, seen, ..Input::default() };
            found = found.or(duel
                .step(&r, &Around::level(&[]), &[a, b])
                .into_iter()
                .map(|e| e.what)
                .find(|w| !matches!(w, What::Clash | What::Slap)));
        }
        assert!(matches!(found, None | Some(What::Missed)), "{late} late: {found:?}");
    }
}

/// Pressing for a parry all the time leaves the guard open most of the time, also when it is let go in between.
#[test]
fn mashing_the_parry_does_not_pay() {
    let r = rules();
    for every in 4..40 {
        for up in 3..every {
            let mut f = [Fighter::new(&r, 0), Fighter::new(&r, 1)];
            let mut pair = Pairs::default();
            let (yaw, pitch) = hand(0);
            let mut ready = 0;
            for n in 0..600 {
                let buttons = match n % every {
                    k if k + 1 == up => BRACE | POWER,
                    k if k < up => BRACE,
                    _ => 0,
                };
                let a = Input { yaw, pitch, buttons, ..Input::default() };
                step(
                    &r,
                    &mut f,
                    &mut pair,
                    &[a, Input { face: 180_000, ..Input::default() }],
                    None,
                    &Around::level(&[]),
                    &mut vec![],
                );
                ready += i32::from(covers(&r, &f[0], 0, false) && f[0].beat > 0);
            }
            assert!(ready <= 600 * 3 / 10, "every {every}, up {up}: {ready} of 600");
        }
    }
}

/// A new side means the whole wind-up again, or at least no shorter one.
#[test]
fn a_new_side_never_shortens_the_wind_up() {
    let r = rules();
    for change in 1..14 {
        let mut f = [Fighter::new(&r, 0), Fighter::new(&r, 1)];
        let mut pair = Pairs::default();
        let mut steps = 0;
        for n in 0..60 {
            let (yaw, pitch) = hand(if n < change { 90_000 } else { -90_000 });
            let buttons = if n <= change { POWER } else { 0 };
            let a = Input { yaw, pitch, buttons, ..Input::default() };
            step(
                &r,
                &mut f,
                &mut pair,
                &[a, Input { face: 180_000, ..Input::default() }],
                None,
                &Around::level(&[]),
                &mut vec![],
            );
            steps += i64::from(f[0].phase == WIND);
        }
        assert!(steps >= r.strike.wind, "changed at {change}: {steps}");
    }
}

/// Nearly every strike at somebody who just stands there within reach hits.
#[test]
fn a_close_strike_counts() {
    let r = rules();
    for stab in [false, true] {
        let (mut all, mut hits) = (0, 0);
        for side in (-150..=150).step_by(15) {
            for mm in (700..=1100).step_by(50) {
                all += 1;
                let mut f = [Fighter::new(&r, 0), Fighter::new(&r, 1)];
                (f[0].z, f[1].z) = (-mm * MM / 2, mm * MM / 2);
                let mut pair = Pairs::default();
                let mut hit = false;
                for n in 0..120 {
                    let (yaw, pitch) = hand(side * 1000);
                    let buttons = if (30..34).contains(&n) { POWER } else { 0 };
                    let a =
                        Input { yaw, pitch, buttons, reach: i8::from(stab), face: facing(&f, 0), ..Input::default() };
                    let b = Input { yaw: 10_000, pitch: 55_000, face: facing(&f, 1), ..Input::default() };
                    let mut out = vec![];
                    step(&r, &mut f, &mut pair, &[a, b], None, &Around::level(&[]), &mut out);
                    hit |= out.iter().any(|c| c.kind == Kind::Hit);
                }
                hits += i32::from(hit);
            }
        }
        assert!(hits * 100 >= all * 95, "thrust {stab}: {hits} of {all}");
    }
}

/// Neither place in the list is always first, breath runs out, and a delay is measured anew.
#[test]
fn small_rules_that_keep_it_fair() {
    let r = rules();
    let mut duel = Fight::duel(&r);
    let mut first = [false; 2];
    for n in 0..5600u32 {
        // 10 steps late for the first minute, 3 afterwards, 12 at the end
        let late = match n {
            0..1700 => 10,
            1700..1900 => 3,
            _ => 12,
        };
        let i = Input { seen: (n + 1).saturating_sub(late), ..Input::default() };
        duel.step(&r, &Around::level(&[]), &[i, Input { face: 180_000, ..i }]);
        first[duel.pairs.first] = true;
        match n {
            1000 => assert_eq!(duel.delay(&r, 0), 10),
            2000 | 3000 => assert_eq!(duel.delay(&r, 0), 3),
            5500 => assert_eq!(duel.delay(&r, 0), 3 + r.net.jitter_steps + 1, "it rises slowly"),
            _ => (),
        }
    }
    assert_eq!(first, [true; 2]);
    let tired = Fighter { guard: 20, guard_side: 0, stamina: 0, ..duel.fighters[0] };
    assert!(!covers(&r, &tired, 0, false) && covers(&r, &Fighter { stamina: 1, ..tired }, 0, false));
}

/// Whatever the players do, the state can be sent and read again. One of them turns on the spot for minutes.
#[test]
fn play_never_leaves_the_ranges() {
    let r = rules();
    let mut rng = Rng::new(8, "ranges");
    let mut duel = Fight::duel(&r);
    let mut a = Input::default();
    for n in 0..9000u32 {
        a = wild(&mut rng, a);
        let spin = turn(duel.fighters[1].body + 90_000, 0) as i32;
        duel.step(
            &r,
            &Around::level(&[]),
            &[Input { face: facing(&duel.fighters, 0), ..a }, Input { face: spin, ..Input::default() }],
        );
        for f in &mut duel.fighters {
            assert_eq!(Fighter::from_bytes(&f.to_bytes()), Ok(*f), "step {n}");
            f.life = r.life * 1000;
        }
    }
}

/// Any fighter that can be read plays on without a fault, and can strike again before long.
#[test]
fn a_strange_fighter_does_no_harm() {
    let r = rules();
    let ranges = crate::fighter::ranges();
    for seed in 0..1500 {
        let mut rng = Rng::new(seed, "strange");
        let mut strange = |calm: Fighter| {
            // some numbers anywhere in their range or at its end, the others as they were
            let (bytes, share) = (calm.to_bytes(), 1 + rng.below(20));
            let mut reader = ff_base::Reader::new(&bytes);
            let mut out = vec![];
            for (low, high) in &ranges {
                let old = i64::get(&mut reader).unwrap();
                let n = match rng.below(share * 4) {
                    0 => *low,
                    1 => *high,
                    2 | 3 => between(&mut rng, *low, *high),
                    _ => old,
                };
                n.put(&mut out);
            }
            [false, false, false, true, false].iter().for_each(|flag| flag.put(&mut out));
            Fighter::from_bytes(&out).unwrap()
        };
        let mut duel = Fight::duel(&r);
        duel.fighters = duel.fighters.iter().map(|f| strange(*f)).collect();
        duel.fighters[1].bare = seed % 3 == 0;
        let mut struck = false;
        for n in 0..400u32 {
            let i = Input { buttons: if n > 250 { POWER } else { 0 }, seen: n + 1, ..Input::default() };
            duel.step(
                &r,
                &Around::level(&[]),
                &[i, Input { face: facing(&duel.fighters, 1), seen: n + 1, ..Input::default() }],
            );
            struck |= duel.fighters[0].phase == WIND;
        }
        assert!(struck || !duel.fighters[0].alive, "{seed}: {:?}", duel.fighters[0]);
    }
}

/// A strike too far away to hit anybody wounds nobody but by the arms, also when it met a guard that was lowered.
#[test]
fn a_blade_out_of_reach_wounds_nobody() {
    let r = rules();
    let mut met = 0;
    for side in (-150..=150).step_by(30) {
        for mm in (1300..=1900).step_by(100) {
            if strike(side * 1000, mm, false, None, |_| ()).is_some() {
                continue;
            }
            for late in [2u32, 6, 15] {
                let mut duel = Fight::duel(&r);
                (duel.fighters[0].z, duel.fighters[1].z) = (-mm * MM / 2, mm * MM / 2);
                let mut lower = false;
                for n in 0..170u32 {
                    let (yaw, pitch) = hand(side * 1000);
                    let buttons = if (30..34).contains(&n) { POWER } else { 0 };
                    let a = Input { yaw, pitch, buttons, seen: n + 1, ..Input::default() };
                    let (yaw, pitch) = hand(-side * 1000);
                    let (buttons, seen) = (if lower { 0 } else { BRACE }, (n + 1).saturating_sub(late));
                    let b = Input { yaw, pitch, buttons, face: 180_000, seen, ..Input::default() };
                    let events = duel.step(&r, &Around::level(&[]), &[a, b]);
                    lower |= duel.fighters[0].caught > 0;
                    // a guard holds the arms further out than they hang: those it may reach
                    let arms = [Some(3), Some(4)];
                    let wrong = events.iter().find(|e| e.what == What::Wound && !arms.contains(&e.part));
                    assert_eq!(wrong, None, "side {side} at {mm}, {late} late");
                }
                met += usize::from(lower);
            }
        }
    }
    assert!(met > 30, "{met}");
}

/// Who parried can answer at once when the result is there, also if the other one dropped a faked delay.
#[test]
fn nothing_stays_locked_after_the_result() {
    let r = rules();
    let (yaw, pitch) = hand(0);
    let landing = strike(0, 1150, false, Some((0, 0)), |_| ()).unwrap().after as u32 + COMMIT;
    let mut duel = Fight::duel(&r);
    (duel.fighters[0].z, duel.fighters[1].z) = (-575 * MM, 575 * MM);
    for n in 0..160u32 {
        let power = if (30..34).contains(&n) { POWER } else { 0 };
        let seen = if n > landing + 1 { n + 1 } else { (n + 1).saturating_sub(18) };
        let a = Input { yaw, pitch, buttons: power, seen, ..Input::default() };
        let beat = if (landing - 2..landing + 1).contains(&n) { POWER } else { 0 };
        let b = Input { yaw, pitch, buttons: BRACE | beat, face: 180_000, seen: n + 1, ..Input::default() };
        if duel.step(&r, &Around::level(&[]), &[a, b]).iter().any(|e| e.what == What::Parry) {
            assert_eq!(duel.fighters[1].locked, 0);
            return;
        }
    }
    panic!("no parry");
}

/// How many steps before contact a guard must be raised at the latest to hold, for a defender who
/// was honestly `slow` steps behind for more than a minute and then says `lie` steps when a strike comes.
fn latest_guard(r: &Rules, contact: u32, slow: u32, lie: u32, rival: u32) -> i32 {
    let warm = 2 * 1800 + 200u32;
    let holds = |before: i32| {
        let mut duel = Fight::duel(r);
        let mut found = None;
        for n in 0..warm + 160 {
            if n == warm {
                (duel.fighters[0].z, duel.fighters[1].z) = (-575 * MM, 575 * MM);
            } else if n < warm {
                (duel.fighters[0].z, duel.fighters[1].z) = (-3000 * MM, 3000 * MM);
            }
            let (yaw, pitch) = hand(0);
            let k = n.saturating_sub(warm);
            let buttons = if (30..34).contains(&k) { POWER } else { 0 };
            let behind = if n > warm + 20 { lie } else { slow };
            let a = Input { yaw, pitch, buttons, seen: (n + 1).saturating_sub(rival), ..Input::default() };
            let b = Input {
                yaw: 10_000,
                pitch: 55_000,
                face: 180_000,
                seen: (n + 1).saturating_sub(behind),
                ..Input::default()
            };
            let b = if n >= warm && k as i32 + before >= contact as i32 {
                Input { yaw, pitch, buttons: BRACE, ..b }
            } else {
                b
            };
            found = found.or(duel
                .step(r, &Around::level(&[]), &[a, b])
                .into_iter()
                .map(|e| e.what)
                .find(|w| *w != What::Clash));
        }
        found == Some(What::Block)
    };
    (-20..40).find(|b| holds(*b)).expect("an early guard holds")
}

/// The cheat is to be slow only while the other one strikes, so that the other one never gets a share.
/// It may gain no more than what is allowed for a wobbling line.
#[test]
fn a_delay_that_changes_with_the_fight_gains_nothing() {
    let r = rules();
    let contact = strike(0, 1150, false, None, |_| ()).unwrap().after as u32 + COMMIT;
    let latest = |slow, lie, rival| latest_guard(&r, contact, slow, lie, rival);
    for slow in [0, 3, 8] {
        let honest = latest(slow, slow, 3);
        for more in [1, 3, 9, 60] {
            let gain = honest - latest(slow, slow + more, 3);
            assert!(i64::from(gain) <= r.net.jitter_steps, "usual {slow}, says {more} more, gains {gain} steps");
        }
    }
    // Who claims it all the time does get the time, and gives half of it to the other one.
    assert!(latest(3, 3, 12) <= latest(3, 3, 3) - 4);
}

/// One who has a team and a place: metres to the left of the middle and in front of it, and where they look.
fn stands(r: &Rules, team: i64, left_mm: i64, front_mm: i64, face: i64) -> Fighter {
    Fighter { team, x: left_mm * MM, z: front_mm * MM, body: face, ..Fighter::new(r, 0) }
}

/// Everybody goes for the nearest enemy with strikes and guards drawn by chance.
struct Crowd {
    rng: Rng,
    plans: Vec<(u32, i64, bool)>,
}
impl Crowd {
    fn new(seed: u64) -> Self {
        Self { rng: Rng::new(seed, "crowd"), plans: vec![] }
    }
    fn input(&mut self, f: &[Fighter], step: u32) -> Vec<Input> {
        self.plans.resize(f.len(), (0, 0, false));
        let far = |i: usize, k: usize| hyp(f[k].x - f[i].x, f[k].z - f[i].z);
        (0..f.len())
            .map(|i| {
                let rng = &mut self.rng;
                if step >= self.plans[i].0 {
                    let until = step + between(rng, 25, 60) as u32;
                    self.plans[i] = (until, between(rng, -150, 150) * 1000, rng.below(3) == 0);
                }
                let (until, place, guards) = self.plans[i];
                let (yaw, pitch) = hand(place);
                let strikes = !guards && until - step > 22;
                let buttons = if guards { BRACE } else { u8::from(strikes) * POWER };
                let seen = (step + 1).saturating_sub(i as u32 * 3 % 11);
                let mut input = Input { yaw, pitch, buttons, seen, ..Input::default() };
                let enemies = (0..f.len()).filter(|k| f[*k].alive && f[*k].team != f[i].team);
                if let Some(k) = enemies.min_by_key(|k| (far(i, *k), *k)) {
                    input.face = atan2(f[k].x - f[i].x, f[k].z - f[i].z) as i32;
                    input.forward = if far(i, k) > 1200 * MM { 80 } else { 0 };
                }
                input
            })
            .collect()
    }
}

/// Four against four: the fight after so many steps, and all that happened.
fn melee(r: &Rules, seed: u64, steps: u32) -> (Fight, Vec<Event>) {
    let mut fight = Fight::default();
    for k in 0..8 {
        let team = k % 2;
        fight.join(stands(r, team, (k / 2) * 1300 - 1950, team * 5000 - 2500, team * 180_000));
    }
    let mut crowd = Crowd::new(seed);
    let mut events = vec![];
    for _ in 0..steps {
        let input = crowd.input(&fight.fighters, fight.step);
        events.extend(fight.step(r, &Around::level(&[]), &input));
    }
    (fight, events)
}

/// In a fight of eight nobody is hurt or stopped by a friend, a strike lands on one body only, everybody keeps their
/// distance, and the same start gives the same end.
#[test]
fn many_can_fight_at_once() {
    let r = rules();
    let mut deaths = 0;
    for seed in 0..6 {
        let (fight, events) = melee(&r, seed, 1800);
        for e in &events {
            if let Some(who) = e.who.filter(|_| e.what != What::Breath) {
                assert_ne!(e.by % 2, who % 2, "{e:?}");
            }
        }
        let blow = |e: &&Event| matches!(e.what, What::Wound | What::Block | What::Parry | What::Missed);
        let landed: Vec<_> = events.iter().filter(blow).collect();
        assert!(landed.len() > 20, "{seed}: {}", landed.len());
        for (k, one) in landed.iter().enumerate() {
            let same_strike = |two: &&&Event| two.by == one.by && two.step.abs_diff(one.step) < r.strike.cut as u32;
            assert_eq!(landed[k + 1..].iter().filter(same_strike).count(), 0, "{seed}: {one:?}");
        }
        for (i, a) in fight.fighters.iter().enumerate() {
            assert_eq!(Fighter::from_bytes(&a.to_bytes()), Ok(*a));
            let health: i64 = events.iter().filter(|e| e.who == Some(i)).map(|e| e.damage).sum();
            assert_eq!(a.alive, a.life > 0, "{seed}: {health}");
            deaths += usize::from(!a.alive);
        }
        let again = melee(&r, seed, 1800);
        assert!(again.0.fighters == fight.fighters && again.1 == events);
    }
    assert!(deaths > 6, "{deaths}");
}

/// Two who fight notice nothing of others further away, also when those have a slow connection.
#[test]
fn a_fight_elsewhere_changes_nothing() {
    let r = rules();
    let run = |others: bool| {
        let mut fight = Fight::duel(&r);
        // each pair at its own side of the square
        fight.fighters.iter_mut().for_each(|f| f.x -= 7000 * MM);
        if others {
            fight.join(stands(&r, 7, 7000, 0, 0));
            fight.join(stands(&r, 8, 7000, 1200, 180_000));
        }
        let (mut one, mut two) = (Crowd::new(1), Crowd::new(2));
        let mut events = vec![];
        for _ in 0..1800 {
            let mut input = one.input(&fight.fighters[..2], fight.step);
            if others {
                input.extend(
                    two.input(&fight.fighters[2..], fight.step)
                        .into_iter()
                        .map(|i| Input { seen: i.seen.saturating_sub(12), ..i }),
                );
            }
            events.extend(fight.step(&r, &Around::level(&[]), &input).into_iter().filter(|e| e.by < 2));
        }
        (fight.fighters[..2].to_vec(), events)
    };
    let alone = run(false);
    assert!(alone.1.len() > 10 && alone == run(true));
}

/// The right guard helps against a striker in front, and against nobody beside or behind.
#[test]
fn a_guard_covers_only_the_front() {
    let r = rules();
    for beside in (0..=180).step_by(5) {
        if (beside - r.guard.front).abs() < 5 {
            continue;
        }
        let mut f = vec![stands(&r, 0, 0, -1000, 0), stands(&r, 1, 0, 0, 180_000 - beside * 1000)];
        let mut pairs = Pairs::default();
        let mut first = None;
        for n in 0..150 {
            let (yaw, pitch) = hand(0);
            let buttons = if (30..34).contains(&n) { POWER } else { 0 };
            let a = Input { yaw, pitch, buttons, ..Input::default() };
            let b = Input { yaw, pitch, face: (180_000 - beside * 1000) as i32, buttons: BRACE, ..Input::default() };
            let mut out = vec![];
            // held in place, or the blades push them aside before the strike comes
            for (f, z) in f.iter_mut().zip([-1000 * MM, 0]) {
                *f = Fighter { x: 0, z, kx: 0, kz: 0, vx: 0, vz: 0, ..*f };
            }
            step(&r, &mut f, &mut pairs, &[a, b], None, &Around::level(&[]), &mut out);
            first = first.or(out.iter().find(|c| c.by == 0 && c.kind != Kind::Clash).map(|c| c.kind));
        }
        let kind = if beside < r.guard.front { Kind::Block } else { Kind::Hit };
        assert_eq!(first, Some(kind), "{beside} degrees");
    }
}

/// Places in the list are used again, but only once nothing remembers who had them, and a blow never finds a stranger.
#[test]
fn players_come_and_go() {
    let r = rules();
    let mut fight = Fight::default();
    let mut crowd = Crowd::new(5);
    let mut rng = Rng::new(5, "doors");
    let mut left = [0u32; 32];
    let mut most = 0;
    for n in 0..12_000u32 {
        if rng.below(40) == 0 && (0..fight.fighters.len()).filter(|i| fight.is_here(*i)).count() < 8 {
            let team = rng.below(3) as i64;
            let place = |rng: &mut Rng| between(rng, -3000, 3000);
            let who = fight.join(stands(&r, team, place(&mut rng), place(&mut rng), 0)).unwrap();
            assert!(fight.is_here(who) && (left[who] == 0 || n - left[who] > 60), "{who}");
        }
        for (who, left) in left.iter_mut().enumerate().take(fight.fighters.len()) {
            if fight.is_here(who) && (!fight.fighters[who].alive || rng.below(600) == 0) {
                fight.leave(who);
                *left = n;
            }
        }
        let input = crowd.input(&fight.fighters, fight.step);
        for e in fight.step(&r, &Around::level(&[]), &input) {
            assert!(e.what != What::Wound || fight.is_here(e.who.unwrap()), "{e:?}");
        }
        most = most.max(fight.fighters.len());
    }
    assert!((8..=16).contains(&most), "{most}");
}

/// Whoever waits for the answer to two blows is free again after the last one.
#[test]
fn two_blows_wait_for_both_answers() {
    let r = rules();
    let mut fight = Fight::default();
    fight.join(stands(&r, 0, 0, -1000, 0));
    fight.join(stands(&r, 1, 0, 0, 90_000));
    fight.join(stands(&r, 0, 0, 1000, 180_000));
    let (mut answers, mut locked) = (vec![], vec![]);
    for n in 0..140u32 {
        let (yaw, pitch) = hand(0);
        let strike = |from: u32| if (from..from + 4).contains(&n) { POWER } else { 0 };
        let input =
            |buttons, late: u32| Input { yaw, pitch, buttons, seen: (n + 1).saturating_sub(late), ..Input::default() };
        // the one behind has a slow connection, so the answer to that blow comes later
        let all = [
            input(strike(70), 0),
            Input { face: 90_000, ..input(0, 0) },
            Input { face: 180_000, ..input(strike(70), 12) },
        ];
        answers.extend(
            fight
                .step(&r, &Around::level(&[]), &all)
                .into_iter()
                .filter(|e| e.what == What::Wound)
                .map(|e| (e.by, fight.step)),
        );
        if fight.fighters[1].locked > 0 {
            locked.push(fight.step);
        }
    }
    let [(0, one), (2, two)] = answers[..] else { panic!("{answers:?}") };
    assert!(one + 5 < two, "{answers:?}");
    let expected: Vec<u32> = (locked[0]..two).collect();
    assert_eq!(locked, expected, "locked all the time until the second answer: {answers:?}");
}

/// Everybody looks at `faces` and strikes from above in turn, `(from, late)` each: a step to begin, a slow connection.
/// Nobody is moved, so only the rules decide.
fn strikes(r: &Rules, fight: &mut Fight, plan: &[(u32, u32)], steps: u32, leaves: Option<(u32, usize)>) -> Vec<Event> {
    let mut events = vec![];
    let places: Vec<_> = fight.fighters.iter().map(|f| (f.x, f.z, f.body)).collect();
    for n in 0..steps {
        if let Some((at, who)) = leaves {
            if n == at {
                fight.leave(who)
            }
        }
        let input: Vec<Input> = (0..plan.len())
            .map(|i| {
                let ((from, late), (yaw, pitch)) = (plan[i], hand(0));
                let buttons = if (from..from + 4).contains(&n) { POWER } else { 0 };
                let seen = (n + 1).saturating_sub(late);
                Input { yaw, pitch, buttons, seen, face: places[i].2 as i32, ..Input::default() }
            })
            .collect();
        for (f, (x, z, _)) in fight.fighters.iter_mut().zip(&places) {
            *f = Fighter { x: *x, z: *z, kx: 0, kz: 0, vx: 0, vz: 0, ..*f };
        }
        events.extend(fight.step(r, &Around::level(&[]), &input));
    }
    events
}

/// A slow third player decides nothing: who was struck dead before their own blow landed doesn't kill any more.
#[test]
fn the_dead_do_not_strike() {
    let r = rules();
    for late in [0, 5, 17] {
        // the one in the middle strikes the first; the third strikes the middle one from behind, a little earlier
        let mut fight = Fight::default();
        fight.join(stands(&r, 0, 0, 1000, 90_000));
        fight.join(stands(&r, 1, 0, 0, 0));
        fight.join(stands(&r, 0, 0, -1000, 0));
        fight.fighters[0].life = 1;
        fight.fighters[1].life = 1;
        let events = strikes(&r, &mut fight, &[(1000, 0), (74, 0), (62, late)], 160, None);
        let deaths: Vec<_> = events.iter().filter(|e| e.what == What::Death).map(|e| (e.by, e.who)).collect();
        assert_eq!(deaths, [(2, Some(1))], "{late} steps late: {events:?}");
    }
}

/// Swinging at somebody in front is no guard against somebody behind.
#[test]
fn a_swing_away_stops_nobody_behind() {
    let r = rules();
    for apart in 0..13 {
        let mut fight = Fight::default();
        fight.join(stands(&r, 0, 0, 0, 0));
        fight.join(stands(&r, 1, 0, -1000, 0));
        let events = strikes(&r, &mut fight, &[(64 + apart, 0), (70, 0)], 160, None);
        assert!(events.iter().any(|e| e.what == What::Wound && e.by == 1), "{apart}: {events:?}");
    }
}

/// On a client each of two attackers is met by the guard, each once.
#[test]
fn a_guard_meets_every_ghost_once() {
    let r = rules();
    let mut f = vec![stands(&r, 0, 0, 0, 0), stands(&r, 1, 500, 850, -150_000), stands(&r, 1, -500, 850, 150_000)];
    let mut others = f.clone();
    let (mut pairs, mut blocks) = (Pairs::default(), vec![]);
    let (yaw, pitch) = hand(0);
    for n in 0..150 {
        let mut ghosts = vec![];
        for (k, one) in others.iter_mut().enumerate().skip(1) {
            let buttons = if (30 + 12 * k..34 + 12 * k).contains(&n) { POWER } else { 0 };
            let before = *one;
            // alone in the world, so nothing stops them
            let input = Input { yaw, pitch, buttons, face: before.body as i32, ..Input::default() };
            step(
                &r,
                std::slice::from_mut(one),
                &mut Pairs::default(),
                &[input],
                None,
                &Around::level(&[]),
                &mut vec![],
            );
            ghosts.push((before, *one));
        }
        let guard = Input { yaw, pitch, buttons: BRACE, ..Input::default() };
        let mut out = vec![];
        f[0] = Fighter { x: 0, z: 0, kx: 0, kz: 0, vx: 0, vz: 0, ..f[0] };
        step(&r, &mut f, &mut pairs, &[guard], Some(&ghosts), &Around::level(&[]), &mut out);
        blocks.extend(out.iter().filter(|c| c.kind == Kind::Block).map(|c| (c.by, c.on)));
    }
    assert_eq!(blocks, [(1, 0), (2, 0)]);
}

/// Whoever leaves in the middle of a blow doesn't leave the striker standing there with a caught blade.
#[test]
fn a_blade_is_free_when_the_other_one_goes() {
    let r = rules();
    let mut fight = Fight::default();
    fight.join(stands(&r, 0, 0, -1000, 0));
    fight.join(stands(&r, 1, 0, 0, 180_000));
    let mut free = None;
    let mut caught = None;
    for n in 0..160u32 {
        if caught.is_some_and(|at| at + 1 == n) {
            fight.leave(1)
        }
        let (yaw, pitch) = hand(0);
        let a = Input { yaw, pitch, buttons: u8::from((70..74).contains(&n)) * POWER, seen: n + 1, ..Input::default() };
        fight.step(&r, &Around::level(&[]), &[a, Input { face: 180_000, buttons: BRACE, ..a }]);
        if fight.fighters[0].caught > 0 {
            caught = caught.or(Some(n));
        } else if caught.is_some() {
            free = free.or(Some(n));
        }
    }
    assert!(free.unwrap() - caught.unwrap() <= r.net.jitter_steps as u32 + 1, "{caught:?} {free:?}");
}

/// Saved and read again at any moment, a fight goes on exactly as if it had never stopped, also with blows under way
/// and with players who come and go.
#[test]
fn a_saved_fight_goes_on_the_same() {
    let r = rules();
    let mut rng = Rng::new(9, "saves");
    let (mut fight, _) = melee(&r, 2, 300);
    let mut copy = Fight::from_bytes(&fight.to_bytes()).unwrap();
    println!("{} bytes for eight fighters", fight.to_bytes().len());
    let (mut crowd, mut waiting) = (Crowd::new(3), 0);
    for n in 0..1500 {
        if n == 200 {
            fight.join(stands(&r, 1, 0, 0, 0));
            copy.join(stands(&r, 1, 0, 0, 0));
        }
        if n == 400 {
            fight.leave(3);
            copy.leave(3);
        }
        if rng.below(20) == 0 || !fight.blows.is_empty() {
            let bytes = copy.to_bytes();
            copy = Fight::from_bytes(&bytes).unwrap();
            assert_eq!(copy.to_bytes(), bytes);
            waiting += usize::from(!fight.blows.is_empty());
        }
        let input: Vec<Input> = crowd
            .input(&fight.fighters, fight.step)
            .iter()
            .map(|i| Input::from_bytes(&i.to_bytes()).unwrap())
            .collect();
        assert_eq!(fight.step(&r, &Around::level(&[]), &input), copy.step(&r, &Around::level(&[]), &input), "step {n}");
        assert_eq!(fight, copy, "step {n}");
    }
    assert!(waiting > 50, "{waiting}");
}

/// Damaged bytes are refused, or give a fight that goes on without a fault.
#[test]
fn a_damaged_fight_does_no_harm() {
    let r = rules();
    let mut rng = Rng::new(10, "damage");
    let mut fight = melee(&r, 1, 200).0;
    let mut crowd = Crowd::new(1);
    while fight.blows.is_empty() {
        let input = crowd.input(&fight.fighters, fight.step);
        fight.step(&r, &Around::level(&[]), &input);
    }
    // a short past, so that the damage hits the other parts often enough
    fight.past.drain(..fight.past.len() - 4);
    let bytes = fight.to_bytes();
    let mut read = 0;
    for _ in 0..20_000 {
        let mut bad = bytes.clone();
        for _ in 0..=rng.below(3) {
            let at = rng.below(bad.len() as u64) as usize;
            bad[at] = rng.next_u64() as u8;
        }
        if rng.below(10) == 0 {
            bad.truncate(rng.below(bad.len() as u64) as usize);
        }
        let Ok(mut fight) = Fight::from_bytes(&bad) else { continue };
        read += 1;
        let i = Input { buttons: POWER, seen: fight.step, ..Input::default() };
        let all = vec![i; fight.fighters.len()];
        for _ in 0..3 {
            fight.step(&r, &Around::level(&[]), &all);
        }
    }
    assert!(read > 500, "{read}");
}

/// The world counts x to the east, a fight to the left: a place and a look come back the same, and left stays left.
#[test]
fn a_fight_lies_right_in_the_world() {
    let r = Field::rules(rules());
    let field = Field { middle: Pos::new(1_200_000, 35_000, -800_000), scale: 1 };
    let mut rng = Rng::new(11, "field");
    for _ in 0..5000 {
        let mut any = || between(&mut rng, -130_000, 130_000) as i32;
        let at = field.middle.plus(Pos::new(any(), 0, any()));
        let looks = rng.next_u64() as u16;
        let mut f = Fighter::new(&r, 0);
        assert!(field.put(&mut f, at, looks));
        assert_eq!(field.stands(&f), (at, looks));
        assert!(field.holds(at) && Fighter::from_bytes(&f.to_bytes()).is_ok());
    }
    let mut f = Fighter::new(&r, 0);
    assert!(!field.put(&mut f, field.middle.plus(Pos::new(0, 0, 190_001)), 0) && f == Fighter::new(&r, 0));
    let corner = Field { middle: Pos::new(i32::MIN, 0, i32::MIN), scale: 1 };
    assert!(!corner.holds(Pos::new(i32::MAX, 0, i32::MIN)) && !corner.holds(Pos::new(i32::MAX, 0, i32::MAX)));
    // looks north and walks forward: north. Walks to the left: west, so x falls.
    for (looks, left, forward, east, north) in
        [(0, 0, 100, 0, 1), (0, 100, 0, -1, 0), (16_384, 0, 100, 1, 0), (16_384, 100, 0, 0, 1)]
    {
        let mut fight = Fight::default();
        let mut f = Fighter::new(&r, 0);
        assert!(field.put(&mut f, field.middle.plus(Pos::new(100_000, 0, 0)), looks));
        fight.join(f);
        let i = Input { left, forward, face: Field::angle(looks) as i32, ..Input::default() };
        for _ in 0..60 {
            fight.step(&r, &Around::level(&[]), &[i]);
        }
        let at = field.stands(&fight.fighters[0]).0;
        let moved = (at.x - field.middle.x - 100_000, at.z - field.middle.z);
        let sign = |n: i32| if n.abs() < 100 { 0 } else { n.signum() };
        assert_eq!((sign(moved.0), sign(moved.1)), (east, north), "looks {looks}: {moved:?}");
    }
}

/// What no fight can lead to but the bytes can say: places far apart in the past, and more of everything than there is.
#[test]
fn impossible_fights_are_refused_or_harmless() {
    let r = rules();
    let mut fight = Fight::duel(&r);
    let i = Input { seen: 1, ..Input::default() };
    for _ in 0..70 {
        fight.step(&r, &Around::level(&[]), &[i, i]);
    }
    for seed in 0..300 {
        let mut rng = Rng::new(seed, "apart");
        let mut odd = fight.clone();
        for past in &mut odd.past {
            for (f, side) in past.iter_mut().zip([1, -1]) {
                (f.x, f.z, f.vx, f.vz) = (side * 20_000_000, side * 20_000_000, -2_000_000, -2_000_000);
                let mut any = || between(&mut rng, -180_000, 180_000);
                (f.body, f.yaw, f.pitch, f.reach) = (any(), any(), any(), 100_000);
            }
        }
        let (place, way) = (V3::default(), V3::default());
        let blow = |at| Blow {
            at,
            place,
            way,
            by: 0,
            on: 1,
            part: 1,
            damage: 100,
            stood: (0, 0),
            side: 0,
            stab: false,
            met: false,
            reaches: true,
            verdict: None,
        };
        odd.blows.push(blow(45));
        Fight::from_bytes(&odd.to_bytes()).unwrap().step(&r, &Around::level(&[]), &[i, i]);
        odd.blows = vec![blow(45); 17];
        assert_eq!(Fight::from_bytes(&odd.to_bytes()), Err(Bad::Value));
    }
    let mut full = Fight::default();
    assert!((0..MOST_FIGHTERS).all(|k| full.join(Fighter::new(&r, 0)) == Some(k)));
    assert_eq!(full.join(Fighter::new(&r, 0)), None);
    assert_eq!(Fight::from_bytes(&full.to_bytes()), Ok(full.clone()));
    full.fighters.push(Fighter::new(&r, 0));
    assert_eq!(Fight::from_bytes(&full.to_bytes()), Err(Bad::Value));
}

/// Whoever strikes an enemy down gets half a life and half the stamina back, never above full, and hurt parts stay hurt.
/// A blow that lands after that meets the new life, also when its answer comes sooner. Who falls too gets nothing.
#[test]
fn striking_an_enemy_down_gives_new_breath() {
    let r = rules();
    let half = r.life * 1000 * r.breath.life_pct / 100;
    for (life, back) in [(1000, half), (80_000, r.life * 1000 - 80_000)] {
        let mut fight = Fight::default();
        fight.join(stands(&r, 0, 0, -1000, 0));
        fight.join(stands(&r, 1, 0, 0, 0));
        fight.fighters[1].life = 1;
        (fight.fighters[0].life, fight.fighters[0].health[3]) = (life, 700);
        let events = strikes(&r, &mut fight, &[(70, 0), (1000, 0)], 160, None);
        let breath: Vec<_> = events.iter().filter(|e| e.what == What::Breath).collect();
        assert_eq!(breath.iter().map(|e| (e.by, e.who, e.damage)).collect::<Vec<_>>(), [(0, Some(0), back / 10)]);
        assert_eq!((fight.fighters[0].life, fight.fighters[0].health[3]), (life + back, 700));
    }
    // 0 strikes 1 down; 2 stands behind 0 and strikes `later` steps after that. Either may be slow.
    for (late, third) in [(0, 0), (12, 0), (0, 12)] {
        for (later, lives) in [(-3i32, false), (0, false), (3, true)] {
            let mut fight = Fight::default();
            fight.join(stands(&r, 0, 0, 0, 0));
            fight.join(stands(&r, 1, 0, 1000, 0));
            fight.join(stands(&r, 1, 0, -1000, 0));
            (fight.fighters[0].life, fight.fighters[1].life) = (1000, 1);
            let events = strikes(&r, &mut fight, &[(70, 0), (1000, late), ((70 + later) as u32, third)], 170, None);
            assert_eq!(fight.fighters[0].alive, lives, "{later} later, {late} and {third} late: {events:?}");
            assert_eq!(events.iter().any(|e| e.what == What::Breath && e.by == 0), lives);
            // in the same step both fall
            assert_eq!(fight.fighters[1].alive, later < 0, "{later} later, {late} and {third} late: {events:?}");
        }
    }
}

/// A wall with a door in it: across the way from one to the other, `wide` mm of room in the middle, 200 mm thick.
fn doorway(wide: i64) -> Vec<Wall> {
    let wall =
        |x: (i64, i64), y: (i64, i64)| Wall { low: v(x.0, y.0, -100).mul(MM, 1), high: v(x.1, y.1, 100).mul(MM, 1) };
    let half = wide / 2;
    vec![wall((-9000, -half), (0, 3000)), wall((half, 9000), (0, 3000)), wall((-half, half), (2400, 3000))]
}

/// Whatever the players do, no body gets into a wall or through it, and nobody is hurt on the other side.
#[test]
fn walls_stop_bodies_and_blades() {
    let r = rules();
    let closed = [Wall { low: v(-2_000_000, 0, -10_000), high: v(2_000_000, 300_000, 10_000) }];
    let mut ends = 0;
    for seed in 0..6 {
        let mut fight = Fight::default();
        for k in 0..6 {
            let team = k % 2;
            fight.join(stands(&r, team, (k / 2) * 900 - 900, team * 1000 - 500, team * 180_000));
        }
        let mut crowd = Crowd::new(seed);
        for n in 0..1200 {
            let mut input = crowd.input(&fight.fighters, fight.step);
            // they push on against the wall
            input.iter_mut().for_each(|i| i.forward = 100);
            for e in fight.step(&r, &Around::level(&closed), &input) {
                assert!(matches!(e.what, What::Wall), "{seed} {n}: {e:?}");
                ends += 1;
            }
            for (k, f) in fight.fighters.iter().enumerate() {
                let side = if k % 2 == 0 { -f.z } else { f.z };
                assert!(side >= 390 * MM, "{seed} {n}: {}", side / MM);
            }
        }
    }
    assert!(ends > 50, "{ends}");
}

/// In a doorway a cut from above and a thrust reach the other one, a wide cut from the side ends at the post.
#[test]
fn a_doorway_leaves_room_for_some_strikes() {
    let r = rules();
    let first = |side: i64, stab: bool, walls: &[Wall]| {
        let mut f = vec![stands(&r, 0, 0, -600, 0), stands(&r, 1, 0, 450, 180_000)];
        let mut pairs = Pairs::default();
        for n in 0..150 {
            let (yaw, pitch) = hand(side);
            let buttons = if (30..34).contains(&n) { POWER } else { 0 };
            let a = Input { yaw, pitch, buttons, reach: i8::from(stab), ..Input::default() };
            let b = Input { yaw: 10_000, pitch: 55_000, face: 180_000, ..Input::default() };
            let mut out = vec![];
            step(&r, &mut f, &mut pairs, &[a, b], None, &Around::level(walls), &mut out);
            if let Some(c) = out.iter().find(|c| c.by == 0 && c.kind != Kind::Clash) {
                return Some(c.kind);
            }
        }
        None
    };
    for side in [0, 90_000, -90_000] {
        assert_eq!(first(side, false, &[]), Some(Kind::Hit), "{side}");
        assert_eq!(first(side, false, &doorway(4000)), Some(Kind::Hit), "{side}");
    }
    assert_eq!(first(0, false, &doorway(1200)), Some(Kind::Hit));
    assert_eq!(first(0, true, &doorway(1200)), Some(Kind::Hit));
    assert_eq!(first(90_000, false, &doorway(1200)), Some(Kind::Wall));
}

/// What is built in the world stands in the same place of the fight, with left and right turned round like the players.
#[test]
fn walls_of_the_world_lie_right_in_a_fight() {
    let r = Field::rules(rules());
    let field = Field { middle: Pos::new(500_000, 20_000, 70_000), scale: 1 };
    // a post 2 m east and 1 m north of the middle, and one far away
    let post = |x: i32| ff_api::Box3::standing(field.middle.plus(Pos::new(x, 0, 1000)), Pos::new(400, 3000, 600), 0);
    let built = Built(vec![post(2000), post(90_000)]);
    let mut f = Fighter::new(&r, 0);
    assert!(field.put(&mut f, field.middle, 0));
    let walls = field.walls(&built, &[f, f]);
    assert_eq!(walls, [Wall { low: v(-2200, 0, 700).mul(MM, 1), high: v(-1800, 3000, 1300).mul(MM, 1) }]);
}

/// Whoever is struck down in the same step gets no new breath, also when a slow third player holds up that blow.
#[test]
fn a_slow_third_player_does_not_save_the_fallen() {
    let r = rules();
    for slow in [0, 12] {
        let mut fight = Fight::default();
        for (k, team) in [0, 1, 1, 0].into_iter().enumerate() {
            fight.join(stands(&r, team, k as i64 * 3000, 0, 0));
        }
        let input = |n: u32| {
            [0, 0, 0, slow].map(|late| Input {
                seen: n.saturating_sub(late),
                yaw: 10_000,
                pitch: 55_000,
                ..Input::default()
            })
        };
        (1..=100).for_each(|n| drop(fight.step(&r, &Around::level(&[]), &input(n))));
        (fight.fighters[0].life, fight.fighters[1].life) = (1000, 1);
        let blow = |at, by, on| Blow {
            at,
            by,
            on,
            place: V3::default(),
            way: v(0, 0, Q),
            part: 1,
            damage: 100,
            stood: (0, 0),
            side: 0,
            stab: false,
            met: true,
            reaches: true,
            verdict: None,
        };
        // 3 grazes 2; a step later 0 fells 1, and 2 fells 0 in the same step
        fight.blows = vec![blow(99, 3, 2), blow(100, 0, 1), blow(100, 2, 0)];
        for n in 101..=130 {
            for e in fight.step(&r, &Around::level(&[]), &input(n)) {
                assert!(e.what != What::Breath || e.by == 2, "{slow}: {e:?}");
            }
        }
        assert_eq!(fight.fighters.iter().map(|f| f.alive).collect::<Vec<_>>(), [false, false, true, true], "{slow}");
    }
}

/// What the first strike of 0 comes to while both are held where they stand.
fn strike_past(r: &Rules, two: [Fighter; 2], side: i64, other: Input, walls: &[Wall]) -> Option<Kind> {
    let (mut f, mut pairs) = (two.to_vec(), Pairs::default());
    for n in 0..110 {
        for (g, start) in f.iter_mut().zip(two) {
            (g.x, g.z, g.floor, g.fall) = (start.x, start.z, start.floor, 0)
        }
        let (yaw, pitch) = hand(side);
        let buttons = if (30..34).contains(&n) { POWER } else { 0 };
        let mut out = vec![];
        step(
            r,
            &mut f,
            &mut pairs,
            &[Input { yaw, pitch, buttons, ..Input::default() }, other],
            None,
            &Around::level(walls),
            &mut out,
        );
        if let Some(c) = out.iter().find(|c| c.by == 0 && matches!(c.kind, Kind::Hit | Kind::Wall | Kind::Block)) {
            return Some(c.kind);
        }
    }
    None
}

/// A blade held into a post between the two doesn't protect from a strike that comes round it.
#[test]
fn a_blade_in_the_wall_is_no_shield() {
    let r = rules();
    let relaxed = Input { yaw: 10_000, pitch: 55_000, face: 180_000, ..Input::default() };
    let mut hits = 0;
    for thick in [50, 200] {
        for x in (-300..=300).step_by(60) {
            let half = thick / 2;
            let post = [Wall { low: v(x - half, 0, -half).mul(MM, 1), high: v(x + half, 3000, half).mul(MM, 1) }];
            let two = [stands(&r, 0, 0, -400 - half, 0), stands(&r, 1, 0, 400 + half, 180_000)];
            if !crate::walls::between(&r, &post, &two[0], &two[1]) {
                continue;
            }
            for side in (-165_000..=180_000).step_by(15_000) {
                if strike_past(&r, two, side, relaxed, &post) != Some(Kind::Hit) {
                    continue;
                }
                hits += 1;
                for yaw in [-40_000, 0, 40_000] {
                    let hidden = Input { yaw, pitch: 20_000, ..relaxed };
                    assert!(strike_past(&r, two, side, hidden, &post).is_some(), "{thick} {x} {side} {yaw}");
                }
            }
        }
    }
    assert!(hits > 15, "{hits}");
}

/// Two strikes at the same time don't crash together through a closed wall, however thin.
#[test]
fn strikes_do_not_meet_through_a_wall() {
    let r = rules();
    for thick in [20, 50, 100, 200, 250] {
        let wall = [Wall { low: v(-20_000, 0, 0).mul(MM, 1), high: v(20_000, 3000, thick).mul(MM, 1) }];
        for (near, far) in [(300, 300), (300, 400), (400, 300)] {
            for side in (-180_000..180_000).step_by(15_000) {
                let mut f = vec![stands(&r, 0, 0, -near, 0), stands(&r, 1, 0, thick + far, 180_000)];
                let mut pairs = Pairs::default();
                for n in 0..100 {
                    let buttons = if (30..34).contains(&n) { POWER } else { 0 };
                    let strike = |side: i64, face: i32| {
                        let (yaw, pitch) = hand(side);
                        Input { yaw, pitch, buttons, face, ..Input::default() }
                    };
                    let mut out = vec![];
                    step(
                        &r,
                        &mut f,
                        &mut pairs,
                        &[strike(side, 0), strike(-side, 180_000)],
                        None,
                        &Around::level(&wall),
                        &mut out,
                    );
                    assert!(out.iter().all(|c| c.kind == Kind::Wall), "{thick} {near} {far} {side} {n}: {out:?}");
                }
            }
        }
    }
}

/// Striking a wall on purpose is no quicker way back to the guard than missing, and leaves the same opening.
#[test]
fn a_wall_is_no_way_out_of_a_strike() {
    let r = rules();
    let wall = [Wall { low: v(400, 0, -9000).mul(MM, 1), high: v(600, 3000, 9000).mul(MM, 1) }];
    let play = |walls: &[Wall]| {
        let (mut f, mut pairs) = (vec![stands(&r, 0, 0, 0, 0)], Pairs::default());
        let (mut open, mut free, mut met, mut struck) = (0, None, false, false);
        for n in 0..150 {
            let (yaw, pitch) = hand(90_000);
            struck |= f[0].phase == SWING;
            let buttons = if (30..34).contains(&n) { POWER } else { 0 } | if struck { BRACE } else { 0 };
            let mut out = vec![];
            step(
                &r,
                &mut f,
                &mut pairs,
                &[Input { yaw, pitch, buttons, ..Input::default() }],
                None,
                &Around::level(walls),
                &mut out,
            );
            met |= out.iter().any(|c| c.kind == Kind::Wall);
            open += i32::from(f[0].is_open());
            free = free.or((struck && f[0].phase == FREE).then_some(n));
        }
        (open, free, met)
    };
    let (miss, wall) = (play(&[]), play(&wall));
    assert!(!miss.2 && wall.2 && miss.1.is_some());
    assert_eq!((miss.0, miss.1), (wall.0, wall.1));
}

struct Built(Vec<ff_api::Box3>);
impl ff_api::Solids for Built {
    fn solids(&self, area: &ff_api::Box3, each: &mut dyn FnMut(&ff_api::Box3)) {
        self.0.iter().filter(|b| b.overlaps(area)).for_each(each);
    }
}
/// Land that rises to the east, by so many mm in every metre, from the middle on.
struct Land(i32);
impl ff_api::Ground for Land {
    fn height(&self, x: i32, _: i32) -> i32 {
        x.max(0) * self.0 / 1000
    }
    fn inside(&self, x: i32, z: i32) -> bool {
        x.abs() < 50_000 && z.abs() < 50_000
    }
}
fn built(low: (i32, i32, i32), high: (i32, i32, i32)) -> ff_api::Box3 {
    ff_api::Box3 { low: Pos::new(low.0, low.1, low.2), high: Pos::new(high.0, high.1, high.2) }
}
const EAST: u16 = 16_384;

/// One fighter who walks east for so many steps; the heights of the feet in mm.
fn walks(land: i32, solids: &[ff_api::Box3], from: Pos, steps: usize) -> (Vec<i32>, Pos) {
    let r = Field::rules(rules());
    let field = Field { middle: Pos::new(0, 0, 0), scale: 1 };
    let mut f = Fighter::new(&r, 0);
    assert!(field.put(&mut f, from, EAST));
    let mut fight = Fight::default();
    fight.join(f);
    let solids = Built(solids.to_vec());
    let go = Input { forward: 100, face: Field::angle(EAST) as i32, ..Input::default() };
    let mut heights = vec![];
    for _ in 0..steps {
        field.step(&mut fight, &r, &Land(land), &solids, &|_, _| Reach::Wounds, &[go]);
        heights.push((fight.fighters[0].feet() / MM) as i32)
    }
    (heights, field.stands(&fight.fighters[0]).0)
}

/// Feet go up stairs and hills, not up walls and cliffs, and fall from an edge.
#[test]
fn feet_follow_stairs_land_and_edges() {
    // twelve stairs of 250 mm, then an upper floor that ends after two metres
    let mut house: Vec<_> = (0..12).map(|k| built((1000 + k * 300, 0, -1000), (6600, 250 * (k + 1), 1000))).collect();
    let (up, end) = walks(0, &house, Pos::new(0, 0, 0), 130);
    assert_eq!(end.y, 3000, "{end:?} {up:?}");
    assert!(up.windows(2).all(|w| (0..=60).contains(&(w[1] - w[0]))), "{up:?}");
    let (down, end) = walks(0, &house, Pos::new(5000, 3000, 0), 200);
    assert_eq!(end.y, 0, "{end:?}");
    let falling: Vec<_> = down.windows(2).map(|w| w[0] - w[1]).filter(|d| *d > 0).collect();
    // 3 m take 0.63 s, and it gets faster
    assert!((37..=39).contains(&falling.len()), "{falling:?}");
    assert!(falling[..falling.len() - 1].windows(2).all(|w| w[0] <= w[1]));
    // the same stairs from above
    let steps: Vec<_> = (0..12).map(|k| built((-9000, 0, -1000), (1000 + k * 300, 3000 - 250 * k, 1000))).collect();
    let (down, end) = walks(0, &steps, Pos::new(0, 3000, 0), 200);
    assert_eq!(end.y, 0);
    assert!(down.windows(2).all(|w| (0..=75).contains(&(w[0] - w[1]))), "{down:?}");
    // too high for a step
    house = vec![built((1000, 0, -1000), (3000, 600, 1000))];
    let (_, end) = walks(0, &house, Pos::new(0, 0, 0), 100);
    assert_eq!((end.x, end.y), (700, 0));
    // land: a hill, and one that is too steep
    let (_, end) = walks(500, &[], Pos::new(-500, 0, 0), 100);
    assert!(end.x > 2000 && (end.x / 2 - end.y).abs() <= 1, "{end:?}");
    let (_, end) = walks(1500, &[], Pos::new(-500, 0, 0), 100);
    assert!(end.x < 100, "{end:?}");
    // the end of the map
    let (_, end) = walks(0, &[], Pos::new(49_500, 0, 0), 100);
    assert!((49_900..50_000).contains(&end.x), "{end:?}");
}

/// On an upper floor a fight goes exactly as on the open ground, and nobody notices those below.
#[test]
fn a_fight_upstairs_is_the_same_fight() {
    let r = Field::rules(rules());
    let field = Field { middle: Pos::new(0, 0, 0), scale: 1 };
    let floor = Built(vec![built((-40_000, 2700, -40_000), (40_000, 3000, 40_000))]);
    for seed in 0..4 {
        let mut fights = [Fight::default(), Fight::default(), Fight::default()];
        for (n, fight) in fights.iter_mut().enumerate() {
            // in the last one, four stand upstairs and four below them
            for k in 0..if n == 2 { 8 } else { 4 } {
                let mut f = stands(&r, k % 2, (k % 4 / 2) * 900 - 450, (k % 2) * 1400 - 700, (k % 2) * 180_000);
                f.floor = if n == 0 || k >= 4 { 0 } else { 3000 * MM };
                fight.join(f);
            }
        }
        let mut crowd = Crowd::new(seed);
        for step in 0..900 {
            let input = crowd.input(&fights[0].fighters, fights[0].step);
            let twice: Vec<_> = input.iter().chain(&input).copied().collect();
            let below = field.step(&mut fights[0], &r, &Land(0), &Built(vec![]), &|_, _| Reach::Wounds, &input);
            let above = field.step(&mut fights[1], &r, &Land(0), &floor, &|_, _| Reach::Wounds, &input);
            assert_eq!(above.len(), below.len());
            for (a, b) in above.iter().zip(&below) {
                assert_eq!((a.what, a.by, a.damage, a.place.y), (b.what, b.by, b.damage, b.place.y + 3000 * MM));
            }
            for (a, b) in fights[1].fighters.iter().zip(&fights[0].fighters) {
                assert_eq!(Fighter { floor: 0, ..*a }, *b, "{seed} {step}");
            }
            field.step(&mut fights[2], &r, &Land(0), &floor, &|_, _| Reach::Wounds, &twice);
            assert!(fights[2].fighters[..4].iter().all(|f| f.floor == 3000 * MM));
            for e in &fights[2].fighters[4..] {
                assert_eq!(e.floor, 0);
            }
        }
    }
}

/// From a step of the stairs one still reaches the other; from another floor nobody does.
#[test]
fn height_changes_who_can_be_reached() {
    let r = rules();
    let still = Input { yaw: 10_000, pitch: 55_000, face: 180_000, ..Input::default() };
    for (up, least) in [(0, 12), (250, 12), (500, 10), (3500, 0)] {
        for [a, b] in [[0, up], [up, 0]] {
            let mut two = [stands(&r, 0, 0, -450, 0), stands(&r, 1, 0, 450, 180_000)];
            (two[0].floor, two[1].floor) = (a * MM, b * MM);
            let sides = (-165_000..=180_000).step_by(30_000);
            let hits = sides.filter(|side| strike_past(&r, two, *side, still, &[]) == Some(Kind::Hit)).count();
            assert!(if least == 0 { hits == 0 } else { hits >= least }, "{a} {b}: {hits}");
        }
    }
}

/// No body shares room with anything built, and none is below the land.
fn free(at: Pos, solids: &[ff_api::Box3], land: &dyn ff_api::Ground) -> bool {
    let body = built((at.x - 300, at.y, at.z - 300), (at.x + 300, at.y + 1800, at.z + 300));
    solids.iter().all(|b| !b.overlaps(&body)) && land.height(at.x, at.z) <= at.y
}

/// Wherever a fight takes somebody, they could have walked there: otherwise the end of a fight would lift them onto the
/// wall they touch, or through a ceiling.
#[test]
fn a_fight_can_end_at_any_place() {
    let r = Field::rules(rules());
    let field = Field { middle: Pos::new(0, 0, 0), scale: 1 };
    let mut house: Vec<_> = (0..16).map(|k| built((k * 250, 0, -2000), (k * 250 + 250, 250 * (k + 1), 2000))).collect();
    house.extend([
        // an upper floor, partly over the stairs, walls with a door on both floors, a low room, a gap in the floor
        built((2500, 3800, -6000), (8000, 4000, -200)),
        built((4000, 3800, -200), (8000, 4000, 6000)),
        built((8560, 3800, -6000), (12_000, 4000, 6000)),
        built((0, 0, 2000), (4000, 4000, 2200)),
        built((4000, 0, 600), (4200, 3800, 6000)),
        built((7000, 4000, -6000), (7200, 8000, -600)),
        built((7000, 4000, 600), (7200, 8000, 6000)),
        built((-6000, 0, -6000), (-3000, 400, 0)),
        built((-6000, 2100, -6000), (-3000, 2300, 0)),
    ]);
    let land = Land(0);
    let solids = Built(house.clone());
    let (mut upstairs, mut fallen, mut climbed) = (0, 0, 0);
    for seed in 0..6 {
        let mut fight = Fight::default();
        for k in 0..12 {
            let mut f = Fighter::new(&r, (k % 2) as usize);
            let at = [Pos::new(5000, 4000, 1000), Pos::new(-1500, 0, -1000)][(k / 6) as usize];
            assert!(field.put(&mut f, at.plus(Pos::new(k % 3 * 700, 0, k % 2 * 900)), 0));
            fight.join(f);
        }
        let mut crowd = Crowd::new(seed);
        for step in 0..1500 {
            let mut input = crowd.input(&fight.fighters, fight.step);
            // they push on, everyone in one direction for a while
            for (k, i) in input.iter_mut().enumerate() {
                (i.forward, i.face) = (100, ((step / 90 * 137 + k as i32 * 40) % 360) * 1000);
            }
            let was: Vec<_> = fight.fighters.iter().map(|f| (field.stands(f).0, f.fall)).collect();
            field.step(&mut fight, &r, &land, &solids, &|_, _| Reach::Wounds, &input);
            for (f, (was, fell)) in fight.fighters.iter_mut().zip(was) {
                f.life = 100_000;
                let at = field.stands(f).0;
                assert!(free(at, &house, &land), "{seed} {step}: {at:?} from {was:?}");
                assert!((at.x - was.x).abs().max((at.z - was.z).abs()) <= 141, "{at:?} from {was:?}");
                upstairs += i32::from(at.y == 4000);
                fallen += i32::from(fell > 0 && f.fall == 0);
                climbed += i32::from(at.y > was.y);
            }
        }
    }
    assert!(upstairs > 1000 && fallen > 10 && climbed > 100, "{upstairs} {fallen} {climbed}");
}

/// Along a wall, a steep hill and the end of the map one slides on, and under a ceiling that is too low one stops.
#[test]
fn feet_slide_along_and_stop_calmly() {
    let slide = |land: i32, solids: &[ff_api::Box3], from: Pos| {
        let r = Field::rules(rules());
        let field = Field { middle: Pos::new(0, 0, 0), scale: 1 };
        let mut f = Fighter::new(&r, 0);
        assert!(field.put(&mut f, from, EAST / 2));
        let mut fight = Fight::default();
        fight.join(f);
        let go = Input { forward: 100, face: Field::angle(EAST / 2) as i32, ..Input::default() };
        for _ in 0..200 {
            field.step(&mut fight, &r, &Land(land), &Built(solids.to_vec()), &|_, _| Reach::Wounds, &[go]);
        }
        field.stands(&fight.fighters[0]).0
    };
    let wall = [built((1000, 0, -9000), (1200, 3000, 20_000))];
    for (at, east) in [
        (slide(0, &wall, Pos::new(0, 0, 0)), 700..701),
        (slide(1500, &[], Pos::new(-500, 0, 0)), -100..100),
        (slide(0, &[], Pos::new(49_000, 0, 0)), 49_900..50_000),
    ] {
        assert!(east.contains(&at.x) && at.z > 4000, "{at:?}");
    }
    let low = [built((1000, 0, -9000), (9000, 400, 9000)), built((1000, 2000, -9000), (9000, 2200, 9000))];
    let (heights, end) = walks(0, &low, Pos::new(0, 0, 0), 200);
    assert_eq!((end.x, end.y, heights.iter().max()), (700, 0, Some(&0)));
    // a gap that is too narrow for a body
    let gap = [built((-9000, 0, -900), (1000, 1000, 900)), built((1550, 0, -900), (9000, 1000, 900))];
    assert_eq!(walks(0, &gap, Pos::new(0, 1000, 0), 60).0.iter().min(), Some(&1000));
}

/// Neither a push over an edge nor pressing against a wall makes a blow that landed miss, however slow the connection.
#[test]
fn an_edge_or_a_wall_saves_nobody() {
    let r = Field::rules(rules());
    let field = Field { middle: Pos::new(0, 0, 0), scale: 1 };
    let west = EAST * 3;
    // what is built, is the one who is struck shoved when the blow lands, and do they walk backwards all the time?
    let ledge = built((-9000, 0, -9000), (420, 5000, 9000));
    let wall = built((300, 5000, -9000), (500, 9000, 9000));
    let ground = built((-9000, 0, -9000), (9000, 5000, 9000));
    for (name, solids, shoved, back) in
        [("ledge", vec![ledge], true, 0), ("wall", vec![ground, wall], false, -100), ("firm", vec![ground], true, 0)]
    {
        for late in [0u32, 8, 14, 19] {
            for gap in (900..1300).step_by(100) {
                let mut fight = Fight::default();
                for (who, x, looks) in [(0, -gap, EAST), (1, 0, west)] {
                    let mut f = Fighter::new(&r, who);
                    assert!(field.put(&mut f, Pos::new(x, 5000, 0), looks));
                    fight.join(f);
                }
                let mut said = vec![];
                for n in 0..150u32 {
                    let (yaw, pitch) = hand(0);
                    let seen = (fight.step + 1).saturating_sub(late);
                    let buttons = if (30..34).contains(&n) { POWER } else { 0 };
                    let a = Input { yaw, pitch, buttons, seen, face: Field::angle(EAST) as i32, ..Input::default() };
                    let face = Field::angle(west) as i32;
                    let b = Input { yaw: 10_000, pitch: 55_000, seen, face, forward: back, ..Input::default() };
                    let had = fight.blows.len();
                    said.extend(field.step(
                        &mut fight,
                        &r,
                        &Land(0),
                        &Built(solids.clone()),
                        &|_, _| Reach::Wounds,
                        &[a, b],
                    ));
                    if shoved && fight.blows.len() > had {
                        fight.fighters[1].push(&r, -3000 * MM, 0)
                    }
                }
                let what: Vec<_> =
                    said.iter().map(|e| e.what).filter(|w| !matches!(w, What::Clash | What::Slap)).collect();
                assert_eq!(what, [What::Wound], "{name}, {late} late, {gap} away");
            }
        }
    }
}

/// Somebody who falls past a striker is hit like anybody else, and a fight that went far down can still be saved.
#[test]
fn a_fall_is_no_way_out() {
    let r = Field::rules(rules());
    let field = Field { middle: Pos::new(0, 0, 0), scale: 1 };
    let mut landed = 0;
    for late in [0u32, 14] {
        for from in (0..4500).step_by(30) {
            let mut fight = Fight::default();
            for (who, x, up, looks) in [(0, -1000, 0, EAST), (1, 0, from, EAST * 3)] {
                let mut f = Fighter::new(&r, who);
                assert!(field.put(&mut f, Pos::new(x, up, 0), looks));
                fight.join(f);
            }
            let mut said = vec![];
            for n in 0..150u32 {
                if n < 55 {
                    // held up there until the strike is on its way
                    (fight.fighters[1].floor, fight.fighters[1].fall) = (i64::from(from) * MM, 0);
                }
                let (yaw, pitch) = hand(90_000);
                let seen = (fight.step + 1).saturating_sub(late);
                let buttons = if (30..34).contains(&n) { POWER } else { 0 };
                let a = Input { yaw, pitch, buttons, seen, face: Field::angle(EAST) as i32, ..Input::default() };
                let face = Field::angle(EAST * 3) as i32;
                let b = Input { yaw: 10_000, pitch: 55_000, seen, face, ..Input::default() };
                said.extend(field.step(&mut fight, &r, &Land(0), &Built(vec![]), &|_, _| Reach::Wounds, &[a, b]));
            }
            assert!(said.iter().all(|e| e.what != What::Missed), "{late} late, from {from}: {said:?}");
            landed += said.iter().filter(|e| e.what == What::Wound).count();
        }
    }
    assert!(landed > 10, "{landed}");
    let mut fight = Fight::default();
    let mut f = Fighter::new(&r, 0);
    assert!(field.put(&mut f, Pos::new(0, -189_000, 0), 0));
    fight.join(f);
    struct Deep;
    impl ff_api::Ground for Deep {
        fn height(&self, _: i32, _: i32) -> i32 {
            i32::MIN
        }
        fn inside(&self, _: i32, _: i32) -> bool {
            true
        }
    }
    for _ in 0..400 {
        field.step(&mut fight, &r, &Deep, &Built(vec![]), &|_, _| Reach::Wounds, &[Input::default()]);
    }
    assert!(Fight::from_bytes(&fight.to_bytes()).is_ok_and(|copy| copy == fight));
}

/// Without a sword in the hand nobody strikes, guards or stops a blade, but they can be struck, and stepping away in
/// time saves them as it does everybody.
#[test]
fn whoever_has_no_sword_can_still_be_struck() {
    let r = Field::rules(rules());
    let field = Field { middle: Pos::new(5000, 0, 5000), scale: 1 };
    let run = |away: i32| {
        let mut fight = Fight::default();
        let [mut a, mut b] = [stands(&r, 0, 0, 0, 0), stands(&r, 1, 0, 0, 0)];
        assert!(field.put(&mut a, field.middle, 0));
        assert!(field.put(&mut b, field.middle.plus(Pos::new(0, 0, 1100)), 0));
        b.bare = true;
        fight.join(a);
        fight.join(b);
        let mut events = vec![];
        for n in 0..150i32 {
            let (yaw, pitch) = hand(0);
            let seen = fight.step + 1;
            let a =
                Input { yaw, pitch, seen, buttons: if (30..34).contains(&n) { POWER } else { 0 }, ..Input::default() };
            let b = Input { yaw, pitch, seen, buttons: BRACE | POWER, forward: 100, ..Input::default() };
            let at = field.middle.plus(Pos::new(0, 0, 1100 + (n - 40).clamp(0, 30) * away));
            field.follow(&mut fight.fighters[1], at, 0);
            events.extend(field.step(&mut fight, &r, &Land(0), &Built(vec![]), &|_, _| Reach::Wounds, &[a, b]));
            let stands = field.stands(&fight.fighters[1]).0;
            assert!(stands.distance(at) <= 60, "{stands:?} {at:?}");
            assert!(fight.fighters[1].phase == FREE || fight.fighters[1].life < 100_000);
        }
        assert!(events.iter().all(|e| e.by == 0), "{events:?}");
        (events.into_iter().map(|e| e.what).collect::<Vec<_>>(), fight)
    };
    let (events, fight) = run(0);
    assert_eq!(events, [What::Wound]);
    assert!(fight.fighters[1].life < 100_000 && fight.fighters[1].alive);
    assert_eq!(run(80).0, []);
}

/// Drawing and putting away: not in the middle of something, and afterwards the sword does what it always does.
#[test]
fn a_sword_is_not_put_away_in_the_middle_of_something() {
    let r = rules();
    let mut fight = Fight::duel(&r);
    let mut rng = Rng::new(12, "sheathe");
    let mut input = [Input::default(); 2];
    let (mut done, mut refused) = (0, 0);
    for n in 0..6000 {
        for (i, input) in input.iter_mut().enumerate() {
            *input = Input { face: facing(&fight.fighters, i), seen: fight.step, ..wild(&mut rng, *input) };
            if fight.fighters[i].bare && rng.below(40) == 0 {
                fight.draw(i);
                assert_eq!((fight.fighters[i].bare, fight.fighters[i].phase), (false, RECOVER));
            }
            if rng.below(20) == 0 && !fight.fighters[i].bare {
                let (f, blows) = (fight.fighters[i], fight.blows.len());
                let good = fight.sheathe(i);
                assert!(!good || f.phase == FREE && f.guard <= 0 && f.alive && blows == 0, "{n}");
                (done, refused) = (done + usize::from(good), refused + usize::from(!good));
            }
        }
        let bare = [0, 1].map(|i| fight.fighters[i].bare);
        for e in fight.step(&r, &Around::level(&[]), &input) {
            assert!(!bare[e.by] || e.what == What::Clash, "{e:?}");
            assert!(e.what != What::Clash || bare == [false; 2], "{e:?}");
        }
        if fight.fighters.iter().any(|f| !f.alive) {
            let step = fight.step;
            fight = Fight { step, ..Fight::duel(&r) };
        }
        fight = Fight::from_bytes(&fight.to_bytes()).unwrap();
    }
    assert!(done > 10 && refused > 10, "{done} {refused}");
}

/// Two pairs in one fight or each in its own, taken apart and put together again and again, also with another middle:
/// it is always the same fight, with every blow that was under way.
#[test]
fn fights_come_together_and_part() {
    let r = Field::rules(rules());
    let start = |x: i64| {
        let mut fight = Fight::default();
        fight.join(stands(&r, 1, x, 0, 0));
        fight.join(stands(&r, 2, x, 1200, 180_000));
        fight
    };
    let (mut one, mut two) = (start(-8000), start(8000));
    let mut both = Fight::gather(
        0,
        &[(&one, 0, V3::default()), (&one, 1, V3::default()), (&two, 0, V3::default()), (&two, 1, V3::default())],
    );
    // where they are now: in one fight, or in two with a middle of their own
    let mut parted: Option<(Fight, Fight)> = None;
    let far = v(50_000 * MM, 3000 * MM, -70_000 * MM);
    let back = v(-far.x, -far.y, -far.z);
    let (mut crowds, mut rng) = ([Crowd::new(5), Crowd::new(6)], Rng::new(5, "parts"));
    let (mut events, mut moves, mut under_way) = (0, 0, 0);
    for _ in 0..3000 {
        let inputs = [crowds[0].input(&one.fighters, one.step), crowds[1].input(&two.fighters, two.step)];
        let level = |_: V3| (0, true);
        let raised = |_: V3| (3000 * MM, true);
        let mut expected = one.step(&r, &Around { walls: &[], land: &level, reach: &|_, _| Reach::Wounds }, &inputs[0]);
        expected.extend(two.step(&r, &Around { walls: &[], land: &level, reach: &|_, _| Reach::Wounds }, &inputs[1]));
        let mut got = match &mut parted {
            None => both.step(&r, &Around { walls: &[], land: &level, reach: &|_, _| Reach::Wounds }, &inputs.concat()),
            Some((a, b)) => {
                let mut got =
                    a.step(&r, &Around { walls: &[], land: &level, reach: &|_, _| Reach::Wounds }, &inputs[0]);
                got.extend(b.step(&r, &Around { walls: &[], land: &raised, reach: &|_, _| Reach::Wounds }, &inputs[1]));
                got
            }
        };
        assert_eq!(got.len(), expected.len());
        let key = |e: &Event| (e.what as u8, e.step, e.damage);
        got.sort_by_key(key);
        expected.sort_by_key(key);
        assert!(got.iter().map(key).eq(expected.iter().map(key)));
        events += got.len();
        if rng.below(15) == 0 || one.blows.len() + two.blows.len() > 0 {
            moves += 1;
            under_way += one.blows.len() + two.blows.len();
            let zero = V3::default();
            parted = match parted {
                None => {
                    let step = both.step;
                    Some((
                        Fight::gather(step, &[(&both, 0, zero), (&both, 1, zero)]),
                        Fight::gather(step, &[(&both, 2, far), (&both, 3, far)]),
                    ))
                }
                Some((a, b)) => {
                    both = Fight::gather(a.step, &[(&a, 0, zero), (&a, 1, zero), (&b, 0, back), (&b, 1, back)]);
                    None
                }
            };
        }
        let now = match &parted {
            None => both.fighters.clone(),
            Some((a, b)) => {
                let moved = |f: &Fighter| Fighter { x: f.x + back.x, floor: f.floor + back.y, z: f.z + back.z, ..*f };
                a.fighters.iter().copied().chain(b.fighters.iter().map(moved)).collect()
            }
        };
        assert_eq!(now, [one.fighters.clone(), two.fighters.clone()].concat());
        for fight in parted.iter().flat_map(|(a, b)| [a, b]).chain(parted.is_none().then_some(&both)) {
            assert_eq!(Fight::from_bytes(&fight.to_bytes()).as_ref(), Ok(fight));
        }
    }
    assert!(events > 30 && moves > 50 && under_way > 20, "{events} {moves} {under_way}");
}

/// The same place of the world in two fields.
#[test]
fn a_field_can_move() {
    let r = Field::rules(rules());
    let (a, b) = (
        Field { middle: Pos::new(1000, 200, -3000), scale: 1 },
        Field { middle: Pos::new(-40_000, 900, 60_000), scale: 1 },
    );
    let at = Pos::new(-9000, 400, 20_000);
    let [mut x, mut y] = [Fighter::new(&r, 0); 2];
    assert!(a.put(&mut x, at, 7) && b.put(&mut y, at, 7));
    let by = a.shift(&b);
    assert_eq!((x.x + by.x, x.floor + by.y, x.z + by.z), (y.x, y.floor, y.z));
}

/// On a finer land, too, whoever stands at a wall stands at it in the next field, to the last 1/100 mm.
#[test]
fn a_wall_is_where_it_was_in_every_field() {
    let r = Field::rules(rules());
    for scale in 1..=16 {
        let mut n = 0;
        let mut spot = || {
            n += 1;
            Pos::new(n * 7919i32 % 100_003 - 50_000, n * 31 % 997, n * 104_729 % 99_991 - 50_000)
        };
        for _ in 0..200 {
            let (a, b, at) = (Field::around(spot(), scale), Field::around(spot(), scale), spot());
            let [mut x, mut y] = [Fighter::new(&r, 0); 2];
            assert!(a.put(&mut x, at, 7) && b.put(&mut y, at, 7));
            let by = a.shift(&b);
            assert_eq!((x.x + by.x, x.floor + by.y, x.z + by.z), (y.x, y.floor, y.z), "scale {scale}");
            assert_eq!(b.stands(&y).0, at);
        }
    }
}

/// A field asks for the floor at the height of who stands there, not at its own middle: under a hill may be a mine.
#[test]
fn a_mine_below_does_not_pull_anybody_in() {
    struct Mined;
    impl ff_api::Ground for Mined {
        fn height(&self, _: i32, _: i32) -> i32 {
            9000
        }
        fn floor(&self, at: Pos) -> i32 {
            if at.y < 5000 {
                0
            } else {
                9000
            }
        }
        fn inside(&self, _: i32, _: i32) -> bool {
            true
        }
    }
    let r = Field::rules(rules());
    let field = Field::around(Pos::new(20_000, 4000, 0), 1);
    let (mut fight, at) = (Fight::default(), Pos::new(0, 9000, 0));
    let mut f = Fighter::new(&r, 0);
    assert!(field.put(&mut f, at, 0));
    fight.join(f);
    (0..60).for_each(|_| {
        drop(field.step(&mut fight, &r, &Mined, &Built(vec![]), &|_, _| Reach::Wounds, &[Input::default()]))
    });
    assert_eq!(field.stands(&fight.fighters[0]).0, at);
}

/// However far somebody without a sword is moved in one step, their fight can be saved and read again.
#[test]
fn whoever_is_put_somewhere_can_be_saved() {
    let field = Field { middle: Pos::new(0, 0, 0), scale: 1 };
    for far in (0..1000).step_by(7).chain([5000, 200_000]) {
        let mut f = Fighter { bare: true, ..Fighter::default() };
        field.follow(&mut f, Pos::new(-far, 0, far), 0);
        assert_eq!(Fighter::from_bytes(&f.to_bytes()), Ok(f), "{far} mm");
        assert_eq!(f.vx != 0, (1..=300).contains(&far));
    }
}

fn gear(weapon: &str, make: &str) -> Gear {
    let number = |all: &[&str], name| all.iter().position(|n| *n == name).unwrap() as u8;
    Gear { weapon: number(&WEAPONS, weapon), armour: [number(&MAKES, make).into(); 3], ..Gear::default() }
}

/// Two computer fighters of equal skill, for at most a minute. Each comes as near as the own weapon needs, strikes from
/// a side by chance, and of the blows coming in reads two in three. 0 or 1 won, who has more life left otherwise.
fn bout(r: &Rules, seed: u64, kit: [Gear; 2]) -> Option<usize> {
    let mut rng = Rng::new(seed, "bout");
    let mut duel = Fight::duel(r);
    (0..2).for_each(|k| duel.arm(k, kit[k]));
    // until when the own plan holds, from where to strike, thrust or not, and the guard against what is coming
    let mut plan = [(0, 0, false); 2];
    let mut read: [Option<i64>; 2] = [None; 2];
    for n in 0..60 * 60 {
        let mut input = [Input::default(); 2];
        for (k, i) in input.iter_mut().enumerate() {
            let (me, other) = (duel.fighters[k], duel.fighters[1 - k]);
            if other.phase != WIND && other.phase != SWING {
                read[k] = None;
            } else if read[k].is_none() {
                read[k] = Some(if rng.below(3) == 0 { between(&mut rng, -180, 180) * 1000 } else { -other.side });
            }
            if n >= plan[k].0 {
                plan[k] = (n + between(&mut rng, 40, 90), between(&mut rng, -150, 150) * 1000, rng.below(3) == 0);
            }
            let (until, place, stab) = plan[k];
            let guard = read[k].filter(|_| me.phase != WIND && me.phase != SWING);
            (i.yaw, i.pitch) = hand(guard.unwrap_or(place));
            let gap = hyp(me.x - other.x, me.z - other.z) / MM;
            let near = r.weapon(&me).length + 350;
            i.buttons = match guard {
                Some(_) => BRACE,
                None if until - n > 20 && gap < near + 300 => POWER,
                None => 0,
            };
            i.reach = i8::from(stab);
            i.face = facing(&duel.fighters, k);
            i.forward = if gap > near { 80 } else { 0 };
            i.seen = duel.step + 1;
        }
        duel.step(r, &Around::level(&[]), &input);
        if let Some(fallen) = (0..2).find(|k| !duel.fighters[*k].alive) {
            return Some(1 - fallen);
        }
    }
    let life = [0, 1].map(|k| duel.fighters[k].life);
    (life[0] != life[1]).then_some(usize::from(life[1] > life[0]))
}

/// Of `of` bouts, the share that the first kit wins, in percent. They change places, so that none of them helps.
fn share(r: &Rules, a: Gear, b: Gear, of: u64) -> u64 {
    let won = |seed: u64| {
        let place = (seed % 2) as usize;
        let kit = if place == 0 { [a, b] } else { [b, a] };
        match bout(r, seed, kit) {
            Some(who) => u64::from(who == place) * 2,
            None => 1,
        }
    };
    {
        // the bouts know nothing of each other
        let part = |n: u64| (0..of).filter(|s| s % 4 == n).map(won).sum::<u64>();
        let all = std::thread::scope(|s| [0, 1, 2, 3].map(|n| s.spawn(move || part(n))).map(|t| t.join().unwrap()));
        all.iter().sum::<u64>() * 50 / of
    }
}

/// `cargo test -p ff-combat duel_table -- --ignored --nocapture`. What computer fighters find, not what people will.
#[test]
#[ignore = "a measurement, printed"]
fn duel_table() {
    let r = rules();
    // these fighters know nothing of shooting and spells
    let blades = ["weapon", "axe", "mace", "dagger", "fists", "shield"];
    println!("share won by the row, both in work clothes: {blades:?}");
    for a in blades {
        let row: Vec<_> = blades.iter().map(|b| share(&r, gear(a, "work"), gear(b, "work"), 100)).collect();
        println!("{a:>7} {row:?}");
    }
    println!("share won by the row against a longsword in: {MAKES:?}, both wearing it");
    for a in blades {
        let row: Vec<_> = MAKES.iter().map(|m| share(&r, gear(a, m), gear("weapon", m), 100)).collect();
        println!("{a:>7} {row:?}");
    }
}

/// `cargo test --release -p ff-combat parts_table -- --ignored --nocapture`: the same for what a sword is made of, against
/// a steel one without anything.
#[test]
#[ignore = "a measurement, printed"]
fn parts_table() {
    use crate::{worn_as, Parts, Plies, CLOTHS, FITTINGS, GRIPS, HAFTS, HEADS, LINES, METALS, SHELLS, WRAPS};
    let r = rules();
    let made = |parts| Gear { fine: true, parts, ..gear("weapon", "work") };
    let none = Parts::default();
    let mut all: Vec<(String, Gear, Gear)> = vec![];
    let mut add = |name: String, parts| all.push((name, made(parts), made(none)));
    (0..).zip(HEADS).for_each(|(head, name)| add(format!("head {name}"), Parts { head, ..none }));
    (0..).zip(GRIPS).for_each(|(grip, name)| add(format!("grip {name}"), Parts { grip, ..none }));
    (0..).zip(HAFTS).for_each(|(haft, name)| add(format!("haft {name}"), Parts { haft, ..none }));
    (0..).zip(WRAPS).for_each(|(wrap, name)| add(format!("wrap {name}"), Parts { wrap, ..none }));
    (0..).zip(FITTINGS).for_each(|(fitting, name)| add(format!("fitting {name}"), Parts { fitting, ..none }));
    (0..).zip(METALS).for_each(|(metal, name)| add(format!("broad {name}"), Parts { fitting: 3, metal, ..none }));
    // what somebody would pick who has everything
    for head in [5, 6, 11] {
        for (grip, haft, wrap, fitting, metal) in
            [(1, 0, 5, 3, 7), (3, 1, 7, 3, 5), (2, 3, 6, 2, 7), (2, 0, 5, 1, 7), (3, 3, 6, 1, 5), (0, 4, 7, 3, 7)]
        {
            let parts = Parts { head, grip, haft, wrap, fitting, metal };
            add(format!("best {head} {grip}{haft}{wrap}{fitting}{metal} {}", r.class(parts)), parts);
        }
    }
    let wears = |make, shell, line| Gear {
        armour: [worn_as(make, Plies { shell, line }.packed()); 3],
        ..gear("weapon", "work")
    };
    for (make, names) in [(1, &CLOTHS[..]), (3, &SHELLS[..])] {
        for (shell, name) in (0..).zip(names) {
            all.push((format!("armour {name}"), wears(make, shell, 0), wears(make, 0, 0)));
        }
    }
    (0..).zip(LINES).for_each(|(n, name)| all.push((format!("line {name}"), wears(2, 0, n), wears(2, 0, 0))));
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some((name, a, b)) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    println!("{name:>22} {}", share(&r, *a, *b, 150));
                }
            });
        }
    });
}

#[test]
fn a_weapon_and_armour_change_what_a_blow_takes() {
    let r = rules();
    let kitted = |kit| Fighter { gear: kit, ..Fighter::new(&r, 0) };
    let takes = |weapon, make, stab| {
        let by = Fighter { stab, ..kitted(gear(weapon, "work")) };
        damage(&r, &by, &kitted(gear("weapon", make)), 1)
    };
    // plate turns a cut, lets a thrust past better, and hardly helps against a mace
    let through = |weapon, stab| takes(weapon, "plate", stab) * 100 / takes(weapon, "work", stab);
    assert!(through("weapon", false) < through("weapon", true) && through("weapon", true) < through("mace", false));
    assert!(takes("fists", "work", false) < takes("dagger", "work", false));
    assert!(takes("dagger", "work", false) < takes("weapon", "work", false));
}

#[test]
fn the_gear_is_there_in_remembered_moments_and_not_in_the_bytes() {
    let r = rules();
    let mut duel = Fight::duel(&r);
    (0..30).for_each(|_| drop(duel.step(&r, &Around::level(&[]), &[Input::default(); 2])));
    duel.arm(0, gear("axe", "plate"));
    assert!(duel.past.iter().all(|then| then[0].gear == duel.fighters[0].gear));
    let mut bytes = vec![];
    duel.put(&mut bytes);
    let mut read = Fight::get(&mut Reader::new(&bytes)).unwrap();
    assert_eq!(read.fighters[0].gear, Gear::default());
    read.arm(0, gear("axe", "plate"));
    assert!(read == duel);
}

/// The first one strikes or thrusts at the second with this weapon, who does what is said. The fight a moment after
/// the first result, and that result.
fn meets(r: &Rules, by: &str, on: &str, stab: bool, buttons: u8, face: i32) -> (Fight, Option<Event>) {
    let mut duel = Fight::duel(r);
    duel.arm(0, gear(by, "work"));
    duel.arm(1, gear(on, "work"));
    let mm = r.weapon(&duel.fighters[0]).length / 2 + 550;
    (duel.fighters[0].z, duel.fighters[1].z) = (-mm * MM / 2, mm * MM / 2);
    let (yaw, pitch) = hand(0);
    let mut first = None;
    for n in 0..160u32 {
        let power = if (90..94).contains(&n) { POWER } else { 0 };
        let a = Input { yaw, pitch, buttons: power, reach: i8::from(stab), seen: n + 1, ..Input::default() };
        // without a guard the weapon hangs aside
        let (yaw, pitch) = if buttons & BRACE != 0 { (yaw, pitch) } else { (10_000, 55_000) };
        let b = Input { yaw, pitch, buttons, face, seen: n + 1, ..Input::default() };
        let events = duel.step(r, &Around::level(&[]), &[a, b]);
        first = first.or(events.into_iter().find(|e| matches!(e.what, What::Wound | What::Block)));
        if first.is_some() {
            break;
        }
    }
    (duel, first)
}

#[test]
fn a_grab_goes_past_a_guard_and_takes_hold_but_not_of_one_who_strikes() {
    let r = rules();
    let what = |stab| meets(&r, "fists", "weapon", stab, BRACE, 180_000);
    assert_eq!(what(false).1.unwrap().what, What::Block, "a guard holds a punch");
    let (duel, grab) = what(true);
    assert_eq!(grab.unwrap().what, What::Wound);
    assert_eq!([0, 1].map(|i| (duel.fighters[i].phase, duel.fighters[i].spent)), [(HOLD, HOLDS), (HOLD, HELD)]);
    assert_eq!(duel.fighters[0].quick, 0, "only a punch leads to a quick one");
    assert!(duel.fighters[1].life > r.life * 850, "it hurts little");
    // whoever comes round has their feet again before the next grab can throw them
    let mut up = Fighter { phase: FREE, t: 0, ..Fighter::new(&r, 1) };
    assert!(!crate::strike::can_be_thrown(&r, &up));
    up.t = r.grab.footing_steps;
    assert!(crate::strike::can_be_thrown(&r, &up));
    for phase in [WIND, SWING, RECOVER, OPEN] {
        assert!(!crate::strike::can_be_thrown(&r, &Fighter { phase, ..up }), "a strike beats a grab");
    }
}

#[test]
fn every_weapon_has_its_own_way() {
    let r = rules();
    let breath = |by, on| {
        let (duel, held) = meets(&r, by, on, false, BRACE, 180_000);
        assert_eq!(held.unwrap().what, What::Block, "{by} on {on}");
        100_000 - duel.fighters[1].stamina
    };
    // an axe breaks guards, a shield spares its owner
    assert!(breath("axe", "weapon") > breath("mace", "weapon"));
    assert!(breath("mace", "weapon") > breath("weapon", "weapon"));
    assert!(breath("weapon", "weapon") > breath("weapon", "shield"));
    // a mace keeps whoever it hits down for longer
    let shaken = |by| {
        let (duel, hit) = meets(&r, by, "weapon", false, 0, 180_000);
        assert_eq!(hit.unwrap().what, What::Wound, "{by}");
        duel.fighters[1].t
    };
    assert!(shaken("mace") < shaken("weapon"), "{} {}", shaken("mace"), shaken("weapon"));
    // punches that land come one after the other
    let quick = |by| {
        let (duel, hit) = meets(&r, by, "weapon", false, 0, 180_000);
        assert_eq!(hit.unwrap().what, What::Wound, "{by}");
        duel.fighters[0].quick
    };
    assert!(quick("fists") > 0);
    assert_eq!(quick("weapon"), 0);
    // a dagger in the back, and nobody dies from one blow of it
    let harm = |by, face| meets(&r, by, "weapon", false, 0, face).1.unwrap();
    let (front, back) = (harm("dagger", 180_000), harm("dagger", 0));
    assert!(back.damage > front.damage && back.damage <= r.life * 45, "{} {}", front.damage, back.damage);
}

/// Holds strike for so many steps with this weapon and lets go. How it was let go, and the breath that is left.
fn held_for(r: &Rules, weapon: &str, steps: u32) -> (i64, i64, i64) {
    let mut duel = Fight::duel(r);
    duel.arm(0, gear(weapon, "work"));
    for n in 0..=steps {
        let buttons = if n < steps { POWER } else { 0 };
        let a = Input { buttons, seen: n + 1, ..Input::default() };
        duel.step(r, &Around::level(&[]), &[a, Input { seen: n + 1, ..Input::default() }]);
    }
    let f = duel.fighters[0];
    (f.phase, f.spent, f.stamina)
}

#[test]
fn a_bow_and_a_staff_reward_the_patient_until_the_arms_tire() {
    use crate::strike::{LOOSED_LONG, LOOSED_QUICK};
    let r = rules();
    let bow = |steps| held_for(&r, "bow", steps);
    assert_eq!(bow(10).0, FREE, "too early: it goes down");
    assert_eq!((bow(30).0, bow(30).1), (RECOVER, LOOSED_QUICK));
    assert_eq!((bow(50).0, bow(50).1), (RECOVER, LOOSED));
    assert_eq!((bow(90).0, bow(90).1), (RECOVER, LOOSED_LONG));
    assert!(bow(90).2 < bow(50).2);
    assert_eq!(bow(500).0, FREE, "nobody holds it for ever");
    let speed = |spent| r.arrow_speed(&Fighter { spent, ..Fighter::default() });
    assert!(speed(LOOSED_QUICK) < speed(LOOSED) && speed(LOOSED) < speed(LOOSED_LONG));
    let gale = |steps| held_for(&r, "gale", steps);
    assert_eq!(gale(50).0, FREE, "half a spell is none");
    assert_eq!((gale(70).1, gale(130).1), (LOOSED, LOOSED_LONG));
    let (plain, deep) = (r.cast(0).unwrap(), r.cast(DEEP).unwrap());
    assert!(deep.radius_mm > plain.radius_mm && deep.salt > plain.salt && r.cast(2 * DEEP).is_none());
}

#[test]
fn old_content_fights_as_before() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
    let mut old = Content::load(&folder).unwrap();
    let new = |id: &str| {
        ["_crush_pct", "_cover_pct", "_beat_steps", "_back_pct", "_flow_steps", "_shake_steps", "_cost_pct"]
            .iter()
            .any(|end| id.starts_with("fight_") && id.ends_with(end))
            || [
                "fight_kick_",
                "fight_duck_",
                "fight_punch_",
                "fight_arm_",
                "fight_ground_",
                "fight_hold_",
                "fight_grab_",
                "fight_spell_deep_",
                "fight_bow_quick_",
                "fight_bow_steady_",
            ]
            .iter()
            .any(|s| id.starts_with(s))
            || id.ends_with("tire_per_s")
    };
    old.balance.retain(|id, _| !new(id));
    let r = Rules::new(&old).unwrap();
    let grab = meets(&r, "fists", "weapon", true, BRACE, 180_000).1.unwrap();
    assert_eq!(grab.what, What::Block);
    assert_eq!(held_for(&r, "bow", 30).0, FREE);
    assert_eq!(held_for(&r, "bow", 560).1, LOOSED);
    assert!(r.weapons.iter().all(|w| (w.crush_pct, w.cost_pct, w.back_pct, w.shake_steps) == (100, 100, 100, 0)));
}

/// Every material changes something wherever it is used, no two of them the same, and all of it fits into saves and
/// messages.
#[test]
fn every_material_makes_a_difference() {
    use crate::{full_wear, worn_as, Parts, Plies, Smithed};
    use crate::{CLOTHS, FITTINGS, GRIPS, HAFTS, HEADS, LINES, METALS, SHELLS, WRAPS};
    use ff_api::GearCode;
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
    let content = Content::load(&folder).unwrap();
    let r = Rules::new(&content).unwrap();
    let goes = |gear: Gear| {
        let mut out = vec![];
        gear.code().put(&mut out);
        let mut r = Reader::new(&out);
        assert_eq!(Gear::from_code(GearCode::get(&mut r).unwrap()), Some(gear));
    };
    type Of = fn(u8) -> Parts;
    let lists: [(usize, Of); 6] = [
        (HEADS.len(), |head| Parts { head, ..Parts::default() }),
        (GRIPS.len(), |grip| Parts { grip, ..Parts::default() }),
        (HAFTS.len(), |haft| Parts { haft, ..Parts::default() }),
        (WRAPS.len(), |wrap| Parts { wrap, ..Parts::default() }),
        (FITTINGS.len(), |fitting| Parts { fitting, ..Parts::default() }),
        (METALS.len(), |metal| Parts { fitting: 2, metal, ..Parts::default() }),
    ];
    for weapon in [0, 1, 2, 3, 5, 6, 7, 8, 9] {
        let item = content.find_item(crate::fine_item(weapon).unwrap()).unwrap();
        for (many, of) in lists {
            let mut ways = std::collections::BTreeSet::new();
            for n in 0..many as u8 {
                let parts = of(n);
                assert_eq!(Parts::from_packed(parts.packed()), Some(parts));
                let gear = Gear { weapon, armour: [worn_as(3, 40), 2, 1], fine: true, parts, ..Gear::default() };
                goes(gear);
                let shown = r.shown(&content, Smithed::Weapon(weapon), parts.packed()).unwrap();
                assert!((1..=5).contains(&shown.tier) && full_wear(&content, item, parts.packed()) > 9);
                assert!(Smithed::Weapon(weapon).cost(&content, parts.packed()).is_some());
                ways.insert(format!("{:?}", shown));
            }
            // a staff and a bow care less for some of it, but a head always counts
            assert!(ways.len() == many || weapon >= 5 && ways.len() * 2 >= many, "{weapon}: {} of {many}", ways.len());
        }
    }
    for (make, shells) in [(1, CLOTHS.len()), (2, SHELLS.len()), (3, SHELLS.len())] {
        let mut ways = std::collections::BTreeSet::new();
        for (shell, line) in (0..shells as u8).flat_map(|s| (0..LINES.len() as u8).map(move |l| (s, l))) {
            let plies = Plies { shell, line };
            assert_eq!(Plies::from_packed(make, plies.packed()), Some(plies));
            goes(Gear { armour: [worn_as(make, plies.packed()); 3], ..Gear::default() });
            let what = Smithed::Armour { part: 1, make };
            assert!(what.cost(&content, plies.packed()).is_some());
            let shown = r.shown(&content, what, plies.packed()).unwrap();
            assert!(shown.facts.iter().all(|(_, n)| *n < 100));
            ways.insert(format!("{shown:?}"));
        }
        assert!(ways.len() * 10 >= shells * LINES.len() * 9, "{make}: {}", ways.len());
    }
    // the weight says what it becomes: short sky steel, plain steel, and a long shaft with gold on it
    let class = |parts| r.class(parts);
    let (light, heavy) =
        (Parts { head: 6, grip: 3, ..Parts::default() }, Parts { grip: 2, fitting: 2, metal: 7, ..Parts::default() });
    assert_eq!((class(light), class(Parts::default()), class(heavy)), (0, 1, 2));
    assert_eq!(
        (Parts::from_packed(1 << 17), Parts::from_packed(1 << 14), Plies::from_packed(1, 9 << 3)),
        (None, None, None)
    );
    // a plain weapon has no parts
    assert_eq!(Gear::from_code(GearCode([1, 0, 0, 0, 1])), None);
}

/// Pieces and gear from before there were so many materials are read as they were written.
#[test]
fn the_older_form_is_still_read() {
    use ff_api::GearCode;
    let old = Gear::from_code(GearCode::get(&mut Reader::new(&[0x81, 0x33, 0x17, 0x20])).unwrap()).unwrap();
    assert_eq!((old.weapon, old.armour), (1, [3, 7, 0]));
    assert_eq!((old.parts.head, old.parts.grip, old.parts.fitting, old.parts.haft), (3, 1, 2, 0));
}

/// The same as `the_smith_is_told_what_the_server_counts` of `ff-menus`.
#[test]
fn good_work_is_judged() {
    let all = [
        ([85, 128, 128, 128, 128, 128], 100),
        ([0, 0, 255, 0, 255, 0], 0),
        ([70, 128, 134, 120, 128, 140], 79),
        ([120, 118, 138, 128, 128, 128], 63),
        ([85, 0, 0, 0, 0, 0], 25),
    ];
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
    let content = Content::load(&folder).unwrap();
    for (work, good) in all {
        assert_eq!(crate::good_work(&content, work), good, "{work:?}");
    }
}

/// A lining keeps off some of one kind of blow, weighs no less, and changes nothing else.
#[test]
fn a_lining_helps_against_one_kind_of_blow() {
    let r = rules();
    let wears = |line| {
        let mut f = Fighter::new(&r, 1);
        f.gear.armour = [crate::worn_as(2, line); 3];
        f
    };
    let lets = |weapon: u8, stab, line| {
        let mut by = Fighter::new(&r, 0);
        (by.gear.weapon, by.stab) = (weapon, stab);
        r.lets(&by, &wears(line), 1)
    };
    for (line, helps) in [(1, 0), (2, 1), (3, 2)] {
        for (n, (weapon, stab)) in [(0, false), (2, false), (0, true)].into_iter().enumerate() {
            let (with, without) = (lets(weapon, stab, line), lets(weapon, stab, 0));
            assert_eq!(with < without, n == helps, "lining {line} against {n}: {with} of {without}");
        }
        assert!(r.light(&wears(line)) <= r.light(&wears(0)));
    }
}

/// Somebody who was just put on the ground.
fn floored(r: &Rules) -> Fighter {
    let mut f = Fighter::new(r, 1);
    assert!(knock_down(r, &mut f));
    f
}

/// What they do on the ground if they always press this: how long they lie, what they were seen doing, and the breath
/// it took.
fn lying(r: &Rules, input: Input) -> (i64, [bool; 4], i64, Fighter) {
    let mut duel = Fight::duel(r);
    duel.fighters[1] =
        Fighter { x: duel.fighters[1].x, z: duel.fighters[1].z, body: duel.fighters[1].body, ..floored(r) };
    let (mut did, mut least) = ([false; 4], 100_000);
    for n in 1..1000u32 {
        let f = &duel.fighters[1];
        if f.phase != DOWN {
            return (i64::from(n) - 1, did, 100_000 - least, *f);
        }
        did[f.spent as usize] = true;
        least = least.min(f.stamina);
        duel.step(r, &Around::level(&[]), &[Input::default(), Input { seen: n, face: f.body as i32, ..input }]);
    }
    panic!("nobody stays on the ground")
}

/// Each thing they can do there works, and doing nothing gets them up too.
#[test]
fn whoever_is_on_the_ground_gets_up() {
    let r = rules();
    let g = &r.ground;
    let (idle, did, cost, f) = lying(&r, Input::default());
    assert_eq!((did, cost), ([true, false, false, true], 0));
    assert!(idle <= g.lie_steps + g.rise_steps + 2 && f.steady > 0 && f.phase == FREE, "{idle}");
    let (covered, did, cost, _) = lying(&r, Input { buttons: BRACE, ..Input::default() });
    assert_eq!((did, cost), ([true, true, false, true], 0));
    assert!(covered <= idle + 1);
    for input in [Input { buttons: POWER, ..Input::default() }, Input { forward: 100, ..Input::default() }] {
        let (soon, did, cost, _) = lying(&r, input);
        assert_eq!((did, cost), ([true, false, false, true], g.rise_cost * 1000));
        assert!(soon < idle && soon > g.stun_steps, "{soon} {idle}");
    }
    let start = Fight::duel(&r).fighters[1];
    let (_, did, cost, f) = lying(&r, Input { buttons: DODGE, left: 100, ..Input::default() });
    assert_eq!((did, cost), ([true, false, true, true], g.roll_cost * 1000));
    assert!(hyp(f.x - start.x, f.z - start.z) > 500 * MM);
}

/// The ground is in the bytes of a save, and a fighter who was never there has the same bytes as before.
#[test]
fn the_ground_is_saved() {
    let r = rules();
    let plain = Fighter::new(&r, 1);
    let f = Fighter { taken: 77, down: 5, ..floored(&r) };
    for bare in [false, true] {
        let f = Fighter { bare, ..f };
        assert_eq!(Fighter::from_bytes(&f.to_bytes()), Ok(f));
        // without the three numbers the last byte says only whether the sword is away
        let short = Fighter { taken: 0, down: 0, ..f }.to_bytes();
        assert_eq!(short.last(), Some(&u8::from(bare)));
    }
    let mut wrong = plain.to_bytes();
    *wrong.last_mut().unwrap() = 4;
    assert!(Fighter::from_bytes(&wrong).is_err());
    *wrong.last_mut().unwrap() = 2;
    assert!(Fighter::from_bytes(&wrong).is_err());
}

/// One fall takes no more than its share, covering up helps, and nothing puts them back down at once.
#[test]
fn the_fallen_are_protected() {
    let r = rules();
    let by = Fighter::new(&r, 0);
    let mut f = floored(&r);
    let open = damage(&r, &by, &f, 1);
    assert!(open > 0 && damage(&r, &by, &Fighter { spent: COVERS, ..f }, 1) < open);
    for _ in 0..50 {
        let d = damage(&r, &by, &f, 1);
        assert!(!wound(&r, &mut f, 1, d, V3 { x: 0, y: 0, z: 1 }));
    }
    assert_eq!(f.life, r.life * 1000 * (100 - r.ground.most_pct) / 100);
    // not put down twice, nor staggered, while they find their feet
    let mut up = Fighter { phase: FREE, steady: 10, ..f };
    assert!(!knock_down(&r, &mut f) && !knock_down(&r, &mut up) && !can_be_thrown(&r, &up));
    up.steady = 0;
    assert!(knock_down(&r, &mut up));
    // a world from before has no ground to fall on
    let mut old = rules();
    old.ground = Default::default();
    assert!(!knock_down(&old, &mut Fighter::new(&old, 1)));
}

/// Three who take turns can't keep anybody down: between two falls there is always time to act.
#[test]
fn nobody_is_kept_down_by_several() {
    let r = rules();
    let mut fight = Fight::default();
    for team in [0, 1, 1, 1] {
        fight.join(Fighter::new(&r, team));
    }
    fight.fighters[0].life = 1;
    let (mut falls, mut free, mut shortest) = (0, 0, i64::MAX);
    for n in 1..6000u32 {
        fight.fighters[0].life = r.life * 1000;
        // whoever's turn it is throws them, at every step
        let (a, b) = fight.fighters.split_at_mut(1);
        a[0].stamina = 0;
        let was = a[0].phase;
        let by = &mut b[n as usize % 3];
        let could = can_be_thrown(&r, &a[0]);
        landed(
            &r,
            &mut Fighter { gear: Gear { weapon: FISTS, ..by.gear }, ..*by },
            &mut a[0],
            Some(could),
            V3 { x: 1, y: 0, z: 0 },
        );
        if was != DOWN && a[0].phase == DOWN {
            if falls > 0 {
                shortest = shortest.min(free);
            }
            (falls, free) = (falls + 1, 0);
        }
        free += i64::from(a[0].phase == FREE);
        let inputs = [Input { seen: n, ..Input::default() }; 4];
        fight.step(&r, &Around::level(&[]), &inputs);
    }
    assert!(falls > 5 && shortest >= r.ground.steady_steps, "{falls} {shortest}");
}

/// Two at this distance who do this all the time, `steps` long. Gives the fight and everything that happened.
fn joined(r: &Rules, role: i64, inputs: [Input; 2], steps: u32, walls: &[Wall]) -> (Fight, Vec<Event>, u32) {
    let mut duel = Fight::duel(r);
    for (k, other) in [(0, 2), (1, 1)] {
        let f = &mut duel.fighters[k];
        f.gear.weapon = FISTS;
        f.z = [-240, 240][k] * MM;
        f.enter(HOLD);
        (f.spent, f.with) = (role + k as i64, other);
    }
    let mut all = vec![];
    for n in 1..=steps {
        let input = [0, 1].map(|k| Input { seen: n, ..inputs[k] });
        all.extend(duel.step(r, &Around::level(walls), &input));
        if duel.fighters[0].phase != HOLD {
            return (duel, all, n);
        }
    }
    (duel, all, steps)
}

fn does(buttons: u8) -> Input {
    Input { buttons, ..Input::default() }
}

/// Nobody is held for longer than the rules say, whatever they do or don't do, and every way out of it works.
#[test]
fn every_hold_has_an_end() {
    let r = rules();
    let h = &r.hold;
    for (role, most) in [(HOLDS, h.most_steps), (CARRIES, h.carry_steps), (PINS, h.pin_steps)] {
        let (duel, _, n) = joined(&r, role, [Input::default(); 2], 1000, &[]);
        assert!(i64::from(n) <= most + 1, "{role} {n}");
        assert!(duel.fighters[1].phase != HOLD && duel.fighters.iter().all(|f| f.with == 0));
        // getting free is quicker than waiting, and only takes longer from somebody who tightens the hold
        let (_, _, free) = joined(&r, role, [Input::default(), does(DODGE)], 1000, &[]);
        let (_, _, tight) = joined(&r, role, [does(BRACE), does(DODGE)], 1000, &[]);
        assert!(i64::from(free) <= h.rest_steps + h.free_steps + 1 && free < n, "{role} {free} {n}");
        assert!(tight > free && tight <= n + 1, "{role} {tight}");
    }
    // whoever gets free can't be taken again at once, and the other one stands open
    let (duel, ..) = joined(&r, HOLDS, [Input::default(), does(DODGE)], 1000, &[]);
    assert!(duel.fighters[1].steady > 0 && duel.fighters[0].phase == OPEN);
    // one who is gone holds nobody
    let (mut duel, ..) = joined(&r, HOLDS, [Input::default(); 2], 5, &[]);
    duel.leave(0);
    duel.step(&r, &Around::level(&[]), &[]);
    assert_eq!((duel.fighters[1].phase, duel.fighters[1].with), (FREE, 0));
}

/// What can be done in a hold, and what the other one has against it.
#[test]
fn a_hold_is_a_contest() {
    let r = rules();
    let lost = |f: &Fighter| r.life * 1000 - f.life;
    let (punched, ..) = joined(&r, HOLDS, [does(POWER), Input::default()], 100, &[]);
    let (covered, ..) = joined(&r, HOLDS, [does(POWER), does(BRACE)], 100, &[]);
    let (kneed, ..) = joined(&r, HOLDS, [Input { reach: 1, ..does(POWER) }, Input::default()], 100, &[]);
    assert!(lost(&covered.fighters[1]) > 0 && lost(&covered.fighters[1]) < lost(&punched.fighters[1]));
    assert!(lost(&kneed.fighters[1]) > 0 && kneed.fighters[1].stamina < punched.fighters[1].stamina);
    // the held one strikes back just as well
    assert!(lost(&joined(&r, HOLDS, [Input::default(), does(POWER)], 100, &[]).0.fighters[0]) > 0);
    // a takedown, and bracing against it
    let steps = (r.hold.rest_steps + r.hold.fell_steps + 2) as u32;
    let (down, ..) = joined(&r, HOLDS, [does(DODGE), Input::default()], steps, &[]);
    assert_eq!([down.fighters[0].spent, down.fighters[1].spent], [PINS, PINNED]);
    let (stands, ..) = joined(&r, HOLDS, [does(DODGE), does(BRACE)], steps, &[]);
    assert_eq!([stands.fighters[0].spent, stands.fighters[1].spent], [HOLDS, HELD]);
    let (thrown, ..) = joined(&r, HOLDS, [Input { left: 100, ..does(DODGE) }, Input::default()], steps, &[]);
    assert_eq!((thrown.fighters[0].phase, thrown.fighters[1].phase), (FREE, DOWN));
    // turned round
    for role in [HOLDS, PINS] {
        let (turned, ..) = joined(&r, role, [Input::default(), Input { forward: 100, ..does(DODGE) }], 34, &[]);
        assert_eq!([turned.fighters[0].spent, turned.fighters[1].spent], [role + 1, role]);
    }
    // the two go where both push
    let on = Input { forward: 100, ..Input::default() };
    let (pushed, ..) = joined(&r, HOLDS, [on, Input::default()], 60, &[]);
    assert!(pushed.fighters[1].z > 600 * MM && pushed.fighters[0].z > 100 * MM);
    let (even, ..) = joined(&r, HOLDS, [on, on], 60, &[]);
    assert!(even.fighters[0].z.abs() < 400 * MM);
}

/// One hold takes no more than its share of a life, on the feet and on the ground.
#[test]
fn a_hold_kills_nobody_by_itself() {
    let r = rules();
    for role in [HOLDS, PINS] {
        let mut duel = Fight::duel(&r);
        let (start, ..) = joined(&r, role, [Input::default(); 2], 1, &[]);
        (duel.fighters, duel.pairs) = (start.fighters, start.pairs);
        for n in 1..2000u32 {
            duel.fighters[0].stamina = 100_000;
            duel.fighters[1].stamina = 0;
            duel.step(&r, &Around::level(&[]), &[Input { seen: n, ..does(POWER) }, Input { seen: n, ..does(0) }]);
            if duel.fighters[0].phase != HOLD {
                break;
            }
        }
        let least = r.life * 1000 * (100 - r.ground.most_pct) / 100;
        assert!(duel.fighters[1].life >= least && duel.fighters[1].life < r.life * 1000, "{}", duel.fighters[1].life);
    }
}

/// What comes of a run: the other one's readiness, breath, side, weight and the slope all count.
#[test]
fn a_run_depends_on_both() {
    let r = rules();
    let by = Fighter { gear: Gear { weapon: FISTS, ..Gear::default() }, stab: true, ..Fighter::new(&r, 0) };
    let on = Fighter::new(&r, 1);
    let of = |by: &Fighter, on: &Fighter, speed| rush(&r, by, on, speed);
    let fast = r.hold.drive_mm_s + 400;
    assert_eq!(of(&by, &on, fast), Rush::Drives);
    assert_eq!(of(&by, &on, r.hold.drive_mm_s - 100), Rush::Stumbles);
    assert_eq!(of(&by, &on, r.hold.fell_mm_s), Rush::Fells);
    assert_eq!(of(&by, &Fighter { guard: 20, ..on }, fast), Rush::Fails);
    assert_eq!(of(&by, &Fighter { guard: 20, body: 0, ..on }, fast * 11 / 10), Rush::Drives);
    assert_eq!(of(&by, &Fighter { stamina: 0, ..on }, fast), Rush::Fells);
    assert_eq!(of(&Fighter { floor: -400 * MM * 3, ..by }, &on, fast), Rush::Stumbles, "uphill");
    let heavy = Fighter { gear: gear("weapon", "plate"), ..on };
    assert_eq!(of(&by, &heavy, r.hold.drive_mm_s + 50), Rush::Stumbles);
}

/// Somebody who runs at the other one and grabs. Gives the fight when it has come to something.
fn runs_at(r: &Rules, breath: i64, b: Input, walls: &[Wall]) -> (Fight, Vec<Event>) {
    let mut duel = Fight::duel(r);
    duel.fighters[0].gear.weapon = FISTS;
    (duel.fighters[0].z, duel.fighters[1].z) = (-1900 * MM, 0);
    let (yaw, pitch) = hand(0);
    let mut all = vec![];
    for n in 1..200u32 {
        duel.fighters[1].stamina = breath;
        let power = if n < 8 { POWER } else { 0 };
        let a = Input { yaw, pitch, buttons: power, reach: 1, forward: 100, seen: n, ..Input::default() };
        all.extend(duel.step(r, &Around::level(walls), &[a, Input { face: 180_000, seen: n, ..b }]));
        let busy = |f: &Fighter| matches!(f.phase, HOLD | OPEN);
        if duel.fighters.iter().any(busy) {
            break;
        }
    }
    (duel, all)
}

/// The same from the key to the end: carried back, brought down, held off, run past, and ended by a wall.
#[test]
fn running_into_somebody() {
    let r = rules();
    let what = |breath, b: Input| {
        let duel = runs_at(&r, breath, b, &[]).0;
        [0, 1].map(|k| (duel.fighters[k].phase, duel.fighters[k].spent))
    };
    let (yaw, pitch) = hand(0);
    let still = Input { yaw: 10_000, pitch: 55_000, ..Input::default() };
    assert_eq!(what(100_000, still), [(HOLD, CARRIES), (HOLD, CARRIED)]);
    assert_eq!(what(0, still), [(HOLD, PINS), (HOLD, PINNED)]);
    assert_eq!(what(100_000, Input { yaw, pitch, buttons: BRACE, ..still })[0], (OPEN, 0), "they were ready");
    assert_eq!(what(100_000, Input { left: 100, buttons: DODGE, ..still })[0].0, OPEN, "they stepped aside");
    // carried back a short way; a wall ends it before and hurts
    let on = Input { forward: 100, ..Input::default() };
    let carry = |walls: &[Wall]| {
        let (mut duel, _) = runs_at(&r, 100_000, still, walls);
        let (z, life) = (duel.fighters[1].z, duel.fighters[1].life);
        for n in 200..300 {
            duel.step(&r, &Around::level(walls), &[Input { seen: n, ..on }, Input { seen: n, face: 180_000, ..still }]);
            if duel.fighters[0].phase != HOLD {
                break;
            }
        }
        assert_eq!(duel.fighters[1].phase, OPEN);
        (duel.fighters[1].z - z, life - duel.fighters[1].life)
    };
    let (far, hurt) = carry(&[]);
    assert!((700 * MM..2000 * MM).contains(&far) && hurt == 0, "{far} {hurt}");
    let wall = Wall { low: v(-3000 * MM, 0, 900 * MM), high: v(3000 * MM, 3000 * MM, 1200 * MM) };
    let (near, hurt) = carry(&[wall]);
    assert!(near < far && hurt > 0, "{near} {hurt}");
}

/// A blow of somebody else ends a hold, and three who take turns still leave room to act.
#[test]
fn somebody_else_ends_a_hold() {
    let r = rules();
    let (mut duel, ..) = joined(&r, HOLDS, [Input::default(); 2], 3, &[]);
    duel.join(Fighter { x: 900 * MM, ..Fighter::new(&r, 1) });
    wound(&r, &mut duel.fighters[0], 1, 100, V3 { x: 1, y: 0, z: 0 });
    duel.step(&r, &Around::level(&[]), &[]);
    assert!(duel.fighters.iter().all(|f| f.phase != HOLD && f.with == 0));
    // a saved hold goes on as it was, and one whose other half is missing does no harm
    let (mut duel, ..) = joined(&r, PINS, [Input::default(); 2], 9, &[]);
    let mut again = Fight::from_bytes(&duel.to_bytes()).unwrap();
    for (k, f) in duel.fighters.clone().into_iter().enumerate() {
        again.arm(k, f.gear);
    }
    assert_eq!(again.fighters, duel.fighters);
    for n in 0..200 {
        let i = Input { seen: 10 + n, ..does(POWER) };
        duel.step(&r, &Around::level(&[]), &[i; 2]);
        again.step(&r, &Around::level(&[]), &[i; 2]);
    }
    assert_eq!(again.fighters, duel.fighters);
    for with in [0, 1, 7, 64] {
        let (mut odd, ..) = joined(&r, HOLDS, [Input::default(); 2], 3, &[]);
        odd.fighters[0].with = with;
        odd.step(&r, &Around::level(&[]), &[]);
        assert_eq!(odd.fighters[1].phase, FREE);
    }
    // two of a hold are told apart from others when fights are put together
    let (held, ..) = joined(&r, HOLDS, [Input::default(); 2], 3, &[]);
    let none = V3 { x: 0, y: 0, z: 0 };
    let other = Fight { step: held.step, ..Fight::duel(&r) };
    let new = Fight::gather(held.step, &[(&other, 0, none), (&held, 1, none), (&held, 0, none)]);
    assert_eq!(new.fighters.iter().map(|f| f.with).collect::<Vec<_>>(), [0, 3, 2]);
}

/// A grab on somebody who is out of breath puts them on the ground instead of taking hold.
#[test]
fn a_grab_floors_who_is_out_of_breath() {
    let r = rules();
    let mut duel = meets_after(&r, 0);
    assert_eq!(duel.fighters[1].phase, DOWN);
    duel = meets_after(&r, 100_000);
    assert_eq!(duel.fighters[1].phase, HOLD);
}

/// A slow grab against somebody with this much breath, until it has come to something.
fn meets_after(r: &Rules, breath: i64) -> Fight {
    let mut duel = Fight::duel(r);
    duel.fighters[0].gear.weapon = FISTS;
    duel.fighters[1].gear.weapon = FISTS;
    let mm = r.weapon(&duel.fighters[0]).length / 2 + 550;
    (duel.fighters[0].z, duel.fighters[1].z) = (-mm * MM / 2, mm * MM / 2);
    let (yaw, pitch) = hand(0);
    for n in 0..200u32 {
        duel.fighters[1].stamina = breath;
        let power = if (90..94).contains(&n) { POWER } else { 0 };
        let a = Input { yaw, pitch, buttons: power, reach: 1, seen: n + 1, ..Input::default() };
        let b = Input { face: 180_000, yaw: 10_000, pitch: 55_000, seen: n + 1, ..Input::default() };
        duel.step(r, &Around::level(&[]), &[a, b]);
        if matches!(duel.fighters[1].phase, HOLD | DOWN) {
            break;
        }
    }
    duel
}

/// The dead do nothing more, whatever they had begun.
#[test]
fn the_dead_of_a_hold_do_nothing() {
    let r = rules();
    let (mut duel, ..) = joined(&r, HOLDS, [Input::default(); 2], 1, &[]);
    for f in &mut duel.fighters {
        (f.life, f.act, f.t) = (1, PUNCHES, r.hold.punch_steps);
    }
    let events = duel.step(&r, &Around::level(&[]), &[Input::default(); 2]);
    assert_eq!(events.iter().filter(|e| e.what == What::Death).count(), 1);
    assert_eq!(duel.fighters.iter().filter(|f| f.alive).count(), 1);
}

/// A fist against a fist at arm's length, held so many steps before it goes. Gives the fight and the blow.
fn punched(r: &Rules, held: u32) -> (Fight, Option<Event>) {
    let mm = r
        .weapon(&{
            let mut f = Fighter::new(r, 0);
            f.gear.weapon = FISTS;
            f
        })
        .length
        / 2
        + 550;
    punched_from(r, held, mm)
}
fn punched_from(r: &Rules, held: u32, mm: i64) -> (Fight, Option<Event>) {
    let mut duel = Fight::duel(r);
    duel.fighters[0].gear.weapon = FISTS;
    duel.fighters[1].gear.weapon = FISTS;
    (duel.fighters[0].z, duel.fighters[1].z) = (-mm * MM / 2, mm * MM / 2);
    let (yaw, pitch) = hand(90000);
    for n in 1..300u32 {
        // the arm is brought to its side first
        let power = if n > 90 && n <= 90 + held { POWER } else { 0 };
        let a = Input { yaw, pitch, buttons: power, seen: n, ..Input::default() };
        let b = Input { face: 180_000, yaw: 10_000, pitch: 55_000, seen: n, ..Input::default() };
        let events = duel.step(r, &Around::level(&[]), &[a, b]);
        if let Some(e) = events.into_iter().find(|e| e.what == What::Wound) {
            return (duel, Some(e));
        }
    }
    (duel, None)
}

/// A punch that is held back hits harder and takes longer to come back from, and one to the body takes breath.
#[test]
fn punches_differ() {
    let r = rules();
    let (quick, a) = punched(&r, 4);
    let (heavy, b) = punched(&r, 60);
    let (a, b) = (a.unwrap(), b.unwrap());
    assert!(b.damage > a.damage, "{} {}", a.damage, b.damage);
    assert!(b.step > a.step);
    assert_eq!((quick.fighters[0].act, heavy.fighters[0].act), (0, 1));
    if matches!(a.part, Some(1 | 2)) {
        assert!(quick.fighters[1].stamina < 100_000);
    }
}

/// From below into one who is down low, from above held back, and with the elbow when close: each takes more.
#[test]
fn uppercut_overhand_and_elbow() {
    let r = rules();
    let mut duel = Fight::duel(&r);
    duel.fighters[0].gear.weapon = FISTS;
    let [mut by, mut on] = [duel.fighters[0], duel.fighters[1]];
    (by.x, by.z, on.x, on.z) = (0, 0, 0, 1000 * MM);
    let takes = |by: &Fighter, on: &Fighter| damage(&r, by, on, 1);
    let mut low = on;
    low.low = r.duck.steps;
    by.side = 90_000;
    let plain = takes(&by, &on);
    assert_eq!(takes(&by, &low), plain, "a hook is no uppercut");
    by.side = 180_000;
    assert_eq!(takes(&by, &on), plain, "nor does one from below take more of who stands");
    assert!(takes(&by, &low) > plain);
    let mut heavy = by;
    (heavy.side, heavy.act, heavy.phase) = (0, 1, SWING);
    let mut straight = heavy;
    straight.side = 90_000;
    assert!(takes(&heavy, &on) > takes(&straight, &on));
    let close = r.arm.elbow_mm * MM;
    let mut struck = on;
    struck.z = close;
    assert!(crate::strike::elbow(&r, (0, 0), &struck));
    struck.z += MM;
    assert!(!crate::strike::elbow(&r, (0, 0), &struck));
}

/// The same punch from so close that it is the elbow takes more breath in a fight.
#[test]
fn the_elbow_takes_breath() {
    let mut r = rules();
    let (far, a) = punched_from(&r, 4, 325);
    r.arm.elbow_mm = 0;
    let (without, b) = punched_from(&r, 4, 325);
    assert_eq!((a.unwrap().damage, far.fighters[1].life), (b.unwrap().damage, without.fighters[1].life));
    assert!(far.fighters[1].stamina < without.fighters[1].stamina);
}

/// A heavy punch from above holds the arm up longer, also for one who wants to strike again at once.
#[test]
fn an_overhand_is_slow_to_follow() {
    let r = rules();
    let next = |side| {
        let mut f = Fight::duel(&r).fighters[0];
        f.gear.weapon = FISTS;
        (f.phase, f.side, f.act, f.spent, f.t) = (RECOVER, side, 1, 1, 0);
        let hit = Input { buttons: POWER, ..Input::default() };
        (1..200).find(|n| {
            crate::strike::decide(&r, &mut f, &Input { seen: *n, ..hit });
            f.phase == WIND
        })
    };
    assert!(next(0).unwrap() > next(90_000).unwrap());
}

/// Armour weighs: plate is slower to get going than work clothes.
#[test]
fn armour_slows_the_start() {
    let r = rules();
    let after = |make| {
        let mut duel = Fight::duel(&r);
        duel.fighters[0].gear = gear("weapon", make);
        let z = duel.fighters[0].z;
        for n in 1..=8u32 {
            duel.step(&r, &Around::level(&[]), &[Input { forward: -100, seen: n, ..Input::default() }]);
        }
        (z - duel.fighters[0].z).abs()
    };
    assert!(after("plate") < after("work"));
}

/// Ducking lets a high blow pass and leaning takes the head out of line, both at a price.
#[test]
fn ducking_and_leaning() {
    let r = rules();
    let after = |input: Input, n: u32| {
        let mut duel = Fight::duel(&r);
        for seen in 1..=n {
            duel.step(&r, &Around::level(&[]), &[Input { seen, ..input }]);
        }
        duel.fighters[0]
    };
    let stood = after(Input::default(), 40);
    let low = after(Input { buttons: DUCK, ..Input::default() }, 40);
    let leaned = after(Input { buttons: DUCK, left: 100, ..Input::default() }, 40);
    let head = |f: &Fighter| f.part(&r, 0).1;
    assert!(head(&low).y < head(&stood).y - 300 * MM);
    assert!(low.stamina < stood.stamina);
    assert_eq!((leaned.x, leaned.z), (stood.x, stood.z), "the feet stay");
    assert!(hyp(head(&leaned).x - head(&stood).x, head(&leaned).z - head(&stood).z) > 200 * MM);
    assert_eq!(after(Input::default(), 40).low, 0);
    assert_eq!(Fighter::from_bytes(&leaned.to_bytes()), Ok(leaned));
}

/// Two an arm's length apart; the first kicks with these buttons while the other does this.
fn kicks(r: &Rules, buttons: u8, other: Input) -> (Fight, Vec<Event>) {
    let mut duel = Fight::duel(r);
    (duel.fighters[0].z, duel.fighters[1].z) = (-500 * MM, 500 * MM);
    // empty hands, or their swords push the two apart before the foot is up
    duel.fighters.iter_mut().for_each(|f| f.gear.weapon = FISTS);
    let mut all = vec![];
    for n in 1..80u32 {
        let a = Input { buttons: if n < 4 { buttons } else { 0 }, seen: n, ..Input::default() };
        all.extend(duel.step(r, &Around::level(&[]), &[a, Input { face: 180_000, seen: n, ..other }]));
    }
    (duel, all)
}

/// A kick hurts a little and makes room, a guard takes most of it, a low one passes the guard, a shove hurts nobody, and
/// out of reach nothing happens.
#[test]
fn kicks_and_the_shove() {
    let r = rules();
    let full = r.life * 1000;
    let stood = kicks(&r, KICK, Input::default()).0;
    assert!(stood.fighters[1].life < full && stood.fighters[1].z > 700 * MM);
    let guard = Input { buttons: BRACE, ..Input::default() };
    let (held, events) = kicks(&r, KICK, guard);
    assert!(held.fighters[1].life > stood.fighters[1].life);
    assert!(events.iter().any(|e| e.what == What::Block));
    let low = kicks(&r, KICK | DUCK, guard).0;
    assert!(low.fighters[1].health[5] + low.fighters[1].health[6] < 12_000);
    let (shoved, _) = kicks(&r, KICK | BRACE, Input::default());
    assert!(shoved.fighters[1].life == full && shoved.fighters[1].z > 700 * MM);
    let mut far = Fight::duel(&r);
    let events = (1..80)
        .flat_map(|n| far.step(&r, &Around::level(&[]), &[Input { buttons: KICK, seen: n, ..Input::default() }]))
        .count();
    assert_eq!(events, 0);
    // it costs breath and one can't follow the other at once
    assert!(stood.fighters[0].stamina < 100_000);
}

/// Two kicks in the same step both land, a wall stops one, and covering up on the ground helps against it.
#[test]
fn kicks_are_fair() {
    let r = rules();
    let both = |walls: &[Wall]| {
        let mut duel = Fight::duel(&r);
        (duel.fighters[0].z, duel.fighters[1].z) = (-500 * MM, 500 * MM);
        duel.fighters.iter_mut().for_each(|f| f.gear.weapon = FISTS);
        for n in 1..40u32 {
            let i = Input { buttons: if n < 4 { KICK } else { 0 }, seen: n, ..Input::default() };
            duel.step(&r, &Around::level(walls), &[i, Input { face: 180_000, ..i }]);
        }
        duel
    };
    let open = both(&[]);
    assert!(open.fighters.iter().all(|f| f.life < r.life * 1000));
    let wall = Wall { low: v(-2000 * MM, 0, -20 * MM), high: v(2000 * MM, 2000 * MM, 20 * MM) };
    assert!(both(&[wall]).fighters.iter().all(|f| f.life == r.life * 1000));
}
