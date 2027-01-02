//! Tells `ff-sound` what stands, runs and walks around the player. It decides what is heard.

mod alive;
mod voices;

use crate::draw::{state, Drawing, SHAFT};
use alive::{toward, Alive};
use ff_api::{
    ApprenticeSign, Box3, BuildKind, DamSign, EntityId, Event, GearCode, HoundSign, PlayerCommand, PlayerId, RaiseSign,
    Solids, SpiderEnd, VeinSign,
};
use ff_base::Pos;
use ff_client_core::c::{FfBlow, FfDoor, FfNote};
use ff_client_core::{Client, Gathers, Happened, Moving, NearMachine, RaidReport, Shape, SwordDoing, APPRENTICES};
use ff_content::{ItemId, StructureId};
use ff_drawing::wrapped;
use ff_protocol::{BodyNews, Doing};
use ff_sound::{desk, Air, Band, Book, Ear, Head, Machine, Mood, Place, Post, Room, Speaker, State, Volumes, Walker};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

// What is heard belongs to what is seen.
const _: () = assert!(ff_drawing::TURNS == ff_sound::TURNS);

// Places are in metres of what is built, 1000 steps of the world, as the ear has them. In a world with a scale the land
// is so many times larger: distances that belong to the land or to a body are in metres of their own, times its size.

/// Metres. A machine that stops is heard at 40 m.
const NEAR: f64 = 48.0;
/// The murmur of a factory comes from farther away.
const FAR: f64 = 220.0;
/// So far off a rumble is played, and so often, in seconds.
const RUMBLE_M: f32 = 40.0;
const RUMBLES: f64 = 9.0;
/// Below this share of a full breath it is heard.
const SHORT_OF_BREATH: f32 = 0.5;
/// Seconds between two looks at what is near, and at everything else.
const LOOKS: f64 = 0.1;
const FAR_LOOKS: f64 = 1.0;
/// The far machines are told within so many near looks, before the next far one.
const LATER_LOOKS: usize = 8;
/// Seconds in a simulation step.
const TICK: f64 = 0.05;
/// Metres between two places where the land is looked at.
const AROUND: f32 = 9.0;
/// More than this comes into sight, and isn't built just now.
const BUILT_AT_ONCE: usize = 3;

/// Seconds between two strikes of somebody who goes on gathering or crafting.
const STRIKES_EVERY: f64 = 0.9;
/// Seconds for which the music is asked for its cue, so that the sound card's thread sees it.
const CUE: f64 = 2.0;
/// A roof is looked for above the head, up to this far above the feet.
const HEAD_MM: i32 = 2100;
const ROOF_MM: i32 = 12_000;
/// The number of the cave of the big map in `lands.json`.
const CAVE: usize = 19;
/// Metres a second below which a horse or a cart stands.
const MOVES: f64 = 0.2;
/// Metres between two hoof falls, and seconds between two beginnings of rolling wheels.
const HOOF_EVERY: f64 = 0.8;
/// Seconds between two steps of a clockwork apprentice.
const CLOG_EVERY: f64 = 0.45;
const ROLLS_EVERY: f64 = 4.5;
/// Metres within which pipes are looked at: a little farther than they are heard.
const PIPES: f32 = 12.0;
/// The number of the first extraction map in `lands.json`.
const ABBEY: usize = 6;
/// Seconds between two strokes of the oars, or of legs that swim.
const STROKE_EVERY: f64 = 1.5;
/// Metres that a skiff goes with one stroke of its oars.
const OARS_EVERY: f64 = 3.456;
/// The snow of a season covers the ground from this share of 1000.
const SNOWED: u16 = 500;

/// Seconds between two ticks of a clockwork spider that runs.
const SPIDER_TICKS: f64 = 0.28;

/// What only the engine knows.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hears {
    /// Since the last call.
    pub seconds: f32,
    /// The camera: metres of the land, and radians clockwise from north.
    pub head: Head,
    /// 0 to 1 each. Below 0: as the sky of the world has it.
    pub wind: f32,
    pub night: f32,
    pub rain: f32,
    pub volumes: Volumes,
    /// Volume of the music, 0 to 1.
    pub music: f32,
    /// Volume of what other players say, and whether people of other teams are let in.
    pub voices: f32,
    pub others: bool,
    /// The main menu is shown: it has a piece of its own.
    pub menu: bool,
}

/// What stands there, as the ear was told.
struct Known {
    at: Place,
    /// What it is made of, as [`made_of`] counts.
    made: usize,
    /// Told to the ear as a machine.
    sounds: bool,
    /// As a player set it, when last looked at. `None` until then.
    set: Option<Settings>,
}

/// What a player changes at a machine.
#[derive(PartialEq)]
struct Settings {
    recipe: Option<u16>,
    on: bool,
    speed: u8,
    tier: u8,
    part_missing: bool,
    parts: Vec<Option<ItemId>>,
}

/// The surroundings, looked at once a second.
#[derive(Default)]
struct Land {
    trees: f32,
    water: Option<Place>,
}

pub struct Listening {
    ear: Ear,
    /// How many times larger the land is than what is built.
    scale: f32,
    post: Post,
    known: BTreeMap<EntityId, Known>,
    /// Squares with belts that the ear knows.
    belts: Vec<(i32, i32)>,
    now: f64,
    next: f64,
    next_far: f64,
    later: Later,
    /// When the sound of the fair, plague or siege is over.
    next_bed: f64,
    /// When the works of the spiders that run are heard next.
    next_tick: f64,
    next_rumble: f64,
    land: Land,
    /// Whether walls or a roof close the player in, looked at with the machines.
    room: Room,
    /// When each player who gathers or crafts strikes next.
    working: BTreeMap<u32, (Doing, f64)>,
    /// When each clockwork apprentice sets its foot down next.
    clogs: BTreeMap<EntityId, f64>,
    /// What the music is asked for, as [`Mood::cue`] counts, and until when.
    cue: (u8, f64),
    ended: bool,
    /// Who holds a sword: 1 while bare hands wind up, 2 while they strike or draw a bow.
    armed: BTreeMap<u32, u8>,
    /// When the own heavy breath is heard again.
    next_gasp: f64,
    events: Vec<String>,
    /// When the next hoof or stroke falls and the wheels roll on, by horse, cart or boat.
    rolling: BTreeMap<u32, (f64, f64)>,
    /// A raid of the own team has begun or ended and its report is not in yet: this was the
    /// last one before it.
    went: Option<Option<RaidReport>>,
    moments: crate::raid::Moments,
    /// The player carries something out of another team's stores.
    haul: bool,
    alive: Alive,
    voices: voices::Voices,
}

impl Listening {
    /// Makes all sounds, which takes about a second.
    pub fn new() -> Result<(Self, Speaker), String> {
        let book = Arc::new(Book::new()?);
        let (post, mut speaker) = desk(Arc::clone(&book));
        speaker.band(Band::new()?);
        let new = Self {
            ear: Ear::new(book)?,
            scale: 1.0,
            post,
            known: BTreeMap::new(),
            belts: vec![],
            now: 0.0,
            next: 0.0,
            next_far: 0.0,
            later: Later::default(),
            next_bed: 0.0,
            next_tick: 0.0,
            next_rumble: 0.0,
            land: Land::default(),
            room: Room::Open,
            working: BTreeMap::new(),
            clogs: BTreeMap::new(),
            cue: (0, 0.0),
            ended: false,
            armed: BTreeMap::new(),
            next_gasp: 0.0,
            events: vec![],
            rolling: BTreeMap::new(),
            went: None,
            moments: Default::default(),
            haul: false,
            alive: Alive::default(),
            voices: Default::default(),
        };
        Ok((new, speaker))
    }

    /// A sound of the menus, or of something that happened at a place, by its own name or that of an
    /// event, such as `Screen.Map`. The place in metres of the land. `false`: there is no such sound.
    pub fn play(&mut self, name: &str, at: Option<Place>, strength: f32) -> bool {
        self.sound(name, at.map(|at| at.map(|m| m * self.scale)), strength)
    }

    /// The same, the place in metres of what is built.
    fn sound(&mut self, name: &str, at: Option<Place>, strength: f32) -> bool {
        if name.contains('.') {
            return self.ear.event(name, 0, at);
        }
        let sound = self.ear.book().find(name);
        sound.inspect(|&s| self.ear.happen(s, at, strength)).is_some()
    }

    /// The same of something that is `size` times as large as what is built.
    fn sound_as(&mut self, name: &str, at: Option<Place>, strength: f32, size: f32) -> bool {
        let sound = self.ear.book().find(name);
        sound.inspect(|&s| self.ear.happen_as(s, at, strength, size)).is_some()
    }

