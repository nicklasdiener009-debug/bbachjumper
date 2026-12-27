//! The leading team turns the hour: both players get the same sky, and so does one who joins later.

mod common;

use common::*;
use ff_api::{Event, PlayerCommand, TeamId};
use ff_base::Pos;
use ff_client_core::{key, Fingers, Note, Use};
use ff_protocol::HourSeen;
use ff_terrain::Map;

#[test]
fn everybody_has_the_same_night_also_who_joins_later() {
    let mut content = easy_content();
    for quiet in ["stray_most_per_player", "wolf_every_seconds", "wild_animals"] {
        content.balance.insert(quiet.into(), 0);
    }
    let log = content.find_item("oak_log").unwrap();
    content.stages.iter_mut().for_each(|s| s.delivery = vec![(log, 2)]);
    let map = Map::test_map(&content);
    let house = map.great_clock_foundations().unwrap();
    let mut s = Stage::on("hour", FAST, content, map);
    let address = s.invitation();
    let (ada, bo) = (s.join_at(&address, "Ada", 0), s.join_at(&address, "Bo", 1));
    let hour = |s: &Stage, who: usize| *s.players[who].client.hour();
    assert_eq!(hour(&s, ada), HourSeen::default());
    s.conjure(ada, &["oak_log"]);
    s.act(ada, PlayerCommand::GiveForStage { item: log, amount: 1 });
    s.until(5, "Ada's team leads", |s| hour(s, ada).leads && !hour(s, bo).leads);
    walk_to(&mut s, ada, Pos::new(house.low.x / 2 + house.high.x / 2, 0, house.low.z - 2500));
    // By their own hand: a short press does nothing, the key is held.
    let press = |s: &mut Stage, times: u32| {
        for n in 0..times {
            let client = &mut s.players[ada].client;
            let me = client.me().pos;
            let eye = [f64::from(me.x), f64::from(me.y) + 1660.0, f64::from(me.z)];
            let pressed = if n == 0 { key::USE } else { 0 };
            let fingers = Fingers { held: key::USE, pressed, raise: 0 };
            let (sight, _) = client.handle(eye, [0.0, 0.0, 1.0], Some(fingers), 0.1);
            assert!(matches!(sight.use_would, Use::TurnHour | Use::HourRests), "{:?}", sight.use_would);
            s.run(6);
        }
        s.players[ada].client.handle([0.0; 3], [0.0, 0.0, 1.0], Some(Fingers { held: 0, pressed: 0, raise: 0 }), 0.1);
        s.run(60);
    };
    press(&mut s, 5);
    assert_eq!(s.server().game().world.hour().free, 0);
    press(&mut s, 20);
    let told = |s: &Stage, who: usize| {
        let rang = |n: &Note| matches!(n, Note::Event(Event::HourTurned { by: TeamId(0), storm: false, .. }));
        s.players[who].notes.iter().any(rang)
    };
    s.until(5, "both hear the bell", |s| told(s, ada) && told(s, bo));
    s.until(5, "both have the same sky", |s| {
        let (a, b) = (hour(s, ada), hour(s, bo));
        a.rests && a.run > 0 && a == HourSeen { leads: true, ..b }
    });
    let cy = s.join_at(&address, "Cy", 1);
    s.until(5, "and who joins later", |s| hour(s, cy) == hour(s, bo));
}
