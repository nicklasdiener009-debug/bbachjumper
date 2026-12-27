//! Flasks and bombs of the team's own recipes, docs/plan/GEAR.md, package D: the book, the vat, throwing and laying,
//! and what the clouds do.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_content::Content;
use ff_terrain::{Blocks, Map, Pack, Place, Spot};
use ff_world::{Piece, World};
use std::sync::Arc;

/// Components by their numbers, in the order of the sockets: brew, three reagents, fuse, vessel.
const SMOKE: [u16; 6] = [300, 0, 0, 0, 320, 330];
const FIRE: [u16; 6] = [302, 0, 0, 0, 320, 330];
const TAR: [u16; 6] = [301, 317, 0, 0, 320, 330];
const THUNDER: [u16; 6] = [303, 312, 0, 0, 320, 330];
const CHIME: [u16; 6] = [300, 315, 0, 0, 320, 330];
const CHOKE: [u16; 6] = [300, 312, 0, 0, 320, 330];

fn brew(act: BrewAct) -> PlayerCommand {
    PlayerCommand::Gear { act: GearAct::Brew { act } }
}

fn mix(parts: &[u16]) -> Mix {
    Mix { parts: parts.to_vec() }
}

fn write(page: u8, parts: &[u16]) -> PlayerCommand {
    brew(BrewAct::Write { page, name: "Ada's own".into(), mix: Some(mix(parts)) })
}

struct Yard {
    g: Game,
    vat: EntityId,
}

/// The team of these tests has only just begun, so every ingredient is made one of the first.
fn early(mut content: Content) -> Content {
    let first = content.find_stage("settlement").unwrap();
    content.gear.components.iter_mut().for_each(|c| c.stage = first);
    content
}

fn yard(content: Content) -> Yard {
    let mut g = Game::new(early(content));
    g.conjure(&["braced_frame", "copper_foil", "brick_panel"]);
    let at = g.pos();
    let vat = g.place("blending_vat", at.x - 8000, at.z, 0);
    Yard { g, vat }
}

impl Yard {
    /// Ingredients for so many flasks of this mix go into the vat.
    /// Somebody of another team who has come over.
    fn visitor(&mut self) -> PlayerId {
        let eve = self.g.join("Eve", 1);
        let (me, at) = (self.g.me, self.g.pos());
        self.g.me = eve;
        self.g.walk(at.x + 1000, at.z + 1500);
        self.g.me = me;
        eve
    }

    fn feed(&mut self, parts: &[u16], flasks: u32) {
        let content = self.g.w.content().clone();
        let mut cost = vec![(content.find_item("flask").unwrap(), 1)];
        for n in parts.iter().filter(|n| **n > 0) {
            cost.extend(content.gear.component(*n).unwrap().cost.clone());
        }
        for (item, n) in cost {
            let id = content.item(item).unwrap().id.clone();
            self.g.conjure(&[id.as_str()]);
            self.g.act(PlayerCommand::Put { entity: self.vat, item, amount: n * flasks });
        }
    }

    /// Writes the recipe, has the vat make so many flasks and fills them into `player`'s own. Gives back their tag.
    fn filled(&mut self, player: PlayerId, parts: &[u16], flasks: u16) -> u16 {
        self.g.act(write(0, parts));
        self.g.act(brew(BrewAct::Set { vat: self.vat, page: Some(0) }));
        self.feed(parts, flasks.into());
        self.g.run(u32::from(flasks + 1) * 10 * STEPS_PER_SECOND as u32);
        assert_eq!(self.g.w.brews().vats[&self.vat].made, flasks);
        self.g.try_as(player, brew(BrewAct::Fill { vat: self.vat, amount: flasks })).unwrap();
        let flask = self.g.item("flask");
        let all = self.g.w.pieces(player);
        all.iter().find(|p| p.item == flask && p.works.parts[0] == parts[0]).unwrap().works.tag
    }
}

fn life(w: &World, player: PlayerId) -> i64 {
    w.fights().hurt(player).map_or(100_000, |h| h.life)
}

/// Throws it to the ground a few steps ahead.
fn throw(g: &mut Game, tag: u16) {
    g.act(brew(BrewAct::Throw { piece: tag, yaw: 0, pitch: -40_000 }));
}

