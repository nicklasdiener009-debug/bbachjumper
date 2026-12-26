//! What the client learns is heard.

use ff_api::{BuildKind, EntityId, Event, Ground, PlayerCommand, PlayerId, QuarterTurn, RaidSide};
use ff_base::Pos;
use ff_client_core::c::{FfBlow, FfDoor, FfNote};
use ff_client_core::{content, Client, Happened, Note};
use ff_content::ItemId;
use ff_game::{Hears, Listening};
use std::sync::Arc;

const FRAME: u64 = 100_000;

fn client() -> Client {
    Client::offline(Arc::new(content().unwrap()))
}

/// One picture. Gives what was built and the game events that were heard.
fn frame(client: &mut Client, sound: &mut Listening) -> (Vec<EntityId>, Vec<String>) {
    client.update(FRAME);
    let built: Vec<_> = client
        .notes()
        .into_iter()
        .filter_map(|n| if let Note::Built { entity, .. } = n { Some(entity) } else { None })
        .collect();
    let feet = client.me().feet.map(|mm| (mm / 1000.0) as f32);
    let head = ff_sound::Head { at: feet, turn: 0.0 };
    let now = Hears { seconds: FRAME as f32 / 1e6, head, wind: -1.0, night: -1.0, rain: -1.0, ..Hears::default() };
    sound.hear(client, None, &built, &[], &now);
    (built, sound.events().to_vec())
}

fn note(what: u32) -> FfNote {
    FfNote { what, number: 0, why: 0, player: 0, entity: 0, item: -1, amount: 0, reserved: 0, text: std::ptr::null() }
}

#[test]
fn what_the_frame_tells_is_heard_once() {
    let (mut client, (mut sound, _speaker)) = (client(), Listening::new().unwrap());
    frame(&mut client, &mut sound);
    let notes: Vec<_> = [2, 2, 8].into_iter().map(note).collect();
    sound.told(&client, &notes, &[FfDoor { entity: 999, shut: 1 }], &[]);
    assert_eq!(sound.events(), ["Answer.Refused"]);
}

#[test]
fn a_changed_machine_is_heard() {
    let (mut client, (mut sound, _speaker)) = (client(), Listening::new().unwrap());
    let (me, id) = (client.me().pos, client.content().find_machine("hearth").unwrap());
    let (x, z) = (me.x + 3000, me.z + 4000);
    let pos = Pos::new(x, client.land().height(x, z), z);
    client.send(PlayerCommand::Place { kind: BuildKind::Machine { id }, pos, turn: QuarterTurn::new(0) });
    let mut hearth = None;
    for _ in 0..20 {
        hearth = hearth.or(frame(&mut client, &mut sound).0.first().copied());
    }
    let entity = hearth.expect("it is built");
    client.send(PlayerCommand::SetSwitch { entity, on: false });
    let heard: Vec<_> = (0..20).flat_map(|_| frame(&mut client, &mut sound).1).collect();
    assert_eq!(heard.iter().filter(|e| **e == "SiteChange.SetSwitch").count(), 1, "{heard:?}");
}

#[test]
fn raid_news_and_blows_are_heard() {
    let (mut client, (mut sound, _speaker)) = (client(), Listening::new().unwrap());
    frame(&mut client, &mut sound);
    let entity = EntityId(999);
    let news = [
        Event::SignedUp { hour: 1, agreed: 1, needed: 2 },
        Event::RaidStarted { raid: 1, side: RaidSide::Raiding {} },
        Event::WallBroken { structure: entity },
        Event::AlarmRang { tool: entity, site: None, raiders: None },
        Event::WasReal { machine: entity },
        Event::GotItems { item: ItemId(0), amount: 1 },
        Event::GotItems { item: ItemId(0), amount: 1 },
    ];
    sound.happened(&client, &news.map(Happened::Event));
    let names = ["SignedUp", "RaidStarted", "WallBroken", "AlarmRang"].map(|e| format!("Event.{e}"));
    assert_eq!(sound.events()[..4], names);
    assert_eq!(sound.events()[4..], ["Outcome.WasReal", "Event.GotItems"]);

    frame(&mut client, &mut sound);
    let did =
        [PlayerCommand::Put { entity, item: ItemId(0), amount: 1 }, PlayerCommand::Exit {}, PlayerCommand::Draw {}];
    sound.happened(&client, &did.map(Happened::Did));
    assert_eq!(sound.events(), ["SiteChange.Put", "PlayerCommand.Exit"]);

    frame(&mut client, &mut sound);
    let at = ff_client_core::c::FfPoint { x: 1.0, y: 0.0, z: 1.0 };
    let blow = |what| FfBlow { what, by: 1, who: 2, part: -1, damage: 0.0, felt: 0, at };
    sound.fought(&client, &[blow(1), blow(3), blow(4)]);
    // A hit, a parry, which also rings, and two blades that met.
    assert_eq!(sound.events(), ["Event.Struck", "Event.Blocked", "Event.Clashed", "Event.Clashed"]);

    frame(&mut client, &mut sound);
    let felt = |what| FfBlow { felt: 1, ..blow(what) };
    // A strike is heard when it lands here, and its word adds only that it was a parry.
    sound.fought(&client, &[FfBlow { part: 1, ..blow(12) }, felt(1), blow(12), felt(2), blow(12), felt(3)]);
    assert_eq!(sound.events(), ["Event.Struck", "Event.Blocked", "Event.Blocked", "Event.Clashed"]);
}

