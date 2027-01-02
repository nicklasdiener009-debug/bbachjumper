//! Tells `ff-drawing` what stands and moves in the running game. It decides how that looks.

use crate::clock::House;
use crate::far::Far;
use crate::feet::Feet;
use crate::looks::look;
use crate::places::Places;
use ff_api::{Box3, BuildKind, EntityId, Ground};
use ff_base::Pos;
use ff_client_core::carts;
use ff_client_core::{Client, MachineState, Near, NearMachine, NearStore, Shape};
use ff_content::{Content, Flow, Form, ItemId, MachineId, MachineKind, PortKind, RecipeId, TransportId, TransportKind};
use ff_drawing::{
    read, wrapped, Cycle, Load, Machine, Mover, OnBelt, Rope, Scene, Sign, State, Store, Table, Vec3, What, Work,
    ALL_GONE, TICK,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Rails are laid in straight pieces about this long, so that they follow the land.
const TRACK_PIECE_MM: f64 = 4000.0;
/// Trains are drawn round a corner over this much on both sides, and so is their track.
const TRACK_BEND_MM: f64 = 1500.0;

/// Goods are drawn within this many metres of the player, every tick.
const GOODS_WITHIN: f64 = 80.0;
/// Whether machines and belts run is looked up as far as their movement is drawn, but less often.
const STATES_WITHIN: f64 = 220.0;
const STATES_EVERY: u64 = 10;
/// So often the signs of all machines of the team are brought up to date, also those farther than
/// `STATES_WITHIN`: every 3 seconds.
const FAR_STATES_EVERY: u64 = 60;
/// Signal ropes are drawn this near to the player, and looked at as often as signals move on.
const ROPES_WITHIN: f64 = 100.0;
const ROPES_EVERY: u64 = 5;
/// Logs in rivers are drawn within so many metres.
const LOGS_WITHIN: f32 = 250.0;
/// Turns of the drive shaft per second.
pub const SHAFT: f32 = 0.5;
/// Litres per second that are drawn at full speed, and that speed in metres per second.
const FULL_FLOW: (f32, f32) = (50.0, 2.0);
/// Ticks for which an empty pipe is still drawn full, because machines that take a little now and
/// then leave it empty in between.
const DRAINS: u64 = 100;
/// Between two goods on a full belt, as in `crates/world`.
const GOODS_APART: f32 = 0.6;
/// Metres within which a player loads a horse or a hand cart.
const LOADS_WITHIN: f32 = 6.0;
/// Millimetres; blocks are looked up by the squares they touch.
const SQUARE: i32 = 8000;
/// In a world with a scale nothing that was built hides behind haze at [`ALL_GONE`], which is no more than 100 m of the
/// land there. So many metres of a small builder are needed until a machine is as good as invisible to everybody.
const BUILT_GONE: f32 = 3000.0;
/// Of so many things built just now it waits until they are in sight.
const PLACED_MOST: usize = 200;

pub struct Drawing {
    /// What was built.
    scene: Scene,
    /// The land's own things, in a world with a scale. In every other they are in `scene` too.
    land: Scene,
    scale: i32,
    built: Places,
    /// Text ids of what was built and has no model, and how many of them were told.
    missing: Vec<String>,
    told: usize,
    known: BTreeMap<EntityId, Known>,
    /// The blocks in each square of land, for the legs of belts.
    blocks: BTreeMap<(i32, i32), BTreeSet<EntityId>>,
    /// Doors and gates.
    doors: BTreeSet<EntityId>,
    /// Told to be just built, but not in sight yet.
    placed: BTreeSet<EntityId>,
    /// The posts whose clockwork guard has stepped off. They are not drawn, or it would be seen twice.
    off_post: BTreeSet<EntityId>,
    /// As the client told them when the signs were last put up.
    crests: Vec<(ff_api::TeamId, u8)>,
    pipes: BTreeMap<u32, Flowing>,
    /// The models of horses and carts, looked up once.
    movers: BTreeMap<TransportId, Option<u32>>,
    /// The rail routes that are laid, with the points they were laid through.
    tracks: BTreeMap<EntityId, Vec<(i32, i32)>>,
    /// `None` after a shaft was built or taken away.
    drives: Option<Drives>,
    tick: Option<u64>,
    /// The tick at which the ropes were last looked at.
    roped: u64,
    /// Where all this stands, as soon as the server has said it.
    old_machines: u32,
    world: Option<u64>,
    /// Never goes back, or every movement would jump.
    now: f64,
    house: House,
    far: Far,
    /// The look each machine shows that has several.
    looks: BTreeMap<u32, &'static str>,
    feet: Feet,
    pub table: Table,
    pub land_table: Table,
}

/// What hangs together on drive shafts.
#[derive(Default)]
struct Drives {
    /// The number of the drive that a machine or gearbox belongs to.
    of: BTreeMap<EntityId, usize>,
    /// The shafts of each drive, and whether the power comes from their end.
    shafts: Vec<Vec<(EntityId, bool)>>,
}

/// What a pipe shows.
#[derive(Default)]
struct Flowing {
    /// Metres per second.
    speed: f32,
    /// 0xrrggbb, 0 while it is empty.
    color: u32,
    /// The last tick with something in it.
    seen: u64,
}

struct Known {
    shape: Shape,
    /// Whether there is a model for it.
    drawn: bool,
    squares: Vec<(i32, i32)>,
    /// What a block fills.
    solid: Option<Box3>,
    /// The maker's mark that stands by it.
    crest: Option<u8>,
    /// How often it has been improved and what is fitted to it (a bit for each of `FITTED_MARKS`),
    /// as far as that was asked.
    rank: Option<(u8, u8)>,
}

/// A sign is drawn as a thing of its own, under the number of its machine with this bit.
const SIGN: u32 = 1 << 31;
/// So is the post with a brass band for each time it was improved.
const RANK: u32 = 1 << 30;
/// And what hangs on that post for what is fitted, each kind with its own number in bits 26 and 27.
const FITTED: u32 = 1 << 29;
/// A tool, a drive, a mount, and the parts for speed, which share one mark.
const FITTED_MARKS: [&str; 4] = ["part_mark_tool", "part_mark_drive", "part_mark_mount", "part_mark_speed"];
/// A machine's tier is asked again at every this many looks at the states, a few machines each time.
const RANKED_EVERY: u64 = 8;
/// Numbers in the scene for what belongs to the land: far above any that a world gives out.
const OLD_MACHINES: u32 = 0xf000_0000;

impl Drawing {
    /// `marks` is the text that `ff_drawing::read` explains.
    pub fn new(marks: &str) -> Result<Self, String> {
        Ok(Self::with(Scene::new(read(marks)?), Scene::new(read(marks)?)))
    }

    fn with(scene: Scene, land: Scene) -> Self {
        Self {
            scene,
            land,
            scale: 1,
            built: Places::PLAIN,
            missing: vec![],
            told: 0,
            known: BTreeMap::new(),
            blocks: BTreeMap::new(),
            doors: BTreeSet::new(),
            placed: BTreeSet::new(),
            off_post: BTreeSet::new(),
            crests: vec![],
            pipes: BTreeMap::new(),
            movers: BTreeMap::new(),
            tracks: BTreeMap::new(),
            drives: None,
            tick: None,
            roped: 0,
            old_machines: 0,
            world: None,
            now: 0.0,
            house: House::default(),
            far: Far::default(),
            looks: BTreeMap::new(),
            feet: Feet::default(),
            table: Table::default(),
            land_table: Table::default(),
        }
    }

    /// Draws everything anew, from another nought or in a world of another scale. The engine sees that by
    /// [`Self::scale`] and [`Self::origin`], and drops what it has.
    fn begin(&mut self, scale: i32, built: Places) {
        let (mut scene, mut land) = (std::mem::take(&mut self.scene), std::mem::take(&mut self.land));
        scene.begin(built.origin, if scale == 1 { ALL_GONE } else { BUILT_GONE });
        land.begin([0, 0], ALL_GONE);
        let old = std::mem::replace(self, Self::with(scene, land));
        (self.scale, self.built) = (scale, built);
        (self.missing, self.told) = (old.missing, old.told);
        (self.placed, self.world, self.now) = (old.placed, old.world, old.now);
    }

    /// So many times larger than a metre of what was built is one of the land.
    pub fn scale(&self) -> i32 {
        self.scale
    }

    /// Where nought of `table` is, in squares of 64 m east and north. That of `land_table` is always nought of the world.
    pub fn origin(&self) -> [i32; 2] {
        self.built.origin
    }

    /// The picture that the land's own things belong in, and its places.
    fn of_land(&mut self) -> (&mut Scene, Places) {
        (if self.scale == 1 { &mut self.scene } else { &mut self.land }, Places::of_land(self.scale))
    }

    /// Horses and carts of the last picture: feet in steps of `Pos`, which way they face, and steps a second.
    pub fn carts(&self) -> impl Iterator<Item = (EntityId, [f64; 3], f32, f64)> + '_ {
        let all = [(&self.table, self.built), (&self.land_table, Places::of_land(self.scale))];
        all.into_iter().flat_map(|(table, places)| {
            table.moved.iter().map(move |m| {
                let speed = f64::from(m.data[1].abs() * std::f32::consts::TAU * ff_drawing::WHEEL);
                (EntityId(m.entity), places.exact(m.at), m.facing.turn, speed * 1000.0 * f64::from(places.unit))
            })
        })
    }

    /// Everything for the next picture. `built` and `gone`: what the client told since the last call.
    /// `placed`: what of it was built just now, not only came into sight; it builds itself before everybody's eyes.
    pub fn show(&mut self, client: &Client, built: &[EntityId], placed: &[EntityId], gone: &[EntityId]) -> &Table {
        self.show_at(client, client.scale(), built, placed, gone)
    }

    /// The same as if the world had this scale.
    #[doc(hidden)]
    pub fn show_at(
        &mut self,
        client: &Client,
        scale: i32,
        built: &[EntityId],
        placed: &[EntityId],
        gone: &[EntityId],
    ) -> &Table {
        let (tick, part) = client.moment();
        gone.iter().for_each(|&e| self.take_away(e));
        let crossed = client.world_id().is_some_and(|w| self.world.replace(w).is_some_and(|before| before != w));
        if crossed {
            // A crossing: everything of the world before is gone, and this one counts its own ticks. A round is younger.
            (self.tick, self.now) = (None, 0.0);
        }
        let feet = client.me().feet;
        let built_from = if scale == self.scale { self.built } else { Places::PLAIN }.of_built(scale, feet);
        if (scale, built_from) != (self.scale, self.built) {
            self.begin(scale, built_from);
        }
        let first = self.tick.is_none();
        if first {
            self.stand_old_machines(client);
        }
        let mut new: Vec<(EntityId, &Shape)> = if first {
            client.building().all().map(|(e, b)| (e, &b.shape)).collect()
        } else {
            built.iter().filter_map(|&e| Some((e, &client.building().get(e)?.shape))).collect()
        };
        // Lines last, because they stand on the others.
        new.sort_by_key(|(_, shape)| matches!(shape, Shape::Line { .. }));
        new.into_iter().for_each(|(e, shape)| self.put_up(client, e, shape));
        self.feet.show(&mut self.scene, client, self.built);
        self.placed.extend(placed);
        let here: Vec<EntityId> = self.placed.iter().copied().filter(|e| self.known.contains_key(e)).collect();
        here.into_iter().for_each(|e| self.scene.stands_up(e.0));
        // The news and the thing itself may come one after the other, but not long.
        self.placed.retain(|e| !self.known.contains_key(e));
        if self.placed.len() > PLACED_MOST {
            self.placed.clear();
        }
        if client.progress().crests != self.crests {
            self.crests.clone_from(&client.progress().crests);
            let signed: Vec<EntityId> = self.known.iter().filter(|k| k.1.crest.is_some()).map(|k| *k.0).collect();
            signed.into_iter().for_each(|e| self.sign(client, e));
        }
        if self.tick.is_none_or(|t| tick > t) {
            self.now = self.now.max(tick as f64 * TICK);
            self.scene.tick(self.now);
            self.land.tick(self.now);
            for &door in &self.doors {
                self.scene.door(door.0, client.building().shut(door) == Some(true), false);
            }
            self.look(client, tick, first);
            self.step_off(client);
            self.tick = Some(tick);
        }
        self.now = self.now.max((tick as f64 + f64::from(part)) * TICK);
        // From far away it draws with fewer copies.
        self.scene.look(self.built.point(feet));
        self.land.look(Places::of_land(scale).point(feet));
        let (place, now) = (self.built, self.now);
        let (land, earth) =
            if scale == 1 { (&mut self.scene, place) } else { (&mut self.land, Places::of_land(scale)) };
        self.house.show(land, client, earth, now);
        self.far.signs(land, client, earth);
        self.far.tall(&mut self.scene, client, place);
        self.lay_track(client);
        self.show_moving(client, feet);
        self.show_loose(client, feet);
        self.table.fill(&mut self.scene, self.now);
        self.land_table.fill(&mut self.land, self.now);
        for table in [&mut self.table, &mut self.land_table] {
            table.clock = wrapped(self.now) as f32;
        }
        &self.table
    }

    /// Horses, carts and boats.
    fn show_moving(&mut self, client: &Client, feet: [f64; 3]) {
        let (now, built, earth) = (self.now, self.built, Places::of_land(self.scale));
        let (mut small, mut large) = (self.moving(client, false), self.moving(client, true));
        let ground = |places: Places| {
            move |at: Vec3| {
                let [x, _, z] = places.steps(at);
                places.metres(client.land().height(x, z))
            }
        };
        if self.scale == 1 {
            small.append(&mut large);
        }
        self.scene.moving(now, built.point(feet), &small, ground(built));
        self.land.moving(now, earth.point(feet), &large, ground(earth));
    }

    /// Heaps of goods, what was fitted into outlines, and logs in rivers.
    fn show_loose(&mut self, client: &Client, feet: [f64; 3]) {
        let one = |at: Vec3, item: ItemId, n: u32| (at, vec![(u32::from(item.0), n)]);
        let (built, earth) = (self.built, Places::of_land(self.scale));
        // Nobody tall could find a heap of goods that are as small as a factory's, so it is as large as who looks.
        let heaps = |places: Places| {
            client.parcels().values().map(move |p| {
                (places.of(&p.pos), p.items.iter().map(|&(item, n)| (u32::from(item.0), n)).collect::<Vec<_>>())
            })
        };
        let small = self.scale == 1 || client.size_of(None).factor == 1;
        let fitted = client.fitted().map(|(at, item, n)| one(built.of(&at), item, n));
        // Logs in a river, as far as anyone makes out a log.
        let eye = earth.point(feet);
        let logs = client.floating().map(|(at, item)| (earth.point(at.map(|m| f64::from(m) * 1000.0)), item));
        let logs = logs.filter(|(at, _)| (at.x - eye.x).hypot(at.z - eye.z) < LOGS_WITHIN);
        let logs = logs.map(|(at, item)| one(at, item, 1));
        if self.scale == 1 {
            self.scene.loose(heaps(built).chain(fitted).chain(logs));
            return;
        }
        self.scene.loose(heaps(built).filter(|_| small).chain(fitted));
        self.land.loose(heaps(earth).filter(|_| !small).chain(logs));
    }

    /// The blocks that reach into a square of `square`.
    pub fn blocks_in(&self, square: (i32, i32)) -> Option<&BTreeSet<EntityId>> {
        self.blocks.get(&square)
    }

    /// The clock of the last picture, and how a machine turns by it.
    pub fn clock(&self) -> f32 {
        self.table.clock
    }

    pub fn cycle(&self, entity: EntityId) -> Option<Cycle> {
        self.scene.machine_cycle(entity.0)
    }

    /// Holds something above its place while it is put down or taken away; `None` hides it.
    pub fn raise(&mut self, entity: EntityId, by: Option<f32>) {
        self.scene.raise(entity.0, by);
    }

    /// The next text id that was built and has no model. Each comes once.
    pub fn missing(&mut self) -> Option<&str> {
        let name = self.missing.get(self.told)?;
        self.told += 1;
        Some(name)
    }

    fn mover(&mut self, content: &Content, kind: TransportId) -> Option<u32> {
        if let Some(&known) = self.movers.get(&kind) {
            return known;
        }
        let name = &content.transport(kind)?.id;
        let model = self.scene.model(name);
        if model.is_none() && !self.missing.contains(name) {
            self.missing.push(name.clone());
        }
        self.movers.insert(kind, model);
        model
    }

    /// Horses, hand carts and horse carts, where they are in this picture: those as large as the land, or those as small
    /// as what was built.
    fn moving(&mut self, client: &Client, large: bool) -> Vec<Mover> {
        let content = client.content();
        let places = if large { Places::of_land(self.scale) } else { self.built };
        let wanted = |kind: TransportId| content.transport(kind).is_some_and(|t| of_the_land(t.kind) == large);
        let place = |feet: [f64; 3]| places.point(feet);
        let per_second = |mm: f64| (mm / 1000.0 / f64::from(places.unit)) as f32;
        let heading = |h: u16| f32::from(h) / 65536.0 * std::f32::consts::TAU;
        let me = place(client.me().feet);
        let mut out = vec![];
        // The animals' part of the engine draws a clockwork hound on its bones.
        for v in client.vehicles().iter().filter(|v| v.hound.is_none() && wanted(v.kind)) {
            let Some(model) = self.mover(content, v.kind) else { continue };
            let at = place(v.feet);
            out.push(Mover {
                id: v.entity.0,
                what: match content.transport(v.kind).map(|t| t.kind) {
                    Some(TransportKind::Mount) => What::Horse,
                    Some(TransportKind::Rail) => What::RailCart,
                    Some(TransportKind::Boat) => What::Barge,
                    Some(TransportKind::Skiff) => What::Skiff,
                    Some(TransportKind::SteamWagon) => What::SteamWagon,
                    Some(TransportKind::Airship) => What::Airship,
                    _ => What::HandCart,
                },
                model,
                at,
                turn: heading(v.heading),
                speed: per_second(v.speed.into()),
                down: v.down,
                load: load(
                    content,
                    v.kind,
                    v.traits.load,
                    v.luggage.as_ref().map(|l| l.iter().map(|s| (s.item, s.amount))),
                ),
                beside: Some(me).filter(|&me| (me - at).length() < LOADS_WITHIN),
            });
        }
        if client.carts().is_empty() {
            return out;
        }
        let horse = (0..).map(TransportId).zip(&content.transports).find(|(_, t)| t.kind == TransportKind::Mount);
        let horse = horse.and_then(|(id, _)| self.mover(content, id));
        for c in client.carts().iter().filter(|c| wanted(c.kind)) {
            let Some(model) = self.mover(content, c.kind) else { continue };
            // At a stop goods come from the yard, or go there.
            let stop = c.trip.as_ref().and_then(|t| client.routes().get(&t.route)?.get(usize::from(t.stop)));
            let yard = stop.filter(|_| c.speed == 0.0).and_then(|s| match &client.building().get(s.yard)?.shape {
                Shape::Block { pos, .. } => Some(places.of(pos)),
                Shape::Line { .. } => None,
            });
            // Only a cart on the road has a horse in front.
            let what = match (content.transport(c.kind).map(|t| t.kind), horse) {
                (Some(TransportKind::Rail), _) => What::RailCart,
                (Some(TransportKind::Boat), _) => What::Barge,
                (_, Some(horse)) => What::Cart { horse },
                _ => continue,
            };
            out.push(Mover {
                id: c.entity.0,
                what,
                model,
                at: place(c.feet),
                turn: heading(c.heading),
                speed: per_second(c.speed),
                down: false,
                load: load(content, c.kind, 100, c.trip.as_ref().map(|t| t.luggage.iter().copied())),
                beside: yard,
            });
        }
        out
    }

    fn step_off(&mut self, client: &Client) {
        let post = |player: u32| player.checked_sub(ff_api::BASE_GUARDS).map(EntityId);
        let off: BTreeSet<EntityId> = client.others().iter().filter_map(|o| post(o.player.0)).collect();
        for (posts, by) in [(off.difference(&self.off_post), None), (self.off_post.difference(&off), Some(0.0))] {
            for post in posts {
                self.scene.raise(post.0, by);
                self.feet.step_off(*post, by.is_none());
            }
        }
        self.off_post = off;
    }

    /// The broken machines of the land, which stand there from the start. Stand-ins: a machine
    /// that there is a model for, at rest and turned by where it lies.
    fn stand_old_machines(&mut self, client: &Client) {
        let mut count = std::mem::take(&mut self.old_machines);
        let (scene, places) = self.of_land();
        let models: Vec<u32> = client.content().machines.iter().filter_map(|m| scene.model(&m.id)).collect();
        if models.is_empty() {
            return;
        }
        // After a crossing those of the land before are gone.
        (0..std::mem::take(&mut count)).for_each(|n| scene.remove(OLD_MACHINES + n));
        for (n, place) in client.land().old_machines().enumerate() {
            count += 1;
            let any = place.x.unsigned_abs().wrapping_mul(31).wrapping_add(place.z.unsigned_abs()) as usize;
            let at = places.of(&Pos::new(place.x, client.land().height(place.x, place.z), place.z));
            let turn = (any % 360) as f32 * std::f32::consts::PI / 180.0;
            scene.build_structure(OLD_MACHINES + n as u32, models[any % models.len()], at, turn);
        }
        self.old_machines = count;
    }

    /// The rails of the team's rail routes, along the land from each stop to the next.
    fn lay_track(&mut self, client: &Client) {
        let Some(model) = self.scene.model("rail_track") else { return };
        let content = client.content();
        let yard = |e: EntityId| match &client.building().get(e)?.shape {
            Shape::Block { kind: BuildKind::Machine { id }, pos, .. } => Some((carts::yard_kind(content, *id)?, *pos)),
            _ => None,
        };
        let now: BTreeMap<EntityId, Vec<(i32, i32)>> = client
            .routes()
            .iter()
            .filter_map(|(&route, stops)| {
                let mut points = vec![];
                for stop in stops.iter().chain(stops.first()) {
                    let (way, pos) = yard(stop.yard)?;
                    if way != TransportKind::Rail {
                        return None;
                    }
                    points.push((pos.x, pos.z));
                    points.extend(stop.via.iter().map(|p| (p.x, p.z)));
                }
                // The last stop's own points lead back to the first, whose points do not follow it.
                points.truncate(points.len() - stops.first()?.via.len());
                Some((route, points))
            })
            .collect();
        if now == self.tracks {
            return;
        }
        for route in self.tracks.keys() {
            self.scene.remove(route.0);
        }
        let places = self.built;
        let ground = |x: i32, z: i32| {
            let land = client.land().height(x, z);
            let y = client.land().land().water(x, z).map_or(land, |w| w.max(land));
            places.of(&Pos::new(x, y, z))
        };
        for (route, points) in &now {
            let points = bent(points);
            let mut laid: Vec<Vec3> = points.first().map(|&(x, z)| ground(x, z)).into_iter().collect();
            for pair in points.windows(2) {
                let ((ax, az), (bx, bz)) = (pair[0], pair[1]);
                let far = f64::from(bx - ax).hypot(f64::from(bz - az));
                let pieces = (far / TRACK_PIECE_MM).ceil().max(1.0) as i32;
                laid.extend((1..=pieces).map(|k| {
                    let part = |a: i32, b: i32| a + (i64::from(b - a) * i64::from(k) / i64::from(pieces)) as i32;
                    ground(part(ax, bx), part(az, bz))
                }));
            }
            self.scene.build_line(route.0, model, &laid, 0.0);
        }
        self.tracks = now;
    }

    fn take_away(&mut self, entity: EntityId) {
        let Some(known) = self.known.remove(&entity) else { return };
        let on = |d: &Drives| d.of.contains_key(&entity) || d.shafts.iter().flatten().any(|s| s.0 == entity);
        if self.drives.as_ref().is_some_and(on) {
            self.drives = None;
        }
        self.doors.remove(&entity);
        self.pipes.remove(&entity.0);
        self.looks.remove(&entity.0);
        if known.drawn {
            self.scene.remove(entity.0);
        }
        if known.crest.is_some() {
            self.scene.remove(entity.0 | SIGN);
        }
        known.solid.into_iter().for_each(|place| self.feet.changed(entity, place));
        if known.rank.is_some_and(|r| r != (0, 0)) {
            self.unrank(entity);
        }
        for square in known.squares {
            if let Some(here) = self.blocks.get_mut(&square) {
                here.remove(&entity);
                if here.is_empty() {
                    self.blocks.remove(&square);
                }
            }
        }
    }

    fn put_up(&mut self, client: &Client, entity: EntityId, shape: &Shape) {
        // Told twice, it goes on as it is.
        if self.known.get(&entity).is_some_and(|k| k.shape == *shape) {
            return;
        }
        self.take_away(entity);
        let content = client.content();
        let name = match shape {
            Shape::Block { kind: BuildKind::Machine { id }, .. } => content.machine(*id).map(|m| &m.id),
            Shape::Block { kind: BuildKind::Junction { id } | BuildKind::Vehicle { id }, .. } => {
                content.transport(*id).map(|t| &t.id)
            }
            Shape::Block { kind: BuildKind::Structure { id }, .. } => content.structure(*id).map(|s| &s.id),
            Shape::Line { kind, .. } => content.transport(*kind).map(|t| &t.id),
        };
        let model = name.and_then(|n| self.scene.model(n));
        if let Some(name) = name.filter(|n| model.is_none() && !self.missing.contains(n)) {
            self.missing.push(name.clone());
        }
        if let Some(model) = model {
            match shape {
                Shape::Block { kind, pos, turn } => {
                    let (at, turn) = (self.built.of(pos), f32::from(*turn) * std::f32::consts::FRAC_PI_2);
                    match kind {
                        BuildKind::Structure { .. } => {
                            self.scene.build_structure(entity.0, model, at, turn);
                            if let Some(shut) = client.building().shut(entity) {
                                self.scene.door(entity.0, shut, true);
                                self.doors.insert(entity);
                            }
                        }
                        BuildKind::Junction { id } if !is_gearbox(content, *id) => {
                            self.scene.build_junction(entity.0, model, at, turn)
                        }
                        _ => self.scene.build_machine(entity.0, Machine { model, at, turn, speed: SHAFT }),
                    }
                }
                Shape::Line { kind, points, .. } => {
                    let points: Vec<Vec3> = points.iter().map(|p| self.built.of(p)).collect();
                    if is_shaft(content, *kind) {
                        self.drives = None;
                        self.scene.build_shaft(entity.0, model, &points);
                    } else if content.transport(*kind).is_some_and(|t| t.kind == TransportKind::Pipe) {
                        self.scene.build_pipe(entity.0, model, &points);
                        self.pipes.insert(entity.0, Flowing::default());
                    } else {
                        let speed = belt_speed(content, *kind);
                        if content.transport(*kind).is_some_and(|t| t.kind == TransportKind::Lift) {
                            self.scene.build_lift(entity.0, model, &points, speed);
                        } else {
                            self.scene.build_line(entity.0, model, &points, speed);
                        }
                        self.scene.line_state(entity.0, true);
                    }
                    self.stand(client, entity, *kind);
                }
            }
        }
        let mut squares = vec![];
        let solid = client.building().solid(entity).filter(|_| matches!(shape, Shape::Block { .. }));
        if let Some(b) = solid {
            self.feet.changed(entity, b);
            let (from, to) = (square(b.low.x, b.low.z), square(b.high.x, b.high.z));
            squares = (from.0..=to.0).flat_map(|x| (from.1..=to.1).map(move |z| (x, z))).collect();
            squares.iter().for_each(|s| _ = self.blocks.entry(*s).or_default().insert(entity));
        }
        self.known.insert(
            entity,
            Known { shape: shape.clone(), drawn: model.is_some(), squares, solid, crest: None, rank: None },
        );
        self.sign(client, entity);
    }

    /// Stands the maker's mark of its team at a corner of a machine, or changes it.
    fn sign(&mut self, client: &Client, entity: EntityId) {
        let Some(built) = client.building().get(entity) else { return };
        if !matches!(built.shape, Shape::Block { kind: BuildKind::Machine { .. }, .. }) {
            return;
        }
        let crest = client.crest(built.team);
        let model = self.scene.model(&format!("makers_mark_{crest}"));
        let (Some(model), Some(solid)) = (model, client.building().solid(entity)) else { return };
        let Some(known) = self.known.get_mut(&entity) else { return };
        if known.crest.replace(crest).is_some() {
            self.scene.remove(entity.0 | SIGN);
        }
        // Just outside the corner, across it.
        let at = self.built.of(&solid.low) + Vec3::new(-0.15, 0.0, -0.15);
        self.scene.build_structure(entity.0 | SIGN, model, at, -std::f32::consts::FRAC_PI_4);
    }

    fn stand(&mut self, client: &Client, line: EntityId, kind: TransportId) {
        // Which stand, and for what height it is made.
        let (name, made) = match client.content().transport(kind).map(|t| t.kind) {
            Some(TransportKind::Belt | TransportKind::Lift) => ("belt_leg", 1.0),
            Some(TransportKind::Shaft) => ("shaft_leg", 1.5),
            Some(TransportKind::Pipe) => ("pipe_leg", 2.5),
            _ => return,
        };
        let Some(leg) = self.scene.model(name) else { return };
        let Self { scene, blocks, known, built, .. } = self;
        scene.stand_line(line.0, leg, made, |at| {
            let [x, y, z] = built.steps(at);
            let below = blocks.get(&square(x, z)).into_iter().flatten().filter_map(|block| {
                let b = client.building().solid(*block)?;
                if !(b.low.x..=b.high.x).contains(&x) || !(b.low.z..=b.high.z).contains(&z) || b.low.y > y {
                    return None;
                }
                let structure =
                    matches!(known.get(block)?.shape, Shape::Block { kind: BuildKind::Structure { .. }, .. });
                Some((b.high.y, structure && b.high.y <= y))
            });
            rests_on(client.land().height(x, z), below).map(|mm| built.metres(mm))
        });
    }

    /// What runs through the pipes nearby.
    fn flow(&mut self, content: &Content, near: &Near) {
        for p in &near.pipes {
            let Some(pipe) = self.pipes.get_mut(&p.entity) else { continue };
            if let Some(color) = color(content, p.liquid) {
                (pipe.color, pipe.seen) = (color, near.tick);
            }
            // Liquid is shared out once a second and unevenly, and it is heavy: it gains speed slowly.
            let goal = (p.litres as f32 / FULL_FLOW.0).min(1.0) * FULL_FLOW.1;
            pipe.speed += (goal - pipe.speed) * 0.3;
            if near.tick.saturating_sub(pipe.seen) > DRAINS {
                (pipe.color, pipe.speed) = (0, 0.0);
            }
            // In steps, because each change is sent to the engine. Even a little is seen to run.
            let speed = if pipe.speed < 0.01 { 0.0 } else { (pipe.speed * 5.0).ceil() / 5.0 };
            self.scene.pipe_state(p.entity, pipe.color, speed);
        }
    }

    /// What machines do and what lies on belts, at a new tick.
    fn look(&mut self, client: &Client, tick: u64, first: bool) {
        let middle = client.me().feet;
        if first || tick.is_multiple_of(FAR_STATES_EVERY) {
            self.states(client.content(), &client.machine_states());
        }
        if first || tick.is_multiple_of(STATES_EVERY) {
            let near = client.near(middle, STATES_WITHIN * 1000.0);
            self.states(client.content(), &near);
            self.shafts(client.content(), &near);
            self.flow(client.content(), &near);
            self.looks(client, &near);
            self.ranks(client, &near, tick / STATES_EVERY);
        }
        if first || tick >= self.roped + ROPES_EVERY {
            self.roped = tick;
            self.ropes(client);
        }
        let near = client.near(middle, GOODS_WITHIN * 1000.0);
        self.states(client.content(), &near);
        for m in &near.machines {
            if let Some(work) = self.work(client.content(), &near, m) {
                self.scene.machine_work(m.entity, &work);
            }
        }
        let mut goods = vec![];
        for b in &near.belts {
            goods.clear();
            let on = &near.goods[b.first_good as usize..][..b.good_count as usize];
            goods.extend(on.iter().map(|g| OnBelt { good: g.item as u32, at: g.along }));
            self.scene.line_goods(b.entity, &goods);
        }
    }

    /// The signal ropes of the own team, from the top of one thing to the top of the other, or from the middle of a
    /// watched belt.
    fn ropes(&mut self, client: &Client) {
        let [off, on] = ["signal_rope", "signal_rope_on"].map(|name| self.scene.model(name));
        let Some(off) = off else { return };
        let places = self.built;
        let top = |entity: EntityId| -> Option<Vec3> {
            if let Shape::Line { points, .. } = &client.building().get(entity)?.shape {
                let middle = points.len() / 2;
                let (a, b) = (places.of(points.get(middle.checked_sub(1)?)?), places.of(points.get(middle)?));
                return Some(a + (b - a) * 0.5);
            }
            let solid = client.building().solid(entity)?;
            let (low, high) = (places.of(&solid.low), places.of(&solid.high));
            Some(Vec3::new((low.x + high.x) / 2.0, high.y, (low.z + high.z) / 2.0))
        };
        let seen = client.ropes(client.me().feet, ROPES_WITHIN * 1000.0).into_iter().filter_map(|r| {
            let model = if r.on { on.unwrap_or(off) } else { off };
            Some(((r.to.0, r.nth), Rope { model, from: top(r.from)?, to: top(r.to)? }))
        });
        self.scene.ropes(seen);
    }

    fn states(&mut self, content: &Content, near: &Near) {
        for (m, &speed) in near.machines.iter().zip(&near.speeds) {
            let kind = self.machine(m.entity).and_then(|id| content.machine(id)).map(|m| m.kind);
            // A store stands still, and a splitter runs with its belts.
            if kind.is_some_and(|k| k != MachineKind::Storage) {
                self.scene.machine_speed(m.entity, SHAFT * pace(speed, m) / 100.0);
            }
            self.scene.machine_state(m.entity, state(kind, m));
            if kind != Some(MachineKind::Storage) {
                self.scene.sign(m.entity, sign(kind, m));
            }
            if let Some(full) = held(content, self.machine(m.entity), near, m) {
                self.scene.fill(m.entity, full);
            }
            if kind == Some(MachineKind::Storage) {
                let stores = &near.stores[m.first_store as usize..][..m.store_count as usize];
                let liquid = stores.iter().filter(|s| s.most > 0).find_map(|s| Some((s, color(content, s.item)?)));
                let (full, color) = liquid.map_or((0.0, 0), |(s, color)| (s.amount as f32 / s.most as f32, color));
                self.scene.tank_level(m.entity, full, color);
                // Chests have slots for anything.
                let slots = self.machine(m.entity).and_then(|id| content.machine(id)).map_or(1, |m| m.slots);
                let stack = |s: &NearStore| {
                    let item = u16::try_from(s.item).ok().and_then(|i| content.item(ItemId(i)));
                    item.map_or(1, |i| i.stack) * u32::from(slots)
                };
                let full = |s: &NearStore| s.amount as f32 / if s.most > 0 { s.most } else { stack(s) }.max(1) as f32;
                self.scene.stock(m.entity, stores.iter().map(full).sum());
            }
        }
        // A site that is sent again stands still for the client only.
        if near.waiting > 0 {
            return;
        }
        for b in &near.belts {
            let on = &near.goods[b.first_good as usize..][..b.good_count as usize];
            // An empty belt runs, a full one that isn't emptied stops.
            self.scene.line_state(b.entity, on.is_empty() || on.iter().any(|g| g.along_next > g.along));
        }
    }

    /// A clamp that burns, an oven that glows, beds that become green.
    fn looks(&mut self, client: &Client, near: &Near) {
        for m in &near.machines {
            let Some(id) = self.machine(m.entity) else { continue };
            let before = self.looks.get(&m.entity).copied();
            let view = || client.machine(EntityId(m.entity));
            let Some(now) = look(client.content(), id, m, before, view) else { continue };
            // What already looked so when it came into sight doesn't change before one's eyes.
            let ago = before.is_some_and(|b| b != now).then_some(0.0);
            self.scene.becomes(m.entity, now, ago);
            self.looks.insert(m.entity, now);
        }
    }

    /// Puts a post by each improved or fitted machine, outside the corner beside that of the maker's
    /// mark, and hangs on it what is fitted.
    fn ranks(&mut self, client: &Client, near: &Near, round: u64) {
        for m in &near.machines {
            let Some(known) = self.known.get(&EntityId(m.entity)) else { continue };
            let turn = u64::from(m.entity) % RANKED_EVERY == round % RANKED_EVERY;
            if known.rank.is_some() && !turn {
                continue;
            }
            let Some(view) = client.machine(EntityId(m.entity)) else { continue };
            let filled = |from: usize, to: usize| view.parts[from..to].iter().any(Option::is_some);
            let slots = [filled(0, 1), filled(1, 2), filled(2, 3), filled(3, view.parts.len())];
            let fitted = (0..4).filter(|&k| slots[k]).fold(0, |all, k| all | 1 << k);
            self.rank(client, EntityId(m.entity), view.tier, fitted);
        }
    }

    fn unrank(&mut self, entity: EntityId) {
        self.scene.remove(entity.0 | RANK);
        for kind in 0..FITTED_MARKS.len() as u32 {
            self.scene.remove(entity.0 | FITTED | kind << 26);
        }
    }

    fn rank(&mut self, client: &Client, entity: EntityId, tier: u8, fitted: u8) {
        let Some(known) = self.known.get_mut(&entity) else { return };
        if known.rank == Some((tier, fitted)) {
            return;
        }
        if known.rank.replace((tier, fitted)).is_some_and(|r| r != (0, 0)) {
            self.unrank(entity);
        }
        if (tier, fitted) == (0, 0) {
            return;
        }
        let Some(solid) = client.building().solid(entity) else { return };
        let (low, high) = (self.built.of(&solid.low), self.built.of(&solid.high));
        let at = Vec3::new(high.x + 0.15, low.y, low.z - 0.15);
        // There are posts for three bands, which is as far as any machine goes.
        let post = format!("tier_mark_{}", tier.min(3));
        let marks = (0..FITTED_MARKS.len()).filter(|k| fitted & 1 << k != 0);
        let marks = marks.map(|k| (entity.0 | FITTED | (k as u32) << 26, FITTED_MARKS[k]));
        for (id, name) in std::iter::once((entity.0 | RANK, post.as_str())).chain(marks) {
            if let Some(model) = self.scene.model(name) {
                self.scene.build_structure(id, model, at, std::f32::consts::FRAC_PI_4);
            }
        }
    }

    /// A shaft turns while an engine on it runs, or while a machine works that needs one.
    fn shafts(&mut self, content: &Content, near: &Near) {
        if self.drives.is_none() {
            self.drives = Some(self.find_drives(content));
        }
        let Some(drives) = self.drives.as_ref().filter(|_| near.waiting == 0) else { return };
        // Of a drive without any machine nearby nothing is known, so it goes on as it is.
        let mut turns: BTreeMap<usize, bool> = BTreeMap::new();
        for m in &near.machines {
            let Some(&drive) = drives.of.get(&EntityId(m.entity)) else { continue };
            let kind = self.machine(m.entity).and_then(|id| content.machine(id));
            if kind.is_some_and(|k| k.power_w > 0 || k.kind == MachineKind::Generator) {
                *turns.entry(drive).or_default() |= works(m);
            }
        }
        for (drive, turns) in turns {
            for &(shaft, back) in &drives.shafts[drive] {
                let speed = if back { -SHAFT } else { SHAFT };
                self.scene.shaft_turns(shaft.0, if turns { speed } else { 0.0 });
            }
        }
    }

    /// Follows the shafts from the engines on.
    fn find_drives(&self, content: &Content) -> Drives {
        let mut at: BTreeMap<EntityId, Vec<(EntityId, EntityId, bool)>> = BTreeMap::new();
        for (&shaft, known) in &self.known {
            if let Shape::Line { kind, from, to, .. } = &known.shape {
                if is_shaft(content, *kind) {
                    at.entry(from.entity).or_default().push((shaft, to.entity, false));
                    at.entry(to.entity).or_default().push((shaft, from.entity, true));
                }
            }
        }
        let is_engine = |e: &EntityId| {
            let kind = self.machine(e.0).and_then(|id| content.machine(id)).map(|m| m.kind);
            kind == Some(MachineKind::Generator)
        };
        let (engines, others): (Vec<_>, Vec<_>) = at.keys().copied().partition(is_engine);
        let (mut out, mut seen) = (Drives::default(), BTreeSet::new());
        for first in engines.into_iter().chain(others) {
            let drive = out.shafts.len();
            if out.of.contains_key(&first) {
                continue;
            }
            out.of.insert(first, drive);
            out.shafts.push(vec![]);
            let mut open = VecDeque::from([first]);
            while let Some(here) = open.pop_front() {
                for &(shaft, next, back) in &at[&here] {
                    if seen.insert(shaft) {
                        out.shafts[drive].push((shaft, back));
                    }
                    out.of.entry(next).or_insert_with(|| {
                        open.push_back(next);
                        drive
                    });
                }
            }
        }
        out
    }

    fn machine(&self, entity: u32) -> Option<MachineId> {
        match self.known.get(&EntityId(entity))?.shape {
            Shape::Block { kind: BuildKind::Machine { id }, .. } => Some(id),
            _ => None,
        }
    }

    /// The goods at each opening for belts, in the order of the model's marks.
    fn work(&self, content: &Content, near: &Near, m: &NearMachine) -> Option<Work> {
        let machine = content.machine(self.machine(m.entity)?)?;
        let recipe = u16::try_from(m.recipe).ok().and_then(|r| content.recipe(RecipeId(r)));
        let stores = &near.stores[m.first_store as usize..][..m.store_count as usize];
        let per_work = |s: &NearStore, flow: Flow| {
            let list = recipe.map(|r| if flow == Flow::In { &r.inputs } else { &r.outputs });
            list.and_then(|l| l.iter().find(|a| i32::from(a.0 .0) == s.item)).map_or(1, |a| a.1)
        };
        let side = |flow: Flow| {
            let openings = machine.ports.iter().enumerate().filter(|(_, p)| p.kind == PortKind::Belt && p.flow == flow);
            let store = |port: usize| {
                let here = stores.iter().filter(|s| s.port as usize == port);
                // Several can share an opening; the one with most in it shows.
                let Some(s) = here.max_by_key(|s| s.amount) else { return Store::default() };
                Store { good: s.item as u16, count: s.amount, per_work: per_work(s, flow) }
            };
            openings.map(|(port, _)| store(port)).collect()
        };
        Some(Work {
            busy: works(m) && m.progress >= 0,
            progress: m.progress.max(0) as f32 / 1000.0,
            takes: side(Flow::In),
            gives: side(Flow::Out),
        })
    }
}