fn until_burst(g: &mut Game) -> Pos {
    for _ in 0..10 * STEPS_PER_SECOND {
        if let Some(c) = g.w.brews().clouds.iter().find(|c| c.state == 2) {
            return c.at;
        }
        g.run(1);
    }
    panic!("never burst: {:?}", g.w.brews().clouds);
}

#[test]
fn a_recipe_of_one_player_is_filled_by_the_other_and_saved() {
    let mut y = yard(easy_content(true));
    let bo = y.g.join("Bo", 0);
    let eve = y.g.join("Eve", 1);
    let tag = y.filled(bo, &TAR, 3);
    let flask = y.g.item("flask");
    assert_eq!(y.g.w.pieces(bo).iter().map(|p| (p.item, p.left)).collect::<Vec<_>>(), [(flask, 3)]);
    assert!(y.g.w.pieces(y.g.me).is_empty() && tag > 0);
    assert_eq!(y.g.inside(y.vat, "flask"), 0, "each flask used an empty one");
    y.g.assert_balanced();
    assert!(loaded(&y.g.w, &y.g.w.sections()).unwrap().sections() == y.g.w.sections());

    // another team can't touch the vat, and nothing is filled that isn't there
    let fill = brew(BrewAct::Fill { vat: y.vat, amount: 1 });
    assert!(y.g.try_as(eve, fill.clone()).is_err());
    assert_eq!(y.g.try_as(bo, fill), Err(Refusal::Invalid {}));
    // what a vat holds is never poured away
    y.feed(&TAR, 1);
    y.g.run(20 * STEPS_PER_SECOND as u32);
    y.g.act(write(1, &SMOKE));
    assert_eq!(y.g.attempt(brew(BrewAct::Set { vat: y.vat, page: Some(1) })), Err(Refusal::Busy {}));
}

#[test]
fn nobody_writes_what_is_no_flask_or_not_learned() {
    let mut y = yard(easy_content(true));
    assert_eq!(y.g.attempt(write(12, &SMOKE)), Err(Refusal::Invalid {}), "a book has twelve pages");
    assert_eq!(y.g.attempt(write(0, &[300, 0, 0, 0, 320])), Err(Refusal::Invalid {}), "a flask needs a vessel");
    assert_eq!(y.g.attempt(write(0, &[315, 0, 0, 0, 320, 330])), Err(Refusal::Invalid {}), "a reagent is no brew");
    let three = [300, 310, 311, 312, 320, 330];
    assert_eq!(y.g.attempt(write(0, &three)), Err(Refusal::NotUnlocked {}), "the third reagent is a skill");
    let lay = brew(BrewAct::Lay { piece: 1 });
    assert_eq!(y.g.attempt(lay), Err(Refusal::NotUnlocked {}));
}

#[test]
fn six_mixes_are_six_different_flasks() {
    let c = real_content();
    let flask = c.find_item("flask").unwrap();
    let of = |parts: &[u16]| {
        let mut works = ff_content::Works::default();
        works.parts[..parts.len()].copy_from_slice(parts);
        assert!(c.gear.fits(flask, &works), "{parts:?}");
        let sum = c.sum(&[ff_content::Worn { item: flask, base: vec![], works }], 0);
        let new: Vec<u16> = sum.reactions.iter().map(|(n, _)| *n).filter(|n| (300..350).contains(n)).collect();
        new
    };
    assert_eq!(
        [of(&SMOKE), of(&FIRE), of(&TAR), of(&THUNDER), of(&CHIME), of(&CHOKE)],
        [vec![], vec![300], vec![301], vec![303], vec![305], vec![304]]
    );
}

#[test]
fn a_cloud_acts_on_both_teams_and_ends() {
    let mut y = yard(easy_content(true));
    let bo = y.g.join("Bo", 0);
    let eve = y.visitor();
    let me = y.g.me;
    let tag = y.filled(me, &FIRE, 2);
    let start = life(&y.g.w, bo);
    throw(&mut y.g, tag);
    assert_eq!(y.g.attempt(brew(BrewAct::Throw { piece: tag, yaw: 0, pitch: 0 })), Err(Refusal::Busy {}));
    let at = until_burst(&mut y.g);
    assert!(at.within(y.g.pos(), 8000), "{at:?} {:?}", y.g.pos());
    // drawn as fire
    assert_eq!(y.g.w.cloud_look(&y.g.w.brews().clouds[0]), 2);
    assert!(loaded(&y.g.w, &y.g.w.sections()).unwrap().sections() == y.g.w.sections());
    y.g.run(20 * STEPS_PER_SECOND as u32);
    assert!(y.g.w.brews().clouds.is_empty());
    let (mate, enemy) = (life(&y.g.w, bo), life(&y.g.w, eve));
    assert!(mate < start && enemy < start, "{mate} {enemy}: a flask spares nobody without the skill for it");
    assert!(start - enemy <= start / 4 && start - mate <= start / 4, "no flask takes more than a quarter");
    assert_eq!(life(&y.g.w, me), start, "nobody harms themselves");
    assert_eq!(y.g.w.pieces(me)[0].left, 1);
    y.g.assert_balanced();
}