    /// The game events heard by the last [`Listening::hear`] and [`Listening::told`], for tests.
    pub fn events(&self) -> &[String] {
        &self.events
    }

    /// What closes the player in, for tests.
    #[doc(hidden)]
    pub fn room(&self) -> Room {
        self.room
    }

    fn event(&mut self, name: &str, which: usize, at: Option<Place>) {
        if self.ear.event(name, which, at) {
            self.events.push(name.into());
        }
    }

    /// The same of something that is `size` times as large as what is built.
    fn event_as(&mut self, name: &str, which: usize, at: Option<Place>, size: f32) {
        if self.ear.event_as(name, which, at, size) {
            self.events.push(name.into());
        }
    }

    /// What the last update told, once, after [`Listening::hear`]. Built and removed things are
    /// heard from `built` and `gone` there, so their notes add nothing.
    pub fn told(&mut self, client: &Client, notes: &[FfNote], doors: &[FfDoor], built: &[EntityId]) {
        // The numbers are those of `FfNote.what` in `ff_client.h`. Events are heard in [`Listening::happened`].
        if notes.iter().any(|n| n.what == 2) {
            self.event("Answer.Refused", 0, None);
        }
        for d in doors {
            // A door that only comes into sight has not moved.
            let e = EntityId(d.entity);
            if self.now > 1.0 && !built.contains(&e) {
                if let Some(at) = place(client, e) {
                    let heavy = matches!(structure(client, e), Some("portcullis" | "stone_door"));
                    let which = usize::from(d.shut != 0) + 2 * usize::from(heavy);
                    self.event_as("Event.DoorMoved", which, Some(at), BUILT);
                }
            }
        }
        if !self.ended && client.end().is_some() {
            self.ended = true;
            self.event("ServerMessage.Bye", 0, None);
        }
    }

    /// What the blows of this update did, once, after [`Listening::hear`].
    pub fn fought(&mut self, client: &Client, blows: &[FfBlow]) {
        let me = client.player().map(|p| p.0);
        for b in blows {
            let size = body(client, b.who);
            // A strike is heard when it lands on this screen, not when the word on it comes. Then only what was not
            // known yet is added.
            if b.felt != 0 {
                if b.what == 3 {
                    self.event_as("Event.Clashed", 0, Some([b.at.x, b.at.y, b.at.z].map(|v| v as f32)), size);
                }
                continue;
            }
            // The numbers are those of `FfBlow.what` in `ff_client.h`.
            let name = match b.what {
                1 => "Event.Struck",
                TOUCHED if b.part >= 0 => "Event.Struck",
                2 | 3 | TOUCHED => "Event.Blocked",
                4 => "Event.Clashed",
                5 => "Event.Fell",
                6 => "Event.GotUp",
                // Only the own breath is near enough to be heard.
                7 if Some(b.who) == me => "Event.NewBreath",
                8 => "Event.Chanting",
                9 => "Event.SpellAimed",
                10 => "Event.SpellBurst",
                11 => "Event.SpellBroken",
                _ => continue,
            };
            // Falling and getting up come without a place: it is where the body is.
            let at = if b.what <= 4 || b.what >= 8 {
                Some([b.at.x, b.at.y, b.at.z].map(|v| v as f32))
            } else if Some(b.who) == me {
                None
            } else {
                let body = client.others().iter().find(|o| o.player.0 == b.who);
                let Some(body) = body else { continue };
                Some(body.feet.map(|mm| (mm / 1000.0) as f32))
            };
            let gear = |player: u32| client.swords().iter().find(|s| s.player.0 == player).map(|s| s.gear);
            let which = match b.what {
                // Water strikes no armour.
                1 if b.by == 0 && b.part == 1 => 5,
                1 if b.by == ff_api::BEASTS + 4 => 6,
                1 if b.by == ff_api::BEASTS + 3 => 7,
                1 => struck(gear(b.by), gear(b.who), b.part),
                TOUCHED if b.part >= 0 => struck(gear(b.by), gear(b.who), b.part),
                2 | 3 | TOUCHED => blocked(gear(b.by), gear(b.who)),
                // A burst that met somebody sounds like a hit.
                _ => usize::from(b.what == 10 && b.who > 0),
            };
            self.event_as(name, which, at, size);
            if b.what == 3 {
                // A parry rings on top, so that both know it without looking.
                self.event_as("Event.Clashed", 0, at, size);
            }
        }
    }

    /// Swords that are drawn, put away and swung. What a blow does is told by [`Listening::fought`].
    fn swords(&mut self, client: &Client) {
        let me = client.player();
        let mut armed = BTreeMap::new();
        for s in client.swords() {
            let at = (Some(s.player) != me).then(|| s.feet.map(|mm| (mm / 1000.0) as f32));
            let size = body(client, s.player.0);
            // A bow is heard when it is drawn; its arrow and the staves are told as events.
            let weapon = weapon(s.gear);
            let winds = matches!(s.doing, SwordDoing::WindsUp { .. });
            let strikes = if weapon == BOW { winds } else { matches!(s.doing, SwordDoing::Strikes { .. }) };
            // Bare hands have no blade to see coming, so another's are heard before they hit.
            let warns = weapon == FISTS && winds && at.is_some();
            let swing = match weapon {
                1 | 2 => "swing_axe",
                FISTS => "fists_swing",
                BOW => "bow_draw",
                _ => "swing_sword",
            };
            let phase = if strikes { 2 } else { u8::from(warns) };
            match self.armed.get(&s.player.0).copied() {
                None if self.now > 1.0 => self.event_as("PlayerCommand.Draw", 0, at, size),
                Some(before) if before != phase && phase > 0 => {
                    let name = if strikes { swing } else { "fists_warn" };
                    if self.sound_as(name, at, 1.0, size) {
                        self.events.push(name.into());
                    }
                }
                _ => {}
            }
            armed.insert(s.player.0, phase);
        }
        for &player in self.armed.keys().filter(|p| !armed.contains_key(p)).copied().collect::<Vec<_>>().iter() {
            // Whoever went out of sight with the sword in the hand is not heard to put it away.
            let at = if me.is_some_and(|m| m.0 == player) {
                Some(None)
            } else {
                let body = client.others().iter().find(|o| o.player.0 == player);
                body.map(|o| Some(o.feet.map(|mm| (mm / 1000.0) as f32)))
            };
            if let Some(at) = at {
                self.event_as("PlayerCommand.Sheathe", 0, at, body(client, player));
            }
        }
        self.armed = armed;
    }

    /// The own breath is heard while it is short: faster and louder the less is left.
    fn gasps(&mut self, client: &Client) {
        let Some((wait, strength)) = gasp(client.breath().0) else {
            self.next_gasp = self.now;
            return;
        };
        if self.now >= self.next_gasp && self.sound_as("breath_heavy", None, strength, 1.0) {
            self.events.push("breath_heavy".into());
            self.next_gasp = self.now + f64::from(wait);
        }
    }

    /// Events, and what the own player's wishes did, once after each update.
    pub fn happened(&mut self, client: &Client, all: &[Happened]) {
        let mut said = vec![];
        for h in all {
            self.news(client, h);
            let Some((name, which, at, size)) = heard(client, h) else { continue };
            // Many at once are one.
            if !said.contains(&name) {
                match size {
                    Some(size) => self.event_as(&name, which, at, size),
                    None => self.event(&name, which, at),
                }
                said.push(name);
            }
        }
    }

    /// What an event means for the music, and arrows.
    fn news(&mut self, client: &Client, h: &Happened) {
        let e = match h {
            Happened::Event(e) => e,
            // Out of the raid with something in the sack.
            Happened::Did(PlayerCommand::Exit {}) if std::mem::take(&mut self.haul) => return self.ask(4),
            Happened::Did(_) => return,
        };
        match *e {
            // How it went is in the report, which only comes once the hour is over.
            Event::RaidStarted { .. } if self.went.is_none() => self.went = Some(client.raid_report().cloned()),
            Event::RaidEnded { counted: false, .. } => self.went = None,
            // Heard by the whole team, wherever its people are.
            Event::PartStolen { .. } => drop(self.play("part_toll", None, 1.0)),
            Event::StageReached { .. } => self.ask(1),
            Event::Finished {} => self.ask(6),
            Event::TripOver { out } => self.ask(if out { 4 } else { 5 }),
            Event::FindOpened { team, .. } | Event::CallAnswered { team, .. } if team == client.team() => self.ask(7),
            Event::InSack { .. } => self.haul = true,
            Event::CameHome {} if std::mem::take(&mut self.haul) => self.ask(4),
            Event::Fell { who, .. } if Some(who) == client.player() => self.haul = false,
            Event::ArrowStopped { pos, .. } => self.arrow_ends(metres(&pos)),
            Event::Loosed { by, pos, speed } if Some(by) != client.player() => self.arrow_flies(client, pos, speed),
            _ => {}
        }
    }