/// The points of a track with its corners rounded. Where it turns back on itself it stays as it is.
fn bent(points: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let mut out: Vec<_> = points.first().copied().into_iter().collect();
    for three in points.windows(3) {
        let [a, at, b] = [three[0], three[1], three[2]].map(|(x, z)| [f64::from(x), f64::from(z)]);
        // So far along the way to another point, at most half of it.
        let toward = |to: [f64; 2]| {
            let long = (to[0] - at[0]).hypot(to[1] - at[1]);
            let part = if long > 0.0 { (TRACK_BEND_MM / long).min(0.5) } else { 0.0 };
            [at[0] + (to[0] - at[0]) * part, at[1] + (to[1] - at[1]) * part]
        };
        let (from, to) = (toward(a), toward(b));
        if (a[0] - at[0]) * (b[0] - at[0]) + (a[1] - at[1]) * (b[1] - at[1]) > 0.0 {
            out.push(three[1]);
            continue;
        }
        out.extend((0..=4).map(|n| {
            let t = f64::from(n) / 4.0;
            let along = |i: usize| (1.0 - t).powi(2) * from[i] + 2.0 * t * (1.0 - t) * at[i] + t * t * to[i];
            (along(0) as i32, along(1) as i32)
        }));
    }
    out.extend(points.get(1..).and_then(<[_]>::last).copied());
    out
}

