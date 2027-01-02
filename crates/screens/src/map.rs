//! What the map shows on the land. Places are in metres, x to the east and z to the north. The
//! shape of the land itself is no answer in JSON: the menus take it straight from their door.

use serde::{Deserialize, Serialize};

/// A vein that the own team has found.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Ore {
    /// What is dug there.
    pub item: String,
    /// 100 is usual; 0: nobody has looked at it closely yet.
    pub purity: u32,
    /// A lode, far below.
    pub deep: bool,
    pub x: f64,
    pub z: f64,
}

/// What people say is dug somewhere around here, and nobody of the own team has found yet.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Said {
    pub item: String,
    pub x: f64,
    pub z: f64,
}

/// What a dowsing rod said in one place.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Heard {
    /// What it was looking for, or "" for anything.
    pub item: String,
    pub x: f64,
    pub z: f64,
    /// Metres. Nothing unknown lies within `far` when `near` is 0.
    pub near: f64,
    pub far: f64,
    /// 0: not known, else 1 to 4: north-east, north-west, south-east, south-west.
    pub quarter: u8,
    pub deep: bool,
    /// The same for readings about the same vein; 0 when nothing answered.
    pub voice: u8,
}

/// The rod of a prospector.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Rod {
    /// The best one in the bag, or "".
    pub item: String,
    /// What it looks for, or "" for anything.
    pub seeks: String,
    /// What it hears.
    pub hears: Vec<String>,
    /// Seconds until it answers, while the player stands and listens.
    pub listens: Option<f64>,
}

/// What the own team knows of the ground.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Underground {
    pub ore: Vec<Ore>,
    pub said: Vec<Said>,
    /// The oldest first.
    pub heard: Vec<Heard>,
    /// `None` for whoever is no prospector.
    pub rod: Option<Rod>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Place {
    pub kind: String,
    pub x: f64,
    pub z: f64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Region {
    pub id: String,
    pub x: f64,
    pub z: f64,
    /// The items that are dug only here.
    #[serde(default)]
    pub own: Vec<String>,
}

/// What never moves. The middle of the map is 0, 0.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Land {
    /// Metres from one side to the other.
    pub side: f64,
    /// Without what is there to be discovered: finding that is part of the game.
    pub places: Vec<Place>,
    pub regions: Vec<Region>,
}

/// The kinds of `Place` that everybody knows of.
pub const KNOWN_PLACES: [&str; 8] =
    ["town", "village", "visitor_gate", "raid_camp", "stairs", "stairs_down", "exit", "deep_exit"];

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Somebody {
    pub name: String,
    pub x: f64,
    pub z: f64,
    /// Parts of a full turn, clockwise from north.
    pub turn: f64,
}

/// A very rare find. Everybody knows of each, wherever it is.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Find {
    /// Its kind in the content.
    pub id: String,
    pub x: f64,
    pub z: f64,
    /// Seconds until it comes down; 0 once it lies there.
    pub falls_s: f64,
    /// Seconds until it is gone if nobody has it; 0 once somebody has.
    pub gone_s: f64,
    /// How far whoever holds the place has come.
    pub percent: f64,
    /// Who holds it: "", "us" or "them".
    pub holder: String,
    /// Who has it: "", "us" or "them".
    pub opened: String,
    /// Another team stands there with us, and so nobody gets on with it.
    pub contested: bool,
    /// For us: how many things still wait in it.
    pub left: u32,
}

/// The nearest old machine that the team has not learned from, when it is near.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct OldMachine {
    /// The kind of its place: "old_workshop", "wreck" or "ruin".
    pub kind: String,
    /// Metres from the player.
    pub dx: f64,
    pub dz: f64,
    /// The player stands at it.
    pub there: bool,
    /// How far the search is. 100: nothing the team could make of it yet.
    pub percent: f64,
}

/// A great fair, plague or siege. Everybody knows of it, wherever they are.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Call {
    /// Its kind in the content.
    pub id: String,
    pub x: f64,
    pub z: f64,
    /// Seconds until it begins; 0 once it is on.
    pub begins_s: f64,
    /// Seconds until it is over; 0 once it is.
    pub ends_s: f64,
    /// The item that is wanted, how many, and how many of them we have brought.
    pub wants: String,
    pub amount: u32,
    pub given: u32,
    /// Whether the prize is ours.
    pub answered: bool,
    /// How many things still wait there for us.
    pub left: u32,
    /// Of the wanted goods, made since it was foretold.
    pub fresh: u32,
    /// Nobody raids until it is over.
    pub no_raids: bool,
    /// How many the use key would hand over now, and how many would stay in the bag. 0: not there, or nothing to give.
    pub gives: u32,
    pub keeps: u32,
}

/// What changes. Nobody of another team is ever in here.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Around {
    pub me: Somebody,
    pub team: Vec<Somebody>,
    /// Where somebody of the team points right now, with their name.
    pub points: Vec<Somebody>,
    /// Squares of `SQUARE` metres with something in it that the team built, by their middle.
    pub built: Vec<[f64; 2]>,
    /// What players of the team have set on the map.
    pub marks: Vec<Mark>,
    /// Places that somebody of the team has found by going there.
    pub found: Vec<Place>,
    /// The team's carts, trains and barges on their rounds.
    pub vehicles: Vec<Vehicle>,
    /// The sign over each team's home, for the teams that have completed a great delivery.
    /// Everybody sees these in the world too.
    pub clocks: Vec<TeamClock>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct TeamClock {
    pub x: f64,
    pub z: f64,
    /// Great deliveries the team has completed.
    pub built: u8,
    pub own: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Vehicle {
    pub kind: String,
    pub x: f64,
    pub z: f64,
    /// Why it stands and waits, or "".
    pub why: String,
    /// What it has the most of, or "".
    pub load: String,
    /// The road it is on, from the last yard to the next.
    pub way: Vec<[f64; 2]>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Mark {
    pub id: u32,
    /// One of `MARKS`.
    pub kind: String,
    pub x: f64,
    pub z: f64,
}

/// The kinds of marks, by their numbers in the game.
pub const MARKS: [&str; 3] = ["meet", "danger", "dig"];

pub const SQUARE: i32 = 8;
