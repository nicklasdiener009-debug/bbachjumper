//! Builds something before the first picture, from a list of steps: to film and to test, where nobody
//! can build by hand. Every step is an ordinary wish, checked like that of a player.

use ff_api::{Axis, BuildKind, EntityId, Ground, PlayerCommand, PortRef, QuarterTurn};
use ff_base::Pos;
use ff_client_core::{key, Choice, Client, Fingers, Note, Outline, Shape, State};
use ff_content::TransportKind;
use serde_json::Value;
use std::collections::BTreeMap;

const FRAME: u64 = 16_667;
/// Seconds that the game may run ahead.
const MOST_AHEAD: f64 = 600.0;
/// Pictures that a way may take, and how close to its end is there.
const LONGEST_WAY: u32 = 20 * 60;
const THERE_MM: i64 = 150;

/// `text` is what `ff_prepare` in `include/ff_game.h` explains.
pub fn prepare(client: &mut Client, text: &str) -> Result<(), String> {
    let file: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let yard = file.get("yard").ok_or("there is no \"yard\"")?;
    if *client.state() != State::Playing {
        return Err("the game hasn't begun; only a game without a server can be prepared".into());
    }
    let middle = client.me().pos;
    let mut work = Work { client, middle, names: BTreeMap::new() };
    for (n, step) in yard["steps"].as_array().ok_or("there are no \"steps\"")?.iter().enumerate() {
        work.step(step).map_err(|why| format!("step {}, {step}: {why}", n + 1))?;
    }
    let ahead = yard["ahead"].as_f64().unwrap_or(0.0).clamp(0.0, MOST_AHEAD);
    for _ in 0..(ahead * 60.0) as u32 {
        client.update(FRAME);
    }
    client.notes();
    // Nobody listened yet: grass that has to go and animals in their yards begin with these.
    client.tell_built_again();
    Ok(())
}

struct Work<'a> {
    client: &'a mut Client,
    /// Where the player stands.
    middle: Pos,
    names: BTreeMap<String, EntityId>,
}

fn text<'a>(step: &'a Value, field: &str) -> Result<&'a str, String> {
    step[field].as_str().ok_or_else(|| format!("\"{field}\" is missing"))
}