/// At work, at full speed or slowed by too little power.
fn works(m: &NearMachine) -> bool {
    m.state == MachineState::Runs as u32 || m.state == MachineState::Slowed as u32
}

/// The speed in percent that is seen: what the machine is set to, less when power is short.
fn pace(set: u32, m: &NearMachine) -> f32 {
    let power = if m.state == MachineState::Slowed as u32 { m.power } else { 100 };
    set as f32 * power as f32 / 100.0
}

/// What its arm says. Every state of a machine has a sign of its own, but a wheel without a shaft to turn rests.
fn sign(kind: Option<MachineKind>, m: &NearMachine) -> Sign {
    let is = |state: MachineState| m.state == state as u32;
    if is(MachineState::Slowed) {
        Sign::Strained
    } else if is(MachineState::SwitchedOff) {
        Sign::Off
    } else if is(MachineState::PinBroken) {
        Sign::Broken
    } else if is(MachineState::NoRecipe) || is(MachineState::NoExit) {
        Sign::Asks
    } else {
        match state(kind, m) {
            State::Running => Sign::Works,
            State::Blocked => Sign::Full,
            State::NoPower => Sign::NoPower,
            State::Waiting if is(MachineState::Rests) => Sign::Rests,
            State::Waiting => Sign::Hungry,
        }
    }
}

