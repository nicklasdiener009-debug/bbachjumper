//! The home of one team: invite only, without raids, and the same after every restart. And the
//! saves that are made before something big.

mod common;

use common::*;
use ff_api::{EntityId, Marked, PlayerCommand, Refusal};
use ff_client_core::{Client, State};
use ff_protocol::ANY_TEAM;
use ff_save::State as _;
use ff_server::{Options, Owner, Rights, Server, Wish};
use ff_terrain::{Map, Pack, Place};
use std::sync::Arc;

/// As the game opens a world of its own player.
fn home(private: bool) -> Options {
    Options { private, clock: time_of_day, ..Options::default() }
}

fn stage(name: &str, private: bool) -> Stage {
    let mut s = Stage::new(name, FAST);
    s.server.take();
    std::fs::remove_dir_all(&s.folder.0).unwrap();
    s.start(Options { new: Some(7), ..home(private) });
    s
}

fn restart(s: &mut Stage, options: Options) {
    s.players.clear();
    s.server.take().unwrap().stop().unwrap();
    s.start(options);
}

/// Somebody at the door with this code. Gives the player's number if they got in.
fn knock(s: &mut Stage, name: &str, team: u16, code: &str) -> Option<usize> {
    knock_with(s, name, &format!("the token of {name}, long enough"), team, code)
}

fn knock_with(s: &mut Stage, name: &str, token: &str, team: u16, code: &str) -> Option<usize> {
    let client = ff_client_core::Client::connect_with_code(
        s.content.clone(),
        s.map.clone(),
        &s.server().invitation(),
        name,
        ff_api::TeamId(team),
        token,
        code,
    );
    s.players.push(Player { client: client.unwrap(), notes: vec![] });
    let n = s.players.len() - 1;
    s.until(30, "an answer at the door", |s| *s.players[n].client.state() != State::Connecting);
    if *s.players[n].client.state() == State::Playing {
        s.until(30, "a bag", |s| !s.players[n].client.slots().is_empty());
        return Some(n);
    }
    s.players.pop();
    None
}

#[test]
fn a_private_home_stays_with_one_team_and_out_of_raids() {
    let mut s = stage("private-home", true);
    let ada = knock(&mut s, "Ada", ANY_TEAM.0, "").unwrap();
    let id = s.players[ada].client.world_id();
    let sign_up = PlayerCommand::SignUp { hour: 500_001 };
    assert_eq!(s.attempt(ada, sign_up), Err(Refusal::NotPossibleHere {}));
    let team_code = s.server().game().code(ff_api::TeamId(0)).unwrap().text().to_owned();

    // Whoever opens it next can't make another world of it, neither by what they say nor by what they leave out.
    let others = Options { open_teams: true, ..home(false) };
    for options in [home(true), home(false), others] {
        restart(&mut s, options);
        assert!(s.server().game().is_private());
        assert_eq!(knock(&mut s, "Eve", ANY_TEAM.0, ""), None, "a stranger without the code");
        assert_eq!(knock(&mut s, "Eve", 1, ""), None, "a second team");
        assert_eq!(knock(&mut s, "Eve", 0, "ABCDEFGH"), None, "a wrong code");
    }
    // The wrong guess is forgotten with the restart.
    let desk = Owner::default();
    restart(&mut s, Options { desk: Some(desk.clone()), ..home(true) });
    let ada = knock(&mut s, "Ada", ANY_TEAM.0, "").unwrap();
    let code = invite(&mut s, &desk, "Bob", Rights::ALL, 1);
    let bob = knock(&mut s, "Bob", ANY_TEAM.0, &code).expect("a friend with their invitation");
    assert_eq!(s.players[ada].client.world_id(), id);
    assert_eq!(knock(&mut s, "Eve", ANY_TEAM.0, &team_code), None, "the team's code is no invitation");
    assert_eq!(s.players[bob].client.world_id(), id);
    let (content, map) = (s.content.clone(), s.map.clone());
    s.players.clear();
    s.server.take().unwrap().stop().unwrap();
    let lobby = Some(format!("127.0.0.1:9#{}", "ab".repeat(32)));
    let why = Server::open(&s.folder.0, content, map, Options { lobby, ..home(false) }).err().unwrap();
    assert!(why.contains("private home"), "{why}");
}

