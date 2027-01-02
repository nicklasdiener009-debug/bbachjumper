//! Fights, as C sees them.

use crate::c::{metres, FfPoint};
use crate::layout::c_structs;
use crate::{Client, SwordDoing, Touch};
use ff_api::Event;
use ff_combat::DEEP;
use ff_protocol::PARTS;
use std::ptr::null;

c_structs! {
    LAYOUT

    #[derive(Clone, Copy)]
    pub struct FfSword {
        pub player: u32,
        pub team: u32,
        pub feet: FfPoint,
        pub turn: f32,
        pub yaw: f32,
        pub pitch: f32,
        pub reach: f32,
        pub lift: f32,
        pub doing: u32,
        pub stab: u32,
        pub spent: u32,
        pub since: f32,
        pub length: f32,
        pub side: f32,
        pub own: u32,
        /// 0 longsword, 1 axe, 2 mace, 3 dagger, 4 fists, 5 bow, 6 sword and shield.
        pub weapon: u32,
        /// Head, body, limbs: 0 work clothes, 1 padded, 2 riveted, 3 plate.
        pub armour: [u32; 3],
        pub made: [u32; 6],
        pub shell: [u32; 3],
        pub plates: u32,
    }

    #[derive(Clone, Copy)]
    pub struct FfBlow {
        pub what: u32,
        pub by: u32,
        pub who: u32,
        pub part: i32,
        pub damage: f32,
        /// 1: this screen has shown it already, as `TOUCHED`.
        pub felt: u32,
        pub at: FfPoint,
    }

    #[derive(Clone, Copy)]
    pub struct FfArrow {
        pub by: u32,
        pub reserved: u32,
        pub at: FfPoint,
        /// Where it flies, in metres a second.
        pub way: FfPoint,
    }

    #[derive(Clone, Copy)]
    pub struct FfSpell {
        pub by: u32,
        /// 0 gale, 1 frost, 2 ember, 3 a flask that lies or has burst.
        pub spell: u32,
        /// The middle of the mark, on what it lies on.
        pub at: FfPoint,
        /// How far it reaches, in metres.
        pub radius: f32,
        /// Seconds until it bursts.
        pub left: f32,
    }

    pub struct FfFights {
        pub size: u32,
        pub armed: u32,
        pub swords: *const FfSword,
        pub sword_count: usize,
        pub blows: *const FfBlow,
        pub blow_count: usize,
        pub life: u32,
        pub parts: [u32; 7],
        pub lies: u32,
        pub gets_up_in: f32,
        pub arrows: *const FfArrow,
        pub arrow_count: usize,
        pub spells: *const FfSpell,
        pub spell_count: usize,
        /// Breath of the player, 1 is full.
        pub breath: f32,
        /// The breath that the next strike or shot with this weapon takes. 0 without a weapon.
        pub strike_breath: f32,
        /// Seconds of holding after which a bow or a staff can be let go, and after which it gives the most. Else 0.
        pub hold_least: f32,
        pub hold_most: f32,
        /// For so many seconds more the next strike is a quick one, else 0.
        pub answer: f32,
        pub reserved: u32,
    }
}

/// `FfBlow.what` of a strike that meets something on this screen, before the server's word on it.
const TOUCHED: u32 = 12;
/// The server's word on it comes sooner than this, in seconds, or never.
const WORD_S: f64 = 1.5;

const _: () = assert!(PARTS == 7);

/// An arrow since it left the bow. The client flies it by itself until the server says where it stopped.
struct Flying {
    by: u32,
    at: ff_base::Pos,
    speed: ff_base::Pos,
    seconds: f64,
}

/// A mark that lies and has not burst yet.
struct Mark {
    by: u32,
    spell: u8,
    at: ff_base::Pos,
    seconds_left: f64,
}

/// Longer than this no mark lies.
const MARK_S: f64 = 3.5;

/// Longer than this no arrow is in the air.
const LONGEST_S: f64 = 3.2;

/// What the frame says about fights.
pub struct Swords {
    swords: Vec<FfSword>,
    blows: Vec<FfBlow>,
    flying: Vec<Flying>,
    arrows: Vec<FfArrow>,
    marks: Vec<Mark>,
    spells: Vec<FfSpell>,
    /// What was touched and has no answer yet, and how long ago that was.
    touched: Vec<(Touch, f64)>,
    pub face: Box<FfFights>,
}

impl Default for Swords {
    fn default() -> Self {
        let face = FfFights {
            size: size_of::<FfFights>() as u32,
            armed: 0,
            swords: null(),
            sword_count: 0,
            blows: null(),
            blow_count: 0,
            life: 100,
            parts: [100; 7],
            lies: 0,
            gets_up_in: 0.0,
            arrows: null(),
            arrow_count: 0,
            spells: null(),
            spell_count: 0,
            breath: 1.0,
            strike_breath: 0.0,
            hold_least: 0.0,
            hold_most: 0.0,
            answer: 0.0,
            reserved: 0,
        };
        Self {
            swords: vec![],
            blows: vec![],
            flying: vec![],
            arrows: vec![],
            marks: vec![],
            spells: vec![],
            touched: vec![],
            face: Box::new(face),
        }
    }
}