/// How full something is that turns meanwhile: the force in a tower or pond, the fuel beside an engine.
fn held(content: &Content, id: Option<MachineId>, near: &Near, m: &NearMachine) -> Option<f32> {
    let of = content.machine(id?)?;
    if of.kind == MachineKind::PowerStorage {
        return Some(m.progress.max(0) as f32 / 1000.0);
    }
    if of.fuels.is_empty() {
        return None;
    }
    let stores = &near.stores[m.first_store as usize..][..m.store_count as usize];
    let full = stores.iter().filter_map(|s| {
        let item = ItemId(u16::try_from(s.item).ok()?);
        let burns = of.fuels.iter().any(|f| f.item == item);
        burns.then_some(s.amount as f32 / content.item(item)?.stack.max(1) as f32)
    });
    Some(full.sum::<f32>().min(1.0))
}

pub fn state(kind: Option<MachineKind>, m: &NearMachine) -> State {
    let is = |state: MachineState| m.state == state as u32;
    if works(m) {
        State::Running
    } else if is(MachineState::OutputFull) {
        State::Blocked
    } else if is(MachineState::NoPower) || is(MachineState::NotConnected) || is(MachineState::SwitchedOff) {
        State::NoPower
    } else if is(MachineState::Rests) {
        // An engine that nobody needs stands still. A chest or splitter has nothing to wait for.
        let engine = matches!(kind, Some(MachineKind::Generator | MachineKind::PowerStorage));
        if engine {
            State::Waiting
        } else {
            State::Running
        }
    } else {
        State::Waiting
    }
}

