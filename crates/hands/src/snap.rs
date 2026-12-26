//! How a building piece takes its place from the pieces that stand: walls go on the edges of
//! floors and on each other, floors and foundations go on level, roofs climb course by course.
//! So a house needs no counting and no aiming at the middle of anything.

use crate::scene::{body_of, mm};
use crate::{Hit, Look, Scene, Thing, What};
use ff_api::{Box3, BuildKind};
use ff_base::Pos;
use ff_content::Content;

/// How far from a floor a look at the ground beside it still carries it on.
const BESIDE: i32 = 2500;
/// And how far above or below the land that floor may be.
const ABOVE: i32 = 6000;

/// How a building piece joins others.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Form {
    /// Floors and foundations.
    Slab,
    Wall,
    Stairs,
    Roof,
    Post,
    Other,
}

/// Read from the name and shape, because the loaded content does not keep the kind of a structure.
pub(crate) fn form(content: &Content, kind: &BuildKind) -> Option<Form> {
    let BuildKind::Structure { id } = kind else { return None };
    let s = content.structure(*id)?;
    let (thin, long) = (s.size.x.min(s.size.z), s.size.x.max(s.size.z));
    Some(if s.id.contains("stairs") {
        Form::Stairs
    } else if s.id.contains("roof") || s.id.contains("ridge") {
        Form::Roof
    } else if s.id.ends_with("_foundation") || (s.size.y <= 500 && thin >= 1000) {
        Form::Slab
    } else if s.size.y.min(long) >= 2 * thin && long >= 1000 {
        Form::Wall
    } else if long <= 500 && s.size.y >= 2000 {
        Form::Post
    } else {
        Form::Other
    })
}

/// A floor that is thick enough to be sunk into the land.
pub(crate) fn foundation(content: &Content, kind: &BuildKind) -> bool {
    let BuildKind::Structure { id } = kind else { return false };
    content.structure(*id).is_some_and(|s| s.id.ends_with("_foundation"))
}

/// What stands, as far as joining asks.
#[derive(Clone, Copy)]
struct Piece {
    form: Form,
    low: Pos,
    high: Pos,
    turn: u8,
}

impl Piece {
    fn of(content: &Content, thing: &Thing) -> Option<Self> {
        let What::Block { kind, turn, .. } = &thing.what else { return None };
        let Box3 { low, high } = thing.bounds;
        Some(Self { form: form(content, kind)?, low, high, turn: *turn })
    }

    fn middle(&self) -> Pos {
        let half = |a: i32, b: i32| a + (b - a) / 2;
        Pos::new(half(self.low.x, self.high.x), self.low.y, half(self.low.z, self.high.z))
    }

    /// The way stairs and roofs rise.
    fn up(&self) -> Pos {
        Pos::new(0, 0, 1).quarter_turns(self.turn)
    }

    /// Its size along x or z.
    fn along(&self, way: Pos) -> i32 {
        if way.x != 0 {
            self.high.x - self.low.x
        } else {
            self.high.z - self.low.z
        }
    }
}

/// The piece in hand: its size as content has it, and how the player turned it.
#[derive(Clone, Copy)]
struct Held {
    form: Form,
    size: Pos,
    turn: u8,
}

impl Held {
    fn along(&self, way: Pos) -> i32 {
        if (way.x != 0) == self.turn.is_multiple_of(2) {
            self.size.x
        } else {
            self.size.z
        }
    }

    /// Flush beside `of`, on the side `way`, with the underside at `floor`.
    fn beside(&self, of: &Piece, way: Pos, floor: i32) -> Pos {
        let far = (of.along(way) + self.along(way)) / 2;
        let middle = of.middle();
        Pos::new(middle.x + way.x * far, floor, middle.z + way.z * far)
    }

    /// The same turn as the player's, or a quarter more, so that the long side runs along `edge`.
    fn lying(&self, edge: Pos) -> u8 {
        let want = u8::from((self.size.x >= self.size.z) != (edge.x != 0));
        if self.turn % 2 == want {
            self.turn
        } else {
            (self.turn + 1) % 4
        }
    }
}

/// From the middle of a floor to the side the point lies towards.
fn towards(of: &Piece, point: Pos) -> Pos {
    let middle = of.middle();
    let (x, z) = (point.x - middle.x, point.z - middle.z);
    let (wide, deep) = (i64::from(of.high.x - of.low.x), i64::from(of.high.z - of.low.z));
    if i64::from(x.abs()) * deep > i64::from(z.abs()) * wide {
        Pos::new(x.signum(), 0, 0)
    } else {
        Pos::new(0, 0, if z < 0 { -1 } else { 1 })
    }
}