    /// The music plays this cue.
    fn ask(&mut self, cue: u8) {
        self.cue = (cue, self.now + CUE);
    }

    /// The team hears how the hour went as soon as the report of it is in.
    fn raided(&mut self, report: Option<&RaidReport>) {
        let Some((before, now)) = self.went.as_ref().zip(report) else { return };
        if before.as_ref() == Some(now) {
            return;
        }
        if let Some(cue) = raid_cue(now) {
            self.ask(cue);
        }
        self.went = None;
    }

    /// The count down, the last minute and a key part that comes into the hands.
    fn moments(&mut self, client: &Client) {
        let sight = client.raid_sight();
        let now = client.moment().0;
        let left = sight.map(|s| s.ends.saturating_sub(now) as f64 * TICK);
        let carries = sight.and_then(|s| s.attack).is_some_and(|a| a.carries.is_some());
        for name in self.moments.look(crate::raid::starts_in(client), left, carries) {
            if self.play(name, None, 1.0) {
                self.events.push(name.into());
            }
        }
    }

    /// Hooves of horses that go, the wheels of carts, carts on rails and barges, and the water
    /// where a skiff is rowed or a horse swims.
    fn riding(&mut self, client: &Client) {
        use ff_content::TransportKind::{Boat, Cart, HandCart, Hound, Mount, Rail, Skiff, SteamWagon};
        let own = client.vehicles().iter().map(|v| (v.entity.0, v.feet, f64::from(v.speed), v.kind));
        // Carts, trains and barges are heard where and while they are seen to go.
        let carts = client.carts().iter().map(|c| {
            let (feet, speed) = client.cart_as_drawn(c);
            (c.entity.0, feet, speed, c.kind)
        });
        let mut rolling = BTreeMap::new();
        for (key, feet, speed, kind) in own.chain(carts) {
            let kind = client.content().transport(kind).map(|t| t.kind);
            // A train goes on what is built, the others are as large as the land.
            let size = if kind == Some(Rail) { BUILT } else { self.scale };
            let speed = speed.abs() / 1000.0 / f64::from(size);
            if speed < MOVES {
                continue;
            }
            let at = feet.map(|mm| (mm / 1000.0) as f32);
            let water = client.land().land().water(feet[0] as i32, feet[2] as i32);
            // A horse that swims is a metre and a half deep in it.
            let swims = match kind {
                Some(Skiff) => true,
                Some(Mount | Hound) => water.is_some_and(|w| f64::from(w) > feet[1] + 1200.0 * f64::from(size)),
                _ => false,
            };
            // Nothing goes before a hand cart.
            let hoofs = !swims && matches!(kind, Some(Mount | Cart));
            let rolls = match kind {
                Some(Rail) => Some("rail_rolls"),
                Some(Boat) => Some("barge_glides"),
                Some(Cart | HandCart | SteamWagon) => Some("wheel_rolls"),
                _ => None,
            };
            let (mut hoof, mut wheels) = self.rolling.get(&key).copied().unwrap_or((self.now, self.now));
            if swims && self.now >= hoof {
                self.sound_as("splash", Some(at), 0.7, size);
                // A stroke of the oars takes the boat as far as one turn of a wheel, see `ff_drawing::moving`.
                let stroke = if kind == Some(Skiff) { (OARS_EVERY / speed).clamp(0.8, 3.5) } else { STROKE_EVERY };
                hoof = self.now + stroke;
            }
            if hoofs && self.now >= hoof {
                self.sound_as("hoof", Some(at), 1.0, size);
                hoof = self.now + (HOOF_EVERY / speed).clamp(0.14, 0.6);
            }
            if kind == Some(Hound) && self.now >= hoof {
                self.sound_as("brass_paw", Some(at), 1.0, size);
                hoof = self.now + (HOOF_EVERY / 2.0 / speed).clamp(0.09, 0.35);
            }
            if let Some(name) = rolls.filter(|_| self.now >= wheels) {
                self.sound_as(name, Some(at), 1.0, size);
                wheels = self.now + ROLLS_EVERY;
            }
            rolling.insert(key, (hoof, wheels));
        }
        self.rolling = rolling;
    }

    /// The clogs of the clockwork apprentices, which tick as they walk.
    fn clogs(&mut self, client: &Client) {
        let mut next = BTreeMap::new();
        for a in client.apprentices_drawn().filter(|a| a.walks) {
            let due = self.clogs.get(&a.stand).copied().unwrap_or(self.now);
            if self.now >= due {
                self.sound_as("brass_paw", Some(a.feet.map(|mm| (mm / 1000.0) as f32)), 1.0, BUILT);
            }
            next.insert(a.stand, if self.now >= due { self.now + CLOG_EVERY } else { due });
        }
        self.clogs = next;
    }

    /// Picks and hammers of those who gather or craft.
    fn workers(&mut self, client: &Client) {
        let me = client.me();
        let mut all: Vec<(u32, BodyNews, Option<Place>, f32)> = vec![(0, me.does, None, BUILT)];
        all.extend(client.others().iter().map(|o| {
            let at = o.feet.map(|mm| (mm / 1000.0) as f32);
            (o.player.0.saturating_add(1), o.does, Some(at), body(client, o.player.0))
        }));
        // The tools of an apprentice are its own, so nobody sees one in its hand.
        let tool = Some(ItemId(0));
        all.extend(client.apprentices_drawn().map(|a| {
            let does = BodyNews { doing: a.act, in_hand: tool, ..BodyNews::nothing(PlayerId(0)) };
            (APPRENTICES + a.stand.0, does, Some(a.feet.map(|mm| (mm / 1000.0) as f32)), BUILT)
        }));
        let mut working = BTreeMap::new();
        for (key, does, at, size) in all {
            let name = match does.doing {
                Doing::Gathering {} => "PlayerCommand.Mine",
                Doing::Crafting {} => "PlayerCommand.CraftByHand",
                _ => continue,
            };
            let mut next = self.working.get(&key).filter(|w| w.0 == does.doing).map_or(self.now, |w| w.1);
            if self.now >= next {
                let which = match does.doing {
                    Doing::Gathering {} => {
                        let feet = at.map_or(me.feet, |m| m.map(|m| f64::from(m) * 1000.0));
                        client.heard_gathering(feet, does.in_hand) as usize
                    }
                    _ => 0,
                };
                self.event_as(name, which, at, size);
                next = self.now + STRIKES_EVERY;
            }
            working.insert(key, (does.doing, next));
        }
        self.working = working;
    }

    /// The works of clockwork spiders that run, the one the player steers too. Who creeps with one is not heard.
    fn spiders(&mut self, client: &Client) {
        if self.now < self.next_tick {
            return;
        }
        self.next_tick = self.now + SPIDER_TICKS;
        let me = client.me();
        let own = (client.steers() && me.speed != ff_base::Pos::default()).then_some(me.feet);
        let runs = |o: &&ff_client_core::Other| {
            o.moving.has(Moving::WALKS) && !o.moving.has(Moving::CROUCHES) && !o.moving.has(Moving::LIES)
        };
        for feet in own.into_iter().chain(client.spiders().iter().filter(runs).map(|o| o.feet)) {
            self.sound("tick", Some(feet.map(|mm| (mm / 1000.0) as f32)), 1.0);
        }
    }

    /// The great fair, plague or siege can be heard from its place while it is on.
    fn beds(&mut self, client: &Client) {
        if self.now < self.next_bed {
            return;
        }
        let (tick, _) = client.moment();
        let on = client.calls().iter().find(|c| (c.begins..c.ends).contains(&tick));
        let Some((call, kind)) = on.and_then(|c| Some((c, client.content().calls.get(usize::from(c.kind))?))) else {
            return;
        };
        let at = [call.pos.x, call.pos.y, call.pos.z].map(|mm| mm as f32 / 1000.0);
        let name = format!("event_{}_bed", kind.id);
        let book = self.ear.book();
        let Some(take) = book.find(&name).and_then(|s| book.sounds[s].takes.first()) else { return };
        let seconds = take.len() as f64 / f64::from(ff_sound::RATE as u32);
        self.sound(&name, Some(at), 1.0);
        self.next_bed = self.now + seconds;
    }