pub fn square(x: i32, z: i32) -> (i32, i32) {
    (x.div_euclid(SQUARE), z.div_euclid(SQUARE))
}

/// Whether it is as large as the land, like the animals that draw it and the water that carries it. Rails are laid by
/// those who build, for wagons of their own size.
fn of_the_land(kind: TransportKind) -> bool {
    kind != TransportKind::Rail
}

/// 0xrrggbb. `None` for what is no liquid, or for nothing.
fn color(content: &Content, item: i32) -> Option<u32> {
    content.item(ItemId(u16::try_from(item).ok()?)).filter(|i| i.form == Form::Liquid).map(|i| i.color)
}

/// The height in millimetres on which a leg stands, over the land at `ground`: the highest floor under it, or none
/// when something else reaches higher than that. `below` gives the top of each block there, and whether one can stand
/// on it. What lies under a floor doesn't matter.
fn rests_on(ground: i32, below: impl Iterator<Item = (i32, bool)>) -> Option<i32> {
    let (mut floor, mut other) = (ground, i32::MIN);
    for (top, holds) in below {
        match holds {
            true => floor = floor.max(top),
            false => other = other.max(top),
        }
    }
    (other <= floor).then_some(floor)
}

fn is_gearbox(content: &Content, kind: TransportId) -> bool {
    content.transport(kind).is_some_and(|t| matches!(t.kind, TransportKind::Gearbox | TransportKind::Clutch))
}

