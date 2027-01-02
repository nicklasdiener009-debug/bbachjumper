//! Makes the client core usable from Godot. Translates, and decides nothing.
//!
//! Until `ff-client-core` can take over, `ff-standin` answers in its place.
//! Godot has z to the south and metres; the simulation has z to the north and millimetres.

use ff_api::{BuildKind, EntityId, PlayerCommand, Refusal};
use ff_base::Pos;
use ff_content::{Amounts, Content, Flow, PortKind, TransportKind};
use ff_hands::{Choice, Ghost, Look, Proposal, Scene, Tool, What};
use ff_standin::{Land, Local, Note, Shape};
use godot::prelude::*;

struct Extension;

#[gdextension]
unsafe impl ExtensionLibrary for Extension {}

fn metres(p: Pos) -> Vector3 {
    Vector3::new(p.x as f32, p.y as f32, -p.z as f32) * 0.001
}

fn mm(p: Vector3) -> [f64; 3] {
    [f64::from(p.x) * 1000.0, f64::from(p.y) * 1000.0, f64::from(-p.z) * 1000.0]
}

/// Rotation around y for something turned by quarter turns.
fn quarter(turn: u8) -> f64 {
    -std::f64::consts::FRAC_PI_2 * f64::from(turn)
}

fn way(kind: PortKind, flow: Flow) -> VarDictionary {
    let kind = match kind {
        PortKind::Belt => "belt",
        PortKind::Pipe => "pipe",
        PortKind::Shaft => "shaft",
    };
    vdict! { "kind" => kind, "flow" => if flow == Flow::In { "in" } else { "out" } }
}

/// A word for each refusal. The UI turns it into a sentence.
fn word(why: &Refusal) -> &'static str {
    match why {
        Refusal::NoSuchThing {} => "no_such_thing",
        Refusal::TooFar {} => "too_far",
        Refusal::NotYours {} => "not_yours",
        Refusal::NotUnlocked {} => "not_unlocked",
        Refusal::NotEnoughItems {} => "not_enough_items",
        Refusal::NoRoom {} => "no_room",
        Refusal::Blocked {} => "blocked",
        Refusal::PortTaken {} => "port_taken",
        Refusal::WrongPort {} => "wrong_port",
        Refusal::TooLong {} => "too_long",
        Refusal::TooSteep {} => "too_steep",
        Refusal::AcrossSites {} => "across_sites",
        Refusal::NotPossibleHere {} => "not_possible_here",
        Refusal::Busy {} => "busy",
        Refusal::NotInGame {} => "not_in_game",
        Refusal::Invalid {} => "invalid",
        Refusal::TooManySites {} => "too_many_sites",
        Refusal::NoWayOut { .. } => "no_way_out",
        Refusal::OnlySmall {} => "only_small",
        Refusal::NoRoomToGrow { .. } => "no_room_to_grow",
        Refusal::NotWhileRiding {} => "not_while_riding",
        Refusal::NotWhileHauling {} => "not_while_hauling",
        Refusal::NotWhileFighting {} => "not_while_fighting",
        Refusal::AlreadySmall {} => "already_small",
    }
}

fn names(content: &Content, kind: &BuildKind) -> (&'static str, String) {
    match kind {
        BuildKind::Machine { id } => ("machine", content.machine(*id).map(|m| m.id.clone())),
        BuildKind::Junction { id } => ("junction", content.transport(*id).map(|t| t.id.clone())),
        BuildKind::Vehicle { id } => ("vehicle", content.transport(*id).map(|t| t.id.clone())),
        BuildKind::Structure { id } => ("structure", content.structure(*id).map(|s| s.id.clone())),
    }
    .into_named()
}

