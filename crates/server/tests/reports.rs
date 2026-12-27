//! Muting and reporting over a real line, and a name that nobody gets.

mod common;

use common::*;
use ff_client_core::Client;
use std::time::Duration;

fn lines(c: &Client) -> Vec<(String, String)> {
    c.said().iter().map(|l| (l.name.clone(), l.text.clone())).collect()
}

#[test]
fn a_report_is_noted_and_shown_to_nobody_else() {
    let mut s = Stage::new("reports", Duration::from_millis(4));
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let eve = s.join("Eve", 1);
    assert!(s.players[bob].client.say("something rude"));
    s.until(10, "the line", |s| !s.players[ada].client.said().is_empty());
    assert!(s.players[ada].client.say("/report bob"));
    s.until(10, "the answer", |s| s.players[ada].client.said().len() == 2);
    assert_eq!(lines(&s.players[ada].client)[1], ("Ada".into(), "/report Bob".into()));
    let noted = std::fs::read_to_string(s.folder.0.join("reports.txt")).unwrap();
    assert!(noted.contains("Ada reports Bob\n    Bob said: something rude\n"), "{noted}");
    // Nobody and oneself can't be reported.
    for wrong in ["/report Nobody", "/report Ada", "/report", "/Report Bob", "/MUTE Bob"] {
        assert!(s.players[ada].client.say(wrong));
    }
    s.run(60);
    assert_eq!(std::fs::read_to_string(s.folder.0.join("reports.txt")).unwrap(), noted);
    assert_eq!(s.players[bob].client.said().len(), 1);
    assert!(s.players[eve].client.said().is_empty());

    // A rude name, written shifted by 13 letters as the server's list is.
    let name: String = "shpx".bytes().map(|b| char::from((b - b'a' + 13) % 26 + b'a')).collect();
    let mut refused = s.client(&s.server().invitation(), &name, 1);
    for _ in 0..600 {
        s.frame();
        refused.update(4000);
    }
    assert!(format!("{:?}", refused.state()).contains("no rude words"), "{:?}", refused.state());
    assert!(s.server().game().person(&name).is_none());
}