impl Work<'_> {
    fn step(&mut self, step: &Value) -> Result<(), String> {
        let content = self.client.content().clone();
        let unknown = |id: &str| format!("there is no {id}");
        if step["go"] == true {
            return self.go(step);
        }
        if let Some(id) = step["hold"].as_str() {
            return self.hold(id, step);
        }
        if let Some(kind) = step["stand"].as_str() {
            return self.stand(kind, step);
        }
        if let Some(id) = step["outline"].as_str() {
            let kind = self.kind(id)?;
            let mut fitted = BTreeMap::new();
            for (item, n) in step["fitted"].as_object().into_iter().flatten() {
                let amount = n.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or("\"fitted\" needs amounts")?;
                fitted.insert(content.find_item(item).ok_or_else(|| unknown(item))?, amount);
            }
            let turn = (step["turn"].as_u64().unwrap_or(0) % 4) as u8;
            self.client.show_outline(Outline { kind, pos: self.place(step), turn, fitted });
            return Ok(());
        }
        if let Some(id) = step["logs"].as_str() {
            let item = content.find_item(id).ok_or_else(|| unknown(id))?;
            let (from, to) = (self.place(&step["from"]), self.place(&step["to"]));
            let amount = step["amount"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(8);
            self.client.show_logs(from, to, item, amount, step["seconds"].as_u64().unwrap_or(60).min(3600));
            return Ok(());
        }
        let command = if let Some(id) = step["build"].as_str() {
            let (kind, pos) = (self.kind(id)?, self.place(step));
            let turn = (step["turn"].as_u64().unwrap_or(0) % 4) as u8;
            PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(turn) }
        } else if let Some(id) = step["line"].as_str() {
            let kind = content.find_transport(id).ok_or_else(|| unknown(id))?;
            let (from, to) = (self.port(text(step, "from")?)?, self.port(text(step, "to")?)?);
            PlayerCommand::PlaceLine { kind, from, to, via: vec![] }
        } else if let Some(id) = step["recipe"].as_str() {
            let recipe = Some(content.find_recipe(id).ok_or_else(|| unknown(id))?);
            PlayerCommand::SetRecipe { entity: self.named(text(step, "in")?)?, recipe }
        } else if let Some(id) = step["put"].as_str() {
            let item = content.find_item(id).ok_or_else(|| unknown(id))?;
            let amount = step["amount"].as_u64().and_then(|n| u32::try_from(n).ok()).ok_or("\"amount\" is missing")?;
            PlayerCommand::Put { entity: self.named(text(step, "in")?)?, item, amount }
        } else {
            return Err("it is no build, line, recipe, put, go, hold, stand, outline or logs".into());
        };
        let before: Vec<EntityId> = self.client.vehicles().iter().map(|v| v.entity).collect();
        let built = self.send(command)?;
        // What moves about is no building, so nothing is told of it: it is the one that is new.
        let built = built.or_else(|| self.client.vehicles().iter().map(|v| v.entity).find(|e| !before.contains(e)));
        if let (Some(name), Some(entity)) = (step["as"].as_str(), built) {
            self.names.insert(name.to_owned(), entity);
        }
        Ok(())
    }

    /// Takes a piece in hand, so that its preview is seen. With `click` it is also set down, the way a player
    /// does it: looking from above and a little south at the place, and what stands there decides where it goes.
    fn hold(&mut self, id: &str, step: &Value) -> Result<(), String> {
        let kind = self.kind(id)?;
        self.client.hold(Some(Choice::Block(kind)));
        if step["click"] != true {
            return Ok(());
        }
        let at = self.place(step);
        let eye = [f64::from(at.x), f64::from(at.y) + 6000.0, f64::from(at.z) - 4000.0];
        let before = self.client.building().all().count();
        for held in [0, key::PLACE, 0] {
            let fingers = Fingers { held, pressed: held, raise: 0 };
            self.client.handle(eye, [0.0, -6.0, 4.0], Some(fingers), 1.0 / 60.0);
            self.client.update(FRAME);
        }
        self.client.notes();
        (self.client.building().all().count() > before).then_some(()).ok_or_else(|| "nothing was built".into())
    }

    fn kind(&self, id: &str) -> Result<BuildKind, String> {
        let content = self.client.content();
        let machine = content.find_machine(id).map(|id| BuildKind::Machine { id });
        let structure = || content.find_structure(id).map(|id| BuildKind::Structure { id });
        // A horse, a skiff or a hand cart stands there afterwards, to be got on with the use key.
        let mounts = [
            TransportKind::Mount,
            TransportKind::Skiff,
            TransportKind::HandCart,
            TransportKind::SteamWagon,
            TransportKind::Airship,
        ];
        let mount =
            || content.find_transport(id).filter(|&id| content.transport(id).is_some_and(|t| mounts.contains(&t.kind)));
        // A lever, a watcher and a signal gate stand by themselves.
        let signals = [TransportKind::Lever, TransportKind::Sensor, TransportKind::Gate];
        let signal = || {
            content.find_transport(id).filter(|&id| content.transport(id).is_some_and(|t| signals.contains(&t.kind)))
        };
        let found = machine
            .or_else(structure)
            .or_else(|| mount().map(|id| BuildKind::Vehicle { id }))
            .or_else(|| signal().map(|id| BuildKind::Junction { id }));
        found.ok_or_else(|| format!("there is no {id}"))
    }

    fn place(&self, at: &Value) -> Pos {
        let mm = |field: &str| (at[field].as_f64().unwrap_or(0.0) * 1000.0).round() as i32;
        let (x, z) = (self.middle.x + mm("east"), self.middle.z + mm("north"));
        Pos::new(x, self.client.land().height(x, z) + mm("up"), z)
    }

    fn named(&self, name: &str) -> Result<EntityId, String> {
        self.names.get(name).copied().ok_or_else(|| format!("nothing is called {name}"))
    }

    /// Such as "ore.1": the opening with this place in the content's list, from 0.
    fn port(&self, name: &str) -> Result<PortRef, String> {
        let (thing, port) = name.split_once('.').ok_or_else(|| format!("{name} names no opening"))?;
        let entity = self.named(thing)?;
        let Some(Shape::Block { kind: BuildKind::Machine { id }, .. }) =
            self.client.building().get(entity).map(|b| &b.shape)
        else {
            return Err(format!("{thing} is no machine"));
        };
        let machine = self.client.content().machine(*id).ok_or("it is unknown")?;
        let place = port.parse().ok().filter(|&n: &u8| usize::from(n) < machine.ports.len());
        let port = place.ok_or_else(|| format!("{thing} has no opening {port}"))?;
        Ok(PortRef { entity, port })
    }

    /// Walks there in a straight line, as a player would, to reach something.
    fn go(&mut self, step: &Value) -> Result<(), String> {
        let mm = |field: &str| (step[field].as_f64().unwrap_or(0.0) * 1000.0).round() as i32;
        let (x, z) = (self.middle.x + mm("east"), self.middle.z + mm("north"));
        let stand = |forward: i8, turn: u16| {
            let (right, forward) = (Axis::new(0), Axis::new(forward));
            PlayerCommand::Move { right, forward, turn, jump: false, sprint: false }
        };
        for _ in 0..LONGEST_WAY {
            let at = self.client.me().pos;
            let (east, north) = (i64::from(x - at.x), i64::from(z - at.z));
            if east.pow(2) + north.pow(2) < THERE_MM.pow(2) {
                self.client.send(stand(0, 0));
                self.client.update(FRAME);
                return Ok(());
            }
            let turn = (east as f64).atan2(north as f64).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU;
            self.client.send(stand(127, (turn * 65536.0) as u16));
            self.client.update(FRAME);
        }
        Err("something is in the way".into())
    }

    /// Stands beside the first place of a kind of the map, however far. What follows counts from there.
    fn stand(&mut self, kind: &str, step: &Value) -> Result<(), String> {
        let mm = |field: &str| (step[field].as_f64().unwrap_or(0.0) * 1000.0).round() as i32;
        let land = self.client.land();
        let place = land.places().iter().find(|p| p.kind == kind).map(|p| (p.x, p.z));
        let place = place.or((kind == "map").then_some((0, 0))).ok_or_else(|| format!("the map has no {kind}"))?;
        let (x, z) = (place.0 + mm("east"), place.1 + mm("north"));
        self.client.stand_at(x, z);
        self.client.update(FRAME);
        self.middle = self.client.me().pos;
        Ok(())
    }

    /// Without a server every wish is answered in the next step.
    fn send(&mut self, command: PlayerCommand) -> Result<Option<EntityId>, String> {
        let ours = self.client.send(command);
        self.client.update(FRAME);
        let (mut built, mut done) = (None, false);
        for note in self.client.notes() {
            match note {
                Note::Built { entity, .. } => built = Some(entity),
                Note::Done { number } if number == ours => done = true,
                Note::Refused { number, why } if number == ours => return Err(format!("refused, {why:?}")),
                _ => {}
            }
        }
        if done {
            Ok(built)
        } else {
            Err("nobody answered".into())
        }
    }
}