#[test]
fn a_floor_overhead_makes_it_an_inside() {
    let (mut client, (mut sound, _speaker)) = (client(), Listening::new().unwrap());
    frame(&mut client, &mut sound);
    assert_eq!(sound.room(), ff_sound::Room::Open);
    let id = client.content().find_structure("plank_floor").unwrap();
    let me = client.me().pos;
    let pos = Pos::new(me.x, client.land().height(me.x, me.z) + 2800, me.z);
    client.send(PlayerCommand::Place { kind: BuildKind::Structure { id }, pos, turn: QuarterTurn::new(0) });
    for _ in 0..20 {
        frame(&mut client, &mut sound);
    }
    assert_eq!(sound.room(), ff_sound::Room::Hall);
}

#[test]
fn what_is_told_twice_or_far_away_is_heard_once_and_rightly() {
    let (mut client, (mut sound, _speaker)) = (client(), Listening::new().unwrap());
    frame(&mut client, &mut sound);
    let (by, pos) = (PlayerId(7), Pos::new(30_000, 0, 0));
    // Spells come as blows, too.
    let news = [
        Event::Chanting { by, pos },
        Event::SpellBurst { by, pos, spell: 0, met: 1 },
        Event::ArrowStopped { by, pos },
        Event::TripOver { out: true },
        Event::CallBegan { kind: 1, pos },
        Event::OrderNews { item: ItemId(0), news: 4 },
    ];
    sound.happened(&client, &news.map(Happened::Event));
    assert_eq!(sound.events(), ["Event.ArrowStopped", "Event.CallBegan", "Event.OrderNews"]);
    // The plague is not the fair.
    let book = ff_sound::Book::new().unwrap();
    assert_eq!(book.event("Event.CallBegan")[1], book.find("event_plague").unwrap());
}

/// The menus name what they open; each name has its line in `events.json`.
#[test]
fn every_screen_is_heard() {
    let (mut sound, _speaker) = Listening::new().unwrap();
    for name in ["Screen.Map", "Screen.Notebook", "Screen.Bag", "Screen.Start", "book_shuts", "menu_close"] {
        assert!(sound.play(name, None, 1.0), "{name}");
    }
    assert!(!sound.play("Screen.Nothing", None, 1.0));
}

#[test]
fn stone_and_wood_are_built_with_other_sounds() {
    let book = ff_sound::Book::new().unwrap();
    let [placed, removed] = ["Event.Placed", "Event.Removed"].map(|n| book.event(n));
    assert_eq!((placed.len(), removed.len()), (5, 5));
    assert!(placed[0] != placed[1] && placed[1] != placed[2] && removed[0] != removed[1]);
}

#[test]
fn a_sound_that_tells_something_is_passed_on_for_subtitles() {
    let (mut sound, _speaker) = Listening::new().unwrap();
    for (name, at) in
        [("wolf_growl", Some([3.0, 0.0, 0.0])), ("wolf_growl", Some([4.0, 0.0, 0.0])), ("heartbeat", None)]
    {
        assert!(sound.play(name, at, 1.0));
    }
    assert!(sound.play("boar_grunt", Some([5000.0, 0.0, 0.0]), 1.0), "too far off to be heard");
    assert_eq!(sound.captions(), ["caption_wolf_growl", "caption_own_heartbeat"]);
    assert!(sound.captions().is_empty());
}

/// Words that no sound or event asks for would never be read.
#[test]
fn every_subtitle_belongs_to_a_sound() {
    let book = ff_sound::Book::new().unwrap();
    let words: serde_json::Value = serde_json::from_str(include_str!("../../menus/text/news.json")).unwrap();
    // These are told from the events, in `news.rs`.
    let events = ["noticed", "arrow", "spell", "horse", "call", "find", "homing", "homing_broken"];
    let mut sounds = 0;
    for key in words.as_object().unwrap().keys().filter_map(|k| k.strip_prefix("news.caption_")) {
        if !events.contains(&key) {
            sounds += 1;
            let name = key.strip_prefix("own_").unwrap_or(key);
            assert!(book.find(name).is_some(), "there is no sound {name}");
        }
    }
    assert!(sounds > 50, "{sounds}");
}