    /// The factories of others rumble from the way they are heard, the louder the stronger. Nothing says how far.
    fn noises(&mut self, client: &Client) {
        if client.noises().is_empty() || self.now < self.next_rumble {
            return;
        }
        let (here, away) = (client.me().feet.map(|mm| (mm / 1000.0) as f32), RUMBLE_M * self.scale);
        for noise in client.noises() {
            // North is up the z axis, east up the x axis.
            let turn = f32::from(noise.way) * std::f32::consts::TAU / 8.0;
            let at = [here[0] + away * turn.sin(), here[1], here[2] + away * turn.cos()];
            self.sound("noise_rumble", Some(at), f32::from(noise.strength) / 3.0);
        }
        self.next_rumble = self.now + RUMBLES;
    }

    /// Once a picture, after the update and after [`Drawing::show`]. `built` and `gone`: what the
    /// client told since the last call.
    pub fn hear(
        &mut self,
        client: &Client,
        drawing: Option<&Drawing>,
        built: &[EntityId],
        gone: &[EntityId],
        now: &Hears,
    ) {
        self.scale = client.scale() as f32;
        self.ear.scale(self.scale);
        let now = &Hears { head: Head { at: now.head.at.map(|m| m * self.scale), ..now.head }, ..*now };
        let (tick, part) = client.moment();
        // The clock of the picture, so that a hammer is heard when it is seen to land.
        let clock = drawing.map_or(wrapped((tick as f64 + f64::from(part)) * TICK), |d| d.clock().into());
        self.now += f64::from(now.seconds.clamp(0.0, 1.0));
        self.events.clear();

        for e in gone {
            if let Some(old) = self.known.remove(e) {
                self.ear.machine(e.0.into(), None);
                if gone.len() <= BUILT_AT_ONCE {
                    self.ear.event("Event.Removed", old.made, Some(old.at));
                }
            }
        }
        for &e in built {
            let Some(at) = place(client, e) else { continue };
            let made = made_of(client, e);
            self.known.entry(e).or_insert(Known { at, made, sounds: false, set: None });
            if built.len() <= BUILT_AT_ONCE && self.now > 1.0 {
                self.ear.event("Event.Placed", made, Some(at));
            }
        }

        let far = self.now >= self.next_far;
        if far || self.now >= self.next {
            self.next = self.now + LOOKS;
            let near = client.near(client.me().feet, if far { FAR } else { NEAR } * 1000.0);
            self.room = room(client);
            let here = client.me().feet.map(|mm| (mm / 1000.0) as f32);
            let close = |m: &NearMachine| {
                let at = place(client, EntityId(m.entity));
                at.is_none_or(|at| (0..3).map(|n| (at[n] - here[n]).powi(2)).sum::<f32>() < (NEAR * NEAR) as f32)
            };
            let told = if far { self.later.far_look(&near.machines, close) } else { self.later.look(&near.machines) };
            told.iter().for_each(|m| self.machine(client, drawing, m));
            if far {
                self.next_far = self.now + FAR_LOOKS;
                self.belts(client, &near);
                self.pipes(client, &near, now.head.at);
                self.land = land(client, now.head.at);
                let mut here: Vec<u32> = near.machines.iter().map(|m| m.entity).collect();
                here.sort_unstable();
                // What is out of sight stops to be heard, or it would run on for ever.
                for (e, k) in self.known.iter_mut().filter(|(e, k)| k.sounds && here.binary_search(&e.0).is_err()) {
                    self.ear.machine(e.0.into(), None);
                    // What changes out of sight makes no sound when it is seen again.
                    (k.sounds, k.set) = (false, None);
                }
            }
        }

        self.happened(client, client.happened());
        self.raided(client.raid_report());
        self.moments(client);
        self.workers(client);
        self.spiders(client);
        self.clogs(client);
        self.swords(client);
        self.gasps(client);
        self.riding(client);
        self.beds(client);
        self.noises(client);
        self.alive(client, now.menu);
        // The same for every player.
        let sky = crate::weather::turned(client).at(0, tick);
        let share = |n: i32| n as f32 / ff_weather::ALL as f32;
        let or_sky = |told: f32, sky: i32| if told < 0.0 { share(sky) } else { told };
        let wind = or_sky(now.wind, sky.wind);
        let night = or_sky(now.night, sky.light.night);
        let rain = or_sky(now.rain, sky.rain);

        self.ear.head(now.head);
        let Land { trees, water } = self.land;
        self.ear.air(Air { wind, trees, night, room: self.room, water });
        self.ear.rain(rain);
        self.ear.snow(f32::from(client.content().season_look(tick)[2]) / 1000.0);
        let map = client.land();
        // The big map has chests of its own now; only an expedition has other spots.
        let away = map.blocks().spots.iter().any(|s| s.kind != "cache");
        let region = if away { 0 } else { region(client, now.head.at) };
        let land = match () {
            () if away => expedition(map.places(), now.head.at, self.scale),
            () => at_place(map.places(), now.head.at, self.scale).unwrap_or(region.into()),
        };
        self.ear.land(land);
        self.ear.walkers(&walkers(client), now.seconds);
        self.ear.look(clock, self.post.played());
        self.post.hand_over(&mut self.ear, now.head, self.room, now.volumes);
        let raid = &client.progress().raid;
        let tension = match () {
            () if raid.raiding || raid.raided => 1.0,
            () if raid.bound => 0.5,
            // The guards hunt: with the drums.
            () if client.danger() > 2 => 1.0,
            () if client.danger() > 0 => 0.5,
            () => 0.0,
        };
        let scene = match () {
            () if now.menu => 1,
            () if away => 2,
            () => 0,
        };
        // Blows silence the music by themselves.
        let cue = if self.now < self.cue.1 { self.cue.0 } else { 0 };
        // Each extraction map has a piece of its own.
        let region = if away { (extraction(map.places()) - ABBEY) as u8 } else { region };
        let own = client.content().stage(client.progress().stage).map_or(1, |s| s.order.clamp(1, 5) as u8);
        // Once the great clock runs, its twelfth stroke sounds for everybody.
        let stage = if client.progress().great_clock >= 5 { 5 } else { own };
        self.post.music(Mood { tension, night, stage, region, cue, scene, ..Mood::default() }, now.music);
    }

    fn machine(&mut self, client: &Client, drawing: Option<&Drawing>, m: &NearMachine) {
        let entity = EntityId(m.entity);
        let content = client.content();
        let Some(Shape::Block { kind: BuildKind::Machine { id }, .. }) =
            client.building().get(entity).map(|b| &b.shape)
        else {
            return;
        };
        let Some(is) = content.machine(*id) else { return };
        let Some(kind) = self.ear.book().find_kind(&is.id) else { return };
        let Some(at) = place(client, entity) else { return };
        let view = client.machine(entity);
        let set = view.map(|v| Settings {
            recipe: v.recipe.map(|r| r.0),
            on: v.on,
            speed: v.speed,
            tier: v.tier,
            part_missing: v.part_missing,
            parts: v.parts.to_vec(),
        });
        // Without its key part it works like the tier before.
        let level = set.as_ref().map_or(0, |s| s.tier.saturating_sub(s.part_missing.into()));
        if let (Some(old), Some(new)) = (self.known.get(&entity).and_then(|k| k.set.as_ref()), &set) {
            let changes = [
                (old.recipe != new.recipe, "SiteChange.SetRecipe", 0),
                (old.on != new.on, "SiteChange.SetSwitch", 0),
                (old.speed != new.speed, "SiteChange.SetSpeed", 0),
                (old.tier < new.tier, "SiteChange.Upgrade", 0),
                (
                    old.tier == new.tier && old.part_missing != new.part_missing,
                    "SiteChange.KeyPart",
                    new.part_missing.into(),
                ),
                (old.parts != new.parts, "SiteChange.SetPart", 0),
            ];
            for (_, name, which) in changes.into_iter().filter(|c| c.0) {
                self.event_as(name, which, Some(at), BUILT);
            }
        }
        let state = match state(Some(is.kind), m) {
            ff_drawing::State::Running => State::Running,
            ff_drawing::State::Waiting => State::Waiting,
            ff_drawing::State::Blocked => State::Blocked,
            ff_drawing::State::NoPower => State::NoPower,
        };
        // Without a model it keeps a beat of its own.
        let (phase, rate) = drawing.and_then(|d| d.cycle(entity)).map_or_else(
            || ((f64::from(m.entity) * 0.618_034).fract() as f32, SHAFT / ff_drawing::TURNS as f32),
            |c| (c.phase, c.rate),
        );
        self.ear.machine(m.entity.into(), Some(Machine { kind, at, phase, rate, state, level }));
        self.known.insert(entity, Known { at, made: MACHINE, sounds: true, set });
    }