/// Where nobody may be harmed, a flask harms nobody.
#[test]
fn a_cloud_takes_no_life_in_peace() {
    let mut c = easy_content(true);
    c.balance.insert("fight_wounds_at_home".into(), 0);
    let mut y = yard(c);
    let eve = y.visitor();
    let me = y.g.me;
    let tag = y.filled(me, &FIRE, 1);
    let start = life(&y.g.w, eve);
    throw(&mut y.g, tag);
    until_burst(&mut y.g);
    y.g.run(10 * STEPS_PER_SECOND as u32);
    assert_eq!(life(&y.g.w, eve), start);
}

#[test]
fn a_laid_flask_waits_for_the_other_team_and_crouching_gets_past() {
    let mut c = easy_content(true);
    skilled(&mut c);
    let mut y = yard(c);
    let me = y.g.me;
    let tag = y.filled(me, &TAR, 2);
    learns(&mut y.g.w, me, &["read_the_grain", "one_more_spoon", "long_fuse"]);
    y.g.act(brew(BrewAct::Lay { piece: tag }));
    let laid = y.g.pos();
    y.g.walk(laid.x, laid.z + 6000);
    y.g.run(5 * STEPS_PER_SECOND as u32);
    assert_eq!(y.g.w.brews().clouds[0].state, 1, "whoever laid it, and their team, set nothing off");
    let eve = y.g.join("Eve", 1);
    let at = y.g.w.players().get(eve).unwrap().pos;
    if !at.within(laid, 1500) {
        y.g.me = eve;
        y.g.walk(laid.x, laid.z);
    }
    y.g.run(2 * STEPS_PER_SECOND as u32);
    assert_eq!(y.g.w.brews().clouds[0].state, 2);
}

/// An open place with the way in, and one guard 40 m to the north of it, out of sight of the thrower.
fn open(content: &Arc<Content>) -> (Arc<Map>, Pos) {
    let map = Map::test_map(content);
    let from = map.start(TeamId(1));
    let mut pack = Pack::read(&map.to_pack()).unwrap();
    pack.places.push(Place { kind: "entrance".into(), x: from.x, z: from.z });
    let spot = map.land().on_ground(from.x, from.z + 22_000);
    let guard = Spot { kind: "guard".into(), place: "yard".into(), tier: 1, pos: spot };
    pack.blocks = Blocks::new(vec![], vec![], vec![guard]).unwrap();
    (Arc::new(Map::from_pack(content, &pack.write()).unwrap()), spot)
}

/// On an expedition a flask that was brought from home goes along, and one that rings draws the guard to it.
#[test]
fn a_ringing_flask_draws_a_guard() {
    let content = Arc::new(early(plain_weapons()));
    let (map, spot) = open(&content);
    let mut w = World::new(content.clone(), map, 7).unwrap();
    let server = |command| Command::Server { command };
    w.apply(&started(1)).unwrap();
    w.apply(&server(ServerCommand::OpenRound { size: Size::Solo {} })).unwrap();
    // alone: somebody at the same spot would be hit by the flask at once
    let group: Vec<Arrival> = ["Ada"]
        .iter()
        .enumerate()
        .map(|(n, name)| {
            let player = w.apply(&join(name, n as u16)).unwrap().unwrap();
            let trip = TripId { home: 1, epoch: 1, counter: n as u32 + 1 };
            Arrival { player, trip, goods: Default::default() }
        })
        .collect();
    let (ada, trip) = (group[0].player, group[0].trip);
    let mut works = ff_content::Works { tag: 1, ..Default::default() };
    works.parts[..6].copy_from_slice(&CHIME);
    let flask = content.find_item("flask").unwrap();
    let pieces = vec![Piece { item: flask, maker: OWN_MAKER, left: 2, parts: 0, works }];
    w.apply(&server(ServerCommand::CarryPieces { trip, pieces })).unwrap();
    w.apply(&server(ServerCommand::Admit { group })).unwrap();
    let tag = w.pieces(ada)[0].works.tag;
    let command = brew(BrewAct::Throw { piece: tag, yaw: 0, pitch: -20_000 });
    w.apply(&Command::Player { player: ada, command }).unwrap();
    let mut lured = None;
    for _ in 0..12 * STEPS_PER_SECOND {
        w.advance();
        let at = w.brews().clouds.iter().find(|c| c.state == 2).map(|c| c.at);
        lured = lured.or(at);
    }
    let lured = lured.expect("it burst");
    let now = w.guards().next().unwrap().1;
    let far = |a: Pos| (i64::from(a.x - lured.x).pow(2) + i64::from(a.z - lured.z).pow(2)).isqrt();
    assert!(far(now) + 4000 < far(spot), "from {} to {}", far(spot), far(now));
}

