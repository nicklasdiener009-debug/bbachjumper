//! The hands and the eyes of the player, as C sees them.

use crate::c::{code, numbers, FfLook, FfPiece, FfPoint, Pieces, COPIER, REMOVER, SECTION, TURNS_BACK};
use crate::camera::Seen;
use crate::layout::c_structs;
use crate::{Choice, Client, Eyes, Felt, Fingers, Sight};
use std::ptr::null;

c_structs! {
    LAYOUT

    #[derive(Clone, Copy)]
    pub struct FfFingers {
        pub size: u32,
        pub held: u32,
        pub pressed: u32,
        pub raise: i32,
        pub seconds: f64,
        pub away: u32,
        pub reserved: u32,
    }

    #[derive(Clone, Copy, PartialEq, Debug)]
    pub struct FfFelt {
        pub what: u32,
        pub entity: u32,
        pub why: i32,
        pub on: u32,
    }

    pub struct FfHands {
        pub size: u32,
        pub list: u32,
        pub id: i32,
        pub kept: u32,
        pub fine: u32,
        pub removing: f32,
        pub look: *const FfLook,
        pub felt: *const FfFelt,
        pub felt_count: usize,
        pub left: *const FfPiece,
        pub left_count: usize,
        pub going: *const u32,
        pub going_count: usize,
        pub left_why: i32,
        pub use_would: u32,
        /// The item that `use_would` 2 gathers, -1 for none.
        pub gathers: i32,
        /// The tool that what is there needs and the bag lacks, -1 for none: then `gathers` is only what comes loose.
        pub lacks_tool: i32,
    }

    pub struct FfEyes {
        pub size: u32,
        pub tilt: f32,
        pub haste: f32,
        pub jolt: f32,
        pub place: FfPoint,
    }

    pub struct FfCamera {
        pub size: u32,
        pub behind: u32,
        pub place: FfPoint,
        pub aim: FfPoint,
    }
}

/// How high the eyes are above the feet, in metres.
const EYES_UP: f64 = 1.66;

impl FfFingers {
    /// `None` while a screen has the mouse.
    pub fn read(&self) -> Option<Fingers> {
        let raise = self.raise.clamp(-100, 100);
        (self.away == 0).then_some(Fingers { held: self.held, pressed: self.pressed, raise })
    }
}

/// Holds what an `FfHands` points to.
pub struct Hands {
    felt: Vec<FfFelt>,
    left: Pieces,
    going: Vec<u32>,
    face: FfHands,
}

impl Default for Hands {
    fn default() -> Self {
        let face = FfHands {
            size: size_of::<FfHands>() as u32,
            list: 0,
            id: -1,
            kept: 0,
            fine: 0,
            removing: 0.0,
            look: null(),
            felt: null(),
            felt_count: 0,
            left: null(),
            left_count: 0,
            going: null(),
            going_count: 0,
            left_why: 0,
            use_would: 0,
            gathers: -1,
            lacks_tool: -1,
        };
        Self { felt: vec![], left: Pieces::default(), going: vec![], face }
    }
}

impl Hands {
    pub fn fill(&mut self, client: &Client, felt: &[Felt], look: *const FfLook, sight: &Sight) -> *const FfHands {
        self.felt = felt.iter().map(one).collect();
        let (grip, left) = (client.grip(), client.left());
        // What is being raised is drawn like what is still to come.
        let outline = |o: &crate::Outline| ff_hands::Part {
            kind: o.kind.clone(),
            pos: o.pos,
            turn: o.turn,
            set: Default::default(),
            was: None,
        };
        let parts: Vec<_> = left.parts.iter().cloned().chain(client.outlines().values().map(outline)).collect();
        self.left = Pieces::new(client.content(), &parts, &left.runs);
        self.going = left.going.iter().map(|e| e.0).collect();
        let (list, id) = match grip.choice() {
            None => (0, -1),
            Some(Choice::Remove) => (REMOVER, -1),
            Some(Choice::Copy) => (COPIER, -1),
            Some(Choice::Section(_)) => (SECTION, -1),
            Some(Choice::Block(kind)) => numbers(kind),
            Some(Choice::Line(id)) => (4, id.0.into()),
        };
        self.face = FfHands {
            list,
            id,
            kept: grip.locked().into(),
            fine: grip.tool().fine().into(),
            removing: client.hands_progress() as f32,
            look,
            felt: self.felt.as_ptr(),
            felt_count: self.felt.len(),
            left: self.left.list.as_ptr(),
            left_count: self.left.list.len(),
            going: self.going.as_ptr(),
            going_count: self.going.len(),
            left_why: left.why.as_ref().map_or(0, code),
            use_would: sight.use_would as u32,
            gathers: sight.gathers.map_or(-1, |i| i.0.into()),
            lacks_tool: sight.lacks_tool.map_or(-1, |i| i.0.into()),
            ..self.face
        };
        &self.face
    }
}

fn one(felt: &Felt) -> FfFelt {
    let mut new = FfFelt { what: 0, entity: 0, why: 0, on: 0 };
    match felt {
        Felt::Holds(_) => new.what = 1,
        Felt::Uses(entity) => (new.what, new.entity) = (2, entity.0),
        Felt::Strikes => new.what = 3,
        Felt::Ticks => new.what = 4,
        Felt::Refuses(why) => (new.what, new.why) = (5, why.as_ref().map_or(TURNS_BACK, code)),
        Felt::Fine(on) => (new.what, new.on) = (6, (*on).into()),
        Felt::OnlySame(on) => (new.what, new.on) = (7, (*on).into()),
        Felt::Copied(pieces) => (new.what, new.on) = (8, *pieces as u32),
        Felt::PickedUp(pieces) => (new.what, new.on) = (11, *pieces as u32),
        Felt::Back { again, any } => (new.what, new.on) = (if *again { 10 } else { 9 }, (*any).into()),
    }
    new
}

pub fn camera(seen: Seen) -> FfCamera {
    let point = |[x, y, z]: [f64; 3]| FfPoint { x, y, z };
    FfCamera {
        size: size_of::<FfCamera>() as u32,
        behind: seen.behind.into(),
        place: point(seen.place),
        aim: point(seen.aim),
    }
}

/// `feet` in millimetres, `turn` where the player looks.
pub fn eyes(eyes: &Eyes, feet: [f64; 3], turn: u16) -> FfEyes {
    let (sin, cos) = (f64::from(turn) / 65536.0 * std::f64::consts::TAU).sin_cos();
    let [aside, up] = eyes.sway;
    FfEyes {
        size: size_of::<FfEyes>() as u32,
        tilt: eyes.tilt as f32,
        haste: eyes.haste as f32,
        jolt: eyes.jolt as f32,
        place: FfPoint {
            x: feet[0] / 1000.0 + aside * eyes.size * cos,
            y: eyes.height + (EYES_UP - eyes.low + up) * eyes.size,
            z: feet[2] / 1000.0 - aside * eyes.size * sin,
        },
    }
}