    /// Every metre of the filled pipes close by.
    fn pipes(&mut self, client: &Client, near: &ff_client_core::Near, head: Place) {
        let mut all = vec![];
        for p in near.pipes.iter().filter(|p| p.litres > 0) {
            if let Some(Shape::Line { points, .. }) = client.building().get(EntityId(p.entity)).map(|l| &l.shape) {
                points.windows(2).for_each(|w| each_metre(metres(&w[0]), metres(&w[1]), |at| all.push(at)));
            }
        }
        all.retain(|at| (0..3).map(|n| (at[n] - head[n]).powi(2)).sum::<f32>() < PIPES * PIPES);
        self.ear.pipes(all);
    }

    fn belts(&mut self, client: &Client, near: &ff_client_core::Near) {
        let mut squares: BTreeMap<(i32, i32), Vec<Place>> = BTreeMap::new();
        for b in &near.belts {
            let goods = &near.goods[b.first_good as usize..][..b.good_count as usize];
            let moves = goods.is_empty() || goods.iter().any(|g| g.along_next > g.along);
            let Some(Shape::Line { points, .. }) = client.building().get(EntityId(b.entity)).map(|l| &l.shape) else {
                continue;
            };
            if !moves {
                continue;
            }
            for w in points.windows(2) {
                each_metre(metres(&w[0]), metres(&w[1]), |at| {
                    let square = ((at[0] / 64.0).floor() as i32, (at[2] / 64.0).floor() as i32);
                    squares.entry(square).or_default().push(at);
                });
            }
        }
        for old in std::mem::take(&mut self.belts) {
            if !squares.contains_key(&old) {
                self.ear.belts(old, []);
            }
        }
        self.belts = squares.keys().copied().collect();
        squares.into_iter().for_each(|(s, all)| self.ear.belts(s, all));
    }
}

/// The cue for how the hour went: 2 won, 3 lost. A key part decides first. Else it is lost by
/// whoever had goods taken, and by raiders who bring nothing home.
/// Seconds until the next heavy breath and how loud it is, by how much of a full breath is left.
fn gasp(breath: f32) -> Option<(f32, f32)> {
    (breath < SHORT_OF_BREATH).then(|| {
        let left = (breath / SHORT_OF_BREATH).clamp(0.0, 1.0);
        (1.2 + 1.4 * left, 1.0 - 0.6 * left)
    })
}

fn raid_cue(report: &RaidReport) -> Option<u8> {
    if report.by.is_none() && report.at.is_none() {
        return None;
    }
    let part = |loot: &[ff_client_core::RaidLoot]| loot.iter().any(|l| l.part);
    let lost = match () {
        () if part(&report.lost) => true,
        () if part(&report.won) => false,
        () if !report.lost.is_empty() => true,
        () => report.by.is_none() && report.won.is_empty(),
    };
    Some(if lost { 3 } else { 2 })
}

/// Places in the lists of `Event.Placed` and `Event.Removed`: wood, stone, iron, a machine, a line.
const STONE: usize = 1;
const IRON: usize = 2;
const MACHINE: usize = 3;
const LINE: usize = 4;

/// Machines farther than [`NEAR`] that the ear is still to be told of, some at each look: thousands at once are felt.
#[derive(Default)]
struct Later {
    machines: Vec<NearMachine>,
    /// How many of them at each look.
    at_once: usize,
}

impl Later {
    /// What to tell now of all that is in earshot. The rest is left for the next looks. With few pictures a second
    /// some may still be left from last time: those don't wait again.
    fn far_look(&mut self, all: &[NearMachine], close: impl Fn(&NearMachine) -> bool) -> Vec<NearMachine> {
        let waited: BTreeSet<u32> = self.machines.iter().map(|m| m.entity).collect();
        let (mut told, later): (Vec<_>, Vec<_>) = all.iter().partition(|m| waited.contains(&m.entity) || close(m));
        self.at_once = later.len().div_ceil(LATER_LOOKS);
        self.machines = later;
        told.extend(self.some());
        told
    }

    /// What is near now, and some of the others. Of what came near since, only the news counts.
    fn look(&mut self, near: &[NearMachine]) -> Vec<NearMachine> {
        let mut told = self.some();
        let here: BTreeSet<u32> = near.iter().map(|m| m.entity).collect();
        told.retain(|m| !here.contains(&m.entity));
        told.extend(near);
        told
    }

    fn some(&mut self) -> Vec<NearMachine> {
        self.machines.split_off(self.machines.len().saturating_sub(self.at_once))
    }
}

fn made_of(client: &Client, entity: EntityId) -> usize {
    match client.building().get(entity).map(|b| &b.shape) {
        Some(Shape::Block { kind: BuildKind::Machine { .. }, .. }) => MACHINE,
        Some(Shape::Block { kind: BuildKind::Structure { id }, .. }) => {
            let id = client.content().structure(*id).map_or("", |s| s.id.as_str());
            let is = |words: &[&str]| words.iter().any(|w| id.contains(w));
            match () {
                () if is(&["stone", "brick", "tile", "bastion", "battlement", "bound", "gravel"]) => STONE,
                () if is(&["iron", "portcullis", "bell", "mirror", "spike", "brazier", "lamp"]) => IRON,
                () => 0,
            }
        }
        Some(Shape::Line { .. }) => LINE,
        _ => 0,
    }
}

/// The size of what is built, beside which all others are counted.
const BUILT: f32 = 1.0;

/// How large a player is beside what is built.
fn body(client: &Client, player: u32) -> f32 {
    let own = client.player().is_some_and(|p| p.0 == player);
    client.size_of((!own).then_some(player)).factor as f32
}

fn metres(p: &ff_base::Pos) -> Place {
    [p.x, p.y, p.z].map(|mm| (f64::from(mm) / 1000.0) as f32)
}

/// The middle of every metre from one place to another.
fn each_metre(a: Place, b: Place, mut found: impl FnMut(Place)) {
    let long = (0..3).map(|n| (b[n] - a[n]).powi(2)).sum::<f32>().sqrt().ceil();
    for m in 0..long as u32 {
        let share = (m as f32 + 0.5) / long;
        found(std::array::from_fn(|n| a[n] + (b[n] - a[n]) * share));
    }
}

/// The middle of something built.
fn place(client: &Client, entity: EntityId) -> Option<Place> {
    if let Some(b) = client.building().solid(entity) {
        let (low, high) = (metres(&b.low), metres(&b.high));
        return Some(std::array::from_fn(|n| (low[n] + high[n]) / 2.0));
    }
    match &client.building().get(entity)?.shape {
        Shape::Block { pos, .. } => Some(metres(pos)),
        Shape::Line { points, .. } => points.get(points.len() / 2).map(metres),
    }
}

fn structure(client: &Client, entity: EntityId) -> Option<&str> {
    let Shape::Block { kind: BuildKind::Structure { id }, .. } = client.building().get(entity)?.shape else {
        return None;
    };
    let id: StructureId = id;
    client.content().structure(id).map(|s| s.id.as_str())
}

fn is_of_wood(client: &Client, entity: EntityId) -> bool {
    structure(client, entity).is_some_and(|id| id.starts_with("timber") || id == "palisade")
}

/// Its place in the list of `Event.AlarmRang` in `events.json`, by what stands there.
fn alarm(client: &Client, entity: EntityId) -> usize {
    let machine = || match client.building().get(entity)?.shape {
        Shape::Block { kind: BuildKind::Machine { id }, .. } => client.content().machine(id).map(|m| m.id.as_str()),
        _ => None,
    };
    alarm_of(structure(client, entity).or_else(machine).unwrap_or_default())
}

/// In the order of `ff_raids::Tool`: wire, geese, bell, mirror, dogs, portcullis, clockwork guard,
/// spike bed, snare. Anything else rang the bell in its hub.
fn alarm_of(id: &str) -> usize {
    const TOOLS: [&str; 9] = [
        "tripwire",
        "goose_pen",
        "alarm_bell",
        "mirror_tower",
        "kennel",
        "portcullis",
        "watch_post",
        "spike_bed",
        "snare",
    ];
    const BELL: usize = 2;
    TOOLS.iter().position(|t| *t == id).unwrap_or(BELL)
}

/// The name in `events.json` of what happened, which of its sounds, where, and how large what sounds is beside what is
/// built. Without a size it follows from the sound, see [`Ear::happen`].
type Heard = (String, usize, Option<Place>, Option<f32>);

