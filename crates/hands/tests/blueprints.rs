//! Signal ropes in blueprints: in the text, out of it again, and what an older text says.

use ff_api::Signal;
use ff_content::Content;
use ff_hands::{Rope, Section, Tie, Unread};

fn content() -> Content {
    Content::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap()
}

/// As the game before wrote it, byte by byte.
const OLD: &str = "factory fighter blueprint 1\nmachine hearth 0 0 0 0\nmachine chest 4000 0 0 0\n";

#[test]
fn an_old_blueprint_loads_and_stays_old() {
    let c = content();
    let old = Section::from_text(&c, OLD).unwrap();
    assert_eq!((old.parts.len(), old.ropes.len()), (2, 0));
    assert!(old.text(&c).unwrap().starts_with("factory fighter blueprint 1\n"));
}

#[test]
fn ropes_and_signals_go_through_the_text() {
    let c = content();
    let text = "factory fighter blueprint 2\nmachine hearth 0 0 0 0\nmachine chest 4000 0 0 0\n\
        junction signal_sensor 8000 0 0 0 - signal=carries:plank\njunction signal_gate 12000 0 0 0 - signal=any\n\
        rope 1 2\nrope 2 3\nrope 3 0\n";
    let new = Section::from_text(&c, text).unwrap();
    let rope = |from, to| Rope { from: Tie::Part(from), to };
    assert_eq!(new.ropes, [rope(1, 2), rope(2, 3), rope(3, 0)]);
    assert_eq!(new.parts[2].set.signal, Some(Signal::Carries { item: c.find_item("plank") }));
    assert_eq!(new.parts[3].set.signal, Some(Signal::Any {}));
    assert_eq!(Section::from_text(&c, &new.text(&c).unwrap()).unwrap(), new);

    // Without the chest its rope goes, and the others still point at what they did.
    let fewer = new.only(&|i| i != 1, &|_| true).unwrap();
    assert_eq!(fewer.ropes, [rope(1, 2), rope(2, 0)]);
    let mut both = fewer.clone();
    both.join(fewer);
    assert_eq!(both.ropes[2..], [rope(4, 5), rope(5, 3)]);
}

#[test]
fn a_rope_to_nowhere_is_no_blueprint() {
    let c = content();
    let start = "factory fighter blueprint 2\nmachine hearth 0 0 0 0\nmachine chest 4000 0 0 0\n";
    for bad in ["rope 0 2", "rope 2 0", "rope 0 0", "rope l0 0", "rope 1 0\nrope 1 0", "rope x 0", "rope 1"] {
        let read = Section::from_text(&c, &format!("{start}{bad}\n"));
        assert!(matches!(read, Err(Unread::Line(_) | Unread::Unknown(_))), "{bad}: {read:?}");
    }
}

#[test]
fn a_full_blueprint_with_a_rope_is_read_back() {
    let c = content();
    let mut text = "factory fighter blueprint 2\n".to_owned();
    for n in 0..ff_hands::MOST_PIECES {
        text += &format!("machine chest {} 0 {} 0\n", (n % 20) * 4000, (n / 20) * 4000);
    }
    text += "rope 0 1\n";
    let read = Section::from_text(&c, &text).unwrap();
    assert_eq!((read.parts.len(), read.ropes.len()), (ff_hands::MOST_PIECES, 1));
}