/// Where the piece goes, and how it is turned, when what is looked at decides it. `None` leaves
/// it to the grid.
pub(crate) fn snap(
    content: &Content,
    scene: &Scene,
    look: &Look,
    hit: &Hit,
    kind: &BuildKind,
    turn: u8,
) -> Option<(Pos, u8)> {
    let held = Held { form: form(content, kind)?, size: body_of(content, kind)?.0, turn };
    let point = mm(hit.point);
    let Some(entity) = hit.entity else { return on_land(content, scene, point, held) };
    let of = Piece::of(content, scene.get(entity)?)?;
    let (side, size) = (hit.side, held.size);
    let level = Pos::new(side.x, 0, side.z);
    let upper = side.y > 0 || point.y > of.low.y + (of.high.y - of.low.y) / 2;
    match (held.form, of.form) {
        (Form::Slab, Form::Slab) => {
            let way = if side.y == 0 { level } else { towards(&of, point) };
            Some((held.beside(&of, way, of.high.y - size.y), turn))
        }
        // At the head of the stairs: a floor is the next storey, a foundation is level with them.
        (Form::Slab, Form::Stairs) => {
            let floor = if size.y >= 1000 { of.high.y - size.y } else { of.high.y };
            Some((held.beside(&of, of.up(), floor), turn))
        }
        // It rests on the wall and reaches to the side the player looks from.
        (Form::Slab | Form::Roof, Form::Wall) if upper => {
            let middle = of.middle();
            let way = if of.high.x - of.low.x < of.high.z - of.low.z {
                Pos::new(if look.eye[0] < f64::from(middle.x) { -1 } else { 1 }, 0, 0)
            } else {
                Pos::new(0, 0, if look.eye[2] < f64::from(middle.z) { -1 } else { 1 })
            };
            let far = (held.along(way) - of.along(way)) / 2;
            Some((Pos::new(middle.x + way.x * far, of.high.y, middle.z + way.z * far), turn))
        }
        (Form::Wall, Form::Slab) => {
            let way = if side.y == 0 { level } else { towards(&of, point) };
            let floor = if side.y < 0 { of.low.y - size.y } else { of.high.y };
            Some(on_edge(&of, way, floor, held))
        }
        (Form::Wall, Form::Wall) => {
            let run = if of.high.x - of.low.x >= of.high.z - of.low.z { Pos::new(1, 0, 0) } else { Pos::new(0, 0, 1) };
            let middle = of.middle();
            // Where along the wall the look lies, from its middle.
            let off = if run.x != 0 { point.x - middle.x } else { point.z - middle.z };
            let end = level.x * run.x + level.z * run.z;
            let near_end = off.abs() > of.along(run) / 4 && point.y < of.low.y + (of.high.y - of.low.y) * 2 / 3;
            let turn = held.lying(run);
            let held = Held { turn, ..held };
            if end != 0 || (side.y == 0 && near_end) {
                let to = if end != 0 { end } else { off.signum() };
                Some((held.beside(&of, Pos::new(run.x * to, 0, run.z * to), of.low.y), turn))
            } else {
                let floor = if side.y < 0 { of.low.y - size.y } else { of.high.y };
                Some((Pos::new(middle.x, floor, middle.z), turn))
            }
        }
        (Form::Roof, Form::Slab) if side.y > 0 => {
            let middle = of.middle();
            Some((Pos::new(middle.x, of.high.y, middle.z), turn))
        }
        (Form::Roof, Form::Roof) => {
            let (up, middle) = (of.up(), of.middle());
            // Its gable end: the row goes on that way.
            if level.x * up.z != 0 || level.z * up.x != 0 {
                return Some((held.beside(&of, level, of.low.y), turn));
            }
            let point = on_slope(&of, look).unwrap_or(point);
            if (point.x - middle.x) * up.x + (point.z - middle.z) * up.z > 0 {
                // The next course.
                Some((held.beside(&of, up, of.high.y), turn))
            } else {
                let across = Pos::new(up.z.abs(), 0, up.x.abs());
                let off = (point.x - middle.x) * across.x + (point.z - middle.z) * across.z;
                let to = if off < 0 { -1 } else { 1 };
                Some((held.beside(&of, Pos::new(across.x * to, 0, across.z * to), of.low.y), turn))
            }
        }
        (Form::Stairs, Form::Slab) if side.y > 0 => {
            let middle = of.middle();
            Some((Pos::new(middle.x, of.high.y, middle.z), turn))
        }
        // Steps no higher than the floor lead up to it, whichever way they were turned.
        (Form::Stairs, Form::Slab) if side.y == 0 && size.y <= of.high.y - of.low.y => steps_to(&of, level, held),
        // The flight goes on.
        (Form::Stairs, Form::Stairs) if side.y > 0 => {
            let held = Held { turn: of.turn, ..held };
            Some((held.beside(&of, of.up(), of.high.y), of.turn))
        }
        (Form::Post, Form::Slab) => {
            let middle = of.middle();
            let x = if point.x < middle.x { of.low.x } else { of.high.x };
            let z = if point.z < middle.z { of.low.z } else { of.high.z };
            let floor = if side.y < 0 { of.low.y - size.y } else { of.high.y };
            Some((Pos::new(x, floor, z), turn))
        }
        _ => None,
    }
}

