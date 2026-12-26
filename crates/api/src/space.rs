use ff_base::Pos;

/// An upright box: `low` is its smallest corner, `high` its largest.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Box3 {
    pub low: Pos,
    pub high: Pos,
}

impl Box3 {
    /// A box that stands on `floor` (the middle of its floor), turned by quarter turns.
    pub fn standing(floor: Pos, size: Pos, turn: u8) -> Self {
        let (x, z) = if turn.is_multiple_of(2) { (size.x, size.z) } else { (size.z, size.x) };
        Self {
            low: floor.plus(Pos::new(-(x / 2), 0, -(z / 2))),
            high: floor.plus(Pos::new(x - x / 2, size.y, z - z / 2)),
        }
    }

    /// True when the two share space. Touching sides don't count.
    pub fn overlaps(&self, o: &Self) -> bool {
        self.low.x < o.high.x
            && o.low.x < self.high.x
            && self.low.y < o.high.y
            && o.low.y < self.high.y
            && self.low.z < o.high.z
            && o.low.z < self.high.z
    }

    /// Distance from a place to the nearest point of the box; 0 inside.
    pub fn distance(&self, p: Pos) -> u64 {
        let near = Pos::new(
            p.x.clamp(self.low.x, self.high.x),
            p.y.clamp(self.low.y, self.high.y),
            p.z.clamp(self.low.z, self.high.z),
        );
        near.distance(p)
    }
}

/// The land, as the players and builders see it.
pub trait Ground {
    /// Height of the land in millimetres.
    fn height(&self, x: i32, z: i32) -> i32;
    /// False outside the map.
    fn inside(&self, x: i32, z: i32) -> bool;
    /// Height of the water here, where there is any.
    fn water(&self, _x: i32, _z: i32) -> Option<i32> {
        None
    }
    /// Feet at `at` sink in: marsh, with no road, floor or boards under them.
    fn soft(&self, _at: Pos) -> bool {
        false
    }
    /// Something that stands from the start fills this space, so nothing may be built into it.
    fn taken(&self, _area: &Box3) -> bool {
        false
    }
    /// The ground under a body or a building at `at`: the land, or the floor of a mine below it.
    fn floor(&self, at: Pos) -> i32 {
        self.height(at.x, at.z)
    }
    /// 0 above ground, else the level of the mine that this place is in.
    fn storey(&self, _at: Pos) -> u8 {
        0
    }
    /// Whether this space is a hollow of a mine, so that something may stand or run there under the land.
    fn hollow(&self, _space: &Box3) -> bool {
        false
    }
    /// The middle of the shaft of a mine, if one lies within reach of `at`, at the height of `at`.
    fn shaft(&self, _at: Pos) -> Option<Pos> {
        None
    }
}

/// Everything that a body can't walk through.
pub trait Solids {
    /// Calls `each` for every solid box that overlaps `area`, always in the same order.
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3));
    /// Calls `each` for every ladder that overlaps `area`, in the same way. A ladder is
    /// solid as well, so `solids` names it too.
    fn ladders(&self, _area: &Box3, _each: &mut dyn FnMut(&Box3)) {}
    /// The pieces of belts that overlap `area`, each with the way it moves east and north
    /// in millimetres a second. Their tops carry who stands on them; they stop nobody.
    fn belts(&self, _area: &Box3, _each: &mut dyn FnMut(&Box3, [i32; 2])) {}
}

/// Two sorts of solids at once, for example the trees of the land and the buildings.
impl<A: Solids + ?Sized, B: Solids + ?Sized> Solids for (&A, &B) {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        self.0.solids(area, each);
        self.1.solids(area, each);
    }
    fn ladders(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        self.0.ladders(area, each);
        self.1.ladders(area, each);
    }
    fn belts(&self, area: &Box3, each: &mut dyn FnMut(&Box3, [i32; 2])) {
        self.0.belts(area, each);
        self.1.belts(area, each);
    }
}

/// Nothing built at all, for tests.
impl Solids for () {
    fn solids(&self, _: &Box3, _: &mut dyn FnMut(&Box3)) {}
}