fn sword(s: &crate::Sword, me: Option<ff_api::PlayerId>, plates: u8) -> FfSword {
    let (doing, stab, spent, length): (u32, bool, u32, u8) = match s.doing {
        SwordDoing::Nothing {} => (0, false, 0, 0),
        SwordDoing::WindsUp { stab, steps } => (1, stab, 0, steps),
        SwordDoing::Strikes { stab, spent } => (2, stab, spent.into(), 0),
        SwordDoing::Recovers {} => (3, false, 0, 0),
        SwordDoing::Reels {} => (4, false, 0, 0),
        SwordDoing::Guards {} => (5, false, 0, 0),
        SwordDoing::StepsAside {} => (6, false, 0, 0),
        SwordDoing::Lies {} => (7, false, 0, 0),
        SwordDoing::Down { how } => (8 + u32::from(how.min(3)), false, 0, 0),
        SwordDoing::Holds { role, act } => (12 + u32::from(role.min(5)), false, act.into(), 0),
        SwordDoing::Kicks { which } => (19 + u32::from(which.min(2)), false, 0, 0),
        SwordDoing::Ducks { lean, guards } => {
            (18 + 4 * u32::from(guards), false, u32::from(lean.unsigned_abs() > 5) + u32::from(lean < -5), 0)
        }
    };
    let seconds = |steps: f64| (steps / ff_base::STEPS_PER_SECOND as f64) as f32;
    FfSword {
        player: s.player.0,
        team: s.team.0.into(),
        feet: metres(s.feet),
        turn: s.turn as f32,
        yaw: s.yaw as f32,
        pitch: s.pitch as f32,
        reach: (s.reach / 1000.0) as f32,
        lift: (s.lift / 1000.0) as f32,
        doing,
        stab: stab.into(),
        spent,
        since: seconds(s.since),
        length: seconds(length.into()),
        side: s.side.into(),
        own: (Some(s.player) == me).into(),
        weapon: s.gear.0[0] & !u32::from(ff_combat::FINE),
        armour: [1, 2, 3].map(|n| ff_combat::make_of(s.gear.0[n] as u16).into()),
        made: ff_combat::Parts::from_packed(s.gear.0[4])
            .map_or([0; 6], |p| [p.head, p.grip, p.fitting, p.haft, p.wrap, p.metal].map(u32::from)),
        shell: [1, 2, 3].map(|n| ff_combat::plies_of(s.gear.0[n] as u16) >> 3),
        plates: plates.into(),
    }
}

impl Swords {
    /// Before the notes of an update.
    pub fn clear(&mut self) {
        self.blows.clear();
    }

    /// Time goes on for the arrows.
    pub fn pass(&mut self, microseconds: u64) {
        let seconds = microseconds as f64 / 1e6;
        self.flying.iter_mut().for_each(|a| a.seconds += seconds);
        self.flying.retain(|a| a.seconds < LONGEST_S);
        self.marks.iter_mut().for_each(|m| m.seconds_left -= seconds);
        // one whose burst was out of earshot goes by itself
        self.marks.retain(|m| m.seconds_left > -0.5);
        self.touched.iter_mut().for_each(|(_, ago)| *ago += seconds);
        self.touched.retain(|(_, ago)| *ago < WORD_S);
    }

    /// What strikes meet right now on this screen. The server's word follows with [`Swords::note`].
    pub fn touch(&mut self, touches: Vec<Touch>) {
        for t in touches {
            let part = t.part.map_or(-1, i32::from);
            let at = metres([t.at.x.into(), t.at.y.into(), t.at.z.into()]);
            self.blows.push(FfBlow { what: TOUCHED, by: t.by.0, who: t.who.0, part, damage: 0.0, felt: 0, at });
            self.touched.push((t, 0.0));
        }
    }

    /// Was this blow shown when it landed, and as what it turned out to be? Its touch is answered either way.
    fn felt(&mut self, what: u32, by: u32, who: u32) -> bool {
        let guard = match what {
            1 => false,
            2 | 3 => true,
            _ => return false,
        };
        let Some(i) = self.touched.iter().position(|(t, _)| t.by.0 == by && t.who.0 == who) else { return false };
        self.touched.remove(i).0.part.is_none() == guard
    }