/// The code of the new invitation for `name`.
fn invite(s: &mut Stage, desk: &Owner, name: &str, rights: Rights, hours: u32) -> String {
    let before = desk.invited().into_iter().find(|i| i.name == name).map(|i| i.code);
    desk.wish(Wish::Invite { name: name.into(), rights, hours });
    s.until(20, "an invitation", |_| desk.invited().iter().any(|i| i.name == name && Some(&i.code) != before.as_ref()));
    desk.invited().into_iter().find(|i| i.name == name).unwrap().code.text().to_owned()
}

/// An invitation is for one name, works once, ends, can be taken back and is still there after a restart. What it
/// allows holds after a restart, too.
#[test]
fn a_private_home_opens_by_invitation_only() {
    let desk = Owner::default();
    let opts = || Options { desk: Some(desk.clone()), ..home(true) };
    let mut s = stage("invitations", true);
    restart(&mut s, opts());
    knock(&mut s, "Ada", ANY_TEAM.0, "").unwrap();

    let bob_code = invite(&mut s, &desk, "Bob", Rights::new(true, false, true), 1);
    let guest_code = invite(&mut s, &desk, "Gus", Rights(0), 1);
    assert!(knock(&mut s, "Eve", ANY_TEAM.0, &bob_code).is_none(), "somebody else's");
    let gone = invite(&mut s, &desk, "Cy", Rights::ALL, 1);
    desk.wish(Wish::Revoke("Cy".into()));
    s.until(20, "taken back", |_| desk.invited().iter().all(|i| i.name != "Cy"));
    assert!(knock(&mut s, "Cy", ANY_TEAM.0, &gone).is_none());
    let ended = {
        desk.wish(Wish::Invite { name: "Dee".into(), rights: Rights::ALL, hours: 0 });
        s.run(60);
        desk.invited().iter().any(|i| i.name == "Dee")
    };
    assert!(!ended, "an ended one is not listed");

    // Wrong guesses of the ones above are forgotten.
    restart(&mut s, opts());
    let bob = knock(&mut s, "Bob", ANY_TEAM.0, &bob_code).expect("still there after a restart");
    let guest = knock(&mut s, "Gus", ANY_TEAM.0, &guest_code).expect("one with no rights");
    knock(&mut s, "Ada", ANY_TEAM.0, "").unwrap();
    s.until(20, "used once", |_| desk.invited().iter().all(|i| i.name != "Bob" && i.name != "Gus"));

    let nothing = PlayerCommand::Remove { entity: EntityId(999_999) };
    assert_eq!(s.attempt(bob, nothing.clone()), Err(Refusal::NotYours {}), "may not take down");
    assert_ne!(s.attempt(bob, PlayerCommand::StopCrafting {}), Err(Refusal::NotYours {}));
    assert_ne!(s.attempt(guest, PlayerCommand::StopCrafting {}), Err(Refusal::NotYours {}));
    // A stranger who takes a name of somebody here hears the same as with any other name.
    assert!(knock_with(&mut s, "Bob", "the token of somebody else", 1, "").is_none());
    let recipe = PlayerCommand::SetRecipe { entity: EntityId(999_999), recipe: None };
    assert_eq!(s.attempt(guest, recipe), Err(Refusal::NotYours {}), "it would hand over what is inside");
    assert_eq!(s.attempt(guest, nothing.clone()), Err(Refusal::NotYours {}));

    desk.wish(Wish::SetRights { name: "Bob".into(), rights: Rights::ALL });
    s.until(20, "told", |_| desk.people().iter().any(|p| p.name == "Bob" && p.rights == Rights::ALL));
    assert_ne!(s.attempt(bob, nothing.clone()), Err(Refusal::NotYours {}));

    restart(&mut s, opts());
    let gus = knock(&mut s, "Gus", ANY_TEAM.0, "").expect("by their own key from now on");
    assert_eq!(s.attempt(gus, nothing), Err(Refusal::NotYours {}));
    assert!(knock(&mut s, "Fay", ANY_TEAM.0, &guest_code).is_none(), "spent");
    restart(&mut s, opts());
    knock(&mut s, "Gus", ANY_TEAM.0, "").unwrap();

    // Sent out, the old code is worth nothing; only a new invitation lets them back.
    knock(&mut s, "Ada", ANY_TEAM.0, "").unwrap();
    s.until(20, "known", |_| desk.people().iter().any(|p| p.name == "Bob"));
    desk.wish(Wish::SendOut("Bob".into()));
    s.until(20, "out", |_| desk.people().iter().any(|p| p.name == "Bob" && p.out && p.back_with.is_none()));
    assert!(knock(&mut s, "Bob", ANY_TEAM.0, &bob_code).is_none());
    // The wrong guess is forgotten.
    restart(&mut s, opts());
    knock(&mut s, "Ada", ANY_TEAM.0, "").unwrap();
    let again = invite(&mut s, &desk, "Bob", Rights::ALL, 1);
    assert!(knock(&mut s, "Bob", ANY_TEAM.0, &again).is_some());
}

