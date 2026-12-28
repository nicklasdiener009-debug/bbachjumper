//! What the game itself computes for each picture in a very large factory, without the engine: 5,000 machines in sight,
//! as many belts and the screens on top. It measures time, so it runs in release and by hand or at night:
//! `cargo test --release -p ff-client-lib --test large -- --ignored --nocapture`

use ff_api::{BuildKind, EntityId, Ground, PlayerCommand, PortRef, QuarterTurn};
use ff_base::Pos;
use ff_client_core::{content, Client, Note};
use ff_content::{Flow, PortKind};
use ff_game::{Drawing, Hears, Known, Listening};
use ff_menus::Door;
use ff_terrain::{Land, Map, Pack, Site, TILE_MM};
use serde_json::json;
use std::sync::Arc;
use std::time::Instant;

const FRAME: u64 = 16_667;
const MARKS: &str = "model belt_1\nmodel chest\nmodel belt_leg\nmodel hearth\nport_belt_in_1 0 1 -2.5\n\
    way_in_1_1 0 1 -1 wait\nport_belt_out_1 0 1 2.5\nfire_1 0 1.12 -0.95\n";
/// Lines of chest, belt, hearth, belt, chest: so many beside each other, and so many of those rows.
const WIDE: i32 = 42;
const ROWS: i32 = 40;
/// Metres apart.
const LINE: (i32, i32) = (8000, 20_000);

struct Town {
    client: Client,
    built: Vec<EntityId>,
}

impl Town {
    fn new() -> Self {
        let mut content = content().unwrap();
        // Nobody lays shafts here.
        content.machines.iter_mut().for_each(|m| m.power_w = 0);
        let mut pack = Pack::bare(Land::made_up((2 * LINE.1 * ROWS / TILE_MM) as usize, |_, _| 0));
        pack.site_kinds = vec!["ore".into()];
        pack.sites = vec![Site { id: "town".into(), kind: 0, region: 0, x: 0, z: 0, radius_m: 1000 }];
        pack.starts = vec![0];
        let land = Map::new(&content, pack).expect("flat land");
        let client = Client::offline_on(Arc::new(content), Arc::new(land));
        let mut town = Self { client, built: vec![] };
        let middle = Pos::new(0, 0, 0);
        for row in 0..ROWS {
            for n in 0..WIDE {
                let (x, z) = (middle.x + (n - WIDE / 2) * LINE.0, middle.z + (row - ROWS / 2) * LINE.1);
                town.line(x, z);
            }
        }
        town.client.stand_at(middle.x + 3000, middle.z);
        town
    }

    fn send(&mut self, command: PlayerCommand) -> Option<EntityId> {
        self.client.send(command.clone());
        self.client.update(FRAME);
        let mut new = None;
        for note in self.client.notes() {
            match note {
                Note::Built { entity, .. } => new = Some(entity),
                Note::Refused { why, .. } => panic!("{command:?}: {why:?}"),
                _ => {}
            }
        }
        self.built.extend(new);
        new
    }

    fn line(&mut self, x: i32, z: i32) {
        self.client.stand_at(x + 6000, z);
        let y = self.client.land().height(x, z);
        let c = self.client.content().clone();
        let mut machine = |name: &str, north: i32| {
            let kind = BuildKind::Machine { id: c.find_machine(name).unwrap() };
            self.send(PlayerCommand::Place { kind, pos: Pos::new(x, y, z + north), turn: QuarterTurn::new(0) }).unwrap()
        };
        let (a, hearth, b) = (machine("chest", -7000), machine("hearth", 0), machine("chest", 7000));
        let port = |entity, name: &str, flow| {
            let ports = &c.machine(c.find_machine(name).unwrap()).unwrap().ports;
            let port = ports.iter().position(|p| p.kind == PortKind::Belt && p.flow == flow).unwrap();
            PortRef { entity, port: port as u8 }
        };
        let kind = c.find_transport("belt_1").unwrap();
        for (from, to) in [
            (port(a, "chest", Flow::Out), port(hearth, "hearth", Flow::In)),
            (port(hearth, "hearth", Flow::Out), port(b, "chest", Flow::In)),
        ] {
            self.send(PlayerCommand::PlaceLine { kind, from, to, via: vec![] });
        }
        self.send(PlayerCommand::SetRecipe { entity: hearth, recipe: c.find_recipe("iron_bar") });
        self.client.stand_at(x + 2000, z - 7000);
        for item in ["iron_ore", "charcoal"] {
            self.send(PlayerCommand::Put { entity: a, item: c.find_item(item).unwrap(), amount: 200 });
        }
    }
}