trait Named {
    fn into_named(self) -> (&'static str, String);
}

impl Named for (&'static str, Option<String>) {
    fn into_named(self) -> (&'static str, String) {
        (self.0, self.1.unwrap_or_default())
    }
}

fn size(content: &Content, kind: &BuildKind) -> Vector3 {
    let size = match kind {
        BuildKind::Machine { id } => content.machine(*id).map(|m| m.size),
        BuildKind::Junction { id } | BuildKind::Vehicle { id } => content.transport(*id).map(|t| t.size),
        BuildKind::Structure { id } => content.structure(*id).map(|s| s.size),
    };
    let s = size.unwrap_or_default();
    Vector3::new(s.x as f32, s.y as f32, s.z as f32) * 0.001
}

fn points(list: &[Pos]) -> PackedVector3Array {
    list.iter().map(|p| metres(*p)).collect()
}

fn amounts(content: &Content, list: &Amounts) -> Array<VarDictionary> {
    let name = |i| content.item(i).map(|i| i.id.clone()).unwrap_or_default();
    list.iter().map(|(item, n)| vdict! { "item" => name(*item), "amount" => *n }).collect()
}

struct Running {
    core: Local,
    scene: Scene,
    tool: Tool,
    proposal: Option<Proposal>,
    look: Option<Look>,
    part: f64,
    /// Nothing has been shown yet. What stands there then was not placed just now.
    new: bool,
}

/// The client core, as Godot sees it. Used only by `res://game/core.gd`.
#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct Link {
    run: Option<Running>,
}

#[godot_api]
impl Link {
    /// Starts a world: "yard", or "test" for the bare test land. Gives an empty text, or
    /// what went wrong.
    #[func]
    fn open(&mut self, place: GString) -> GString {
        match ff_standin::content() {
            Ok(content) => {
                let land = if place == "yard" { Land::yard() } else { Land::default() };
                let mut core = Local::on(content, land);
                if place == "yard" {
                    if let Err(why) = core.first_line() {
                        return GString::from(why.as_str());
                    }
                }
                let (scene, tool) = (Scene::default(), Tool::default());
                self.run = Some(Running { core, scene, tool, proposal: None, look: None, part: 0.0, new: true });
                GString::new()
            }
            Err(e) => GString::from(e.as_str()),
        }
    }

    #[func]
    fn walk(&mut self, right: f64, forward: f64, turn: i64, jump: bool, sprint: bool) {
        let Some(run) = &mut self.run else { return };
        let byte = |v: f64| (v.clamp(-1.0, 1.0) * 127.0).round() as i8;
        run.core.send(PlayerCommand::Move {
            right: ff_api::Axis::new(byte(right)),
            forward: ff_api::Axis::new(byte(forward)),
            turn: turn.rem_euclid(65536) as u16,
            jump,
            sprint,
        });
    }

    /// Lets time pass and tells what there is to draw: see `CoreFrame`.
    #[func]
    fn update(&mut self, seconds: f64) -> VarDictionary {
        let Some(run) = &mut self.run else { return VarDictionary::new() };
        run.part = f64::from(run.core.update((seconds.clamp(0.0, 1.0) * 1e6) as u64)) / 1000.0;
        let (mut built, mut gone, mut events) = (Array::<VarDictionary>::new(), vec![], Array::<VarDictionary>::new());
        for note in run.core.notes() {
            match note {
                Note::Built { entity, shape } => {
                    built.push(&run.show(entity, &shape));
                    let what = match shape {
                        Shape::Block { kind, pos, turn } => What::Block { kind, pos, turn },
                        Shape::Line { kind, from, to, points } => What::Line { kind, from, to, points },
                    };
                    run.scene.add(&run.core.content, entity, what);
                    if !run.new {
                        events.push(&vdict! { "what" => "placed", "entity" => i64::from(entity.0) });
                    }
                }
                Note::Gone { entity } => {
                    run.scene.remove(entity);
                    run.tool.forget(entity);
                    gone.push(i64::from(entity.0));
                    events.push(&vdict! { "what" => "removed", "entity" => i64::from(entity.0) });
                }
                Note::Refused { why } => events.push(&vdict! { "what" => "refused", "why" => word(&why) }),
            }
        }
        run.new = false;
        let body = &run.core.body;
        let feet = metres(run.core.before).lerp(metres(body.pos), run.part as f32);
        vdict! {
            "step" => run.core.step as i64,
            "part" => run.part,
            "feet" => feet,
            "velocity" => metres(body.speed),
            "on_ground" => body.on_ground,
            "built" => &built,
            "gone" => &PackedInt64Array::from(gone),
            "events" => &events,
        }
    }