fn heard(client: &Client, h: &Happened) -> Option<Heard> {
    fn variant(of: &impl std::fmt::Debug) -> String {
        let all = format!("{of:?}");
        all.split([' ', '{']).next().unwrap_or_default().into()
    }
    // Announced to everybody, however far: heard from its side.
    let far = |pos: &Pos| {
        toward(client.me().feet.map(|mm| (mm / 1000.0) as f32), metres(pos), FAR as f32 / 4.0 * client.scale() as f32)
    };
    let mut which = 0;
    let (name, entity) = match h {
        Happened::Event(e) => {
            let entity = match *e {
                // Heard from what is built and gone, from the doors and from the blows.
                Event::Placed { .. }
                | Event::Removed { .. }
                | Event::DoorMoved { .. }
                | Event::Struck { .. }
                | Event::Blocked { .. }
                | Event::Clashed { .. }
                | Event::Fell { .. }
                | Event::GotUp { .. }
                | Event::NewBreath { .. }
                | Event::Chanting { .. }
                | Event::SpellAimed { .. }
                | Event::SpellBurst { .. }
                | Event::SpellBroken { .. }
                // Broken off: nothing is wound round any more.
                | Event::Treating { until: 0, .. }
                | Event::TreatingMate { until: 0, worked: false, .. } => return None,
                Event::TreatingMate { worked, .. } => {
                    return Some(("Event.TreatingMate".into(), worked.into(), None, None));
                }
                Event::Loosed { by, pos, .. } | Event::ArrowStopped { by, pos } => {
                    let own = matches!(e, Event::Loosed { .. }) && Some(by) == client.player();
                    let size = Some(body(client, by.0));
                    return Some((format!("Event.{}", variant(e)), 0, (!own).then(|| metres(&pos)), size));
                }
                Event::Felled { pos, .. } => {
                    let tree = client.tool_for_standing(pos).is_none_or(|tool| tool == Gathers::Axe);
                    let which = if client.is_bush(pos) { 2 } else { usize::from(!tree) };
                    return Some(("Event.Felled".into(), which, Some(metres(&pos)), None));
                }
                // The own one is heard where one listens, that of others where it lies.
                Event::SpiderStopped { team, pos, why, .. } => {
                    let waits = matches!(why, SpiderEnd::Spent {} | SpiderEnd::Far {} | SpiderEnd::Hurt {});
                    let at = (team != client.team()).then(|| metres(&pos));
                    return Some(("Event.SpiderStopped".into(), waits.into(), at, None));
                }
                Event::Falls { pos, rocks, seconds, .. } => {
                    let which = 2 * usize::from(rocks) + usize::from(seconds == 0);
                    return Some(("Event.Falls".into(), which, Some(metres(&pos)), None));
                }
                Event::CartRobbed { pos, .. } => return Some(("Event.CartRobbed".into(), 0, Some(far(&pos)), None)),
                Event::CallForetold { kind, .. } => {
                    return Some(("Event.CallForetold".into(), kind.into(), None, None));
                }
                Event::CallBegan { kind, pos } => {
                    return Some(("Event.CallBegan".into(), kind.into(), Some(far(&pos)), None));
                }
                Event::FindFell { kind, pos } => {
                    let of = client.content().finds.get(usize::from(kind)).map(|f| f.id.as_str());
                    let which = match of {
                        Some("fallen_star") => 1,
                        Some("lost_caravan") => 2,
                        _ => 0,
                    };
                    return Some(("Event.FindFell".into(), which, Some(far(&pos)), None));
                }
                Event::FindOpened { team, .. } | Event::CallAnswered { team, .. } => {
                    return Some((format!("Event.{}", variant(e)), usize::from(team != client.team()), None, None));
                }
                Event::OrderNews { news, .. } => {
                    return Some(("Event.OrderNews".into(), usize::from(news.saturating_sub(1)), None, None));
                }
                Event::Hound { entity, sign } => {
                    let sign = match sign {
                        HoundSign::Growls { .. } => "Growls",
                        HoundSign::Took { .. } => "Took",
                        HoundSign::Wound {} => "Wound",
                        HoundSign::RunDown {} => "RunDown",
                    };
                    let v = client.vehicles().iter().find(|v| v.entity == entity);
                    let at = v.map(|v| v.feet.map(|mm| (mm / 1000.0) as f32));
                    return Some((format!("HoundSign.{sign}"), 0, at, None));
                }
                Event::Raised { pos, sign, .. } => {
                    let sign = match sign {
                        RaiseSign::SetOut {} => "SetOut",
                        RaiseSign::Fitted { .. } => "Fitted",
                        RaiseSign::Hammered { .. } => "Hammered",
                        RaiseSign::Stands {} => "Stands",
                        RaiseSign::Heaved { .. } => "Heaved",
                    };
                    return Some((format!("RaiseSign.{sign}"), 0, Some(metres(&pos)), Some(BUILT)));
                }
                Event::Dam { dam, sign, .. } => {
                    let sign = match sign {
                        DamSign::Set { .. } => "Set",
                        DamSign::Forced { .. } => "Forced",
                        DamSign::Broken {} => "Broken",
                        DamSign::Drier { .. } => "Drier",
                    };
                    return Some((format!("DamSign.{sign}"), 0, place(client, dam), Some(BUILT)));
                }
                Event::Apprentice { stand, sign } => {
                    let sign = match sign {
                        ApprenticeSign::Learned { .. } => "Learned",
                        ApprenticeSign::LostSight {} => "LostSight",
                        ApprenticeSign::RunDown {} => "RunDown",
                    };
                    return Some((format!("ApprenticeSign.{sign}"), 0, place(client, stand), Some(BUILT)));
                }
                Event::Vein { entity, sign } => {
                    let sign = match sign {
                        VeinSign::Lit {} => "Lit",
                        VeinSign::Glows {} => "Glows",
                        VeinSign::Cools {} => "Cools",
                        VeinSign::Cracked { .. } => "Cracked",
                        VeinSign::Rings { .. } => "Rings",
                        VeinSign::Heart { .. } => "Heart",
                        VeinSign::Silent {} => "Silent",
                        VeinSign::Full {} => "Full",
                        VeinSign::Flooded { .. } => "Flooded",
                        VeinSign::Adrift { .. } => "Adrift",
                        VeinSign::Landed { .. } => "Landed",
                    };
                    return Some((format!("VeinSign.{sign}"), 0, place(client, entity), Some(BUILT)));
                }
                Event::WasFalse { .. } => return Some(("Outcome.WasFalse".into(), 0, None, None)),
                Event::WasReal { .. } => return Some(("Outcome.WasReal".into(), 0, None, None)),
                Event::PartDropped { pos } => {
                    return Some(("Event.PartDropped".into(), 0, Some(metres(&pos)), Some(BUILT)));
                }
                // A boar as it turns to charge, a wolf as it comes, geese that rise, a stag that roars. Hounds bark for as
                // long as they are out.
                Event::Noticed { by, pos, .. } if matches!(by.0.wrapping_sub(ff_api::BEASTS), 1 | 3 | 5 | 7) => {
                    let which = (by.0 - ff_api::BEASTS).div_ceil(2) as usize;
                    return Some(("Event.Noticed".into(), which, Some(metres(&pos)), None));
                }
                Event::Noticed { by, .. } if by.0 >= ff_api::BEASTS && by.0 < ff_api::BEASTS + 256 => return None,
                Event::Noticed { pos, .. } => return Some(("Event.Noticed".into(), 0, Some(metres(&pos)), None)),
                Event::HorseDown { entity, .. } | Event::HorseUp { entity } => {
                    let v = client.vehicles().iter().find(|v| v.entity == entity);
                    let at = v.map(|v| v.feet.map(|mm| (mm / 1000.0) as f32));
                    return Some((format!("Event.{}", variant(e)), 0, at, None));
                }
                Event::WallAttacked { structure } => {
                    which = usize::from(!is_of_wood(client, structure));
                    Some(structure)
                }
                Event::AlarmRang { tool, .. } => {
                    which = alarm(client, tool);
                    Some(tool)
                }
                Event::FloorTried { floor, hollow } => {
                    which = hollow.into();
                    Some(floor)
                }
                Event::GuardRises { post } => Some(post),
                Event::WallBroken { structure } | Event::WallStands { structure } => Some(structure),
                // Gone for good: the team hears the bell wherever it is.
                Event::PartLost { .. } => None,
                Event::PartStolen { machine, .. } | Event::PartBack { machine } => {
                    Some(machine)
                }
                _ => None,
            };
            (format!("Event.{}", variant(e)), entity)
        }
        Happened::Did(c) => {
            let (kind, entity) = match *c {
                // Heard from those at work, from the swords, from what the blows and walls tell,
                // and from the menus.
                PlayerCommand::Mine { .. }
                | PlayerCommand::Chop { .. }
                | PlayerCommand::CraftByHand { .. }
                | PlayerCommand::Draw {}
                | PlayerCommand::Sheathe {}
                | PlayerCommand::Damage { .. }
                | PlayerCommand::StopCrafting {}
                | PlayerCommand::Arrange { .. }
                | PlayerCommand::SplitStack { .. } => return None,
                // A change at a machine that others hear, too, is told apart by looking at it.
                PlayerCommand::Take { entity, .. }
                | PlayerCommand::Put { entity, .. }
                | PlayerCommand::ResetPin { entity }
                | PlayerCommand::SetFilter { entity, .. }
                | PlayerCommand::SetStoreLimit { entity, .. }
                | PlayerCommand::Wire { to: entity, .. }
                | PlayerCommand::SetSignal { entity, .. }
                | PlayerCommand::Refit { entity, .. } => ("SiteChange", Some(entity)),
                PlayerCommand::Replace { entity, .. } => {
                    return Some(("SiteChange.Relay".into(), 0, place(client, entity), Some(BUILT)));
                }
                // The key goes into an own guard as it goes into one of others.
                PlayerCommand::PlacePart { machine, item }
                    if client.content().find_item("winding_key") == Some(item) =>
                {
                    return Some(("Trick.Key".into(), 0, place(client, machine), Some(BUILT)));
                }
                PlayerCommand::DigCellar { floor } => ("PlayerCommand", Some(floor)),
                PlayerCommand::Eat { item } => {
                    let drink = client.content().fare.iter().any(|f| f.item == item && f.drink);
                    return Some(("PlayerCommand.Eat".into(), drink.into(), None, None));
                }
                PlayerCommand::DrinkWater {} => return Some(("PlayerCommand.Eat".into(), 1, None, None)),
                PlayerCommand::Sell { market, .. } | PlayerCommand::Buy { market, .. } => {
                    ("PlayerCommand", Some(market))
                }
                _ => ("PlayerCommand", None),
            };
            (format!("{kind}.{}", variant(c)), entity)
        }
    };
    Some((name, which, entity.and_then(|e| place(client, e)), entity.map(|_| BUILT)))
}

