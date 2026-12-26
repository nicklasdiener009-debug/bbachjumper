//! A clockwork spider over the network: who steers one is told what somebody would be told who stands there, and no
//! more, and whoever catches it learns from it.

mod common;

use common::*;
use ff_api::*;
use ff_base::Pos;
use ff_client_core::{key, Fingers, Moving, Note, Other, Use};

const ON: PlayerCommand = PlayerCommand::SteerSpider { on: true };

/// Presses the use key while looking at this, and says what the key was said to do.
fn press_at(s: &mut Stage, who: usize, at: Pos) -> Use {
    let client = &mut s.players[who].client;
    let me = client.me().pos;
    let eye = [f64::from(me.x), f64::from(me.y) + 1600.0, f64::from(me.z)];
    let way = [f64::from(at.x) - eye[0], f64::from(at.y) - eye[1], f64::from(at.z) - eye[2]];
    let fingers = Fingers { held: key::USE, pressed: key::USE, raise: 0 };
    client.handle(eye, way, Some(fingers), 0.05).0.use_would
}

fn feet(o: &Other) -> Pos {
    Pos::new(o.feet[0] as i32, o.feet[1] as i32, o.feet[2] as i32)
}

/// Goes west or east until there.
fn go_to(s: &mut Stage, who: usize, x: i32) {
    let from = s.players[who].client.me().pos.x;
    s.players[who].client.send(walk(if x < from { -127 } else { 127 }, 0));
    s.until(180, "the way there", |s| (s.players[who].client.me().pos.x - x).abs() < 400);
    s.players[who].client.send(walk(0, 0));
    s.run(40);
}

#[test]
fn a_scout_sees_what_a_visitor_would_and_is_caught() {
    let mut content = easy_content();
    content.balance.insert("cellar_costs_floors".into(), 1);
    // The way across is long on the test land.
    content.balance.insert("spider_spring_seconds".into(), 900);
    content.balance.insert("spider_range_mm".into(), 2_000_000);
    let mut s = Stage::with("spider", FAST, content);
    let (ada, eve) = (s.join("Ada", 0), s.join("Eve", 1));
    s.run(60);
    s.conjure(ada, &["plank", "peg"]);
    s.conjure(eve, &["clockwork_spider"]);
    let at = s.players[ada].client.me().pos;
    let floors = [0, 4000].map(|z| {
        let floor = s.players[ada].placing("plank_floor", at.x + 3000, at.z + z);
        s.build(ada, floor)
    });
    let chest = s.players[ada].placing("chest", at.x - 3000, at.z);
    let chest = s.build(ada, chest);
    s.act(ada, PlayerCommand::DigCellar { floor: floors[1] });
    s.conjure(ada, &["plank"]);
    for (into, amount) in [(chest, 20), (floors[1], 5)] {
        let put = s.players[ada].put(into, "plank", amount);
        s.act(ada, put);
    }
    s.run(30);
    assert_eq!(s.players[ada].client.cellars().len(), 1);

    // Eve goes so far off that she sees nothing of it, and sets a spider down.
    let start = s.players[eve].client.me().pos;
    if start.x < at.x + 110_000 {
        go_to(&mut s, eve, at.x + 110_000);
    }
    s.run(60);
    let home = s.players[eve].client.me().pos;
    let sees = |s: &Stage| floors.iter().all(|f| s.players[eve].client.building().get(*f).is_some());
    assert!(!sees(&s));
    let before = s.players[eve].has("clockwork_spider");
    assert!(s.players[eve].client.can(&ON).is_ok());
    s.act(eve, ON);
    s.until(5, "the spider", |s| s.players[eve].client.steers());
    assert_eq!(s.players[eve].has("clockwork_spider"), before - 1);
    s.run(60);
    let she = s.players[eve].client.player().unwrap();
    let own = |s: &Stage| s.players[eve].client.others().iter().find(|o| o.player == she).map(feet);
    go_to(&mut s, eve, home.x - 5000);
    assert_eq!(own(&s), Some(home), "she sees herself stand there");
    go_to(&mut s, eve, at.x + 6000);
    let world = |s: &Stage| s.server().game().world.steers(she).map(|x| x.pos);
    assert_eq!(world(&s), Some(s.players[eve].client.me().pos), "her own picture is where the world has it");
    assert_eq!(s.server().game().world.players().get(she).unwrap().pos, home);
    assert!(s.players[eve].client.spider_runs() > 100.0);

    // The floors look alike to her, and she sees into no chest.
    assert!(sees(&s));
    let told = &s.players[eve].client;
    assert!(told.cellars().is_empty() && told.wound().is_empty() && told.machine(chest).is_none());
    // Nor has a spider hands, whatever its owner sends.
    let take = PlayerCommand::Take { entity: chest, item: s.content.find_item("plank").unwrap(), amount: 1 };
    let wall = s.players[eve].placing("timber_wall", at.x + 9000, at.z);
    let reach =
        [take, wall, PlayerCommand::RobStore { store: chest }, PlayerCommand::SetDoor { entity: chest, shut: true }];
    for command in reach {
        assert!(s.players[eve].client.can(&command).is_err());
        assert_eq!(s.attempt(eve, command), Err(Refusal::Busy {}));
    }

    // Ada sees it now that it is near, lays a hand on it, and Eve is back in her own body.
    let spider = |s: &Stage| s.players[ada].client.spiders().first().cloned();
    s.until(5, "a spider in sight", |s| spider(s).is_some());
    let seen = spider(&s).unwrap();
    assert!(seen.team == TeamId(1) && !seen.moving.has(Moving::LIES));
    assert!(s.players[ada].client.others().iter().all(|o| o.player != seen.player));
    let far = PlayerCommand::TakeSpider { spider: seen.player };
    assert_eq!(s.attempt(ada, far.clone()), Err(Refusal::TooFar {}));
    go_to(&mut s, ada, feet(&seen).x - 1500);
    assert_eq!(press_at(&mut s, ada, feet(&seen)), Use::Catch);
    s.until(5, "a spider that lies", |s| spider(s).is_some_and(|x| x.moving.has(Moving::LIES)));
    s.until(5, "Eve at home", |s| !s.players[eve].client.steers());
    s.run(200);
    assert_eq!(s.players[eve].client.me().pos, home);
    assert!(!sees(&s) && own(&s).is_none() && s.players[eve].client.spider().is_none());
    let by = s.players[ada].client.player().unwrap();
    let caught = |n: &Note| matches!(n, Note::Event(Event::SpiderStopped { why: SpiderEnd::Caught { by: who }, .. }) if *who == by);
    assert!([ada, eve].iter().all(|who| s.players[*who].notes.iter().any(caught)));

    // The second press takes it apart.
    let springs = s.players[ada].has("steel_spring");
    assert_eq!(press_at(&mut s, ada, feet(&seen)), Use::TakeApart);
    s.until(5, "nothing left of it", |s| s.players[ada].has("steel_spring") > springs);
    s.until(5, "it gone", |s| spider(s).is_none());
    let apart = |n: &Note| matches!(n, Note::Event(Event::SpiderApart { by: who, team: TeamId(1), .. }) if *who == by);
    assert!([ada, eve].iter().all(|who| s.players[*who].notes.iter().any(apart)));
}

