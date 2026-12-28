//! Signal ropes as they are drawn: for two players of one team, and for one of another who sees their buildings.

#[path = "../../server/tests/common/mod.rs"]
mod common;

use common::*;
use ff_api::*;
use ff_base::Pos;
use ff_drawing::{Kind, Row};
use ff_game::Drawing;
use std::collections::BTreeMap;

const MARKS: &str = "model signal_rope\nmodel signal_rope_on\n";

/// What an engine has after all batches so far.
#[derive(Default)]
struct Screen {
    rows: BTreeMap<(u32, u32, i32, i32), Vec<Row>>,
}

impl Screen {
    /// How many ropes are seen that say nothing, and how many that say "on".
    fn ropes(&self) -> [usize; 2] {
        [0, 1].map(|model| {
            let of = |k: &(u32, u32, i32, i32)| (k.0, k.1) == (Kind::Belt as u32, model);
            self.rows.iter().filter(|(k, _)| of(k)).map(|(_, r)| r.len()).sum()
        })
    }
}

struct Watched {
    stage: Stage,
    drawings: Vec<(Drawing, Screen)>,
}

impl Watched {
    fn run(&mut self, steps: usize) {
        for _ in 0..steps {
            self.stage.frame();
            for (who, (drawing, screen)) in self.drawings.iter_mut().enumerate() {
                let table = drawing.show(&self.stage.players[who].client, &[], &[], &[]);
                for b in &table.batches {
                    let key = (b.kind, b.model, b.east, b.north);
                    match &table.rows[b.first as usize..][..b.count as usize] {
                        [] => _ = screen.rows.remove(&key),
                        new => _ = screen.rows.insert(key, new.to_vec()),
                    }
                }
            }
        }
    }

    fn seen(&self) -> Vec<[usize; 2]> {
        self.drawings.iter().map(|d| d.1.ropes()).collect()
    }
}

#[test]
fn the_team_sees_its_ropes_and_nobody_else_does() {
    let mut stage = Stage::with("ropes", FAST, easy_content());
    let (ada, bob, eve) = (stage.join("Ada", 0), stage.join("Bob", 0), stage.join("Eve", 1));
    let drawings = (0..3).map(|_| (Drawing::new(MARKS).unwrap(), Screen::default())).collect();
    let mut w = Watched { stage, drawings };
    let at = w.stage.players[ada].client.me().pos;
    let device = |w: &mut Watched, id: &str, x: i32, z: i32| {
        let s = &mut w.stage;
        let kind = s.content.find_transport(id).unwrap();
        let cost = s.content.transport(kind).unwrap().build_cost.clone();
        let names: Vec<String> = cost.iter().map(|(i, _)| s.content.item(*i).unwrap().id.clone()).collect();
        s.conjure(ada, &names.iter().map(String::as_str).collect::<Vec<_>>());
        let pos = Pos::new(x, s.players[ada].client.land().height(x, z), z);
        s.build(ada, PlayerCommand::Place { kind: BuildKind::Junction { id: kind }, pos, turn: QuarterTurn::default() })
    };
    let lever = device(&mut w, "signal_lever", at.x + 3000, at.z);
    let gate = device(&mut w, "signal_gate", at.x - 3000, at.z + 2000);
    w.run(20);
    assert_eq!(w.seen(), [[0, 0]; 3]);

    w.stage.act(ada, PlayerCommand::Wire { from: lever, to: gate, on: true });
    w.run(30);
    // Eve comes over from the other team's home.
    walk_to(&mut w.stage, eve, Pos::new(at.x, at.y, at.z - 4000));
    w.run(30);
    assert!(w.stage.players[eve].client.building().get(lever).is_some(), "Eve sees what stands");
    assert_eq!(w.seen(), [[0, 1], [0, 1], [0, 0]], "a new lever is on");
    // From the top of one to the top of the other.
    let row = *w.drawings[bob].1.rows.values().find_map(|r| r.first()).unwrap();
    let top = |e: EntityId| {
        let b = w.stage.players[bob].client.building().solid(e).unwrap();
        let m = |a: i32, b: i32| (a + b) as f32 / 2000.0;
        [m(b.low.x, b.high.x), b.high.y as f32 / 1000.0, m(b.low.z, b.high.z)]
    };
    let (from, to) = (top(lever), top(gate));
    let away = (0..3).map(|i| (to[i] - from[i]).powi(2)).sum::<f32>().sqrt();
    assert_eq!([row.at.x, row.at.y, row.at.z], from);
    assert!((row.length - away).abs() < 1e-3, "{} {away}", row.length);

    w.stage.act(bob, PlayerCommand::SetSwitch { entity: lever, on: false });
    w.run(30);
    assert_eq!(w.seen(), [[1, 0], [1, 0], [0, 0]]);
    w.stage.act(bob, PlayerCommand::Wire { from: lever, to: gate, on: false });
    w.run(30);
    assert_eq!(w.seen(), [[0, 0]; 3]);
}