/// Every save there is today is of a shared world, and it stays one.
#[test]
fn a_shared_world_never_becomes_private() {
    let mut s = stage("shared-home", false);
    let ada = knock(&mut s, "Ada", ANY_TEAM.0, "").unwrap();
    assert_ne!(s.attempt(ada, PlayerCommand::SignUp { hour: 1 }), Err(Refusal::NotPossibleHere {}));
    restart(&mut s, home(true));
    assert!(!s.server().game().is_private());
    assert!(s.server().game().sections().iter().all(|x| x.id != 82), "its hashes stay as they were");
    assert!(knock(&mut s, "Eve", ANY_TEAM.0, "").is_some(), "another team begins here, as always");
}

/// Worlds of one seed, two of them private, share nothing.
#[test]
fn homes_with_the_same_seed_stay_apart() {
    let mut all: Vec<Stage> =
        [("apart-1", true), ("apart-2", true), ("apart-3", false)].map(|(name, private)| stage(name, private)).into();
    let mut ids = vec![];
    for (n, s) in all.iter_mut().enumerate() {
        let ada = knock(s, "Ada", ANY_TEAM.0, "").unwrap();
        ids.push(s.players[ada].client.world_id().unwrap());
        (0..n).for_each(|_| s.conjure(ada, &["plank"]));
        s.run(60);
    }
    assert!(ids[0] != ids[1] && ids[1] != ids[2] && ids[0] != ids[2]);
    let mut had = vec![];
    for (n, s) in all.iter_mut().enumerate() {
        let planks = |s: &Stage, who: usize| s.players[who].has("plank");
        had.push(planks(s, 0));
        restart(s, home(n < 2));
        let ada = knock(s, "Ada", ANY_TEAM.0, "").unwrap();
        assert_eq!((s.players[ada].client.world_id(), planks(s, ada)), (Some(ids[n]), had[n]));
    }
    assert!(had[0] < had[1] && had[1] < had[2], "{had:?}");
}

/// What one careless stroke takes down comes back with the save that was made just before.
#[test]
fn the_world_is_saved_before_a_lot_is_taken_down() {
    let mut s = Stage::new("save-before", FAST);
    let ada = s.join("Ada", 0);
    let at = s.players[ada].client.me().pos;
    let mut chests: Vec<EntityId> = vec![];
    for n in 0..63 {
        // Something of the yard may stand in the way.
        let (x, z) = (at.x - 3600 + 1200 * (n % 7), at.z - 4800 + 1200 * (n / 7));
        let c = s.content.clone();
        for (item, amount) in &c.machine(c.find_machine("chest").unwrap()).unwrap().build_cost {
            while s.players[ada].has(c.item(*item).unwrap().id.as_str()) < *amount {
                s.conjure(ada, &[c.item(*item).unwrap().id.as_str()]);
            }
        }
        let command = s.players[ada].placing("chest", x, z);
        if chests.len() < 8 && s.attempt(ada, command).is_ok() {
            chests.push(s.server().game().world.building().all().last().unwrap().0);
        }
    }
    assert_eq!(chests.len(), 8);
    let count = |s: &Stage| s.server().game().world.building().all().count();
    let (before, moments) = (count(&s), |s: &Stage| ff_save::moments(&s.folder.0));
    let old = moments(&s)[0].step;
    // Nobody fills the folder with saves by naming what isn't there.
    let invented: Vec<EntityId> = (900_000..900_010).map(EntityId).collect();
    assert!(s.attempt(ada, PlayerCommand::RemoveMany { entities: Marked::new(&invented).unwrap() }).is_err());
    s.act(ada, PlayerCommand::RemoveMany { entities: Marked::new(&chests[..2]).unwrap() });
    s.run(30);
    assert_eq!(moments(&s)[0].step, old, "not for a few");
    s.act(ada, PlayerCommand::RemoveMany { entities: Marked::new(&chests[2..]).unwrap() });
    s.until(20, "a save", |s| moments(s)[0].step > old);
    assert_eq!(count(&s), before - 8);
    let step = moments(&s)[0].step;

    s.players.clear();
    s.server.take().unwrap().stop().unwrap();
    s.start(Options { recover_to: Some(step), recover_only_there: true, ..open() });
    assert_eq!(count(&s), before - 2);
}