/// As `ff_combat` counts the weapons.
const FISTS: u8 = 4;
/// `FF_TOUCHED` of `FfBlow.what`.
const TOUCHED: u32 = 12;
const BOW: u8 = 5;

fn weapon(gear: GearCode) -> u8 {
    gear.0[0] as u8 & !ff_client_core::FINE
}

/// Which sound of `Event.Struck` a blow has: what it was given with, else what the struck part wears.
fn struck(by: Option<GearCode>, who: Option<GearCode>, part: i32) -> usize {
    match by.map(weapon) {
        Some(FISTS) => return 3,
        Some(BOW) => return 4,
        _ => {}
    }
    let worn = who.map_or(0, |g| match part {
        0 => g.0[1],
        1 | 2 => g.0[2],
        _ => g.0[3],
    });
    // what it is of stands above the make
    let worn = worn & 3;
    worn.saturating_sub(1).min(2) as usize
}

/// Which sound of `Event.Blocked`: blades, bare hands, or an arrow that a shield stops.
fn blocked(by: Option<GearCode>, who: Option<GearCode>) -> usize {
    match (by.map(weapon), who.map(weapon)) {
        (Some(BOW), _) => 2,
        (Some(FISTS), _) | (_, Some(FISTS)) => 1,
        _ => 0,
    }
}

/// The number in `lands.json` of an extraction map, or of a house in it that one stands at.
fn expedition(places: &[ff_terrain::Place], head: Place, scale: f32) -> usize {
    const HOUSES: [(&str, usize); 7] = [
        ("inn_yard", 9),
        ("toll_bridge", 10),
        ("customs_house", 11),
        ("winding_shed", 12),
        ("pump_house", 13),
        ("crystal_cathedral", 14),
        ("the_drowned_escapement", 15),
    ];
    let near = |p: &ff_terrain::Place| {
        let (x, z) = (p.x as f32 / 1000.0 - head[0], p.z as f32 / 1000.0 - head[2]);
        x.hypot(z) < 30.0 * scale
    };
    let house = HOUSES.iter().find(|(name, _)| places.iter().any(|p| p.kind == *name && near(p)));
    house.map_or_else(|| extraction(places), |h| h.1)
}

/// The number in `lands.json` of an extraction map as a whole: abbey, salt mine, king's road.
fn extraction(places: &[ff_terrain::Place]) -> usize {
    let has = |name: &str| places.iter().any(|p| p.kind == name);
    match () {
        () if has("great_headframe") => ABBEY + 1,
        () if has("toll_bridge") => ABBEY + 2,
        () => ABBEY,
    }
}

/// The number in `lands.json` of a place on the big map that one stands at.
fn at_place(places: &[ff_terrain::Place], head: Place, scale: f32) -> Option<usize> {
    // With how far each reaches, in metres.
    const PLACES: [(&str, f32); 10] = [
        ("town", 70.0),
        ("village", 35.0),
        ("ruin", 25.0),
        ("cave", 20.0),
        ("shrine", 20.0),
        ("wreck", 20.0),
        ("watchtower", 20.0),
        ("old_workshop", 25.0),
        ("raid_camp", 30.0),
        ("visitor_gate", 25.0),
    ];
    // The smaller places sound like one of those.
    const LIKE: [(&str, &str); 8] = [
        ("farmstead", "village"),
        ("windmill", "watchtower"),
        ("stone_circle", "shrine"),
        ("charcoal_camp", "raid_camp"),
        ("hunting_lodge", "shrine"),
        ("battlefield", "ruin"),
        ("fishing_hut", "wreck"),
        ("roadside_camp", "raid_camp"),
    ];
    /// The extraction maps and their houses come before these.
    const FIRST: usize = 16;
    places.iter().find_map(|p| {
        let sounds = LIKE.iter().find(|(kind, _)| p.kind == *kind).map_or(p.kind.as_str(), |(_, like)| *like);
        let n = PLACES.iter().position(|(kind, _)| sounds == *kind)?;
        let (x, z) = (p.x as f32 / 1000.0 - head[0], p.z as f32 / 1000.0 - head[2]);
        (x.hypot(z) < PLACES[n].1 * scale).then_some(FIRST + n)
    })
}

/// Under a roof or an upper floor it sounds like a hall; under rock, like a cave.
fn room(client: &Client) -> Room {
    let feet = client.me().feet;
    let [x, y, z] = feet.map(|mm| mm as i32);
    let (own, scale) = (client.size_of(None).factor, client.scale());
    let wide = 100 * own;
    // As high as it looks to whoever stands there: a rock is of the land, a roof is built by people of any size.
    let above = |high: i32| Box3 {
        low: Pos { x: x - wide, y: y + HEAD_MM * own, z: z - wide },
        high: Pos { x: x + wide, y: y + high * ROOF_MM, z: z + wide },
    };
    let mut covered = false;
    let map: &ff_terrain::Map = client.land();
    map.solids(&above(scale), &mut |_| covered = true);
    client.building().solids(&above(own), &mut |_| covered = true);
    let head = feet.map(|mm| (mm / 1000.0) as f32);
    let mine = map.blocks().spots.iter().any(|s| s.kind != "cache")
        && matches!(expedition(map.places(), head, scale as f32), 7 | 14 | 15);
    let rock = mine || at_place(map.places(), head, scale as f32) == Some(CAVE);
    match () {
        () if !covered => Room::Open,
        () if rock => Room::Cave,
        () => Room::Hall,
    }
}

/// Whose land the player stands on: 0 the wild, then the regions in their order.
fn region(client: &Client, head: Place) -> u8 {
    let [x, z] = [head[0], head[2]].map(|m| (m * 1000.0) as i32);
    client.land().land().home_of(x, z).map_or(0, |r| r as u8 + 1)
}