fn is_shaft(content: &Content, kind: TransportId) -> bool {
    content.transport(kind).is_some_and(|t| t.kind == TransportKind::Shaft)
}

/// Metres per second.
/// What lies on a horse or cart, as shares of its room. What isn't ours to know is hidden.
/// `room_pct`: what a horse was bred to carry, in percent of a bought one.
fn load(
    content: &Content,
    kind: TransportId,
    room_pct: u8,
    goods: Option<impl Iterator<Item = (ItemId, u32)>>,
) -> Load {
    const FULL: u32 = 1000;
    let Some(goods) = goods else { return Load::Hidden };
    let slots = content.transport(kind).map_or(1, |t| u64::from(t.slots) * u64::from(room_pct) / 100).max(1);
    let share = |(item, amount): (ItemId, u32)| {
        let room = slots * content.item(item).map_or(1, |i| u64::from(i.stack)).max(1);
        (u32::from(item.0), (u64::from(amount) * u64::from(FULL)).div_ceil(room) as u32)
    };
    Load::Open(goods.map(share).collect(), FULL)
}

fn belt_speed(content: &Content, kind: TransportId) -> f32 {
    let gap = content.transport(kind).map_or(0, |t| t.gap_ticks).max(1);
    GOODS_APART / (gap as f32 * TICK as f32)
}

