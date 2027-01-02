//! How players choose to look: checked, saved, and nothing else changes.

mod common;

use common::*;
use ff_api::*;

#[test]
fn a_look_is_checked_saved_and_read_back() {
    let mut w = world(real_content());
    let ada = w.apply(&join("Ada", 0)).unwrap().unwrap();
    let untouched = w.sections().len();
    let choose = |look| Command::Player { player: ada, command: PlayerCommand::SetLook { look } };
    // Bytes that no choice gives: they can only come from a client of somebody's own making.
    for wrong in [[5, 0, 0], [0, 0, 7], [192, 0, 0], [0, 0, 64], [0, 6, 0]] {
        let bytes = [vec![58], wrong.map(|b: u8| ff_base::Wire::to_bytes(&b)).concat()].concat();
        let command: PlayerCommand = ff_base::Wire::from_bytes(&bytes).unwrap();
        let PlayerCommand::SetLook { look } = command else { panic!() };
        assert_eq!(act(&mut w, &choose(look)), Err(Refusal::Invalid {}), "{wrong:?}");
    }
    let look = Look::of([4, 1, 2, 3, 2, 4, 1, 3, 2]).unwrap();
    act(&mut w, &choose(look)).unwrap();
    let again = loaded(&w, &w.sections()).unwrap();
    assert_eq!(again.look(ada), look);
    assert_eq!(again.sections(), w.sections());
    // Back to how everybody starts, and the save is as before.
    act(&mut w, &choose(Look::default())).unwrap();
    assert_eq!(w.sections().len(), untouched);
}