/// Whose steps can be heard.
#[doc(hidden)]
pub fn walkers(client: &Client) -> Vec<Walker> {
    let me = client.me();
    let walker = |key: u64, player: Option<PlayerId>, feet: [f64; 3], in_air: bool, own: bool, friend: bool| {
        let at = feet.map(|mm| (mm / 1000.0) as f32);
        // Armour is only known of those who have a weapon in the hand; the others wear cloth.
        let sword = client.swords().iter().find(|s| Some(s.player) == player);
        let armour = sword.map_or(0.0, |s| f32::from(((s.gear.0[2] & 3) as u8).max((s.gear.0[3] & 3) as u8)) / 3.0);
        let size = client.size_of(player.filter(|_| !own).map(|p| p.0)).factor as f32;
        Walker { key, at, size, ground: ground(client, feet, size as i32), in_air, armour, own, friend }
    };
    // Nobody walks as high above the road as those who sit on a cart.
    let sits = |feet: [f64; 3]| {
        client.carts().iter().any(|c| {
            let high = feet[1] - c.feet[1] - f64::from(ff_client_core::DECK_MM);
            (feet[0] - c.feet[0]).hypot(feet[2] - c.feet[2]) < 3500.0 && high.abs() < 300.0
        })
    };
    let rides = |player: PlayerId| client.vehicles().iter().any(|v| v.rider == Some(player));
    let on_foot =
        client.others().iter().filter(|o| !rides(o.player) && !sits(o.feet) && !o.moving.has(Moving::CROUCHES));
    // Only strangers turn the factory down, or it would swell with every step of the own team.
    let others = on_foot.map(|o| {
        walker(
            u64::from(o.player.0) + 1,
            Some(o.player),
            o.feet,
            o.moving.has(Moving::IN_AIR),
            false,
            o.team == client.team(),
        )
    });
    let own = me.riding.is_none().then(|| walker(0, client.player(), me.feet, !me.on_ground, true, true));
    own.into_iter().chain(others).collect()
}

/// Its place in the list `grounds` of the sounds: the kinds of the land in their order, then
/// gravel, wood and stone, which are built.
fn ground(client: &Client, feet: [f64; 3], size: i32) -> usize {
    const WATER: usize = 6;
    const WOOD: usize = 13;
    const SNOW: usize = 11;
    let [x, y, z] = feet.map(|mm| mm as i32);
    let land = client.land().land();
    let height = land.height(x, z);
    // Before the wood: who swims is far above the bed, too.
    if client.water(x, z).is_some_and(|w| w > y + 30 * size) {
        WATER
    } else if y > height + 60 * size {
        WOOD
    } else {
        let kind = land.ground(x, z) as usize;
        let snowed = client.content().season_look(client.moment().0)[2] >= SNOWED;
        // Grass, forest, heath and road.
        if snowed && matches!(kind, 0 | 1 | 2 | 5) {
            SNOW
        } else {
            kind
        }
    }
}

/// How much wood stands around, and the nearest water.
fn land(client: &Client, head: Place) -> Land {
    const FOREST: usize = 1;
    let land = client.land().land();
    let (mut trees, mut water, mut looked) = (0.0, None, 0.0);
    for ring in 0..4 {
        for n in 0..(ring * 8).max(1) {
            let turn = n as f32 / (ring * 8).max(1) as f32 * std::f32::consts::TAU;
            let away = ring as f32 * AROUND * client.scale() as f32;
            let at = [head[0] + away * turn.sin(), 0.0, head[2] + away * turn.cos()];
            let (x, z) = ((at[0] * 1000.0) as i32, (at[2] * 1000.0) as i32);
            looked += 1.0;
            trees += f32::from(u8::from(land.ground(x, z) as usize == FOREST));
            let level = client.water(x, z).filter(|&w| w > land.height(x, z));
            // Rings go outwards, so the first is the nearest.
            water = water.or(level.map(|w| [at[0], w as f32 / 1000.0, at[2]]));
        }
    }
    Land { trees: (trees / looked * 2.0).min(1.0), water }
}

#[cfg(test)]
mod tests {
    use super::{blocked, expedition, gasp, struck, GearCode, Later, LATER_LOOKS};
    use ff_client_core::NearMachine;
    use ff_terrain::Place;
    use std::collections::BTreeSet;

    fn machine(entity: u32, state: u32) -> NearMachine {
        NearMachine { entity, state, progress: -1, power: 100, recipe: -1, first_store: 0, store_count: 0 }
    }

    /// With few pictures a second there are fewer looks than parts before the next far look.
    #[test]
    fn far_machines_are_told_however_few_looks_there_are() {
        let all: Vec<_> = (0..100).map(|e| machine(e, 0)).collect();
        for looks in 0..=LATER_LOOKS {
            let (mut later, mut told) = (Later::default(), BTreeSet::new());
            for _ in 0..2 {
                told.extend(later.far_look(&all, |m| m.entity < 5).iter().map(|m| m.entity));
                (0..looks).for_each(|_| told.extend(later.look(&[]).iter().map(|m| m.entity)));
            }
            assert_eq!(told.len(), all.len(), "{looks} looks");
        }
    }

    #[test]
    fn of_a_machine_that_came_near_only_the_news_is_told() {
        let mut later = Later::default();
        later.far_look(&[machine(1, 0), machine(2, 0)], |_| false);
        assert_eq!(later.look(&[machine(1, 3)]), [machine(1, 3)]);
    }

    #[test]
    fn breath_is_heard_only_when_short_and_more_when_shorter() {
        assert_eq!(gasp(1.0), None);
        let (some, none) = (gasp(0.4).unwrap(), gasp(0.0).unwrap());
        assert!(none.0 < some.0 && none.1 > some.1);
    }

    #[test]
    fn a_blow_sounds_like_what_met() {
        let of = |gear: [u8; 4]| Some(GearCode::from(gear));
        let plate_legs = of([0, 1, 2, 3]);
        assert_eq!([0, 1, 2, 3, 6].map(|part| struck(of([0; 4]), plate_legs, part)), [0, 1, 1, 2, 2]);
        assert_eq!([4, 5].map(|with| struck(of([with, 0, 0, 0]), plate_legs, 6)), [3, 4]);
        assert_eq!(struck(None, None, -1), 0);
        assert_eq!([0, 4, 5].map(|with| blocked(of([with, 0, 0, 0]), of([6, 0, 0, 0]))), [0, 1, 2]);
    }

    #[test]
    fn each_extraction_map_and_its_houses_have_their_sound() {
        let at = |kind: &str, x| Place { kind: kind.into(), x, z: 0 };
        let kings = [at("toll_bridge", 0), at("inn_yard", 200_000)];
        assert_eq!(expedition(&kings, [500.0, 0.0, 0.0], 1.0), 8);
        assert_eq!(expedition(&kings, [201.0, 0.0, 0.0], 1.0), 9);
        assert_eq!(expedition(&[at("great_headframe", 0)], [500.0, 0.0, 0.0], 1.0), 7);
        assert_eq!(expedition(&[at("sunken_abbey", 0)], [0.0; 3], 1.0), 6);
    }

    #[test]
    fn every_defence_has_its_own_alarm() {
        let tools = ["tripwire", "goose_pen", "kennel", "watch_post", "spike_bed", "snare"];
        assert_eq!(tools.map(super::alarm_of), [0, 1, 4, 6, 7, 8]);
        // A machine that is being robbed rings the bell in its hub.
        assert_eq!(super::alarm_of("hearth"), 2);
    }

    #[test]
    fn a_raid_of_the_own_team_ends_with_its_cue() {
        use ff_client_core::{RaidLoot, RaidReport};
        let loot = |part| vec![RaidLoot { item: ff_content::ItemId(1), amount: 1, part, from: None }];
        let cue = |by: bool, at: bool, lost: Vec<RaidLoot>, won: Vec<RaidLoot>| {
            let side = |was: bool| was.then(Vec::new);
            super::raid_cue(&RaidReport { by: side(by), at: side(at), lost, won, ..RaidReport::default() })
        };
        // Raided: won when the walls kept everything, lost when a sack of goods got away.
        assert_eq!(cue(true, false, vec![], vec![]), Some(2));
        assert_eq!(cue(true, false, loot(false), vec![]), Some(3));
        // Raiding: something brought home, or nothing.
        assert_eq!(cue(false, true, vec![], loot(false)), Some(2));
        assert_eq!(cue(false, true, vec![], vec![]), Some(3));
        // Both: the key part counts for more than sacks.
        assert_eq!(cue(true, true, loot(false), loot(true)), Some(2));
        assert_eq!(cue(true, true, loot(true), loot(true)), Some(3));
        assert_eq!(super::raid_cue(&RaidReport::default()), None);
    }

    #[test]
    fn the_cave_keeps_its_number() {
        let book = ff_sound::Book::new().unwrap();
        assert_eq!(book.lands[super::CAVE].name, "cave");
    }

    #[test]
    fn places_of_the_big_map_have_their_sound() {
        let places =
            [Place { kind: "village".into(), x: 100_000, z: 0 }, Place { kind: "visitor_gate".into(), x: 0, z: 0 }];
        assert_eq!(super::at_place(&places, [130.0, 0.0, 0.0], 1.0), Some(17));
        assert_eq!(super::at_place(&places, [0.0; 3], 1.0), Some(25));
        assert_eq!(super::at_place(&places, [50.0, 0.0, 50.0], 1.0), None);
        // Where the land is twelve times as large, it reaches twelve times as far.
        assert_eq!(super::at_place(&places, [340.0, 0.0, 0.0], 12.0), Some(17));
    }
}