#[cfg(test)]
mod tests {
    use super::{held, pace, rests_on, sign, state, works};
    use ff_client_core::{MachineState, Near, NearMachine, NearStore};
    use ff_content::MachineKind;
    use ff_drawing::{Sign, State};

    fn near(is: MachineState, progress: i32, store_count: u32) -> NearMachine {
        NearMachine { entity: 1, state: is as u32, progress, power: 100, recipe: -1, first_store: 0, store_count }
    }

    #[test]
    fn every_trouble_has_a_sign_of_its_own() {
        use MachineState::*;
        let of = |is| sign(Some(MachineKind::Crafter), &near(is, 0, 0)) as u8;
        let all = [Runs, Slowed, WaitsForInput, OutputFull, NoPower, SwitchedOff, PinBroken, NoRecipe];
        let signs: std::collections::BTreeSet<u8> = all.into_iter().map(of).collect();
        assert_eq!(signs.len(), all.len());
        // An engine that nobody needs isn't hungry, one without wood is.
        assert_eq!(sign(Some(MachineKind::Generator), &near(Rests, -1, 0)), Sign::Rests);
        assert_eq!(sign(Some(MachineKind::Generator), &near(NoFuel, -1, 0)), Sign::Hungry);
    }

    #[test]
    fn what_turns_tells_how_full_it_is() {
        let content = ff_client_core::content().unwrap();
        let find = |name: &str| content.find_machine(name);
        let engine = find("coal_engine");
        let fuel = content.machine(engine.unwrap()).unwrap().fuels[0].item;
        let amount = content.item(fuel).unwrap().stack / 4;
        let mut all = Near::default();
        all.stores.push(NearStore { port: 0, item: i32::from(fuel.0), amount, most: 0 });
        let full = held(&content, engine, &all, &near(MachineState::Runs, 0, 1)).unwrap();
        assert!((full - 0.25).abs() < 0.02, "{full}");
        assert_eq!(held(&content, find("weight_tower"), &all, &near(MachineState::Rests, 400, 0)), Some(0.4));
        assert_eq!(held(&content, find("mill"), &all, &near(MachineState::Runs, 400, 0)), None);
    }

    #[test]
    fn a_machine_short_of_power_is_seen_working_slowly() {
        let of = |is: super::MachineState, power| {
            let m = NearMachine {
                entity: 1,
                state: is as u32,
                progress: 0,
                power,
                recipe: 0,
                first_store: 0,
                store_count: 0,
            };
            (works(&m), matches!(state(None, &m), State::Running), pace(150, &m))
        };
        assert_eq!(of(super::MachineState::Runs, 100), (true, true, 150.0));
        assert_eq!(of(super::MachineState::Slowed, 40), (true, true, 60.0));
        assert_eq!(of(super::MachineState::PinBroken, 0), (false, false, 150.0));
    }

    #[test]
    fn legs_stand_on_the_highest_floor_and_not_on_machines() {
        let on = |below: &[(i32, bool)]| rests_on(0, below.iter().copied());
        assert_eq!(on(&[]), Some(0));
        assert_eq!(on(&[(3200, true), (6200, true)]), Some(6200));
        // A machine stands there, on the ground or on the floor.
        assert_eq!(on(&[(2400, false)]), None);
        assert_eq!(on(&[(3200, true), (5600, false)]), None);
        // It stands under the floor.
        assert_eq!(on(&[(2400, false), (3200, true)]), Some(3200));
    }
}