#[test]
fn a_cloud_chills_somebody_who_wears_no_gear() {
    let mut y = yard(easy_content(true));
    let bo = y.g.join("Bo", 0);
    let me = y.g.me;
    let tag = y.filled(me, &TAR, 1);
    throw(&mut y.g, tag);
    until_burst(&mut y.g);
    y.g.run(STEPS_PER_SECOND as u32);
    assert!(y.g.w.pieces(bo).is_empty());
    let chilled =
        |w: &World| w.fights().kit(bo).is_some_and(|k| k.under.iter().any(|u| u.does == ff_content::Does::Chill as u8));
    assert!(chilled(&y.g.w));
    assert!(loaded(&y.g.w, &y.g.w.sections()).unwrap().sections() == y.g.w.sections());
    y.g.run(20 * STEPS_PER_SECOND as u32);
    assert!(!chilled(&y.g.w), "and it passes");
}

/// Every flask is paid for: a load of them is neither filled up as something worn would be mended, nor changed into a
/// dearer mix for the price of one.
#[test]
fn a_load_of_flasks_is_not_mended_or_recast() {
    let mut c = easy_content(true);
    skilled(&mut c);
    let mut y = yard(c);
    let me = y.g.me;
    let tag = y.filled(me, &SMOKE, 2);
    learns(&mut y.g.w, me, &["read_the_grain", "second_nature"]);
    y.g.conjure(&["charcoal", "tin_bar", "clay"]);
    let before = y.g.w.pieces(me).to_vec();
    let mend = PlayerCommand::Gear { act: GearAct::Keep { act: KeepAct::Mend { piece: tag } } };
    assert_eq!(y.g.attempt(mend), Err(Refusal::NotPossibleHere {}));
    let swap =
        |part| PlayerCommand::Gear { act: GearAct::Craft { act: CraftAct::Swap { piece: tag, socket: 1, part } } };
    assert_eq!(y.g.attempt(swap(315)), Err(Refusal::NotPossibleHere {}));
    assert_eq!(y.g.w.pieces(me), before);
    y.g.assert_balanced();
}

#[test]
fn a_demolished_vat_gives_its_flasks_back() {
    for marked in [false, true] {
        let mut y = yard(easy_content(true));
        let (me, vat) = (y.g.me, y.vat);
        y.filled(me, &TAR, 10);
        y.feed(&TAR, 3);
        y.g.run(40 * STEPS_PER_SECOND as u32);
        assert_eq!(y.g.w.brews().vats[&vat].made, 3);
        let down = |vat| match marked {
            true => PlayerCommand::RemoveMany { entities: ff_api::Marked::new(&[vat]).unwrap() },
            false => PlayerCommand::Remove { entity: vat },
        };
        // one more than a kind may have: the vat stays, and so does what is in it
        assert_eq!(y.g.attempt(down(vat)), Err(Refusal::NoRoom {}));
        assert_eq!(y.g.w.brews().vats[&vat].made, 3);
        let tag = y.g.w.pieces(me)[0].works.tag;
        throw(&mut y.g, tag);
        until_burst(&mut y.g);
        y.g.act(down(vat));
        assert_eq!(y.g.w.pieces(me).iter().map(|p| p.left).collect::<Vec<_>>(), [12]);
        y.g.assert_balanced();
    }
}