/// A private home remembers the land that it was begun on, and says when the map of now is another.
#[test]
fn a_private_home_remembers_its_land() {
    let mut s = stage("land", true);
    knock(&mut s, "Ada", ANY_TEAM.0, "").unwrap();
    let fine = s.content.balance["home_scale"] as i32;
    assert_eq!(s.server().game().world.map().scale(), fine, "a new private home is finer");
    // What an engine draws is told in millimetres of the land, as its files have it.
    let there = s.server().game().world.map();
    assert_eq!(there.blocks().unscaled().write(), s.map.blocks().write());
    assert_eq!(there.drawn_blocks().unscaled().write().is_empty(), s.map.drawn_blocks().write().is_empty());
    assert!(!s.server().land_changed());
    restart(&mut s, home(true));
    assert!(!s.server().land_changed(), "the same land");
    assert_eq!(s.server().game().world.map().scale(), fine, "and stays so");
    let sections = s.server().game().sections();
    let mut other = sections.clone();
    let land = other.iter_mut().find(|x| x.id == 90).expect("the land is saved");
    land.bytes[0] ^= 1;
    let game = ff_server::Game::from_sections(s.content.clone(), s.map.clone(), other).unwrap();
    assert!(game.land_changed());
    assert!(!ff_server::Game::from_sections(s.content.clone(), s.map.clone(), sections).unwrap().land_changed());
}

/// Another tested land: the test land with one place more.
fn variant(s: &Stage, n: i32) -> Arc<Map> {
    let mut pack = Pack::read(&s.map.to_pack()).unwrap();
    let from = s.map.start(ff_api::TeamId(0));
    pack.places.push(Place { kind: "entrance".into(), x: from.x, z: from.z + n * 40_000 });
    Arc::new(Map::from_pack(&s.content, &pack.write()).unwrap())
}

#[test]
fn a_private_home_takes_a_land_from_the_shelf_and_keeps_it() {
    let mut s = stage("shelf", true);
    let shelf = vec![variant(&s, 1), variant(&s, 2)];
    let with = |private| Options { shelf: shelf.clone(), ..home(private) };
    // Another world in this folder, begun with lands on the shelf.
    s.server.take().unwrap().stop().unwrap();
    std::fs::remove_dir_all(&s.folder.0).unwrap();
    s.start(Options { new: Some(7), ..with(true) });
    let taken = s.server().game().world.map().to_pack();
    assert!(taken == shelf[1].to_pack(), "the seed chooses");

    // A friend with the same packs comes in, one without is told before anything else.
    let door = |s: &Stage, lands: &[Arc<Map>]| {
        let token = "the token of Ada, long enough";
        let address = s.server().invitation();
        let team = ff_api::TeamId(ANY_TEAM.0);
        let client = Client::connect_with_code(s.content.clone(), s.map.clone(), &address, "Ada", team, token, "");
        lands.iter().cloned().fold(client.unwrap(), Client::with_shelf_land)
    };
    for (lands, state) in [(&[][..], None), (&shelf[..], Some(State::Playing))] {
        s.players.clear();
        let client = door(&s, lands);
        s.players.push(Player { client, notes: vec![] });
        s.until(30, "an answer at the door", |s| *s.players[0].client.state() != State::Connecting);
        match state {
            Some(state) => assert_eq!(*s.players[0].client.state(), state),
            None => assert!(matches!(s.players[0].client.state(), State::Ended(why) if why.contains("another map"))),
        }
    }

    restart(&mut s, with(true));
    assert!(s.server().game().world.map().to_pack() == taken && !s.server().land_changed());

    // Without its land it does not open, and says so. The world is not touched.
    s.players.clear();
    s.server.take().unwrap().stop().unwrap();
    let bare = Server::open(&s.folder.0, s.content.clone(), s.map.clone(), home(true));
    assert_eq!(bare.err().unwrap(), "the land this world was made on is not in this game");
    s.start(with(true));
    assert!(s.server().game().world.map().to_pack() == taken);

    // A shared world takes none.
    s.server.take().unwrap().stop().unwrap();
    std::fs::remove_dir_all(&s.folder.0).unwrap();
    s.start(Options { new: Some(7), ..with(false) });
    assert!(s.server().game().world.map().to_pack() == s.map.to_pack());
    assert_eq!(s.server().game().world.map().scale(), 1, "a shared world is as ever");
}