    /// Takes something in hand: "machine", "junction", "structure" or "line" with its text
    /// id, "remove", or "" for empty hands. False when it doesn't exist.
    #[func]
    fn hold(&mut self, kind: GString, id: GString) -> bool {
        let Some(run) = &mut self.run else { return false };
        let (c, id) = (&run.core.content, id.to_string());
        let choice = match kind.to_string().as_str() {
            "" => None,
            "remove" => Some(Choice::Remove),
            "machine" => c.find_machine(&id).map(|id| Choice::Block(BuildKind::Machine { id })),
            "junction" => c.find_transport(&id).map(|id| Choice::Block(BuildKind::Junction { id })),
            "structure" => c.find_structure(&id).map(|id| Choice::Block(BuildKind::Structure { id })),
            "line" => c.find_transport(&id).map(Choice::Line),
            _ => None,
        };
        let found = choice.is_some() || kind.is_empty();
        run.proposal = None;
        run.tool.choose(choice);
        found
    }

    #[func]
    fn rotate(&mut self, quarters: i64) {
        if let Some(run) = &mut self.run {
            run.tool.rotate(quarters.clamp(-3, 3) as i8);
        }
    }

    #[func]
    fn raise(&mut self, steps: i64) {
        if let Some(run) = &mut self.run {
            run.tool.lift(steps.clamp(-100, 100) as i32);
        }
    }

    /// Switches between the normal and the fine grid. Gives whether it is fine now.
    #[func]
    fn toggle_fine(&mut self) -> bool {
        self.run.as_mut().is_some_and(|run| {
            run.tool.set_fine(!run.tool.fine());
            run.tool.fine()
        })
    }

    /// One step back while building. Gives whether something is still in hand.
    #[func]
    fn back(&mut self) -> bool {
        self.run.as_mut().is_some_and(|run| {
            run.tool.back();
            run.tool.choice().is_some()
        })
    }

    /// What the player looks at and what a click would do. Called once a frame.
    #[func]
    fn look(&mut self, eye: Vector3, direction: Vector3) -> VarDictionary {
        let Some(run) = &mut self.run else { return VarDictionary::new() };
        let (eye, d) = (mm(eye), mm(direction.normalized()).map(|v| v / 1000.0));
        let hit = run.scene.aim(&run.core.land, eye, d, ff_hands::REACH);
        let look = Look { eye, way: d, hit };
        let mut out = vdict! { "entity" => 0 };
        if let Some(hit) = &look.hit {
            if let Some(entity) = hit.entity {
                out.set("entity", i64::from(entity.0));
            }
            let p = hit.point;
            out.set("point", Vector3::new(p[0] as f32, p[1] as f32, -p[2] as f32) * 0.001);
            out.set("distance", hit.distance / 1000.0);
        }
        run.look = Some(look);
        run.proposal = run.tool.propose(&run.core.content, &run.core.land, &run.scene, &look);
        if let Some(p) = run.proposal.take() {
            out.set("ghost", &run.ghost(&p));
            run.proposal = Some(p);
        }
        out
    }

    /// The button goes down. True when it can become a row: then `click` comes when it is
    /// let go.
    #[func]
    fn press(&mut self) -> bool {
        let Some(run) = &mut self.run else { return false };
        let (Some(proposal), Some(look)) = (&run.proposal, &run.look) else { return false };
        run.tool.press(proposal, look)
    }

    /// Keeps the ghost where it is, or lets it go again. Gives whether it stays now.
    #[func]
    fn lock(&mut self) -> bool {
        self.run.as_mut().is_some_and(|run| run.tool.lock(run.proposal.as_ref()))
    }

    /// Moves a locked ghost by grid steps, as seen when looking in the direction `turn`.
    #[func]
    fn nudge(&mut self, right: i64, up: i64, forward: i64, turn: i64) -> bool {
        let step = |v: i64| v.clamp(-10, 10) as i32;
        let turn = turn.rem_euclid(65536) as u16;
        self.run.as_mut().is_some_and(|run| run.tool.nudge(step(right), step(up), step(forward), turn))
    }