    /// True if this belongs to a fight.
    pub fn note(&mut self, event: &Event) -> bool {
        let (what, by, who, part, damage, pos) = match *event {
            Event::Loosed { by, pos, speed } => {
                self.flying.push(Flying { by: by.0, at: pos, speed, seconds: 0.0 });
                return true;
            }
            Event::ArrowStopped { by, .. } => {
                if let Some(i) = self.flying.iter().position(|a| a.by == by.0) {
                    self.flying.remove(i);
                }
                return true;
            }
            Event::SpellAimed { by, pos, spell, steps } => {
                let seconds_left = (f64::from(steps) / ff_base::STEPS_PER_SECOND as f64).min(MARK_S);
                self.marks.push(Mark { by: by.0, spell, at: pos, seconds_left });
                (9, by.0, 0, (spell % DEEP).into(), 0, pos)
            }
            Event::SpellBurst { by, pos, spell, met } => {
                if let Some(i) = self.marks.iter().position(|m| m.by == by.0 && m.at == pos) {
                    self.marks.remove(i);
                }
                (10, by.0, u32::from(met), (spell % DEEP).into(), 0, pos)
            }
            Event::Chanting { by, pos } => (8, by.0, 0, -1, 0, pos),
            Event::SpellBroken { by, pos } => {
                // a mark that frost has put out
                self.marks.retain(|m| m.by != by.0 || m.at != pos);
                (11, by.0, 0, -1, 0, pos)
            }
            Event::Struck { by, who, part, damage, pos } => (1, by.0, who.0, part.into(), damage, pos),
            Event::Blocked { by, who, parry, pos } => (2 + u32::from(parry), by.0, who.0, -1, 0, pos),
            Event::Clashed { by, pos } => (4, by.0, 0, -1, 0, pos),
            Event::Fell { who, by } => (5, by.0, who.0, -1, 0, <_>::default()),
            Event::GotUp { who } => (6, 0, who.0, -1, 0, <_>::default()),
            Event::NewBreath { who, life } => (7, 0, who.0, -1, life, <_>::default()),
            _ => return false,
        };
        let at = metres([pos.x.into(), pos.y.into(), pos.z.into()]);
        let felt = self.felt(what, by, who).into();
        self.blows.push(FfBlow { what, by, who, part, damage: damage as f32 / 100.0, felt, at });
        true
    }

    pub fn fill(&mut self, client: &Client) {
        let me = client.view.player;
        let view = &client.view;
        let plates = |p| view.kit.shown(&view.content, p).plates;
        self.swords = client.swords().iter().map(|s| sword(s, me, plates(s.player))).collect();
        let (health, f) = (client.health(), &mut self.face);
        f.armed = self.swords.iter().any(|s| s.own != 0).into();
        (f.breath, f.strike_breath) = client.breath();
        (f.hold_least, f.hold_most) = client.holds();
        f.answer = client.quick_for();
        (f.swords, f.sword_count) = (self.swords.as_ptr(), self.swords.len());
        (f.blows, f.blow_count) = (self.blows.as_ptr(), self.blows.len());
        (f.life, f.parts) = (health.life.into(), health.parts.map(u32::from));
        f.lies = health.lies_until.is_some().into();
        f.gets_up_in = client.gets_up_in() as f32;
        let drop = f64::from(client.arrow_drop_mm_s2());
        let arrow = |a: &Flying| {
            let (t, fall) = (a.seconds, drop * a.seconds);
            let on = |at: i32, speed: i32, sink: f64| f64::from(at) + (f64::from(speed) - sink) * t;
            let at = [on(a.at.x, a.speed.x, 0.0), on(a.at.y, a.speed.y, fall / 2.0), on(a.at.z, a.speed.z, 0.0)];
            let way = [f64::from(a.speed.x), f64::from(a.speed.y) - fall, f64::from(a.speed.z)];
            FfArrow { by: a.by, reserved: 0, at: metres(at), way: metres(way) }
        };
        self.arrows = self.flying.iter().map(arrow).collect();
        let spell = |m: &Mark| FfSpell {
            by: m.by,
            spell: (m.spell % DEEP).into(),
            at: metres([m.at.x.into(), m.at.y.into(), m.at.z.into()]),
            radius: client.spell_radius_mm(m.spell) as f32 / 1000.0,
            left: m.seconds_left.max(0.0) as f32,
        };
        self.spells = self.marks.iter().map(spell).collect();
        // Flasks: one that flies is drawn as a shaft, what lies or has burst as a mark as wide as it reaches.
        // Of a mark `by` says how the cloud looks, and 6 that the flask still lies unbroken.
        let at = |p: ff_base::Pos| metres([p.x.into(), p.y.into(), p.z.into()]);
        for c in &view.kit.clouds {
            if c.state == 0 && c.speed != Default::default() {
                let way = [c.speed.x, c.speed.y, c.speed.z].map(f64::from);
                self.arrows.push(FfArrow { by: 0, reserved: 0, at: at(c.at), way: metres(way) });
            } else {
                let burst = c.state == 2;
                let radius = if burst { c.radius_mm as f32 / 1000.0 } else { 0.25 };
                let look = if burst { u32::from(c.look) } else { 6 };
                self.spells.push(FfSpell { by: look, spell: 3, at: at(c.at), radius, left: 0.0 });
            }
        }
        (f.arrows, f.arrow_count) = (self.arrows.as_ptr(), self.arrows.len());
        (f.spells, f.spell_count) = (self.spells.as_ptr(), self.spells.len());
    }
}
