//! The kept save with gear (docs/plan/GEAR.md): two players come back into it, and everything is as they left it.

use crate::keep;
use ff_api::{ServerCommand, TeamId};
use ff_save::State;
use ff_server::Entry;
use std::sync::Arc;

#[test]
fn two_players_come_back_into_their_gear() {
    let kept = keep::all().into_iter().find(|k| k.number == 63).expect("the save with gear");
    let content = Arc::new(keep::today());
    let mut game = keep::load(&content, kept.decode().1).unwrap();
    // the server starts again, so nobody is in the world yet
    let started = ServerCommand::Started { epoch: game.world.epoch() + 1 };
    game.carry_out(&Entry::Server { command: started }).unwrap();
    let mut players = vec![];
    for name in ["Ada", "Ben"] {
        let token = ff_base::hash32(format!("the token of {name}").as_bytes());
        let join = Entry::Join { name: name.into(), team: TeamId(0), token, run: 500, code: None };
        game.carry_out(&join).unwrap();
        players.push(game.person(name).unwrap().player);
    }
    let w = &game.world;
    assert!(players.iter().all(|p| w.players().get(*p).is_some_and(|p| p.here)));
    let piece = |name: &str| {
        let item = content.find_item(name).unwrap();
        *w.pieces(players[0]).iter().find(|p| p.item == item).unwrap_or_else(|| panic!("no {name}"))
    };
    let coat = piece("padded_jack");
    assert_eq!(coat.works.lost.count_ones(), 1, "the plate is still gone");
    assert!(coat.works.parts.iter().any(|n| *n > 0), "and its part still fitted");
    assert!(piece("spring_gauntlet").works.charge > 0, "still wound");
    assert!(w.brews().books.values().any(|book| !book.is_empty()), "the recipe");
    assert!(!w.brews().vats.is_empty() && !w.brews().clouds.is_empty());

    (0..40 * ff_base::STEPS_PER_SECOND).for_each(|_| game.advance());
    assert_eq!(game.world.imbalance(), []);
    assert!(game.world.brews().clouds.is_empty(), "the cloud is over");
    let again = keep::load(&content, game.sections()).unwrap();
    assert!(again.sections() == game.sections());
}