    /// Adds what is looked at to the things that go together. Gives how many there are.
    #[func]
    fn pick(&mut self) -> i64 {
        let Some(run) = &mut self.run else { return 0 };
        if let Some(look) = &run.look {
            run.tool.pick(&run.scene, look);
        }
        run.tool.picked() as i64
    }

    /// Only things like the one in view may go, or everything again.
    #[func]
    fn only_same(&mut self) -> bool {
        let Some(run) = &mut self.run else { return false };
        let look = run.look;
        look.is_some_and(|look| run.tool.only_same(&run.scene, &look))
    }

    /// Does what the ghost shows.
    #[func]
    fn click(&mut self) {
        let Some(run) = &mut self.run else { return };
        if let Some(p) = &run.proposal {
            for command in run.tool.click(p) {
                run.core.send(command);
            }
        }
    }

    /// What kind of thing an entity is, to take the same one in hand.
    #[func]
    fn thing(&self, entity: i64) -> VarDictionary {
        let Some(run) = &self.run else { return VarDictionary::new() };
        let found = u32::try_from(entity).ok().and_then(|e| run.scene.get(EntityId(e)));
        match found.map(|t| &t.what) {
            Some(What::Block { kind, turn, .. }) => {
                let (kind, id) = names(&run.core.content, kind);
                vdict! { "kind" => kind, "id" => id, "turn" => i64::from(*turn) }
            }
            Some(What::Line { kind, .. }) => {
                let id = run.core.content.transport(*kind).map(|t| t.id.clone()).unwrap_or_default();
                vdict! { "kind" => "line", "id" => id }
            }
            None => VarDictionary::new(),
        }
    }

    /// Everything that can be built, for a build menu: {kind, id, stage, size, cost, ports}.
    #[func]
    fn catalogue(&self) -> Array<VarDictionary> {
        let Some(run) = &self.run else { return Array::new() };
        let c = &run.core.content;
        let stage = |s| c.stage(s).map(|s| s.order).unwrap_or_default();
        let mut out = Array::new();
        let mut block = |kind: BuildKind, s, cost: &Amounts| {
            let (what, id) = names(c, &kind);
            out.push(&vdict! {
                "kind" => what, "id" => id, "stage" => stage(s), "size" => size(c, &kind), "cost" => &amounts(c, cost),
            });
        };
        for (i, m) in c.machines.iter().enumerate() {
            block(BuildKind::Machine { id: ff_content::MachineId(i as u16) }, m.stage, &m.build_cost);
        }
        for (i, s) in c.structures.iter().enumerate() {
            block(BuildKind::Structure { id: ff_content::StructureId(i as u16) }, s.stage, &s.build_cost);
        }
        for (i, t) in c.transports.iter().enumerate() {
            use TransportKind::*;
            match t.kind {
                Splitter | Merger | Sorter | Gearbox | PipeCross | Pump => {
                    block(BuildKind::Junction { id: ff_content::TransportId(i as u16) }, t.stage, &t.build_cost);
                }
                _ => {}
            }
        }
        for t in &c.transports {
            use TransportKind::*;
            if matches!(t.kind, Belt | Lift | Pipe | Shaft) {
                out.push(&vdict! {
                    "kind" => "line", "id" => t.id.as_str(), "stage" => stage(t.stage), "cost" => &amounts(c, &t.build_cost),
                });
            }
        }
        out
    }

    /// Heights of a square of land, row by row from `corner`, for the test ground.
    #[func]
    fn heights(&self, corner: Vector2, spacing: f64, side: i64) -> PackedFloat32Array {
        let Some(run) = &self.run else { return PackedFloat32Array::new() };
        let mut out = Vec::with_capacity((side * side) as usize);
        for k in 0..side {
            for i in 0..side {
                let x = (f64::from(corner.x) + spacing * i as f64) * 1000.0;
                let z = -(f64::from(corner.y) + spacing * k as f64) * 1000.0;
                out.push(run.core.land.height(x.round() as i32, z.round() as i32) as f32 * 0.001);
            }
        }
        out.into_iter().collect()
    }

    #[func]
    fn bag(&self) -> Array<VarDictionary> {
        let Some(run) = &self.run else { return Array::new() };
        amounts(&run.core.content, &run.core.bag.iter().map(|(i, n)| (*i, *n)).collect())
    }
}