/// Where the look meets the slope of a roof. What it is pointed at is only the box around it.
fn on_slope(of: &Piece, look: &Look) -> Option<Pos> {
    let (up, middle) = (of.up(), of.middle());
    let long = f64::from(of.along(up));
    let high = f64::from(of.high.y - of.low.y);
    let from_middle = [look.eye[0] - f64::from(middle.x), look.eye[2] - f64::from(middle.z)];
    let along = from_middle[0] * f64::from(up.x) + from_middle[1] * f64::from(up.z);
    let goes = look.way[0] * f64::from(up.x) + look.way[2] * f64::from(up.z);
    let falls = look.way[1] - high * goes / long;
    let far = (f64::from(of.low.y) + high * (along / long + 0.5) - look.eye[1]) / falls;
    let point = |i: usize| (look.eye[i] + look.way[i] * far) as i32;
    (falls.abs() > 0.01 && far > 0.0).then(|| Pos::new(point(0), point(1), point(2)))
}

/// Low steps beside a floor, on the side `way`, rising to it.
fn steps_to(of: &Piece, way: Pos, held: Held) -> Option<(Pos, u8)> {
    let toward = Pos::new(-way.x, 0, -way.z);
    let turn = (0..4).find(|t| Pos::new(0, 0, 1).quarter_turns(*t) == toward)?;
    let held = Held { turn, ..held };
    Some((held.beside(of, way, of.high.y - held.size.y), turn))
}

/// A wall on the edge of a floor.
fn on_edge(of: &Piece, way: Pos, floor: i32, held: Held) -> (Pos, u8) {
    let middle = of.middle();
    let far = of.along(way) / 2;
    let turn = held.lying(Pos::new(way.z.abs(), 0, way.x.abs()));
    (Pos::new(middle.x + way.x * far, floor, middle.z + way.z * far), turn)
}

/// Looking at the land just beside a floor carries it on, level, whatever the land does.
fn on_land(content: &Content, scene: &Scene, point: Pos, held: Held) -> Option<(Pos, u8)> {
    // Of stairs, only steps low enough to lead up to a foundation.
    if !matches!(held.form, Form::Slab | Form::Wall) && !(held.form == Form::Stairs && held.size.y <= 1000) {
        return None;
    }
    let around = Box3 {
        low: Pos::new(point.x - BESIDE, point.y - ABOVE, point.z - BESIDE),
        high: Pos::new(point.x + BESIDE, point.y + ABOVE, point.z + BESIDE),
    };
    let off = |of: &Piece| {
        let x = i64::from((of.low.x - point.x).max(point.x - of.high.x).max(0));
        let z = i64::from((of.low.z - point.z).max(point.z - of.high.z).max(0));
        (x * x + z * z, (i64::from(of.high.y) - i64::from(point.y)).abs())
    };
    let of = scene
        .near(&around)
        .into_iter()
        .filter_map(|e| Piece::of(content, scene.get(e)?))
        .filter(|p| p.form == Form::Slab && p.low.y < around.high.y && p.high.y > around.low.y)
        .filter(|p| held.form != Form::Stairs || p.high.y - p.low.y >= held.size.y)
        // Under a floor that stands high, the land is meant.
        .filter(|p| off(p).0 > 0 && off(p).0 <= i64::from(BESIDE) * i64::from(BESIDE))
        .min_by_key(off)?;
    let way = towards(&of, point);
    Some(match held.form {
        Form::Wall => on_edge(&of, way, of.high.y, held),
        Form::Stairs => return steps_to(&of, way, held),
        _ => (held.beside(&of, way, of.high.y - held.size.y), held.turn),
    })
}
