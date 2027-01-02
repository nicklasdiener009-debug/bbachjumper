//! Two players at a stopped clock and a place, over the real line: their team is told what it has seen, and so is
//! somebody who comes later.

mod common;

use common::*;
use ff_api::TeamId;
use ff_content::ClockId;
use ff_terrain::{Map, Pack, Place};

#[test]
fn two_players_are_told_what_their_team_has_seen() {
    let mut content = easy_content();
    let mut pack = Pack::read(&Map::test_map(&content).to_pack()).unwrap();
    let at = Map::test_map(&content).start(TeamId(0));
    (content.clocks[0].x, content.clocks[0].z) = (at.x, at.z);
    pack.places.push(Place { kind: "ruin".into(), x: at.x, z: at.z });
    let map = Map::new(&content, pack).unwrap();
    let mut s = Stage::on("traces", FAST, content, map);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let told = |s: &Stage, who: usize| {
        let c = &s.players[who].client;
        c.clocks_seen().contains(&(ClockId(0), false)) && c.places_seen().contains_key(&(at.x, at.z))
    };
    s.until(20, "the news", |s| [ada, bob].iter().all(|p| told(s, *p)));
    let cid = s.join("Cid", 0);
    s.until(20, "the news for a late one", |s| told(s, cid));
}