/// Eve alone: she lets go with the use key, goes on with the same one, and takes it back into the bag.
#[test]
fn it_waits_and_comes_home() {
    let mut s = Stage::new("spider-waits", FAST);
    let (eve, ada) = (s.join("Eve", 1), s.join("Ada", 0));
    s.run(60);
    assert_eq!(s.attempt(eve, ON), Err(Refusal::NotEnoughItems {}));
    assert_eq!(s.attempt(eve, PlayerCommand::SteerSpider { on: false }), Err(Refusal::NotPossibleHere {}));
    s.conjure(eve, &["clockwork_spider"]);
    let (home, has) = (s.players[eve].client.me().pos, s.players[eve].has("clockwork_spider"));
    s.act(eve, ON);
    s.until(5, "the spider", |s| s.players[eve].client.steers());
    go_to(&mut s, eve, home.x + 6000);
    let there = s.players[eve].client.me().pos;
    let up = Pos::new(there.x + 3000, there.y + 1000, there.z);
    assert_eq!(press_at(&mut s, eve, up), Use::LetGo);
    s.until(5, "her own body", |s| !s.players[eve].client.steers());
    s.run(30);
    assert_eq!(s.players[eve].client.me().pos, home);
    let waits = s.players[eve].client.spider().unwrap().clone();
    assert_eq!((waits.until, waits.pos), (None, there));
    assert!(waits.left > 0);

    s.act(eve, ON);
    s.until(5, "the same one", |s| s.players[eve].client.me().pos == there);
    assert_eq!(s.players[eve].has("clockwork_spider"), has - 1);
    s.act(eve, PlayerCommand::SteerSpider { on: false });
    s.until(5, "her own body", |s| !s.players[eve].client.steers());
    s.run(30);
    let made_up = PlayerCommand::TakeSpider { spider: PlayerId(SPIDERS + 77) };
    assert_eq!(s.attempt(ada, made_up), Err(Refusal::NoSuchThing {}));
    go_to(&mut s, eve, there.x - 1500);
    assert_eq!(press_at(&mut s, eve, there), Use::PickUpSpider);
    s.until(5, "it in the bag", |s| s.players[eve].has("clockwork_spider") == has);
    s.until(5, "it gone", |s| s.players[eve].client.spider().is_none());
}