impl Running {
    fn ports(&self, kind: &BuildKind) -> Array<VarDictionary> {
        let c = &self.core.content;
        let ports = match kind {
            BuildKind::Machine { id } => c.machine(*id).map(|m| &m.ports),
            BuildKind::Junction { id } => c.transport(*id).map(|t| &t.ports),
            BuildKind::Structure { .. } | BuildKind::Vehicle { .. } => None,
        };
        let one = |p: &ff_content::Port| {
            let mut d = way(p.kind, p.flow);
            // From the middle of the floor, before turning.
            d.set("pos", metres(p.pos));
            d.set("out", metres(p.out) * 1000.0);
            d
        };
        ports.into_iter().flatten().map(one).collect()
    }

    fn show(&self, entity: EntityId, shape: &Shape) -> VarDictionary {
        let c = &self.core.content;
        match shape {
            Shape::Block { kind, pos, turn } => {
                let (what, id) = names(c, kind);
                vdict! {
                    "entity" => i64::from(entity.0), "kind" => what, "id" => id, "pos" => metres(*pos),
                    "turn" => quarter(*turn), "size" => size(c, kind), "ports" => &self.ports(kind),
                }
            }
            Shape::Line { kind, points: list, from, to } => {
                let line = c.transport(*kind);
                vdict! {
                    "entity" => i64::from(entity.0), "kind" => "line", "points" => &points(list),
                    "id" => line.map(|t| t.id.clone()).unwrap_or_default(),
                    "carries" => line.map(|t| carries(t.kind)).unwrap_or_default(),
                    "from" => i64::from(from.entity.0), "to" => i64::from(to.entity.0),
                }
            }
        }
    }

    fn ghost(&mut self, p: &Proposal) -> VarDictionary {
        let allowed = (!p.commands.is_empty()).then(|| self.core.can_all(&p.commands));
        let c = &self.core.content;
        let mut out = match &p.ghost {
            Ghost::Block { kind, places, turn, .. } => {
                let (what, id) = names(c, kind);
                vdict! {
                    "kind" => what, "id" => id, "pos" => metres(places[0]), "turn" => quarter(*turn),
                    "places" => &points(places),
                    "size" => size(c, kind), "ports" => &self.ports(kind),
                }
            }
            Ghost::Line { kind, points: list, from, to } => {
                let line = c.transport(*kind);
                let long: f64 = list.windows(2).map(|w| w[0].distance(w[1]) as f64 / 1000.0).sum();
                let mut d = vdict! {
                    "kind" => "line", "points" => &points(list), "length" => long,
                    "id" => line.map(|t| t.id.clone()).unwrap_or_default(),
                    "carries" => line.map(|t| carries(t.kind)).unwrap_or_default(),
                };
                // The ports it hangs on, to light them up.
                for (name, socket) in [("from", from), ("to", to)] {
                    if let Some(s) = socket {
                        d.set(name, metres(s.pos));
                    }
                }
                d
            }
            // Nobody can take one in the hand in this client; it only says that it is one.
            Ghost::Section { .. } => vdict! { "kind" => "section" },
            Ghost::Mark { entities, .. } => {
                let list: Vec<i64> = entities.iter().map(|e| i64::from(e.0)).collect();
                vdict! { "kind" => "mark", "entities" => &PackedInt64Array::from(list) }
            }
        };
        match allowed {
            Some(Ok(cost)) => {
                out.set("ok", true);
                out.set("cost", &amounts(c, &cost));
            }
            Some(Err(why)) => {
                out.set("ok", false);
                out.set("why", word(&why));
            }
            // Only a point on the way: nothing to refuse yet.
            None => {
                out.set("ok", !p.folded);
                if p.folded {
                    out.set("why", "turns_back");
                }
            }
        }
        out.set("final", !p.commands.is_empty());
        out
    }
}

fn carries(kind: TransportKind) -> &'static str {
    match kind {
        TransportKind::Pipe => "pipe",
        TransportKind::Shaft => "shaft",
        TransportKind::Lift => "lift",
        _ => "belt",
    }
}