struct Times(&'static str, Vec<f64>);

impl Times {
    fn take<T>(&mut self, work: impl FnOnce() -> T) -> T {
        let begin = Instant::now();
        let out = std::hint::black_box(work());
        self.1.push(begin.elapsed().as_secs_f64() * 1000.0);
        out
    }

    /// The middle one.
    fn say(&mut self) -> f64 {
        self.1.sort_by(f64::total_cmp);
        let at = |part: usize| self.1[(self.1.len() - 1) * part / 100];
        println!("{:<28} middle {:.3} ms, 99% {:.3} ms, worst {:.3} ms", self.0, at(50), at(99), at(100));
        at(50)
    }
}

#[test]
#[ignore = "measures time; run it in release"]
fn a_picture_of_a_large_factory() {
    let begin = Instant::now();
    let Town { mut client, built } = Town::new();
    println!("{} things built in {:.1} s", built.len(), begin.elapsed().as_secs_f64());
    let mut known = Known::new("en").unwrap();
    let (mut sound, _speaker) = Listening::new().unwrap();
    let mut drawing = Drawing::new(MARKS).unwrap();
    let (mut updates, mut draws, mut sounds) = (Times("update", vec![]), Times("draw", vec![]), Times("sound", vec![]));
    let head = ff_sound::Head { at: client.me().feet.map(|mm| (mm / 1000.0) as f32), turn: 0.0 };
    for n in 0..900 {
        updates.take(|| client.update(FRAME));
        client.notes();
        let new = if n == 0 { &built[..] } else { &[] };
        draws.take(|| drawing.show(&client, new, &[], &[]).rows.len());
        let now = Hears { seconds: 1.0 / 60.0, head, ..Hears::default() };
        sounds.take(|| sound.hear(&client, Some(&drawing), new, &[], &now));
    }
    [&mut updates, &mut draws, &mut sounds].into_iter().for_each(|t| _ = t.say());
    // Each of these is asked again and again: the first ones while playing, the others while their page is open.
    for ask in
        ["lesson", "body", "old_machine", "talk", "season", "glance", "expedition", "finds", "stage", "map", "factory"]
    {
        let mut times = Times(ask, vec![]);
        for _ in 0..20 {
            client.update(FRAME);
            times.take(|| known.door(&mut client).ask(&json!({"ask": ask})));
        }
        let middle = times.say();
        if ask == "factory" {
            // What the menus ask every few seconds while somebody plays.
            let mut record = Times("factory, a part of a look", vec![]);
            for _ in 0..20 {
                client.update(FRAME);
                let part = json!({"ask": ask, "for": "record", "part": 3, "parts": 16});
                record.take(|| known.door(&mut client).ask(&part));
            }
            assert!(record.say() < 4.0);
            // The open page asks again and again, in steps of one a picture.
            let mut steps = Times("factory, a step of the page", vec![]);
            let mut pages = vec![];
            for step in (0..20).flat_map(|_| 0..10) {
                client.update(FRAME);
                let part = json!({"ask": ask, "step": step});
                let answer = steps.take(|| known.door(&mut client).ask(&part));
                if answer["more"] != true {
                    pages.push(answer);
                }
            }
            assert_eq!(pages.len(), 20);
            let whole = known.door(&mut client).ask(&json!({"ask": ask}));
            for told in ["machines", "working", "items", "troubles", "roots", "noise"] {
                assert_eq!(pages[19][told], whole[told], "{told}");
            }
            steps.say();
            assert!(steps.1[steps.1.len() - 1] < 16.0);
        }
        // Far above what they are, because computers differ: 1 ms each, and 6 for "factory".
        assert!(middle < if ask == "factory" { 24.0 } else { 4.0 }, "{ask} takes {middle:.1} ms");
    }
}
